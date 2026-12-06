//! A hit's damage worked out like a receipt: the base (attack × skill coefficient × enhancement), then each
//! kind of bonus (effects on the attacker and on the target), then what the hit's flags add. Values within
//! one kind add up (factor = 1 + Σ); kinds multiply.
//!
//! The table values come from the game client, through the decoder ([v1::CalcTables]). The constants in [`inferred`]
//! do not: they were fitted to captured fights and are marked so wherever they are used.

use mmk_proto::v1;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// The tables, as worked out from ([v1::CalcTables], in handier shapes).
#[derive(Default, Debug, Clone, PartialEq)]
pub struct CalcData {
    /// What each status effect changes while on, by Buff key: (parameter, value per stack).
    pub buffs: HashMap<u32, Vec<(String, f64)>>,
    /// A skill that puts each of those effects on, by Buff key.
    pub buff_skills: HashMap<u32, u32>,
    /// Attack coefficients by skill key.
    pub coefs: HashMap<u32, Vec<f64>>,
    /// Coefficient multiplier by enhancement grade, by skill key.
    pub enhance: HashMap<u32, HashMap<u32, f64>>,
    /// First coefficient of skill effects, by SkillEffect key.
    pub skill_effects: HashMap<u32, f64>,
    /// Arguments of magic effects, by MagicEffect key.
    pub magic_args: HashMap<u32, Vec<String>>,
    /// Argument text of skills, by skill key.
    pub skill_args: HashMap<u32, String>,
    /// ActorConstants: DamageVariance, StandardDefenceFactor, ExtendBreakEffectMultiplier, CharacterMaxLevel.
    pub variance: f64,
    pub defence: f64,
    pub extend_break: f64,
    pub level_cap: u32,
    /// A monster's defence by level.
    pub armor_scale: HashMap<u32, f64>,
    /// Every effect of skill effects, by SkillEffect key: (coefficient, value, and the two numbers after them).
    pub effect_rows: HashMap<u32, Vec<[f64; 4]>>,
}

impl From<&v1::CalcTables> for CalcData {
    fn from(t: &v1::CalcTables) -> Self {
        Self {
            buffs: t.buffs.iter().map(|(k, v)| (*k, v.params.iter().map(|p| (p.parameter.clone(), p.value)).collect())).collect(),
            buff_skills: t.buff_skills.iter().map(|(k, v)| (*k, *v)).collect(),
            coefs: t.coefs.iter().map(|(k, v)| (*k, v.values.clone())).collect(),
            enhance: t.enhance.iter().map(|(k, v)| (*k, v.by_grade.iter().map(|(g, m)| (*g, *m)).collect())).collect(),
            skill_effects: t.skill_effects.iter().map(|(k, v)| (*k, *v)).collect(),
            magic_args: t.magic_args.iter().map(|(k, v)| (*k, v.values.clone())).collect(),
            skill_args: t.skill_args.iter().map(|(k, v)| (*k, v.clone())).collect(),
            variance: t.variance,
            defence: t.defence,
            extend_break: t.extend_break,
            level_cap: t.level_cap,
            armor_scale: t.armor_scale.iter().map(|(k, v)| (*k, *v)).collect(),
            effect_rows: t.effect_rows.iter().map(|(k, v)| (*k, v.values.chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]).collect())).collect(),
        }
    }
}

/// Hit flags ([mmk_proto::v1::HitFlag]) as bits of `Hit.flags`.
pub(crate) mod flag {
    use mmk_proto::v1::HitFlag as F;

