import { describe, expect, it } from 'vitest'
import { biggest, chainBefore, effectsAt, stacksAt } from '@/lib/hits'
import type { HitLog, HitView } from '@/types'

let seq = 0
const hit = (t: number, amount: number, skill = 1): HitView => ({ t, seq: (seq += 10), src: 1, dst: 9, skill, amount, crit: false })
const early = [hit(1, 10), hit(6, 20), hit(9.5, 30)]
// At 10 s: the stacks reach 25 just before it (seq 35), and it sets them off (the span ends at seq 41).
const big = { ...hit(10, 900, 7), seq: 40 }
const log: HitLog = {
  hits: [...early, big, { ...hit(11, 40), seq: 50 }],
  effects: [
    { entity: 9, caster: 1, key: 50, from: 2, to: 10, fromSeq: 12, toSeq: 41, stacks: [[2, 1, 12], [9.5, 24, 31], [10, 25, 35]] },
    // Another's, of the same name: one row, ours first.
    { entity: 9, caster: 2, key: 51, from: 3, to: null, fromSeq: 15, toSeq: null, stacks: [[3, 3, 15]] },
    // Put on by the hit itself (after it): not there yet.
    { entity: 9, caster: 1, key: 52, from: 10, to: null, fromSeq: 42, toSeq: null, stacks: [[10, 1, 42]] },
    { entity: 9, caster: 2, key: 60, from: 0, to: 3, fromSeq: 1, toSeq: 16, stacks: [[0, 1, 1]] },
    { entity: 9, caster: 2, key: 61, from: 0, to: null, fromSeq: 1, toSeq: null, stacks: [[0, 1, 1]] },
    { entity: 1, caster: 1, key: 70, from: 8, to: null, fromSeq: 25, toSeq: null, stacks: [[8, 1, 25]] },
  ],
  hasEffects: true,
}
const names: Record<number, string> = { 50: '計數', 51: '計數', 52: '新的', 60: '舊的', 61: '內部（不顯示）', 70: '鬥志' }
const nameOf = (k: number) => names[k] ?? String(k)

describe('hit causes', () => {
  it('reads the stacks just before an event', () => {
    const e = log.effects[0]!
    expect([stacksAt(e, 13), stacksAt(e, 35), stacksAt(e, 36), stacksAt(e, 1)]).toEqual([1, 24, 25, 1])
  })

  it('lists what was on the target before the hit, one row a name, ours first', () => {
    expect(effectsAt(log, 9, big, new Set([1]), nameOf)).toEqual([{ key: 50, name: '計數', stacks: 25, count: 2, mine: true, on: 8, endedBy: true }])
    expect(effectsAt(log, 1, big, new Set([1]), nameOf)).toEqual([{ key: 70, name: '鬥志', stacks: 1, count: 1, mine: true, on: 2, endedBy: false }])
  })

  it('lists what came in the five seconds before, uses first at a time', () => {
    const c = chainBefore(log, big, [{ t: 9.5, name: '冰錐' }, { t: 2, name: '太早' }])
    expect(c.map((x) => [x.dt, x.use ?? x.hit!.amount])).toEqual([[-4, 20], [-0.5, '冰錐'], [-0.5, 30]])
  })

  it('finds the biggest hit', () => {
    expect(biggest(log.hits)).toBe(big)
    expect(biggest([])).toBeNull()
  })
})
