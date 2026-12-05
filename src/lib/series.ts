// Time series helpers shared by the charts.
import { dur } from '@/lib/format'

/** Per-second rates (`scale` = points per second), each averaged with the k - 1 before it; the first second counts as a whole one. */
export function smooth(tl: number[], k: number, scale: number) {
  const out = new Array<number>(tl.length)
  let sum = 0
  for (let i = 0; i < tl.length; i++) {
    sum += tl[i]!
    if (i >= k) sum -= tl[i - k]!
    out[i] = (sum / Math.min(k, Math.max(i + 1, Math.round(scale)))) * scale
  }
  return out
}

/** Critical hit rate per point over the last k points; NaN where there were no hits. */
export function critRate(tl: [number, number][], k: number) {
  const out = new Array<number>(tl.length)
  let hits = 0,
    crits = 0
  for (let i = 0; i < tl.length; i++) {
    hits += tl[i]![0]
    crits += tl[i]![1]
    if (i >= k) {
      hits -= tl[i - k]![0]
      crits -= tl[i - k]![1]
    }
    out[i] = hits ? crits / hits : NaN
  }
  return out
}

/** Points smoothed over `secs` seconds at `step` seconds per point; never under a second, so a rate is never one slot scaled up. */
export const smoothPoints = (secs: number, step: number) => Math.max(1, Math.round(Math.max(1, secs) / step))

/** Stages of a combo have ids of their own but one name; stages within COMBO_GAP of the last are one use. */
const COMBO_GAP = 1.5
export function skillUses(casts: [number, number][], nameOf: (skill: number) => string) {
  const last = new Map<string, number>()
  const out: { t: number; name: string }[] = []
  for (const [t, s] of casts) {
    const name = nameOf(s)
    const prev = last.get(name)
    last.set(name, t)
    if (prev === undefined || t - prev > COMBO_GAP) out.push({ t, name })
  }
  return out
}

/** m:ss, with tenths when points are finer than a second. */
export function at(t: number, step: number) {
  return step < 1 ? `${dur(Math.floor(t))}.${Math.floor((t % 1) * 10 + 1e-6)}` : dur(Math.floor(t))
}
