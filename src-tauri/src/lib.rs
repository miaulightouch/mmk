mod commands;
#[cfg(test)]
mod e2e_fixtures;
mod engine;
mod game;
mod history;
mod log;
mod replay;
mod sysstat;
mod tailscale;
mod tracker;
mod tray;
#[cfg(test)]
mod types_ts;
mod update;
mod web;

use engine::{EncounterSummary, Engine, Keep, Recording, Source, Status};
use mmk_core::capture;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Manager, State};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase", default)]
pub struct Config {
    /// Npcap device name (\Device\NPF_{…}).
    pub device: Option<String>,
    pub device_description: Option<String>,
    /// `device` was picked by hand; otherwise the adapter is detected each time the game starts.
    pub device_manual: bool,
    pub port: u16,
    pub idle_secs: f64,
    /// Update the UI at most 10 times a second (`engine::EMIT_MIN`).
    pub throttle_ui: bool,
    /// Chart resolution, seconds per point (0.1–1).
    pub chart_step: f64,
    /// How many actors the live chart draws (have timelines), besides our own character.
    pub chart_actors: u32,
    /// Let the WebView draw with the GPU: smoother, but its GPU process takes some 100 MB more. Read at
    /// start only.
    pub gpu_acceleration: bool,
    /// Days saved fights are kept.
    pub history_days: u32,
    /// Also record fights in open-world fields.
    pub record_fields: bool,

    /// Keep a .pcap of every live capture (for checking results afterwards).
    pub save_captures: bool,
    /// How old recordings are cleaned up: by age (`captureDays`) or by number (`captureCount`).
    pub capture_limit_by: LimitBy,
    pub capture_days: u32,
    pub capture_count: u32,
    /// Folder recordings are saved to (an absolute path); empty: `captures` in the data folder. Older
    /// recordings in it are deleted as `capture_limit_by` says, so it should hold recordings only.
    pub capture_dir: String,

    /// Serve the meter to other devices (see `web`).
    pub web_enabled: bool,
    pub web_port: u16,
    /// Key web clients need; made on first start.
    pub web_key: String,
    /// Also serve over https on the tailnet, with Tailscale's certificate (src/tailscale.rs); off until turned on.
    pub web_tailscale: bool,

    /// What closing the window does.
    pub close_action: CloseAction,
    /// Start in the tray, without the window.
    pub start_in_tray: bool,

    /// How the meter is shown; None until the UI first saves them.
    pub prefs: Option<Prefs>,
}

/// Display preferences. Kept here rather than in the window so web clients show the same.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase", default)]
pub struct Prefs {
    pub show_pets: bool,
    pub smooth_secs: f64,
    /// cjk or en.
    #[cfg_attr(test, ts(type = "'cjk' | 'en'"))]
    pub units: String,
    /// Characters marked as our own by hand.
    pub self_names: Vec<String>,
    /// Fight analysis: pets and companions counted in their owner's row.
    pub fold_pets: bool,
    /// Fight analysis: in a list of over a dozen, rows under 1% are left out until asked for.
    pub hide_small: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self { show_pets: true, smooth_secs: 1.0, units: "cjk".into(), self_names: vec![], fold_pets: true, hide_small: true }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum LimitBy {
    #[default]
    Days,
    Count,
}

/// What closing the window does: close it and keep running in the tray (capturing, recording fights and
/// serving other devices, with no WebView left running), or quit MMK.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum CloseAction {
    #[default]
    Tray,
    Exit,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            device: None,
            device_description: None,
            device_manual: false,
            port: mmk_core::GAME_PORT,
            idle_secs: 20.0,
            throttle_ui: true,
            chart_step: 1.0,
            chart_actors: mmk_meter::view::TIMELINE_ACTORS as u32,
            gpu_acceleration: false,
            history_days: 30,
            record_fields: false,
            save_captures: cfg!(debug_assertions),
            capture_limit_by: LimitBy::Days,
            capture_days: 7,
            capture_count: 200,
            capture_dir: String::new(),
            web_enabled: false,
            web_port: 16800,
            web_tailscale: false,
            web_key: String::new(),
            close_action: CloseAction::Tray,
            start_in_tray: false,
            prefs: None,
        }
    }
}

/// The WebView's arguments (`base`, from tauri.conf.json: drawn without the GPU), with the GPU let back
/// in when `gpu`.
fn browser_args(base: &str, gpu: bool) -> String {
    base.split_whitespace().filter(|a| !(gpu && matches!(*a, "--disable-gpu" | "--disable-gpu-compositing"))).collect::<Vec<_>>().join(" ")
}

