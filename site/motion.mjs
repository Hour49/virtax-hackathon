// node motion.mjs DESIGN OUT: plays from the first turn on, pulls the view open meanwhile, and measures the frames. With reduced motion, too.
import { chromium } from 'playwright-core'
import { preview } from 'vite'
const [design, out] = process.argv.slice(2), server = await preview({ preview: { port: 0, host: '127.0.0.1' } }), url = `${server.resolvedUrls.local[0]}design-${design}.html`
const b = await chromium.launch({ executablePath: process.env.CH })
const p = await b.newPage({ viewport: { width: 1440, height: 900 } }); p.on('pageerror', (e) => console.log('ERROR', e.message))
const weight = []; p.on('response', async (r) => { try { weight.push([new URL(r.url()).pathname, (await r.body()).length]) } catch {} })
await p.goto(url); await p.waitForTimeout(3400)
console.log('after 3.4 s the button says:', await p.locator('#turn').innerText(), '| requests', weight.length, 'bytes', weight.reduce((a, [, n]) => a + n, 0))
await p.evaluate(() => { window.f = []; let l = performance.now(); const t = (n) => { window.f.push(n - l); l = n; requestAnimationFrame(t) }; requestAnimationFrame(t) })
await p.click('#turn')
for (let i = 0; i < 8; i++) { await p.waitForTimeout(650); if (i === 1) design === 'a' ? await p.locator('.views label').nth(1).click() : await p.locator('.open span').nth(1).click(); await p.screenshot({ path: `${out}/${design}-play-${i}.png` }) }
await p.evaluate(() => { window.f.length = 0 }); await p.waitForTimeout(6000)
const f = (await p.evaluate(() => window.f)).sort((x, y) => x - y); console.log('frames in 6 s', f.length, 'middle', f[f.length >> 1].toFixed(1), 'p99', f[Math.floor(f.length * .99)].toFixed(1), 'longest', f.at(-1).toFixed(1), 'ms')
const c = await b.newContext({ reducedMotion: 'reduce', viewport: { width: 1440, height: 900 } }), q = await c.newPage(); await q.goto(url); await q.waitForTimeout(400)
const at = async () => q.evaluate(() => document.querySelector('#see').textContent); const a1 = await at(); await q.click('#turn'); await q.waitForTimeout(100); console.log('reduced motion: "' + a1 + '" then at once "' + await at() + '"')
await b.close(); await server.close()
