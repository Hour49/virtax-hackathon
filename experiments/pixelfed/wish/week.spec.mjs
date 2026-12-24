// What results.sh looks at around the real update: the week that the baker saves on the old version, who sees it afterwards,
// and the plain update, without the wish, next to it. The pictures are those in README.md.
import { expect, test } from '@playwright/test'
import { BAKER, logIn, NEIGHBOUR, PICKUP, profileAddress, seesPhotoGrid, VISITOR } from './site.mjs'

// The server "updated". Not "new": there the new release made the pictures itself, and those differ a little from old ones.
const PLAIN = 'http://127.0.0.1:8091'
const DAYS = ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday']
const WEEK = { Wednesday: ['06:30', '13:00'], Friday: ['15:30', '18:30'], Saturday: ['07:30', '12:00'] }
const shown = new RegExp(Object.entries(WEEK).map(([day, [from, to]]) => `${day}\\s*${from} – ${to}`).join('\\s*'))

async function seesTheWeek(page) {
  await expect(page.locator('body')).toContainText(shown, { useInnerText: true })
  for (const day of DAYS.filter((day) => !WEEK[day])) await expect(page.getByText(day, { exact: true })).toHaveCount(0)
}

async function picture(page, name) {
  await seesPhotoGrid(page, 'the baker', 9)
  await page.evaluate(() => window.scrollTo(0, 0))
  await page.screenshot({ path: `pictures/${name}.jpg`, quality: 80, animations: 'disabled' })
}

test('the baker saves a week', async ({ page }) => {
  await logIn(page, BAKER)
  await page.goto(await profileAddress(page, BAKER))
  await page.getByRole('link', { name: 'Edit pickup times' }).click()
  for (const day of DAYS) {
    await page.getByLabel(`${day} from`).fill(WEEK[day]?.[0] ?? '')
    await page.getByLabel(`${day} to`).fill(WEEK[day]?.[1] ?? '')
  }
  await page.getByRole('button', { name: 'Save' }).click()
  await seesTheWeek(page)
  await picture(page, 'old-version')
})

test('the baker, a visitor and someone without an account see that week', async ({ browser, baseURL }) => {
  const [baker, visitor, passerBy] = await Promise.all([1, 2, 3].map(() => browser.newPage({ baseURL })))
  await Promise.all([logIn(baker, BAKER), logIn(visitor, VISITOR)])
  const address = await profileAddress(visitor, BAKER)
  for (const page of [baker, visitor, passerBy]) {
    await page.goto(address)
    await seesTheWeek(page)
  }
  await picture(baker, 'updated')
})

test('after the plain update, nothing says pickup', async ({ browser }) => {
  const page = await browser.newPage({ baseURL: PLAIN })
  await logIn(page, BAKER)
  await page.goto(await profileAddress(page, BAKER))
  await picture(page, 'plain-new-release')
  await expect(page.getByText(PICKUP)).toHaveCount(0)
})

test('the profile of someone else is the same as after the plain update, pixel for pixel', async ({ browser, baseURL }) => {
  const draw = async (site) => {
    const page = await browser.newPage({ baseURL: site })
    await page.goto(`/${NEIGHBOUR}`)
    await seesPhotoGrid(page, 'someone without an account', 5)
    return page.screenshot({ fullPage: true, animations: 'disabled' })
  }
  // Now and then the browser draws the same photo a tiny bit differently (1 of 48 loads, by at most 2 of 255). So an unequal pair
  // proves nothing, but one equal pair proves that the pages are the same.
  await expect(async () => expect((await draw(baseURL)).equals(await draw(PLAIN))).toBe(true)).toPass({ timeout: 30_000 })
})
