// A check that can only fail proves nothing. Here the wished panel is laid over the real pages, in the browser only, and
// the check must pass. Then the panel gets one fault at a time, and the check must name it. Pixelfed isn't changed.
import { expect, test } from '@playwright/test'
import { shopWindow } from './bakery.mjs'

const FAULTS = {
  none: null,
  'none, and times look like 5:30 PM': null,
  'lost after a reload': /after a reload, the baker sees pickup on/,
  'only people with an account see it': /someone without an account sees pickup on/,
  'visitors keep seeing the first times': /a visitor sees (pickup on|no pickup times on)/,
  'always prints the same times': /the baker sees (pickup on|no pickup times on)/,
  'days without times look open': /the baker sees no pickup times on/,
  'visitors can edit': /a visitor can't edit the pickup times/,
  'the photos are gone': /a visitor sees the photos/,
}

async function pretendPanel({ who, fault }) {
  if (/^\/(i\/web\/?|login)?$/.test(location.pathname)) return // home and login have no panel
  await new Promise((ready) => addEventListener('DOMContentLoaded', ready))
  if (fault === 'only people with an account see it' && who === 'someone without an account') return
  const days = ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday']
  const panel = document.body.appendChild(document.createElement('section'))
  panel.style = 'position: fixed; top: 0; right: 0; z-index: 99999; background: white'

  const draw = (week) => {
    if (fault === 'always prints the same times') week = { Saturday: ['08:00', '12:00'] }
    const written = (time) => {
      const [hour, minute] = time.split(':')
      return fault.includes('PM') ? `${hour % 12 || 12}:${minute} ${hour < 12 ? 'AM' : 'PM'}` : time
    }
    const closed = fault === 'days without times look open' ? '08:00 to 18:00' : 'closed'
    panel.innerHTML = `<h2>Pickup</h2>${days.map((day) => `<p>${day}: ${week[day]?.map(written).join(' to ') ?? closed}</p>`).join('')}`
    if (who === 'the baker' || fault === 'visitors can edit') {
      const button = panel.appendChild(document.createElement('button'))
      button.textContent = 'Edit pickup times'
      button.onclick = edit
    }
    if (fault === 'the photos are gone' && Object.keys(week).length) document.head.insertAdjacentHTML('beforeend', '<style>img { display: none !important }</style>')
  }
  const edit = () => {
    const field = (day, end) => `<label>${day} ${end} <input type="time"></label>`
    panel.innerHTML = `<form>${days.map((day) => `<p>${field(day, 'from')}${field(day, 'to')}</p>`).join('')}<button>Save</button></form>`
    panel.firstChild.onsubmit = async (event) => {
      event.preventDefault()
      const times = [...panel.querySelectorAll('input')].map((input) => input.value)
      draw(await window.pickupTimes(Object.fromEntries(days.map((day, i) => [day, times.slice(2 * i, 2 * i + 2)]).filter(([, [from]]) => from))))
    }
  }
  draw(await window.pickupTimes())
}

for (const [fault, complaint] of Object.entries(FAULTS)) {
  test(`the check itself, on a pretend panel with this fault: ${fault}`, async ({ browser, baseURL }) => {
    const people = ['the baker', 'a visitor', 'someone without an account']
    let [saved, first] = [{}]
    const newPage = async () => {
      const who = people.shift()
      const context = await browser.newContext({ baseURL })
      await context.exposeFunction('pickupTimes', (week) => {
        first ??= week
        if (week && fault !== 'lost after a reload') saved = week
        return week ?? (fault === 'visitors keep seeing the first times' && who !== 'the baker' ? (first ?? {}) : saved)
      })
      await context.addInitScript(pretendPanel, { who, fault })
      return context.newPage()
    }
    if (complaint) await expect(shopWindow(newPage)).rejects.toThrow(complaint)
    else await shopWindow(newPage)
  })
}
