// Keep a phone's screen on while the meter is open. The Wake Lock API needs https (the link through
// Tailscale), which a link to the PC on the home network is not, so elsewhere a tiny silent video plays
// in a loop instead (a playing video keeps the screen on). Both need a tap first, and stop when the page
// is hidden.
//
// A video the page started by itself (on load, after MMK reloaded it for a new version, or on coming
// back from the background) may play without keeping the screen on: iOS lets a muted video autoplay,
// but only counts playback a tap started. So the first tap after each of those starts it again, from
// within the tap, even when it is already playing.
import { useEventListener } from '@vueuse/core'

export function keepAwake() {
  let video: HTMLVideoElement | null = null
  let lock: WakeLockSentinel | null = null
  /** Playback (or the lock) was started by a tap since the page was last shown. */
  let tapped = false

  async function on(byTap: boolean) {
    if (document.visibilityState !== 'visible') return
    // A lock taken without a tap (on load or on return) may be granted and still not keep the screen on in an
    // iPhone's home-screen app: the first tap takes it again from within the tap.
    if (lock && !lock.released && !(byTap && !tapped)) return
    if ('wakeLock' in navigator) {
      try {
        const old = lock
        lock = await navigator.wakeLock.request('screen')
        void old?.release().catch(() => {})
        if (byTap) tapped = true
        // Safari grants the lock only from a tap: the video kept the screen on until then.
        video?.pause()
        return
      } catch {
        // Fall through to the video.
      }
    }
    if (!video) {
      video = document.createElement('video')
      // iOS lets the screen sleep during looping or silent videos, so the clip carries a silent
      // audio track and is rewound by hand instead of looping.
      Object.assign(video, { src: `${import.meta.env.BASE_URL}awake.mp4`, muted: true, playsInline: true })
      video.setAttribute('playsinline', '')
      video.addEventListener('timeupdate', () => {
        if (video && video.currentTime > 5) video.currentTime = 0.5
      })
      video.addEventListener('ended', () => void video?.play().catch(() => {}))
      video.setAttribute('aria-hidden', 'true')
      video.style.cssText = 'position:fixed;width:1px;height:1px;opacity:0;pointer-events:none;left:0;top:0'
      document.body.append(video)
    }
    if (byTap && !tapped) {
      // Started again from within the tap.
      video.pause()
      tapped = true
    } else if (!video.paused) return
    video.play().catch(() => (tapped = false))
  }

  // At the end of the tap: Safari counts a touch as the user's own action (for the lock, and for playback that keeps
  // the screen on) only from its pointerup or click, not its pointerdown.
  useEventListener(window, 'pointerup', () => void on(true), { passive: true })
  // Locks and playback are let go when the page is hidden; start again on return, and once more on the next tap.
  useEventListener(document, 'visibilitychange', () => {
    if (document.visibilityState === 'hidden') tapped = false
    else void on(false)
  })
  void on(false)
}
