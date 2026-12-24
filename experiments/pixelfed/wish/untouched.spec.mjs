// What the wish must not touch. This passes with and without it.
import { expect, test } from '@playwright/test'
import { BAKER, logIn, NEIGHBOUR, PICKUP, profileAddress, seesPhotoGrid, visibleText } from './site.mjs'

test('not the wish: the home feed and the other profiles work as before', async ({ browser, baseURL }) => {
  const [pia, passerBy] = [await browser.newPage({ baseURL }), await browser.newPage({ baseURL })]

  await test.step('the home feed shows the latest photos with their captions', async () => {
    await logIn(pia, NEIGHBOUR)
    for (const [caption, photo] of [['First batch of the day', 'Two golden loaves'], ['Last light', 'Dark hills under a red sky']]) {
      await expect(pia.getByText(caption)).toBeVisible()
      const image = pia.getByRole('img', { name: photo }).first()
      await image.scrollIntoViewIfNeeded()
      await expect.poll(() => image.evaluate((i) => i.naturalWidth), `the photo "${photo}" has loaded`).toBeGreaterThan(0)
    }
    await expect(pia.getByText(PICKUP), 'the home feed says nothing about pickup').toHaveCount(0)
  })

  const [address, bakery] = [await profileAddress(pia, NEIGHBOUR), await profileAddress(pia, BAKER)]
  for (const [page, who] of [[pia, 'Pia herself'], [passerBy, 'someone without an account']]) {
    await test.step(`${who} sees her profile without a word about pickup`, async () => {
      await page.goto(address)
      await expect(visibleText(page, 'Pia Outdoors')).toBeVisible()
      await expect(page.locator('body')).toContainText(/5\s*posts/i)
      await seesPhotoGrid(page, who, 5)
      await expect(page.getByText(PICKUP), `${who} sees nothing about pickup`).toHaveCount(0)
    })
  }

  await test.step('the bakery keeps its posts and followers', async () => {
    await pia.goto(bakery)
    await expect(pia.locator('body')).toContainText(/9\s*posts\s*2\s*followers\s*1\s*following/i)
  })
})
