//! Capture/decode thread and the views it pushes to the UI.
//!
//! Latency/overhead design:
//! - Npcap runs in immediate mode with a kernel BPF filter on the server source port, so only
//!   the packets we decode are copied to user space, the moment they arrive.
//! - Decoding happens on the capture thread (no queues); only messages we use are decompressed.
//! - The UI gets an event only when numbers changed, so idle costs nothing; with `throttle` on,
//!   at most every `EMIT_MIN`, so a burst of hits is coalesced into one repaint.

use mmk_core::capture;
use mmk_core::msg;
use mmk_core::pcapfile::{self, LINKTYPE_ETHERNET};
use mmk_core::pipeline::Decoder;
pub use mmk_meter::view::unix_now;
pub use mmk_meter::view::{EncounterSummary, meter_view, summaries};
use parking_lot::Mutex;
use serde::Serialize;
use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::AppHandle;

use crate::history::History;
use crate::sysstat::{Sampler, Usage};
use crate::tracker::Tracker;

/// Minimum spacing of meter events (10 Hz). Each is a snapshot of the fight (mostly the end of its
/// timelines, see `web`), so this bounds the work and garbage of the UI as well as how often it repaints.
const EMIT_MIN: Duration = Duration::from_millis(100);
const STATUS_EVERY: Duration = Duration::from_secs(1);

/// Finished fights kept in memory; older ones are read back from disk (`History`) when asked for.
const KEEP_IN_MEMORY: usize = 4;

/// Where packets come from.
#[derive(Clone, Debug)]
pub enum Source {
    /// A network adapter; `record`: also save the raw packets as a .pcap.
    Live { device: String, description: String, record: Option<Recording> },
    /// A recording played at `speed` times its pace, as if live (`MMK_REPLAY`, for measuring and
    /// testing; dev builds only, see the `dev` feature). A folder plays its recordings one after
    /// another, waiting at most `MAX_GAP_SECS` between them.
    #[cfg(feature = "dev")]
    Replay { path: PathBuf, speed: f64 },
}

/// Where live captures are saved, and how many are kept.
#[derive(Clone, Debug)]
pub struct Recording {
    pub dir: PathBuf,
    pub keep: Keep,
}

/// Recordings to keep: those newer than N days, or the newest N files.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Keep {
    Days(u32),
    Count(usize),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "EngineState"))]
#[serde(rename_all = "lowercase")]
pub enum State {
    #[default]
    Idle,
    /// Waiting for the game, or for its traffic.
    Waiting,
    Live,
    Error,
}

#[derive(Clone, Debug, Default, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub state: State,
    pub source: String,
    pub error: Option<String>,
    pub packets: u64,
    pub frames: u64,
    pub messages: u64,
    pub flows: usize,
    /// Packets the capture driver dropped, and stream holes skipped.
    pub dropped: u64,
    pub gaps: u64,
    /// Capture→decode latency over the last second, ms.
    pub latency_avg_ms: f64,
    pub latency_max_ms: f64,

    pub usage: Usage,
}

pub struct Engine {
    pub tracker: Arc<Mutex<Tracker>>,
    /// Fights saved to disk; each is saved when it closes and when capture stops.
    pub history: Arc<History>,
    /// Space meter events at least `EMIT_MIN` apart; read on every event, so it applies at once.
    pub throttle: Arc<AtomicBool>,
    /// Chart resolution, ms per timeline entry.
    pub step_ms: Arc<AtomicU32>,
    /// How many of the top actors the live chart draws (Config::chart_actors).
    pub chart_actors: Arc<AtomicU32>,
    running: Mutex<Option<(Arc<AtomicBool>, JoinHandle<()>)>>,
    pub status: Arc<Mutex<Status>>,
    /// Where who-is-who is kept between runs.
    world: PathBuf,
}

/// Older saved worlds are not resumed.
const WORLD_MAX_AGE: Duration = Duration::from_secs(12 * 3600);

