// node check.mjs [OUT]: walks the built page in Chromium and Firefox, with its own _headers, and says what is wrong.
// FOLDER=... takes the whole site that folder.py made, with /end-it/, /past-us/ and /break-it. Without it, it is dist/ alone.
// It needs `npm run build` and browsers: CH=a Chromium, FF=a Firefox of Playwright, one or both. PART=first,motion,walk,others takes some of the parts. With OUT it keeps pictures of what failed.
import { chromium, firefox } from 'playwright-core'
import { createServer } from 'node:http'
import { createReadStream, existsSync, readFileSync, statSync } from 'node:fs'
import { extname, join } from 'node:path'

const out = process.argv[2], folder = process.env.FOLDER ?? 'dist', TYPES = { '.wasm': 'application/wasm', '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.woff2': 'font/woff2', '.webp': 'image/webp', '.svg': 'image/svg+xml', '.jpg': 'image/jpeg', '.mp4': 'video/mp4', '.vtt': 'text/vtt' }
/** The headers of an address as Cloudflare Pages reads `_headers`: all rules that fit, one after the other, `! Name` takes away, and the same name twice is joined. */
const rules = readFileSync(join(folder, '_headers'), 'utf8').split('\n').filter(Boolean)
const headersOf = (path) => {
  const given = {}; let fits = false
  for (const line of rules) {
    if (!line.startsWith(' ')) fits = line.endsWith('*') ? path.startsWith(line.slice(0, -1)) : path === line
    else if (fits && line.startsWith('  ! ')) delete given[line.slice(4).toLowerCase()]
    else if (fits) { const i = line.indexOf(':'), name = line.slice(0, i).trim().toLowerCase(), value = line.slice(i + 1).trim(); given[name] = given[name] ? `${given[name]}, ${value}` : value }
  }
  return given
}
const server = createServer((q, a) => {
  const path = new URL(q.url, 'http://x').pathname, headers = headersOf(path), file = [path.endsWith('/') ? `${path}index.html` : path, `${path}.html`].map((name) => join(folder, name)).find((name) => existsSync(name) && statSync(name).isFile())
  if (path.includes('..') || !file) { a.writeHead(404, { ...headers, 'Content-Type': 'text/html' }); a.end(readFileSync(join(folder, '404.html'))); return }
  const type = { ...headers, 'Content-Type': TYPES[extname(file)] ?? 'application/octet-stream' }, size = statSync(file).size, part = /^bytes=(\d+)-(\d*)$/.exec(q.headers.range ?? '')
  // A part of a file, as Cloudflare's cache before our address answers it. Without that nobody can jump in the film.
  if (part && Number(part[1]) < size) { const from = Number(part[1]), to = Math.min(part[2] ? Number(part[2]) : size - 1, size - 1); a.writeHead(206, { ...type, 'Content-Range': `bytes ${from}-${to}/${size}`, 'Content-Length': to - from + 1 }); const s = createReadStream(file, { start: from, end: to }); a.on('close', () => s.destroy()); s.pipe(a); return }
  a.writeHead(200, { ...type, 'Accept-Ranges': 'bytes', 'Content-Length': size }); a.end(readFileSync(file))
})
await new Promise((r) => server.listen(0, '127.0.0.1', r))
const url = `http://127.0.0.1:${server.address().port}/`, FILM = JSON.parse(readFileSync(new URL('film.json', import.meta.url), 'utf8'))
let checks = 0; const wrong = [], notes = []
const ok = (good, what) => { checks++; if (!good) wrong.push(what) }

/** Runs in the page: what one sees of words and buttons, with their colours and places. */
const look = () => {
  const W = innerWidth, stage = document.querySelector('#stage').getBoundingClientRect(), ground = document.querySelector('#ground').getBoundingClientRect().top + 18
  const rgb = (c) => (c.match(/[\d.]+/g) ?? []).map(Number), seen = (e) => { let o = 1; for (let x = e; x; x = x.parentElement) { const s = getComputedStyle(x); if (s.visibility === 'hidden' || s.display === 'none') return 0; o *= Number(s.opacity) } return o }
  const light = ([r, g, b]) => { const f = (v) => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4 }; return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b) }
  const behind = (e, r) => { for (let x = e; x; x = x.parentElement) { const c = rgb(getComputedStyle(x).backgroundColor); if (c.length === 3 || c[3] === 1) if (x !== document.body && x !== document.documentElement && x.id !== 'run') return c } return r.top + r.height / 2 > ground ? [30, 33, 64] : [220, 232, 238] }
  const found = []
  for (const e of document.querySelectorAll('#title,#see,#turn,#behind,#test-now,#ground span,.strip,.into,#whose,#whens button,#zoom h2,#zoom p,#zoom button,#steps li,.views span,#origin,.part h2,.part p:not(:has(button)),.part button,.part h3,.part .abouts span,.walls b,.walls small,.more summary,.ways b,.switch span,.counts b,.wipe .tag,pre code')) {
    if (e.closest('[hidden]') || seen(e) < 0.9 || !e.textContent.trim() || (e.closest('details:not([open])') && !e.closest('summary'))) continue
    const r = e.getBoundingClientRect(); if (r.width < 2) continue
    const range = document.createRange(); range.selectNodeContents(e); const t = e.matches('button,.strip,#ground span') ? r : range.getBoundingClientRect(), c = rgb(getComputedStyle(e).color), a = light(c), b = light(behind(e, r))
    found.push({ name: e.id || e.className || e.tagName, says: e.textContent.trim().slice(0, 40), x: t.left, y: t.top, r: t.right, b: t.bottom, contrast: (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05), size: parseFloat(getComputedStyle(e).fontSize), box: e.closest('#zoom,.time,.app')?.className ?? '', part: !!e.closest('.part') })
  }
  // The tree is drawn on a canvas that is empty where the sky is. Whatever is drawn there under a word or a button lies on it.
  const ink = document.querySelector('#ink'), scale = ink.width / stage.width, drawn = []
  for (const e of document.querySelectorAll('#title,#see,#turn')) {
    if (e.closest('[hidden]') || seen(e) < 0.9 || !e.textContent.trim()) continue
    const range = document.createRange(); range.selectNodeContents(e); const boxes = e.matches('button') ? [e.getBoundingClientRect()] : [...range.getClientRects()]
    for (const r of boxes) { if (r.width < 2 || r.bottom > ground - 18) continue; const d = ink.getContext('2d').getImageData((r.left - stage.left) * scale, (r.top - stage.top) * scale, r.width * scale, r.height * scale).data; let n = 0; for (let i = 3; i < d.length; i += 4) if (d[i] > 60) n++; if (n > 12) drawn.push(e.textContent.trim().slice(0, 40)) }
  }
  // A strip may hang over another one, but whose it is has to be seen. The handle of the curtain covers nothing: one sees through it.
  const covered = [...document.querySelectorAll('.strip')].filter((e) => !e.closest('[hidden]') && seen(e) > 0.9).filter((e) => { const r = e.querySelector('b').getBoundingClientRect(), x = r.left + r.width / 2, y = r.top + r.height / 2; return y < innerHeight && r.width > 2 && !e.contains(document.elementsFromPoint(x, y).find((o) => o.id !== 'ground')) }).map((e) => e.querySelector('b').textContent)
  // The window hides whatever is under it: no word, no strip, and not the crown of the tree.
  const app = document.querySelector('#app'), w = app.getBoundingClientRect(), hides = []
  if (seen(app) > 0.5) {
    for (const f of found) if (f.box !== 'app' && !f.part && Math.min(f.r, w.right) - Math.max(f.x, w.left) > 1 && Math.min(f.b, w.bottom) - Math.max(f.y, w.top) > 1) hides.push(f.says)
    const d = ink.getContext('2d').getImageData((w.left - stage.left) * scale, (w.top - stage.top) * scale, w.width * scale, w.height * scale).data; let n = 0; for (let i = 3; i < d.length; i += 4) if (d[i] > 60) n++; if (n > 0.005 * d.length / 4) hides.push(`the tree (${Math.round(400 * n / d.length)} % of the window)`)
  }
  return { W, wide: document.documentElement.scrollWidth, stage: stage.bottom, found, drawn, covered, hides }
}
/** Two of these may touch: a strip hangs over another strip or over the tab in the ground, and never over words or a button. */
const free = (a, b) => a.box !== b.box || a.box === 'time' || (/strip/.test(a.name) && /strip/.test(b.name))
const lap = (a, b) => Math.min(a.r, b.r) - Math.max(a.x, b.x) > 3 && Math.min(a.b, b.b) - Math.max(a.y, b.y) > 3