    const fn bit(f: F) -> u64 {
        1 << f as u64
    }
    pub const CRITICAL: u64 = bit(F::Critical);
    pub const ON_BROKEN: u64 = bit(F::OnBroken);
    pub const BREAK: u64 = bit(F::Break);
    pub const SKILL_BREAK: u64 = bit(F::SkillBreak);
    pub const KILLED: u64 = bit(F::Killed);
    pub const DEFAULT_ATTACK: u64 = bit(F::DefaultAttack);
    pub const MULTI_HIT: u64 = bit(F::MultiHit);
    pub const POWERFUL: u64 = bit(F::Powerful);
    pub const RAPID: u64 = bit(F::Rapid);
    pub const ADDITIONAL: u64 = bit(F::Additional);
    pub const NOT_TRIGGERING: u64 = bit(F::NotTriggering);
    pub const COUNTER: u64 = bit(F::Counter);
    pub const DOUBLE: u64 = bit(F::DoubleHit);
    pub const DOT: u64 = bit(F::Dot);
    pub const BREAK_EXTENDED: u64 = bit(F::BreakExtended);
    pub const ELEMENTS: [(u64, &str); 8] = [
        (bit(F::Bleed), "bleed"),
        (bit(F::Dark), "dark"),
        (bit(F::Fire), "fire"),
        (bit(F::Holy), "holy"),
        (bit(F::Ice), "ice"),
        (bit(F::Lightning), "lightning"),
        (bit(F::Poison), "poison"),
        (bit(F::Soul), "soul"),
    ];
}

/// Fitted to captured frost-mage fights (about 25,000 hits of our own); not from the client's tables.
mod inferred {
    /// A critical hit's multiplier (crit damage stats not counted).
    pub const CRIT: f64 = 2.40;
    pub const MULTI_HIT: f64 = 1.13;
    /// 1.04–1.09 seen.
    pub const COUNTER: f64 = 1.06;
    /// On a broken target: 1.9–2.0 seen, likely per monster.
    pub const BREAK: f64 = 1.95;
    /// Least hits on a monster kind to tell its own factor from.
    pub const TARGET_MIN_HITS: usize = 5;
}

/// IceMage_MarkOfWinter: one skill key for the icicle's tick, the shatter, and the execute.
const MARK_OF_WINTER: u32 = 604957820;
/// SkillEffect IceMage_Mark_Of_Icicle_Damage, and the MagicEffect that plays it with its multiplier.
const ICICLE_EFFECT: u32 = 192931475;
const ICICLE_MAGIC: u32 = 899518079;
/// IceMage_FrozenOrb_Tier2A hits with the coefficient of SkillEffect IceMage_FrozenOrb_Tier2A_Explosion
/// (the skill row's own is 1; the link between the two is inferred).
const EXPLOSIONS: [(u32, u32); 1] = [(1340397732, 1010132216)];
/// IceMage_BreakExtend, and the season-2 slot module that powers it up: MagicEffect / SkillEffect
/// S2_IceMage_Slot03_BreakExtend_Single (UseSkill when the skill is in IceMage_BreakExtend). Its second effect's
/// value is taken as the hit's multiplier, and its last number as the one on a break-extended hit (both inferred:
/// they match the captures, the client does not say how the server uses them).
const BREAK_EXTEND: u32 = 1188939996;
const BREAK_EXTEND_MODULE: u32 = 1491325583;

/// In the order steps are listed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum StepKind {
    /// Attack power bonuses.
    Atk,
    /// Damage dealt bonuses.
    Dmg,
    /// Damage taken by the target.
    Taken,
    /// Final damage multipliers (each multiplies).
    Final,
    /// A skill's own extra multiplier, from a skill effect that powers it up.
    SkillBonus,
    Crit,
    MultiHit,
    Counter,
    Break,
    Execute,
    /// The target's defence power.
    Defence,
    /// Synergy damage bonuses (the largest counts), flat attack power, …
    Other,
}

