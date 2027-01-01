import { OKAY_IS_IN } from './phases'
/** The button and the popup of the app, with the words and the look of the real one (apps/control). Whoever changes them there changes them here. */
export type Widget = 'shut' | 'write' | 'point' | 'note' | 'okay' | 'building' | 'building-shut' | 'ready' | 'ready-shut' | 'trying' | 'removed'
const icon = (d: string): string => `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="${d}"/></svg>`
const WAND = icon('M4 20l1-4L16.5 4.5a2.1 2.1 0 0 1 3 3L8 19zM14 7l3 3'), PIN = icon('M5 3l14 8-6 2-3 6z'), X = icon('M5 5l14 14M19 5L5 19')
const press = (go: string, words: string, kind = ''): string => `<button type="button" class="b ${kind}" data-go="${go}">${words}</button>`
const panel = (title: string, body: string, kind = ''): string => `<section class="panel ${kind}" role="group" aria-labelledby="popup"><h2 id="popup" tabindex="-1">${title}</h2>${kind ? '' : `<button type="button" class="x" data-go="shut" aria-label="Close">${X}</button>`}${body}</section>`
const tab = (words: string, sign = WAND, kind = ''): string => `<button type="button" class="tab ${kind}" data-go="open">${sign}<span>${words}</span></button>`
const field = '<p class="field-of"><span id="typed"></span><i aria-hidden="true"></i></p>'
const STEPS = [...(OKAY_IS_IN ? ['Checking your wish'] : []), 'Building', 'Ready: try it'], DONE: Record<string, string> = { 'Checking your wish': 'We checked what your wish is for' }
const steps = (now: string): string => { const at = STEPS.indexOf(now); return `<ol class="steps">${STEPS.map((x, i) => `<li class="${i < at ? '' : i === at ? 'now' : 'later'}">${i < at ? '<i aria-hidden="true">✓</i>' : i === at && i < STEPS.length - 1 ? '<span class="ring" aria-hidden="true"></span>' : '<i aria-hidden="true"></i>'}${i < at ? DONE[x] ?? x : x}</li>`).join('')}</ol>` }
/** `place` is the name that somebody has pointed at. `quote` is the wish. Both are our own words, never a visitor's. */
export function widget(state: Widget, quote: string, place: string): string {
  switch (state) {
    case 'shut': return tab('Make a wish')
    case 'building-shut': return tab('Building', '<span class="ring" aria-hidden="true"></span>', 'calm')
    case 'ready-shut': return tab('Ready: try it')
    case 'write': return panel('What should be different?', `${field}<div class="row">${press('send', 'Send', 'main')}${press('point', `${PIN}Show us the place`)}</div><p class="quiet">Only your own app changes, and you try it first.</p><p class="quiet names">An AI service on the internet gets your words, exactly as you type them, and builds the change. <b>So no names, and nothing private.</b></p>`)
    case 'point': return `<div class="hint"><b>Click something underlined.</b>${press('open', 'Stop')}</div>`
    case 'note': return panel('What should be different here?', `<p class="place">${place}</p>${field}<div class="row">${press('send', 'Send', 'main')}${press('point', 'Another place')}</div>`)
    case 'okay': case 'building': case 'ready': return panel('We are on it', `<p class="quote">${quote}</p>${steps({ okay: 'Checking your wish', building: 'Building', ready: 'Ready: try it' }[state])}`)
    case 'trying': return panel('You are trying it', `<p class="quiet">New on the first page: “Missed deadlines”.</p><p class="quiet">No: it goes away for you, with what you saved while you tried it.</p><p class="quiet">Keep it: from then on it can save and send in your name. You can go back to the normal app at any time.</p><div class="row apart">${press('no', 'No')}${press('keep', 'Keep it', 'main')}</div>`, 'strip')
    case 'removed': return panel('It is gone', `<p>Your app is as it was before.</p>${press('again', 'Make another wish')}`, 'strip')
  }
}