/// Write `w` to `path` whole or not at all: a run killed while writing leaves the one before.
fn save_world(path: &std::path::Path, w: &mmk_core::dps::World) {
    let Ok(b) = serde_json::to_vec(w) else { return };
    let tmp = path.with_extension("json.tmp");
    if let Err(e) = std::fs::write(&tmp, b).and_then(|()| std::fs::rename(&tmp, path)) {
        crate::log::warn(format_args!("world: {e}"));
    }
}

impl Engine {
    pub fn new(idle: f64, history: Arc<History>, world: PathBuf) -> Self {
        let mut enc = Tracker::new(idle);
        enc.keep = KEEP_IN_MEMORY;
        enc.number_from(history.next_id());
        enc.set_recording(true);
        let fresh = std::fs::metadata(&world).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|a| a < WORLD_MAX_AGE));
        if let Some(w) = fresh.then(|| std::fs::read(&world).ok()).flatten().and_then(|b| serde_json::from_slice(&b).ok()) {
            enc.resume(w);
        }
        Self {
            world,
            tracker: Arc::new(Mutex::new(enc)),
            history,
            throttle: Arc::new(AtomicBool::new(true)),
            step_ms: Arc::new(AtomicU32::new(1000)),
            chart_actors: Arc::new(AtomicU32::new(mmk_meter::view::TIMELINE_ACTORS as u32)),
            running: Mutex::new(None),
            status: Arc::new(Mutex::new(Status { state: State::Idle, ..Default::default() })),
        }
    }

    pub fn stop(&self) {
        if let Some((stop, h)) = self.running.lock().take() {
            stop.store(true, Ordering::Relaxed);
            let _ = h.join();
            self.save_current();
        }
    }

    /// Save the fight in progress (again, if it goes on later); written by the history's thread.
    pub fn save_current(&self) {
        let current = History::current(&self.tracker.lock());
        self.history.save_current(current);
    }

    /// Stop capturing and save the fight in progress before returning.
    pub fn shutdown(&self) {
        if let Some((stop, h)) = self.running.lock().take() {
            stop.store(true, Ordering::Relaxed);
            let _ = h.join();
        }
        let enc = self.tracker.lock();
        self.history.finish_all(&enc);
        let w = enc.world();
        drop(enc);
        self.history.wait();
        save_world(&self.world, &w);
    }

    pub fn is_running(&self) -> bool {
        self.running.lock().as_ref().is_some_and(|(_, h)| !h.is_finished())
    }

    /// Stop capturing and wait (for the game, or for its traffic); `note` says what for.
    pub fn wait_for_game(&self, app: &AppHandle, note: &str) {
        self.stop();
        let mut s = self.status.lock();
        *s = Status { state: State::Waiting, source: note.into(), ..Default::default() };
        crate::web::emit(app, "status", s.clone());
    }

    pub fn start(&self, app: AppHandle, source: Source, port: u16) {
        // Held from stopping the capture before until the new one is in: two starts at once (the game watch and
        // `dev_replay`, say) would otherwise both spawn, the second overwriting the first's handle and leaving it
        // running unseen, two threads capturing the same packets.
        let mut running = self.running.lock();
        if let Some((stop, h)) = running.take() {
            stop.store(true, Ordering::Relaxed);
            let _ = h.join();
            self.save_current();
        }
        // A replay comes out the same every time: nothing taken over from an earlier run.
        #[cfg(feature = "dev")]
        if matches!(source, Source::Replay { .. }) {
            self.tracker.lock().resume(Default::default());
        }
        let stop = Arc::new(AtomicBool::new(false));
        let ctx = Ctx {
            app,
            stop: stop.clone(),
            enc: self.tracker.clone(),
            history: self.history.clone(),
            throttle: self.throttle.clone(),
            step_ms: self.step_ms.clone(),
            chart_actors: self.chart_actors.clone(),
            status: self.status.clone(),
            port,
            world: self.world.clone(),
        };
        let h = std::thread::Builder::new().name("mmk-capture".into()).spawn(move || ctx.run(source)).expect("spawn capture thread");
        *running = Some((stop, h));
    }
}

