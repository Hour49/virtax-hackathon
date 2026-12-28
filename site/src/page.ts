/** A page of the school app, real text in a shadow root of its own. Nothing in it runs. The app's own rules for narrow windows follow our small window, not the visitor's browser. */
const raw = import.meta.glob('./pages/teacher-1-*', { query: '?raw', import: 'default' }) as Record<string, () => Promise<string>>
export type Name = 'normal' | 'before' | 'after'
export type Mark = { where: string; how: 'wish' | 'update' }
const OURS = `.around{container-type:size;height:100%;overflow:hidden}@container (max-width:700px){.top{display:none}}.body{transition:transform .35s cubic-bezier(.23,1,.32,1)}@media (prefers-reduced-motion:reduce){.body{transition:none}}.wish,.update{border-radius:6px;outline:4px solid #f2b134;outline-offset:3px}.update{outline-color:#6fb1f7}.known{text-decoration:underline 2px #0b57c2;text-underline-offset:4px;cursor:pointer}.known:hover{text-decoration-thickness:4px}.meant{outline:3px solid #0b57c2;outline-offset:4px;border-radius:8px}`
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
  /** Scrolls down until the first name in the table is in sight. `over` is the popup that lies on the window. It is measured together with the page: while that was fetched, the fonts may have moved the window. `news` keeps what the update has brought in sight, too: if there isn't room for both, the page stays where it is. */
  aim(over: Element | null, news: boolean): void {
    void this.ready.then(() => {
      const row = this.#body.querySelector('tbody th'), h1 = this.#body.querySelector('h1'), head = this.#body.querySelector('section h2'), menu = this.#body.querySelector(news ? 'nav .update' : 'nav .wish'); if (!row || !h1 || !head || !menu) return
      const all = this.host.getBoundingClientRect(), strip = over?.isConnected ? over.getBoundingClientRect() : null, k = all.width / this.host.offsetWidth, from = this.#body.getBoundingClientRect().top, line = (e: Element): DOMRect => { const r = document.createRange(); r.selectNodeContents(e); return r.getBoundingClientRect() }, y = (n: number): number => (n - from) / k
      if (!(k > 0)) return
      const free = strip && strip.left < line(head).right + 8 ? strip.top - all.top : all.height, beside = menu.getBoundingClientRect().right < h1.getBoundingClientRect().left, most = beside || news ? y(menu.getBoundingClientRect().top) - 10 : Infinity
      let to = Math.max(0, y(line(row).bottom) + 12 - free / k); const top = y(h1.getBoundingClientRect().top) - 8, end = y(h1.getBoundingClientRect().bottom) + 4
      if (to > top && to < end && end <= most) to = end
      // The app's own header is there whole, or not at all.
      const bar = this.#body.querySelector<HTMLElement>('.top')?.offsetHeight ?? 0; if (to > 0 && to < bar && bar <= most) to = bar
      this.#body.style.transform = `translateY(${-(to > most ? 0 : to)}px)`
    })
  }
  /** The names in the menu can be clicked, and `meant` hears which one it was. */
  point(meant: (name: string) => void): void {
    this.#body.inert = false
    for (const e of this.#body.querySelectorAll<HTMLAnchorElement>('nav a')) { e.classList.remove('meant'); e.classList.add('known'); e.onclick = (c) => { c.preventDefault(); this.still(); e.classList.add('meant'); meant(e.textContent ?? '') } }
  }
  still(): void { this.#body.inert = true; for (const e of this.#body.querySelectorAll<HTMLAnchorElement>('nav a')) { e.classList.remove('known', 'meant'); e.onclick = null } }
}
