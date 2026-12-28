/** A page of the school app, real text in a shadow root of its own. Nothing in it runs. The app's own rules for narrow windows follow our small window, not the visitor's browser. */
const raw = import.meta.glob('./pages/teacher-1-*', { query: '?raw', import: 'default' }) as Record<string, () => Promise<string>>
export type Name = 'normal' | 'before' | 'after'
export type Mark = { where: string; how: 'wish' | 'update' }
const OURS = `.around{container-type:size;height:100%;overflow:hidden}@container (max-width:700px){.top{display:none}}.wish,.update{border-radius:6px;outline:4px solid #f2b134;outline-offset:3px}.update{outline-color:#6fb1f7}.known{outline:2px dashed #0b57c2;outline-offset:2px;border-radius:4px;cursor:pointer}.known:hover{outline-style:solid}.meant{outline:3px solid #0b57c2;outline-offset:4px;border-radius:8px}`
export class Page {
  readonly host = document.createElement('div')
  readonly #body = document.createElement('div')
  readonly ready: Promise<void>
  constructor(name: Name, marks: Mark[]) {
    const root = this.host.attachShadow({ mode: 'open' }), around = document.createElement('div'), sheet = new CSSStyleSheet(), html = raw[`./pages/teacher-1-${name}.html`], css = raw[`./pages/teacher-1-${name}.css`]
    if (!html || !css) throw new Error(`the page ${name} is not stored`)
    this.host.className = 'real'; around.className = 'around'; this.#body.className = 'body'; this.#body.inert = true; around.append(this.#body); root.append(around)
    this.ready = Promise.all([html(), css()]).then(([text, style]) => {
      sheet.replaceSync(style.replaceAll(':root', ':host').replaceAll(/\bbody\b/g, '.body').replaceAll(/([\d.]+)vw\b/g, '$1cqw').replaceAll(/([\d.]+)vh\b/g, '$1cqh').replaceAll(/@media \(max-width/g, '@container (max-width') + OURS)
      root.adoptedStyleSheets = [sheet]; this.#body.append(...new DOMParser().parseFromString(text, 'text/html').body.childNodes)
      for (const { where, how } of marks) for (const e of this.#body.querySelectorAll(where)) e.classList.add(how)
    })
  }
  /** The names in the menu can be clicked, and `meant` hears which one it was. */
  point(meant: (name: string) => void): void {
    this.#body.inert = false
    for (const e of this.#body.querySelectorAll<HTMLAnchorElement>('nav a')) { e.classList.remove('meant'); e.classList.add('known'); e.onclick = (c) => { c.preventDefault(); this.still(); e.classList.add('meant'); meant(e.textContent ?? '') } }
  }
  still(): void { this.#body.inert = true; for (const e of this.#body.querySelectorAll<HTMLAnchorElement>('nav a')) { e.classList.remove('known', 'meant'); e.onclick = null } }
}