struct Ctx {
    app: AppHandle,
    stop: Arc<AtomicBool>,
    enc: Arc<Mutex<Tracker>>,
    history: Arc<History>,
    throttle: Arc<AtomicBool>,
    step_ms: Arc<AtomicU32>,
    chart_actors: Arc<AtomicU32>,
    status: Arc<Mutex<Status>>,
    port: u16,
    /// Where who-is-who is kept: also written as it changes, for a run that does not end normally.
    world: PathBuf,
}

/// Packets for the loop.
enum Packets {
    Live(Capture),
    #[cfg(feature = "dev")]
    Replay(Replay),
}

impl Packets {
    /// The next packet; `Ok(None)` = nothing yet (timeout), keep looping.
    fn next(&mut self) -> Result<Option<(f64, &[u8])>, String> {
        match self {
            Packets::Live(c) => c.next(),
            #[cfg(feature = "dev")]
            Packets::Replay(r) => r.next(),
        }
    }

    /// When a packet stamped `ts` reached us: its stamp, but for a replay, when it was let out.
    fn arrived(&self, ts: f64) -> f64 {
        match self {
            Packets::Live(_) => ts,
            #[cfg(feature = "dev")]
            Packets::Replay(r) => r.start.map_or(ts, |(unix, _)| if r.speed > 0.0 { unix + r.played(ts) / r.speed } else { unix_now() }),
        }
    }

    fn dropped(&self) -> u64 {
        match self {
            Packets::Live(c) => c.dropped(),
            #[cfg(feature = "dev")]
            Packets::Replay(_) => 0,
        }
    }
}

/// A recording played at its pace (times `speed`). Packets keep their times in the recording, so
/// fights, timelines and DPS come out as they were at any speed, dated when they were recorded.
#[cfg(feature = "dev")]
struct Replay {
    /// Recordings still to play after this one.
    files: std::collections::VecDeque<PathBuf>,
    reader: Option<pcapfile::Reader<std::io::BufReader<File>>>,
    /// Times faster than recorded; 0 = as fast as it can.
    speed: f64,
    /// When the first packet was let out (Unix seconds and as an `Instant`), and its time in the recording.
    start: Option<(f64, Instant)>,
    first: f64,
    /// Time in the recordings not waited for: of the gaps between one recording and the next.
    skipped: f64,
    /// Time of the last packet let out, and whether the next comes from another recording.
    last: f64,
    switched: bool,
    /// Time of the last packet let out from earlier recordings: packets of later ones up to it are left out
    /// (recordings made at the same time hold the same packets).
    seen: f64,
    next: Option<(f64, Vec<u8>)>,
    data: Vec<u8>,
}

/// The longest wait between one recording and the next (at the speed played).
#[cfg(feature = "dev")]
const MAX_GAP_SECS: f64 = 2.0;

#[cfg(feature = "dev")]
impl Replay {
    /// `files` one after another, at `speed` times their pace (0 = as fast as it can).
    fn new(mut files: std::collections::VecDeque<PathBuf>, speed: f64) -> Result<Replay, String> {
        let mut r = Replay { files: Default::default(), reader: None, speed, start: None, first: 0.0, skipped: 0.0, last: 0.0, switched: false, seen: f64::MIN, next: None, data: vec![] };
        r.open(&mut files)?;
        r.files = files;
        Ok(r)
    }

    /// Open the first of `files` (taking it out).
    fn open(&mut self, files: &mut std::collections::VecDeque<PathBuf>) -> Result<(), String> {
        let path = files.pop_front().ok_or("沒有錄製檔")?;
        let r = File::open(&path).map(std::io::BufReader::new).and_then(pcapfile::Reader::new).map_err(|e| format!("{}: {e}", path.display()))?;
        if r.linktype != LINKTYPE_ETHERNET {
            return Err(format!("{}: unsupported link type {}", path.display(), r.linktype));
        }
        self.reader = Some(r);
        Ok(())
    }

