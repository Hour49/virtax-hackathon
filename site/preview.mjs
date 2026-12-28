// CH=a Chromium node preview.mjs: makes public/preview.png, the picture that stands beside a shared link, from the built page (`npm run build`).
import { chromium } from 'playwright-core'
import { preview } from 'vite'

const s = await preview({ preview: { port: 0, host: '127.0.0.1' } }), b = await chromium.launch({ executablePath: process.env.CH })
const p = await b.newPage({ viewport: { width: 1200, height: 630 }, reducedMotion: 'reduce' })
await p.goto(`${s.resolvedUrls.local[0]}#p=15.95&view=both`)
await p.addStyleTag({ content: '.screen { height: 630px } .time, .bar nav, .ground, .into, #turn, #see, #below, #app { display: none !important } #title { display: block !important; font-size: 43px } #above { width: 290px; top: 84px } .name { font-size: 27px }' })
await p.evaluate(() => document.fonts.ready); await p.waitForTimeout(500)
await p.screenshot({ path: 'public/preview.png' }); await b.close(); await s.close(); process.exit(0)
