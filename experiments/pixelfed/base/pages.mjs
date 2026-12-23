// Opens pages in a real browser as a logged-in visitor and prints how long they took.
// node pages.mjs <address of the server> <how many>, with LAB_PASSWORD in the environment
import { chromium } from '@playwright/test'

const [site, count] = process.argv.slice(2)
const browser = await chromium.launch({ channel: 'chromium' })
const page = await browser.newPage({ baseURL: site })
await page.goto('/login')
await page.getByLabel(/e-?mail/i).first().fill('noor.visits' + '@example.test')
await page.getByRole('textbox', { name: /password/i }).fill(process.env.LAB_PASSWORD)
await page.getByRole('button', { name: /^log ?in$/i }).click()
await page.getByText('First batch of the day').first().waitFor()

const times = []
for (let i = 0; i < Number(count); i++) {
  const from = performance.now()
  await page.goto(['/', '/morningcrust', '/pia.outdoors'][i % 3], { waitUntil: 'networkidle' })
  times.push(performance.now() - from - 500) // "networkidle" means 500 ms without a request
  const broken = await page.evaluate(() => [...document.images].filter((i) => i.complete && !i.naturalWidth).length)
  if (broken) throw new Error(`${page.url()} shows ${broken} broken pictures`)
}
times.sort((a, b) => a - b)
console.log(`${count} pages: median ${times[count >> 1].toFixed(0)} ms, slowest ${times.at(-1).toFixed(0)} ms`)
await browser.close()