/// The main window, made here rather than from tauri.conf.json, for `browser_args`. Made again each time
/// it is shown from the tray (closing it destroys it); the window-state plugin puts it back where it was.
fn open_main_window(app: &AppHandle, gpu: bool) -> tauri::Result<()> {
    let mut wc = app.config().app.windows.iter().find(|w| w.label == web::MAIN_WINDOW).cloned().expect("main window in tauri.conf.json");
    wc.additional_browser_args = Some(browser_args(wc.additional_browser_args.as_deref().unwrap_or_default(), gpu));
    wc.create = true;
    let n = web::window_opened(app);
    let w = match tauri::WebviewWindowBuilder::from_config(app, &wc).and_then(|b| b.build()) {
        Ok(w) => w,
        Err(e) => {
            web::window_closed(n);
            return Err(e);
        }
    };
    w.on_window_event(move |e| {
        if let tauri::WindowEvent::Destroyed = e {
            web::window_closed(n);
        }
    });
    Ok(())
}

/// Bring the window forward, making it again if it was closed.
fn show_main_window(app: &AppHandle) {
    // One at a time: two clicks in a row make one window.
    static SHOWING: Mutex<()> = Mutex::new(());
    let _one = SHOWING.lock();
    if let Some(w) = app.get_webview_window(web::MAIN_WINDOW) {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    // GPU use is read at start only: the window is made again as it was then.
    let gpu = app.state::<App>().gpu;
    if let Err(e) = open_main_window(app, gpu) {
        log::warn(format_args!("window: {e}"));
    }
}

fn step_ms(step: f64) -> u32 {
    (step.clamp(0.1, 1.0) * 1000.0).round() as u32
}

impl Config {
    /// Every number within the range the settings page allows; a recordings folder that is not an absolute path left out.
    fn clamped(mut self) -> Self {
        self.port = self.port.max(1);
        self.idle_secs = if self.idle_secs.is_finite() { self.idle_secs.clamp(1.0, 600.0) } else { 20.0 };
        self.chart_step = if self.chart_step.is_finite() { self.chart_step.clamp(0.1, 1.0) } else { 1.0 };
        self.chart_actors = self.chart_actors.clamp(1, mmk_meter::view::MAX_ACTORS as u32);
        self.history_days = self.history_days.clamp(1, 3650);
        self.capture_days = self.capture_days.clamp(1, 365);
        self.capture_count = self.capture_count.clamp(1, 10_000);
        self.web_port = self.web_port.max(1024);
        // A relative path would depend on where MMK was started from.
        self.capture_dir = self.capture_dir.trim().to_string();
        if !Path::new(&self.capture_dir).is_absolute() {
            self.capture_dir.clear();
        }
        self
    }

    fn keep(&self) -> Keep {
        match self.capture_limit_by {
            LimitBy::Days => Keep::Days(self.capture_days.max(1)),
            LimitBy::Count => Keep::Count(self.capture_count.max(1) as usize),
        }
    }
}

struct App {
    engine: Engine,
    /// `captures` in the data folder: where recordings go unless `Config::capture_dir` names another.
    default_captures_dir: PathBuf,
    /// The game client's data, once read ([`game`]).
    game: Arc<OnceLock<Arc<game::Game>>>,
    icons: Arc<AtomicBool>,
    config: Mutex<Config>,
    config_path: PathBuf,
    /// `gpu_acceleration` as it was at start.
    gpu: bool,
    /// Saved fights viewers are playing again.
    replays: replay::Replays,
}

impl App {
    /// The folder recordings are saved to now.
    fn captures_dir(&self) -> PathBuf {
        let c = self.config.lock();
        if c.capture_dir.is_empty() { self.default_captures_dir.clone() } else { PathBuf::from(&c.capture_dir) }
    }
}

fn save_config(app: &App) -> Result<(), String> {
    let c = app.config.lock().clone();
    if let Some(dir) = app.config_path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    // Through a temporary file, so a write cut short never leaves a broken settings file.
    let tmp = app.config_path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(&c).unwrap()).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &app.config_path).map_err(|e| e.to_string())
}

/// The saved settings. A value that cannot be read (of another type, from another version) falls back
/// to its default alone, keeping the others; a file that cannot be read at all is set aside as
/// `config.json.bad` rather than written over.
fn load_config(path: &Path) -> Config {
    let Ok(bytes) = std::fs::read(path) else { return Config::default() };
    let file = match serde_json::from_slice::<serde_json::Value>(&bytes) {
        Ok(serde_json::Value::Object(m)) => m,
        _ => {
            let _ = std::fs::copy(path, path.with_extension("json.bad"));
            log::warn(format_args!("config: unreadable, set aside as config.json.bad"));
            return Config::default();
        }
    };
    let serde_json::Value::Object(mut kept) = serde_json::to_value(Config::default()).unwrap() else { unreachable!() };
    for (k, v) in file {
        let mut trial = kept.clone();
        trial.insert(k.clone(), v.clone());
        if serde_json::from_value::<Config>(serde_json::Value::Object(trial)).is_ok() {
            kept.insert(k, v);
        } else {
            log::warn(format_args!("config: {k} could not be read, using its default"));
        }
    }
    serde_json::from_value(serde_json::Value::Object(kept)).unwrap_or_default()
}

#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
struct DeviceInfo {
    name: String,
    description: String,
}

#[tauri::command]
fn list_devices() -> Result<Vec<DeviceInfo>, String> {
    Ok(capture::devices()?.into_iter().map(|d| DeviceInfo { name: d.name, description: d.description }).collect())
}

