<script setup lang="ts">
// One hit's damage as a receipt: the base (attack × the skill's coefficient × its enhancement), a line per kind of
// bonus with the effects behind it (their skill and stacks), what the game's flags add, the forecast, then the
// target's own factor and what is left (the game rolls ±5%). Lines worked out from the data only are marked 推論.
import { computed, ref } from 'vue'
import { compact, fmt } from '@/lib/format'
import { STEP_NAME, STEP_NOTE, multiplies, pct, times, type HitCalc } from '@/lib/hitCalc'
import { useNamesStore } from '@/stores/names'

const props = defineProps<{ calc: HitCalc; amount: number; /** Taken by a shield instead (the receipt adds up to both). */ absorbed: number; target: string }>()
const names = useNamesStore()
/** Each line's sources listed, or only the line (a phone has little room). */
const open = ref(true)
const rest = computed(() => props.calc.rest)
/** Within the game's own roll: the receipt adds up. */
const fits = computed(() => rest.value >= 0.94 && rest.value <= 1.06)
/** An effect's name; one the game gives none (a skill's season module) by what it is. */
const sourceName = (kind: string, key: number) => (!key ? '—' : names.names.buffs[key] || (kind === 'skillBonus' ? '技能模組' : names.buffName(key)))
const num = (x: number) => (x >= 1e5 ? compact(x) : fmt(Math.round(x)))
</script>

<template>
  <section rounded-lg border border-line px-2 py-1.5 flex flex-col gap-1 font-mono>
    <h3 flex items-baseline gap-2 font-sans>
      <b text-strong>傷害明細</b>
      <span text-muted>基礎 × 各項加成 = 實際</span>
      <span flex-1></span>
      <button type="button" class="btn-ghost" text-xs @click="open = !open">{{ open ? '收起來源' : '看來源' }}</button>
    </h3>
    <ol flex flex-col gap-0.5>
      <li flex flex-wrap items-baseline gap-x-2>
        <span w-24 shrink-0 font-sans text-text>基礎傷害</span>
        <b text-strong>{{ num(calc.base) }}</b>
        <span text-muted text-xs>= 攻擊 {{ fmt(Math.round(calc.attack)) }} × 係數 {{ +calc.coef.toFixed(3) }}<template v-if="calc.enhance !== 1"> × 強化 {{ +calc.enhance.toFixed(3) }}</template></span>
      </li>
      <li v-for="(s, i) in calc.steps" :key="i" flex flex-col>
        <p flex flex-wrap items-baseline gap-x-2>
          <span w-24 shrink-0 font-sans text-text>{{ STEP_NAME[s.kind] ?? s.kind }}</span>
          <b text-strong>{{ times(s.factor) }}</b>
          <span v-if="s.inferred" font-sans text-xs rounded px-1 bg-raised text-muted>推論</span>
          <span v-if="STEP_NOTE[s.kind] && s.sources.length > 1" font-sans text-xs text-muted>{{ STEP_NOTE[s.kind] }}</span>
          <span v-if="s.kind === 'defence' && calc.defence !== null" font-sans text-xs text-muted>目標防禦力 {{ fmt(calc.defence) }}</span>
        </p>
        <ul v-if="open && s.sources.length" flex flex-col pl-26 class="max-sm:pl-4" text-xs>
          <li v-for="(x, j) in s.sources" :key="j" flex items-baseline gap-1.5 min-w-0>
            <span shrink-0 :class="x.value < 0 ? 'text-bad' : 'text-good'">{{ multiplies(s.kind) ? times(1 + x.value) : pct(x.value) }}</span>
            <span font-sans min-w-0 truncate text-text>{{ sourceName(s.kind, x.key) }}</span>
            <span v-if="x.stacks > 1" shrink-0 text-muted>{{ x.stacks }} 層</span>
            <span v-if="x.skill !== null" font-sans shrink-0 text-muted truncate>← {{ names.skillName(x.skill) }}</span>
            <span v-if="x.onTarget" font-sans shrink-0 text-muted>（目標身上）</span>
          </li>
        </ul>
      </li>
      <li flex items-baseline gap-x-2 border-t border-line pt-0.5>
        <span w-24 shrink-0 font-sans text-muted>算出來</span>
        <b text-text>{{ num(calc.predicted) }}</b>
      </li>
      <li v-if="calc.target !== null" flex flex-wrap items-baseline gap-x-2>
        <span w-24 shrink-0 font-sans text-text>目標係數</span>
        <b text-strong>{{ times(calc.target) }}</b>
        <span font-sans text-xs rounded px-1 bg-raised text-muted>推論</span>
        <span v-if="calc.defence !== null" font-sans text-xs text-muted>同場各擊共用：防禦之外還沒解出的部分</span>
        <span v-else font-sans text-xs text-muted>同場打{{ target }}的其他擊推出（防禦等，表格未解）</span>
      </li>
      <li flex flex-wrap items-baseline gap-x-2>
        <span w-24 shrink-0 font-sans text-text>隨機與誤差</span>
        <b :class="fits ? 'text-strong' : 'text-accent'">{{ times(rest) }}</b>
        <span font-sans text-xs text-muted>{{ fits ? '遊戲每擊隨機 ±5%' : '超出 ±5%：還有沒算到的加成' }}</span>
      </li>
      <li flex flex-wrap items-baseline gap-x-2 border-t border-line pt-0.5>
        <span w-24 shrink-0 font-sans text-strong>實際</span>
        <b text-strong text-sm>{{ fmt(amount + absorbed) }}</b>
        <span v-if="absorbed" font-sans text-xs text-muted>其中護盾吸收 {{ fmt(absorbed) }}，打到血量 {{ fmt(amount) }}</span>
      </li>
    </ol>
    <ul v-if="calc.missing.length" font-sans text-xs text-muted flex flex-col>
      <li v-for="(m, i) in calc.missing" :key="i">未解：{{ m }}</li>
    </ul>
  </section>
</template>
