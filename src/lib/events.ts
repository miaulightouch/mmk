// Backend events → stores. Meter updates are joined as they come and shown once per animation frame.
import { api, listen, readOnly } from '@/lib/backend'
import type { Tail } from '@/lib/tail'
import { useAppStore } from '@/stores/app'
import { useMeterStore } from '@/stores/meter'
import { useNamesStore } from '@/stores/names'
import { usePrefsStore } from '@/stores/prefs'
import type { EncounterSummary, MeterView, Prefs, Status } from '@/types'

export async function connect() {
  const app = useAppStore()
  const meter = useMeterStore()
  const names = useNamesStore()
  const prefs = usePrefsStore()

  let pending: MeterView | null = null
  let frame = 0
  const show = (v: MeterView) => {
    pending = v
    if (!frame)
      frame = requestAnimationFrame(() => {
        frame = 0
        meter.setLive(pending!)
      })
  }
  // An update that cannot be joined onto what we have (a fight we have not seen whole): fetch the
  // whole fight, once at a time; updates after it join onto it.
  let fetching = false
  function fetchWhole(id: number) {
    if (fetching) return
    fetching = true
    api
      .encounter(id)
      .then((v) => {
        const j = v && meter.join(v)
        if (j) show(j)
      })
      .catch(() => {})
      .finally(() => (fetching = false))
  }

  await Promise.all([
    listen<Tail>('meter', (t) => {
      const v = meter.join(t)
      if (v) show(v)
      else fetchWhole(t.id)
    }),
    listen<EncounterSummary[]>('history', (h) => (meter.history = h)),
    listen<Status>('status', (s) => (app.status = s)),
    listen('names', () => names.load()),
    listen('icons', () => (names.iconsReady = true)),
    listen<Prefs>('prefs', (p) => prefs.applyPrefs(p)),
    // Changed outside the settings page (`MMK.exe --web on|off`).
    listen('config', async () => (app.config = await api.getConfig())),
  ])

  app.config = await api.getConfig()
  // Saved by the app; before that, what this window remembered.
  if (app.config.prefs) prefs.applyPrefs(app.config.prefs)
  else if (!readOnly()) void prefs.setPrefs({})
  void names.load()
  names.iconsReady = await api.iconsReady()
  app.status = await api.status()
  meter.history = await api.encounters()
  const cur = meter.current
  if (cur) {
    const v = await api.encounter(cur.id)
    const j = v && meter.join(v)
    if (j) show(j)
  }
}
