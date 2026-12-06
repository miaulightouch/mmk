// Shapes of what the backend sends, generated from the Rust types (src-tauri/src/types_ts.rs).
// Do not edit: change the Rust types and run `npm run types`.

export type SkillView = { id: number; total: number; hits: number; crits: number; max: number }

/**
 * Who an actor on our side is.
 */
export type ActorKind = 'self' | 'player' | 'companion' | 'pet' | 'unknown'

export type ActorView = {
  id: number
  /**
   * Character name, when the player was announced to us.
   */
  name: string | null
  kind: ActorKind
  /**
   * Combat job table key (players).
   */
  job: number | null
  /**
   * Monster table key (NPCs).
   */
  npc: number | null
  /**
   * Companion table key (NPCs fighting with us).
   */
  companion: number | null
  /**
   * Pet table key and owner id (pets).
   */
  pet: [number, number] | null
  total: number
  hits: number
  crits: number
  maxHit: number
  dps: number
  share: number
  /**
   * Seconds between this actor's first and last hit.
   */
  active: number
  skills: Array<SkillView>
  /**
   * (entity id, damage, monster table key).
   */
  targets: Array<[number, number, number | null]>
  /**
   * Damage per `MeterView::step`; empty unless the actor is among the top ones charted (`chart`).
   */
  timeline: Array<number>
  /**
   * (seconds since start, skill id) of each skill use; empty unless the timeline is sent.
   */
  casts: Array<[number, number]>
  /**
   * (hits, critical hits) per `MeterView::step`; our own character only.
   */
  hitTimeline: Array<[number, number]>
}

export type MeterView = {
  id: number
  /**
   * Unix seconds of the first hit (packet time).
   */
  start: number
  duration: number
  total: number
  hits: number
  crits: number
  dps: number
  actorCount: number
  /**
   * Seconds covered by each timeline entry.
   */
  step: number
  /**
   * Our side's damage per `step`.
   */
  timeline: Array<number>
  /**
   * Our side's (hits, critical hits) per `step`.
   */
  hitTimeline: Array<[number, number]>
  actors: Array<ActorView>
  /**
   * Channel table key of the zone.
   */
  zone: number | null
  /**
   * (seconds since start, monster table key) of each target broken.
   */
  breaks: Array<[number, number | null]>
  /**
   * Capture→decode latency of the newest event, ms.
   */
  decodeMs: number
}

/**
 * A meter update, or a whole view fetched by command.
 */
export type Tail = {
  /**
   * Index of the first timeline point sent; none in a whole view.
   */
  tailFrom?: number
  /**
   * In a tail, the actors sent whole; the others carry their timelines from `tail_from` on.
   */
  wholeActors?: Array<number>
  /**
   * Number of the update in its stream, from 1; in a fetched view, that of the last update it
   * includes. None for a fight no longer live.
   */
  seq?: number
  /**
   * This run of the app's stream ([`stream_id`]).
   */
  stream: number
  id: number
  /**
   * Unix seconds of the first hit (packet time).
   */
  start: number
  duration: number
  total: number
  hits: number
  crits: number
  dps: number
  actorCount: number
  /**
   * Seconds covered by each timeline entry.
   */
  step: number
  /**
   * Our side's damage per `step`.
   */
  timeline: Array<number>
  /**
   * Our side's (hits, critical hits) per `step`.
   */
  hitTimeline: Array<[number, number]>
  actors: Array<ActorView>
  /**
   * Channel table key of the zone.
   */
  zone: number | null
  /**
   * (seconds since start, monster table key) of each target broken.
   */
  breaks: Array<[number, number | null]>
  /**
   * Capture→decode latency of the newest event, ms.
   */
  decodeMs: number
}

/**
 * Damage of one skill over time, for the fight timeline.
 */
export type SkillSeries = {
  id: number
  total: number
  /**
   * (point index, damage, hits, critical hits), for points with hits only.
   */
  points: Array<[number, number, number, number]>
  /**
   * In a detail cut at a point ([`cut_detail`]): damage and hits of the points left out before it.
   */
  before?: [number, number]
}

export type ActorSeries = {
  id: number
  skills: Array<SkillSeries>
  /**
   * Who it is, with its numbers (no timelines): also for those past the view's [`MAX_ACTORS`].
   */
  actor?: ActorView
}

/**
 * Per-skill damage over time of each actor on our side (also those past the view's [`MAX_ACTORS`]), for
 * the fight analysis.
 */
export type TimelineDetail = {
  /**
   * Seconds per point.
   */
  step: number
  actors: Array<ActorSeries>
  /**
   * Set when cut ([`cut_detail`]): the first point sent.
   */
  from?: number
}

