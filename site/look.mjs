// node look.mjs DESIGN OUT "name|width|height|hash" ...   pictures of the built page, with everything the console said
import { chromium } from 'playwright-core'
import { preview } from 'vite'
const [design, out, ...shots] = process.argv.slice(2)
const server = await preview({ preview: { port: 0, host: '127.0.0.1' } }), url = server.resolvedUrls.local[0]
const b = await chromium.launch({ executablePath: process.env.CH })
for (const shot of shots) {
  const [name, width, height, hash] = shot.split('|'), p = await b.newPage({ viewport: { width: +width, height: +height } })
  p.on('console', (m) => console.log(name, m.type(), m.text())); p.on('pageerror', (e) => console.log(name, 'ERROR', e.message))
  await p.goto(`${url}design-${design}.html${hash ? '#' + hash : ''}`); await p.waitForTimeout(700); await p.screenshot({ path: `${out}/${name}.png` }); await p.close()
}
await b.close(); await server.close()
