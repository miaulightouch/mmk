// Browser-only stand-in for the backend that answers with saved fights the app really produced (vite dev server
// only; the UI's end-to-end tests run on it, e2e/). Each fight is e2e/fixtures/<id>.json, written from a record
// file by src-tauri/src/e2e_fixtures.rs and made anonymous by tools/e2e-fixtures.mjs; names.json is the game's
// names those fights use.
//
// ?fixture=102,123     the saved fights there are
// &live=106            this one played as the live fight, from its start (&speed=4: four times its pace)
// &viewer              a page opened from another device (the phone's remote view)
import type { Backend } from '@/lib/backend'
import type {
  Config,
  EncounterSummary,
  GameNames,
  HitLog,
  MeterView,
  ReplayFrame,
  Status,
  TimelineDetail,
} from '@/types'

/** One fight, as the app answers for it. */
export interface Fixture {
  summary: EncounterSummary
  /** The fight played again, every couple of seconds up to its end (`replay_view`). */
  frames: ReplayFrame[]
  detail: TimelineDetail
  /** Hits of a few players, each with their pets (`encounter_hits`). */
  hits: { who: number[]; log: HitLog }[]
}

/** Where the page asks for a game icon: the tests answer with a PNG as the app does (e2e/lib.ts), a little later, as
 * an image off the network arrives after the page is laid out. Elsewhere none loads (the icon is hidden, as a
 * broken one is). */
const ICONS = '/__e2e_icon/'

export async function createFixture(): Promise<Backend> {
  const params = new URLSearchParams(location.search)
  const base = '/e2e/fixtures/'
  const get = <T>(file: string) =>
    fetch(base + file, { cache: 'no-store' }).then((r) => {
      if (!r.ok) throw new Error(`fixture ${file}: HTTP ${r.status}`)
      return r.json() as Promise<T>
    })
  const ids = (params.get('fixture') || '').split(',').filter(Boolean).map(Number)
  const liveId = params.has('live') ? Number(params.get('live')) : null
  const speed = Number(params.get('speed') || 1)
  const all = [...new Set([...ids, ...(liveId === null ? [] : [liveId])])]
  const [names, ...loaded] = await Promise.all([
    get<GameNames>('names.json'),
    ...all.map((id) => get<Fixture>(`${id}.json`)),
  ])
  const fights = new Map(all.map((id, i) => [id, loaded[i]!]))
  const fight = (id: number) => {
    const f = fights.get(id)
    if (!f) throw '找不到這場戰鬥的紀錄'
    return f
  }

  const handlers: Record<string, ((p: unknown) => void)[]> = {}
  const emit = (name: string, payload: unknown) => (handlers[name] || []).forEach((h) => h(payload))
  let config: Config = {
    device: 'fixture',
    deviceDescription: 'Fixture',
    deviceManual: false,
    port: 16000,
    idleSecs: 20,
    chartStep: 1,
    chartActors: 6,
    gpuAcceleration: false,
    historyDays: 30,
    throttleUi: true,
    recordFields: false,
    saveCaptures: false,
    captureLimitBy: 'days',
    captureDays: 7,
    captureCount: 200,
    captureDir: '',
    webEnabled: false,
    webPort: 16800,
    webTailscale: false,
    webKey: '',
    closeAction: 'tray',
    startInTray: false,
    prefs: null,
  }
  const usage = { appCpu: 0.1, webviewCpu: 0.4, appMb: 9, webviewMb: 70, webviewProcs: 4 }
  let state: Status['state'] = liveId === null ? 'idle' : 'live'
  const status = (): Status => ({
    state,
    source: 'fixture',
    error: null,
    packets: 0,
    frames: 0,
    messages: 0,
    flows: 0,
    dropped: 0,
    gaps: 0,
    latencyAvgMs: 0.04,
    latencyMaxMs: 0.2,
    usage,
  })

  /** The live fight's view so far; null before it starts and once it is saved. */
  let live: MeterView | null = null
  const saved = () =>
    [...fights.values()].filter((f) => f.summary.id !== liveId || state !== 'live').map((f) => f.summary)
  const history = () => saved().sort((a, b) => a.start - b.start)

  /** The live fight's frames sent as the app sends its updates, at their pace (times `speed`). */
  async function play() {
    const f = fight(liveId!)
    const t0 = performance.now()
    for (const fr of f.frames) {
      const wait = (fr.at * 1000) / speed - (performance.now() - t0)
      if (wait > 0) await new Promise((r) => setTimeout(r, wait))
      live = fr.view
      emit('meter', live)
      emit('status', status())
    }
    state = 'idle'
    live = null
    emit('status', status())
    emit('history', history())
  }

  const final = (f: Fixture) => f.frames[f.frames.length - 1]!
  const commands: Record<string, (args: Record<string, unknown>) => unknown> = {
    get_config: () => config,
    set_config: ({ config: c }) => {
      config = c as Config
    },
    set_prefs: ({ prefs }) => {
      config = { ...config, prefs: prefs as Config['prefs'] }
    },
    status,
    encounters: history,
    encounter: ({ id }) =>
      id === liveId && live ? live : fights.has(id as number) ? final(fight(id as number)).view : null,
    // Whole, also when asked from a point on: the page takes a detail without `from` as it is (lib/detail.ts).
    encounter_detail: ({ id }) => (fights.has(id as number) ? fight(id as number).detail : null),
    encounter_hits: ({ id, who }) => {
      // By the player (the first of `who`): pets past the view's actors are not in the fixture's `who`.
      const ids = who as number[]
      const h = fight(id as number).hits.find((x) => ids.includes(x.who[0]!))
      if (!h) throw `測資沒有這些人的逐擊資料：${ids.join()}`
      return h.log
    },
    // The frame nearest before `at`.
    replay_view: ({ id, at }) => {
      const f = fight(id as number)
      const end = final(f).end
      const t = Math.min(Math.max(Number(at) || 0, 0), end)
      let fr = f.frames[0]!
      for (const x of f.frames) if (x.at <= t + 1e-9) fr = x
      return { view: fr.view, at: t, end }
    },
    replay_detail: ({ id }) => fight(id as number).detail,
    delete_encounters: () => 0,
    export_encounter: ({ id }) => `C:\\fixture\\mmk-${id}.json`,
    export_record: ({ id }) => `C:\\fixture\\MMK-${id}.mmkr`,
    dev_recordings: () => ({ dataDir: null, recordings: [] }),
    dev_replay: () => {},
    list_devices: () => [{ name: 'fixture', description: 'Fixture' }],
    detect_devices: () => [{ name: 'fixture', description: 'Fixture' }],
    start_live: () => {},
    stop: () => {},
    open_captures_dir: () => {},
    has_captures: () => false,
    game_names: () => names,
    icons_ready: () => true,
    web_access: () => ({ running: false, error: null, urls: [] }),
    app_version: () => '0.0.0-fixture',
    update_state: () => ({ latest: null, checked: true, checking: false, error: null }),
    check_update: () => ({ latest: null, checked: true, checking: false, error: null }),
    install_update: () => false,
  }

  if (liveId !== null) setTimeout(play, 300)
  return {
    invoke: async <T>(cmd: string, args?: Record<string, unknown>) => {
      const c = commands[cmd]
      if (!c) throw `fixture: no command ${cmd}`
      return c(args || {}) as T
    },
    listen: async <T>(name: string, cb: (p: T) => void) => {
      ;(handlers[name] ||= []).push(cb as (p: unknown) => void)
      return () => {}
    },
    icon: (kind, name) => `${ICONS}${kind}/${name}.png`,
    readOnly: params.has('viewer'),
  }
}
