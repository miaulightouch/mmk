//! What the app would send the UI for a few saved fights, written as JSON for the UI's end-to-end tests
//! (e2e/). Run on a machine that has the record files:
//!
//! ```text
//! MMK_FIXTURE_IN=<folder of .mmkr files> MMK_FIXTURE_OUT=<folder> \
//!   cargo test -p mmk --lib -- --ignored --exact e2e_fixtures::write_e2e_fixtures
//! ```
//!
//! Each fight's file holds its summary, its view as played again every [FRAME_EVERY] seconds up to its end
//! (what `replay_view` answers), its per-skill timeline and the hits of its leading players. The names in it
//! are the players' own: `node tools/e2e-fixtures.mjs` replaces them before anything is committed.
use std::collections::HashSet;
use std::path::PathBuf;

use mmk_core::view::ActorKind;
use serde_json::json;

use crate::history::{self, History};
use crate::replay::Replays;

/// Seconds per point of the charts, and charted actors: the app's defaults (Config::default).
const STEP: f64 = 1.0;
const CHART: usize = 6;
/// Seconds between the frames written.
const FRAME_EVERY: f64 = 2.0;
/// Players whose hits are written (the leading ones, and ours).
const HIT_PLAYERS: usize = 5;

#[test]
#[ignore]
fn write_e2e_fixtures() {
    let input = PathBuf::from(std::env::var("MMK_FIXTURE_IN").expect("MMK_FIXTURE_IN"));
    let out = PathBuf::from(std::env::var("MMK_FIXTURE_OUT").expect("MMK_FIXTURE_OUT"));
    std::fs::create_dir_all(&out).unwrap();
    // A copy: opening a history writes its index and prunes old fights.
    let dir = std::env::temp_dir().join(format!("mmk-e2e-fixtures-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for e in std::fs::read_dir(&input).unwrap() {
        let p = e.unwrap().path();
        if p.extension().is_some_and(|x| x == "mmkr") {
            std::fs::copy(&p, dir.join(p.file_name().unwrap())).unwrap();
        }
    }
    let h = History::open(dir.clone(), 100_000);
    // The game's tables, when the client is installed here: hits are worked out with them.
    let names = mmk_core::gamedata::find_install().and_then(|r| mmk_core::gamedata::load(&r).ok());
    let replays = Replays::default();
    for summary in h.summaries(vec![]) {
        let id = summary.id;
        let path = h.path(id).unwrap();
        let end = replays.view(id, &path, f64::MAX, STEP, CHART).unwrap().end;
        let mut frames = vec![];
        let mut at = 0.0;
        loop {
            frames.push(replays.view(id, &path, at, STEP, CHART).unwrap());
            if at >= end {
                break;
            }
            at = (at + FRAME_EVERY).min(end);
        }
        let detail = h.load_detail(id, STEP).unwrap();
        let last = &frames.last().unwrap().view;
        // Each player with their pets, as the analysis page asks for them.
        let mut players: Vec<_> = last.actors.iter().filter(|a| matches!(a.kind, ActorKind::Player | ActorKind::Me)).collect();
        players.sort_by(|a, b| b.total.cmp(&a.total));
        let ours = players.iter().position(|a| matches!(a.kind, ActorKind::Me));
        let picked: Vec<_> = players.iter().enumerate().filter(|(i, _)| *i < HIT_PLAYERS || Some(*i) == ours).map(|(_, a)| *a).collect();
        let playable = history::playable(&path).unwrap();
        let hits: Vec<_> = picked
            .iter()
            .map(|p| {
                let mut who = vec![p.id];
                who.extend(last.actors.iter().filter(|a| a.pet.is_some_and(|(_, owner)| owner == p.id)).map(|a| a.id));
                let set: HashSet<u64> = who.iter().copied().collect();
                let log = mmk_core::hits::hit_log(history::playable(&path).unwrap().start, &playable.events, &set, names.as_ref());
                json!({ "who": who, "log": log })
            })
            .collect();
        let doc = json!({ "summary": summary, "frames": frames, "detail": detail, "hits": hits });
        let name = format!("{id}.json");
        std::fs::write(out.join(&name), serde_json::to_vec(&doc).unwrap()).unwrap();
        println!("{name}: {} frames, end {end:.1}s, hits of {} players", frames.len(), hits.len());
    }
    let _ = std::fs::remove_dir_all(&dir);
}
