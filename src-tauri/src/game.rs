//! What the decoder reads out of the installed game client (names, the tables hits are worked out from,
//! icons), kept by MMK: read once per client update, then from MMK's own cache.
//!
//! - `<dir>/game.pb`: one line with [`mmk_core::gamedata::version`], then the contract's `GameData`.
//! - `<dir>/icons/<skill|job>/<name>.png`.
use crate::{log, tracker, web};
use mmk_proto::Message;
use mmk_proto::v1;
use parking_lot::Mutex;
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use tauri::AppHandle;

const FILE: &str = "game.pb";

/// The game data of the client at `root`: from the cache in `dir` while the client is unchanged, otherwise read
/// from the client (a few seconds) and cached.
pub fn load(root: &Path, dir: &Path) -> io::Result<v1::GameData> {
    let version = mmk_core::gamedata::version(root);
    if let Some(v) = &version {
        if let Some(g) = cached(&dir.join(FILE), v) {
            return Ok(g);
        }
    }
    let game = mmk_core::gamedata::load(root)?.to_proto();
    if let Some(v) = version {
        let mut b = format!("{v}\n").into_bytes();
        game.encode(&mut b).map_err(io::Error::other)?;
        std::fs::create_dir_all(dir)?;
        write_whole(&dir.join(FILE), &b)?;
    }
    Ok(game)
}

fn cached(path: &Path, version: &str) -> Option<v1::GameData> {
    let b = std::fs::read(path).ok()?;
    let nl = b.iter().position(|&c| c == b'\n')?;
    (&b[..nl] == version.as_bytes()).then(|| v1::GameData::decode(&b[nl + 1..]).ok()).flatten()
}

/// Write `path` through a temporary file, so a crash leaves the old cache or the new one.
fn write_whole(path: &Path, b: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, b)?;
    std::fs::rename(&tmp, path)
}

/// Where the icons are kept.
pub fn icon_dir(dir: &Path) -> PathBuf {
    dir.join("icons")
}

/// Copy the client's icons into the cache unless they are current. Few threads, since the game is likely running.
pub fn extract_icons(root: &Path, dir: &Path) -> io::Result<usize> {
    let threads = std::thread::available_parallelism().map_or(2, |n| (n.get() / 4).clamp(2, 4));
    mmk_core::icons::extract(root, &icon_dir(dir), threads)
}

/// Names as the UI reads them (`game_names`).
#[derive(Default, Debug, Clone, serde::Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct GameNames {
    pub skills: HashMap<u32, String>,
    pub monsters: HashMap<u32, String>,
    pub jobs: HashMap<u32, String>,
    pub companions: HashMap<u32, String>,
    pub pets: HashMap<u32, String>,
    /// Zone names by channel table key.
    pub zones: HashMap<u32, String>,
    /// Skill button ("1".."6") by skill key, for skills that sit on one.
    pub slots: HashMap<u32, String>,
    /// Icon name (`icon://localhost/skill/<name>.png`) by skill key.
    pub skill_icons: HashMap<u32, String>,
    /// Icon name (`icon://localhost/job/<name>.png`) by combat job key.
    pub job_icons: HashMap<u32, String>,
    /// Names of all status effects, by Buff table key.
    pub buffs: HashMap<u32, String>,
}

impl From<&v1::GameData> for GameNames {
    fn from(g: &v1::GameData) -> Self {
        let m = |m: &HashMap<u32, String>| m.clone();
        Self {
            skills: m(&g.skills),
            monsters: m(&g.monsters),
            jobs: m(&g.jobs),
            companions: m(&g.companions),
            pets: m(&g.pets),
            zones: m(&g.zones),
            slots: m(&g.slots),
            skill_icons: m(&g.skill_icons),
            job_icons: m(&g.job_icons),
            buffs: m(&g.buffs),
        }
    }
}

/// The game data and the UI's copy of its names.
pub struct Game {
    pub data: v1::GameData,
    pub names: GameNames,
}

impl From<v1::GameData> for Game {
    fn from(data: v1::GameData) -> Self {
        Self { names: GameNames::from(&data), data }
    }
}

// ---------- in the app ----------

pub(crate) fn load_game(app: AppHandle, slot: Arc<OnceLock<Arc<Game>>>, dir: PathBuf, icons: Arc<AtomicBool>, enc: Arc<Mutex<tracker::Tracker>>) {
    std::thread::spawn(move || {
        let Some(root) = mmk_core::gamedata::find_install() else { return };
        match load(&root, &dir) {
            Ok(g) => {
                {
                    let mut e = enc.lock();
                    e.fields = g.field_zones.iter().copied().collect();
                    e.set_game(&g);
                }
                let _ = slot.set(Arc::new(Game::from(g)));
                web::emit(&app, "names", ());
            }
            Err(e) => log::warn(format_args!("game data: {e}")),
        }
        // A one-off copy per client update.
        if extract_icons(&root, &dir).is_ok() {
            icons.store(true, Ordering::Relaxed);
            web::emit(&app, "icons", ());
        }
    });
}

/// Where the game data is cached, icons included ([`game`]); set once at start.
pub(crate) static GAME_DIR: OnceLock<PathBuf> = OnceLock::new();

/// `<skill|job>/<name>.png` from the icon cache.
pub(crate) fn icon_bytes(path: &str) -> Option<Vec<u8>> {
    let path = path.trim_start_matches('/');
    let ok = path.split('/').count() == 2 && path.bytes().all(|c| c.is_ascii_alphanumeric() || b"_/.".contains(&c)) && !path.contains("..");
    ok.then(|| std::fs::read(icon_dir(GAME_DIR.get()?).join(path)).ok()).flatten()
}

/// icon://localhost/<skill|job>/<name>.png, from the icon cache.
pub(crate) fn icon_response(path: &str) -> tauri::http::Response<Vec<u8>> {
    match icon_bytes(path) {
        Some(body) => tauri::http::Response::builder().header("Content-Type", "image/png").header("Cache-Control", "max-age=86400").body(body).unwrap(),
        None => tauri::http::Response::builder().status(404).body(Vec::new()).unwrap(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cache_holds_while_the_version_does() {
        let dir = std::env::temp_dir().join(format!("mmk-game-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut g = v1::GameData::default();
        g.jobs.insert(3, "法師".into());
        g.named_effects.push(9);
        let mut b = b"11-1-2\n".to_vec();
        g.encode(&mut b).unwrap();
        write_whole(&dir.join(FILE), &b).unwrap();
        assert_eq!(cached(&dir.join(FILE), "11-1-2"), Some(g));
        assert_eq!(cached(&dir.join(FILE), "12-1-2"), None);
        assert!(!dir.join("game.tmp").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
