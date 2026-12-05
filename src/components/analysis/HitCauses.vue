<script setup lang="ts">
// Why a hit did what it did: each hit of the player (and their pets) as a dot over the fight (height its
// damage, critical ones in the accent color), and for the one picked (the biggest at first) what was on its
// target and on the player then (with stacks), and what the player did in the five seconds before.
import { computed, ref, shallowRef, useTemplateRef, watch } from 'vue'
import { drawBreaks, drawXLabels, drawYGrid } from '@/lib/chart/axes'
import { useCanvas } from '@/lib/chart/canvas'
import type { Fight, Who } from '@/lib/analysis'
import { compact, fmt, units } from '@/lib/format'
import { BEFORE_SECS, biggest, chainBefore, effectsAt } from '@/lib/hits'
import { alpha, theme } from '@/lib/theme'
import { useNamesStore } from '@/stores/names'
import type { HitLog, HitView } from '@/types'

const props = defineProps<{
  fight: Fight
  who: Who
  log: HitLog
  /** Seconds picked on the DPS chart: hits outside it dimmed. */
  range: [number, number] | null
  /** Name of anyone in the fight (targets too). */
  nameOf: (id: number) => string
  /** One skill's hits only (its ids), the others faint; null for all. */
  skill: { name: string; ids: number[] } | null
}>()
const emit = defineEmits<{ clearSkill: [] }>()
const names = useNamesStore()

const PAD = { l: 48, r: 10, t: 10, b: 22 }
const canvas = useTemplateRef('canvas')
const picked = shallowRef<HitView | null>(null)
/** The hits looked at: of the skill picked, or all. */
const hits = computed(() => (props.skill ? props.log.hits.filter((h) => props.skill!.ids.includes(h.skill)) : props.log.hits))
watch(hits, (l) => (picked.value = biggest(l)), { immediate: true })

const colorOf = computed(() => new Map((props.who.parts ?? [props.who]).map((w) => [w.id, w.color])))
const ymax = computed(() => Math.max(1, ...props.log.hits.map((h) => h.amount)) * 1.08)
const end = () => props.fight.duration
const plotW = (w: number) => Math.max(1, w - PAD.l - PAD.r)

const { schedule } = useCanvas(canvas, ({ w, h, begin }) => {
  const ctx = begin()
  const t = theme()
  const ph = h - PAD.t - PAD.b
  const X = (s: number) => PAD.l + (s / end()) * plotW(w)
  const Y = (y: number) => PAD.t + ph - (y / ymax.value) * ph
  const plot = { left: PAD.l, right: w - PAD.r, top: PAD.t, height: ph }
  drawYGrid(ctx, plot, ymax.value, 3, t)
  drawXLabels(ctx, 0, end(), Math.max(3, Math.floor(w / 70)), X, h - PAD.b + 6, t)
  drawBreaks(ctx, props.fight.breaks, 0, end(), X, plot, t)
  const r = props.range
  // Ordinary hits under the critical ones.
  for (const crit of [false, true])
    for (const hit of props.log.hits) {
      if (hit.crit !== crit) continue
      const out = (r && (hit.t < r[0] || hit.t > r[1])) || (props.skill && !props.skill.ids.includes(hit.skill))
      ctx.fillStyle = alpha(crit ? t.accent : (colorOf.value.get(hit.src) ?? t.other), out ? 0.15 : crit ? 0.9 : 0.55)
      ctx.beginPath()
      ctx.arc(X(hit.t), Y(hit.amount), crit ? 2.5 : 2, 0, Math.PI * 2)
      ctx.fill()
    }
  const p = picked.value
  if (p) {
    ctx.strokeStyle = t.textStrong
    ctx.lineWidth = 2
    ctx.beginPath()
    ctx.arc(X(p.t), Y(p.amount), 5.5, 0, Math.PI * 2)
    ctx.stroke()
  }
})
watch(() => [props.log, props.range, props.skill, picked.value, units.value, props.who], schedule)

/** The hit nearest a click (within a finger's width), else none. */
function pick(e: PointerEvent) {
  const el = canvas.value
  if (!el) return
  const b = el.getBoundingClientRect()
  const x = e.clientX - b.left,
    y = e.clientY - b.top
  const ph = b.height - PAD.t - PAD.b
  let best: HitView | null = null,
    dist = (e.pointerType === 'mouse' ? 12 : 24) ** 2
  for (const h of hits.value) {
    const dx = PAD.l + (h.t / end()) * plotW(b.width) - x
    const dy = PAD.t + ph - (h.amount / ymax.value) * ph - y
    if (dx * dx + dy * dy < dist) {
      dist = dx * dx + dy * dy
      best = h
    }
  }
  if (best) picked.value = best
}

