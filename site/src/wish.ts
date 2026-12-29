import { layers, type TreeOptions } from './one-tree'
import { FROM, MADE, NAME, NOTHING_LEFT, OKAY_IS_IN, SENTENCE, SHARED, SHARED_FROM, SHARED_MADE, STEPS, type Step } from './phases'
import { widget, type Widget } from './widget'
import { Page, type Name } from './page'
import { Follow } from './follow'
import { find, s, say, set } from './dom'

/* The first screen: one wish, from the button in the app to a branch of its own. */
const el = <T extends Element>(id: string, kind: { new (): T }): T => find(`#${id}`, kind)
const screen = el('wish', HTMLElement), glass = el('page', HTMLElement), popup = el('popups', HTMLElement), whose = el('app-now', HTMLElement), svg = el('tree', SVGSVGElement), list = el('phases', HTMLOListElement), says = el('says', HTMLElement), next = el('go', HTMLButtonElement), made = el('made-says', HTMLElement), from = el('made-from', HTMLElement)
const calm = matchMedia('(prefers-reduced-motion: reduce)'), at = (id: Step['id']): number => STEPS.findIndex((x) => x.id === id), TRY = at('try'), KEEP = at('keep')

/** While somebody writes, the twig comes out a little. It goes on when the wish is sent. */
const WRITTEN = 0.42
let step = 0, sent = false, said: 'no' | null = null, open = false, away = false, place = '', typed = 0, shown: Widget | null = null, timers: number[] = []
const now = (): Step => STEPS[step]!

/* The tree. A layer is set only when it has changed, and the crown changes only with an update. */
const parts = [s('g'), s('g'), s('g'), s('g')], had = ['', '', '', '']; svg.append(...parts)
let size = 1, left = 0
const grow = new Follow(0, draw, calm, 16)
function draw(): void {
  const p = grow.value, options: TreeOptions = { size, left, now: now().p, shared: SHARED, okay: OKAY_IS_IN, name: NAME }
  layers(p, options).forEach((text, i) => { if (had[i] !== text) { had[i] = text; parts[i]!.innerHTML = text } })
}

/* The app's window. */
const pages = new Map<Name, Page>(), MARKS = { normal: [], before: [{ where: 'nav a[href="/missed-deadlines"], section h2', how: 'wish' }], after: [{ where: 'nav a[href="/missed-deadlines"], section h2', how: 'wish' }, { where: 'nav a[href="/upcoming"]', how: 'update' }] } as const
function show(name: Name): Page {
  let page = pages.get(name)
  if (!page) { page = new Page(name, [...MARKS[name]]); pages.set(name, page); glass.append(page.host) }
  for (const [n, x] of pages) x.host.classList.toggle('here', n === name)
  return page
}
const pageNow = (): Name => step < TRY ? 'normal' : now().id === 'update' ? 'after' : 'before'
const widgetNow = (): Widget => said === 'no' ? 'removed' : step === 0 && !sent ? (shown === 'point' || shown === 'note' ? shown : open ? 'write' : 'shut') : step < TRY ? (step === at('build') && grow.target - grow.value < 0.12 ? (away ? 'ready-shut' : 'ready') : away ? 'building-shut' : OKAY_IS_IN && step < at('test') ? 'okay' : 'building') : step === TRY ? 'trying' : 'shut'
function paint(): void {
  const w = widgetNow(), inside = popup.contains(document.activeElement)
  if (w !== shown || !popup.firstChild) { const stood = !!popup.querySelector('.panel:not(.strip)'); shown = w; popup.innerHTML = widget(w, SENTENCE, place); if (stood) popup.querySelector('.panel')?.classList.add('stands'); if (inside) (popup.querySelector<HTMLElement>('#popup') ?? popup.querySelector('button'))?.focus({ preventScroll: true }) }
  const field = popup.querySelector('#typed'); if (field) say(field, SENTENCE.slice(0, Math.ceil(SENTENCE.length * typed)))
  const page = show(pageNow()); if (w !== 'point' && w !== 'note') page.still()
  aim()
  say(whose, step === TRY ? 'Trying a change' : step > TRY ? 'Your app' : 'The normal app')
  const words = said === 'no' ? NOTHING_LEFT : now().says; say(says, words)
  const shared = now().id === 'others' && said !== 'no'; say(made, shared ? SHARED_MADE : MADE); say(from, shared ? SHARED_FROM : FROM)
  say(next, said === 'no' || step === STEPS.length - 1 ? 'Start again' : 'Next')
  for (const [i, b] of [...list.querySelectorAll('button')].entries()) { if (i === step) b.setAttribute('aria-current', 'step'); else b.removeAttribute('aria-current'); b.parentElement!.classList.toggle('was', i < step) }
}

/** One sees the answer to the sentence, and not only its heading: the page is scrolled until the first pupil's name is in sight, above the strip. */
function aim(): void { const name = pageNow(); if (name !== 'normal') pages.get(name)?.aim(popup.querySelector('.strip'), name === 'after') }