/// One effect behind a step.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct CalcSource {
    /// Buff table key (0: none).
    pub key: u32,
    /// A skill that puts it on.
    pub skill: Option<u32>,
    pub stacks: u32,
    /// What it adds (per stack × stacks).
    pub value: f64,
    /// On the target rather than on the attacker.
    pub on_target: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct CalcStep {
    pub kind: StepKind,
    pub factor: f64,
    /// From fitted constants or an assumed rule, not from the tables.
    pub inferred: bool,
    pub sources: Vec<CalcSource>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct HitCalc {
    /// The attacker's attack power when they came into view.
    pub attack: f64,
    /// Skill coefficient, and its enhancement multiplier.
    pub coef: f64,
    pub enhance: f64,
    /// attack × coef × enhance.
    pub base: f64,
    pub steps: Vec<CalcStep>,
    /// base × every step's factor.
    pub predicted: f64,
    /// The target's defence power, when the defence step could be worked out from it.
    #[serde(default)]
    pub defence: Option<u64>,
    /// What is not known, as one factor: the median of actual / predicted over our hits in this fight, kills
    /// left out. With the target's defence known that is over all hits whose target's defence is known;
    /// otherwise (defence and all) over our hits on that kind of monster. Inferred.
    pub target: Option<f64>,
    /// actual / (predicted × target): what is left, the game's ±variance included.
    pub rest: f64,
    /// Known gaps, in words.
    pub missing: Vec<String>,
}

/// The hit flags as words (none for those that do not show).
pub fn tags(flags: u64) -> Vec<String> {
    let mut t: Vec<String> = [
        (flag::CRITICAL, "crit"),
        (flag::BREAK | flag::SKILL_BREAK, "break"),
        (flag::ON_BROKEN, "broken"),
        (flag::BREAK_EXTENDED, "breakExtended"),
        (flag::KILLED, "killed"),
        (flag::MULTI_HIT, "multiHit"),
        (flag::DOUBLE, "doubleHit"),
        (flag::POWERFUL, "powerful"),
        (flag::RAPID, "rapid"),
        (flag::COUNTER, "counter"),
        (flag::DOT, "dot"),
    ]
    .into_iter()
    .filter(|(f, _)| flags & f != 0)
    .map(|(_, n)| n.to_string())
    .collect();
    t.extend(flag::ELEMENTS.iter().filter(|(f, _)| flags & f != 0).map(|(_, n)| n.to_string()));
    t
}

/// What a hit is worked out from.
pub(crate) struct HitIn<'a> {
    pub skill: u32,
    pub flags: u64,
    /// Attack power of whoever dealt it.
    pub attack: Option<u64>,
    /// Defence power of the target.
    pub defence: Option<u64>,
    /// Enhancement grades of our skills, and the skill buttons (by skill key) to find a grade by.
    pub grades: &'a HashMap<u32, u32>,
    pub slots: &'a HashMap<u32, String>,
    /// Effects on the attacker and on the target: (Buff key, stacks), each key once.
    pub on_self: &'a [(u32, u32)],
    pub on_target: &'a [(u32, u32)],
}

