import 'virtual:uno.css'
import './assets/base.css'

import { useEventListener } from '@vueuse/core'
import { createApp } from 'vue'
import { createPinia } from 'pinia'

import App from './App.vue'
import router from './router'
import { inTauri, useBackend } from './lib/backend'

// Outside the app: opened from another device, or (vite dev server) recorded views played back.
if (!inTauri) {
  if (import.meta.env.DEV && !new URLSearchParams(location.search).has('k')) useBackend((await import('./dev/mock')).createMock())
  else {
    useBackend((await import('./lib/web')).createWeb())
    ;(await import('./lib/awake')).keepAwake()
  }
}

// Opened from a phone's home screen. iOS reports it through navigator.standalone, not always through display-mode.
if (!inTauri && (matchMedia('(display-mode: standalone), (display-mode: fullscreen)').matches || (navigator as { standalone?: boolean }).standalone))
{
  document.documentElement.classList.add('app-mode')
  // After the phone turns, the page can stay scrolled by the old system bar's height.
  const top = () => setTimeout(() => window.scrollTo(0, 0), 300)
  useEventListener(window, ['orientationchange', 'resize'], top)
}

const app = createApp(App)

app.use(createPinia())
app.use(router)

app.mount('#app')