const later = (ms: number, f: () => void): void => { timers.push(window.setTimeout(f, ms)) }
const stop = (): void => { for (const t of timers) clearTimeout(t); timers = [] }
function go(to: number, atOnce = false): void {
  stop(); step = to; said = null; sent = true; open = true; typed = 1; grow.to(now().p, atOnce); draw(); paint()
}
/** After "Send" everything up to the trial goes on by itself. With less movement each step waits for "Next". */
function send(): void {
  away = false
  if (calm.matches) { go(1); return }
  stop(); sent = true; typed = 1; grow.to(1); paint()
  later(900, () => work(1))
}
function work(i: number): void {
  go(i); if (i === TRY) return
  if (now().id === 'build') later(2000, paint)
  later(now().id === 'build' ? 2900 : 2600, () => work(i + 1))
}
/** Writes the sentence. The twig comes out as far as it is written. */
function begin(atOnce: boolean): void {
  stop(); step = 0; sent = false; said = null; place = ''; shown = null; typed = 0; open = atOnce || calm.matches
  if (calm.matches) { typed = 1; grow.to(WRITTEN, true); draw(); paint(); return }
  grow.to(0, true); draw(); paint(); later(atOnce ? 250 : 1100, () => { open = true; paint(); write() })
}
function write(): void {
  if (typed >= 1) return
  typed = Math.min(1, typed + 1 / SENTENCE.length); grow.to(WRITTEN * typed); paint(); later(48, write)
}
function no(): void { stop(); step = 0; sent = false; said = 'no'; shown = null; grow.to(0); paint() }

const DO: Record<string, () => void> = {
  shut: () => { if (step > 0 || sent) { away = true; paint() } else { stop(); typed = 1; open = false; shown = null; grow.to(WRITTEN); paint() } if (!popup.contains(document.activeElement)) popup.querySelector('button')?.focus({ preventScroll: true }) },
  open: () => { if (step > 0 && step < TRY) { away = false; paint() } else if (step > 0) begin(true); else { stop(); open = true; typed = 1; shown = 'write'; popup.replaceChildren(); grow.to(WRITTEN); paint() } },
  point: () => { stop(); typed = 1; grow.to(WRITTEN); shown = 'point'; popup.innerHTML = widget('point', SENTENCE, ''); show('normal').point((name) => { place = `“${name}” on the page “Home”`; shown = 'note'; popup.innerHTML = widget('note', SENTENCE, place); paint(); popup.querySelector<HTMLElement>('#popup')?.focus({ preventScroll: true }) }) },
  send, keep: () => go(KEEP), no, again: () => begin(true),
}
popup.addEventListener('click', (e) => { const b = e.target instanceof Element ? e.target.closest<HTMLElement>('[data-go]') : null; if (b) DO[b.dataset.go!]?.() })
next.addEventListener('click', () => { if (said === 'no' || step === STEPS.length - 1) begin(true); else if (step === 0) send(); else go(step + 1) })

let n = 0
for (const [i, x] of STEPS.entries()) {
  const li = document.createElement('li'), b = document.createElement('button'), mark = document.createElement('i'), name = document.createElement('span')
  b.type = 'button'; mark.textContent = x.phase ? String(++n) : ''; name.textContent = x.name; li.className = x.phase ? '' : x.id === 'others' && SHARED === 'next' ? 'after next' : 'after'; b.append(mark, name); li.append(b); list.append(li)
  b.addEventListener('click', () => { if (i === 0) begin(true); else go(i) })
}
list.classList.toggle('eight', STEPS.length > 7)
new ResizeObserver(() => { const z = getComputedStyle(svg), pad = parseFloat(z.paddingLeft) + parseFloat(z.paddingRight), q = svg.getBoundingClientRect(), wide = q.width - pad, r = { k: Math.min(wide / 800, q.height / 680) }; if (!(r.k > 0)) return; left = Math.min(110, Math.max(0, wide / r.k - 800)); size = Math.min(2, Math.max(1, (wide > 420 ? 17 : 14) / (20 * r.k))); set(svg, { 'data-size': size.toFixed(2) }); draw() }).observe(svg)
new ResizeObserver(() => { const r = glass.getBoundingClientRect(), k = r.width <= 560 ? 0.78 : r.height < 350 ? 0.72 : 0.77; glass.style.setProperty('--k', String(k)); glass.style.setProperty('--w', `${r.width / k}px`); glass.style.setProperty('--h', `${r.height / k}px`); aim() }).observe(glass)
new IntersectionObserver(([e]) => document.body.classList.toggle('further', !e?.isIntersecting), { threshold: 0.5 }).observe(screen)
// The tests and the film go to a step with this. The address can hold one, too: #step=try
addEventListener('wish', (e) => { const i = STEPS.findIndex((x) => x.id === (e as CustomEvent).detail); if (i >= 0) go(i, true) })
const asked = STEPS.findIndex((x) => x.id === new URLSearchParams(location.hash.slice(1)).get('step'))
if (asked > 0) go(asked, true); else begin(false)
