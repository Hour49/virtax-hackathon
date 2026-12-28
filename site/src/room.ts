import { NAMES, alive, clamp, ease, lerp, machinesOf, update, type Alive, type Machine, type Moment, type Side, type Whose } from './story'
import { ORDER, type Layout, type Place, type Rect } from './layout'
import { s, say, set } from './dom'
import { FAILED, QUIET, WHOSE } from './colours'
import { isPerson, type Roots } from './roots'
import marksRaw from './marks.json'

type Mark = { wish: number[][]; differs: { says: string; at: number[] }[] }
export const MARKS = marksRaw as Record<string, Mark>
const FAR = 'M0 0'
const drum = (r: number): string => `M${-r} ${-r * 0.68}A${r} ${r * 0.34} 0 0 1 ${r} ${-r * 0.68}V${r * 0.68}A${r} ${r * 0.34} 0 0 1 ${-r} ${r * 0.68}Z`
const rim = (r: number): string => `M${-r} ${-r * 0.68}A${r} ${r * 0.34} 0 0 0 ${r} ${-r * 0.68}`
type Tile = { g: SVGGElement; back: SVGRectElement; page: SVGImageElement; mark: SVGPathElement; sign: SVGPathElement; frame: SVGRectElement; name: SVGTextElement; state: SVGTextElement }
type Drum = { g: SVGGElement; body: SVGPathElement; lid: SVGPathElement; name: SVGTextElement }
const SAYS: Record<Side, string> = { old: 'old app', 'old+wish': 'old + wish', new: 'new app', 'new+wish': 'new + wish' }