    fn next(&mut self) -> Result<Option<(f64, &[u8])>, String> {
        while self.next.is_none() {
            let reader = self.reader.as_mut().expect("opened");
            match reader.next_packet().map_err(|e| e.to_string())? {
                Some(p) if p.0 <= self.seen => {}
                Some(p) => self.next = Some(p),
                None if !self.files.is_empty() => {
                    let mut files = std::mem::take(&mut self.files);
                    let opened = self.open(&mut files);
                    self.files = files;
                    opened?;
                    self.switched = true;
                    if self.start.is_some() {
                        self.seen = self.seen.max(self.last);
                    }
                }
                None => {
                    // Played to the end: stay as it is.
                    std::thread::sleep(Duration::from_millis(100));
                    return Ok(None);
                }
            }
        }
        let ts = self.next.as_ref().map_or(0.0, |p| p.0);
        if self.start.is_none() {
            self.start = Some((unix_now(), Instant::now()));
            self.first = ts;
        } else if std::mem::take(&mut self.switched) && self.speed > 0.0 {
            // Hours may lie between two recordings: wait at most MAX_GAP_SECS for the next.
            self.skipped += (ts - self.last - MAX_GAP_SECS * self.speed).max(0.0);
        }
        let (_, at) = self.start.unwrap();
        // Speed 0: as fast as it can.
        let due = at + Duration::from_secs_f64(if self.speed > 0.0 { (self.played(ts)).max(0.0) / self.speed } else { 0.0 });
        let now = Instant::now();
        if due > now {
            std::thread::sleep((due - now).min(Duration::from_millis(20)));
            return Ok(None);
        }
        let (_, data) = self.next.take().unwrap();
        self.data = data;
        self.last = ts;
        Ok(Some((ts, &self.data)))
    }

    /// Recording time from the first packet to `ts`, less what was not waited for.
    fn played(&self, ts: f64) -> f64 {
        ts - self.first - self.skipped
    }
}

/// A live capture, writing every packet to a .pcap file too when recording.
struct Capture {
    live: capture::Live,
    out: Option<pcapfile::Writer<BufWriter<File>>>,
    last_flush: Instant,
}

impl Capture {
    /// The next packet; `Ok(None)` = nothing yet (timeout), keep looping.
    fn next(&mut self) -> Result<Option<(f64, &[u8])>, String> {
        let p = self.live.next_packet()?;
        if let (Some(w), Some((ts, data))) = (self.out.as_mut(), p) {
            if w.write(ts, data).is_err() {
                self.out = None;
            }
        }
        if self.last_flush.elapsed() >= Duration::from_secs(1) {
            self.last_flush = Instant::now();
            if self.out.as_mut().is_some_and(|w| w.flush().is_err()) {
                self.out = None;
            }
        }
        Ok(p)
    }
    fn dropped(&self) -> u64 {
        self.live.dropped()
    }
}

/// Delete recordings beyond `keep`, leaving room for one more when keeping by count.
fn prune(dir: &Path, keep: Keep, now: SystemTime) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut old: Vec<(SystemTime, PathBuf)> =
        rd.filter_map(|e| e.ok()).filter(|e| e.path().extension().is_some_and(|x| x == "pcap")).map(|e| (e.metadata().and_then(|m| m.modified()).unwrap_or(UNIX_EPOCH), e.path())).collect();
    old.sort();
    let doomed: Vec<&PathBuf> = match keep {
        Keep::Days(d) => {
            let cutoff = now - Duration::from_secs(d as u64 * 86_400);
            old.iter().filter(|(t, _)| *t < cutoff).map(|(_, p)| p).collect()
        }
        Keep::Count(n) => old.iter().take((old.len() + 1).saturating_sub(n)).map(|(_, p)| p).collect(),
    };
    for p in doomed {
        let _ = std::fs::remove_file(p);
    }
}

fn open_recording(rec: &Recording, linktype: u32) -> Option<pcapfile::Writer<BufWriter<File>>> {
    std::fs::create_dir_all(&rec.dir).ok()?;
    prune(&rec.dir, rec.keep, SystemTime::now());
    let name = local_stamp(unix_now());
    let f = File::create(rec.dir.join(format!("{name}.pcap"))).ok()?;
    pcapfile::Writer::new(BufWriter::new(f), linktype).ok()
}

