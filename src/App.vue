<script setup lang="ts">
import { onMounted, useTemplateRef } from 'vue'
import HistoryDialog from '@/components/HistoryDialog.vue'
import ReplayBar from '@/components/ReplayBar.vue'
import SideNav from '@/components/SideNav.vue'
import TopBar from '@/components/TopBar.vue'
import StatusBar from '@/components/StatusBar.vue'
import WebAccessDialog from '@/components/WebAccessDialog.vue'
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
  <div class="body">
    <SideNav />
    <RouterView />
  </div>
  <ReplayBar />
  <StatusBar />
  <WebAccessDialog ref="web" />
  <HistoryDialog ref="history" />
</template>
