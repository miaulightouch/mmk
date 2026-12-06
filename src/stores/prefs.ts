// Display preferences. The app keeps the shared ones (in its config), so other devices show the same;
// each device also remembers them, to start with them before the app answers.
import { defineStore } from 'pinia'
import { api, readOnly } from '@/lib/backend'
import { units } from '@/lib/format'
import { usePersisted } from '@/lib/persisted'
import type { Prefs } from '@/types'

/** Our own characters marked by hand; the oldest go past this many. */
const MAX_SELF = 8

export const usePrefsStore = defineStore('prefs', () => {
  const showPets = usePersisted('mmk.showPets', true)
  /** Chart line averaging window, seconds; at least 1. */
  const smoothSecs = usePersisted('mmk.smoothSecs', 1)
  if (!(smoothSecs.value >= 1)) smoothSecs.value = 1
  /** Names marked as our own characters by hand (in addition to the one detected). */
  const selfNames = usePersisted<string[]>('mmk.selfNames', [])
  const storedUnits = usePersisted<string>('mmk.units', 'cjk')
  units.value = storedUnits.value === 'en' ? 'en' : 'cjk'

  /** Fight analysis: pets in their owner's row; rows under 1% left out of a long list. */
  const foldPets = usePersisted('mmk.foldPets', true)
  const hideSmall = usePersisted('mmk.hideSmall', true)

  /** This device only: summary cards for our own character instead of our whole side. */
  const personal = usePersisted('mmk.personalCards', false)

  const prefs = (): Prefs => ({ showPets: showPets.value, smoothSecs: smoothSecs.value, units: units.value, selfNames: selfNames.value, foldPets: foldPets.value, hideSmall: hideSmall.value })
  function applyPrefs(p: Prefs) {
    showPets.value = p.showPets
    smoothSecs.value = Math.max(1, p.smoothSecs || 1)
    selfNames.value = p.selfNames
    // Absent from what an older app kept.
    foldPets.value = p.foldPets ?? true
    hideSmall.value = p.hideSmall ?? true
    units.value = p.units === 'en' ? 'en' : 'cjk'
    storedUnits.value = units.value
  }
  /** Change some preferences; a viewer's changes stay on that device. */
  async function setPrefs(p: Partial<Prefs>) {
    applyPrefs({ ...prefs(), ...p })
    if (!readOnly()) await api.setPrefs(prefs())
  }

  /** Mark or unmark a character as our own. */
  function toggleSelf(name: string | null) {
    if (!name) return
    const s = new Set(selfNames.value)
    if (s.has(name)) s.delete(name)
    else s.add(name)
    void setPrefs({ selfNames: [...s].slice(-MAX_SELF) })
  }

  return { showPets, smoothSecs, selfNames, foldPets, hideSmall, units, personal, prefs, applyPrefs, setPrefs, toggleSelf }
})