export type EncounterSummary = {
  id: number
  start: number
  duration: number
  total: number
  hits: number
  actors: number
  /**
   * Channel table key of the zone.
   */
  zone: number | null
  topActor: number | null
  topName: string | null
  /**
   * Name of our own character in the fight.
   */
  player: string | null
  current: boolean
}

export type HitView = {
  /**
   * Seconds since the fight's first hit.
   */
  t: number
  /**
   * Place among the record's events: tells apart what came before it at the same time.
   */
  seq: number
  src: number
  dst: number
  skill: number
  amount: number
  crit: boolean
  /**
   * What the game marked the hit with: "crit", "break", "broken", "breakExtended", "killed", "multiHit",
   * "doubleHit", "powerful", "rapid", "counter", "dot", and its element ("ice", "fire", …).
   */
  tags: Array<string>
  /**
   * Damage a shield took instead (not in `amount`).
   */
  absorbed: number
  /**
   * The hit worked out from table values ([crate::calc]): none when what it needs is not known.
   */
  calc: HitCalc | null
}

export type HitCalc = {
  /**
   * The attacker's attack power when they came into view.
   */
  attack: number
  /**
   * Skill coefficient, and its enhancement multiplier.
   */
  coef: number
  enhance: number
  /**
   * attack × coef × enhance.
   */
  base: number
  steps: Array<CalcStep>
  /**
   * base × every step's factor.
   */
  predicted: number
  /**
   * The target's defence power, when the defence step could be worked out from it.
   */
  defence: number | null
  /**
   * What is not known, as one factor: the median of actual / predicted over our hits in this fight, kills
   * left out. With the target's defence known that is over all hits whose target's defence is known;
   * otherwise (defence and all) over our hits on that kind of monster. Inferred.
   */
  target: number | null
  /**
   * actual / (predicted × target): what is left, the game's ±variance included.
   */
  rest: number
  /**
   * Known gaps, in words.
   */
  missing: Array<string>
}

export type CalcStep = {
  kind: StepKind
  factor: number
  /**
   * From fitted constants or an assumed rule, not from the tables.
   */
  inferred: boolean
  sources: Array<CalcSource>
}

/**
 * In the order steps are listed.
 */
export type StepKind =
  | 'atk'
  | 'dmg'
  | 'taken'
  | 'final'
  | 'skillBonus'
  | 'crit'
  | 'multiHit'
  | 'counter'
  | 'break'
  | 'execute'
  | 'defence'
  | 'other'

/**
 * One effect behind a step.
 */
export type CalcSource = {
  /**
   * Buff table key (0: none).
   */
  key: number
  /**
   * A skill that puts it on.
   */
  skill: number | null
  stacks: number
  /**
   * What it adds (per stack × stacks).
   */
  value: number
  /**
   * On the target rather than on the attacker.
   */
  onTarget: boolean
}

/**
 * A status effect while it was on someone, with its stacks as they changed.
 */
export type EffectSpan = {
  /**
   * Who it was on, and who put it on (0: no one told).
   */
  entity: number
  caster: number
  /**
   * Buff table key.
   */
  key: number
  /**
   * Seconds since the fight's first hit: put on, and taken off (none: still on at the end).
   */
  from: number
  to: number | null
  /**
   * Places among the record's events of the same (see [`HitView::seq`]).
   */
  fromSeq: number
  toSeq: number | null
  /**
   * (seconds, stacks, place among the events) from then on, first when put on.
   */
  stacks: Array<[number, number, number]>
}

export type HitLog = {
  /**
   * Hits by those asked for, in order.
   */
  hits: Array<HitView>
  /**
   * Effects on them and on whom they hit.
   */
  effects: Array<EffectSpan>
  /**
   * Whether the record has effects at all (older ones do not).
   */
  hasEffects: boolean
}

export type Usage = {
  /**
   * Percent of the whole machine (all cores = 100).
   */
  appCpu: number
  webviewCpu: number
  /**
   * Private bytes, MB.
   */
  appMb: number
  webviewMb: number
  webviewProcs: number
}

export type EngineState = 'idle' | 'waiting' | 'live' | 'error'

export type Status = {
  state: EngineState
  source: string
  error: string | null
  packets: number
  frames: number
  messages: number
  flows: number
  /**
   * Packets the capture driver dropped, and stream holes skipped.
   */
  dropped: number
  gaps: number
  /**
   * Capture→decode latency over the last second, ms.
   */
  latencyAvgMs: number
  latencyMaxMs: number
  usage: Usage
}

