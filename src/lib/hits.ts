// Why one hit did what it did: what was on its target and on whoever made it then, and what came just before
// it. Plain functions of a fight's hit log (backend `encounter_hits`).
import type { EffectSpan, HitLog, HitView } from '@/types'

/** Seconds before a hit looked at. */
export const BEFORE_SECS = 5
/** Most of what came before a hit listed. */
export const CHAIN_MOST = 12

/** Effects of one name on someone at a hit (several put on by several, say). */
export interface EffectAt {
  key: number
  name: string
  /** Stacks then: of one we put on, if any; else the most. */
  stacks: number
  /** How many were on, and whether we (the player or their pets) put one on. */
  count: number
  mine: boolean
  /** Seconds the longest had been on, and whether one went off within a second after the hit. */
  on: number
  endedBy: boolean
}

/** Stacks of `e` just before the event `seq` (a hit at the same time as a change sees what was before it). */
export function stacksAt(e: EffectSpan, seq: number): number {
  let n = e.stacks[0]?.[1] ?? 0
  for (const [, k, at] of e.stacks) {
    if (at >= seq) break
    n = k
  }
  return n
}

/** Names of effects the game does not show (kept out). */
const HIDDEN = '不顯示'

/** Effects on `entity` when `hit` came (on before it, not yet off), one per name: ours first, then by stacks. */
export function effectsAt(log: HitLog, entity: number, hit: HitView, mine: Set<number>, nameOf: (key: number) => string): EffectAt[] {
  const by = new Map<string, EffectAt>()
  for (const e of log.effects) {
    if (e.entity !== entity || e.fromSeq >= hit.seq || (e.toSeq !== null && e.toSeq <= hit.seq)) continue
    const name = nameOf(e.key)
    if (name.includes(HIDDEN)) continue
    const ours = mine.has(e.caster)
    const n = stacksAt(e, hit.seq)
    const endedBy = e.to !== null && e.to - hit.t <= 1
    const g = by.get(name)
    if (!g) {
      by.set(name, { key: e.key, name, stacks: n, count: 1, mine: ours, on: hit.t - e.from, endedBy })
      continue
    }
    g.stacks = ours && !g.mine ? n : ours === g.mine ? Math.max(g.stacks, n) : g.stacks
    g.mine ||= ours
    g.count++
    g.on = Math.max(g.on, hit.t - e.from)
    g.endedBy ||= endedBy
  }
  return [...by.values()].sort((a, b) => Number(b.mine) - Number(a.mine) || b.stacks - a.stacks || a.name.localeCompare(b.name))
}

/** One thing before a hit: a hit of `who` (on any target) or one of their skill uses. */
export type ChainItem = { dt: number; hit: HitView; use?: undefined } | { dt: number; use: string; hit?: undefined }

/** What `who` did within BEFORE_SECS before `hit`, latest last: hits and (from `uses`) skill uses. */
export function chainBefore(log: HitLog, hit: HitView, uses: { t: number; name: string }[]): ChainItem[] {
  const from = hit.t - BEFORE_SECS
  const out: ChainItem[] = []
  for (const h of log.hits) if (h.seq < hit.seq && h.t >= from) out.push({ dt: h.t - hit.t, hit: h })
  for (const u of uses) if (u.t >= from && u.t <= hit.t) out.push({ dt: u.t - hit.t, use: u.name })
  // Uses before the hits at the same time (a use comes first).
  out.sort((a, b) => a.dt - b.dt || (a.use ? -1 : 0) - (b.use ? -1 : 0))
  return out.slice(-CHAIN_MOST)
}

/** The biggest hit, or null with none. */
export const biggest = (hits: HitView[]): HitView | null => hits.reduce<HitView | null>((m, h) => (!m || h.amount > m.amount ? h : m), null)
