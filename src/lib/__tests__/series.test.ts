import { describe, expect, it } from 'vitest'
import { at, critRate, skillUses, smooth, smoothPoints } from '@/lib/series'

describe('series', () => {
  it('smooths per-second rates over k points', () => {
    expect(smooth([10, 20, 30, 40], 2, 1)).toEqual([10, 15, 25, 35])
  })

  it('counts the first second as a whole one at finer steps', () => {
    // Two points a second: the first point alone is half a second's damage.
    expect(smooth([10, 20], 2, 2)).toEqual([10, 30])
  })

  it('gives the critical rate over the last k points, NaN without hits', () => {
    expect(critRate([[2, 1], [0, 0], [4, 2]], 2)).toEqual([0.5, 0.5, 0.5])
    expect(critRate([[0, 0]], 1)[0]).toBeNaN()
  })

  it('smooths over at least a second', () => {
    expect(smoothPoints(1, 0.1)).toBe(10)
    expect(smoothPoints(0.5, 1)).toBe(1)
    expect(smoothPoints(3, 0.5)).toBe(6)
  })

  it('takes the stages of a combo as one use', () => {
    const names: Record<number, string> = { 1: 'A', 2: 'A', 3: 'B' }
    expect(skillUses([[0, 1], [1, 2], [3, 1], [3.2, 3]], (s) => names[s]!)).toEqual([
      { t: 0, name: 'A' },
      { t: 3, name: 'A' },
      { t: 3.2, name: 'B' },
    ])
  })

  it('writes times with tenths only at finer steps', () => {
    expect(at(65.37, 0.1)).toBe('1:05.3')
    expect(at(65.9, 1)).toBe('1:05')
  })
})