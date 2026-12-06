<script setup lang="ts">
// The fights, opened from the top bar's fight field (the live one marked with a red dot): a click on one shows it as it
// ends, with the replay bar to play it again from its start. In the app, also pick some to delete, or save one as a file
// (its numbers as JSON, or its record, optionally without other players' names); the live fight is listed but cannot be
// deleted. A page opened from another device only shows and plays fights (in itself alone): it changes nothing.
import { CheckboxIndicator, CheckboxRoot } from 'reka-ui'
import { computed, ref, watch } from 'vue'
import Icon from '@/components/Icon.vue'
import Modal from '@/components/ui/Modal.vue'
import Toggle from '@/components/ui/Toggle.vue'
import { api, readOnly } from '@/lib/backend'
import { compact, dur, when } from '@/lib/format'
import { useMeterStore } from '@/stores/meter'
import { useNamesStore } from '@/stores/names'

const meter = useMeterStore()
const names = useNamesStore()
const viewer = readOnly()

const open = ref(false)

/** The fight on screen (the live one while following it). */
const isShown = (e: { id: number; current: boolean }) => (meter.viewingId === null ? e.current : meter.viewingId === e.id)
/** Show a fight, or follow the live one (the meter store keeps the replay). */
function view(e?: { id: number; current: boolean }) {
  if (!e || e.current) meter.follow()
  else meter.show(e.id)
  open.value = false
}
const picked = ref(new Set<number>())
const busy = ref(false)
/** What the last action did, or why it failed. */
const msg = ref('')
const failed = ref(false)
/** Exported records leave out other players' names. */
const anonymize = ref(true)

const items = computed(() => meter.history.slice().reverse())
const saved = computed(() => items.value.filter((e) => !e.current))
const all = computed(() => saved.value.length > 0 && saved.value.every((e) => picked.value.has(e.id)))

function show() {
  picked.value = new Set()
  msg.value = ''
  failed.value = false
  open.value = true
}
defineExpose({ open: show })

function pick(id: number, on: boolean) {
  const s = new Set(picked.value)
  if (on) s.add(id)
  else s.delete(id)
  picked.value = s
}
function pickAll(on: boolean) {
  picked.value = on ? new Set(saved.value.map((e) => e.id)) : new Set()
}

function report(text: string, error = false) {
  msg.value = text
  failed.value = error
}
const reason = (e: unknown) => (e instanceof Error ? e.message : String(e))

/** Deleting cannot be undone: the first press asks, the second deletes. Picking again asks again. */
const confirming = ref(false)
watch(picked, () => (confirming.value = false))

async function remove() {
  const ids = [...picked.value]
  if (!ids.length || busy.value) return
  if (!confirming.value) {
    confirming.value = true
    return
  }
  busy.value = true
  try {
    const n = await api.deleteEncounters(ids)
    if (meter.viewingId !== null && ids.includes(meter.viewingId)) meter.follow()
    meter.history = await api.encounters()
    picked.value = new Set()
    // The fight going on is never deleted (it may have become so since it was picked).
    report(n < ids.length ? `已刪除 ${n} 場戰鬥；進行中的戰鬥無法刪除。` : `已刪除 ${n} 場戰鬥。`)
  } catch (e) {
    report(`刪除失敗：${reason(e)}`, true)
  } finally {
    busy.value = false
  }
}

async function save(id: number, record = false) {
  if (busy.value) return
  busy.value = true
  try {
    report(`已匯出到 ${await (record ? api.exportRecord(id, anonymize.value) : api.exportEncounter(id))}`)
  } catch (e) {
    report(`匯出失敗：${reason(e)}`, true)
  } finally {
    busy.value = false
  }
}

const BOX = 'size-5 shrink-0 grid place-items-center rounded border border-line-strong bg-bg cursor-pointer disabled:(opacity-40 cursor-default) data-[state=checked]:(bg-accent border-accent text-on-accent)'
</script>

