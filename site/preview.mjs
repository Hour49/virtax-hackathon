// CH=a Chromium node preview.mjs: makes public/preview.png, the picture that stands beside a shared link, from the built page (`npm run build`).
import { chromium } from 'playwright-core'
import { preview } from 'vite'

const s = await preview({ preview: { port: 0, host: '127.0.0.1' } }), b = await chromium.launch({ executablePath: process.env.CH })
const p = await b.newPage({ viewport: { width: 1200, height: 630 }, reducedMotion: 'reduce' })
await p.goto(`${s.resolvedUrls.local[0]}#step=keep`)
await p.addStyleTag({ content: '.first { height: 630px !important; min-height: 0 !important; grid-template-columns: 560px 1fr !important } .first .bar nav, .for, .cue, .hold, .made, .window { display: none !important } .first .tell { align-self: center; grid-row: 2 / 4 !important } .first h1 { font-size: 58px !important; max-width: none !important } .lead { font-size: 23px !important } .name { font-size: 27px !important }' })
await p.evaluate(() => document.fonts.ready); await p.waitForTimeout(500)
await p.screenshot({ path: 'public/preview.png' }); await b.close(); await s.close(); process.exit(0)
