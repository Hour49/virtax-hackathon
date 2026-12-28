// node check.mjs [OUT]: walks the built page in Chromium and Firefox, with the headers of public/_headers, and says what is wrong.
// It needs `npm run build` and two browsers: CH=a Chromium, FF=a Firefox of Playwright (without FF only Chromium). With OUT it keeps pictures of what failed.
import { chromium, firefox } from 'playwright-core'
import { createServer } from 'node:http'
import { existsSync, readFileSync, statSync } from 'node:fs'
import { extname, join } from 'node:path'

const out = process.argv[2], TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.woff2': 'font/woff2', '.webp': 'image/webp', '.svg': 'image/svg+xml' }
const headers = Object.fromEntries(readFileSync('public/_headers', 'utf8').split('\n').filter((l) => l.startsWith('  ')).map((l) => { const i = l.indexOf(':'); return [l.slice(0, i).trim(), l.slice(i + 1).trim()] }))
const server = createServer((q, a) => {
  const path = new URL(q.url, 'http://x').pathname, file = join('dist', path.endsWith('/') ? `${path}index.html` : path)
  if (path.includes('..') || !existsSync(file) || !statSync(file).isFile()) { a.writeHead(404, headers); a.end(); return }
  a.writeHead(200, { ...headers, 'Content-Type': TYPES[extname(file)] ?? 'application/octet-stream' }); a.end(readFileSync(file))
})
await new Promise((r) => server.listen(0, '127.0.0.1', r))
const url = `http://127.0.0.1:${server.address().port}/`
let checks = 0; const wrong = []
const ok = (good, what) => { checks++; if (!good) wrong.push(what) }

/** Runs in the page: what one sees of words and buttons, with their colours and places. */
const look = () => {
  const W = innerWidth, stage = document.querySelector('#stage').getBoundingClientRect(), ground = document.querySelector('#ground').getBoundingClientRect().top + 18
  const rgb = (c) => (c.match(/[\d.]+/g) ?? []).map(Number), seen = (e) => { let o = 1; for (let x = e; x; x = x.parentElement) { const s = getComputedStyle(x); if (s.visibility === 'hidden' || s.display === 'none') return 0; o *= Number(s.opacity) } return o }
  const light = ([r, g, b]) => { const f = (v) => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4 }; return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b) }
  const behind = (e, r) => { for (let x = e; x; x = x.parentElement) { const c = rgb(getComputedStyle(x).backgroundColor); if (c.length === 3 || c[3] === 1) if (x !== document.body && x !== document.documentElement) return c } return r.top + r.height / 2 > ground ? [30, 33, 64] : [220, 232, 238] }
  const found = []
  for (const e of document.querySelectorAll('#title,#see,#turn,#behind,#test-now,#ground span,.strip,.into,a.name,nav a,nav small,#whose,#whens button,#zoom h2,#zoom p,#zoom button,#steps li,.views span,#origin,.part h2,.part p:not(:has(button)),.part button,.switch span,.cue,.counts b,pre code')) {
    if (e.closest('[hidden]') || seen(e) < 0.9 || !e.textContent.trim()) continue
    const r = e.getBoundingClientRect(); if (r.width < 2) continue
    const range = document.createRange(); range.selectNodeContents(e); const t = e.matches('button,.strip,#ground span') ? r : range.getBoundingClientRect(), c = rgb(getComputedStyle(e).color), a = light(c), b = light(behind(e, r))
    found.push({ name: e.id || e.className || e.tagName, says: e.textContent.trim().slice(0, 40), x: t.left, y: t.top, r: t.right, b: t.bottom, contrast: (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05), size: parseFloat(getComputedStyle(e).fontSize), box: e.closest('#zoom,.time,.app')?.className ?? '', part: !!e.closest('.part') })
  }
  return { W, wide: document.documentElement.scrollWidth, stage: stage.bottom, found }
}
/** Two of these may touch: a strip hangs over another strip or over the tab in the ground, and never over words or a button. */
const free = (a, b) => a.box !== b.box || a.box === 'time' || (/strip/.test(a.name) && /strip/.test(b.name))
const lap = (a, b) => Math.min(a.r, b.r) - Math.max(a.x, b.x) > 3 && Math.min(a.b, b.b) - Math.max(a.y, b.y) > 3