/// Probe all physical adapters for ~2.5 s and return those carrying game traffic.
#[tauri::command]
async fn detect_devices(state: State<'_, App>) -> Result<Vec<DeviceInfo>, String> {
    let port = state.config.lock().port;
    let found = tauri::async_runtime::spawn_blocking(move || engine::detect_devices(port, Duration::from_millis(2500))).await.map_err(|e| e.to_string())??;
    Ok(found.into_iter().map(|d| DeviceInfo { name: d.name, description: d.description }).collect())
}

/// Open the folder recordings are saved to.
#[tauri::command]
fn open_captures_dir(state: State<'_, App>) -> Result<(), String> {
    let dir = state.captures_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::process::Command::new("explorer").arg(&dir).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

/// The recordings folder holds files (kept by a dev build, or an earlier version): shown in all builds then, so they
/// can be found and deleted.
#[tauri::command]
fn has_captures(state: State<'_, App>) -> bool {
    std::fs::read_dir(state.captures_dir()).is_ok_and(|mut d| d.next().is_some())
}

#[tauri::command]
fn get_config(state: State<'_, App>) -> Config {
    state.config.lock().clone()
}

#[tauri::command]
fn set_config(app: AppHandle, state: State<'_, App>, config: Config) -> Result<(), String> {
    let mut config = config.clamped();
    // Changed only through set_prefs.
    config.prefs = state.config.lock().prefs.clone();
    if config.web_key.is_empty() {
        config.web_key = state.config.lock().web_key.clone();
    }
    {
        let mut enc = state.engine.tracker.lock();
        enc.idle = config.idle_secs;
        enc.record_fields = config.record_fields;
    }
    state.engine.throttle.store(config.throttle_ui, Ordering::Relaxed);
    state.engine.step_ms.store(step_ms(config.chart_step), Ordering::Relaxed);
    state.engine.chart_actors.store(config.chart_actors, Ordering::Relaxed);
    state.engine.history.set_keep_days(config.history_days);
    web::apply(&app, config.web_enabled, config.web_port, &config.web_key, config.web_tailscale);
    *state.config.lock() = config;
    save_config(&state)?;
    tray::refresh(&app);
    Ok(())
}

#[tauri::command]
fn set_prefs(app: AppHandle, state: State<'_, App>, prefs: Prefs) -> Result<(), String> {
    let mut c = state.config.lock();
    if c.prefs.as_ref() == Some(&prefs) {
        return Ok(());
    }
    c.prefs = Some(prefs.clone());
    drop(c);
    save_config(&state)?;
    web::emit(&app, "prefs", prefs);
    Ok(())
}

/// Start capturing again (after the settings changed, or to retry after an error).
#[tauri::command]
async fn start_live(app: AppHandle) -> Result<(), String> {
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || begin(&a)).await.map_err(|e| e.to_string())?.map(|_| ())
}

/// A recording to play in place of capturing, at a speed, for measuring and testing: from
/// `MMK_REPLAY=<file.pcap>[,<speed>]` when starting, or `dev_replay`. Dev builds only: those without
/// `--no-default-features` (see the `dev` feature in Cargo.toml).
#[cfg(feature = "dev")]
static REPLAY: Mutex<Option<(PathBuf, f64)>> = Mutex::new(None);

/// Settings and data of their own for dev builds started with `MMK_DATA_DIR=<dir>`, so trying things out
/// (replays above all) leaves the real ones alone. Replays need it.
#[cfg(feature = "dev")]
fn dev_data_dir() -> Option<PathBuf> {
    std::env::var_os("MMK_DATA_DIR").filter(|d| !d.is_empty()).map(PathBuf::from)
}

/// Where settings and data (fights, recordings, log) are kept.
pub(crate) fn data_dirs(app: &AppHandle) -> tauri::Result<(PathBuf, PathBuf)> {
    #[cfg(feature = "dev")]
    if let Some(d) = dev_data_dir() {
        return Ok((d.clone(), d));
    }
    Ok((app.path().app_config_dir()?, app.path().app_local_data_dir()?))
}

fn replay() -> Option<(PathBuf, f64)> {
    #[cfg(feature = "dev")]
    return REPLAY.lock().clone();
    #[cfg(not(feature = "dev"))]
    None
}

/// Play `path` at `speed` times its pace in place of capturing, or capture again (no `path`).
#[cfg(feature = "dev")]
#[tauri::command]
async fn dev_replay(app: AppHandle, path: Option<String>, speed: Option<f64>) -> Result<(), String> {
    if dev_data_dir().is_none() && path.as_deref().is_some_and(|p| !p.is_empty()) {
        return Err("重播只能在以 MMK_DATA_DIR 指定獨立資料夾啟動時使用，以免寫進真正的戰鬥紀錄".into());
    }
    *REPLAY.lock() = path.filter(|p| !p.is_empty()).map(|p| (PathBuf::from(p), speed.unwrap_or(1.0)));
    let a = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        a.state::<App>().engine.stop();
        begin(&a)
    })
    .await
    .map_err(|e| e.to_string())?
    .map(|_| ())
}