<template>
  <Modal v-model:open="open" title="戰鬥紀錄" :description="viewer ? '點一場戰鬥來檢視，用下方的重播控制列從頭播放（只在這個頁面，不影響其他畫面）。' : '點一場戰鬥來檢視，用下方的重播控制列從頭播放；勾選要刪除的戰鬥，或把它匯出成檔案（數據 JSON 或事件檔）。'">
    <div v-if="!items.length" class="empty">還沒有戰鬥。</div>
    <template v-else>
      <label v-if="!viewer" flex items-center gap-3 px-2 text-sm text-muted cursor-pointer>
        <CheckboxRoot :model-value="all" :class="BOX" :disabled="!saved.length || busy" aria-label="全選" @update:model-value="pickAll(!!$event)">
          <CheckboxIndicator><Icon name="check" :size="12" /></CheckboxIndicator>
        </CheckboxRoot>
        全選（{{ picked.size }} / {{ saved.length }}）
      </label>
      <ul grid max-h-96 min-h-24 overflow-auto rounded-lg border border-line divide-y divide-line>
        <!-- No fight going on: following the live one waits for the next. -->
        <li v-if="!meter.current" flex items-center gap-3 px-2 py-1.5 class="hover:bg-white/5" :class="{ 'bg-white/8': meter.viewingId === null }">
          <button type="button" flex-1 min-w-0 text-left cursor-pointer @click="view()">
            <span role="img" aria-label="即時" mr-1>🔴</span>等待戰鬥
          </button>
        </li>
        <li v-for="e in items" :key="e.id" flex items-center gap-3 px-2 py-1.5 class="hover:bg-white/5" :class="{ 'bg-white/8': isShown(e) }">
          <CheckboxRoot
            v-if="!viewer"
            :model-value="picked.has(e.id)" :class="BOX" :disabled="e.current || busy"
            :aria-label="`選取 ${when(e.start)}`" :title="e.current ? '進行中的戰鬥不能刪除' : undefined"
            @update:model-value="pick(e.id, !!$event)"
          >
            <CheckboxIndicator><Icon name="check" :size="12" /></CheckboxIndicator>
          </CheckboxRoot>
          <button type="button" flex-1 min-w-0 grid text-left cursor-pointer :aria-current="isShown(e) || undefined" :title="`檢視 ${when(e.start)}`" @click="view(e)">
            <span truncate :class="{ 'text-accent': isShown(e) }">
              <span v-if="e.current" role="img" aria-label="即時" mr-1>🔴</span>{{ when(e.start) }} {{ names.zoneName(e.zone) }}
            </span>
            <small text-xs text-muted truncate font-mono>
              {{ dur(e.duration) }} · {{ compact(e.total) }} · {{ e.actors }} 人<template v-if="e.player"> · {{ e.player }}</template>
            </small>
          </button>
          <template v-if="!e.current">
            <button v-if="!viewer" type="button" class="btn-icon" :disabled="busy" title="匯出事件檔（.mmkr）" :aria-label="`匯出事件檔 ${when(e.start)}`" @click="save(e.id, true)">
              <Icon name="file" />
            </button>
          </template>
          <button v-if="!viewer" type="button" class="btn-icon" :disabled="busy" title="匯出數據（JSON）" :aria-label="`匯出數據 ${when(e.start)}`" @click="save(e.id)">
            <Icon name="download" />
          </button>
        </li>
      </ul>
    </template>
    <div v-if="items.length && !viewer" flex flex-wrap items-center gap-x-4 gap-y-2 px-2 text-sm text-muted>
      <label flex items-center gap-2><Toggle v-model="anonymize" aria-label="事件檔隱藏他人名字" />事件檔隱藏他人名字（換成職業＋編號）</label>
    </div>
    <p v-if="msg" text-xs break-all :class="failed ? 'text-bad' : 'text-muted'" role="status">{{ msg }}</p>
    <template #actions>
      <button type="button" class="btn" @click="open = false">關閉</button>
      <button v-if="!viewer" type="button" class="btn" text-bad :class="{ 'border-bad': confirming }" :disabled="!picked.size || busy" @click="remove">
        <Icon name="trash" />{{ confirming ? `確定刪除 ${picked.size} 場？` : `刪除${picked.size ? ` ${picked.size} 場` : ''}` }}
      </button>
    </template>
  </Modal>
</template>
