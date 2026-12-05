<script setup lang="ts">
// A switch between two modes, each named inside the track (技能／目標, 全體／個人) (Reka UI Switch). Both sides
// are a choice, so both are colored: accent for the first, the self blue for the second. For turning one
// thing on or off, settings use <Toggle> instead, grey when off.
import { SwitchRoot, SwitchThumb } from 'reka-ui'

const on = defineModel<boolean>({ required: true })
defineProps<{ offText: string; onText: string; label: string; title?: string }>()
</script>

<template>
  <SwitchRoot
    v-model="on"
    :aria-label="label"
    :title="title"
    class="group aria-checked:bg-self focus-visible:(outline-2 outline-offset-2 outline-accent/60) pointer-coarse:my-1.5"
    relative block shrink-0 w-14 h-5 rounded-full bg-accent overflow-hidden cursor-pointer transition-colors
  >
    <span
      absolute inset-y-0 left-5 right-0.5 grid place-items-center text-xs font-semibold leading-none text-on-accent transition
      class="group-aria-checked:(opacity-0 translate-x-2)"
    >{{ offText }}</span>
    <span
      absolute inset-y-0 left-0.5 right-5 grid place-items-center text-xs font-semibold leading-none text-on-self opacity-0 transition
      class="-translate-x-2 group-aria-checked:(opacity-100 translate-x-0)"
    >{{ onText }}</span>
    <SwitchThumb absolute top-0.5 left-0.5 block size-4 rounded-full bg-knob shadow transition-transform class="data-[state=checked]:translate-x-9" />
  </SwitchRoot>
</template>
