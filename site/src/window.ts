import { lerp, type Who } from './story'
import { MARKS } from './room'
const raw = import.meta.glob('./pages/*', { query: '?raw', import: 'default' }) as Record<string, () => Promise<string>>
const FILES: Record<Who | 'everyone', string> = { mira: 'teacher-1', iona: 'parent-1', cai: 'parent-2', elia: 'pupil-3', everyone: 'teacher-2' }
export type Shown = { kind: 'page'; who: Who | 'everyone'; when: 'before' | 'after' } | { kind: 'pair'; who: Who } | { kind: 'picture'; file: string; alt: string; wish: number[][]; near: Near }
/** The part of the page that one sees when the window stands large, so that its letters can be read. Close to the wish. */
export type Near = { x: number; y: number; phone: [number, number]; across: number }
const NEAR: Record<Who | 'everyone', Near> = { mira: { x: 44, y: 122, phone: [296, 300], across: 1190 }, iona: { x: 44, y: 122, phone: [296, 340], across: 1190 }, cai: { x: 44, y: 122, phone: [296, 210], across: 1190 }, elia: { x: 44, y: 122, phone: [296, 150], across: 1190 }, everyone: { x: 44, y: 110, phone: [296, 130], across: 1190 } }

/** The page that a stored run kept, in a shadow root with its own style sheet: real text, and nothing in it runs. */
export class AppWindow {
  #now = ''; #kept = new Map<string, HTMLElement>(); #marks = document.createElement('div'); #inner = document.createElement('div'); #wish: number[][] = []; #pair = false; #near: Near = NEAR.everyone
  constructor(private readonly at: HTMLElement) { this.#marks.className = 'marks'; this.#inner.className = 'inner'; at.append(this.#inner) }
  show(what: Shown): void {
    const key = what.kind === 'page' ? `${what.who}-${what.when}` : what.kind === 'pair' ? `${what.who}-pair` : what.file
    if (key === this.#now) return
    this.#now = key; this.#pair = what.kind === 'pair'; this.#wish = what.kind === 'page' ? MARKS[key]?.wish ?? [] : what.kind === 'pair' ? [] : what.wish; this.#near = what.kind === 'picture' ? what.near : NEAR[what.who]
    let e = this.#kept.get(key)
    if (!e) { e = what.kind === 'page' ? page(what.who, what.when) : what.kind === 'pair' ? pair(what.who) : picture(what.file, what.alt); this.#kept.set(key, e) }
    this.#marks.replaceChildren(...this.#wish.map(([x, y, w, h], i) => { const d = document.createElement('i'); d.style.cssText = `left:${x! - 10}px;top:${y! - 8}px;width:${w! + 20}px;height:${Math.min(h! + 16, 2000)}px;animation-delay:${i * 90}ms`; return d }))
    this.#inner.replaceChildren(e, this.#marks)
  }
  /** `fore` 0: the whole page. 1: large, with the part that the wish has changed. */
  fit(width: number, fore: number): void {
    if (this.#pair) { this.#inner.style.transform = `scale(${width / (width > 560 ? PAIR : 960)})`; return }
    const n = this.#near, large = width > 560, whole = width / 1280, close = Math.max(whole, Math.min(1, width / (large ? n.across : 640))), k = lerp(whole, close, fore), x = lerp(0, large ? n.x : n.phone[0], fore), y = lerp(0, large ? n.y : n.phone[1], fore)
    this.#inner.style.transform = `scale(${k}) translate(${-x}px, ${-y}px)`
  }
}
/** How wide the two pages are together, each cut to the part with the wish. */
const PAIR = 2 * 990
/** The old page beside the new one, as the owner is shown them. */
function pair(who: Who): HTMLElement {
  const e = document.createElement('div'); e.className = 'pair'
  for (const when of ['before', 'after'] as const) { const side = document.createElement('div'), name = document.createElement('b'), cut = document.createElement('div'); name.textContent = when === 'before' ? 'Before the update' : 'After the update'; cut.append(page(who, when)); side.append(name, cut); e.append(side) }
  return e
}
function picture(file: string, alt: string): HTMLElement { const i = new Image(1280, 800); i.src = `/${file}.webp`; i.alt = alt; i.className = 'shot'; return i }
function page(who: Who | 'everyone', when: 'before' | 'after'): HTMLElement {
  const name = `./pages/${FILES[who]}-${when}`, html = raw[`${name}.html`], css = raw[`${name}.css`]
  if (!html || !css) throw new Error(`${name} is not stored`)
  const host = document.createElement('div'), root = host.attachShadow({ mode: 'open' }), sheet = new CSSStyleSheet(); host.className = 'kept'
  void Promise.all([html(), css()]).then(([text, style]) => {
    // The sheet was written for a whole browser window. Here the window is 1280 by 800, whatever the visitor's is.
    sheet.replaceSync(style.replaceAll(':root', ':host').replaceAll(/\bbody\b/g, '.body').replaceAll('100vw', '1280px').replaceAll('100vh', '800px').replaceAll('3.5vw', '44.8px').replaceAll(/@media \(max-width[^{]*\{(?:[^{}]*\{[^{}]*\})*[^{}]*\}/g, ''))
    root.adoptedStyleSheets = [sheet]
    const parsed = new DOMParser().parseFromString(text, 'text/html'), body = document.createElement('div')
    body.className = 'body'; body.inert = true; body.append(...parsed.body.childNodes); root.append(body)
  })
  return host
}
