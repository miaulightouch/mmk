// Make the fights written by src-tauri/src/e2e_fixtures.rs fit to commit, as the UI's test fixtures (e2e/fixtures/):
// every player's name is replaced by a made-up one as long, in the same kinds of characters (so it takes about
// the room the real one did), the same name the same everywhere; and the game's names are cut down to those the
// fights use.
//   node tools/e2e-fixtures.mjs <folder the Rust test wrote> <names.json, the app's names cache> [e2e/fixtures]
import { createHmac, randomBytes } from 'node:crypto'
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const [src, namesFile, out = 'e2e/fixtures'] = process.argv.slice(2)
if (!src || !namesFile) {
  console.error('usage: node tools/e2e-fixtures.mjs <raw folder> <names.json> [out folder]')
  process.exit(1)
}

// Common characters, so a made-up name draws like a real one.
const HAN =
  '月星雲風花雪夜光影心夢天海山林水火木金土石竹梅蘭菊春夏秋冬晨曦朝陽晚霞雨露霜虹彩琴書畫詩歌舞劍刀弓箭盾騎士法師獵人小大白黑紅藍綠紫金銀玉珠寶貓狗熊兔狐狼鷹龍鳳鶴魚喵咪胖瘦甜酸苦辣'
const KANA = 'あいうえおかきくけこさしすせそたちつてとなにぬねのはひふへほまみむめもやゆよらりるれろわん'
const HANGUL = '가나다라마바사아자차카타파하'
const LOWER = 'abcdefghijklmnopqrstuvwxyz'
const UPPER = LOWER.toUpperCase()
const DIGIT = '0123456789'

// A new secret each run, never written anywhere: the repository is public, and with a fixed key anyone could
// hash a guessed name and look for it in the fixtures.
const KEY = randomBytes(32)

/** A made-up name as long as `name`, character by character of the same kind; the same for the same name (in one run). */
function pseudonym(name) {
  const h = createHmac('sha256', KEY).update(name).digest()
  let k = 0
  const pick = (set) => set[h[k++ % h.length] % set.length]
  return [...name]
    .map((c) => {
      const cp = c.codePointAt(0)
      if (cp >= 0x4e00 && cp <= 0x9fff) return pick(HAN)
      if (cp >= 0x3040 && cp <= 0x30ff) return pick(KANA)
      if (cp >= 0xac00 && cp <= 0xd7af) return pick(HANGUL)
      if (/[a-z]/.test(c)) return pick(LOWER)
      if (/[A-Z]/.test(c)) return pick(UPPER)
      if (/[0-9]/.test(c)) return pick(DIGIT)
      return c
    })
    .join('')
}

const files = readdirSync(src).filter((f) => /^\d+\.json$/.test(f))
const fights = files.map((f) => [f, JSON.parse(readFileSync(join(src, f), 'utf8'))])

// Every player's name, from every view.
const real = new Map()
for (const [, d] of fights) {
  for (const fr of d.frames)
    for (const a of fr.view.actors)
      if (a.name && (a.kind === 'player' || a.kind === 'self')) real.set(a.name, pseudonym(a.name))
  for (const n of [d.summary.topName, d.summary.player]) if (n) real.set(n, pseudonym(n))
}
const swap = (v) => {
  if (typeof v === 'string') return real.get(v) ?? v
  if (Array.isArray(v)) return v.map(swap)
  if (v && typeof v === 'object') return Object.fromEntries(Object.entries(v).map(([k, x]) => [k, swap(x)]))
  return v
}

// The game's names these fights use.
const used = {
  skills: new Set(),
  buffs: new Set(),
  monsters: new Set(),
  jobs: new Set(),
  companions: new Set(),
  pets: new Set(),
  zones: new Set(),
}
for (const [, d] of fights) {
  used.zones.add(d.summary.zone)
  for (const fr of d.frames) {
    used.zones.add(fr.view.zone)
    for (const a of fr.view.actors) {
      if (a.job != null) used.jobs.add(a.job)
      if (a.npc != null) used.monsters.add(a.npc)
      if (a.companion != null) used.companions.add(a.companion)
      if (a.pet) used.pets.add(a.pet[0])
      for (const s of a.skills) used.skills.add(s.id)
      for (const [, s] of a.casts ?? []) used.skills.add(s)
      for (const t of a.targets) if (t[2] != null) used.monsters.add(t[2])
    }
  }
  for (const a of d.detail.actors) for (const s of a.skills) used.skills.add(s.id)
  for (const h of d.hits) {
    for (const x of h.log.hits) {
      used.skills.add(x.skill)
      // The effects and skills a worked-out hit names.
      for (const st of x.calc?.steps ?? [])
        for (const s of st.sources) {
          used.buffs.add(s.key)
          if (s.skill != null) used.skills.add(s.skill)
        }
    }
    for (const e of h.log.effects) used.buffs.add(e.key)
  }
}
const names = JSON.parse(readFileSync(namesFile, 'utf8').replace(/^﻿/, ''))
const only = (table, keys) =>
  Object.fromEntries(Object.entries(names[table] ?? {}).filter(([k]) => keys.has(Number(k))))
const cut = {
  skills: only('skills', used.skills),
  monsters: only('monsters', used.monsters),
  jobs: only('jobs', used.jobs),
  companions: only('companions', used.companions),
  pets: only('pets', used.pets),
  zones: only('zones', used.zones),
  slots: only('slots', used.skills),
  skillIcons: only('skillIcons', used.skills),
  jobIcons: only('jobIcons', used.jobs),
  buffs: only('buffs', used.buffs),
}

mkdirSync(out, { recursive: true })
for (const [f, d] of fights) {
  writeFileSync(join(out, f), JSON.stringify(swap(d)) + '\n')
  console.log(f, d.frames.length, 'frames', d.frames.at(-1).view.actors.length, 'actors')
}
writeFileSync(join(out, 'names.json'), JSON.stringify(cut, null, 1) + '\n')
// Nothing of a real name may be left.
const left = [...real.keys()].filter(
  (n) => n.length > 1 && readdirSync(out).some((f) => readFileSync(join(out, f), 'utf8').includes(JSON.stringify(n))),
)
if (left.length) {
  console.error('real names left in', out, ':', left.length)
  process.exit(1)
}
console.log(
  real.size,
  'names replaced;',
  Object.entries(cut)
    .map(([k, v]) => `${k} ${Object.keys(v).length}`)
    .join(', '),
)
