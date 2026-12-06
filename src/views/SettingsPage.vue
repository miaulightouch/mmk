<script setup lang="ts">
// Settings, one page in tabs so nothing scrolls. Saving goes back to the meter.
// The form starts as a copy of the app's settings: their defaults live in the app only (src-tauri/src/lib.rs).
import { TabsContent, TabsList, TabsRoot, TabsTrigger } from 'reka-ui'
import { computed, onMounted, ref, watch } from 'vue'
import SettingRow from '@/components/SettingRow.vue'
import Icon from '@/components/Icon.vue'
import NumberField from '@/components/ui/NumberField.vue'
import Select from '@/components/ui/Select.vue'
import Toggle from '@/components/ui/Toggle.vue'
import { api, type DevReplayInfo } from '@/lib/backend'
import type { Units } from '@/lib/format'
import { useNarrow } from '@/lib/media'
import { useBack, useEscape } from '@/lib/nav'
import { useAppStore } from '@/stores/app'
import { useMeterStore } from '@/stores/meter'
import { usePrefsStore } from '@/stores/prefs'
import { useUpdateStore } from '@/stores/update'
import type { Config, DeviceInfo } from '@/types'

const app = useAppStore()
const meter = useMeterStore()
const prefs = usePrefsStore()
const update = useUpdateStore()
const back = useBack()
useEscape(back)
const narrow = useNarrow()

const TABS = [
  { key: 'capture', text: '擷取', title: '網路擷取' },
  { key: 'display', text: '顯示', title: '顯示' },
  { key: 'window', text: '視窗', title: '視窗與系統匣' },
  { key: 'web', text: '遠端檢視', title: '遠端檢視' },
  { key: 'dev', text: '開發', title: '開發用' },
  { key: 'about', text: '關於', title: '關於 MMK' },
] as const
const tab = ref<string>('capture')
/** The dev tab in dev builds (where `dev` is known), and in others while recordings are left to find. */
const tabs = computed(() => TABS.filter((t) => t.key !== 'dev' || dev.value || hasCaptures.value))

/** Tailscale is installed here, so its integration can be turned on; asked when the 遠端檢視 tab opens. */
const tailscale = ref(false)
watch(tab, (t) => {
  if (t === 'web') void api.tailscaleInstalled().then((x) => (tailscale.value = x), () => {})
})
/** Under the Tailscale button. */
const tailscaleHint = computed(() => {
  if (!tailscale.value && !form.value?.webTailscale) return '這台電腦沒有安裝 Tailscale。'
  return form.value?.webTailscale
    ? '已啟用：從 Tailscale 網路以安全連線（https）開啟，手機可以保持螢幕常亮。需要在 Tailscale 管理後台開啟 HTTPS。'
    : '啟用後，從 Tailscale 網路以安全連線（https）開啟，手機可以保持螢幕常亮。需要在 Tailscale 管理後台開啟 HTTPS。'
})

// The app looks for updates at start and every few hours; again here if no look has got through yet.
watch(tab, (t) => {
  if (t !== 'about') return
  void update.loadVersion()
  if (!update.checked) void update.check()
})
/** Where the update stands, under 更新. */
const updateText = computed(() => {
  if (update.reopen) return `已更新到 v${update.latest}，但無法自動重新啟動：請關閉後重新開啟 MMK。`
  if (update.installing) return update.progress === null ? '下載中…' : `下載中 ${Math.round(update.progress * 100)}%`
  if (update.error) return update.error
  if (update.checking) return '檢查中…'
  if (update.latest) return `有新版本 v${update.latest}，會下載並替換這個 MMK.exe，再重新啟動。`
  return update.checked ? '已是最新版本。' : ''
})

const HINT = '自動偵測：找出有遊戲流量的網卡。'
const devices = ref<DeviceInfo[]>([])
const msg = ref(HINT)
/** What went wrong with the last action on this page, shown above the buttons. */
const error = ref('')

/** The app's settings, and this device's display preferences. */
type Form = Config & { showPets: boolean; smoothSecs: number; units: Units; foldPets: boolean; hideSmall: boolean }
const form = ref<Form | null>(null)

