import { describe, expect, it } from 'vitest'
import { MIN_SPAN, panView, timeAxis, zoomView } from '@/lib/chart/view'

describe('time view', () => {
  it('zooms around a second, within the fight', () => {
    expect(zoomView(null, 100, 2, 50)).toEqual([25, 75])
    expect(zoomView(null, 100, 2, 0)).toEqual([0, 50])
    expect(zoomView([0, 50], 100, 0.5, 0)).toBeNull()
    expect(zoomView(null, 100, 1000, 10)).toEqual([10 - (10 / 100) * MIN_SPAN, 10 - (10 / 100) * MIN_SPAN + MIN_SPAN])
  })
  it('moves along, never past the ends', () => {
    expect(panView([10, 20], 100, 5)).toEqual([15, 25])
    expect(panView([10, 20], 100, -50)).toEqual([0, 10])
    expect(panView([10, 20], 100, 500)).toEqual([90, 100])
    expect(panView(null, 100, 5)).toBeNull()
  })
  it('maps seconds to px and back', () => {
    const a = timeAxis([10, 20], 100, 50, 150)
    expect([a.X(10), a.X(20), a.T(100)]).toEqual([50, 150, 15])
  })
})
