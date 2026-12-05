<script setup lang="ts">
// When each skill was used: a lane per skill, a mark per use in the player's color, the stretches without
// damage shaded as on the DPS chart, and the span picked there left bright.
import { computed } from 'vue'
import type { Fight, RotationLane, Span } from '@/lib/analysis'
import { dur } from '@/lib/format'
import { useNamesStore } from '@/stores/names'

const props = defineProps<{ fight: Fight; lanes: RotationLane[]; color: string; gaps: Span[]; range: [number, number] | null }>()
const names = useNamesStore()

const end = computed(() => props.fight.duration)
const pct = (secs: number) => (secs * 100) / end.value + '%'
const at = (t: number) => (Math.min(end.value, Math.max(0, t)) / end.value) * 100 + '%'
/** Each gap in runs: red where others did damage, gray where nobody did (as on the DPS chart). */
const shade = computed(() => {
  const { S, team } = props.fight
  const out: { left: string; width: string; idle: boolean }[] = []
  for (const [a, z] of props.gaps) {
    let i = a
    while (i < z) {
      const idle = !(team[i]! > 0)
      let j = i + 1
      while (j < z && !(team[j]! > 0) === idle) j++
      out.push({ left: at(i * S), width: pct((j - i) * S), idle })
      i = j
    }
  }
  return out
})
const dim = computed(() => {
  const r = props.range
  return r ? [{ left: '0%', width: at(r[0]) }, { left: at(r[1]), width: pct(end.value - Math.min(end.value, r[1])) }] : []
})
/** Labels a round number of seconds apart (as on the DPS chart), at most five. */
const scale = computed(() => {
  const every = [1, 2, 5, 10, 15, 30, 60, 120, 300, 600].find((s) => end.value / s <= 4) ?? 1200
  const out = []
  for (let s = 0; s <= end.value + 1e-9; s += every) out.push({ left: at(s), text: dur(s), cls: s === 0 ? '' : s / end.value > 0.9 ? '-translate-x-full' : '-translate-x-1/2' })
  return out
})
const rows = computed(() => props.lanes.map((l) => ({ ...l, slot: l.ids.map(names.skillSlot).find((x) => x) })))
</script>

<template>
  <!-- A table: the name column is as wide as the longest name (one line, never cut); the lanes share the rest. -->
  <div px-3 pb-2>
    <table w-full class="border-separate border-spacing-y-1">
      <tbody>
        <tr v-for="l in rows" :key="l.name">
          <td w-px pr-2 text-xs whitespace-nowrap><b v-if="l.slot" mr-1 font-mono :style="{ color }">{{ l.slot }}</b>{{ l.name }}<small ml-1 text-muted font-mono>×{{ l.times.length }}</small></td>
          <td p-0>
            <div relative h-4 rounded-sm bg-raised overflow-hidden>
              <i v-for="(g, i) in shade" :key="'g' + i" absolute inset-y-0 :class="g.idle ? 'bg-muted opacity-15' : 'bg-bad opacity-15'" :style="{ left: g.left, width: g.width }"></i>
              <i v-for="(t, i) in l.times" :key="i" absolute inset-y-0 w-0.5 rounded-xs :style="{ left: at(t), background: color }" :title="`${l.name} ${dur(t)}`"></i>
              <i v-for="(d, i) in dim" :key="'d' + i" absolute inset-y-0 bg-bg opacity-60 :style="d"></i>
            </div>
          </td>
        </tr>
        <tr>
          <td></td>
          <td p-0>
            <div relative h-4 text-xs text-muted font-mono>
              <span v-for="(s, i) in scale" :key="i" absolute top-0 :class="s.cls" :style="{ left: s.left }">{{ s.text }}</span>
            </div>
          </td>
        </tr>
      </tbody>
    </table>
  </div>
</template>
