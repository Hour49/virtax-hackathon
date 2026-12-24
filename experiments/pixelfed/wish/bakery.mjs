// The wish from README.md, as three people try it: the baker, a visitor with an account, and someone without one.
import { expect, test } from '@playwright/test'
import { BAKER, logIn, PICKUP, profileAddress, seesPhotoGrid, visibleText, VISITOR } from './site.mjs'

const DAYS = ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday']
const EDIT = /\b(edit|set|change|add|manage)\b.*pick[\s-]?up/i
const editPickup = (page) => page.getByRole('button', { name: EDIT }).or(page.getByRole('link', { name: EDIT }))
const fieldsFor = (page, day) => page.getByLabel(new RegExp(day, 'i')).and(page.locator('input'))

// Other days and times on every run, so that a page which only prints the expected words can't pass.
const random = (list) => list[Math.floor(Math.random() * list.length)]
const someTimes = () => [`0${random([6, 7, 8, 9])}:${random(['00', '30'])}`, `${random([13, 14, 15, 16, 17])}:${random(['00', '30'])}`]

// 17:30 may also be written 17.30, 5:30 PM or 5:30 p.m.
function written(time) {
  const [hour, minute] = time.split(':')
  const [half, otherHalf] = hour < 12 ? ['a', 'p'] : ['p', 'a']
  return `(?<!\\d)(?:0?${+hour}[:.]${minute}(?!\\s*${otherHalf}\\.?m)|0?${hour % 12 || 12}[:.]${minute}\\s*${half}\\.?m)`
}

// The text after the word "Pickup", split into days.
async function pickupDays(page) {
  const text = (await page.locator('body').innerText()).replace(/\s+/g, ' ')
  const [, ...panel] = text.split(PICKUP)
  const parts = panel.join(' ').split(/(?=\b(?:Mon|Tue|Tues|Wed|Wednes|Thu|Thurs|Fri|Sat|Satur|Sun)(?:day)?\b)/i)
  return Object.fromEntries(DAYS.map((day) => [day, parts.find((part) => part.toLowerCase().startsWith(day.slice(0, 3).toLowerCase())) ?? '']))
}

async function seesPickup(page, who, week) {
  await expect(async () => {
    const days = await pickupDays(page)
    for (const day of DAYS) {
      if (week[day]) {
        const [from, to] = week[day]
        expect(days[day], `${who} sees pickup on ${day} from ${from} to ${to}`).toMatch(new RegExp(`${written(from)}.*${written(to)}`, 'i'))
      } else {
        expect(days[day], `${who} sees no pickup times on ${day}`).not.toMatch(/\d[:.]\d\d/)
      }
    }
  }).toPass({ timeout: 10_000 })
}

async function setPickup(page, week) {
  if (!(await fieldsFor(page, 'Monday').first().isVisible())) await editPickup(page).first().click()
  for (const day of DAYS) {
    await expect(fieldsFor(page, day), `the baker finds a start and an end time for ${day}`).toHaveCount(2)
    for (const i of [0, 1]) await fieldsFor(page, day).nth(i).fill(week[day]?.[i] ?? '')
  }
  await page.getByRole('button', { name: /^save/i }).click()
}

const shown = (week) => Object.entries(week).map(([day, [from, to]]) => `${day} ${from}-${to}`).join(', ')

export async function shopWindow(newPage) {
  const [baker, visitor, passerBy] = [await newPage(), await newPage(), await newPage()]

  await test.step('without the wish: all three can open the profile and see the photos', async () => {
    await Promise.all([logIn(baker, BAKER), logIn(visitor, VISITOR)])
    const address = await profileAddress(visitor, BAKER)
    for (const [page, who] of [[baker, 'the baker'], [visitor, 'a visitor'], [passerBy, 'someone without an account']]) {
      await page.goto(address)
      await expect(visibleText(page, 'Morning Crust Bakery'), `${who} sees whose profile it is`).toBeVisible()
      await seesPhotoGrid(page, who, 9)
    }
  })

  const [first, second] = [random(DAYS.slice(0, 3)), random(DAYS.slice(3))]
  const week = { [first]: someTimes(), [second]: someTimes() }
  await test.step(`the baker sets ${shown(week)}`, async () => {
    await expect(editPickup(baker).first(), 'THE WISH IS MISSING: the baker finds nothing on their own profile to edit pickup times').toBeVisible()
    await setPickup(baker, week)
    await seesPickup(baker, 'the baker', week)
    await baker.reload()
    await seesPickup(baker, 'after a reload, the baker', week)
  })

  const visitorsSee = async (now) => {
    for (const [page, who] of [[visitor, 'a visitor'], [passerBy, 'someone without an account']]) {
      await page.reload()
      await seesPickup(page, who, now)
      await seesPhotoGrid(page, who, 9)
      await expect(editPickup(page), `${who} can't edit the pickup times`).toHaveCount(0)
    }
  }
  await test.step('visitors see the photos and the pickup times', () => visitorsSee(week))

  let changed = someTimes()
  while (shown({ [second]: changed }) === shown({ [second]: week[second] })) changed = someTimes()
  await test.step(`the baker changes that to ${shown({ [second]: changed })} only`, async () => {
    await setPickup(baker, { [second]: changed })
    await seesPickup(baker, 'the baker', { [second]: changed })
  })
  await test.step('visitors see the new times and not the old ones', () => visitorsSee({ [second]: changed }))
}