function fill(c: Config) {
  form.value = {
    ...(JSON.parse(JSON.stringify(c)) as Config),
    // Empty: detected each time the game starts.
    device: (c.deviceManual && c.device) || '',
    recordFields: !!c.recordFields,
    showPets: prefs.showPets,
    smoothSecs: prefs.smoothSecs,
    units: prefs.units,
    foldPets: prefs.foldPets,
    hideSmall: prefs.hideSmall,
  }
}
// Opened straight from a link, the settings may come a moment later.
if (app.config) fill(app.config)
else {
  const stop = watch(
    () => app.config,
    (c) => {
      if (!c) return
      fill(c)
      stop()
    },
  )
}

async function detect() {
  msg.value = '偵測中…'
  try {
    const found = await api.detectDevices()
    msg.value = found.length ? `有遊戲流量：${found.map((d) => d.description).join('、')}` : '沒有遊戲流量，請先進入遊戲世界。'
  } catch (e) {
    msg.value = String(e)
  }
}

/** A number typed in the form; what was saved before when the field is empty or zero. */
const or = (v: unknown, prev: number) => Number(v) || prev
const atLeast1 = (v: unknown, prev: number) => Math.max(1, Math.round(or(v, prev)))

async function save() {
  const f = form.value
  const c = app.config
  if (!f || !c) return
  const { showPets, smoothSecs, units, foldPets, hideSmall, ...cfg } = f
  const chartActors = Math.min(32, atLeast1(cfg.chartActors, c.chartActors))
  const restep = cfg.chartStep !== c.chartStep || chartActors !== c.chartActors
  error.value = ''
  try {
    await prefs.setPrefs({ showPets, smoothSecs, units, foldPets, hideSmall })
    await app.saveConfig({
      ...cfg,
      device: cfg.device || null,
      deviceManual: !!cfg.device,
      deviceDescription: devices.value.find((d) => d.name === cfg.device)?.description || null,
      port: or(cfg.port, c.port),
      idleSecs: or(cfg.idleSecs, c.idleSecs),
      chartActors,
      historyDays: atLeast1(cfg.historyDays, c.historyDays),
      recordFields: !!cfg.recordFields,
      captureDays: atLeast1(cfg.captureDays, c.captureDays),
      captureCount: atLeast1(cfg.captureCount, c.captureCount),
      captureDir: (cfg.captureDir ?? '').trim(),
      webPort: Math.min(65535, Math.max(1024, Math.round(or(cfg.webPort, c.webPort)))),
      prefs: c.prefs ?? null,
    })
    if (restep) await meter.refresh()
  } catch (e) {
    error.value = `儲存失敗：${e}`
    return
  }
  back()
}

/** A new access key: links made with the old one stop working once saved. */
function newKey() {
  if (form.value) form.value.webKey = Array.from(crypto.getRandomValues(new Uint8Array(16)), (b) => b.toString(16).padStart(2, '0')).join('')
}

async function openCaptures() {
  error.value = ''
  try {
    await api.openCapturesDir()
  } catch (e) {
    error.value = `無法開啟錄檔資料夾：${e}`
  }
}

/** Choices of the selects below. */
const deviceOptions = computed(() => [{ value: '', text: '自動偵測' }, ...devices.value.map((d) => ({ value: d.name, text: d.description || d.name }))])
const STEPS = [1, 0.5, 0.2, 0.1].map((s) => ({ value: s, text: `每 ${s} 秒一點` }))
const SMOOTH = [
  { value: 1, text: '1 秒（最短）' },
  { value: 3, text: '3 秒' },
  { value: 5, text: '5 秒' },
]
const UNITS: { value: Units; text: string }[] = [
  { value: 'cjk', text: '萬、億' },
  { value: 'en', text: 'K、M、B' },
]
const CLOSE_ACTIONS = [
  { value: 'tray', text: '收進系統匣' },
  { value: 'exit', text: '結束程式' },
] as const
const LIMIT_BY = [
  { value: 'days', text: '最近幾天' },
  { value: 'count', text: '最近幾份' },
] as const

