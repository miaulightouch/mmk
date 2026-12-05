<script setup lang="ts">
import { computed } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import Icon from '@/components/Icon.vue'
import LabelSwitch from '@/components/LabelSwitch.vue'
import { inTauri, readOnly } from '@/lib/backend'
import { dur, when } from '@/lib/format'
import { useNarrow } from '@/lib/media'
import { useBack } from '@/lib/nav'
import { useAppStore } from '@/stores/app'
import { useMeterStore } from '@/stores/meter'
import { useNamesStore } from '@/stores/names'
import { usePrefsStore } from '@/stores/prefs'
import { useUpdateStore } from '@/stores/update'
import type { EncounterSummary } from '@/types'

defineEmits<{ web: []; history: [] }>()

const meter = useMeterStore()
const names = useNamesStore()
const prefs = usePrefsStore()
const app = useAppStore()
const update = useUpdateStore()
const viewer = readOnly()
const route = useRoute()
const router = useRouter()
const back = useBack()

/** Pages below the meter get a back button in place of the logo. */
const sub = computed(() => route.name !== undefined && route.name !== 'meter')

// A phone held upright: room for the time and place only.
const narrow = useNarrow()

// The live encounter is marked with a red dot; our character's name comes first.
const label = (e: EncounterSummary) => {
  const head = (e.current ? '🔴 ' : '') + (e.player && !narrow.value ? `${e.player}｜` : '')
  return head + [when(e.start), names.zoneName(e.zone), narrow.value ? '' : dur(e.duration)].filter(Boolean).join(' ')
}

/** The fight on screen, as the field names it (cut short with … where it does not fit). The field opens the fights' dialog. */
const shown = computed(() => {
  if (!meter.history.length) return '還沒有戰鬥'
  const e = meter.history.find((x) => (meter.viewingId === null ? x.current : x.id === meter.viewingId))
  return e ? label(e) : '🔴 等待戰鬥'
})
</script>

<template>
  <header
    class="topbar max-sm:(gap-1 px-2 py-1) short:py-1"
    flex items-center gap-2 min-w-0 px-3 py-2 bg-panel border-b border-line
  >
    <button v-if="sub" type="button" class="btn-ghost" gap-1 py-0.5 pr-1 text-base font-bold tracking-wide text-text hover:text-accent title="返回 (Esc)" aria-label="返回" @click="back">
      <Icon name="back" /><span whitespace-nowrap>{{ String(route.meta.title ?? 'MMK') }}</span>
    </button>
    <div v-else flex items-center gap-2 shrink-0 whitespace-nowrap text-base font-bold tracking-wide>
      <span inline-flex items-end gap-0.5 h-4 aria-hidden="true"><i w-1 h-2 rounded-xs bg-accent></i><i w-1 h-3 rounded-xs bg-accent></i><i w-1 h-4 rounded-xs bg-accent></i></span>
      <span>MMK</span>
    </div>
    <button
      v-if="!viewer && route.name !== 'settings'"
      type="button"
      class="btn-icon"
      relative
      :title="update.latest ? `設定（有新版本 v${update.latest}）` : '設定'"
      aria-label="設定"
      @click="router.push({ name: 'settings' })"
    >
      <Icon name="settings" :size="18" />
      <!-- A newer version is on offer (see the settings' 關於). -->
      <span v-if="update.latest" absolute top-1 right-1 size-2 rounded-full bg-accent aria-hidden="true"></span>
    </button>
    <!-- Looks like a drop-down; opens the fights' dialog, where one is picked to show or play again (and, in the app,
         deleted or saved). A page opened from another device shows and plays fights there alone. -->
    <button
      v-if="route.name !== 'settings'"
      type="button"
      class="field"
      flex items-center justify-between gap-2 flex-initial w-96 min-w-0 bg-raised font-mono text-xs text-left cursor-pointer
      title="戰鬥紀錄" aria-label="戰鬥紀錄" aria-haspopup="dialog"
      @click="$emit('history')"
    >
      <span truncate>{{ shown }}</span>
      <Icon name="chevron" :size="12" text-muted shrink-0 />
    </button>
    <span flex-1></span>
    <button v-if="inTauri && app.config?.webEnabled" type="button" class="btn-icon" title="用手機開啟" aria-label="用手機開啟" @click="$emit('web')">
      <Icon name="qr" :size="18" />
    </button>
    <LabelSwitch v-if="!sub" v-model="prefs.personal" off-text="全體" on-text="個人" label="摘要卡片只算自己" title="切換摘要卡片：全體／個人" />
  </header>
</template>
