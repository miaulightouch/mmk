//! Saved fights played again, for each viewer on its own: a viewer keeps its own clock and speed and asks
//! for the fight as it stood a number of seconds in. Nothing here touches what is captured live or what
//! other viewers show; a few fights in play are kept, so a viewer going forward continues where it was.
use std::path::Path;

use mmk_core::dps::Encounters;
use mmk_core::msg::Msg;
use mmk_core::record::Event;
use mmk_core::view::{self, MeterView, TimelineDetail};
use parking_lot::Mutex;
use serde::Serialize;

use crate::history::playable;

/// Fights kept in play at once (a few viewers, or one going back and forth).
const KEEP: usize = 4;

/// A saved fight as it stood `at` seconds in.
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ReplayFrame {
    pub view: MeterView,
    /// Seconds from the fight's first hit (no further than the end).
    pub at: f64,
    /// Seconds from the fight's first hit to the last change of its numbers. What follows, while the fight
    /// waits to be over, is left out: it shows nothing new (skill uses after the last hit aside).
    pub end: f64,
}

/// A fight in play: tracked up to `pos` of its events.
struct Play {
    id: u32,
    enc: Encounters,
    events: Vec<Event>,
    pos: usize,
    /// Time of the fight's first hit (what comes before is shown from the start).
    t0: f64,
    /// Seconds in at which the fight's numbers are final.
    end: f64,
}

impl Play {
    fn open(id: u32, path: &Path) -> Result<Play, String> {
        let p = playable(path)?;
        // Played through once on its own to find where the numbers stop changing: after it come hits by
        // others (on us, say), hits announced with no damage to go with them, players told of again and skill
        // uses past what the chart shows, none of it shown.
        let mut probe = playable(path)?.start;
        let shown = |e: &Encounters, m: &Msg| match m {
            Msg::Player(p) => Some(format!("{:?}", (e.roster.names.get(&p.id), e.roster.jobs.get(&p.id), e.roster.self_ids.contains(&p.id)))),
            Msg::SkillHit(_) | Msg::Damage(_) => Some(format!("{:?}", view::shown_numbers(e, &e.current))),
            _ => None,
        };
        let mut casts = vec![];
        let last = p
            .events
            .iter()
            .filter(|(ts, flow, m)| {
                let before = shown(&probe, m);
                let updated = probe.handle_from(*ts, *flow, m).updated;
                if updated && matches!(m, Msg::Cast { .. }) {
                    casts.push(*ts);
                    return false;
                }
                updated && (before.is_none() || before != shown(&probe, m))
            })
            .last();
        let t0 = probe.current.meter.start_ts.or(p.events.first().map(|e| e.0)).unwrap_or(0.0);
        let mut end = last.or(p.events.last()).map_or(0.0, |e| (e.0 - t0).max(0.0));
        // Skill uses are shown to the tenth of a second, up to our side's last hit.
        let hit = view::shown_numbers(&probe, &probe.current).last_hit;
        let span = (hit - t0).max(1.0);
        if let Some(c) = casts.iter().rev().find(|&&ts| ((ts - t0) * 10.0).round() / 10.0 <= span) {
            end = end.max(c - t0);
        }
        Ok(Play { id, enc: p.start, events: p.events, pos: 0, t0, end })
    }

    fn at(&self) -> f64 {
        if self.pos == 0 { f64::MIN } else { self.events[self.pos - 1].0 - self.t0 }
    }

    fn end(&self) -> f64 {
        self.end
    }

    /// Handle the events up to `at` seconds in.
    fn advance(&mut self, at: f64) {
        let until = self.t0 + at;
        while let Some((ts, flow, m)) = self.events.get(self.pos) {
            if *ts > until {
                break;
            }
            self.enc.handle_from(*ts, *flow, m);
            self.pos += 1;
        }
    }
}

#[derive(Default)]
pub struct Replays {
    /// Most recently used last.
    plays: Mutex<Vec<Play>>,
}