#[cfg(feature = "dev")]
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DevRecording {
    name: String,
    path: String,
    bytes: u64,
    /// Last written, Unix seconds.
    modified: f64,
}

#[cfg(feature = "dev")]
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DevReplayInfo {
    /// The data folder of its own (`MMK_DATA_DIR`) that replays need; None when started without one.
    data_dir: Option<String>,
    recordings: Vec<DevRecording>,
}

/// What `dev_replay` can play: the recordings in this run's recordings folder, in its data folder's (when
/// recordings are saved elsewhere) and in the usual one (when this run keeps its data elsewhere), newest first. Being there at all tells the UI this is a dev build.
#[cfg(feature = "dev")]
#[tauri::command]
fn dev_recordings(app: AppHandle, state: State<'_, App>) -> DevReplayInfo {
    let mut dirs = vec![state.captures_dir(), state.default_captures_dir.clone()];
    if let Ok(usual) = app.path().app_local_data_dir().map(|d| d.join("captures")) {
        dirs.push(usual);
    }
    let mut seen = std::collections::HashSet::new();
    dirs.retain(|d| seen.insert(d.clone()));
    let mut recordings: Vec<DevRecording> = dirs
        .iter()
        .filter_map(|d| std::fs::read_dir(d).ok())
        .flat_map(|dir| dir.flatten())
        .filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("pcap")))
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            let modified = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs_f64();
            Some(DevRecording { name: e.file_name().to_string_lossy().into_owned(), path: e.path().display().to_string(), bytes: m.len(), modified })
        })
        .collect();
    recordings.sort_by(|a, b| b.modified.total_cmp(&a.modified));
    DevReplayInfo { data_dir: dev_data_dir().map(|d| d.display().to_string()), recordings }
}

/// Start capturing if the game runs, detecting the adapter unless one was picked by hand.
/// Ok(false): not started yet (no game, or no game traffic seen); worth retrying.
fn begin(app: &AppHandle) -> Result<bool, String> {
    let st = app.state::<App>();
    let port = st.config.lock().port;
    #[cfg(feature = "dev")]
    if let Some((path, speed)) = replay() {
        st.engine.start(app.clone(), Source::Replay { path, speed }, port);
        return Ok(true);
    }
    #[cfg(not(feature = "dev"))]
    let _ = port;
    if !sysstat::process_running(GAME_EXE) {
        st.engine.wait_for_game(app, "等待遊戲啟動");
        return Ok(false);
    }
    let mut c = st.config.lock().clone();
    if !(c.device_manual && c.device.is_some()) {
        st.engine.wait_for_game(app, "偵測網路卡中");
        let Some(d) = engine::detect_devices(c.port, Duration::from_millis(2500))?.into_iter().next() else {
            return Ok(false);
        };
        let mut cfg = st.config.lock();
        if cfg.device_manual {
            return Ok(false);
        }
        (cfg.device, cfg.device_description) = (Some(d.name), Some(d.description));
        c = cfg.clone();
    }
    let device = c.device.clone().ok_or("尚未選擇網路卡")?;
    let description = c.device_description.clone().unwrap_or_else(|| device.clone());
    // Raw packets are kept in dev builds only.
    let record = (cfg!(feature = "dev") && c.save_captures).then(|| Recording { dir: st.captures_dir(), keep: c.keep() });
    st.engine.start(app.clone(), Source::Live { device, description, record }, c.port);
    Ok(true)
}

#[tauri::command]
fn status(state: State<'_, App>) -> Status {
    state.engine.status.lock().clone()
}

#[tauri::command]
fn encounters(state: State<'_, App>) -> Vec<EncounterSummary> {
    let live = engine::summaries(&state.engine.tracker.lock());
    state.engine.history.summaries(live)
}

/// A fight's whole view at the chart resolution; the live fight's carries the number of the last
/// update of `stream` it includes (see `web`).
fn encounter_view(app: &AppHandle, id: u32, stream: web::Stream) -> Option<web::Update> {
    let st = app.state::<App>();
    let step = st.engine.step_ms.load(Ordering::Relaxed) as f64 / 1000.0;
    let chart = st.engine.chart_actors.load(Ordering::Relaxed) as usize;
    {
        let enc = st.engine.tracker.lock();
        if let Some(e) = enc.get(id) {
            let live = e.id == enc.current.id;
            return Some(web::whole(app, stream, live, || engine::meter_view(&enc, e, step, chart)));
        }
    }
    let v = st.engine.history.load(id, step, chart)?;
    Some(web::whole(app, stream, false, || v))
}

#[tauri::command]
fn encounter(app: AppHandle, id: u32) -> Option<web::Update> {
    encounter_view(&app, id, web::Stream::Window)
}

