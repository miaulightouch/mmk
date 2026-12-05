// Display names and icons of skills, monsters, jobs and so on, read by the app from the game client.
import { defineStore } from 'pinia'
import { ref, shallowRef } from 'vue'
import { api, iconUrl } from '@/lib/backend'
import type { ActorView, GameNames } from '@/types'

/** Skill id the meter gives extra damage that belongs to no skill or status effect. */
const EXTRA_SKILL = 1

const EMPTY: GameNames = { skills: {}, monsters: {}, jobs: {}, companions: {}, pets: {}, zones: {}, slots: {}, skillIcons: {}, jobIcons: {}, buffs: {} }

export const useNamesStore = defineStore('names', () => {
  const names = shallowRef<GameNames>(EMPTY)
  /** The app has the icons ready to serve. */
  const iconsReady = ref(false)

  async function load() {
    const n = await api.gameNames()
    names.value = { ...EMPTY, ...n }
  }

  const monsterName = (key: number | null | undefined) => (key != null ? names.value.monsters[key] || undefined : undefined)
  const companionName = (key: number | null) => (key != null ? names.value.companions[key] || undefined : undefined)
  const petName = (a: ActorView) => (a.pet ? names.value.pets[a.pet[0]] || undefined : undefined)
  const actorName = (a: ActorView) => a.name || companionName(a.companion) || petName(a) || monsterName(a.npc) || `#${a.id}`
  const zoneName = (key: number | null | undefined) => (key != null ? names.value.zones[key] || undefined : undefined)
  const skillName = (id: number) =>
    id === 0 ? '持續傷害／其他' : id === EXTRA_SKILL ? '附加傷害' : names.value.skills[id] || `技能 ${id}`
  const jobName = (a: ActorView) =>
    a.job != null ? names.value.jobs[a.job] || undefined : a.companion != null ? '同伴' : a.pet ? '寵物' : undefined
  const buffName = (key: number) => names.value.buffs[key] || `效果 ${key}`
  const skillSlot = (id: number) => names.value.slots[id]
  const skillIcon = (id: number) => {
    const n = iconsReady.value ? names.value.skillIcons[id] : undefined
    return n ? iconUrl('skill', n) : undefined
  }
  const jobIcon = (a: ActorView) => {
    const n = iconsReady.value && a.job != null ? names.value.jobIcons[a.job] : undefined
    return n ? iconUrl('job', n) : undefined
  }

  return { names, iconsReady, load, monsterName, actorName, zoneName, skillName, jobName, buffName, skillSlot, skillIcon, jobIcon }
})
