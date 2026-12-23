// Opens pages in a real browser as a logged-in visitor and prints how long they took.
// node pages.mjs <address of the server> <how many>, with LAB_PASSWORD in the environment
import { chromium } from '@playwright/test'

const PAGES = [['/', 'First batch of the day'], ['/morningcrust', 'Morning Crust Bakery'], ['/pia.outdoors', 'Pia Outdoors']]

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
  const [path, text] = PAGES[i % PAGES.length]
  const from = performance.now()
  const answer = await page.goto(path, { waitUntil: 'networkidle' })
  times.push(performance.now() - from - 500) // "networkidle" means 500 ms without a request
  // An error page is quick and light, so it would look like a good result.
  if (answer.status() >= 400) throw new Error(`${page.url()} answered with status ${answer.status()}`)
  if (!(await page.getByText(text).filter({ visible: true }).count())) throw new Error(`${page.url()} doesn't show "${text}"`)
  const [photos, broken] = await page.evaluate(() => [
    [...document.images].filter((i) => i.naturalWidth && i.width > 160).length, // an avatar is smaller
    [...document.images].filter((i) => i.complete && !i.naturalWidth).length,
  ])
  if (!photos || broken) throw new Error(`${page.url()} shows ${photos} photos and ${broken} broken pictures`)
}
times.sort((a, b) => a - b)
console.log(`${count} pages: median ${times[count >> 1].toFixed(0)} ms, slowest ${times.at(-1).toFixed(0)} ms`)
await browser.close()