/// The hit worked out, without the target's factor (`target` none, `rest` against `predicted`); none when
/// something it needs is not known (attack power, skill coefficient).
pub(crate) fn work_out(d: &CalcData, h: &HitIn, actual: u64) -> Option<HitCalc> {
    let attack = h.attack? as f64;
    let mut missing: Vec<String> = vec![];
    let execute = h.skill == MARK_OF_WINTER && h.flags & flag::KILLED != 0;
    let coef = if h.skill == MARK_OF_WINTER {
        missing.push("冰錐印記另有約 ×1.2 未解".into());
        if h.flags & (flag::ADDITIONAL | flag::NOT_TRIGGERING) == flag::ADDITIONAL | flag::NOT_TRIGGERING {
            // The icicle's tick: the skill effect's coefficient × the multiplier the magic effect plays it with.
            let m = d.magic_args.get(&ICICLE_MAGIC)?.get(1)?.trim().parse::<f64>().ok()?;
            d.skill_effects.get(&ICICLE_EFFECT)? * m
        } else {
            let m = arg(d.skill_args.get(&MARK_OF_WINTER)?, "shattering_multiplier")?;
            d.coefs.get(&MARK_OF_WINTER)?.first()? * m
        }
    } else if let Some(&(_, e)) = EXPLOSIONS.iter().find(|x| x.0 == h.skill) {
        missing.push("以爆炸效果的係數計（推論）".into());
        *d.skill_effects.get(&e)?
    } else {
        let c = d.coefs.get(&h.skill)?;
        if c.len() > 1 {
            missing.push("技能有多個係數，取第一個".into());
        }
        *c.first()?
    };
    if coef <= 0.0 {
        return None;
    }
    if h.flags & flag::DEFAULT_ATTACK != 0 {
        missing.push("基本攻擊各段係數共用一個 id".into());
    }
    if h.flags & flag::KILLED != 0 && !execute {
        missing.push("擊殺的一擊可能被剩餘體力截斷".into());
    }
    let enhance = match d.enhance.get(&h.skill) {
        // Not enhanced.
        None => 1.0,
        Some(by) => match grade(h) {
            Some(0) => 1.0,
            Some(g) => match by.get(&g) {
                Some(&m) => m,
                None => {
                    missing.push(format!("強化等級 {g} 不在表中，以 ×1 計"));
                    1.0
                }
            },
            None => {
                missing.push("強化等級未知，以 ×1 計".into());
                1.0
            }
        },
    };
    let base = attack * coef * enhance;

    let mut kinds: Vec<(StepKind, Vec<CalcSource>)> = vec![];
    let mut add = |kind: StepKind, s: CalcSource| match kinds.iter_mut().find(|k| k.0 == kind) {
        Some(k) => k.1.push(s),
        None => kinds.push((kind, vec![s])),
    };
    let src = |key: u32, stacks: u32, value: f64, on_target: bool| CalcSource { key, skill: d.buff_skills.get(&key).copied(), stacks, value: round(value, 6), on_target };
    for &(key, stacks) in h.on_self {
        for (p, v) in d.buffs.get(&key).into_iter().flatten() {
            let v = v * stacks as f64;
            match p.as_str() {
                "AttackPowerMultiplier" => add(StepKind::Atk, src(key, stacks, v, false)),
                // Flat attack power, as a share of the attack power.
                "AttackPower" => add(StepKind::Atk, src(key, stacks, v / attack, false)),
                "DamageMultiplier" => add(StepKind::Dmg, src(key, stacks, v, false)),
                "MultiplicativeDamageAmplification" => add(StepKind::Final, src(key, stacks, v, false)),
                "SynergyAttackDamageAmplification" => add(StepKind::Other, src(key, stacks, v, false)),
                _ => {}
            }
        }
    }
    let mut synergy_taken = vec![];
    for &(key, stacks) in h.on_target {
        for (p, v) in d.buffs.get(&key).into_iter().flatten() {
            let v = v * stacks as f64;
            match p.as_str() {
                "TakenDamageAmplification" => add(StepKind::Taken, src(key, stacks, v, true)),
                "SynergyTakenDamageAmplification" => {
                    synergy_taken.push(key);
                    add(StepKind::Taken, src(key, stacks, v, true))
                }
                _ => {}
            }
        }
    }
    kinds.sort_by_key(|k| k.0);
    let mut steps: Vec<CalcStep> = kinds
        .into_iter()
        .map(|(kind, sources)| {
            let sum = |f: &dyn Fn(&CalcSource) -> bool| sources.iter().filter(|s| f(s)).map(|s| s.value).sum::<f64>();
            let max = |f: &dyn Fn(&CalcSource) -> bool| sources.iter().filter(|s| f(s)).map(|s| s.value).fold(0.0, f64::max);
            let (factor, inferred) = match kind {
                StepKind::Final => (sources.iter().map(|s| 1.0 + s.value).product(), false),
                // Synergy bonuses: only the largest counts (assumed).
                StepKind::Other => (1.0 + max(&|_| true), true),
                StepKind::Taken if !synergy_taken.is_empty() => {
                    let syn = |s: &CalcSource| synergy_taken.contains(&s.key);
                    (1.0 + sum(&|s| !syn(s)) + max(&syn), true)
                }
                _ => (1.0 + sum(&|_| true), false),
            };
            CalcStep { kind, factor: round(factor, 6), inferred, sources }
        })
        .collect();
    if h.skill == BREAK_EXTEND {
        match d.effect_rows.get(&BREAK_EXTEND_MODULE).and_then(|e| e.get(1)).filter(|e| e[1] > 0.0) {
            Some(e) => {
                let extended = h.flags & flag::BREAK_EXTENDED != 0 && e[3] > 0.0;
                let factor = if extended { e[1] * e[3] } else { e[1] };
                let value = round(factor - 1.0, 6);
                steps.push(CalcStep {
                    kind: StepKind::SkillBonus,
                    factor: round(factor, 6),
                    inferred: true,
                    sources: vec![CalcSource { key: BREAK_EXTEND_MODULE, skill: Some(BREAK_EXTEND), stacks: 1, value, on_target: false }],
                });
            }
            None => missing.push("冰錐枷鎖的季節模組倍率未讀到".into()),
        }
    }
    let mut flagged = |on: bool, kind: StepKind, factor: f64| {
        if on {
            steps.push(CalcStep { kind, factor, inferred: true, sources: vec![] });
        }
    };
    flagged(h.flags & flag::CRITICAL != 0, StepKind::Crit, inferred::CRIT);
    flagged(h.flags & flag::MULTI_HIT != 0, StepKind::MultiHit, inferred::MULTI_HIT);
    flagged(h.flags & flag::COUNTER != 0, StepKind::Counter, inferred::COUNTER);
    flagged(h.flags & flag::ON_BROKEN != 0, StepKind::Break, inferred::BREAK);
    let def = defence_factor(d, h.defence);
    match (def, execute) {
        // The execute ignores defence.
        (Some(_), true) => missing.push("處決視為無視防禦（推論）".into()),
        (Some(f), false) => flagged(true, StepKind::Defence, round(f, 6)),
        (None, true) if d.defence > 0.0 => {
            // Taken back out of the target's factor at the standard defence.
            flagged(true, StepKind::Execute, round(1.0 / d.defence, 6));
            missing.push("處決無視防禦：以標準防禦係數還原，重甲怪會偏低".into());
        }
        _ => {}
    }
    let predicted = base * steps.iter().map(|s| s.factor).product::<f64>();
    let rest = if predicted > 0.0 { actual as f64 / predicted } else { 0.0 };
    Some(HitCalc {
        attack,
        coef: round(coef, 6),
        enhance: round(enhance, 6),
        base: round(base, 2),
        steps,
        predicted: round(predicted, 2),
        defence: def.and(h.defence),
        target: None,
        rest: round(rest, 4),
        missing,
    })
}