/// Delete saved fights (not the live one); returns how many were.
#[tauri::command]
fn delete_encounters(app: AppHandle, state: State<'_, App>, ids: Vec<u32>) -> usize {
    // The fight in progress is not deleted: it is saved again as it goes on.
    let ids: Vec<u32> = {
        let mut enc = state.engine.tracker.lock();
        let current = enc.current.id;
        let ids: Vec<u32> = ids.into_iter().filter(|&i| i != current).collect();
        // This run's closed fights are listed (and shown) from memory first.
        enc.forget(&ids);
        ids
    };
    let n = state.engine.history.delete(&ids);
    state.replays.forget(&ids);
    if !ids.is_empty() {
        web::emit(&app, "history", encounters(state));
    }
    n
}

/// Save a saved fight as plain JSON in the Downloads folder and show it there; returns the file's path.
#[tauri::command]
fn export_encounter(app: AppHandle, state: State<'_, App>, id: u32) -> Result<String, String> {
    let json = state.engine.history.export(id).ok_or("找不到這場戰鬥的紀錄")?;
    let dir = app.path().download_dir().map_err(|e| e.to_string())?;
    let start = state.engine.history.summaries(vec![]).into_iter().find(|s| s.id == id).map_or(0.0, |s| s.start);
    let path = dir.join(format!("MMK-{}-{id}.json", engine::local_stamp(start)));
    std::fs::write(&path, json).map_err(|e| e.to_string())?;
    let _ = std::process::Command::new("explorer").arg(format!("/select,{}", path.display())).spawn();
    Ok(path.display().to_string())
}

/// Save a saved fight's record file in the Downloads folder and show it there; with `anonymize`, other
/// players' names are replaced by their job and a number (characters marked as ours keep theirs).
/// Returns the file's path.
#[tauri::command]
fn export_record(app: AppHandle, state: State<'_, App>, id: u32, anonymize: bool) -> Result<String, String> {
    let game = state.game.get().cloned();
    let own: Vec<String> = state.config.lock().prefs.as_ref().map_or(vec![], |p| p.self_names.clone());
    let label = |job: Option<u32>| job.and_then(|j| game.as_ref()?.data.jobs.get(&j).cloned()).unwrap_or_else(|| "玩家".into());
    let keep = |name: &str| own.iter().any(|n| n == name);
    let data = state.engine.history.export_record(id, anonymize.then_some((&label as &dyn Fn(Option<u32>) -> String, &keep as &dyn Fn(&str) -> bool)))?;
    let dir = app.path().download_dir().map_err(|e| e.to_string())?;
    let start = state.engine.history.summaries(vec![]).into_iter().find(|s| s.id == id).map_or(0.0, |s| s.start);
    let path = dir.join(format!("MMK-{}-{id}{}.mmkr", engine::local_stamp(start), if anonymize { "-anon" } else { "" }));
    std::fs::write(&path, data).map_err(|e| e.to_string())?;
    let _ = std::process::Command::new("explorer").arg(format!("/select,{}", path.display())).spawn();
    Ok(path.display().to_string())
}

/// A saved fight as it stood `at` seconds in, for a viewer playing it again (each keeps its own clock).
#[tauri::command]
fn replay_view(state: State<'_, App>, id: u32, at: f64) -> Result<replay::ReplayFrame, String> {
    let path = state.engine.history.path(id).ok_or("找不到這場戰鬥的紀錄")?;
    let step = state.engine.step_ms.load(Ordering::Relaxed) as f64 / 1000.0;
    let chart = state.engine.chart_actors.load(Ordering::Relaxed) as usize;
    state.replays.view(id, &path, at, step, chart)
}

