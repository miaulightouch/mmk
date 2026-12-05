import { createRouter, createWebHashHistory } from 'vue-router'
import MeterPage from '@/views/MeterPage.vue'
import { readOnly } from '@/lib/backend'

const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    { path: '/', name: 'meter', component: MeterPage },
    { path: '/analysis', name: 'analysis', component: () => import('@/views/AnalysisPage.vue'), meta: { title: '戰鬥分析' } },
    { path: '/settings', name: 'settings', component: () => import('@/views/SettingsPage.vue'), meta: { title: '設定' } },
  ],
})

// Viewers cannot change settings.
router.beforeEach((to) => (to.name === 'settings' && readOnly() ? { name: 'meter' } : true))

export default router
