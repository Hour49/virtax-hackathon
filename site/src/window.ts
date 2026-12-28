import type { Who } from './story'
const raw = import.meta.glob('./pages/*', { query: '?raw', import: 'default', eager: true }) as Record<string, string>
const FILES: Record<Who | 'everyone', string> = { mira: 'teacher-1', iona: 'parent-1', cai: 'parent-2', elia: 'pupil-3', everyone: 'teacher-2' }
export type Shown = { kind: 'page'; who: Who | 'everyone'; when: 'before' | 'after' } | { kind: 'picture'; file: string; alt: string }

/** The page that a stored run kept, in a shadow root with its own style sheet: real text, sharp at every size, and nothing in it runs. */
export class AppWindow {
  readonly at: HTMLElement
  #now = ''
  #kept = new Map<string, HTMLElement>()
  constructor(at: HTMLElement) { this.at = at }
  show(what: Shown): void {
    const key = what.kind === 'page' ? `${what.who}-${what.when}` : what.file
    if (key === this.#now) return
    this.#now = key
    let e = this.#kept.get(key)
    if (!e) { e = what.kind === 'page' ? page(what.who, what.when) : picture(what.file, what.alt); this.#kept.set(key, e) }
    this.at.replaceChildren(e)
  }
}
function picture(file: string, alt: string): HTMLElement {
  const i = new Image(1280, 800); i.src = `/${file}.webp`; i.alt = alt; i.className = 'shot'; return i
}
function page(who: Who | 'everyone', when: 'before' | 'after'): HTMLElement {
  const name = `./pages/${FILES[who]}-${when}`, html = raw[`${name}.html`], css = raw[`${name}.css`]
  if (html === undefined || css === undefined) throw new Error(`${name} is not stored`)
  const host = document.createElement('div'); host.className = 'kept'
  const root = host.attachShadow({ mode: 'open' }), sheet = new CSSStyleSheet()
  // The sheet was written for a whole browser window. Here the window is 1280 by 800, whatever the visitor's is.
  sheet.replaceSync(css.replaceAll(':root', ':host').replaceAll(/\bbody\b/g, '.body').replaceAll('100vw', '1280px').replaceAll('100vh', '800px').replaceAll('3.5vw', '44.8px').replaceAll(/@media \(max-width[^{]*\{(?:[^{}]*\{[^{}]*\})*[^{}]*\}/g, ''))
  root.adoptedStyleSheets = [sheet]
  const parsed = new DOMParser().parseFromString(html, 'text/html'), body = document.createElement('div')
  body.className = 'body'; body.inert = true; body.append(...parsed.body.childNodes); root.append(body)
  return host
}