const clock = (s: number) => `${Math.floor(s / 60)}:${(s % 60).toFixed(1).padStart(4, '0')}`
const rank = computed(() => (picked.value ? 1 + hits.value.filter((h) => h.amount > picked.value!.amount).length : 0))
/** The player and their pets: whose effects come first. */
const mine = computed(() => new Set((props.who.parts ?? [props.who]).map((w) => w.id)))
const onTarget = computed(() => (picked.value ? effectsAt(props.log, picked.value.dst, picked.value, mine.value, names.buffName) : []))
const onSelf = computed(() => (picked.value ? effectsAt(props.log, picked.value.src, picked.value, mine.value, names.buffName) : []))
/** Rows of effects shown before the rest is asked for (a field boss carries dozens). */
const FEW = 6
const all = ref(false)
watch(picked, () => (all.value = false))
const chain = computed(() => (picked.value ? chainBefore(props.log, picked.value, props.who.uses) : []))
const who = computed(() => props.who.id)
</script>

<template>
  <div flex flex-col gap-1.5 pb-2>
    <p v-if="skill" flex items-center gap-1.5 px-3 text-xs>
      <span text-muted>只看</span><b text-strong>{{ skill.name }}</b><span text-muted font-mono>{{ hits.length }} 擊</span>
      <button type="button" class="btn" py-0 text-xs @click="emit('clearSkill')">看全部</button>
    </p>
    <div relative h-40 class="short:h-32">
      <canvas ref="canvas" absolute inset-0 size-full block cursor-pointer @pointerup="pick"></canvas>
    </div>
    <div v-if="picked" flex flex-col gap-1.5 px-3 text-xs>
      <p flex flex-wrap items-baseline gap-x-2 gap-y-0.5>
        <span font-mono text-muted>{{ clock(picked.t) }}</span>
        <b text-strong text-sm>{{ names.skillName(picked.skill) }}</b>
        <span font-mono text-strong text-sm :title="fmt(picked.amount)">{{ compact(picked.amount) }}</span>
        <span v-if="picked.crit" rounded px-1 bg-accent text-on-accent font-semibold>爆擊</span>
        <span text-muted>→ {{ nameOf(picked.dst) }}</span>
        <span v-if="who !== picked.src" text-muted>（{{ nameOf(picked.src) }}）</span>
        <span text-muted>{{ skill ? '這個技能' : '整場' }}第 {{ rank }} 大</span>
      </p>
      <!-- Side by side where there is room: the effects as wide as their lines, the chain before the hit what is left
           (16 rem at least, so each of its lines stays one line); what does not fit goes under. -->
      <div flex flex-wrap gap-x-4 gap-y-2>
        <section v-for="[title, list, none] in [['目標身上', onTarget, '沒有效果'], ['自己身上', onSelf, '沒有效果']] as const" :key="title" min-w-0 max-w-full>
          <h3 text-muted font-medium mb-0.5>{{ title }}</h3>
          <p v-if="!log.hasEffects" text-muted>這場紀錄沒有效果資料（之後錄的才有）</p>
          <p v-else-if="!list.length" text-muted>{{ none }}</p>
          <ul v-else flex flex-col gap-0.5>
            <li v-for="e in all ? list : list.slice(0, FEW)" :key="e.name" flex items-baseline gap-1.5 min-w-0>
              <span min-w-0 truncate :class="e.mine ? 'text-text' : 'text-muted'" :title="e.name">{{ e.name }}</span>
              <b v-if="e.stacks > 1" shrink-0 font-mono text-strong whitespace-nowrap>{{ e.stacks }} 層</b>
              <span v-if="e.count > 1" shrink-0 font-mono text-muted whitespace-nowrap :title="`${e.count} 份同名效果`">×{{ e.count }}</span>
              <span v-if="!e.mine" shrink-0 text-muted whitespace-nowrap>別人的</span>
              <span v-if="e.endedBy" shrink-0 text-accent whitespace-nowrap>這一擊後消失</span>
            </li>
            <li v-if="!all && list.length > FEW">
              <button type="button" class="btn-ghost" @click="all = true">還有 {{ list.length - FEW }} 種</button>
            </li>
          </ul>
        </section>
        <section min-w-0 flex-1 basis-64>
          <h3 text-muted font-medium mb-0.5>前 {{ BEFORE_SECS }} 秒</h3>
          <p v-if="!chain.length" text-muted>沒有其他動作</p>
          <ol v-else flex flex-col gap-0.5>
            <!-- One line each: the skill and the damage whole; only the target is cut short, when nothing else is left. -->
            <li v-for="(c, i) in chain" :key="i" flex items-baseline gap-1.5 min-w-0 whitespace-nowrap>
              <span w-10 shrink-0 text-right font-mono text-muted>{{ c.dt.toFixed(1) }}s</span>
              <template v-if="c.use">
                <span shrink-0 text-muted>施放</span>
                <span min-w-0 truncate text-text :title="c.use">{{ c.use }}</span>
              </template>
              <template v-else-if="c.hit">
                <span shrink-0 text-text>{{ names.skillName(c.hit.skill) }}</span>
                <span shrink-0 font-mono :class="c.hit.crit ? 'text-accent' : 'text-muted'" :title="fmt(c.hit.amount)">{{ compact(c.hit.amount) }}</span>
                <span v-if="c.hit.dst !== picked.dst" min-w-0 text-muted truncate :title="nameOf(c.hit.dst)">→ {{ nameOf(c.hit.dst) }}</span>
              </template>
            </li>
          </ol>
        </section>
      </div>
    </div>
  </div>
</template>