fn local(unix: f64) -> windows_sys::Win32::Foundation::SYSTEMTIME {
    use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows_sys::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
    let t = (unix * 1e7) as u64 + 116_444_736_000_000_000;
    let ft = FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 };
    let (mut utc, mut local): (SYSTEMTIME, SYSTEMTIME) = unsafe { (std::mem::zeroed(), std::mem::zeroed()) };
    unsafe {
        FileTimeToSystemTime(&ft, &mut utc);
        SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut local);
    }
    local
}

/// Local time as YYYYMMDD-HHMMSS.
pub(crate) fn local_stamp(unix: f64) -> String {
    let l = local(unix);
    format!("{:04}{:02}{:02}-{:02}{:02}{:02}", l.wYear, l.wMonth, l.wDay, l.wHour, l.wMinute, l.wSecond)
}

/// Local time as YYYY-MM-DD HH:MM:SS.mmm.
pub(crate) fn local_time(unix: f64) -> String {
    let l = local(unix);
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}", l.wYear, l.wMonth, l.wDay, l.wHour, l.wMinute, l.wSecond, l.wMilliseconds)
}

/// Where to append one status line a second (`MMK_STATUS_LOG`, for tools/measure.ps1), read once.
fn status_log() -> Option<&'static PathBuf> {
    static PATH: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    PATH.get_or_init(|| std::env::var_os("MMK_STATUS_LOG").map(PathBuf::from)).as_ref()
}

impl Ctx {
    fn set_error(&self, e: String) {
        crate::log::error(format_args!("capture: {e}"));
        let mut s = self.status.lock();
        s.state = State::Error;
        s.error = Some(e);
        crate::web::emit(&self.app, "status", s.clone());
    }

