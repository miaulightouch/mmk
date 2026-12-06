<script setup lang="ts">
import { onMounted, useTemplateRef } from 'vue'
import HistoryDialog from '@/components/HistoryDialog.vue'
import ReplayBar from '@/components/ReplayBar.vue'
import TopBar from '@/components/TopBar.vue'
import StatusBar from '@/components/StatusBar.vue'
import WebAccessDialog from '@/components/WebAccessDialog.vue'
import Modal from '@/components/ui/Modal.vue'
import { askAwake, wake } from '@/lib/awake'
import { inTauri } from '@/lib/backend'
import { connect } from '@/lib/events'
import { useAppStore } from '@/stores/app'
import { useUpdateStore } from '@/stores/update'

const web = useTemplateRef('web')
const history = useTemplateRef('history')
const app = useAppStore()
const update = useUpdateStore()

onMounted(async () => {
  // In the app only: other devices just view it. The app looks for updates itself; this reads what it found.
  if (inTauri) void update.follow().catch(() => {})
  try {
    await connect()
  } catch (e) {
    app.status = { state: 'error', error: e instanceof Error ? e.message : String(e) }
  }
})
</script>

<template>
  <TopBar @web="web?.open()" @history="history?.open()" />
  <RouterView />
  <ReplayBar />
  <StatusBar />
  <WebAccessDialog ref="web" />
  <HistoryDialog ref="history" />
  <!-- Opened from another device: the screen stays on only from a tap (src/lib/awake.ts). -->
  <Modal v-model:open="askAwake" title="保持螢幕常亮？" description="看計量時讓手機螢幕不會自動關閉。">
    <p text-sm text-muted>看計量時讓手機螢幕不會自動關閉。</p>
    <template #actions>
      <button type="button" class="btn" @click="askAwake = false">不用</button>
      <button type="button" class="btn" border-accent @click="wake()">確定</button>
    </template>
  </Modal>
</template>
