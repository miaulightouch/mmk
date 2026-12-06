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

use mmk_meter::view::ActorKind;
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

/// The fights of a capture file (pcap) saved as the app saves them, with this version's decoder: for a fixture
/// from a capture made before a fight's records held what is wanted, or to make a history again from captures.
/// MMK_PCAP may list several captures, oldest first, separated by `;`: they are read as one capture, so a fight
/// that goes on from one file into the next stays one fight, and packets a file shares with the one before
/// (captures made at the same time) are skipped. Open-world fights are kept unless MMK_RECORD_FIELDS=0, as the
/// app's default leaves them out.
///
/// ```text
/// MMK_PCAP=<file.pcap>[;<file.pcap>…] MMK_RECORD_OUT=<folder> [MMK_FIRST_ID=<n>] [MMK_RECORD_FIELDS=0] \
///   cargo test -p mmk --lib -- --ignored --exact e2e_fixtures::record_pcap
/// ```
#[test]
#[ignore]
fn record_pcap() {
    use mmk_core::pcapfile;
    use mmk_core::pipeline::Decoder;
    let pcaps: Vec<PathBuf> = std::env::var("MMK_PCAP").expect("MMK_PCAP").split(';').filter(|p| !p.is_empty()).map(PathBuf::from).collect();
    let out = PathBuf::from(std::env::var("MMK_RECORD_OUT").expect("MMK_RECORD_OUT"));
    let h = History::open(out, 100_000);
    let mut enc = crate::tracker::Tracker::new(20.0);
    if let Some(g) = mmk_core::gamedata::find_install().and_then(|r| mmk_core::gamedata::load(&r).ok()) {
        enc.set_game(&g.to_proto());
    }
    enc.record_fields = std::env::var("MMK_RECORD_FIELDS").map_or(true, |v| v != "0");
    // Numbered from MMK_FIRST_ID when given (fixture ids must not clash).
    enc.number_from(std::env::var("MMK_FIRST_ID").ok().and_then(|v| v.parse().ok()).unwrap_or_else(|| h.next_id()));
    enc.set_recording(true);
    let mut evs = vec![];
    // Where the files before ended: a file's packets up to there were read already.
    let mut done = f64::NEG_INFINITY;
    for pcap in &pcaps {
        let mut r = pcapfile::Reader::new(std::io::BufReader::new(std::fs::File::open(pcap).unwrap())).unwrap();
        // Each file is a capture of its own: connections already open are taken up as the app does when it starts.
        let mut dec = Decoder::new(mmk_core::GAME_PORT);
        let mut end = done;
        while let Some((ts, data)) = r.next_packet().unwrap() {
            // Within a file every packet is read: times can repeat, or step back a little.
            if ts <= done {
                continue;
            }
            end = end.max(ts);
            dec.push_ethernet(ts, &data, &mut evs);
            for f in dec.take_joined() {
                enc.joined(ts, f);
            }
            for ev in evs.drain(..) {
                for m in mmk_core::msg::decode(&ev.frame) {
                    enc.handle(ev.ts, Some(ev.flow), &m);
                }
            }
            let named = enc.take_named();
            let outs = enc.take_records();
            if !outs.is_empty() {
                h.record(History::pending(outs, &enc));
            }
            if !named.is_empty() {
                h.name_self(named);
            }
        }
        done = end;
    }
    enc.split();
    let outs = enc.take_records();
    h.record(History::pending(outs, &enc));
    h.wait();
    for s in h.summaries(vec![]) {
        println!("{} {} {:.0}s {}", s.id, h.path(s.id).unwrap().display(), s.duration, s.total);
    }
}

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
    let game = mmk_core::gamedata::find_install().and_then(|r| mmk_core::gamedata::load(&r).ok()).map(|n| n.to_proto());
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
                let log = mmk_meter::hits::hit_log(&playable.snapshot, &playable.events, playable.idle, &set, game.as_ref()).unwrap();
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