/// What is left of a hit after the target's defence def: K / (K + def), where K is the defence that takes
/// off StandardDefenceFactor (a half): ArmorScale at the highest character level, scaled by that factor
/// (K = S·f / (1 − f), so S at f = ½). The client does not work out damage, so the curve is inferred:
/// - Across all captures: 4.7% spread over monster kinds.
/// - Controlled test (solo abyss runs, same gear, our hits grouped by identical skill, flags and buffs, so only
///   the target's defence changes): relative to defence 8283, the hits come out at 0.920 / 0.791 / 0.683 for
///   9939 / 13252 / 16566, and this curve gives 0.918 / 0.789 / 0.692. A free K fits 10450 (10150–10800).
/// - That data does not tell this curve from 0.5^(def / 14700): over 8283–16566 both fit as well. Only this one
///   has K from the tables.
/// - The abyss bosses at 15903 (Gigant, Scarab Lord, Lightning Controller) come out a further ×0.91 lower,
///   alone or in a party. No buff or appear field explains it, so it is not a step and stays in the hit's rest.
fn defence_factor(d: &CalcData, def: Option<u64>) -> Option<f64> {
    let def = def? as f64;
    let s = *d.armor_scale.get(&d.level_cap)?;
    let f = d.defence;
    if s <= 0.0 || !(0.0..1.0).contains(&f) || f == 0.0 {
        return None;
    }
    let k = s * f / (1.0 - f);
    Some(k / (k + def))
}

