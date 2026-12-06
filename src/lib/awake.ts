// Keep a phone's screen on while the meter is open. The Wake Lock API needs https (the link through
// Tailscale), which a link to the PC on the home network is not, so elsewhere a tiny silent video plays
// in a loop instead (a playing video keeps the screen on).
//
// Neither is taken by the page on its own: on an iPhone's home-screen app a lock taken without a tap can be
// granted and still let the screen sleep, and only playback a tap started counts. So on opening, and on each
// return from the background (both are let go when the page is hidden), a dialog asks, and its button takes
// them from within the tap.
import { useEventListener } from '@vueuse/core'
import { ref } from 'vue'

/** The dialog asking to keep the screen on is up (App.vue shows it). */
export const askAwake = ref(false)

let video: HTMLVideoElement | null = null
let lock: WakeLockSentinel | null = null

function playVideo() {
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
  // Started again from within the tap, even when already playing.
  video.pause()
  video.play().catch(() => {})
}

/** Keep the screen on. Call from a tap's click handler: the video starts within it, the lock right after. */
export function wake() {
  askAwake.value = false
  if (!('wakeLock' in navigator)) return playVideo()
  // The video until the lock is had, in case it is refused.
  playVideo()
  navigator.wakeLock.request('screen').then(
    (l) => {
      lock = l
      video?.pause()
      // Let go by the system while shown (not by hiding the page): ask again.
      l.addEventListener('release', () => {
        if (lock === l && document.visibilityState === 'visible') askAwake.value = true
      })
    },
    () => {},
  )
}

export function keepAwake() {
  useEventListener(document, 'visibilitychange', () => {
    if (document.visibilityState === 'hidden') {
      lock = null
      video?.pause()
      askAwake.value = false
    } else askAwake.value = true
  })
  if (document.visibilityState === 'visible') askAwake.value = true
}