const BEATS = 16, VIEWS = ['see', 'both', 'behind'], SIZES = [[1440, 900], [1024, 768], [390, 844], [360, 740]]
async function walk(b, browser, [width, height]) {
  const p = await b.newPage({ viewport: { width, height }, reducedMotion: 'reduce' }), at = `${browser} ${width}`
  p.on('pageerror', (e) => ok(false, `${at}: ${e.message}`)); p.on('console', (m) => { if (m.type() === 'error') ok(false, `${at}: ${m.text().slice(0, 200)}`) })
  await p.goto(url)
  for (const view of VIEWS) {
    await p.locator(`.views label:has(input[value=${view}])`).click()
    for (let n = 0; n < BEATS * 2; n++) {
      // Each step twice: while it runs, and at its end, when the visitor's button is there.
      const i = Math.floor(n / 2), part = n % 2 ? 0.95 : 0.7
      await p.evaluate((i) => { window.dispatchEvent(new CustomEvent('go', { detail: i })) }, i + part); await p.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))))
      const s = await p.evaluate(look), where = `${at} ${view} beat ${i + part}`, before = wrong.length; s.found = s.found.filter((f) => f.y < height && !f.part)
      ok(s.wide <= s.W, `${where}: the page is ${s.wide} wide`)
      for (const f of s.found) { ok(f.contrast >= (f.size >= 24 ? 3 : 4.5), `${where}: "${f.says}" has a contrast of ${f.contrast.toFixed(1)}`); ok(f.x >= -1 && f.r <= s.W + 1, `${where}: "${f.says}" leaves the screen`); ok(f.size >= 12, `${where}: "${f.says}" is ${f.size} px`) }
      s.found.forEach((a, n) => { for (const c of s.found.slice(n + 1)) if (!free(a, c)) ok(!lap(a, c), `${where}: "${a.says}" lies on "${c.says}"`) })
      if (out && wrong.length > before) await p.screenshot({ path: `${out}/${where.replaceAll(' ', '-')}.png` })
    }
  }
  await p.locator('.switch').click(); await p.locator('#kill-it').click(); await p.waitForTimeout(300)
  const s = await p.evaluate(look), parts = s.found.filter((f) => f.part), before = wrong.length; ok(parts.length > 25, `${at}: only ${parts.length} words below the first screen`); ok(s.wide <= s.W, `${at}: the page is ${s.wide} wide`)
  for (const f of parts) { ok(f.contrast >= (f.size >= 24 ? 3 : 4.5), `${at} below: "${f.says}" has a contrast of ${f.contrast.toFixed(1)}`); ok(f.x >= -1 && (f.r <= s.W + 1 || f.says.startsWith('git clone')), `${at} below: "${f.says}" leaves the screen`) }
  parts.forEach((a, n) => { for (const c of parts.slice(n + 1)) if (!(a.x <= c.x && a.r >= c.r && a.y <= c.y && a.b >= c.b)) ok(!lap(a, c), `${at} below: "${a.says}" lies on "${c.says}"`) })
  if (out && wrong.length > before) await p.screenshot({ path: `${out}/${at.replaceAll(' ', '-')}-below.png`, fullPage: true })
  await p.close()
}
async function keys(b, browser) {
  const p = await b.newPage({ viewport: { width: 1440, height: 900 }, reducedMotion: 'reduce' }), says = () => p.evaluate(() => document.querySelector('#at').getAttribute('aria-valuetext'))
  await p.goto(url); const names = []
  for (let i = 0; i < 24; i++) { await p.keyboard.press('Tab'); const f = await p.evaluate(() => { const e = document.activeElement; if (!e || e === document.body) return null; const x = e.matches('.views input') ? e.nextElementSibling : e, s = getComputedStyle(x); return { name: (e.getAttribute('aria-label') || e.labels?.[0]?.textContent || e.textContent).trim(), ring: s.outlineStyle !== 'none' && parseFloat(s.outlineWidth) >= 2 } }); if (!f) break; names.push(f.name); ok(f.name !== '', `${browser} keys: a stop without a name after ${names.at(-2)}`); ok(f.ring, `${browser} keys: no ring on ${f.name}`) }
  for (const want of ['Code', 'Make this wish', 'Play', 'Place in the story', 'What you see']) ok(names.some((n) => n.startsWith(want)), `${browser} keys: ${want} can't be reached: ${names.join(' | ')}`)
  const first = await says(); await p.locator('#turn').focus(); await p.keyboard.press('Enter'); await p.waitForTimeout(100); ok(await says() !== first, `${browser} keys: Enter on the visitor's turn does nothing`)
  await p.locator('input[value=see]').focus(); await p.keyboard.press('ArrowRight'); await p.keyboard.press('ArrowRight'); ok(await p.locator('input[value=behind]').isChecked(), `${browser} keys: the arrows don't change the view`)
  await p.evaluate(() => window.dispatchEvent(new CustomEvent('go', { detail: 9.85 }))); await p.locator('.into[aria-label*="Five"]').waitFor(); await p.locator('.into[aria-label*="Five"]').focus(); await p.keyboard.press('Enter'); ok(await p.locator('#zoom').isVisible(), `${browser} keys: a closer look doesn't open`)
  await p.keyboard.press('Enter'); ok((await p.locator('#zoom-dots').getAttribute('aria-label'))?.startsWith('Step 2'), `${browser} keys: Enter doesn't go one step on`); await p.keyboard.press('Escape'); await p.waitForTimeout(100); ok(await p.locator('#zoom').isHidden(), `${browser} keys: Escape doesn't lead out`); ok(await p.evaluate(() => document.activeElement?.matches('.into')), `${browser} keys: the focus is lost after the closer look`)
  const said = () => p.locator('#attack-held').textContent(); await p.locator('#attack').focus(); await p.keyboard.press('ArrowRight'); ok((await p.locator('#attack').getAttribute('aria-valuetext')).startsWith('2 of 31'), `${browser} keys: the arrows don't choose an attack`)
  const held = await said(); await p.locator('#off').focus(); await p.keyboard.press('Space'); ok(await said() !== held, `${browser} keys: the switch changes nothing`)
  for (const [n, want] of [[10, 'goes back'], [11, 'goes on']]) { await p.locator('#place').fill(String(n)); await p.locator('#kill-it').focus(); await p.keyboard.press('Enter'); ok((await p.locator('#kill-said').textContent()).includes(want), `${browser} keys: killed at step ${n} it doesn't say "${want}"`) }
  await p.close()
}
async function motion(b, browser) {
  const p = await b.newPage({ viewport: { width: 1440, height: 900 } }), at = () => p.locator('#at').inputValue()
  await p.goto(url); await p.waitForTimeout(600); const a = await at(); await p.waitForTimeout(600); ok(a === await at(), `${browser}: the story moves before two seconds`)
  await p.waitForFunction((a) => document.querySelector('#at').value !== a, a, { timeout: 8000 }).catch(() => ok(false, `${browser}: the story doesn't begin by itself`))
  await p.mouse.click(700, 560); await p.waitForTimeout(120); const c = await at(); await p.waitForTimeout(700); ok(c === await at(), `${browser}: the story goes on after a touch`); ok(await p.locator('#play').getAttribute('aria-label') === 'Play', `${browser}: the button doesn't say that it stands`); await p.close()
  const q = await b.newPage({ viewport: { width: 1440, height: 900 }, reducedMotion: 'reduce' }); await q.goto(url); await q.waitForTimeout(300); const still = await q.screenshot(); await q.waitForTimeout(2600); ok(still.equals(await q.screenshot()), `${browser}: with reduced motion something moves`); await q.close()
}
const use = [['Chromium', chromium, process.env.CH]]; if (process.env.FF) use.push(['Firefox', firefox, process.env.FF])
await Promise.all(use.map(async ([name, kind, executablePath]) => { const b = await kind.launch({ executablePath }); await Promise.all([...SIZES.map((s) => walk(b, name, s)), keys(b, name), motion(b, name)]); await b.close() }))
server.close()
const lines = [...new Set(wrong)]; for (const l of lines) console.log('wrong:', l)
console.log(`${checks} checks in ${use.map(([n]) => n).join(' and ')}, ${wrong.length} failed`); process.exit(wrong.length ? 1 : 0)
