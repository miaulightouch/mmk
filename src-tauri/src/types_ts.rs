//! TypeScript declarations of what the app sends to the UI (src/types.ts), made from the Rust types.
//! `npm run types` writes the file (then formats it); CI checks it is up to date (`npm run types:check`).
use std::path::PathBuf;
use ts_rs::{Config, TS};

use crate::engine::{State, Status};
use crate::replay::ReplayFrame;
use crate::sysstat::Usage;
use crate::update::UpdateState;
use crate::web::{Access, AccessUrl, Update};
use crate::{CloseAction, Config as AppConfig, DeviceInfo, LimitBy, Prefs};
use mmk_core::gamedata::Names as GameNames;
use mmk_meter::calc::{CalcSource, CalcStep, HitCalc, StepKind};
use mmk_meter::hits::{EffectSpan, HitLog, HitView};
use mmk_meter::view::{ActorKind, ActorSeries, ActorView, EncounterSummary, MeterView, SkillSeries, SkillView, TimelineDetail};

const HEADER: &str = "// Shapes of what the backend sends, generated from the Rust types (src-tauri/src/types_ts.rs).\n// Do not edit: change the Rust types and run `npm run types`.\n";

fn generate() -> String {
    // 64-bit ids and sums arrive as JSON numbers, which JSON.parse makes JS numbers (not bigint).
    let cfg = Config::new().with_large_int("number");
    let mut out = String::from(HEADER);
    macro_rules! decl {
        ($($t:ty),* $(,)?) => {$(
            out.push('\n');
            if let Some(docs) = <$t as TS>::docs() {
                out.push_str(&docs);
            }
            out.push_str("export ");
            out.push_str(&<$t as TS>::decl(&cfg));
            out.push('\n');
        )*};
    }
    decl!(
        SkillView,
        ActorKind,
        ActorView,
        MeterView,
        Update,
        SkillSeries,
        ActorSeries,
        TimelineDetail,
        EncounterSummary,
        HitView,
        HitCalc,
        CalcStep,
        StepKind,
        CalcSource,
        EffectSpan,
        HitLog,
        Usage,
        State,
        Status,
        AppConfig,
        Prefs,
        LimitBy,
        CloseAction,
        Access,
        AccessUrl,
        DeviceInfo,
        GameNames,
        UpdateState,
        ReplayFrame,
    );
    out
}

/// Run by `npm run types`.
#[test]
#[ignore]
fn write_types_ts() {
    std::fs::write(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../src/types.ts"), generate()).unwrap();
}
