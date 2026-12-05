// The fight analysis page on saved fights: the list of who did what, a player's tabs, the number cards and the hits.
import {
  checkSkills,
  BOSS,
  EFFECTS,
  expect,
  isPhone,
  measureBefore,
  measureCards,
  measurePage,
  measureRanking,
  open,
  pick,
  players,
  show,
  sweep,
  tab,
  test,
  toAnalysis,
  unknown,
} from './lib'

const ROSTER = { head: ['角色'], who: 'td div[h-5] > span' }

async function checkPage(page: import('@playwright/test').Page, what: string) {
  const p = await page.evaluate(measurePage)
  expect(p.over, `${what}: page wider than the window`).toBeLessThanOrEqual(0)
  if (p.tabs) {
    expect(p.tabs.rows, `${what}: tabs in one row`).toBe(1)
    expect(p.tabs.over, `${what}: tabs overflow`).toBeLessThanOrEqual(0)
  }
  for (const t of p.title) expect(t.cut, `${what}: title「${t.text}」cut`).toBe(false)
  const s = await page.evaluate(sweep)
  s.cut = unknown(s.cut)
  s.over = unknown(s.over)
  expect(s, what).toMatchObject({ cut: [], wrapped: [], over: [], icons: [], pageOver: 0, outside: [] })
}

for (const id of [BOSS, EFFECTS]) {
  test(`fight ${id}: the list, a player's tabs, the whole party`, async ({ page }) => {
    await open(page, { fights: [BOSS, EFFECTS] })
    await show(page, id)
    await toAnalysis(page)

    const r = await page.evaluate(measureRanking, ROSTER)
    expect(r, 'list').not.toBeNull()
    expect(r!.heights, 'list row heights').toEqual([25])
    for (const c of r!.cols) {
      expect(c.cut, `list ${c.head} cut`).toEqual([])
      expect(c.pad, `list ${c.head} padding`).toBe(8)
      expect(c.slack, `list ${c.head} narrower than its text`).toBeGreaterThanOrEqual(0)
      expect(c.slack, `list ${c.head} wider than its text`).toBeLessThanOrEqual(3)
    }
    for (const n of r!.names)
      if (n.cut) expect(n.gap, `list: ${n.name} cut with ${n.gap}px left`).toBeLessThanOrEqual(1)
    await checkPage(page, 'list')

    const who = players(id).find((p) => p.hits)!
    await pick(page, who.name)
    // A name picked opens the trend, with the numbers.
    await expect(page.getByRole('tab', { name: '走勢' })).toHaveAttribute('data-state', 'active')
    const cards = await page.evaluate(measureCards)
    expect(cards.length, 'number cards').toBeGreaterThan(0)
    for (const g of cards) {
      expect(g.clipped, 'number cards cut').toEqual([])
      // One row where they fit; an upright phone has two rows of three.
      if (g.width < 600) expect(g.perRow, `cards at ${g.width}px`).toEqual([3, 3])
      else expect(g.perRow.length, `cards at ${g.width}px in rows ${g.perRow}`).toBe(1)
    }
    await checkPage(page, 'trend')

    for (const t of ['技能', '時間軸']) {
      await tab(page, t)
      await checkPage(page, t)
      if (t === '技能') await checkSkills(page, t)
    }
    await tab(page, '單擊')
    await checkPage(page, '單擊')
    // The biggest hit is picked at first, and what came before it listed.
    await page.locator('main h3', { hasText: /^前 \d+ 秒$/ }).waitFor()
    const before = await page.evaluate(measureBefore)
    expect(before?.rows, '「前 N 秒」rows').toBeGreaterThan(0)
    if (before) {
      expect(before.heights.length, `「前 N 秒」rows of one height: ${before.heights}`).toBe(1)
      expect(before.heights[0]!, '「前 N 秒」one line').toBeLessThanOrEqual(20)
      expect(before.bad, '「前 N 秒」wrapped or cut').toEqual([])
    }

    // A skill row opens its hits.
    await tab(page, '技能')
    const skill = page.locator('main [role=tabpanel][data-state=active] table tbody tr').first()
    if (await skill.count()) {
      await skill.click()
      await expect(page.getByRole('tab', { name: '單擊' })).toHaveAttribute('data-state', 'active')
    }

    // On a phone the name in the title opens the list; the one picked there comes back to the tab.
    if (isPhone(page) && (await page.locator('main h2 button[title="換人"]').count())) {
      await tab(page, '技能')
      await page.locator('main h2 button[title="換人"]').click()
      await expect(page.getByRole('tab', { name: '名單' })).toHaveAttribute('data-state', 'active')
      const other = players(id).find((p) => p.id !== who.id) ?? who
      await pick(page, other.name)
      await expect(page.getByRole('tab', { name: '技能' })).toHaveAttribute('data-state', 'active')
    }

    await page.getByRole('button', { name: '✕ 全隊' }).click()
    for (const t of ['走勢', '技能']) {
      await tab(page, t)
      await checkPage(page, `party ${t}`)
    }
  })
}