// Replaying a recording in place of capturing: dev builds only (devRecordings fails in others).
/** What can be replayed; null in release builds, where the section is left out. */
const dev = ref<DevReplayInfo | null>(null)
/** The recordings folder holds files (kept by a dev build or an earlier version). */
const hasCaptures = ref(false)
const recording = ref('')
const speed = ref(1)
const SPEEDS = [1, 2, 4, 8, 16].map((s) => ({ value: s, text: `×${s}` }))
// A name in both folders is marked with the one it is in.
const recordingOptions = computed(() => {
  const list = dev.value?.recordings ?? []
  const twice = new Set(list.filter((r, i) => list.findIndex((o) => o.name === r.name) !== i).map((r) => r.name))
  const dir = dev.value?.dataDir
  return list.map((r) => {
    const where = twice.has(r.name) ? (dir && r.path.startsWith(dir) ? '・本次資料夾' : '・平常的資料夾') : ''
    return { value: r.path, text: `${r.name}（${(r.bytes / 1048576).toFixed(1)} MB${where}）` }
  })
})
/** What the last replay action did, or why it failed. */
const replayMsg = ref('')
const replayFailed = ref(false)
async function replay(path: string | null) {
  replayFailed.value = false
  try {
    await api.devReplay(path, speed.value)
    replayMsg.value = path ? '開始重播。' : '已回到擷取。'
  } catch (e) {
    replayMsg.value = String(e)
    replayFailed.value = true
  }
}

onMounted(async () => {
  api
    .hasCaptures()
    .then((h) => (hasCaptures.value = h))
    .catch(() => {})
  api
    .devRecordings()
    .then((d) => {
      dev.value = d
      recording.value = d.recordings[0]?.path ?? ''
    })
    .catch(() => (dev.value = null))
  devices.value = await api.listDevices().catch((e) => {
    msg.value = String(e)
    return []
  })
})
</script>