    fn run(self, source: Source) {
        let name = match &source {
            Source::Live { description, .. } => description.clone(),
            #[cfg(feature = "dev")]
            Source::Replay { path, .. } => format!("重播 {}", path.display()),
        };
        {
            let mut s = self.status.lock();
            *s = Status { state: State::Live, source: name.clone(), ..Default::default() };
        }
        crate::log::info(format_args!("capture: start on {name}"));
        match source {
            Source::Live { device, record, .. } => match capture::Live::open(&device, &format!("tcp src port {}", self.port)) {
                Ok(c) if c.linktype == LINKTYPE_ETHERNET => {
                    let out = record.as_ref().and_then(|rec| open_recording(rec, c.linktype));
                    self.pump(Packets::Live(Capture { live: c, out, last_flush: Instant::now() }))
                }
                Ok(c) => self.set_error(format!("unsupported link type {}", c.linktype)),
                Err(e) => self.set_error(e),
            },
            #[cfg(feature = "dev")]
            Source::Replay { path, speed } => {
                // A folder: its recordings one after another, in name (= time) order.
                let files: std::collections::VecDeque<PathBuf> = match std::fs::read_dir(&path) {
                    Ok(dir) => {
                        let mut f: Vec<PathBuf> = dir.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "pcap")).collect();
                        f.sort();
                        f.into()
                    }
                    Err(_) => [path].into(),
                };
                match Replay::new(files, speed) {
                    Ok(r) => self.pump(Packets::Replay(r)),
                    Err(e) => self.set_error(e),
                }
            }
        }
    }

    fn pump(&self, mut src: Packets) {
        let mut dec = Decoder::new(self.port);
        let mut evs = vec![];
        let mut sampler = Sampler::new();
        let mut dirty = false;
        let mut history_dirty = true;
        let mut last_emit = Instant::now() - EMIT_MIN;
        let mut last_status = Instant::now();
        let (mut frames, mut messages) = (0u64, 0u64);
        let (mut lat_sum, mut lat_n, mut lat_max, mut lat_last) = (0.0f64, 0u32, 0.0f64, 0.0f64);
        while !self.stop.load(Ordering::Relaxed) {
            match src.next() {
                Ok(Some((ts, data))) => {
                    dec.push_ethernet(ts, data, &mut evs);
                    let joined = dec.take_joined();
                    if !joined.is_empty() {
                        let mut enc = self.enc.lock();
                        for f in joined {
                            let c = enc.joined(ts, f);
                            dirty |= c.updated;
                            history_dirty |= c.closed;
                        }
                    }
                    if !evs.is_empty() {
                        let mut enc = self.enc.lock();
                        let mut world = false;
                        for ev in evs.drain(..) {
                            frames += 1;
                            for m in msg::decode(&ev.frame) {
                                messages += 1;
                                let c = enc.handle(ev.ts, Some(ev.flow), &m);
                                dirty |= c.updated;
                                history_dirty |= c.closed;
                                world |= c.world || c.closed;
                            }
                        }
                        let named = enc.take_named();
                        let world = world.then(|| enc.world());
                        let outs = enc.take_records();
                        // Written once the tracker is unlocked: a slow disk does not hold up capturing.
                        let pending = (!outs.is_empty()).then(|| History::pending(outs, &enc));
                        drop(enc);
                        if let Some(p) = pending {
                            self.history.record(p);
                        }
                        if !named.is_empty() {
                            self.history.name_self(named);
                            history_dirty = true;
                        }
                        if let Some(w) = world {
                            save_world(&self.world, &w);
                        }
                        // Kernel timestamp → now.
                        let lat = (unix_now() - src.arrived(ts)) * 1000.0;
                        lat_last = lat;
                        lat_sum += lat;
                        lat_n += 1;
                        lat_max = lat_max.max(lat);
                    }
                }
                Ok(None) => {}
                Err(e) => {
                    self.set_error(e);
                    return;
                }
            }
            self.history.tick();
            // The meter is made only for someone to show it (in the tray with no web clients, nobody does); it
            // waits until then. Saved fights played again are asked for by each viewer, not sent from here.
            let show = dirty && crate::web::meter_wanted();
            if (show || history_dirty) && (!self.throttle.load(Ordering::Relaxed) || last_emit.elapsed() >= EMIT_MIN) {
                let enc = self.enc.lock();
                let v = show.then(|| {
                    let mut v = meter_view(&enc, &enc.current, self.step_ms.load(Ordering::Relaxed) as f64 / 1000.0, self.chart_actors.load(Ordering::Relaxed) as usize);
                    v.decode_ms = lat_last;
                    v
                });
                let hist = history_dirty.then(|| self.history.summaries(summaries(&enc)));
                drop(enc);
                if let Some(v) = v {
                    crate::web::emit_meter(&self.app, v);
                    dirty = false;
                }
                if let Some(h) = hist {
                    crate::web::emit(&self.app, "history", h);
                    history_dirty = false;
                }
                last_emit = Instant::now();
            }
            if last_status.elapsed() >= STATUS_EVERY {
                last_status = Instant::now();
                let usage = sampler.sample();
                let mut s = self.status.lock();
                s.packets = dec.packets;
                s.frames = frames;
                s.messages = messages;
                s.flows = dec.flow_stats().count();
                s.gaps = dec.flow_stats().map(|(_, st)| st.gaps).sum();
                s.dropped = src.dropped();
                s.latency_avg_ms = if lat_n > 0 { lat_sum / lat_n as f64 } else { 0.0 };
                s.latency_max_ms = lat_max;
                s.usage = usage;

                crate::web::emit(&self.app, "status", s.clone());
                if let Some(p) = status_log() {
                    use std::io::Write;
                    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
                        let _ = writeln!(f, "{}", serde_json::to_string(&*s).unwrap_or_default());
                    }
                }
                (lat_sum, lat_n, lat_max) = (0.0, 0, 0.0);
            }
        }
        let mut s = self.status.lock();
        s.state = State::Idle;
        crate::web::emit(&self.app, "status", s.clone());
    }
}