export type Config = {
  /**
   * Npcap device name (\Device\NPF_{…}).
   */
  device: string | null
  deviceDescription: string | null
  /**
   * `device` was picked by hand; otherwise the adapter is detected each time the game starts.
   */
  deviceManual: boolean
  port: number
  idleSecs: number
  /**
   * Update the UI at most 10 times a second (`engine::EMIT_MIN`).
   */
  throttleUi: boolean
  /**
   * Chart resolution, seconds per point (0.1–1).
   */
  chartStep: number
  /**
   * How many actors the live chart draws (have timelines), besides our own character.
   */
  chartActors: number
  /**
   * Let the WebView draw with the GPU: smoother, but its GPU process takes some 100 MB more. Read at
   * start only.
   */
  gpuAcceleration: boolean
  /**
   * Days saved fights are kept.
   */
  historyDays: number
  /**
   * Also record fights in open-world fields.
   */
  recordFields: boolean
  /**
   * Keep a .pcap of every live capture (for checking results afterwards).
   */
  saveCaptures: boolean
  /**
   * How old recordings are cleaned up: by age (`captureDays`) or by number (`captureCount`).
   */
  captureLimitBy: LimitBy
  captureDays: number
  captureCount: number
  /**
   * Folder recordings are saved to (an absolute path); empty: `captures` in the data folder. Older
   * recordings in it are deleted as `capture_limit_by` says, so it should hold recordings only.
   */
  captureDir: string
  /**
   * Serve the meter to other devices (see `web`).
   */
  webEnabled: boolean
  webPort: number
  /**
   * Key web clients need; made on first start.
   */
  webKey: string
  /**
   * Also serve over https on the tailnet, with Tailscale's certificate (src/tailscale.rs); off until turned on.
   */
  webTailscale: boolean
  /**
   * What closing the window does.
   */
  closeAction: CloseAction
  /**
   * Start in the tray, without the window.
   */
  startInTray: boolean
  /**
   * How the meter is shown; None until the UI first saves them.
   */
  prefs: Prefs | null
}

/**
 * Display preferences. Kept here rather than in the window so web clients show the same.
 */
export type Prefs = {
  showPets: boolean
  smoothSecs: number
  /**
   * cjk or en.
   */
  units: 'cjk' | 'en'
  /**
   * Characters marked as our own by hand.
   */
  selfNames: Array<string>
  /**
   * Fight analysis: pets and companions counted in their owner's row.
   */
  foldPets: boolean
  /**
   * Fight analysis: in a list of over a dozen, rows under 1% are left out until asked for.
   */
  hideSmall: boolean
}

export type LimitBy = 'days' | 'count'

/**
 * What closing the window does: close it and keep running in the tray (capturing, recording fights and
 * serving other devices, with no WebView left running), or quit MMK.
 */
export type CloseAction = 'tray' | 'exit'

export type WebAccess = {
  running: boolean
  error: string | null
  urls: Array<AccessUrl>
  /**
   * Why there is no https link (on the tailnet), to show; None when there is one, or while looking.
   */
  httpsOff: string | null
}

export type AccessUrl = {
  /**
   * Network interface name.
   */
  name: string
  url: string
  /**
   * QR code of `url`, as SVG.
   */
  qr: string
}

export type DeviceInfo = { name: string; description: string }

/**
 * Serialized as the UI reads it (`game_names`); `fields` is the app's own.
 */
export type GameNames = {
  skills: { [key in number]: string }
  monsters: { [key in number]: string }
  jobs: { [key in number]: string }
  companions: { [key in number]: string }
  pets: { [key in number]: string }
  /**
   * Zone names by channel table key.
   */
  zones: { [key in number]: string }
  /**
   * Skill button ("1".."6") by skill key, for skills that sit on one.
   */
  slots: { [key in number]: string }
  /**
   * Icon name ([crate::icons]) by skill key.
   */
  skillIcons: { [key in number]: string }
  /**
   * Icon name ([crate::icons]) by combat job key.
   */
  jobIcons: { [key in number]: string }
  /**
   * Names of all status effects, by Buff table key.
   */
  buffs: { [key in number]: string }
}

/**
 * What the last look for an update found. Kept here, so a window made again (from the tray) shows it
 * without looking again.
 */
export type UpdateState = {
  /**
   * A newer version on offer.
   */
  latest: string | null
  /**
   * Looked at least once, successfully.
   */
  checked: boolean
  checking: boolean
  /**
   * Why the last look failed.
   */
  error: string | null
}

/**
 * A saved fight as it stood `at` seconds in.
 */
export type ReplayFrame = {
  view: MeterView
  /**
   * Seconds from the fight's first hit (no further than the end).
   */
  at: number
  /**
   * Seconds from the fight's first hit to the last change of its numbers. What follows, while the fight
   * waits to be over, is left out: it shows nothing new (skill uses after the last hit aside).
   */
  end: number
}
