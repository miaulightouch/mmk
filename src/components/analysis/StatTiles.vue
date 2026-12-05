<script setup lang="ts">
// Six numbers for whoever is picked, over the span in view, each with what it is compared to underneath; drawn
// as the meter's page draws its five (StatCards: one row wherever they fit whole). A tap shows all of a card.
import { computed } from 'vue'
import StatCards, { type StatCard } from '@/components/meter/StatCards.vue'
import { BEST_SECS, GAP_SECS, type Stats } from '@/lib/analysis'
import { compact, dur, fmt, pct } from '@/lib/format'

const props = defineProps<{ stats: Stats; /** One player (not our whole side). */ one: boolean; color: string; /** Who our whole side is, e.g. "19 人＋11 召喚物". */ team?: string }>()

const cards = computed<StatCard[]>(() => {
  const s = props.stats
  return [
    { label: 'DPS', text: compact(s.dps), full: fmt(s.dps), sub: props.one ? `第 ${s.rank}／${s.of} 名` : `${props.team ?? `${s.of} 人`}合計`, accent: true, color: props.one ? props.color : undefined },
    { label: '總傷害', text: compact(s.dmg), full: fmt(s.dmg), sub: props.one ? `佔全隊 ${pct(s.share)}` : fmt(s.dmg) },
    { label: '爆擊率', text: s.hits ? pct(s.crit) : '—', sub: `命中 ${fmt(s.hits)}` },
    s.maxHit === null
      ? { label: '最高一擊', text: '—', sub: '只算整場', note: '只有整場的數字，選了範圍時不顯示' }
      : { label: '最高一擊', text: compact(s.maxHit), full: fmt(s.maxHit), sub: s.maxSkill || '—', note: s.maxWho || undefined },
    s.best
      ? { label: `最強${BEST_SECS}秒`, text: compact(s.best.dps), full: `${fmt(s.best.dps)}/s`, sub: `${dur(s.best.from)} 起・每秒` }
      : { label: `最強${BEST_SECS}秒`, text: '—', sub: '沒有傷害' },
    {
      label: '沒打到',
      text: dur(s.gapSecs),
      sub: s.gaps.length ? `${s.gaps.length} 段・${pct(s.gapShare)}` : '沒有空檔',
      note: `連續 ${GAP_SECS} 秒以上沒有造成傷害的時間`,
      bad: s.gapShare >= 0.2,
    },
  ]
})
</script>

<template>
  <StatCards :cards="cards" />
</template>
