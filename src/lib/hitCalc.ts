// A hit's damage as a receipt: the base, then each kind of bonus (with the effects and skills behind it), then what
// the game's flags add, then what is left (the target's own factor and the ±5% the game rolls). The numbers come
// from the backend (`HitView.calc`); this only words them.
import type { HitView, StepKind } from '@/types'

export type { CalcSource, CalcStep, HitCalc, StepKind } from '@/types'

export const STEP_NAME: Record<StepKind, string> = {
  atk: '攻擊力加成',
  dmg: '傷害加成',
  taken: '目標受到傷害',
  final: '最終傷害',
  skillBonus: '技能額外倍率',
  crit: '爆擊',
  multiHit: '多段',
  counter: '反擊',
  break: '破防',
  execute: '處決',
  defence: '目標防禦',
  other: '協同加成',
}

/** Words for the game's marks on a hit, in the order shown; unknown ones as they come. */
const TAG_NAME: Record<string, string> = {
  break: '破防',
  broken: '破防中',
  breakExtended: '延長破防',
  killed: '擊殺',
  multiHit: '多段',
  doubleHit: '雙擊',
  powerful: '強擊',
  rapid: '連擊',
  counter: '反擊',
  dot: '持續傷害',
  ice: '冰',
  fire: '火',
  lightning: '雷',
  holy: '聖',
  dark: '暗',
  bleed: '流血',
  poison: '毒',
  soul: '靈魂',
  earth: '地',
  wind: '風',
  water: '水',
}
export const tagName = (t: string) => TAG_NAME[t] ?? t
export const tagsOf = (h: HitView) => (h.tags ?? []).filter((t) => t !== 'crit').sort((a, b) => order(a) - order(b))
const order = (t: string) => {
  const i = Object.keys(TAG_NAME).indexOf(t)
  return i < 0 ? 99 : i
}
export const calcOf = (h: HitView) => h.calc ?? null

/** What a step's kind does with its sources: add them up, or (final damage) multiply. */
export const multiplies = (k: StepKind) => k === 'final'
/** Steps where only the biggest source counts (assumed). */
export const STEP_NOTE: Partial<Record<StepKind, string>> = { other: '只算最大的一個（推論）', taken: '協同類只算最大的一個（推論）' }

/** `×1.36` for a factor, `+36%` for a bonus. */
export const times = (f: number) => `×${f >= 10 ? f.toFixed(1) : f.toFixed(2)}`
export const pct = (v: number) => `${v >= 0 ? '+' : '−'}${trim(Math.abs(v) * 100)}%`
const trim = (x: number) => (Math.round(x * 10) / 10).toString()

/** Skills behind each effect, as the hits' receipts name them: for the effect lists. */
export function effectSkills(hits: HitView[]) {
  const m = new Map<number, number>()
  for (const h of hits) for (const s of calcOf(h)?.steps ?? []) for (const x of s.sources) if (x.key && x.skill !== null && !m.has(x.key)) m.set(x.key, x.skill)
  return m
}