<template>
  <!-- A side list of sections (a row of tabs on top when narrow), each a group of rows: text left, control right. -->
  <TabsRoot
    v-model="tab"
    as="main"
    :orientation="narrow ? 'horizontal' : 'vertical'"
    class="page max-sm:flex-col"
    min-h-0 flex overflow-hidden
  >
    <TabsList
      aria-label="設定分類"
      flex flex-col gap-0.5 w-32 shrink-0 px-2 py-3 bg-panel border-r border-line
      class="max-sm:(flex-row w-auto px-2 py-1 overflow-x-auto border-r-0 border-b)"
    >
      <TabsTrigger
        v-for="t in tabs"
        :key="t.key"
        :value="t.key"
        relative text-left rounded-lg px-3 py-2 text-muted cursor-pointer whitespace-nowrap
        class="hover:(bg-raised text-text) data-[state=active]:(bg-raised text-text) before:(content-empty absolute left-0 inset-y-2 w-1 rounded-full) data-[state=active]:before:bg-accent max-sm:before:(inset-y-auto bottom-0 inset-x-3 w-auto h-0.5)"
      >
        {{ t.text }}
      </TabsTrigger>
    </TabsList>
    <form flex-1 flex flex-col min-w-0 min-h-0 @submit.prevent="save">
      <div flex-1 min-h-0 overflow-auto px-6 py-4 max-sm:p-3>
        <p v-if="!form" class="empty">讀取設定中…</p>
        <template v-else>
          <TabsContent v-for="t in tabs" :key="t.key" :value="t.key" max-w-2xl outline-none>
            <h3 mb-3 text-base font-semibold>{{ t.title }}</h3>
            <div class="card" rounded-xl divide-y divide-line>
              <template v-if="t.key === 'capture'">
                <SettingRow title="網路卡" :hint="msg" one-line wrap>
                  <button type="button" class="btn" @click="detect">測試</button>
                  <Select v-model="form.device" :options="deviceOptions" label="網路卡" w-56 max-sm:flex-1 />
                </SettingRow>
                <SettingRow title="伺服器連接埠" hint="遊戲伺服器使用的 TCP 連接埠。">
                  <input v-model.number="form.port" class="field" w-20 text-right font-mono type="number" min="1" max="65535" aria-label="伺服器連接埠" />
                </SettingRow>
                <SettingRow title="分成新戰鬥" hint="沒有傷害多久後，下一擊算新的一場。">
                  <NumberField v-model="form.idleSecs" unit="秒" :min="1" :max="600" label="分成新戰鬥" />
                </SettingRow>
                <SettingRow title="戰鬥紀錄保留" hint="更早的紀錄會自動刪除。">
                  <NumberField v-model="form.historyDays" unit="天" :min="1" :max="3650" label="戰鬥紀錄保留" />
                </SettingRow>
                <SettingRow title="記錄野外戰鬥" hint="關閉時只記錄副本、深淵與團隊副本。" toggle>
                  <Toggle v-model="form.recordFields" />
                </SettingRow>
              </template>

              <template v-else-if="t.key === 'display'">
                <SettingRow title="列出寵物" hint="在輸出排行與 DPS 圖中顯示寵物。" toggle>
                  <Toggle v-model="form.showPets" />
                </SettingRow>
                <SettingRow title="限制更新頻率" hint="每秒最多約 10 次，減輕大型戰鬥時的負擔。" toggle>
                  <Toggle v-model="form.throttleUi" />
                </SettingRow>
                <SettingRow title="DPS 圖精細度" hint="越細越耗資源。">
                  <Select v-model="form.chartStep" :options="STEPS" label="DPS 圖精細度" w-40 />
                </SettingRow>
                <SettingRow title="DPS 圖畫幾名" hint="即時 DPS 圖只畫輸出前幾名，其餘不畫；戰鬥分析的全體圖把其餘合成一層「其他」。自己一定會畫。">
                  <NumberField v-model="form.chartActors" unit="名" :min="1" :max="32" label="DPS 圖畫幾名" />
                </SettingRow>
                <SettingRow title="召喚物併入主人" hint="戰鬥分析的名單把寵物與同伴算進主人那一列。" toggle>
                  <Toggle v-model="form.foldPets" />
                </SettingRow>
                <SettingRow title="隱藏 &lt;1%" hint="戰鬥分析的名單超過 12 列時，占比不到 1% 的先不列出，名單底下可點開。" toggle>
                  <Toggle v-model="form.hideSmall" />
                </SettingRow>
                <SettingRow title="曲線平滑" hint="取最近幾秒的平均。">
                  <Select v-model="form.smoothSecs" :options="SMOOTH" label="曲線平滑" w-40 />
                </SettingRow>
                <SettingRow title="數字單位" hint="顯示設定也會套用到遠端檢視。">
                  <Select v-model="form.units" :options="UNITS" label="數字單位" w-40 />
                </SettingRow>
                <SettingRow title="GPU 加速" hint="讓介面用顯示卡繪圖。重新啟動 MMK 後生效。" toggle>
                  <Toggle v-model="form.gpuAcceleration" />
                </SettingRow>
              </template>

              <template v-else-if="t.key === 'window'">
                <SettingRow title="關閉視窗時" hint="預設收進系統匣：按 X 不會結束 MMK，仍會擷取、記錄戰鬥並提供遠端檢視，關閉的視窗不佔資源。點系統匣圖示叫回視窗；要結束請用系統匣選單的「結束」。">
                  <Select v-model="form.closeAction" :options="CLOSE_ACTIONS" label="關閉視窗時" w-40 />
                </SettingRow>
                <SettingRow title="啟動時收進系統匣" hint="開啟 MMK 時不顯示視窗。" toggle>
                  <Toggle v-model="form.startInTray" />
                </SettingRow>
              </template>

              <template v-else-if="t.key === 'web'">
                <SettingRow title="讓其他裝置查看" hint="用手機瀏覽器開啟，唯讀。開啟後按標題列的 QR 按鈕取得連結。" toggle>
                  <Toggle v-model="form.webEnabled" />
                </SettingRow>
                <SettingRow title="連接埠" hint="第一次開啟時 Windows 防火牆會詢問，請允許。" :off="!form.webEnabled">
                  <input v-model.number="form.webPort" class="field" w-20 text-right font-mono type="number" min="1024" max="65535" :disabled="!form.webEnabled" aria-label="連接埠" />
                </SettingRow>
                <SettingRow title="存取密鑰" hint="重新產生後，舊連結就會失效。" :off="!form.webEnabled">
                  <code font-mono text-xs select-all>{{ form.webKey || '—' }}</code>
                  <button type="button" class="btn" :disabled="!form.webEnabled" @click="newKey">重新產生</button>
                </SettingRow>
                <SettingRow title="Tailscale 安全連線" :hint="tailscaleHint" :off="!form.webEnabled">
                  <div flex flex-col items-end gap-1>
                    <button type="button" class="btn" :disabled="!form.webEnabled || (!tailscale && !form.webTailscale)" @click="form.webTailscale = !form.webTailscale">
                      {{ form.webTailscale ? '停用' : '啟用' }}
                    </button>
                    <!-- The certificate is public: its name goes into the Certificate Transparency logs for good. -->
                    <small v-if="tailscale || form.webTailscale" max-w-60 text-right text-xs leading-snug text-warn>啟用後，這台電腦在 Tailscale 的名稱會出現在公開的憑證紀錄，而且無法撤回。</small>
                  </div>
                </SettingRow>
              </template>

              <template v-else-if="t.key === 'dev'">
                <!-- Raw packets are kept by dev builds only. -->
                <template v-if="dev">
                  <SettingRow title="保存封包錄檔" hint="擷取時自動保存原始封包。錄檔含帳號資料，只存在本機，請勿外流。" toggle>
                    <Toggle v-model="form.saveCaptures" />
                  </SettingRow>
                  <SettingRow title="錄檔保留" hint="更早的錄檔會在下次開始擷取時刪除。" :off="!form.saveCaptures">
                    <Select v-model="form.captureLimitBy" :options="LIMIT_BY" label="錄檔保留方式" :disabled="!form.saveCaptures" w-32 />
                    <NumberField
                      v-if="form.captureLimitBy === 'days'"
                      v-model="form.captureDays"
                      unit="天"
                      :min="1"
                      :max="365"
                      label="保留天數"
                      :disabled="!form.saveCaptures"
                    />
                    <NumberField v-else v-model="form.captureCount" unit="份" :min="1" :max="10000" label="保留份數" :disabled="!form.saveCaptures" />
                  </SettingRow>
                  <SettingRow title="錄檔存放位置" hint="完整路徑；留空存在資料夾內的 captures。資料夾內超出保留範圍的 .pcap 會被刪除，請用專用資料夾。" :off="!form.saveCaptures" below>
                    <input
                      v-model="form.captureDir"
                      class="field"
                      w-80
                      max-sm:basis-full
                      font-mono
                      type="text"
                      spellcheck="false"
                      placeholder="（預設）"
                      :disabled="!form.saveCaptures"
                      aria-label="錄檔存放位置"
                    />
                  </SettingRow>
                </template>
                <SettingRow v-if="dev || hasCaptures" title="錄檔資料夾" :hint="dev ? '' : '先前保存的封包錄檔，含帳號資料；不需要可以開啟資料夾刪除。'">
                  <button type="button" class="btn" @click="openCaptures">開啟</button>
                </SettingRow>
                <!-- Dev builds only. -->
                <SettingRow
                  v-if="dev"
                  title="重播錄檔"
                  :hint="replayMsg || (dev.dataDir ? `資料存在 ${dev.dataDir}，不影響正式的設定與紀錄。` : '需要以 MMK_DATA_DIR 指定獨立資料夾啟動 MMK 才能重播。')"
                  :error="replayFailed"
                  below
                >
                  <Select v-model="recording" :options="recordingOptions" label="錄檔" :disabled="!recordingOptions.length" w-56 max-sm:basis-full />
                  <Select v-model="speed" :options="SPEEDS" label="速度" w-20 />
                  <button type="button" class="btn" :disabled="!recording" @click="replay(recording)"><Icon name="play" :size="12" />重播</button>
                  <button type="button" class="btn" @click="replay(null)"><Icon name="stop" :size="12" />停止</button>
                </SettingRow>
              </template>

              <template v-else-if="t.key === 'about'">
                <SettingRow title="版本">
                  <code font-mono text-xs select-all>{{ update.version ? `v${update.version}` : '—' }}</code>
                </SettingRow>
                <SettingRow title="更新" :hint="updateText" live :error="!!update.error && !update.installing">
                  <button v-if="update.latest" type="button" class="btn-primary" :disabled="update.installing || update.reopen" @click="update.install()">更新並重新啟動</button>
                  <button v-else type="button" class="btn" :disabled="update.checking" @click="update.check()">檢查更新</button>
                </SettingRow>
              </template>
            </div>
          </TabsContent>
        </template>
      </div>

      <footer flex items-center justify-end gap-2 px-6 py-2 bg-panel border-t border-line max-sm:px-3>
        <p v-if="error" role="alert" flex-1 min-w-0 text-xs text-bad wrap-anywhere>{{ error }}</p>
        <button type="button" class="btn" min-w-20 @click="back">取消</button>
        <button type="submit" class="btn-primary" min-w-20 :disabled="!form">儲存</button>
      </footer>
    </form>
  </TabsRoot>
</template>
