//! MMK's settings (`config.json`) and the UI's preferences kept with them.
use crate::engine::Keep;
use crate::log;
use serde::{Deserialize, Serialize};
use std::path::Path;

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

pub(crate) fn step_ms(step: f64) -> u32 {
    (step.clamp(0.1, 1.0) * 1000.0).round() as u32
}

impl Config {
    /// Every number within the range the settings page allows; a recordings folder that is not an absolute path left out.
    pub(crate) fn clamped(mut self) -> Self {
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

    pub(crate) fn keep(&self) -> Keep {
        match self.capture_limit_by {
            LimitBy::Days => Keep::Days(self.capture_days.max(1)),
            LimitBy::Count => Keep::Count(self.capture_count.max(1) as usize),
        }
    }
}

/// The saved settings. A value that cannot be read (of another type, from another version) falls back
/// to its default alone, keeping the others; a file that cannot be read at all is set aside as
/// `config.json.bad` rather than written over.
pub(crate) fn load_config(path: &Path) -> Config {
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
