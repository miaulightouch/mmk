//! Every command the UI can call, and whether a page opened from another device may call it.
//!
//! The app's window gets them all (`invoke_handler` in lib.rs); the web view (`web.rs`) serves only the
//! read-only ones. The tests below read lib.rs, web.rs and src/lib/backend.ts and fail when a command is in
//! one place and not in the others, so adding a command means saying here whether viewers get it.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    /// Also served to other devices.
    ReadOnly,
    /// The app's own window only.
    Window,
}

use Access::{ReadOnly, Window};

/// The app's commands, as named in `invoke_handler` (without the module path).
pub const COMMANDS: &[(&str, Access)] = &[
    ("get_config", ReadOnly),
    ("status", ReadOnly),
    ("encounters", ReadOnly),
    ("encounter", ReadOnly),
    ("encounter_detail", ReadOnly),
    ("replay_view", ReadOnly),
    ("replay_detail", ReadOnly),
    ("encounter_hits", ReadOnly),
    ("game_names", ReadOnly),
    ("icons_ready", ReadOnly),
    ("list_devices", Window),
    ("detect_devices", Window),
    ("set_config", Window),
    ("set_prefs", Window),
    ("start_live", Window),
    ("dev_replay", Window),
    ("dev_recordings", Window),
    ("delete_encounters", Window),
    ("export_encounter", Window),
    ("export_record", Window),
    ("open_captures_dir", Window),
    ("has_captures", Window),
    ("web_access", Window),
    ("tailscale_installed", Window),
    ("app_version", Window),
    ("check_update", Window),
    ("update_state", Window),
    ("install_update", Window),
];

/// Commands only the web view has (no window command of that name).
pub const WEB_ONLY: &[&str] = &["web_https"];

pub fn access(cmd: &str) -> Option<Access> {
    COMMANDS.iter().find(|(c, _)| *c == cmd).map(|&(_, a)| a)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// Names inside `generate_handler![...]`, without `#[cfg]` lines and module paths.
    fn handler_names(lib: &str) -> BTreeSet<String> {
        let start = lib.find("generate_handler![").expect("generate_handler! in lib.rs") + "generate_handler![".len();
        // Up to the `])` that closes it (`#[cfg(...)]` lines inside have a `]` of their own).
        let body = &lib[start..start + lib[start..].find("])").unwrap()];
        body.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("#[")).map(|l| l.trim_end_matches(',').rsplit("::").next().unwrap().to_string()).collect()
    }

    /// The `"name" =>` arms of web.rs's `call`.
    fn web_arms(web: &str) -> BTreeSet<String> {
        let start = web.find("async fn call(").expect("fn call in web.rs");
        let body = &web[start..start + web[start..].find("\n}\n").unwrap()];
        body.lines().map(str::trim).filter_map(|l| l.strip_prefix('"').and_then(|l| l.split_once("\" =>")).map(|(n, _)| n.to_string())).collect()
    }

    /// Commands src/lib/backend.ts and src/lib/web.ts call (`call<…>('name'` / `invoke…('name'`).
    fn ui_calls(src: &str) -> BTreeSet<String> {
        let mut v = BTreeSet::new();
        for (i, _) in src.match_indices("('") {
            let before = &src[..i];
            let tail = before.rsplit(|c: char| c.is_whitespace() || c == '(').next().unwrap_or("");
            if !(tail.starts_with("call<") || tail.starts_with("invoke")) {
                continue;
            }
            let rest = &src[i + 2..];
            let name = &rest[..rest.find('\'').unwrap()];
            if name.chars().all(|c| c.is_ascii_lowercase() || c == '_') {
                v.insert(name.to_string());
            }
        }
        v
    }

    fn listed(a: Option<Access>) -> BTreeSet<String> {
        COMMANDS.iter().filter(|&&(_, x)| a.is_none_or(|a| a == x)).map(|(c, _)| c.to_string()).collect()
    }

    #[test]
    fn every_window_command_is_listed() {
        let handler = handler_names(include_str!("lib.rs"));
        assert_eq!(handler, listed(None), "invoke_handler (lib.rs) and COMMANDS (commands.rs) differ");
    }

    #[test]
    fn web_serves_exactly_the_read_only_commands() {
        let mut want = listed(Some(ReadOnly));
        want.extend(WEB_ONLY.iter().map(|s| s.to_string()));
        assert_eq!(web_arms(include_str!("web.rs")), want, "web.rs `call` and the ReadOnly commands differ");
    }

    #[test]
    fn the_ui_calls_only_known_commands() {
        let mut known = listed(None);
        known.extend(WEB_ONLY.iter().map(|s| s.to_string()));
        for f in [include_str!("../../src/lib/backend.ts"), include_str!("../../src/lib/web.ts")] {
            let unknown: Vec<String> = ui_calls(f).difference(&known).cloned().collect();
            assert!(unknown.is_empty(), "the UI calls commands the app does not have: {unknown:?}");
        }
    }

    #[test]
    fn parsers_find_something() {
        assert!(handler_names(include_str!("lib.rs")).len() > 20);
        assert!(web_arms(include_str!("web.rs")).contains("status"));
        assert!(ui_calls(include_str!("../../src/lib/backend.ts")).contains("encounter_hits"));
    }
}
