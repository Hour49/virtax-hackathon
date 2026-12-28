import { boxOf, oneDiagram } from './one-diagram'
import { OKAY_IS_IN, UPDATE, WISH, type Part } from './phases'
import { Follow } from './follow'
import { find, say, set } from './dom'

/* How it works: one picture, and one phase at a time. */
const REPO = 'https://github.com/Hour49/virtax-hackathon/blob/main/'
const el = <T extends Element>(id: string, kind: { new (): T }): T => find(`#${id}`, kind)
const svg = el('diagram', SVGSVGElement), list = el('parts', HTMLOListElement), title = el('part-name', HTMLElement), text = el('part-says', HTMLElement), code = el('part-code', HTMLAnchorElement), next = el('part-next', HTMLButtonElement)
const calm = matchMedia('(prefers-reduced-motion: reduce)'), OF: Record<'wish' | 'update', Part[]> = { wish: WISH, update: UPDATE }
let state: 'wish' | 'update' = 'wish', i = 0, about: 'what' | 'why' | 'fails' = 'what', narrow = false
const p = new Follow(1, draw, calm, 9)
function draw(): void { svg.innerHTML = oneDiagram(state, p.value, { narrow, okay: OKAY_IS_IN }) }
/** Where a phase is done, in the drawing. "Checking your wish" stands between two others, at 1.5. */
const place = (n: number): number => OKAY_IS_IN && state === 'wish' ? [1, 1.5, 2, 3, 4, 5][n]! : n + 1
function tell(): void {
  const all = OF[state], part = all[i]!; say(title, `${i + 1}. ${part.name}`); say(text, part[about]); code.href = REPO + part.code
  say(next, i < all.length - 1 ? `Next: ${all[i + 1]!.name}` : state === 'wish' ? 'Then: an update' : 'Back to a wish')
  for (const [n, b] of [...list.querySelectorAll('button')].entries()) if (n === i) b.setAttribute('aria-current', 'step'); else b.removeAttribute('aria-current')
}
function go(to: number): void {
  // The way of a phase is drawn from its beginning, also when somebody comes back to it.
  i = to; p.to(to ? place(to - 1) + 0.02 : 0.4, true); p.to(place(to)); about = 'what'; radio('about', 'what'); tell()
}
function switchTo(to: 'wish' | 'update'): void {
  state = to; radio('state', to)
  list.replaceChildren(...OF[to].map((part, n) => { const li = document.createElement('li'), b = document.createElement('button'), mark = document.createElement('i'), name = document.createElement('span'); b.type = 'button'; mark.textContent = String(n + 1); name.textContent = part.name; b.append(mark, name); b.addEventListener('click', () => go(n)); li.append(b); return li }))
  go(0)
}
const radio = (name: string, value: string): void => { const r = document.querySelector<HTMLInputElement>(`#how input[name=${name}][value=${value}]`); if (r) r.checked = true }
for (const r of document.querySelectorAll<HTMLInputElement>('#how input[name=state]')) r.addEventListener('change', () => switchTo(r.value === 'update' ? 'update' : 'wish'))
for (const r of document.querySelectorAll<HTMLInputElement>('#how input[name=about]')) r.addEventListener('change', () => { about = r.value === 'why' ? 'why' : r.value === 'fails' ? 'fails' : 'what'; tell() })
next.addEventListener('click', () => { if (i < OF[state].length - 1) go(i + 1); else switchTo(state === 'wish' ? 'update' : 'wish') })
new ResizeObserver(() => { const small = svg.parentElement!.getBoundingClientRect().width < 620; if (small !== narrow || !svg.hasAttribute('viewBox')) { narrow = small; set(svg, { viewBox: `0 0 ${boxOf(small).join(' ')}` }) } draw() }).observe(svg.parentElement!)
find('#see-update', HTMLAnchorElement).addEventListener('click', () => switchTo('update'))
// A place in the picture, for the tests: "update 3"
addEventListener('how', (e) => { const [which, n] = String((e as CustomEvent).detail).split(' '); switchTo(which === 'update' ? 'update' : 'wish'); go(Math.min(OF[state].length, Math.max(1, Number(n))) - 1); p.to(p.target, true) })
switchTo('wish')
