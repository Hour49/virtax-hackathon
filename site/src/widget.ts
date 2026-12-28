/** The button and the popup of the app, with the words and the look of vx-widget's (apps/control). Whoever changes them there changes them here. */
export type Widget = 'shut' | 'write' | 'point' | 'note' | 'building' | 'ready' | 'trying' | 'removed'
const icon = (d: string): string => `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="${d}"/></svg>`
const WAND = icon('M4 20 15 9m2-6v3m-1.5-1.5h3M20 9v3m-1.5-1.5h3M12 4v2m-1-1h2M14 8l2 2'), PIN = icon('M12 21s6.5-6 6.5-11a6.5 6.5 0 0 0-13 0c0 5 6.5 11 6.5 11zM12 12.2a2.2 2.2 0 1 0 0-4.4 2.2 2.2 0 0 0 0 4.4z')
const press = (go: string, words: string, kind = ''): string => `<button type="button" class="b ${kind}" data-go="${go}">${words}</button>`
const panel = (title: string, body: string, kind = ''): string => `<section class="panel ${kind}" role="group" aria-labelledby="popup"><h2 id="popup" tabindex="-1">${title}</h2>${body}</section>`
const field = '<p class="field-of"><span id="typed"></span><i aria-hidden="true"></i></p>'
const steps = (ready: boolean): string => `<ol class="steps"><li class="${ready ? '' : 'now'}">${ready ? '<i aria-hidden="true">✓</i>' : '<span class="ring" aria-hidden="true"></span>'}Building</li><li class="${ready ? 'now' : 'later'}"><i aria-hidden="true"></i>Ready: try it</li></ol>`
/** `place` is the name that somebody has pointed at. `quote` is the wish. Both are our own words, never a visitor's. */
export function widget(state: Widget, quote: string, place: string): string {
  switch (state) {
    case 'shut': return `<button type="button" class="tab" data-go="open">${WAND}<span>Make a wish</span></button>`
    case 'write': return panel('What should be different?', `${field}<div class="row">${press('send', 'Send', 'main')}${press('point', `${PIN}Show us the place`)}</div><p class="quiet">An AI reads your words and builds it. Only your own app changes. You try it first, and you can always go back.</p>`)
    case 'point': return `<div class="hint"><b>Click what you mean</b>${press('open', 'Stop')}</div>`
    case 'note': return panel('What should be different here?', `<p class="place">${place}</p>${field}<div class="row">${press('send', 'Send', 'main')}${press('point', 'Another place')}</div>`)
    case 'building': case 'ready': return panel('We are on it', `<p class="quote">${quote}</p>${steps(state === 'ready')}`)
    case 'trying': return panel('You are trying it', `<p class="quiet">If you keep it: from then on it can save and send in your name.</p><div class="row apart">${press('no', 'No')}${press('keep', 'Keep it', 'main')}</div>`, 'strip')
    case 'removed': return panel('It is gone', `<p>Your app is as it was before.</p>${press('again', 'Make another wish')}`, 'strip')
  }
}
