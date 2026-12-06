// Engine status and settings.
import { defineStore } from 'pinia'
import { ref, shallowRef } from 'vue'
import { api } from '@/lib/backend'
import type { Config, Status } from '@/types'

/** The engine's status; only its state until the app first sends one, or when the app cannot be reached. */
export type ShownStatus = Partial<Status> & Pick<Status, 'state'>

export const useAppStore = defineStore('app', () => {
  const status = shallowRef<ShownStatus>({ state: 'idle' })
  const config = ref<Config | null>(null)

  async function saveConfig(next: Config) {
    const prev = config.value
    const live = status.value.state === 'live'
    const keys = ['device', 'deviceManual', 'port', 'saveCaptures', 'captureLimitBy', 'captureDays', 'captureCount', 'captureDir'] as const
    const restart = live && keys.some((k) => next[k] !== prev?.[k])
    await api.setConfig(next)
    config.value = next
    if (restart || !live) await api.startLive().catch(() => {})
  }

  return { status, config, saveConfig }
})
