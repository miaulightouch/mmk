// Browser-only stand-in for the Tauri backend (vite dev server only).
// Plays src/dev/views.jsonl (made by `mmk-cli replay <pcap> --views src/dev/views.jsonl`).
// Optional: src/dev/names.json (a copy of the app's names cache) and src/dev/icons/ (mmk-cli icons src/dev/icons).
// Add ?party to the URL to add synthetic party members, ?speed=4 to play faster,
// ?captures as if recordings were left in their folder, ?viewer as a page opened from another device.
import type { Backend } from '@/lib/backend'
import type { ActorKind, Config, EffectSpan, EncounterSummary, EngineState, HitView, MeterView, Status, TimelineDetail } from '@/types'

export function createMock(): Backend {
  const params = new URLSearchParams(location.search)
  let speed = Number(params.get('speed') || 1)
  const handlers: Record<string, ((p: unknown) => void)[]> = {}
  const emit = (name: string, payload: unknown) => (handlers[name] || []).forEach((h) => h(payload))
  // What this stand-in starts with; the app's own defaults are in src-tauri/src/lib.rs (Config::default).
  let config: Config = { device: 'mock', deviceDescription: 'Mock NIC', deviceManual: false, port: 16000, idleSecs: 20, chartStep: 1, chartActors: 6, gpuAcceleration: false, historyDays: 30, throttleUi: true, recordFields: false, saveCaptures: false, captureLimitBy: 'days', captureDays: 7, captureCount: 200, captureDir: '', webEnabled: false, webPort: 16800, webKey: '', webTailscale: false, closeAction: 'tray', startInTray: false, prefs: null }
  let last: MeterView | null = null
  let history: EncounterSummary[] = []
  let playing = false
  /** Fights deleted here; the recording still has them. */
  const deleted = new Set<number>()

  function party(v: MeterView): MeterView {
    if (!params.has('party') || !v.actors.length) return v
    const base = v.actors[0]!
    // ?party=N: N members (4 by default), each doing less than the one before.
    const many = Number(params.get('party')) || 4
    const shares = many === 4 ? [0.82, 0.61, 0.33, 0.12] : Array.from({ length: many }, (_, i) => 0.95 * 0.88 ** i)
    const NAMES = ['長腿妖精', '小敢', '剎月', '彌漫', '花好月圓', '名字很長很長的冒險者一號', '夜貓', '白熊', '藍莓', '可可']
    const fake = shares.map((f, i) => {
      const scale = (x: number) => Math.round(x * f)
      return {
        ...base,
        id: 90000001 + i,
        name: i < NAMES.length ? NAMES[i]! : `隊友${i + 1}`,
        kind: 'player' as ActorKind,
        job: [323147599, 413919140, 1468161402, 1443648579][i % 4]!,
        total: scale(base.total),
        dps: base.dps * f,
        maxHit: scale(base.maxHit),
        hits: Math.max(1, Math.round(base.hits * (0.7 + i * 0.2))),
        skills: base.skills.map((s) => ({ ...s, total: scale(s.total) })),
        timeline: i < 3 || many !== 4 ? base.timeline.map(scale) : [],
        // Uses come only with the top ones' timelines in the app.
        casts: i < 5 ? base.casts : [],
      }
    })
    // ?pets: two pets for the recorded player, one for the first party member.
    const pets = !params.has('pets')
      ? []
      : [
          [base.id, 0.3],
          [base.id, 0.18],
          [90000001, 0.22],
        ].map(([owner, f], i) => ({
          ...base,
          id: 91000001 + i,
          name: null,
          kind: 'pet' as ActorKind,
          job: null,
          pet: [0, owner!] as [number, number],
          total: Math.round(base.total * f!),
          dps: base.dps * f!,
          timeline: base.timeline.map((x) => Math.round(x * f!)),
        }))
    const actors = [...v.actors, ...fake, ...pets].sort((a, b) => b.total - a.total)
    const total = actors.reduce((s, a) => s + a.total, 0)
    actors.forEach((a) => (a.share = a.total / total))
    // Our side's timeline grows with the members added, as the app's counts everyone.
    const f = v.total ? total / v.total : 1
    return {
      ...v,
      actors,
      total,
      dps: total / v.duration,
      actorCount: actors.length,
      hits: actors.reduce((s, a) => s + a.hits, 0),
      timeline: v.timeline.map((x) => Math.round(x * f)),
      hitTimeline: v.hitTimeline.map(([h, c]) => [Math.round(h * f), Math.round(c * f)] as [number, number]),
    }
  }

  const usage = { appCpu: 0.1, webviewCpu: 0.4, appMb: 9, webviewMb: 70, webviewProcs: 4 }
  const status = (state: EngineState): Status => ({ state, source: 'dev/views.jsonl', error: null, packets: 0, frames: 0, messages: 0, flows: 0, dropped: 0, gaps: 0, latencyAvgMs: 0.04, latencyMaxMs: 0.2, usage })

  async function play() {
    if (playing) return
    playing = true
    const text = await fetch('/src/dev/views.jsonl', { cache: 'no-store' })
      .then((r) => r.text())
      .catch(() => '')
    const views = text
      .split('\n')
      .filter(Boolean)
      .map((l) => JSON.parse(l) as { t: number; meter: MeterView; history: EncounterSummary[] })
    const t0 = performance.now()
    emit('status', status('live'))
    for (const v of views) {
      const wait = (v.t * 1000) / speed - (performance.now() - t0)
      if (wait > 0) await new Promise((r) => setTimeout(r, wait))
      last = party(v.meter)
      history = v.history.filter((e) => !deleted.has(e.id))
      emit('meter', last)
      emit('history', history)
      emit('status', status('live'))
    }
    emit('status', status('idle'))
    playing = false
  }

  const commands: Record<string, (args: Record<string, unknown>) => unknown> = {
    get_config: () => config,
    set_config: ({ config: c }) => {
      config = c as Config
    },
    status: () => status('idle'),
    encounters: () => history,
    encounter: ({ id }) => (last && last.id === id ? last : null),
    // Each point's damage split among the actor's skills by a fixed pseudo-random weight.
    // With `from`, the points from there on, each skill with what it had before; actors not in `have` whole (lib/detail.ts).
    encounter_detail: ({ id, from, have }) => {
      if (!last || last.id !== id) return null
      const actors = last.actors
        .filter((a) => a.timeline.length && a.skills.length)
        .map((a) => {
          const skills = a.skills.map((s) => ({ id: s.id, total: 0, points: [] as [number, number, number, number][] }))
          a.timeline.forEach((dmg, i) => {
            if (!dmg) return
            const w = a.skills.map((s, j) => s.total * (((i * 7 + j * 13) % 5) + 0.2))
            const sum = w.reduce((x, y) => x + y, 0) || 1
            w.forEach((x, j) => {
              const d = Math.round((dmg * x) / sum)
              if (!d) return
              skills[j]!.points.push([i, d, 1 + (j % 3), j % 2])
              skills[j]!.total += d
            })
          })
          return { id: a.id, skills: skills.filter((s) => s.total).sort((x, y) => y.total - x.total) }
        })
      if (typeof from !== 'number') return { step: last.step || 1, actors }
      const known = (have as number[] | undefined) ?? []
      const cut = actors.map((a) => {
        if (!known.includes(a.id)) return a
        const skills = a.skills.map((s) => {
          const had = s.points.filter((p) => p[0] < from)
          const before = had.reduce<[number, number]>((t, p) => [t[0] + p[1], t[1] + p[2]], [0, 0])
          return { ...s, before, points: s.points.filter((p) => p[0] >= from) }
        })
        return { ...a, skills }
      })
      return { step: last.step || 1, from, actors: cut }
    },
    // Hits made up from the detail: each point's damage in its hits, one in five critical; a frozen
    // target's stacks rising one a hit and set off at 25, and a buff of the player's now and then.
    encounter_hits: ({ id, who }) => {
      const d = commands.encounter_detail!({ id }) as TimelineDetail | null
      if (!d) throw '找不到這場戰鬥的紀錄'
      const ids = who as number[]
      const hits: HitView[] = []
      for (const a of d.actors)
        if (ids.includes(a.id))
          for (const sk of a.skills)
            for (const [i, dmg, n] of sk.points)
              for (let k = 0; k < n; k++) {
                const t = Math.round(((i + (k + 0.5) / n) * d.step) * 1000) / 1000
                const crit = (i * 31 + k * 7 + sk.id) % 5 === 0
                hits.push({ t, seq: 0, src: a.id, dst: 9000, skill: sk.id, amount: Math.round((dmg / n) * (crit ? 1.6 : 0.85)), crit, tags: [], absorbed: 0, calc: null })
              }
      hits.sort((x, y) => x.t - y.t)
      // Events in order: each hit a place, its stack change just before it.
      hits.forEach((h, i) => (h.seq = i * 2 + 1))
      const effects: EffectSpan[] = []
      let stacks = 0,
        from = 0,
        steps: [number, number, number][] = []
      for (const h of hits) {
        if (!steps.length) from = h.t
        stacks++
        steps.push([h.t, stacks, h.seq - 1])
        if (stacks >= 25) {
          effects.push({ entity: 9000, caster: ids[0]!, key: 1176727415, from, to: h.t, fromSeq: steps[0]![2], toSeq: h.seq + 1, stacks: steps })
          stacks = 0
          steps = []
        }
      }
      for (let t = 5; t < (hits.at(-1)?.t ?? 0); t += 30)
        effects.push({ entity: ids[0]!, caster: ids[0]!, key: 1214769013, from: t, to: t + 12, fromSeq: 0, toSeq: null, stacks: [[t, 1, 0]] })
      return { hits, effects, hasEffects: true }
    },
    delete_encounters: ({ ids }) => {
      const gone = (ids as number[]).filter((id) => id !== last?.id && history.some((e) => e.id === id))
      gone.forEach((id) => deleted.add(id))
      history = history.filter((e) => !deleted.has(e.id))
      emit('history', history)
      return gone.length
    },
    export_encounter: ({ id }) => `C:\\Users\\mock\\Downloads\\mmk-${id}.json`,
    export_record: ({ id, anonymize }) => `C:\\Users\\mock\\Downloads\\MMK-${id}${anonymize ? '-anon' : ''}.mmkr`,
    // A fight played again: the last view cut to `at` seconds (its numbers scaled to the share of the time).
    replay_view: ({ id, at }) => {
      if (!last) throw '找不到這場戰鬥的紀錄'
      const end = last.duration
      const t = Math.min(Math.max(Number(at) || 0, 0), end)
      const f = end ? t / end : 1
      const n = Math.ceil(t / (last.step || 1))
      const actors = last.actors.map((a) => ({ ...a, total: Math.round(a.total * f), hits: Math.round(a.hits * f), timeline: a.timeline.slice(0, n) }))
      const view = { ...last, id: id as number, duration: t, total: Math.round(last.total * f), hits: Math.round(last.hits * f), timeline: last.timeline.slice(0, n), actors }
      return { view, at: t, end }
    },
    replay_detail: () => (last ? commands.encounter_detail!({ id: last.id }) : null),
    dev_recordings: () => ({ dataDir: 'D:\\mock\\data', recordings: [{ name: 'views.jsonl', path: 'src/dev/views.jsonl', bytes: 1 << 20, modified: Date.now() / 1000 }] }),
    dev_replay: ({ path, speed: s }) => {
      if (path) {
        speed = Number(s) || 1
        void play()
      }
    },
    list_devices: () => [{ name: 'mock', description: 'Mock NIC' }],
    detect_devices: () => [{ name: 'mock', description: 'Mock NIC' }],
    start_live: () => void play(),
    stop: () => {},
    open_captures_dir: () => {},
    has_captures: () => params.has('captures'),
    game_names: () =>
      fetch('/src/dev/names.json')
        .then((r) => (r.ok ? r.json() : null))
        .catch(() => null),
    icons_ready: () =>
      fetch('/src/dev/icons/stamp')
        .then((r) => r.ok && !r.headers.get('content-type')?.includes('html'))
        .catch(() => false),
    app_version: () => '0.0.0-dev',
    tailscale_installed: () => true,
    // ?update: a newer version is on offer.
    update_state: () => ({ latest: params.has('update') ? '9.9.9' : null, checked: true, checking: false, error: null }),
    check_update: () => ({ latest: params.has('update') ? '9.9.9' : null, checked: true, checking: false, error: null }),
    install_update: async () => {
      for (let got = 0; got <= 10; got++) {
        emit('update-progress', [got << 20, 10 << 20])
        await new Promise((r) => setTimeout(r, 150))
      }
      // ?update=reopen: installed, but the new version could not be started.
      if (params.get('update') === 'reopen') return false
      throw '（模擬）無法替換程式'
    },
  }

  setTimeout(play, 300)
  return {
    invoke: async <T,>(cmd: string, args?: Record<string, unknown>) => commands[cmd]?.(args || {}) as T,
    listen: async <T,>(name: string, cb: (p: T) => void) => {
      ;(handlers[name] ||= []).push(cb as (p: unknown) => void)
      return () => {}
    },
    icon: (kind, name) => `/src/dev/icons/${kind}/${name}.png`,
    readOnly: params.has('viewer'),
  }
}
