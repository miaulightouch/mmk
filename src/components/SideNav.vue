<script setup lang="ts">
// The pages: a column beside the page, or a drawer over it on a phone (lib/sidenav.ts). The page shown is marked.
import { onClickOutside } from '@vueuse/core'
import { DialogContent, DialogDescription, DialogOverlay, DialogPortal, DialogRoot, DialogTitle } from 'reka-ui'
import { computed, useTemplateRef } from 'vue'
import Icon, { type IconName } from '@/components/Icon.vue'
import MenuLogo from '@/components/MenuLogo.vue'
import { readOnly } from '@/lib/backend'
import { useSideNav } from '@/lib/sidenav'
import { useUpdateStore } from '@/stores/update'

const nav = useSideNav()
const update = useUpdateStore()

type Item = { name: string; text: string; icon: IconName; dot?: boolean }
const pages: Item[] = [
  { name: 'meter', text: '傷害統計', icon: 'meter' },
  { name: 'analysis', text: '戰鬥分析', icon: 'analysis' },
]
// Viewers cannot change settings.
const foot = computed<Item[]>(() => (readOnly() ? [] : [{ name: 'settings', text: '設定', icon: 'settings', dot: !!update.latest }]))

/** Medium window: the names laid over the page for now. */
const over = computed(() => !nav.drawer.value && !nav.wide.value && nav.open.value)
const names = computed(() => nav.drawer.value || nav.expanded.value)

const panel = useTemplateRef('panel')
onClickOutside(panel, () => over.value && (nav.open.value = false), { ignore: ['[data-menu-button]'] })

const itemTitle = (i: Item) => (i.dot && update.latest ? `${i.text}（有新版本 v${update.latest}）` : i.text)
</script>

<template>
  <!-- Beside the page. Its width is the mode's; the names laid over the page reach past it. -->
  <nav
    v-if="nav.mode.value !== 'hidden'"
    aria-label="頁面"
    class="relative z-30 transition-[width] duration-200 motion-reduce:transition-none"
    shrink-0
    :class="nav.mode.value === 'full' ? 'w-52' : 'w-14'"
  >
    <div
      ref="panel"
      absolute inset-y-0 left-0 flex flex-col bg-panel border-r border-line overflow-x-hidden overflow-y-auto
      :class="[over ? 'w-52 shadow-2xl shadow-black/60' : 'w-full']"
    >
      <template v-for="(list, k) in [pages, foot]" :key="k">
        <div v-if="list.length" flex flex-col gap-0.5 p-2 :class="k ? 'mt-auto border-t border-line' : ''">
          <RouterLink
            v-for="i in list"
            :key="i.name"
            :to="{ name: i.name }"
            class="nav-item"
            h-10
            :class="names ? 'px-3' : 'justify-center'"
            :title="names ? undefined : itemTitle(i)"
            :aria-label="names ? undefined : itemTitle(i)"
          >
            <span relative grid place-items-center>
              <Icon :name="i.icon" :size="20" />
              <span v-if="i.dot" absolute -top-1 -right-1 size-2 rounded-full bg-accent aria-hidden="true"></span>
            </span>
            <span v-if="names" truncate>{{ i.text }}</span>
          </RouterLink>
          <button v-if="k && nav.wide.value" type="button" class="nav-item" h-10 :class="names ? 'px-3' : 'justify-center'" title="隱藏側欄（點 MMK 叫回）" aria-label="隱藏側欄" @click="nav.hide()">
            <Icon name="hide" :size="20" />
            <span v-if="names" truncate>隱藏側欄</span>
          </button>
        </div>
      </template>
    </div>
  </nav>

  <!-- A phone: a drawer from the left, clear of the notch and the home bar. -->
  <DialogRoot v-if="nav.drawer.value" v-model:open="nav.open.value">
    <DialogPortal>
      <DialogOverlay class="drawer-scrim bg-black/55" fixed inset-0 z-40 />
      <DialogContent
        class="drawer max-w-[85vw]"
        fixed inset-y-0 left-0 z-50 flex flex-col bg-panel border-r border-line-strong shadow-2xl shadow-black outline-none
        @open-auto-focus.prevent
      >
        <DialogTitle sr-only>選單</DialogTitle>
        <DialogDescription sr-only>切換頁面</DialogDescription>
        <div class="drawer-head" flex items-center gap-2 px-2 h-14 shrink-0 border-b border-line>
          <MenuLogo />
          <span flex-1></span>
          <button type="button" class="btn-ghost" size-10 title="關閉" aria-label="關閉" @click="nav.open.value = false"><Icon name="close" :size="18" /></button>
        </div>
        <div flex flex-col gap-0.5 p-2 overflow-y-auto>
          <RouterLink v-for="i in pages" :key="i.name" :to="{ name: i.name }" class="nav-item" h-11 px-3 @click="nav.open.value = false">
            <Icon :name="i.icon" :size="20" /><span truncate>{{ i.text }}</span>
          </RouterLink>
        </div>
        <div v-if="foot.length" class="drawer-foot" mt-auto flex flex-col gap-0.5 p-2 border-t border-line>
          <RouterLink v-for="i in foot" :key="i.name" :to="{ name: i.name }" class="nav-item" h-11 px-3 @click="nav.open.value = false">
            <span relative grid place-items-center>
              <Icon :name="i.icon" :size="20" />
              <span v-if="i.dot" absolute -top-1 -right-1 size-2 rounded-full bg-accent aria-hidden="true"></span>
            </span>
            <span truncate>{{ itemTitle(i) }}</span>
          </RouterLink>
        </div>
      </DialogContent>
    </DialogPortal>
  </DialogRoot>
</template>
