import { test } from '@playwright/test'
import { shopWindow } from './bakery.mjs'

test('the wish: a shop window for the bakery, with pickup times', ({ browser, baseURL }) =>
  shopWindow(async () => (await browser.newContext({ baseURL })).newPage()))
