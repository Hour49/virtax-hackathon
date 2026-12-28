// node motion.mjs WHAT OUT: `film` records the story as a visitor would drive it (OUT/film.webm), `measure` says frames, weight, reduced motion and keys.
import { chromium } from 'playwright-core'
import { preview } from 'vite'
const [what, out] = process.argv.slice(2), server = await preview({ preview: { port: 0, host: '127.0.0.1' } }), url = `${server.resolvedUrls.local[0]}index.html`
const b = await chromium.launch({ executablePath: process.env.CH }), size = { width: 1440, height: 900 }
const wait = (p, ms) => p.waitForTimeout(ms), view = (p, n) => p.locator('.views label').nth(n).click()
/** A click with the mouse alone. Playwright's own click scrolls the page when a button still moves, and a visitor's doesn't. */
const hit = async (p, what) => { const r = await p.locator(what).first().boundingBox(); await p.mouse.click(r.x + r.width / 2, r.y + r.height / 2) }
if (what === 'film') {
  const c = await b.newContext({ viewport: size, recordVideo: { dir: out, size } }), p = await c.newPage(); p.on('pageerror', (e) => console.log('ERROR', e.message))
  await p.goto(url); await wait(p, 1500); await p.mouse.move(520, 300, { steps: 20 }); await p.mouse.move(760, 330, { steps: 30 }); await hit(p, '#turn'); await wait(p, 1500); await hit(p, '.views label:nth-of-type(2)'); await wait(p, 5000); await hit(p, '.views label:nth-of-type(3)')
  await p.waitForFunction(() => !document.querySelector('#turn').hidden, null, { timeout: 40000 }); await hit(p, '.views label:nth-of-type(1)'); await wait(p, 1800); await hit(p, '#turn'); await wait(p, 5200); await hit(p, '.views label:nth-of-type(2)')
  await p.waitForFunction(() => !document.querySelector('#turn').hidden, null, { timeout: 40000 }); await wait(p, 900); await hit(p, '.views label:nth-of-type(3)'); await wait(p, 900); await hit(p, '#turn'); await wait(p, 22000)
  await hit(p, '.into[aria-label*="Five"]'); for (let i = 0; i < 4; i++) { await wait(p, 1700); await hit(p, '#zoom-next') } await wait(p, 1500); await hit(p, '#zoom-out'); await wait(p, 900)
  await p.evaluate(() => window.dispatchEvent(new CustomEvent('go', { detail: 14.02 }))); await hit(p, '.views label:nth-of-type(1)'); await hit(p, '#play'); await p.waitForFunction(() => !document.querySelector('#turn').hidden, null, { timeout: 20000 }); await wait(p, 1800); await hit(p, '#turn'); await wait(p, 9000); await p.locator('#whens button').first().click(); await wait(p, 1600); await p.locator('#whens button').last().click(); await wait(p, 1500)
  const v = p.video(); await c.close(); await v.saveAs(`${out}/film.webm`)
} else {
  const p = await b.newPage({ viewport: size }); p.on('pageerror', (e) => console.log('ERROR', e.message)); p.on('console', (m) => m.type() === 'error' && console.log('console', m.text()))
  const weight = []; p.on('response', async (r) => { try { weight.push([new URL(r.url()).pathname, (await r.body()).length]) } catch {} })
  await p.goto(url); await wait(p, 2500); console.log('first view:', weight.length, 'requests,', weight.reduce((a, [, n]) => a + n, 0), 'bytes', weight.sort((x, y) => y[1] - x[1]).slice(0, 4).map((x) => x.join(' ')).join(', '))
  for (const [name, hash] of [['see', 'p=0.5&view=see'], ['both', 'p=5.3&view=both'], ['behind, five worlds', 'p=10.3&view=behind']]) {
    await p.goto('about:blank'); await p.goto(`${url}#${hash}`); await wait(p, 700); await p.click('#play')
    const f = await p.evaluate(() => new Promise((done) => { const f = []; let l = performance.now(); const t = (n) => { f.push(n - l); l = n; if (f.length < 240) requestAnimationFrame(t); else done(f.slice(5).sort((a, b) => a - b)) }; requestAnimationFrame(t) }))
    console.log(`${name}: middle ${f[f.length >> 1].toFixed(1)} ms, 95% ${f[Math.floor(f.length * .95)].toFixed(1)}, longest ${f.at(-1).toFixed(1)}`)
  }
  const c = await b.newContext({ reducedMotion: 'reduce', viewport: size }), q = await c.newPage(); await q.goto(url); await wait(q, 400)
  const same = async () => q.evaluate(() => document.querySelector('#ink').toDataURL().length); const a = await same(); await wait(q, 600); console.log('reduced motion: stands still', a === await same()); await q.click('#turn'); await wait(q, 150); console.log('  the next step is there at once:', await q.locator('#see').textContent())
  const k = await b.newPage({ viewport: size }); await k.goto(`${url}#p=10.6&view=behind`); await wait(k, 500); const seen = []; for (let i = 0; i < 16; i++) { await k.keyboard.press('Tab'); seen.push(await k.evaluate(() => { const e = document.activeElement; return (e.getAttribute('aria-label') || e.textContent || e.value || e.tagName).trim().slice(0, 28) })) } console.log('keys:', seen.join(' | '))
}
await b.close(); await server.close()
