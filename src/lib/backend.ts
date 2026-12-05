// One seam to the Tauri backend, so the UI can also run in a plain browser against a mock.
import { convertFileSrc, invoke as tauriInvoke } from '@tauri-apps/api/core'
import type { Tail } from '@/lib/tail'
import type { Config, DeviceInfo, EncounterSummary, GameNames, HitLog, MeterView, Prefs, ReplayFrame, Status, TimelineDetail, UpdateState, WebAccess } from '@/types'

export interface Backend {
  invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T>
  listen<T>(event: string, cb: (payload: T) => void): Promise<() => void>
  /** URL of a cached game icon. */
  icon(kind: 'skill' | 'job', name: string): string
  /** Viewing only: no settings, no starting or stopping the capture. */
  readOnly?: boolean
}

const tauri: Backend = {
  invoke: (cmd, args) => tauriInvoke(cmd, args),
  // Events sent to this window (and those sent to all), not those meant for other windows. Loaded on first
  // use, so pages opened from other devices don't carry the window code.
  listen: async (event, cb) => {
    const { getCurrentWebviewWindow } = await import('@tauri-apps/api/webviewWindow')
    return getCurrentWebviewWindow().listen(event, (e) => cb(e.payload as never))
  },
  icon: (kind, name) => `${convertFileSrc('', 'icon')}${kind}/${name}.png`,
}

let backend: Backend = tauri
export const inTauri = '__TAURI_INTERNALS__' in window
export function useBackend(b: Backend) {
  backend = b
}

/** The UI is a viewer (opened from another device). */
export const readOnly = () => backend.readOnly === true

export const iconUrl = (kind: 'skill' | 'job', name: string) => backend.icon(kind, name)
export const listen = <T>(event: string, cb: (payload: T) => void) => backend.listen<T>(event, cb)
const call = <T>(cmd: string, args?: Record<string, unknown>) => backend.invoke<T>(cmd, args)

export const api = {
  getConfig: () => call<Config>('get_config'),
  setConfig: (config: Config) => call<void>('set_config', { config }),
  setPrefs: (prefs: Prefs) => call<void>('set_prefs', { prefs }),
  status: () => call<Status>('status'),
  encounters: () => call<EncounterSummary[]>('encounters'),
  /** The live fight's carries the number of the last update it includes (see lib/tail.ts). */
  encounter: (id: number) => call<Tail | null>('encounter', { id }),
  /** With `from`, the live fight's detail from that point on only, for the actors in `have` (others
   * whole); see src/lib/detail.ts. */
  encounterDetail: (id: number, from?: number, have?: number[]) => call<TimelineDetail | null>('encounter_detail', { id, from, have }),
  listDevices: () => call<DeviceInfo[]>('list_devices'),
  detectDevices: () => call<DeviceInfo[]>('detect_devices'),
  startLive: () => call<void>('start_live'),
  openCapturesDir: () => call<void>('open_captures_dir'),
  /** The recordings folder holds files. */
  hasCaptures: () => call<boolean>('has_captures'),
  gameNames: () => call<GameNames | null>('game_names'),
  iconsReady: () => call<boolean>('icons_ready'),
  webAccess: () => call<WebAccess>('web_access'),
  tailscaleInstalled: () => call<boolean>('tailscale_installed'),
  appVersion: () => call<string>('app_version'),
  /** What the app's last look for an update found (it looks at start and every few hours; changes come as `update-state` events). */
  updateState: () => call<UpdateState>('update_state'),
  /** Look for an update now. */
  checkUpdate: () => call<UpdateState>('check_update'),
  /** Install the newer version and restart into it (progress: `update-progress` events). False: installed,
   * but it could not be started; MMK has to be opened again by hand. */
  installUpdate: () => call<boolean>('install_update'),
  /** Delete saved fights (never the live one); returns how many were. */
  deleteEncounters: (ids: number[]) => call<number>('delete_encounters', { ids }),
  /** Save a fight as JSON in Downloads and show it there; returns the file's path. */
  exportEncounter: (id: number) => call<string>('export_encounter', { id }),
  /** Save a fight's record file (.mmkr) in Downloads and show it there, with other players' names taken out when
   * `anonymize`; returns the file's path. */
  exportRecord: (id: number, anonymize: boolean) => call<string>('export_record', { id, anonymize }),
  /** A saved fight as it stood `at` seconds in, for playing it again in this viewer only (each keeps its own
   * clock; the live fight and other viewers are not affected). */
  replayView: (id: number, at: number) => call<ReplayFrame>('replay_view', { id, at }),
  /** A saved fight's per-skill timeline as it stood `at` seconds in. */
  replayDetail: (id: number, at: number) => call<TimelineDetail>('replay_detail', { id, at }),
  /** A saved fight's hits by `who` (a player and their pets), and the status effects on them and whom they hit. */
  encounterHits: (id: number, who: number[]) => call<HitLog>('encounter_hits', { id, who }),
  /** Dev builds only (the call fails in others): the recordings that can be replayed, newest first. */
  devRecordings: () => call<DevReplayInfo>('dev_recordings'),
  /** Dev builds only: play a recording at `speed` times its pace in place of capturing, or capture again (no path). */
  devReplay: (path: string | null, speed = 1) => call<void>('dev_replay', { path, speed }),
}

/** What can be replayed (dev builds). */
export interface DevReplayInfo {
  /** The data folder of its own (MMK_DATA_DIR) that replays need; null when MMK was started without one. */
  dataDir: string | null
  recordings: DevRecording[]
}

/** A recording, for replaying (dev builds). */
export interface DevRecording {
  name: string
  path: string
  bytes: number
  /** Unix seconds. */
  modified: number
}
