// Pointer input shared by the time charts. Mouse: hover shows values, dragging scrolls, the wheel
// zooms around the cursor (or scrolls, sideways), double-click resets. Touch: one finger scrolls,
// a long press shows values under the finger until it lifts, two fingers zoom.
import { useEventListener } from '@vueuse/core'
import { onBeforeUnmount, type ShallowRef } from 'vue'

export interface GestureHandlers {
  /** Whether dragging would scroll (otherwise a drag does nothing). */
  canPan(): boolean
  /** Content moved `dx` px to the right. */
  pan(dx: number): void
  /** Zoom by `factor` around `x` px from the canvas's left edge. */
  zoom(factor: number, x: number): void
  /** Pointer over the canvas (CSS px), or null when gone. */
  hover(p: { x: number; y: number } | null): void
  reset(): void
}

/** How long a finger rests before values show, and how far it may drift meanwhile. */
const HOLD_MS = 400
const SLOP = 8
const WHEEL_IN = 1.25
const WHEEL_OUT = 0.8

export function usePointerGestures(canvas: Readonly<ShallowRef<HTMLCanvasElement | null>>, h: GestureHandlers) {
  const touches = new Map<number, { x: number; y: number }>()
  /** What the current press does. */
  let mode: 'none' | 'pending' | 'pan' | 'inspect' | 'pinch' = 'none'
  let hold = 0
  let start = { x: 0, y: 0 }
  let last = { x: 0, y: 0 }
  let pinchDist = 0

  const local = (e: PointerEvent | WheelEvent) => {
    const r = canvas.value!.getBoundingClientRect()
    return { x: e.clientX - r.left, y: e.clientY - r.top }
  }
  const clearHold = () => {
    clearTimeout(hold)
    hold = 0
  }
  const pinch = () => {
    const [a, b] = [...touches.values()]
    return { d: Math.hypot(a!.x - b!.x, a!.y - b!.y), x: (a!.x + b!.x) / 2 }
  }

  /** Whether the pointer is dragging, pinching or pressing (values then follow the press only). */
  const busy = () => mode !== 'none'

  function down(e: PointerEvent) {
    const el = canvas.value!
    const p = local(e)
    if (e.pointerType === 'mouse') {
      if (e.button !== 0 || !h.canPan()) return
      e.preventDefault()
      el.setPointerCapture(e.pointerId)
      mode = 'pan'
      last = p
      h.hover(null)
      return
    }
    touches.set(e.pointerId, p)
    el.setPointerCapture(e.pointerId)
    if (touches.size === 2) {
      clearHold()
      mode = 'pinch'
      pinchDist = pinch().d
      h.hover(null)
      return
    }
    if (touches.size > 2) return
    mode = 'pending'
    start = last = p
    hold = window.setTimeout(() => {
      hold = 0
      if (mode !== 'pending') return
      mode = 'inspect'
      h.hover(last)
    }, HOLD_MS)
  }

  function move(e: PointerEvent) {
    const p = local(e)
    if (e.pointerType === 'mouse') {
      if (mode === 'pan') {
        h.pan(p.x - last.x)
        last = p
      } else h.hover(p)
      return
    }
    if (!touches.has(e.pointerId)) return
    touches.set(e.pointerId, p)
    if (mode === 'pinch' && touches.size >= 2) {
      const { d, x } = pinch()
      if (pinchDist > 0 && d > 0) h.zoom(d / pinchDist, x)
      pinchDist = d
    } else if (mode === 'pending') {
      if (Math.hypot(p.x - start.x, p.y - start.y) > SLOP) {
        clearHold()
        mode = h.canPan() ? 'pan' : 'none'
        if (mode === 'pan') h.pan(p.x - last.x)
      }
      last = p
    } else if (mode === 'pan') {
      h.pan(p.x - last.x)
      last = p
    } else if (mode === 'inspect') {
      last = p
      h.hover(p)
    }
  }

  function up(e: PointerEvent) {
    if (e.pointerType === 'mouse') {
      mode = 'none'
      h.hover(e.type === 'pointerup' ? local(e) : null)
      return
    }
    touches.delete(e.pointerId)
    clearHold()
    if (mode === 'inspect') h.hover(null)
    // A finger left a pinch: the other one does nothing until lifted.
    mode = 'none'
  }

  function leave(e: PointerEvent) {
    if (e.pointerType === 'mouse' && mode !== 'pan') h.hover(null)
  }

  function wheel(e: WheelEvent) {
    e.preventDefault()
    if (Math.abs(e.deltaX) > Math.abs(e.deltaY)) h.pan(-e.deltaX)
    else h.zoom(e.deltaY < 0 ? WHEEL_IN : WHEEL_OUT, local(e).x)
  }

  const dbl = () => h.reset()
  // A long press is ours, not the browser's menu.
  const menu = (e: Event) => {
    if (mode !== 'none') e.preventDefault()
  }

  useEventListener(canvas, 'pointerdown', down)
  useEventListener(canvas, 'pointermove', move)
  useEventListener(canvas, ['pointerup', 'pointercancel'], up)
  useEventListener(canvas, 'pointerleave', leave)
  useEventListener(canvas, 'wheel', wheel, { passive: false })
  useEventListener(canvas, 'dblclick', dbl)
  useEventListener(canvas, 'contextmenu', menu)
  onBeforeUnmount(clearHold)
  return { busy }
}