impl Replays {
    /// Run `f` on fight `id` (its record at `path`) tracked up to `at` seconds in. The fight is played on
    /// while the lock is held, so viewers wait for each other; at most [KEEP] fights in play are kept (one
    /// per viewer, for a few viewers).
    fn with<T>(&self, id: u32, path: &Path, at: f64, f: impl FnOnce(&Play) -> T) -> Result<T, String> {
        let at = at.max(0.0);
        let mut plays = self.plays.lock();
        // The one nearest before `at` continues (several viewers may play the same fight); with none, the
        // fight starts over.
        let i = plays.iter().enumerate().filter(|(_, p)| p.id == id && p.at() <= at).max_by(|a, b| a.1.at().total_cmp(&b.1.at())).map(|(i, _)| i);
        let mut play = match i {
            Some(i) => plays.remove(i),
            None => Play::open(id, path)?,
        };
        // No further than the end, so what is shown is what `at` says (later events show nothing new).
        play.advance(at.min(play.end));
        let out = f(&play);
        plays.push(play);
        if plays.len() > KEEP {
            plays.remove(0);
        }
        Ok(out)
    }

    /// The fight's view `at` seconds in, at `step` seconds per point with `chart` actors' timelines.
    pub fn view(&self, id: u32, path: &Path, at: f64, step: f64, chart: usize) -> Result<ReplayFrame, String> {
        self.with(id, path, at, |p| ReplayFrame { view: view::meter_view(&p.enc, &p.enc.current, step, chart), at: at.clamp(0.0, p.end()), end: p.end() })
    }

    /// The fight's per-skill timeline `at` seconds in.
    pub fn detail(&self, id: u32, path: &Path, at: f64, step: f64) -> Result<TimelineDetail, String> {
        self.with(id, path, at, |p| view::timeline_detail(&p.enc, &p.enc.current, step))
    }

    /// Forget fights `ids` (deleted).
    pub fn forget(&self, ids: &[u32]) {
        self.plays.lock().retain(|p| !ids.contains(&p.id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Record files in the folder named by `MMK_TEST_RECORDS` (local files, not in the repository): each
    /// fight played to its end shows what it shows once all of it is played, but for skill uses after its
    /// last hit.
    #[test]
    fn saved_fights_are_final_at_their_end() {
        let Some(dir) = std::env::var_os("MMK_TEST_RECORDS") else { return };
        let mut files: Vec<_> = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "mmkr")).collect();
        files.sort();
        assert!(!files.is_empty());
        fn json(v: &impl Serialize) -> serde_json::Value {
            serde_json::to_value(v).unwrap()
        }
        for (i, path) in files.iter().enumerate() {
            let p = Play::open(0, path).unwrap();
            let all = p.events.last().map_or(0.0, |e| e.0 - p.t0);
            let r = Replays::default();
            let id = i as u32;
            let at = |at: f64| (r.view(id, path, at, 1.0, 6).unwrap(), r.detail(id, path, at, 1.0).unwrap());
            let (mut a, c) = at(p.end);
            // All of it played.
            let mut q = Play::open(id, path).unwrap();
            q.advance(all + 1.0);
            let (mut b, d) = (view::meter_view(&q.enc, &q.enc.current, 1.0, 6), view::timeline_detail(&q.enc, &q.enc.current, 1.0));
            for v in [&mut a.view, &mut b] {
                let last = v.duration;
                v.actors.iter_mut().for_each(|a| a.casts.retain(|c| c.0 <= last));
            }
            // Targets that took as much are in no set order (each play keeps its own maps).
            let even = |v: &MeterView| {
                let mut v = json(v);
                v["actors"].as_array_mut().unwrap().iter_mut().for_each(|a| a["targets"].as_array_mut().unwrap().sort_by_key(|t| t.to_string()));
                v
            };
            assert_eq!(even(&a.view), even(&b), "{}", path.display());
            assert_eq!(json(&c), json(&d), "{}", path.display());
            assert_eq!(a.end, p.end);
            eprintln!("{}: end {:.1} of {all:.1}", path.file_name().unwrap().to_string_lossy(), p.end);
        }
    }
}
