// The seconds the analysis page's time charts show: all of the fight, or a part zoomed into. One view for them all,
// so the hits and the skill uses show the stretch zoomed into on the DPS chart.
import { watch } from 'vue'

/** Seconds at the left and right edge. */
export type TimeView = readonly [number, number]

/** Fewest seconds shown. */
export const MIN_SPAN = 2

/** `v` (or all of `0..end`) zoomed by `factor` (over 1: in) around the second `at`, kept within the fight. */
export function zoomView(v: TimeView | null, end: number, factor: number, at: number): TimeView | null {
  const [a, z] = v ?? [0, end]
  const span = Math.min(end, Math.max(Math.min(MIN_SPAN, end), (z - a) / factor))
  if (span >= end - 1e-9) return null
  const k = z > a ? (at - a) / (z - a) : 0.5
  return clamp(at - k * span, span, end)
}

/** `v` moved `secs` later (negative: earlier), kept within the fight. */
export function panView(v: TimeView | null, end: number, secs: number): TimeView | null {
  if (!v) return null
  return clamp(v[0] + secs, v[1] - v[0], end)
}

function clamp(from: number, span: number, end: number): TimeView {
  const a = Math.min(Math.max(0, from), end - span)
  return [a, a + span]
}

/** Mapping between seconds and x (CSS px) for a plot from `left` to `right`. */
export function timeAxis(v: TimeView | null, end: number, left: number, right: number) {
  const [a, z] = v ?? [0, end]
  const w = Math.max(1, right - left)
  const span = Math.max(1e-9, z - a)
  return {
    from: a,
    to: z,
    X: (t: number) => left + ((t - a) / span) * w,
    T: (x: number) => a + ((x - left) / w) * span,
    /** Seconds per px. */
    perPx: span / w,
  }
}

/** The view as a chart sees it while a gesture runs: what it last asked for shows at once, though the page passes it
 * back only when it next updates (a pinch asks many times in between). */
export function useLocalView(get: () => TimeView | null, set: (v: TimeView | null) => void) {
  let mine: { v: TimeView | null } | null = null
  watch(get, () => (mine = null))
  return {
    get: () => (mine ? mine.v : get()),
    set(v: TimeView | null) {
      mine = { v }
      set(v)
    },
  }
}