/** The machines of one run, as things that one can point at. */
export class Room {
  readonly g = s('g'); readonly over = s('g')
  #tiles = new Map<string, Tile>(); #drums = new Map<string, Drum>(); #bed = new Map<string, SVGRectElement>(); #used = new Set<string>()
  #bedGroup = s('g'); #data = s('g'); #apps = s('g'); #snapshot = s('g', { fill: 'none', stroke: WHOSE.database, 'stroke-width': 2.5, 'stroke-dasharray': '5 5' }, s('path'), s('path'))
  #snapshotName = s('text', { class: 'name', 'text-anchor': 'middle' }, 'snapshot'); #bedName = s('text', { class: 'state' }); #test = s('text', { class: 'test' })
  constructor(private readonly told: (e: PointerEvent | null, words: string, whose: Whose | null) => void) { this.g.append(this.#bedGroup, this.#bedName, this.#data, this.#snapshot, this.#snapshotName, this.#test); this.over.append(this.#apps) }

  #point(g: SVGElement, words: () => string, whose: Whose): void {
    g.style.pointerEvents = 'auto'
    g.addEventListener('pointerenter', (e) => this.told(e, words(), whose)); g.addEventListener('pointermove', (e) => this.told(e, words(), whose)); g.addEventListener('pointerleave', () => this.told(null, '', null))
  }
  #tile(key: string, m: Machine, words: () => string): Tile {
    let t = this.#tiles.get(key)
    if (!t) {
      t = { g: s('g'), back: s('rect', { fill: '#faf9f5' }), page: s('image', { preserveAspectRatio: 'none' }), mark: s('path', { fill: 'none', 'stroke-width': 2.5, 'stroke-linejoin': 'round' }), sign: s('path', { fill: 'none', 'stroke-linecap': 'round', 'stroke-linejoin': 'round' }), frame: s('rect', { fill: 'none' }), name: s('text', { class: 'name', 'text-anchor': 'middle' }), state: s('text', { class: 'state', 'text-anchor': 'middle' }) }
      t.g.append(t.back, t.page, t.mark, t.sign, t.frame, t.name, t.state); this.#apps.append(t.g); this.#tiles.set(key, t); this.#point(t.g, words, m.whose)
    }
    this.#used.add(key); return t
  }
  #drum(key: string, m: Machine, words: () => string): Drum {
    let d = this.#drums.get(key)
    if (!d) { d = { g: s('g'), body: s('path', { fill: WHOSE.database }), lid: s('path', { fill: 'none', stroke: '#1e2140', 'stroke-width': 2.5 }), name: s('text', { class: 'name' }) }; d.g.append(d.body, d.lid, d.name); this.#data.append(d.g); this.#drums.set(key, d); this.#point(d.g, words, m.whose) }
    this.#used.add(key); return d
  }
  /** Where the trace of a removed machine lies: one place for each machine of the run, in the order in which they were made. */
  #place(l: Layout, n: number, of: number): Rect {
    const left = l.wide ? l.pad + l.textW + 28 : l.pad, rows = l.wide ? 2 : 4, cols = Math.ceil(Math.max(of, machinesOf.update.length) / rows), step = (l.W - l.pad - left) / cols, h = l.wide ? 9 : 6
    return { x: left + ((n - 1) % cols) * step, y: l.bed + (l.wide ? -6 : -8) + Math.floor((n - 1) / cols) * (h + 4), w: step * 0.74, h }
  }

  /** Draws the machines and says where the roots have to go. `from` is the window that a machine comes out of, and `out` how far it has. */
  draw(l: Layout, m: Moment, tests: number, seen: number, lit: Whose | null, from: { whose: Whose; at: Rect } | null, out: number, test: string): Roots {
    this.#used.clear()
    const run = m.beat.run, all = machinesOf[run], now = alive(m), roots: Roots = { live: new Map(), tests: [], store: null, snapshot: 0 }, dimLive = lerp(1, 0.42, tests), own = (a: Alive): number => a.in * (1 - a.out)
    const light = (w: Whose, dim: number): number => (lit === null ? dim : w === lit ? 1 : 0.25), moved = run === 'update' && m.op > update.places.switch
    for (const a of now.filter((x) => x.machine.world === 0)) {
      const q = a.machine, key = `${run}${q.n}`, here = own(a)
      if (q.what === 'database') { this.#store(l, key, q, l.store, l.drum * 1.25, here, light('database', lerp(1, 0.6, tests)), l.wide || tests < 0.5 ? 'live data' : '', run, l.wide); roots.store = { ...l.store }; continue }
      const who = q.whose === 'database' ? 'everyone' : q.whose, twins = now.filter((b) => b.machine.world === 0 && b.machine.whose === q.whose && b.machine.what === 'app'), newer = twins.length > 1 && twins.every((b) => b.machine.n <= q.n), slot = l.live(ORDER.indexOf(who))
      const release = run === 'wish' || q.from < update.places.switch - 1 || who === 'cai' ? 1 : 2, picture = run === 'wish' ? (who === 'everyone' ? 'everyone-before' : 'iona-wish') : `${who}-${release === 1 ? 'before' : 'after'}`
      const side = twins.length > 1 ? (newer ? l.liveW * 0.13 : -l.liveW * 0.13) : 0, k = ease(clamp((out - 0.06) / 0.94)), comes = from && from.whose === q.whose && a.out === 0 && (twins.length < 2 || newer) ? from.at : null
      let x = slot.x + side, y = slot.y + side * 0.5, w = l.liveW, show = seen
      if (comes) { x = lerp(comes.x + comes.w / 2, x, k); y = lerp(comes.y + comes.h * 0.55, y, k); w = lerp(comes.w * 0.62, w, k); show = clamp(out * 6) }
      this.#app(key, q, x, y, w, picture, here, show * light(q.whose, dimLive), who === 'everyone' ? 'normal app' : NAMES[who], tests > 0.5 || !l.wide ? '' : a.out > 0 ? 'being removed' : `release ${release}`, WHOSE[q.whose], a, l, all.length, [])
      if (!comes || out > 0.9) roots.live.set(who, { x: slot.x, y: slot.y, w: l.liveW, under: l.wide && tests < 0.5 ? 44 : 24, whose: q.whose, here: Math.max(here, roots.live.get(who)?.here ?? 0), dim: dimLive })
    }
    // The snapshot is there from the copy on until the update clears up.
    const taken = run === 'update' && m.op > update.places.copy + 0.3 && m.op < update.places.switch + 6 ? clamp((m.op - update.places.copy - 0.3) * 2) : 0; roots.snapshot = ease(taken)
    const [body, lid] = [...this.#snapshot.children]; set(body!, { d: drum(l.drum * 1.05) }); set(lid!, { d: rim(l.drum * 1.05) }); set(this.#snapshot, { transform: `translate(${l.snapshot.x} ${l.snapshot.y})`, opacity: taken * seen }); set(this.#snapshotName, { x: l.snapshot.x, y: l.snapshot.y + l.drum * 1.05 + 20, opacity: taken * seen * (l.wide ? 1 : 0) })
    const worlds = new Map<number, Alive[]>(); for (const a of now) if (a.machine.world > 0) worlds.set(a.machine.world, [...(worlds.get(a.machine.world) ?? []), a])
    const five = m.beat.who && run === 'update' ? update.people[m.beat.who].five.find(([a, b]) => m.op >= a! - 0.2 && m.op < b! + 5.9) : undefined, first = five ? all.find((x) => x.from === five[0])?.world ?? 0 : Math.min(...worlds.keys()), dim = lerp(0.35, 1, tests)
    for (const [id, inside] of worlds) {
      const n = clamp(!five && worlds.size === 1 ? 2 : id - first, 0, 4), x = l.test(n), apps = inside.filter((a) => a.machine.what !== 'database'), data = inside.find((a) => a.machine.what === 'database'), place = data ? { x, y: l.data } : null
      apps.forEach((a, i) => {
        const q = a.machine, plain = q.role === 'old' || q.role === 'new' || m.beat.id === 'red', off = apps.length > 1 ? (i ? 1 : -1) * l.testW * 0.2 : 0, w = l.testW * (apps.length > 1 ? 0.78 : 1), here = own(a), who = isPerson(q.whose) ? q.whose : null
        const wrong = a.in > 0.9 && ((m.beat.id === 'red' && q.what === 'app') || (q.role === 'new+wish' && ((m.beat.id === 'mira-1' && m.op > 88) || m.beat.id === 'cai')))
        const picture = q.what === 'workspace' ? 'files' : wrong ? 'wrong' : run === 'wish' ? (plain ? 'everyone-before' : 'iona-wish') : plain || !who ? `everyone-${q.role === 'new' ? 'after' : 'before'}` : `${who}-${q.role === 'new+wish' ? 'after' : 'before'}`
        const words = q.what === 'workspace' ? 'the app’s files' : run === 'wish' ? (plain ? 'without it' : 'with the wish') : q.role ? (five && n === 1 ? 'old, again' : SAYS[q.role]) : ''
        this.#app(`${run}${q.n}`, q, x + off, l.testY + off * 0.25, w, picture, here, seen * light(q.whose, dim), apps.length > 1 ? '' : l.wide || !words.includes(' + ') ? words : words.replace(' + ', '+'), '', wrong ? FAILED : plain ? '#9aa3c9' : WHOSE[q.whose], a, l, all.length, five && q.role?.startsWith('new') ? MARKS[picture]?.differs.map((d) => d.at) ?? [] : [])
        roots.tests.push({ x: x + off, y: l.testY + off * 0.25, w, whose: q.whose, plain, here, dim, n, wrong, data: place })
      })
      if (data && place) { const go = ease(data.in), start = taken > 0 && roots.snapshot > 0.9 && m.beat.focus === 'tests' ? l.snapshot : place; this.#store(l, `${run}${data.machine.n}`, data.machine, { x: lerp(start.x, x, go), y: l.data }, l.drum * 0.86, own(data), light(data.machine.whose, dim), '', run, false); if (data.out > 0) this.#sink(l, run, data, { x, y: l.data }, all.length) }
    }
    say(this.#test, test); set(this.#test, { x: l.wide ? l.test(0) - l.testW / 2 : l.pad, y: l.testY - l.testW * 0.31 - (l.wide ? 16 : 11), opacity: seen * ease(tests) })
    // What was removed stays as a trace.
    const gone = all.filter((q) => q.to !== null && q.to <= m.op)
    for (const q of gone) { const key = `${run}${q.n}`; let e = this.#bed.get(key); if (!e) { e = s('rect', { rx: 1.5 }); this.#bed.set(key, e); this.#bedGroup.append(e); this.#point(e, () => this.#words(q, all.length, run), q.whose) } const p = this.#place(l, q.n, all.length); this.#used.add(`bed${key}`); set(e, { x: p.x, y: p.y, width: p.w, height: p.h, fill: q.what === 'database' ? WHOSE.database : WHOSE[q.whose], opacity: seen * clamp((m.op - q.to!) / 0.8) * (lit === null || q.whose === lit ? 0.85 : 0.2) }) }
    say(this.#bedName, `${gone.length} removed`); set(this.#bedName, { x: l.wide ? l.pad : l.pad, y: l.bed + (l.wide ? 6 : -14), opacity: gone.length ? seen : 0 })
    for (const [k, t] of this.#tiles) if (!this.#used.has(k)) set(t.g, { opacity: 0, visibility: 'hidden' })
    for (const [k, d] of this.#drums) if (!this.#used.has(k)) set(d.g, { opacity: 0, visibility: 'hidden' })
    for (const [k, e] of this.#bed) if (!this.#used.has(`bed${k}`)) set(e, { opacity: 0 })
    return roots
  }
  #words(q: Machine, of: number, run: 'wish' | 'update'): string {
    const what = q.what === 'database' ? (q.world ? 'a copy of the data' : 'the live data') : q.what === 'workspace' ? 'a machine to read the app’s files' : q.role ? `the ${SAYS[q.role].replace('+ wish', 'app with the wish')}` : q.whose === 'everyone' ? 'the normal app' : 'the app with the wish'
    return `Machine ${q.n} of ${of}: ${what}${isPerson(q.whose) ? `, for ${NAMES[q.whose]}` : ''}. ${q.to === null ? 'Still there at the end.' : `Made at line ${q.from} of the ledger, removed at line ${q.to}.`}${run === 'wish' ? '' : ''}`
  }
  #sink(l: Layout, run: 'wish' | 'update', a: Alive, from: Place, of: number): void {
    const d = this.#drums.get(`${run}${a.machine.n}`); if (!d) return
    const p = this.#place(l, a.machine.n, of), k = ease(a.out); set(d.g, { transform: `translate(${lerp(from.x, p.x + p.w / 2, k).toFixed(1)} ${lerp(from.y, p.y + p.h / 2, k * k).toFixed(1)}) scale(${lerp(1, 0.12, k).toFixed(3)})`, opacity: 1 - k * 0.4 })
  }
  #store(l: Layout, key: string, q: Machine, at: Place, r: number, here: number, dim: number, name: string, run: 'wish' | 'update', beside: boolean): void {
    const d = this.#drum(key, q, () => this.#words(q, machinesOf[run].length, run)), k = ease(here)
    set(d.g, { transform: `translate(${at.x.toFixed(1)} ${at.y.toFixed(1)}) scale(${lerp(0.4, 1, k).toFixed(3)})`, opacity: k * dim * clamp((l.H - l.ground - 60) / 120), visibility: 'visible' }); set(d.body, { d: drum(r) }); set(d.lid, { d: rim(r) })
    say(d.name, name); set(d.name, beside ? { x: -r - 12, y: 5, 'text-anchor': 'end' } : { x: 0, y: r + 19, 'text-anchor': 'middle' })
  }
  #app(key: string, q: Machine, x: number, y: number, w: number, picture: string, here: number, show: number, name: string, state: string, colour: string, a: Alive, l: Layout, of: number, differs: number[][]): void {
    const t = this.#tile(key, q, () => this.#words(q, of, key.startsWith('wish') ? 'wish' : 'update')), h = w * 0.625, k = ease(a.in), sink = ease(a.out), p = this.#place(l, q.n, of)
    // A machine that is removed sinks to its place in the trace.
    const cx = lerp(x, p.x + p.w / 2, sink), cy = lerp(y, p.y + p.h / 2, sink * sink), scale = lerp(0.35, 1, k) * lerp(1, p.w / w, sink), r = Math.min(7, w * 0.07), line = clamp(w * 0.034, 2, 4)
    set(t.g, { transform: `translate(${cx.toFixed(1)} ${cy.toFixed(1)}) scale(${scale.toFixed(3)})`, opacity: k * show * (1 - sink * 0.3), visibility: 'visible' })
    const box = { x: -w / 2, y: -h / 2, width: w, height: h }, files = picture === 'files', wrong = picture === 'wrong'
    set(t.back, { ...box, rx: r, fill: files ? '#191b37' : wrong ? '#fff1ee' : '#faf9f5' }); set(t.frame, { ...box, rx: r, stroke: colour, 'stroke-width': line })
    if (files || wrong) { set(t.page, { visibility: 'hidden' }); const u = h * 0.22; set(t.sign, { d: files ? `M${-u * 0.7} ${-u}L${-u * 1.7} 0L${-u * 0.7} ${u}M${u * 0.7} ${-u}L${u * 1.7} 0L${u * 0.7} ${u}` : `M${-u} ${-u}L${u} ${u}M${u} ${-u}L${-u} ${u}`, stroke: files ? colour : '#d63a24', 'stroke-width': clamp(h * 0.09, 2.5, 6) }) }
    else { set(t.sign, { d: FAR }); set(t.page, { ...box, visibility: 'inherit' }); const href = `/mini/${picture}.webp`; if (t.page.getAttribute('href') !== href) t.page.setAttribute('href', href); t.page.style.clipPath = `inset(0 round ${r}px)` }
    const f = w / 1280, wide = 9 / f / 8; set(t.mark, { d: differs.length && w > 40 ? differs.map(([mx, my, mw, mh]) => `M${((mx! - wide * 2) * f - w / 2).toFixed(1)} ${((my! - wide) * f - h / 2).toFixed(1)}h${((mw! + wide * 4) * f).toFixed(1)}v${((mh! + wide * 2) * f).toFixed(1)}h${(-(mw! + wide * 4) * f).toFixed(1)}Z`).join('') : FAR, stroke: '#d63a24', 'stroke-width': 1.1 })
    say(t.name, a.out > 0 ? '' : name); set(t.name, { y: h / 2 + 19, 'font-size': l.wide && w > 90 ? 16 : 14 }); say(t.state, a.out > 0 ? '' : state); set(t.state, { y: h / 2 + 37, fill: QUIET })
    void here
  }
}
