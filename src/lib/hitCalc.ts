// A hit's damage as a receipt: the base, then each kind of bonus (with the effects and skills behind it), then what
// the game's flags add, then what is left (the target's own factor and the ±5% the game rolls). The numbers come
// from the backend (`HitView.calc`); this only words them.
import type { HitView } from '@/types'

export type StepKind = 'atk' | 'dmg' | 'taken' | 'final' | 'crit' | 'multiHit' | 'counter' | 'break' | 'execute' | 'other'
export interface CalcSource {
  key: number
  skill: number | null
  stacks: number
  value: number
  onTarget: boolean
}
export interface CalcStep {
  kind: StepKind
  factor: number
  inferred: boolean
  sources: CalcSource[]
}
export interface HitCalc {
  attack: number
  coef: number
  enhance: number
  base: number
  steps: CalcStep[]
  predicted: number
  target: number | null
  rest: number
  missing: string[]
}
/** A hit with what the backend adds to it (older records have none of it). */
export type HitMore = HitView & { tags?: string[]; absorbed?: number; calc?: HitCalc | null }

export const STEP_NAME: Record<StepKind, string> = {
  atk: '攻擊力加成',
  dmg: '傷害加成',
  taken: '目標受到傷害',
  final: '最終傷害',
  crit: '爆擊',
  multiHit: '多段',
  counter: '反擊',
  break: '破防',
  execute: '處決',
  other: '其他',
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
  earth: '地',
  wind: '風',
  water: '水',
}
export const tagName = (t: string) => TAG_NAME[t] ?? t
export const tagsOf = (h: HitView) => ((h as HitMore).tags ?? []).filter((t) => t !== 'crit').sort((a, b) => order(a) - order(b))
const order = (t: string) => {
  const i = Object.keys(TAG_NAME).indexOf(t)
  return i < 0 ? 99 : i
}
export const calcOf = (h: HitView) => (h as HitMore).calc ?? null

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
