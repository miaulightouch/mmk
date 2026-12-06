<script setup lang="ts">
// The logo, MMK's three rising bars, is also the button of the page menu (lib/sidenav.ts). While the menu's names
// are hidden its bars lie down as a menu icon; opened, they turn back up into the logo.
import { useSideNav } from '@/lib/sidenav'

/** A dot on it: something in the menu wants a look (a newer version, under 設定). */
defineProps<{ dot?: boolean }>()
const nav = useSideNav()
</script>

<template>
  <button
    type="button"
    data-menu-button
    class="btn-ghost group"
    relative shrink-0 gap-2.5 h-8 pl-2 pr-2.5 text-base font-bold tracking-wide text-text hover:bg-raised
    :title="nav.expanded.value ? '收合選單' : '選單'"
    aria-label="選單"
    :aria-expanded="nav.expanded.value"
    @click="nav.toggle()"
  >
    <span
      inline-flex items-end gap-0.5 size-4 shrink-0 transition-transform duration-300 ease-out motion-reduce:transition-none
      :class="nav.expanded.value ? 'rotate-0' : 'rotate-90'"
      aria-hidden="true"
    ><i w-1 h-2 rounded-xs bg-accent></i><i w-1 h-3 rounded-xs bg-accent></i><i w-1 h-4 rounded-xs bg-accent></i></span>
    <span whitespace-nowrap>MMK</span>
    <span v-if="dot" absolute top-0.5 right-0.5 size-2 rounded-full bg-accent ring-2 ring-panel aria-hidden="true"></span>
  </button>
</template>
