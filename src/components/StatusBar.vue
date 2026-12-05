<script setup lang="ts">
// Capture state, packet loss, latency and resource use. An error's reason is shown in the bar itself;
// a tap on the bar opens what each number means and its breakdown (Reka UI Popover: touch screens have no hover).
import { computed } from 'vue'
import { PopoverContent, PopoverPortal, PopoverRoot, PopoverTrigger } from 'reka-ui'
import { fmt } from '@/lib/format'
import { useAppStore } from '@/stores/app'
import type { EngineState } from '@/types'

const app = useAppStore()
const s = computed(() => app.status)
const loss = computed(() => (s.value.dropped || 0) + (s.value.gaps || 0))
const latency = computed(() =>
  s.value.latencyMaxMs ? `${s.value.latencyAvgMs!.toFixed(1)} / ${s.value.latencyMaxMs.toFixed(1)} ms` : '—',
)
const u = computed(() => s.value.usage)

const STATE_TEXT: Record<EngineState, string> = { idle: '未啟動', waiting: '等待遊戲', live: '擷取中', error: '錯誤' }
const stateText = computed(() =>
  s.value.state === 'waiting' && s.value.source ? s.value.source : STATE_TEXT[s.value.state],
)
const detail = computed(() => (s.value.state === 'error' ? s.value.error : s.value.state === 'waiting' ? '' : s.value.source) || '')
const stateTitle = computed(() => stateText.value + (detail.value ? `：${detail.value}` : ''))
const DOT: Record<EngineState, string> = { idle: 'bg-muted', waiting: 'bg-warn', live: 'bg-good ring-3 ring-good/20', error: 'bg-bad' }

const LOSS_TEXT = '擷取驅動丟掉的封包 / 因漏包而跳過的資料段'
const LATENCY_TEXT = '網卡收到封包到解碼完成（平均 / 最大）'
const cpuText = computed(() => u.value && `MMK 主程式 ${u.value.appCpu.toFixed(1)}% + 介面 ${u.value.webviewCpu.toFixed(1)}%`)
const ramText = computed(() => u.value && `私有記憶體：MMK 主程式 ${u.value.appMb.toFixed(0)} MB + 介面 ${u.value.webviewMb.toFixed(0)} MB`)
/** What the details list: each number and what it means. */
const rows = computed(() => {
  const out: [string, string][] = [['狀態', stateTitle.value]]
  if (loss.value) out.push(['漏包', LOSS_TEXT])
  out.push(['擷取延遲', `${LATENCY_TEXT}：${latency.value}`])
  if (u.value) out.push(['CPU', cpuText.value!], ['RAM', ramText.value!])
  return out
})
</script>

<template>
  <PopoverRoot>
    <PopoverTrigger as-child>
      <footer
        class="statusbar @container max-sm:(gap-3 px-2) short:py-0.5"
        role="button"
        tabindex="0"
        aria-label="狀態列，點一下看說明"
        flex items-center gap-4 px-3 py-1 bg-panel border-t border-line text-xs text-muted whitespace-nowrap cursor-pointer
        @keydown.enter.space.prevent="($event.currentTarget as HTMLElement).click()"
      >
        <span inline-flex items-center gap-1 shrink-0 text-text :title="stateTitle"><span size-2 rounded-full :class="DOT[s.state]"></span>{{ stateText }}</span>
        <span v-if="s.state === 'error' && s.error" min-w-0 truncate text-bad>{{ s.error }}</span>
        <span v-if="loss" :title="LOSS_TEXT">
          漏包 <b font-mono font-medium text-text>{{ fmt(s.dropped || 0) }} / {{ fmt(s.gaps || 0) }}</b>
        </span>
        <!-- Never a second line: a long latency is cut short, and the narrowest bars leave it out. -->
        <span min-w-0 truncate class="@max-sm:hidden" :title="LATENCY_TEXT">擷取延遲 <b font-mono font-medium text-text>{{ latency }}</b></span>
        <!-- CPU and RAM stay at the right end. -->
        <span flex gap-4 max-sm:gap-3 ml-auto shrink-0>
          <span :title="cpuText">CPU <b font-mono font-medium text-text>{{ u ? `${(u.appCpu + u.webviewCpu).toFixed(1)}%` : '—' }}</b></span>
          <span :title="ramText">RAM <b font-mono font-medium text-text>{{ u ? `${(u.appMb + u.webviewMb).toFixed(0)} MB` : '—' }}</b></span>
        </span>
      </footer>
    </PopoverTrigger>
    <PopoverPortal>
      <PopoverContent side="top" align="start" :side-offset="4" :collision-padding="8" class="pop" z-50 px-3 py-2 w-lg style="max-width: var(--reka-popover-content-available-width)">
        <dl grid gap-1>
          <div v-for="r in rows" :key="r[0]" flex gap-3><dt w-14 shrink-0 text-muted>{{ r[0] }}</dt><dd text-text wrap-anywhere>{{ r[1] }}</dd></div>
        </dl>
      </PopoverContent>
    </PopoverPortal>
  </PopoverRoot>
</template>
