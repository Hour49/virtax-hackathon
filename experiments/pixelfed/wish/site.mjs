// What a person does on any Pixelfed: log in, find a profile through the home feed, look at the photos.
// Only words on the screen, no style, file or address of one release.
import { expect } from '@playwright/test'

export const BAKER = 'morningcrust'
export const NEIGHBOUR = 'pia.outdoors'
export const VISITOR = 'noor.visits'
export const PICKUP = /pick[\s-]?up/i

export async function logIn(page, username) {
  await page.goto('/')
  await page.getByRole('link', { name: /log ?in/i }).first().click()
  await page.getByLabel(/e-?mail/i).first().fill(`${username}@${'example.test'}`)
  await page.getByRole('textbox', { name: /password/i }).fill(process.env.LAB_PASSWORD)
  await page.getByRole('button', { name: /^log ?in$/i }).click()
  await expect(page.getByText('First batch of the day'), `${username} is logged in and sees the home feed`).toBeVisible()
}

// Pages can hold a second, hidden copy of a text for another screen size. A person sees the visible one.
export const visibleText = (page, text) => page.getByText(text).filter({ visible: true }).first()

// The address behind someone's name in the home feed. It is the one to share: it also works without an account.
export async function profileAddress(page, username) {
  const href = await page.getByRole('link', { name: username, exact: true }).first().getAttribute('href')
  return new URL(href, page.url()).href
}

// A grid: at least this many photos that have loaded, side by side and in more than one row.
export async function seesPhotoGrid(page, who, atLeast) {
  await expect(async () => {
    const tops = await page.evaluate(() => {
      window.scrollTo(0, document.body.scrollHeight) // photos further down load late
      return [...document.images]
        .filter((image) => image.naturalWidth && image.checkVisibility() && image.getBoundingClientRect().width > 160)
        .map((image) => Math.round((image.getBoundingClientRect().top + window.scrollY) / 20))
    })
    const rows = new Set(tops).size
    expect(tops.length, `${who} sees the photos`).toBeGreaterThanOrEqual(atLeast)
    expect(rows, `${who} sees more than one row of photos`).toBeGreaterThan(1)
    expect(tops.length / rows, `${who} sees photos side by side`).toBeGreaterThan(1)
  }).toPass({ timeout: 15_000 })
}