/// A saved fight's per-skill damage over time as it stood `at` seconds in.
#[tauri::command]
fn replay_detail(state: State<'_, App>, id: u32, at: f64) -> Result<mmk_meter::view::TimelineDetail, String> {
    let path = state.engine.history.path(id).ok_or("找不到這場戰鬥的紀錄")?;
    let step = state.engine.step_ms.load(Ordering::Relaxed) as f64 / 1000.0;
    state.replays.detail(id, &path, at, step)
}
/// A saved fight's hits by `who` (a player and their pets), and the status effects on them and on whom they hit.
#[tauri::command]
async fn encounter_hits(state: State<'_, App>, id: u32, who: Vec<u64>) -> Result<mmk_meter::hits::HitLog, String> {
    let path = state.engine.history.path(id).ok_or("戰鬥存檔後才有逐擊資料")?;
    let who: std::collections::HashSet<u64> = who.into_iter().collect();
    // Hits are worked out once the game's tables are read.
    let game = state.game.get().cloned();
    tauri::async_runtime::spawn_blocking(move || {
        let p = history::playable(&path)?;
        mmk_meter::hits::hit_log(&p.snapshot, &p.events, p.idle, &who, game.as_ref().map(|g| &g.data))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Per-skill damage over time of a fight, at the chart resolution.
#[tauri::command]
fn encounter_detail(state: State<'_, App>, id: u32, from: Option<u32>, have: Option<Vec<u64>>) -> Option<mmk_meter::view::TimelineDetail> {
    let step = state.engine.step_ms.load(Ordering::Relaxed) as f64 / 1000.0;
    {
        let enc = state.engine.tracker.lock();
        if let Some(e) = enc.get(id) {
            let mut d = mmk_meter::view::timeline_detail(&enc, e, step);
            drop(enc);
            // The live fight changes only near its end: a receiver that has it sends where to start,
            // and whose detail it has.
            if let Some(from) = from {
                mmk_meter::view::cut_detail(&mut d, from, have.as_deref().unwrap_or_default());
            }
            return Some(d);
        }
    }
    state.engine.history.load_detail(id, step)
}

/// Whether skill and job icons can be loaded from icon://.
#[tauri::command]
fn icons_ready(state: State<'_, App>) -> bool {
    state.icons.load(Ordering::Relaxed)
}

/// Where other devices can open the meter.
#[tauri::command]
fn web_access(app: AppHandle) -> web::Access {
    web::access(&app)
}

/// Tailscale is installed on this PC (its integration can be turned on).
#[tauri::command]
fn tailscale_installed() -> bool {
    tailscale::installed()
}

/// Display names by table key, empty until read from the game client.
#[tauri::command]
fn game_names(state: State<'_, App>) -> Option<game::GameNames> {
    state.game.get().map(|g| g.names.clone())
}

fn load_game(app: AppHandle, slot: Arc<OnceLock<Arc<game::Game>>>, dir: PathBuf, icons: Arc<AtomicBool>, enc: Arc<Mutex<tracker::Tracker>>) {
    std::thread::spawn(move || {
        let Some(root) = mmk_core::gamedata::find_install() else { return };
        match game::load(&root, &dir) {
            Ok(g) => {
                {
                    let mut e = enc.lock();
                    e.fields = g.field_zones.iter().copied().collect();
                    e.set_game(&g);
                }
                let _ = slot.set(Arc::new(game::Game::from(g)));
                web::emit(&app, "names", ());
            }
            Err(e) => log::warn(format_args!("game data: {e}")),
        }
        // A one-off copy per client update.
        if game::extract_icons(&root, &dir).is_ok() {
            icons.store(true, Ordering::Relaxed);
            web::emit(&app, "icons", ());
        }
    });
}

/// Where the game data is cached, icons included ([`game`]); set once at start.
static GAME_DIR: OnceLock<PathBuf> = OnceLock::new();

/// `<skill|job>/<name>.png` from the icon cache.
fn icon_bytes(path: &str) -> Option<Vec<u8>> {
    let path = path.trim_start_matches('/');
    let ok = path.split('/').count() == 2 && path.bytes().all(|c| c.is_ascii_alphanumeric() || b"_/.".contains(&c)) && !path.contains("..");
    ok.then(|| std::fs::read(game::icon_dir(GAME_DIR.get()?).join(path)).ok()).flatten()
}

/// icon://localhost/<skill|job>/<name>.png, from the icon cache.
fn icon_response(path: &str) -> tauri::http::Response<Vec<u8>> {
    match icon_bytes(path) {
        Some(body) => tauri::http::Response::builder().header("Content-Type", "image/png").header("Cache-Control", "max-age=86400").body(body).unwrap(),
        None => tauri::http::Response::builder().status(404).body(Vec::new()).unwrap(),
    }
}

use mmk_core::client::GAME_EXE;

/// Capture only while the game runs: start when it appears, stop when it exits. Until game traffic is
/// found, detection is retried every few seconds; after an error, when the game starts again (or by hand,
/// `start_live`). With `MMK_REPLAY`, the recording plays once instead.
fn watch_game(app: AppHandle) {
    #[cfg(feature = "dev")]
    if let Some(v) = std::env::var("MMK_REPLAY").ok().filter(|v| !v.is_empty()) {
        if dev_data_dir().is_some() {
            let (path, speed) = match v.rsplit_once(',') {
                Some((p, s)) => (p, s.trim().parse().unwrap_or(1.0)),
                None => (v.as_str(), 1.0),
            };
            *REPLAY.lock() = Some((PathBuf::from(path), speed));
        } else {
            log::warn(format_args!("replay: MMK_REPLAY ignored without MMK_DATA_DIR"));
        }
    }
    std::thread::spawn(move || {
        let mut was = None;
        loop {
            if replay().is_some() {
                let st = app.state::<App>();
                if !st.engine.is_running() && st.engine.status.lock().state != engine::State::Error {
                    let _ = begin(&app);
                }
                was = None;
                std::thread::sleep(Duration::from_secs(2));
                continue;
            }
            let up = sysstat::process_running(GAME_EXE);
            let st = app.state::<App>();
            let started = up && was == Some(false);
            if was != Some(up) {
                was = Some(up);
                if !up {
                    st.engine.wait_for_game(&app, "等待遊戲啟動");
                }
            }
            let failed = st.engine.status.lock().state == engine::State::Error;
            if up && (started || !failed) && !st.engine.is_running() {
                if let Err(e) = begin(&app) {
                    crate::log::warn(format_args!("capture: {e}"));
                }
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    });
}

/// `MMK.exe --web on|off`: the remote view turned on or off in the MMK already running (handed to it by the
/// single-instance check), as the setting does, without showing its window. Lets another build take the port
/// for a while (testing another build on a phone) while this one keeps capturing.
fn web_arg(args: &[String]) -> Option<bool> {
    let i = args.iter().position(|a| a == "--web")?;
    match args.get(i + 1)?.as_str() {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    }
}

/// `MMK.exe --quit`: the MMK already running quits, as from the tray's 結束 (the fight in progress is kept).
/// For replacing the exe with a new build.
fn quit_arg(args: &[String]) -> bool {
    args.iter().any(|a| a == "--quit")
}

fn set_web_enabled(app: &AppHandle, on: bool) {
    let st = app.state::<App>();
    let c = {
        let mut c = st.config.lock();
        c.web_enabled = on;
        c.clone()
    };
    web::apply(app, c.web_enabled, c.web_port, &c.web_key, c.web_tailscale);
    if let Err(e) = save_config(&st) {
        log::warn(format_args!("config: {e}"));
    }
    tray::refresh(app);
    web::emit(app, "config", ());
    log::info(format_args!("web: turned {} from the command line", if on { "on" } else { "off" }));
}

/// What of the window is kept: where it was and how big.
const WINDOW_STATE: tauri_plugin_window_state::StateFlags =
    tauri_plugin_window_state::StateFlags::SIZE.union(tauri_plugin_window_state::StateFlags::POSITION).union(tauri_plugin_window_state::StateFlags::MAXIMIZED);

pub fn run() {
    update::after_start();
    tauri::Builder::default()
        // One instance: a second one would capture and save the same fights again, and its WebView
        // would run inside the first one's processes. Starting it again brings the window forward.
        // When it was closed to the tray, the window is made again, outside the message handler the
        // plugin calls this from.
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if quit_arg(&args) {
                log::info(format_args!("quitting: asked from the command line"));
                app.exit(0);
                return;
            }
            if let Some(on) = web_arg(&args) {
                set_web_enabled(app, on);
                return;
            }
            let app = app.clone();
            std::thread::spawn(move || show_main_window(&app));
        }))
        // Open where and as big as it was last closed.
        .plugin(tauri_plugin_window_state::Builder::default().with_state_flags(WINDOW_STATE).build())
        .register_uri_scheme_protocol("icon", |_, req| icon_response(req.uri().path()))
        .setup(|app| {
            // `--web on|off` and `--quit` are for an MMK already running; with none, there is nothing to do.
            let args: Vec<String> = std::env::args().collect();
            if web_arg(&args).is_some() || quit_arg(&args) {
                std::process::exit(0);
            }
            let (config_dir, data_dir) = data_dirs(app.handle())?;
            log::init(&data_dir);
            let config_path = config_dir.join("config.json");
            let mut config = load_config(&config_path).clamped();
            let new_key = config.web_key.is_empty();
            if new_key {
                config.web_key = web::new_key();
            }
            app.manage(web::Hub::new());
            let web = (config.web_enabled, config.web_port, config.web_key.clone(), config.web_tailscale);
            let game = Arc::new(OnceLock::new());
            let icons = Arc::new(AtomicBool::new(false));
            let default_captures_dir = data_dir.join("captures");
            let history = history::History::open(data_dir.join("fights"), config.history_days);
            let engine = Engine::new(config.idle_secs, history, data_dir.join("world.json"));
            engine.throttle.store(config.throttle_ui, Ordering::Relaxed);
            engine.tracker.lock().record_fields = config.record_fields;
            engine.step_ms.store(step_ms(config.chart_step), Ordering::Relaxed);
            engine.chart_actors.store(config.chart_actors, Ordering::Relaxed);
            let game_dir = GAME_DIR.get_or_init(|| app.path().app_cache_dir().unwrap_or_else(|_| data_dir.clone()).join("game")).clone();
            load_game(app.handle().clone(), game.clone(), game_dir, icons.clone(), engine.tracker.clone());
            let gpu = config.gpu_acceleration;
            let in_tray = config.start_in_tray;
            let st = App { engine, default_captures_dir, game, icons, config: Mutex::new(config), config_path, gpu, replays: Default::default() };
            app.manage(st);
            // Only now: requests from pages left open (the app restarting) use the state above.
            web::apply(app.handle(), web.0, web.1, &web.2, web.3);
            tray::create(app.handle())?;
            if !in_tray {
                open_main_window(app.handle(), gpu)?;
            }
            if new_key {
                let _ = save_config(&app.state::<App>());
            }
            watch_game(app.handle().clone());
            update::watch(app.handle().clone());
            Ok(())
        })
        // Also in: web.rs `call` (the read-only ones, for other devices), src/lib/backend.ts `api`, src/dev/mock.ts.
        .invoke_handler(tauri::generate_handler![
            list_devices,
            detect_devices,
            get_config,
            set_config,
            set_prefs,
            start_live,
            #[cfg(feature = "dev")]
            dev_replay,
            #[cfg(feature = "dev")]
            dev_recordings,
            status,
            encounters,
            encounter,
            encounter_detail,
            delete_encounters,
            export_encounter,
            export_record,
            replay_view,
            replay_detail,
            encounter_hits,
            game_names,
            icons_ready,
            open_captures_dir,
            has_captures,
            web_access,
            tailscale_installed,
            update::app_version,
            update::check_update,
            update::update_state,
            update::install_update,
        ])
        .build(tauri::generate_context!())
        .expect("error while running MMK")
        .run(|app, ev| match ev {
            // The window was closed: keep running in the tray unless closing it should quit. Quitting from
            // the tray or for an update asks with a code, and goes ahead.
            tauri::RunEvent::ExitRequested { code: None, api, .. } => {
                if app.state::<App>().config.lock().close_action == CloseAction::Tray {
                    api.prevent_exit();
                    // Where the window was, kept should MMK not get to quit normally.
                    use tauri_plugin_window_state::AppHandleExt;
                    let _ = app.save_window_state(WINDOW_STATE);
                }
            }
            // Keep the fight in progress.
            tauri::RunEvent::Exit => app.state::<App>().engine.shutdown(),
            _ => {}
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn web_arg_reads_on_and_off_only() {
        let a = |v: &[&str]| web_arg(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(a(&["MMK.exe", "--web", "off"]), Some(false));
        assert_eq!(a(&["MMK.exe", "--web", "on"]), Some(true));
        assert_eq!(a(&["MMK.exe", "--web"]), None);
        assert_eq!(a(&["MMK.exe", "--web", "x"]), None);
        assert_eq!(a(&["MMK.exe"]), None);
    }

    #[test]
    fn quit_arg_is_the_flag_alone() {
        let a = |v: &[&str]| quit_arg(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert!(a(&["MMK.exe", "--quit"]));
        assert!(!a(&["MMK.exe"]));
        assert!(!a(&["MMK.exe", "--web", "off"]));
    }

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("mmk-config-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn settings_that_cannot_be_read_keep_the_others() {
        let p = dir("partial").join("config.json");
        std::fs::write(&p, r#"{"chartStep": 0.1, "webEnabled": true, "idleSecs": "long", "captureLimitBy": "weeks", "later": 1}"#).unwrap();
        let c = load_config(&p);
        assert_eq!(c.chart_step, 0.1);
        assert!(c.web_enabled);
        assert_eq!(c.idle_secs, Config::default().idle_secs);
    }

    #[test]
    fn the_webview_uses_the_gpu_only_when_asked() {
        let conf: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let w = &conf["app"]["windows"][0];
        assert_eq!(w["create"], false, "made in setup (open_main_window)");
        let base = w["additionalBrowserArgs"].as_str().unwrap();
        assert!(!Config::default().gpu_acceleration);
        assert_eq!(browser_args(base, false), base);
        let on = browser_args(base, true);
        assert!(!on.contains("gpu"), "{on}");
        assert!(on.contains("--disable-features=msWebOOUI"), "{on}");
        // Older settings files: off.
        let p = dir("gpu").join("config.json");
        std::fs::write(&p, r#"{"chartStep": 0.1}"#).unwrap();
        assert!(!load_config(&p).gpu_acceleration);
        std::fs::write(&p, r#"{"gpuAcceleration": true}"#).unwrap();
        assert!(load_config(&p).gpu_acceleration);
    }

    #[test]
    fn closing_the_window_keeps_mmk_in_the_tray_unless_set_otherwise() {
        let p = dir("close").join("config.json");
        // Older settings files: to the tray, the window shown at start.
        std::fs::write(&p, r#"{"chartStep": 0.1}"#).unwrap();
        let c = load_config(&p);
        assert_eq!(c.close_action, CloseAction::Tray);
        assert!(!c.start_in_tray);
        std::fs::write(&p, r#"{"closeAction": "exit", "startInTray": true}"#).unwrap();
        let c = load_config(&p);
        assert_eq!(c.close_action, CloseAction::Exit);
        assert!(c.start_in_tray);
        std::fs::write(&p, r#"{"closeAction": "minimize"}"#).unwrap();
        assert_eq!(load_config(&p).close_action, CloseAction::Tray);
    }

    #[test]
    fn recordings_go_to_an_absolute_folder_only() {
        let c = |d: &str| Config { capture_dir: d.into(), ..Config::default() }.clamped().capture_dir;
        assert_eq!(c(""), "");
        assert_eq!(c("captures"), "", "relative");
        let abs = std::env::temp_dir().join("mmk-captures").display().to_string();
        assert_eq!(c(&format!("  {abs} ")), abs);
        // Older settings files: the data folder's.
        let p = dir("capture-dir").join("config.json");
        std::fs::write(&p, r#"{"saveCaptures": true}"#).unwrap();
        assert_eq!(load_config(&p).capture_dir, "");
    }

    #[test]
    fn an_unreadable_file_is_set_aside() {
        let d = dir("broken");
        let p = d.join("config.json");
        std::fs::write(&p, b"{\"chartStep\": 0.").unwrap();
        assert_eq!(load_config(&p).chart_step, Config::default().chart_step);
        assert_eq!(std::fs::read(d.join("config.json.bad")).unwrap(), b"{\"chartStep\": 0.");
        assert_eq!(load_config(&d.join("none.json")).chart_step, Config::default().chart_step);
    }
}