const BEATS = 16, VIEWS = ['see', 'both', 'behind'], SIZES = [[1920, 1080], [1440, 900], [1280, 800], [1024, 768], [768, 1024], [500, 850], [390, 844], [360, 740]].filter(([w]) => !process.env.ONLY || process.env.ONLY.split(',').includes(String(w)))
/** The stored run further down. An address with a place in it loads it at once and scrolls to it. */
const stage = async (p, hash = 'view=see') => { await p.goto(`${url}#${hash}`); await p.locator('#steps li').first().waitFor({ state: 'attached' }) }
async function walk(b, browser, [width, height]) {
  const p = await b.newPage({ viewport: { width, height }, reducedMotion: 'reduce' }), at = `${browser} ${width}`
  p.on('pageerror', (e) => ok(false, `${at}: ${e.message}`)); p.on('console', (m) => { if (m.type() === 'error') ok(false, `${at}: ${m.text().slice(0, 200)}`) })
  await stage(p)
  for (const view of VIEWS) {
    // Without its own scrolling: when Playwright tries a click twice, it moves the page, and the lowest words are outside the screen and not looked at.
    await p.locator(`.views label:has(input[value=${view}])`).click({ scroll: 'none' })
    const off = await p.evaluate(() => document.querySelector('#stage').getBoundingClientRect().top); ok(Math.abs(off) <= 1, `${at} ${view}: the page stands ${Math.round(off)} px beside the story`)
    for (let n = 0; n < BEATS * 2; n++) {
      // Each step twice: while it runs, and at its end, when the visitor's button is there.
      const i = Math.floor(n / 2), part = n % 2 ? 0.95 : 0.7
      await p.evaluate((i) => { window.dispatchEvent(new CustomEvent('go', { detail: i })) }, i + part); await p.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))))
      const s = await p.evaluate(look), where = `${at} ${view} beat ${i + part}`, before = wrong.length; s.found = s.found.filter((f) => f.y < height && !f.part)
      ok(s.wide <= s.W, `${where}: the page is ${s.wide} wide`); ok(s.drawn.length === 0, `${where}: the tree lies on "${s.drawn[0]}"`); ok(s.covered.length === 0, `${where}: nobody can read ${s.covered.join(' and ')} on the strip`); ok(s.hides.length === 0, `${where}: the window covers ${s.hides.join(' and ')}`)
      for (const f of s.found) { ok(f.contrast >= (f.size >= 24 ? 3 : 4.5), `${where}: "${f.says}" has a contrast of ${f.contrast.toFixed(1)}`); ok(f.x >= -1 && f.r <= s.W + 1, `${where}: "${f.says}" leaves the screen`); ok(f.size >= 12, `${where}: "${f.says}" is ${f.size} px`) }
      s.found.forEach((a, n) => { for (const c of s.found.slice(n + 1)) if (!free(a, c)) ok(!lap(a, c), `${where}: "${a.says}" lies on "${c.says}"`) })
      if (out && wrong.length > before) await p.screenshot({ path: `${out}/${where.replaceAll(' ', '-')}.png` })
    }
  }
  await p.locator('.switch').click(); await p.locator('#kill-it').click(); await p.locator('#any-make').click(); await p.waitForTimeout(300); await p.waitForFunction(() => [...document.querySelectorAll('.wipe img')].every((i) => i.complete && i.naturalWidth === 1440), null, { timeout: 10000 }).then(() => ok(true, ''), () => ok(false, `${at}: a picture of the other app is missing`))
  const s = await p.evaluate(look), parts = s.found.filter((f) => f.part), before = wrong.length; ok(parts.length > 25, `${at}: only ${parts.length} words below the first screen`); ok(s.wide <= s.W, `${at}: the page is ${s.wide} wide`)
  for (const f of parts) { ok(f.contrast >= (f.size >= 24 ? 3 : 4.5), `${at} below: "${f.says}" has a contrast of ${f.contrast.toFixed(1)}`); ok(f.x >= -1 && (f.r <= s.W + 1 || f.says.startsWith('git clone')), `${at} below: "${f.says}" leaves the screen`) }
  parts.forEach((a, n) => { for (const c of parts.slice(n + 1)) if (!(a.x <= c.x && a.r >= c.r && a.y <= c.y && a.b >= c.b)) ok(!lap(a, c), `${at} below: "${a.says}" lies on "${c.says}"`) })
  for (const one of await p.evaluate(missed, '.part button,.part a,.part summary,.part .switch')) ok(false, `${at} below: a mouse doesn't reach "${one}"`)
  // One wall is open at a time, and whoever opens one sees its first attack. The first wall and the last one have none, so the attack stays.
  for (const [n, want] of [[3, '12 of 31'], [4, '28 of 31'], [5, '28 of 31'], [1, '28 of 31'], [2, '1 of 31']]) {
    await p.locator(`.walls li:nth-child(${n}) summary`).click(); await p.waitForTimeout(60); const w = await p.evaluate(look), open = await p.locator('.walls details[open]').count(), now = await p.locator('#attack').getAttribute('aria-valuetext'); ok(open === 1, `${at} below: ${open} walls are open`); ok(now.startsWith(want), `${at} below: wall ${n} shows ${now}`)
    const row = w.found.filter((f) => f.part); for (const f of row) { ok(f.contrast >= (f.size >= 24 ? 3 : 4.5), `${at} wall ${n}: "${f.says}" has a contrast of ${f.contrast.toFixed(1)}`); ok(f.x >= -1 && (f.r <= w.W + 1 || f.says.startsWith('git clone')), `${at} wall ${n}: "${f.says}" leaves the screen`) }
    row.forEach((a, i) => { for (const c of row.slice(i + 1)) if (!(a.x <= c.x && a.r >= c.r && a.y <= c.y && a.b >= c.b)) ok(!lap(a, c), `${at} wall ${n}: "${a.says}" lies on "${c.says}"`) })
  }
  if (out && wrong.length > before) await p.screenshot({ path: `${out}/${at.replaceAll(' ', '-')}-below.png`, fullPage: true })
  await p.close()
}
async function keys(b, browser) {
  const p = await b.newPage({ viewport: { width: 1440, height: 900 }, reducedMotion: 'reduce' }), says = () => p.evaluate(() => document.querySelector('#at').getAttribute('aria-valuetext'))
  await stage(p); const names = []; await p.locator('#turn').focus(); await p.keyboard.press('Shift+Tab')
  for (let i = 0; i < 24; i++) { await p.keyboard.press('Tab'); const f = await p.evaluate(() => { const e = document.activeElement; if (!e || e === document.body) return null; const x = e.matches('.views input') ? e.nextElementSibling : e, s = getComputedStyle(x); return { name: (e.getAttribute('aria-label') || e.labels?.[0]?.textContent || e.textContent).trim(), ring: s.outlineStyle !== 'none' && parseFloat(s.outlineWidth) >= 2 } }); if (!f) break; names.push(f.name); ok(f.name !== '', `${browser} keys: a stop without a name after ${names.at(-2)}`); ok(f.ring, `${browser} keys: no ring on ${f.name}`) }
  for (const want of ['Kill it here', 'Play', 'Place in the story', 'What you see']) ok(names.some((n) => n.startsWith(want)), `${browser} keys: ${want} can't be reached: ${names.join(' | ')}`)
  const first = await says(); await p.locator('#turn').focus(); await p.keyboard.press('Enter'); await p.waitForTimeout(100); ok(await says() !== first, `${browser} keys: Enter on the visitor's turn does nothing`)
  await p.locator('input[value=see]').focus(); await p.keyboard.press('ArrowRight'); await p.keyboard.press('ArrowRight'); ok(await p.locator('input[value=behind]').isChecked(), `${browser} keys: the arrows don't change the view`)
  await p.evaluate(() => window.dispatchEvent(new CustomEvent('go', { detail: 9.85 }))); await p.locator('.into[aria-label*="Five"]').waitFor(); await p.locator('.into[aria-label*="Five"]').focus(); await p.keyboard.press('Enter'); ok(await p.locator('#zoom').isVisible(), `${browser} keys: a closer look doesn't open`)
  await p.keyboard.press('Enter'); ok((await p.locator('#zoom-dots').getAttribute('aria-label'))?.startsWith('Step 2'), `${browser} keys: Enter doesn't go one step on`); await p.keyboard.press('Escape'); await p.waitForTimeout(100); ok(await p.locator('#zoom').isHidden(), `${browser} keys: Escape doesn't lead out`); ok(await p.evaluate(() => document.activeElement?.matches('.into')), `${browser} keys: the focus is lost after the closer look`)
  // "What you see" says nothing about machines, also not where one is hidden behind the window.
  await p.locator('.views label:has(input[value=see])').click(); await p.evaluate(() => { document.querySelector('#run .screen').scrollIntoView({ behavior: 'instant' }); window.dispatchEvent(new CustomEvent('go', { detail: 1.7 })) }); await p.waitForTimeout(100); const w = await p.locator('#app').boundingBox()
  for (let i = 1; i < 8; i++) for (let j = 1; j < 8; j++) { await p.mouse.move(w.x + w.width * i / 8, w.y + w.height * j / 8); ok(await p.locator('#tip').isHidden(), `${browser}: in "What you see" a note says "${await p.locator('#tip').textContent()}"`) }
  await p.mouse.move(2, 2)
  const said = () => p.locator('#attack-held').textContent(); await p.locator('#attack').focus(); await p.keyboard.press('ArrowRight'); ok((await p.locator('#attack').getAttribute('aria-valuetext')).startsWith('2 of 31'), `${browser} keys: the arrows don't choose an attack`)
  const held = await said(); await p.locator('#off').focus(); await p.keyboard.press('Space'); ok(await said() !== held, `${browser} keys: the switch changes nothing`)
  for (const [n, want] of [[10, 'goes back'], [11, 'goes on']]) { await p.locator('#place').fill(String(n)); await p.locator('#kill-it').focus(); await p.keyboard.press('Enter'); ok((await p.locator('#kill-said').textContent()).includes(want), `${browser} keys: killed at step ${n} it doesn't say "${want}"`) }
  for (const [n, want] of [[0, 'Before'], [50, 'With the wish, Before'], [100, 'With the wish']]) { await p.locator('#any-at').fill(String(n)); ok(await p.evaluate(() => [...document.querySelectorAll('.tag:not(.away)')].map((e) => e.textContent).join(', ')) === want, `${browser}: at ${n} the pictures don't say "${want}"`) }
  await p.locator('#any-at').focus(); await p.keyboard.press('End'); ok(await p.locator('#any-at').getAttribute('aria-valuetext') === 'with the wish', `${browser} keys: the page before and after can't be wiped`)
  await p.close()
}
async function motion(b, browser) {
  // The wish is written by itself and waits. After "Send" it goes on up to the trial, and no further. A press of "Next" takes over.
  const p = await b.newPage({ viewport: { width: 1440, height: 900 } }), says = () => p.locator('#says').textContent(), typed = () => p.locator('#typed').textContent()
  await p.clock.install({ time: 0 }); await p.clock.pauseAt(3_600_000); await p.goto(url); ok(await p.locator('.tab').isVisible(), `${browser}: it doesn't begin with the closed button`)
  await p.clock.runFor(1300); const a = await typed(); await p.clock.runFor(600); ok((await typed()).length > a.length, `${browser}: the sentence isn't written`); await p.clock.runFor(4000); const asks = await says(); await p.clock.runFor(8000); ok(await says() === asks, `${browser}: it goes on before anybody has sent the wish`)
  await p.locator('[data-go=send]').click(); await p.clock.runFor(1200); ok((await says()).startsWith('An AI looks'), `${browser}: after "Send" nobody looks at the wish`); await p.clock.runFor(10000); ok(await p.locator('[data-go=keep]').isVisible(), `${browser}: it doesn't come to the trial by itself`); await p.clock.runFor(9000); ok(await p.locator('[data-go=keep]').isVisible(), `${browser}: it goes on without the person's yes`)
  await p.evaluate(() => window.dispatchEvent(new CustomEvent('wish', { detail: 'ask' }))); await p.locator('#phases button').first().click(); await p.clock.runFor(4000); await p.locator('#go').click(); await p.clock.runFor(1200); await p.locator('#go').click(); const taken = await says(); await p.clock.runFor(9000); ok(await says() === taken, `${browser}: it goes on by itself after "Next" has taken over`); await p.close()
  const q = await b.newPage({ viewport: { width: 1440, height: 900 }, reducedMotion: 'reduce' }); await q.goto(url); await q.waitForTimeout(500); const still = await q.screenshot(); await q.waitForTimeout(1500); ok(still.equals(await q.screenshot()), `${browser}: with reduced motion something moves`); await q.close()
  // The tree never runs ahead of the step, also if the clock of the frames jumps back: beside "Ask" there is only the beginning of the wish.
  const j = await b.newPage({ viewport: { width: 1280, height: 800 } }); await j.addInitScript(() => { const ask = window.requestAnimationFrame.bind(window); let n = 0; window.requestAnimationFrame = (f) => ask((t) => f(n++ % 2 ? t - 3000 : t)) }); await j.goto(url); const ahead = new Set()
  for (let i = 0; i < 16; i++) { await j.waitForTimeout(250); for (const w of await j.evaluate(() => [...document.querySelectorAll('#tree text')].map((e) => e.textContent))) if (!['Mira’s wish', 'the app that', 'everybody uses'].includes(w)) ahead.add(w) } ok(ahead.size === 0, `${browser}: beside "Ask" the tree says ${[...ahead].join(', ')}`); await j.close()
  // The popup stands still while the wish is built: it fades in once, and not again at each step.
  const c = await b.newPage({ viewport: { width: 1280, height: 800 } }); await c.goto(url); await c.locator('[data-go=send]').waitFor(); await c.evaluate(() => { window.faded = 0; document.querySelector('#popups').addEventListener('animationstart', (e) => { if (e.animationName === 'popup') window.faded++ }) }); await c.locator('[data-go=send]').click(); await c.locator('.popups .strip').waitFor({ timeout: 15000 }); const faded = await c.evaluate(() => window.faded); ok(faded <= 1, `${browser}: the popup fades in ${faded} times while the wish is built`); await c.close()
  // While the first wish is written, the button isn't there yet. Nothing may move into its place.
  for (const [width, height] of [[1440, 900], [768, 1024], [500, 850], [390, 844]]) {
    const w = await b.newPage({ viewport: { width, height } }), at = `${browser} ${width} while it plays`; await stage(w); await w.evaluate(() => document.fonts.ready); await w.evaluate(() => window.dispatchEvent(new CustomEvent('go', { detail: 0 }))); await w.locator('#play').click(); const tops = new Set()
    for (let n = 0; n < 8; n++) { await w.waitForTimeout(250); const s = await w.evaluate(look); ok(s.hides.length === 0, `${at}: the window covers ${s.hides.join(' and ')}`); ok(s.drawn.length === 0, `${at}: the tree lies on "${s.drawn[0]}"`); tops.add(await w.evaluate(() => `${document.querySelector('#app').style.transform} ${document.querySelector('.strip:nth-child(2)').offsetHeight}`)) }
    ok(await w.locator('#at').inputValue() !== '0', `${at}: it doesn't play`); ok(tops.size === 1, `${at}: the window or the strip moves: ${[...tops].join(', ')}`)
    await w.close()
  }
}
/** Runs in the page: what one sees and can press, but where a mouse or a finger meets something else. */
const missed = (all) => [...document.querySelectorAll(all)].filter((e) => e.checkVisibility({ visibilityProperty: true, opacityProperty: true }) && !(e.closest('details:not([open])') && !e.closest('summary'))).filter((e) => {
  e.scrollIntoView({ block: 'center', behavior: 'instant' }); const r = e.getClientRects()[0]; if (!r || r.width < 3) return false
  const hit = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2); return !hit || !(e.contains(hit) || hit.contains(e) && hit.matches('label'))
}).map((e) => e.textContent.trim().slice(0, 40))
/** Runs in the page: the words of the first screen and of the diagram, also those inside the drawings and inside the app's page. */
const words = () => {
  const rgb = (c) => (c.match(/[\d.]+/g) ?? []).map(Number), light = ([r, g, b]) => { const f = (v) => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4 }; return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b) }
  const behind = (e) => { for (let x = e; x; x = x.parentElement) { const c = rgb(getComputedStyle(x).backgroundColor); if (c.length === 3 || c[3] === 1) return c } return [220, 232, 238] }
  const box = (e) => { const range = document.createRange(); range.selectNodeContents(e); const r = (e.matches('button,.popups section') ? e : range).getBoundingClientRect(); return { x: r.left, y: r.top, r: r.right, b: r.bottom } }, seen = (e) => e.checkVisibility({ visibilityProperty: true, opacityProperty: true }) && e.textContent.trim()
  const of = (where, all) => [...document.querySelectorAll(all)].filter(seen).filter((e) => box(e).r - box(e).x > 2).map((e) => { const s = getComputedStyle(e), a = light(rgb(s.color)), b = light(behind(e)); return { where, says: e.textContent.trim().slice(0, 40), ...box(e), size: parseFloat(s.fontSize), contrast: (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05) } })
  const drawn = (id) => { const g = document.querySelector(id), k = g.getScreenCTM().a, r = g.getBoundingClientRect(); return { box: { x: r.left, y: r.top, r: r.right, b: r.bottom }, words: [...g.querySelectorAll('text')].filter((e) => !e.closest('[opacity="0.00"]') && e.textContent.length > 1).map((e) => ({ where: id, says: e.textContent, ...box(e), size: parseFloat(getComputedStyle(e).fontSize) * k })) } }
  const root = document.querySelector('.real.here')?.shadowRoot, inside = document.querySelector('.inside').getBoundingClientRect(), app = root ? [...root.querySelectorAll('.wish')].map((e) => ({ says: e.textContent, menu: e.matches('nav a'), ...box(e) })) : [], first = root?.querySelector('tbody th'), answer = first ? { says: first.textContent, ...box(first) } : null
  return { wide: document.documentElement.scrollWidth, hold: document.querySelector('.hold').getBoundingClientRect().top, page: of('page', '.first h1,.first .lead,.first .for,.first .bar a,.first .bar small,.window figcaption b,.phases button,#says,#go,#made p,#made summary'), popup: of('popup', '.popups h2,.popups p,.popups button,.popups li'), panel: of('panel', '.popups .panel,.popups .strip'), how: of('how', '#how h2,#how h3,#how .tell p,#how label span,#how .parts button,#how .part-says,#how .hand a,#how .hand button'), tree: drawn('#tree'), diagram: drawn('#diagram'), inside: { x: inside.left, y: inside.top, r: inside.right, b: inside.bottom }, app, answer, narrow: !!root && getComputedStyle(root.querySelector('.top')).display === 'none', go: document.querySelector('#go').getBoundingClientRect().bottom, lines: (() => { const r = document.createRange(); r.selectNodeContents(document.querySelector('#go')); return new Set([...r.getClientRects()].map((x) => Math.round(x.top))).size })() }
}
const WISH = ['ask', 'okay', 'test', 'build', 'try', 'keep', 'others', 'update']
async function first(b, browser, [width, height]) {
  const p = await b.newPage({ viewport: { width, height }, reducedMotion: 'reduce' }), touch = (a, c) => Math.min(a.r, c.r) - Math.max(a.x, c.x) > 2 && Math.min(a.b, c.b) - Math.max(a.y, c.y) > 2
  p.on('pageerror', (e) => ok(false, `${browser} ${width}: ${e.message}`)); await p.goto(url); await p.evaluate(() => document.fonts.ready)
  const good = (all, at) => { for (const f of all) { if (f.contrast) ok(f.contrast >= (f.size >= 24 ? 3 : 4.5), `${at}: "${f.says}" has a contrast of ${f.contrast.toFixed(1)}`); ok(f.size >= 11.5, `${at}: "${f.says}" is ${f.size.toFixed(1)} px`); ok(f.x >= -1 && f.r <= width + 1, `${at}: "${f.says}" leaves the screen`) } all.forEach((a, n) => { for (const c of all.slice(n + 1)) if (!(a.x <= c.x + 1 && a.r >= c.r - 1 && a.y <= c.y + 1 && a.b >= c.b - 1)) ok(!touch(a, c), `${at}: "${a.says}" lies on "${c.says}"`) }) }
  for (const step of WISH) {
    if (step === 'ask') await p.locator('#phases button').first().click(); else await p.evaluate((d) => window.dispatchEvent(new CustomEvent('wish', { detail: d })), step)
    await p.evaluate(() => { scrollTo(0, 0) }); await p.waitForFunction(() => document.querySelector('.real.here')?.shadowRoot.querySelector('h1')); await p.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))))
    const s = await p.evaluate(words), at = `${browser} ${width} the wish, ${step}`, before = wrong.length; ok(s.wide <= width, `${at}: the page is ${s.wide} wide`); ok(s.go <= height, `${at}: "Next" is below the screen`); ok(s.lines === 1, `${at}: "${await p.locator('#go').textContent()}" takes ${s.lines} lines`)
    good(s.page, at); good(s.popup, at); good(s.tree.words, at); ok(s.tree.words.length > 1, `${at}: the tree has no words`)
    for (const f of s.tree.words) for (const o of s.page.filter((o) => width > 900 || o.y < s.tree.box.y)) ok(!touch(f, o), `${at}: "${f.says}" on the tree lies on "${o.says}"`)
    const over = await p.evaluate(() => document.querySelector('.hold').getBoundingClientRect().top + 8 - document.querySelector('#made').getBoundingClientRect().top); ok(over <= 0, `${at}: the small line comes ${over.toFixed(1)} px too near to the edge of the ground`)
    if (step === 'okay') ok(!s.tree.words.some((f) => f.says.startsWith('a copy')), `${at}: the tree speaks of a copy before there is one`)
    // On a phone the tree stands under the app's window. The name of the wish doesn't touch it.
    if (width <= 900) for (const f of s.tree.words.filter((f) => /^(Mira’s|a copy|a branch|Others|next:)/.test(f.says))) ok(f.y >= s.inside.b + 8, `${at}: "${f.says}" is ${(f.y - s.inside.b).toFixed(1)} px under the app's window`)
    if (width === 390) for (const f of s.tree.words.filter((f) => f.says.startsWith('Mira’s'))) ok(f.b <= s.hold, `${at}: "${f.says}" is under the lower bar`)
    for (const f of [...s.panel, ...s.popup]) ok(f.x >= s.inside.x - 1 && f.y >= s.inside.y - 1 && f.r <= s.inside.r + 1 && f.b <= s.inside.b + 1, `${at}: the popup's "${f.says}" leaves the app's window`)
    if (WISH.indexOf(step) >= WISH.indexOf('try')) { ok(s.app.length === 2, `${at}: the page with the wish isn't there`); for (const f of [...s.app.filter((f) => !s.narrow || (f.menu ? step === 'update' : step === 'keep')), ...(!s.narrow || step !== 'update' ? [s.answer] : [])]) { ok(f.y >= s.inside.y - 1 && f.b <= s.inside.b + 1 && f.r <= s.inside.r + 1, `${at}: "${f.says}" isn't in sight`); for (const o of s.panel) ok(!touch(f, o), `${at}: the popup covers "${f.says}"`) } }
    for (const one of await p.evaluate(missed, '.popups button,.first .bar a,.first .for a,#made summary,#phases button,#go')) ok(false, `${at}: a mouse doesn't reach "${one}"`)
    if (out && wrong.length > before) await p.screenshot({ path: `${out}/${at.replaceAll(/[ ,]+/g, '-')}.png` })
  }
  // The words behind the small line open upwards, over the ground and over no word of the step.
  await p.evaluate(() => window.dispatchEvent(new CustomEvent('wish', { detail: 'ask' }))); await p.locator('#made summary').click(); const opened = await p.evaluate(words); ok(opened.page.some((f) => f.says.startsWith('Mira’s page is')), `${browser} ${width}: where the page comes from doesn't open`); good(opened.page, `${browser} ${width} where it comes from`); await p.locator('#made summary').click()
  // The diagram opens in its easier view, and the part about updates leads to an update.
  ok(await p.locator('#how input[value=wish]').isChecked() && await p.locator('#how input[value=what]').isChecked(), `${browser} ${width}: the diagram doesn't open with what happens in a wish`)
  await p.locator('#see-update').click(); ok(await p.locator('#part-name').textContent() === '1. Copy', `${browser} ${width}: the part about updates doesn't lead to an update`)
  // The two answers to the trial, and what comes after a "no", with a mouse.
  const said = () => p.locator('#says').textContent(), press = (go) => p.locator(`[data-go=${go}]`).click({ timeout: 3000 }).then(() => true, () => false), shown = (d) => p.evaluate((x) => window.dispatchEvent(new CustomEvent('wish', { detail: x })), d)
  await shown('try'); ok(await press('keep') && (await said()).startsWith('Mira said yes'), `${browser} ${width}: a mouse can't press "Keep it"`); await shown('try'); ok(await press('no') && (await said()).startsWith('Mira said no'), `${browser} ${width}: a mouse can't press "No"`); ok(await press('again') && await p.locator('[data-go=send]').isVisible(), `${browser} ${width}: a mouse can't make another wish`)
  for (const which of ['wish', 'update']) for (const n of which === 'wish' ? [1, 2, 3, 4, 5, 6] : [1, 2, 3, 4, 5]) for (const about of ['what', 'why', 'fails']) {
    await p.evaluate((d) => window.dispatchEvent(new CustomEvent('how', { detail: d })), `${which} ${n}`); await p.locator(`#how label:has(input[value=${about}])`).click(); const s = await p.evaluate(words), at = `${browser} ${width} the diagram, ${which} ${n} ${about}`, before = wrong.length; good(s.how, at); good(s.diagram.words, at); ok(s.diagram.words.length > 7, `${at}: the diagram has no words`)
    if (out && wrong.length > before) await p.screenshot({ path: `${out}/${at.replaceAll(/[ ,]+/g, '-')}.png` })
  }
  await p.close()
}
/** Somebody opens a step on a slow line: the app's page comes after the fonts, and they move the window. The first name is in sight all the same. */
async function late(b, browser, [width, height]) {
  const p = await b.newPage({ viewport: { width, height }, reducedMotion: 'reduce' }); let let_go; const held = new Promise((r) => { let_go = r }); await p.route(/teacher-1-before.*\.js/, async (r) => { await held; await r.continue() })
  // The fonts come after the first drawing, as they do on a slow line.
  let fonts; const drawn = new Promise((r) => { fonts = r }); await p.route(/\.woff2/, async (r) => { await drawn; await r.continue() })
  await p.goto(`${url}#step=try`, { waitUntil: 'commit' }); await p.locator('.popups .strip').waitFor(); await p.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))); fonts(); await p.evaluate(() => document.fonts.ready); await p.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))); let_go()
  await p.waitForFunction(() => document.querySelector('.real.here')?.shadowRoot.querySelector('tbody th')); await p.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))); const s = await p.evaluate(words)
  for (const o of s.panel) ok(s.answer.b <= o.y || s.answer.r <= o.x, `${browser} ${width} on a slow line: the popup covers "${s.answer.says}"`); await p.close()
}
async function wishKeys(b, browser) {
  const p = await b.newPage({ viewport: { width: 1440, height: 900 }, reducedMotion: 'reduce' }), says = () => p.locator('#says').textContent(), names = []; await p.goto(url)
  for (let i = 0; i < 33; i++) { await p.keyboard.press('Tab'); const f = await p.evaluate(() => { const e = document.activeElement, x = e.matches('fieldset input') ? e.nextElementSibling : e, s = getComputedStyle(x); return { name: (e.getAttribute('aria-label') || e.labels?.[0]?.textContent || e.textContent).trim(), ring: s.outlineStyle !== 'none' && parseFloat(s.outlineWidth) >= 2 } }); names.push(f.name); ok(f.name !== '', `${browser} keys: a stop without a name after ${names.at(-2)}`); ok(f.ring, `${browser} keys: no ring on ${f.name}`) }
  for (const want of ['How it works', 'Code', 'For engineers', 'Where it comes from', 'Look at an update', 'Send', 'Show us the place', '5Try', 'Next', 'A wish', 'What happens']) ok(names.some((n) => n.startsWith(want)), `${browser} keys: ${want} can't be reached: ${names.join(' | ')}`)
  await p.locator('[data-go=point]').focus(); await p.keyboard.press('Enter'); ok(await p.locator('.hint').isVisible(), `${browser} keys: pointing doesn't begin`); await p.evaluate(() => document.querySelector('.real.here').shadowRoot.querySelectorAll('nav a')[2].focus()); await p.keyboard.press('Enter'); ok((await p.locator('.place').textContent()).includes('Submissions'), `${browser} keys: the place isn't named`)
  await p.locator('[data-go=send]').focus(); await p.keyboard.press('Enter'); ok((await says()).startsWith('An AI looks'), `${browser} keys: Send does nothing`); ok(await p.evaluate(() => !!document.activeElement?.closest('.popups')), `${browser} keys: the focus is lost after Send`)
  await p.locator('#go').focus(); for (let i = 0; i < 3; i++) await p.keyboard.press('Enter'); await p.locator('[data-go=no]').focus(); await p.keyboard.press('Enter'); ok((await says()).startsWith('Mira said no'), `${browser} keys: No does nothing`); ok(await p.locator('#go').textContent() === 'Start again', `${browser} keys: after No there is no new beginning`)
  await p.locator('[data-go=again]').focus(); await p.keyboard.press('Enter'); ok(await p.locator('[data-go=send]').isVisible(), `${browser} keys: another wish can't be made`)
  await p.evaluate(() => window.dispatchEvent(new CustomEvent('wish', { detail: 'try' }))); await p.locator('[data-go=keep]').focus(); await p.keyboard.press('Enter'); ok((await says()).startsWith('Mira said yes'), `${browser} keys: Keep it does nothing`)
  const part = () => p.locator('#part-name').textContent(); await p.locator('#part-next').focus(); for (let i = 0; i < 6; i++) await p.keyboard.press('Enter'); ok(await part() === '1. Copy', `${browser} keys: after the wish the diagram doesn't show the update, but ${await part()}`); await p.locator('#how input[value=wish]').focus(); await p.keyboard.press('Space'); ok(await part() === '1. Ask', `${browser} keys: the diagram doesn't go back to the wish`)
  await p.close()
}
/** The other pages of the whole site: they start under these headers, look right, and do what they are for. */
const OTHERS = {
  'end-it/': async (p, at) => { await p.locator('main[data-engine=ready]').waitFor({ timeout: 20000 }); await p.locator('[data-mark]').click(); await p.locator('[data-result]:visible').waitFor(); ok((await p.locator('[data-part=sentence]').innerText()).includes('It went back'), `${at}: just before the switch it doesn't go back`) },
  'past-us/': async (p, at) => { await p.locator('main[data-engine=ready]').waitFor({ timeout: 20000 }); await p.locator('[data-try=twice]').click(); await p.locator('[data-answer]:visible').waitFor(); ok((await p.locator('[data-answer]').innerText()).includes('noticed your change'), `${at}: a message sent twice isn't noticed`) },
  'break-it': async (p, at) => ok(await p.locator('.card').count() > 30, `${at}: the cards are missing`),
  'film/': async (p, at) => {
    const s = await p.evaluate(() => { const v = document.querySelector('video'), r = v.getBoundingClientRect(); return { controls: v.controls, paused: v.paused, auto: v.autoplay, tracks: [...v.textTracks].map((t) => `${t.kind} ${t.mode}`).join(), wide: r.width, of: innerWidth, bottom: r.bottom, high: innerHeight, scripts: document.scripts.length } })
    ok(s.controls && s.paused && !s.auto && s.scripts === 0, `${at}: the film has no controls, or it starts by itself: ${JSON.stringify(s)}`); ok(s.tracks === 'subtitles disabled', `${at}: the subtitles are ${s.tracks}`)
    ok(s.bottom <= s.high && (s.wide > s.of * 0.9 || s.bottom > s.high * 0.85), `${at}: the player is small or not whole on the screen: ${JSON.stringify(s)}`)
  },
  'no-such-page': async (p, at) => ok(await p.locator('h1').innerText() === 'Nothing grows here', `${at}: not our page`),
}
async function other(b, browser, name, [width, height]) {
  const p = await b.newPage({ viewport: { width, height } }), at = `${browser} ${width} /${name}`
  p.on('pageerror', (e) => ok(false, `${at}: ${e.message}`)); p.on('console', (m) => { if (m.type() === 'error' && !(name === 'no-such-page' && m.text().includes('404'))) ok(false, `${at}: ${m.text().slice(0, 200)}`) })
  p.on('response', (r) => ok(r.ok() || name === 'no-such-page', `${at}: ${r.url()} is ${r.status()}`)); p.on('request', (r) => ok(r.url().startsWith(url), `${at}: asks for ${r.url()}`))
  await p.goto(url + name); await p.evaluate(() => document.fonts.ready); await OTHERS[name](p, at).catch((e) => ok(false, `${at}: ${e.message.split('\n')[0]}`)); await p.evaluate(() => document.fonts.ready)
  const s = await p.evaluate(() => {
    const rgb = (c) => (c.match(/[\d.]+/g) ?? []).map(Number), light = ([r, g, b]) => { const f = (v) => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4 }; return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b) }
    const behind = (e) => { for (let x = e; x; x = x.parentElement) { const c = rgb(getComputedStyle(x).backgroundColor); if (c.length === 3 || c[3] === 1) return c } return [255, 255, 255] }
    const words = [...document.querySelectorAll('h1,h2,h3,h4,p,li,a,button:enabled,label,figcaption,code,b')].filter((e) => e.checkVisibility({ visibilityProperty: true }) && e.textContent.trim()).map((e) => { const r = e.getBoundingClientRect(), z = getComputedStyle(e), a = light(rgb(z.color)), b = light(behind(e)); return { says: e.textContent.trim().slice(0, 40), x: r.left, r: r.right, size: parseFloat(z.fontSize), contrast: (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05), slides: !!e.closest('.worlds') } })
    return { wide: document.documentElement.scrollWidth, words, bar: [...document.querySelectorAll('.bar a')].map((e) => e.getAttribute('href')) }
  })
  ok(s.wide <= width, `${at}: the page is ${s.wide} wide`); ok(s.words.length > 2, `${at}: no words`); if (name.endsWith('/')) ok(s.bar.length === 2 && s.bar[1].startsWith('/'), `${at}: no way back to the story`)
  for (const f of s.words) { ok(f.contrast >= (f.size >= 24 ? 3 : 4.5), `${at}: "${f.says}" has a contrast of ${f.contrast.toFixed(1)}`); ok(f.size >= 12, `${at}: "${f.says}" is ${f.size} px`); ok(f.slides || (f.x >= -1 && f.r <= width + 1), `${at}: "${f.says}" leaves the screen`) }
  if (out) await p.screenshot({ path: `${out}/${browser}-${width}-${name.replace('/', '')}.png`, fullPage: true })
  await p.close()
}
/** The film: it plays, one can jump to its end, and the subtitles come when somebody switches them on. Only in a browser that knows H.264. */
async function film(b, browser) {
  const p = await b.newPage({ viewport: { width: 1280, height: 800 } }), at = `${browser} /film/`, parts = []; p.on('console', (m) => { if (m.type() === 'error') ok(false, `${at}: ${m.text().slice(0, 200)}`) }); p.on('response', (r) => { if (r.url().endsWith('.mp4')) parts.push(r.status()) })
  await p.goto(`${url}film/`); const knows = await p.evaluate(() => document.createElement('video').canPlayType('video/mp4; codecs="avc1.640028, mp4a.40.2"')); if (!knows) { notes.push(`${browser} doesn't know H.264: the film was not played there`); await p.close(); return }
  const said = await p.evaluate(async () => { const v = document.querySelector('video'), until = (ready) => new Promise((done) => { const began = performance.now(), look = () => ready() ? done(true) : performance.now() - began > 15000 ? done(false) : setTimeout(look, 50); look() }); v.muted = true; v.textTracks[0].mode = 'showing'; await v.play()
    const plays = await until(() => v.currentTime > 0.5); v.currentTime = 160; const jumps = await until(() => !v.seeking && v.currentTime > 160.3 && v.readyState > 2), cues = await until(() => v.textTracks[0].cues?.length > 0); v.pause()
    return { plays, jumps, cues: cues ? v.textTracks[0].cues.length : 0, now: v.textTracks[0].activeCues?.[0]?.text, seconds: v.duration, size: `${v.videoWidth}x${v.videoHeight}`, error: v.error?.message } })
  ok(said.plays && said.jumps && said.cues === readFileSync(join(folder, 'film/wishtree-film.en.vtt'), 'utf8').split(' --> ').length - 1 && Math.abs(said.seconds - FILM.seconds) < 0.1 && said.size === '1920x1080', `${at}: ${JSON.stringify(said)}`); ok(parts.length > 1 && parts.every((n) => n === 206), `${at}: answers ${parts.join()}`); if (out) await p.screenshot({ path: `${out}/${browser}-film-at-160.png` }); await p.close()
  const c = await b.newContext({ javaScriptEnabled: false, viewport: { width: 390, height: 844 } }), q = await c.newPage(); await q.goto(`${url}film/`); ok(await q.locator('video').isVisible() && await q.getByText('AI voice').isVisible(), `${at}: without JavaScript something is missing`); await c.close()
}
/** Every address of ours that the front page leads to is there. */
async function links(b) {
  const p = await b.newPage(); await p.goto(url); const ends = await p.evaluate(() => [...document.querySelectorAll('a[href^="#"]')].filter((a) => a.getAttribute('href').length > 1 && !document.querySelector(a.getAttribute('href'))).map((a) => a.getAttribute('href'))); ok(ends.length === 0, `the links to ${ends} lead nowhere`); const found = await p.evaluate(() => [...document.querySelectorAll('a[href^="/"]')].map((a) => a.getAttribute('href')))
  ok(['/end-it/', '/past-us/', '/film/'].every((to) => found.includes(to)), 'the front page does not lead to all the others'); for (const to of found) ok((await p.request.get(new URL(to, url).href)).ok(), `the link to ${to} leads nowhere`); await p.close()
}
/** Runs all of them, and never more than four side by side: all at once, both browsers took over 4 GB and were killed. */
const inTurn = async (jobs) => { const left = [...jobs]; await Promise.all(Array.from({ length: 4 }, async () => { for (let job = left.shift(); job; job = left.shift()) await job() })) }
const others = process.env.FOLDER ? Object.keys(OTHERS) : []
const use = [...(process.env.CH ? [['Chromium', chromium, process.env.CH]] : []), ...(process.env.FF ? [['Firefox', firefox, process.env.FF]] : [])]; if (!use.length) throw new Error('CH or FF names a browser')
await Promise.all(use.map(async ([name, kind, executablePath]) => { const b = await kind.launch({ executablePath }); const part = (which, ...jobs) => !process.env.PART || process.env.PART.split(',').includes(which) ? jobs : []
  await inTurn([...part('motion', () => motion(b, name)), ...part('first', ...SIZES.map((s) => () => first(b, name, s)), ...SIZES.map((s) => () => late(b, name, s)), () => wishKeys(b, name)), ...part('walk', ...SIZES.map((s) => () => walk(b, name, s)), () => keys(b, name)), ...part('others', ...(others.length ? [() => links(b), () => film(b, name)] : []), ...others.flatMap((o) => SIZES.map((s) => () => other(b, name, o, s))))]); await b.close() }))
server.close()
for (const n of notes) console.log('note:', n)
const lines = [...new Set(wrong)]; for (const l of lines) console.log('wrong:', l)
console.log(`${checks} checks in ${use.map(([n]) => n).join(' and ')}, ${wrong.length} failed`); process.exit(wrong.length ? 1 : 0)