/// Grade of the hit's skill: its own, or else the one of the skills on its button when they share one.
fn grade(h: &HitIn) -> Option<u32> {
    if let Some(&g) = h.grades.get(&h.skill) {
        return Some(g);
    }
    let slot = h.slots.get(&h.skill)?;
    let mut on: Vec<u32> = h.grades.iter().filter(|(k, _)| h.slots.get(k) == Some(slot)).map(|(_, &g)| g).collect();
    on.sort_unstable();
    on.dedup();
    (on.len() == 1).then(|| on[0])
}

/// Whether the hit counts toward its target's factor.
pub(crate) fn sets_target(flags: u64) -> bool {
    flags & flag::KILLED == 0
}

/// `name: value` from a skill's argument text.
fn arg(text: &str, name: &str) -> Option<f64> {
    text.split(',').find_map(|kv| {
        let (k, v) = kv.split_once(':')?;
        (k.trim() == name).then(|| v.trim().parse().ok()).flatten()
    })
}

pub(crate) fn round(v: f64, places: i32) -> f64 {
    let m = 10f64.powi(places);
    (v * m).round() / m
}

/// Each hit's target factor and what is left after it: the median of actual / predicted over the hits that
/// count toward it ([`sets_target`]), with enough of them. Hits with their target's defence worked out share
/// one; the others have one per target kind (kind, which then stands for the defence too).
pub(crate) fn set_targets(hits: &mut [(u64, u64, u64, Option<HitCalc>)]) {
    // One group for those with the defence worked out.
    let group = |kind: u64, c: &HitCalc| if c.defence.is_some() { None } else { Some(kind) };
    let mut by: HashMap<Option<u64>, Vec<f64>> = HashMap::new();
    for (kind, actual, flags, c) in hits.iter() {
        if let Some(c) = c.as_ref().filter(|c| c.predicted > 0.0 && sets_target(*flags)) {
            by.entry(group(*kind, c)).or_default().push(*actual as f64 / c.predicted);
        }
    }
    let median: HashMap<Option<u64>, f64> = by
        .into_iter()
        .filter(|(_, v)| v.len() >= inferred::TARGET_MIN_HITS)
        .map(|(k, mut v)| {
            v.sort_by(f64::total_cmp);
            let n = v.len();
            (k, if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 })
        })
        .collect();
    for (kind, actual, _, c) in hits.iter_mut() {
        if let Some(c) = c {
            c.target = median.get(&group(*kind, c)).map(|&m| round(m, 4));
            let p = c.predicted * c.target.unwrap_or(1.0);
            c.rest = if p > 0.0 { round(*actual as f64 / p, 4) } else { 0.0 };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data() -> CalcData {
        let mut d = CalcData { defence: 0.5, variance: 0.05, ..Default::default() };
        d.coefs.insert(7, vec![2.0]);
        d.coefs.insert(MARK_OF_WINTER, vec![0.75]);
        d.skill_args.insert(MARK_OF_WINTER, "shattering_hp_ratio: 0.2, shattering_multiplier: 15".into());
        d.skill_effects.insert(ICICLE_EFFECT, 1.0);
        d.magic_args.insert(ICICLE_MAGIC, vec!["IceMage_Mark_Of_Icicle_Damage".into(), "0.5".into(), "Owner".into()]);
        d.enhance.insert(7, HashMap::from([(20, 1.68)]));
        d.buffs.insert(100, vec![("DamageMultiplier".into(), 0.04)]);
        d.buffs.insert(101, vec![("DamageMultiplier".into(), 0.014)]);
        d.buffs.insert(102, vec![("TakenDamageAmplification".into(), 0.1)]);
        d.buffs.insert(103, vec![("SynergyAttackDamageAmplification".into(), 0.15)]);
        d.buff_skills.insert(100, 55);
        d
    }

    #[test]
    fn a_hit_as_a_receipt() {
        let d = data();
        let grades = HashMap::from([(9, 20)]);
        let slots = HashMap::from([(7, "4".to_string()), (9, "4".to_string())]);
        let h = HitIn { skill: 7, flags: flag::CRITICAL, attack: Some(1000), defence: None, grades: &grades, slots: &slots, on_self: &[(100, 5), (101, 10), (103, 1)], on_target: &[(102, 1)] };
        let c = work_out(&d, &h, 20_000).unwrap();
        assert_eq!((c.coef, c.enhance, c.base), (2.0, 1.68, 3360.0));
        let kinds: Vec<(StepKind, f64, bool)> = c.steps.iter().map(|s| (s.kind, s.factor, s.inferred)).collect();
        assert_eq!(kinds, vec![(StepKind::Dmg, 1.34, false), (StepKind::Taken, 1.1, false), (StepKind::Other, 1.15, true), (StepKind::Crit, 2.4, true)]);
        assert_eq!(c.steps[0].sources[0], CalcSource { key: 100, skill: Some(55), stacks: 5, value: 0.2, on_target: false });
        assert_eq!(c.predicted, round(3360.0 * 1.34 * 1.15 * 1.1 * 2.4, 2));
        assert!(c.missing.is_empty());
        // No attack power known: nothing to work out.
        assert!(work_out(&d, &HitIn { attack: None, ..h }, 1).is_none());
    }

    #[test]
    fn mark_of_winter_kinds() {
        let d = data();
        let (none, no_slots) = (HashMap::new(), HashMap::new());
        let hit = |flags| HitIn { skill: MARK_OF_WINTER, flags, attack: Some(1000), defence: None, grades: &none, slots: &no_slots, on_self: &[], on_target: &[] };
        let icicle = work_out(&d, &hit(flag::ADDITIONAL | flag::NOT_TRIGGERING), 400).unwrap();
        assert_eq!(icicle.coef, 0.5);
        let shatter = work_out(&d, &hit(0), 9000).unwrap();
        assert_eq!(shatter.coef, 11.25);
        let execute = work_out(&d, &hit(flag::KILLED), 9000).unwrap();
        assert_eq!(execute.steps.last().map(|s| (s.kind, s.factor)), Some((StepKind::Execute, 2.0)));
        assert!(shatter.missing.iter().any(|m| m.contains("×1.2")));
        // With the target's defence known: no execute step, and the others take the defence off.
        let d = with_armor(data());
        let def = |flags| HitIn { defence: Some(10328), ..hit(flags) };
        let execute = work_out(&d, &def(flag::KILLED), 9000).unwrap();
        assert!(execute.steps.is_empty() && execute.defence == Some(10328));
        let shatter = work_out(&d, &def(0), 9000).unwrap();
        assert_eq!(shatter.steps.last().map(|s| (s.kind, s.factor)), Some((StepKind::Defence, 0.5)));
        assert_eq!(shatter.defence, Some(10328));
    }

    fn with_armor(mut d: CalcData) -> CalcData {
        d.level_cap = 85;
        d.armor_scale.insert(85, 10328.0);
        d
    }

    #[test]
    fn defence_curve() {
        let d = with_armor(data());
        assert_eq!(defence_factor(&d, Some(0)), Some(1.0));
        assert_eq!(defence_factor(&d, Some(10328)), Some(0.5));
        assert!((defence_factor(&d, Some(15903)).unwrap() - 10328.0 / 26231.0).abs() < 1e-12);
        assert_eq!(defence_factor(&d, None), None);
        // No scale for the level cap: not worked out.
        assert_eq!(defence_factor(&CalcData { level_cap: 80, ..d }, Some(1)), None);
    }

    #[test]
    fn break_extend_module() {
        let mut d = data();
        d.coefs.insert(BREAK_EXTEND, vec![6.0]);
        let (none, no_slots) = (HashMap::new(), HashMap::new());
        let hit = |flags| HitIn { skill: BREAK_EXTEND, flags, attack: Some(1000), defence: None, grades: &none, slots: &no_slots, on_self: &[], on_target: &[] };
        assert_eq!(work_out(&d, &hit(0), 1).unwrap().missing, vec!["冰錐枷鎖的季節模組倍率未讀到".to_string()]);
        d.effect_rows.insert(BREAK_EXTEND_MODULE, vec![[6.0, 0.0, 0.0, 0.0], [0.0, 1.8, 3.0, 0.85]]);
        let step = |flags| work_out(&d, &hit(flags), 1).unwrap().steps.into_iter().find(|s| s.kind == StepKind::SkillBonus).map(|s| (s.factor, s.inferred, s.sources[0].key));
        assert_eq!(step(0), Some((1.8, true, BREAK_EXTEND_MODULE)));
        assert_eq!(step(flag::BREAK_EXTENDED), Some((1.53, true, BREAK_EXTEND_MODULE)));
    }

    #[test]
    fn grade_by_button_and_unknown() {
        let d = data();
        let grades = HashMap::from([(9, 20)]);
        let slots = HashMap::from([(7, "4".to_string()), (9, "4".to_string())]);
        let h = HitIn { skill: 7, flags: 0, attack: Some(1000), defence: None, grades: &grades, slots: &slots, on_self: &[], on_target: &[] };
        assert_eq!(work_out(&d, &h, 1).unwrap().enhance, 1.68);
        let none = HashMap::new();
        let c = work_out(&d, &HitIn { grades: &none, ..h }, 1).unwrap();
        assert_eq!(c.enhance, 1.0);
        assert_eq!(c.missing, vec!["強化等級未知，以 ×1 計".to_string()]);
    }

    #[test]
    fn target_factor_is_the_median() {
        let c = |p: f64| Some(HitCalc { attack: 1.0, coef: 1.0, enhance: 1.0, base: p, steps: vec![], predicted: p, defence: None, target: None, rest: 0.0, missing: vec![] });
        let mut hits: Vec<(u64, u64, u64, Option<HitCalc>)> = (1..=5).map(|i| (1, 100 * i, 0, c(200.0))).collect();
        hits.push((1, 1000, flag::KILLED, c(200.0)));
        hits.push((2, 50, 0, c(100.0)));
        set_targets(&mut hits);
        assert_eq!(hits[0].3.as_ref().unwrap().target, Some(1.5));
        assert_eq!(hits[0].3.as_ref().unwrap().rest, round(100.0 / 300.0, 4));
        assert_eq!(hits[5].3.as_ref().unwrap().target, Some(1.5));
        assert_eq!(hits[6].3.as_ref().unwrap().target, None);
        assert_eq!(hits[6].3.as_ref().unwrap().rest, 0.5);
        // With the defence worked out, hits on any kind share one (kind 3's single hit takes it too).
        let with_def = |p: f64| c(p).map(|c| HitCalc { defence: Some(1), ..c });
        let mut hits: Vec<(u64, u64, u64, Option<HitCalc>)> = (1..=4).map(|i| (2, 100 * i, 0, with_def(100.0))).collect();
        hits.push((3, 500, 0, with_def(100.0)));
        hits.push((1, 50, 0, c(100.0)));
        set_targets(&mut hits);
        assert_eq!(hits[4].3.as_ref().unwrap().target, Some(3.0));
        assert_eq!(hits[0].3.as_ref().unwrap().target, Some(3.0));
        assert_eq!(hits[5].3.as_ref().unwrap().target, None);
    }

    #[test]
    fn flag_words() {
        assert_eq!(tags(flag::CRITICAL | flag::MULTI_HIT | flag::ELEMENTS[4].0 | flag::ON_BROKEN), vec!["crit", "broken", "multiHit", "ice"]);
    }
}
