// node parts.mjs OUT WIDTH HEIGHT [chromium|firefox]: a picture of each section below the first screen, and of what a visitor can do there.
import * as pw from 'playwright-core'
import { preview } from 'vite'
const [out, w, h, kind = 'chromium'] = process.argv.slice(2), server = await preview({ preview: { port: 0, host: '127.0.0.1' } }), b = await pw[kind].launch({ executablePath: kind === 'firefox' ? process.env.FF : process.env.CH }), p = await b.newPage({ viewport: { width: +w, height: +h } })
p.on('pageerror', (e) => console.log('ERROR', e.message)); p.on('console', (m) => m.type() === 'error' && console.log(m.text()))
const shot = async (id, name) => p.locator(`#${id}`).screenshot({ path: `${out}/${w}-${name}.png` }), wait = (ms) => p.waitForTimeout(ms)
await p.goto(server.resolvedUrls.local[0]); await wait(300); await p.screenshot({ path: `${out}/${w}-0-top.png` })
await p.locator('#break').scrollIntoViewIfNeeded(); await p.locator('#attacks').scrollIntoViewIfNeeded(); await wait(3000); await shot('break', '1-break'); await p.locator('.switch').click(); await wait(2600); await p.locator('#attack-next').click(); await shot('break', '2-break-off')
await p.locator('#switching').scrollIntoViewIfNeeded(); await wait(400); await p.locator('#kill-it').click(); await wait(1500); await shot('kill', '3-kill'); await wait(2400); await shot('kill', '4-back'); await p.locator('#place').fill('11'); await p.locator('#kill-it').click(); await wait(3600); await shot('kill', '5-on')
await shot('against', '6-against'); await shot('yours', '7-yours'); console.log(w, 'wide:', await p.evaluate(() => [document.documentElement.scrollWidth, document.documentElement.scrollHeight].join(' x ')))
await b.close(); await server.close()