/// Devices that see game traffic within `wait`, probed in parallel.
pub fn detect_devices(port: u16, wait: Duration) -> Result<Vec<capture::Device>, String> {
    let devs: Vec<_> = capture::devices()?
        .into_iter()
        .filter(|d| {
            let s = d.description.to_lowercase();
            !mmk_core::client::SKIP_ADAPTERS.iter().any(|k| s.contains(k))
        })
        .collect();
    let handles: Vec<_> = devs
        .into_iter()
        .map(|d| {
            std::thread::spawn(move || {
                let Ok(mut c) = capture::Live::open(&d.name, &format!("tcp src port {port}")) else { return None };
                let t = Instant::now();
                while t.elapsed() < wait {
                    if let Ok(Some(_)) = c.next_packet() {
                        return Some(d);
                    }
                }
                None
            })
        })
        .collect();
    Ok(handles.into_iter().filter_map(|h| h.join().ok().flatten()).collect())
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_world_is_replaced_whole() {
        let dir = std::env::temp_dir().join(format!("mmk-world-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("world.json");
        let w = |zone| mmk_core::dps::World { zone: Some(zone), ..Default::default() };
        super::save_world(&path, &w(7));
        super::save_world(&path, &w(8));
        let back: mmk_core::dps::World = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(back.zone, Some(8));
        assert!(!path.with_extension("json.tmp").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn local_stamp_format() {
        let s = super::local_stamp(1_796_358_512.0);
        assert_eq!(s.len(), 15);
        assert!(s.starts_with("2026120"), "{s}");
    }

    #[test]
    fn prune_by_count_and_days() {
        use super::{Keep, prune};
        use std::time::{Duration, SystemTime};
        let dir = std::env::temp_dir().join(format!("mmk-prune-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let now = SystemTime::now();
        for (i, age_days) in [10u64, 8, 3, 1, 0].iter().enumerate() {
            let p = dir.join(format!("{i}.pcap"));
            let f = std::fs::File::create(&p).unwrap();
            f.set_modified(now - Duration::from_secs(age_days * 86_400 + 60)).unwrap();
        }
        std::fs::write(dir.join("note.txt"), "x").unwrap();
        let names = || {
            let mut v: Vec<String> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
            v.sort();
            v
        };
        prune(&dir, Keep::Days(7), now);
        assert_eq!(names(), ["2.pcap", "3.pcap", "4.pcap", "note.txt"]);
        // Room for the next file: keeping 2 leaves 1.
        prune(&dir, Keep::Count(2), now);
        assert_eq!(names(), ["4.pcap", "note.txt"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Two recordings made at the same time (one starting later, ending earlier, then a third going on past
    /// the first's end) play every packet once, in order.
    #[cfg(feature = "dev")]
    #[test]
    fn recordings_made_at_the_same_time_play_each_packet_once() {
        let dir = std::env::temp_dir().join(format!("mmk-overlap-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let write = |name: &str, ts: &[u32]| {
            let f = std::fs::File::create(dir.join(name)).unwrap();
            let mut w = mmk_core::pcapfile::Writer::new(std::io::BufWriter::new(f), super::LINKTYPE_ETHERNET).unwrap();
            for &t in ts {
                // Same time, same packet; a few at one time.
                w.write(1_000.0 + t as f64 / 10.0, &t.to_le_bytes()).unwrap();
            }
            w.flush().unwrap();
        };
        write("1.pcap", &[1, 2, 3, 3, 4, 5, 6, 7, 8]);
        write("2.pcap", &[3, 3, 4, 5, 6]);
        write("3.pcap", &[6, 7, 8, 9, 10, 10, 11]);
        let files = ["1.pcap", "2.pcap", "3.pcap"].iter().map(|n| dir.join(n)).collect();
        let mut r = super::Replay::new(files, 0.0).unwrap();
        let mut got = vec![];
        let mut idle = 0;
        while idle < 2 {
            match r.next().unwrap() {
                Some((ts, data)) => got.push((ts, u32::from_le_bytes(data.try_into().unwrap()))),
                None => idle += 1,
            }
        }
        assert_eq!(got.iter().map(|p| p.1).collect::<Vec<_>>(), [1, 2, 3, 3, 4, 5, 6, 7, 8, 9, 10, 10, 11]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
