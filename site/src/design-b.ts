import { BEATS, LAST, NAMES, STEPS, alive, clamp, doneOf, ease, indexOf, lerp, machinesOf, testNow, update, wish, type Alive, type Moment, type Side, type Who, type Whose } from './story'
import { Follow, Player } from './player'
import { AppWindow } from './window'
import { find, s, say, set } from './dom'

const stage = find('#stage', HTMLElement), scene = find('#scene', SVGSVGElement), calls = find('#calls', SVGSVGElement), app = find('#app', HTMLElement)
const title = find('#title', HTMLElement), step = find('#step', HTMLElement), see = find('#see', HTMLElement), behind = find('#behind', HTMLElement), quote = find('#wish', HTMLElement), turn = find('#turn', HTMLButtonElement)
const open = find('#open', HTMLInputElement), steps = find('#steps', HTMLOListElement), origin = find('#origin', HTMLElement), playShape = find('#play-shape', SVGPathElement), words = find('.words', HTMLElement)
const player = new Player(), shown = new AppWindow(find('#glass', HTMLElement)), apart = new Follow(0, () => draw(), player.calm, 70)
/** What is in focus stands at the front of its plate, where no other plate hides it. */
const front = new Follow(1, () => draw(), player.calm, 60)
const colour = (w: Whose): string => `var(--${w})`
let W = 0, H = 0

/* One camera for everything. At 0 it looks straight at the app, at 1 it looks down on it from the side, and the plates under it have come apart. */
type V = [number, number, number]
type Camera = { at(p: V): { x: number; y: number }; plate(z: number): string; a: number; gap: number }
const PW = 1280, PH = 800
function camera(): Camera {
  const t = ease(apart.value), a = -Math.PI / 4.4 * t, tilt = 0.98 * t, wide = W > 900, ca = Math.cos(a), sa = Math.sin(a), ct = Math.cos(tilt), st = Math.sin(tilt)
  const top = wide ? 74 : words.offsetTop + words.offsetHeight + 16, left = wide ? words.offsetLeft + words.offsetWidth + 40 : 12, roomW = W - left - (wide ? lerp(56, 40, t) : 12), roomH = H - top - 22
  const flat = Math.min(roomW / PW, roomH / PH), spanX = PW * Math.abs(ca) + PH * Math.abs(sa), spanY = (PW * Math.abs(sa) + PH * Math.abs(ca)) * ct
  // Apart, the plates share the width with the words beside them, and the height among themselves.
  const deep = Math.min((roomW - (wide ? 250 : 0) * t) / spanX, roomH / (spanY * 2.32)), k = lerp(flat, deep, t), gap = Math.max(0, roomH - spanY * k - 8) / 3 * t
  const cx = left + (roomW - (wide ? 250 : 0) * t) / 2, cy = top + lerp(roomH / 2, spanY * k / 2 + 4, t)
  const project = (x: number, y: number): [number, number] => [((x - PW / 2) * ca - (y - PH / 2) * sa) * k + cx, ((x - PW / 2) * sa + (y - PH / 2) * ca) * ct * k + cy]
  return { a: t, gap, at: ([x, y, z]) => { const [px, py] = project(x, y); return { x: px, y: py + (z < 0 ? -z * gap : -z * st * k) } }, plate: (z) => { const [ox, oy] = project(0, 0); return `matrix(${ca * k},${sa * ct * k},${-sa * k},${ca * ct * k},${ox},${oy - z * gap})` } }
}
const poly = (points: { x: number; y: number }[]): string => `M${points.map((p) => `${p.x.toFixed(1)} ${p.y.toFixed(1)}`).join('L')}Z`

/* The plates: 0 the page, 1 our server, 2 the machines, 3 the data. */
type Plate = { side: SVGPathElement; face: SVGPathElement }
const plates: Plate[] = [3, 2, 1].map(() => ({ side: s('path', { fill: 'var(--ink)' }), face: s('path', { fill: 'var(--plate)', stroke: 'var(--ink)', 'stroke-width': 2.5, 'stroke-linejoin': 'round' }) }))
const layer = [3, 2, 1].map(() => s('g')), wires = [s('g'), s('g'), s('g')]
plates.forEach((p, i) => scene.append(p.side, p.face, layer[i]!, wires[i]!))
const layerOf = (z: 1 | 2 | 3): SVGGElement => layer[3 - z]!, plateOf = (z: 1 | 2 | 3): Plate => plates[3 - z]!
/** A block that stands on a plate, with its three sides that one can see. */
type Block = { g: SVGGElement; left: SVGPathElement; right: SVGPathElement; top: SVGPathElement; mark: SVGPathElement; z: 1 | 2 | 3 }
const blocks = new Map<string, Block>(), lines = new Map<string, SVGPathElement>(), labels = new Map<string, SVGGElement>()
let used = new Set<string>()
function block(key: string, z: 1 | 2 | 3, cam: Camera, x: number, y: number, w: number, d: number, h: number, fill: string, here: number, dim: number, look: 'app' | 'plain' | 'ghost' = 'plain', menu = 3, wished = false, wrong = false): void {
  let b = blocks.get(key)
  if (!b) { b = { g: s('g', { stroke: 'var(--ink)', 'stroke-width': 2, 'stroke-linejoin': 'round' }), left: s('path'), right: s('path'), top: s('path'), mark: s('path', { stroke: 'none' }), z }; b.g.append(b.left, b.right, b.top, b.mark); blocks.set(key, b); layerOf(z).append(b.g) }
  used.add(key)
  const k = ease(here), q = (px: number, py: number, up: number): { x: number; y: number } => { const base = cam.at([x + px * w, y + py * d, -z]), lift = cam.at([0, 0, h * up * k]).y - cam.at([0, 0, 0]).y; return { x: base.x, y: base.y + lift } }
  const ghost = look === 'ghost'
  set(b.g, { opacity: clamp(k * 1.6) * dim, 'stroke-dasharray': ghost ? '6 5' : undefined }); b.g.dataset.depth = String(y - x * 0.8)
  set(b.left, { d: poly([q(-0.5, 0.5, 0), q(0.5, 0.5, 0), q(0.5, 0.5, 1), q(-0.5, 0.5, 1)]), fill: ghost ? 'var(--plate)' : `color-mix(in srgb, ${fill} 82%, black)` })
  set(b.right, { d: poly([q(-0.5, -0.5, 0), q(-0.5, 0.5, 0), q(-0.5, 0.5, 1), q(-0.5, -0.5, 1)]), fill: ghost ? 'var(--plate)' : `color-mix(in srgb, ${fill} 60%, black)` })
  set(b.top, { d: poly([q(-0.5, -0.5, 1), q(0.5, -0.5, 1), q(0.5, 0.5, 1), q(-0.5, 0.5, 1)]), fill: look === 'app' ? 'white' : ghost ? 'var(--plate)' : fill })
  const bar = (x0: number, y0: number, x1: number, y1: number): string => poly([q(x0, y0, 1), q(x1, y0, 1), q(x1, y1, 1), q(x0, y1, 1)])
  if (look === 'app') set(b.mark, { fill, d: bar(-0.5, -0.5, 0.5, -0.3) + Array.from({ length: menu }, (_, i) => bar(-0.4, -0.18 + i * 0.16, -0.16, -0.1 + i * 0.16)).join('') + (wrong ? bar(-0.02, -0.1, 0.4, 0.02) + bar(-0.02, 0.24, 0.4, 0.36) : wished ? bar(-0.02, -0.16, 0.4, 0.4) : '') })
}
function line(key: string, z: 1 | 2 | 3, d: string, stroke: string, opacity: number, dash = false, width = 3): void {
  let e = lines.get(key)
  if (!e) { e = s('path', { fill: 'none', 'stroke-linecap': 'round' }); wires[3 - z]!.append(e); lines.set(key, e) }
  used.add(key); set(e, { d, stroke, opacity, 'stroke-width': width, 'stroke-dasharray': dash ? '2 7' : undefined })
}
function call(key: string, x: number, y: number, title_: string, small: string, opacity: number, from?: { x: number; y: number }): void {
  let e = labels.get(key)
  if (!e) { e = s('g', {}, s('path', { stroke: 'var(--ink)', 'stroke-width': 2, fill: 'none' }), s('text', { 'font-size': 18, 'font-weight': 760, fill: 'var(--ink)' }), s('text', { 'font-size': 15.5, 'font-weight': 500, fill: 'var(--ink)', y: 21 })); calls.append(e); labels.set(key, e) }
  used.add(key); set(e, { transform: `translate(${x.toFixed(1)} ${y.toFixed(1)})`, opacity })
  const [p, a, b] = [...e.children]; say(a!, title_); say(b!, small); set(a!, { 'font-size': W > 900 ? 18 : 14.5 }); set(p!, { d: from ? `M-8 -6H-30L${(from.x - x).toFixed(1)} ${(from.y - y).toFixed(1)}` : 'M0 0' })
}

const SAYS: Record<Side, string> = { old: 'old', 'old+wish': 'old + wish', new: 'new', 'new+wish': 'new + wish' }
const LIVE: (Who | 'everyone')[] = ['mira', 'iona', 'everyone', 'cai', 'elia']
function machinery(cam: Camera, m: Moment): void {
  used = new Set()
  const a = cam.a, wide = W > 900, show = clamp((a - 0.25) / 0.5), corner = ([[0, 0], [PW, 0], [PW, PH], [0, PH]] as const)
  for (const z of [1, 2, 3] as const) {
    const face = corner.map(([x, y]) => cam.at([x, y, -z])), p = plateOf(z)
    set(p.face, { d: poly(face), opacity: clamp(a * 5) }); set(p.side, { d: poly([face[0]!, face[3]!, face[2]!, { x: face[2]!.x, y: face[2]!.y + 9 * a }, { x: face[3]!.x, y: face[3]!.y + 9 * a }, { x: face[0]!.x, y: face[0]!.y + 9 * a }]), opacity: clamp(a * 5) })
  }
  const now = alive(m), own = (q: Alive): number => q.in * (1 - q.out), focus = m.beat.focus, tests = lerp(1, 0.4, front.value), others = lerp(0.4, 1, front.value)
  const size = 158, liveX = (w: Who | 'everyone'): number => 150 + LIVE.indexOf(w) * 245, liveY = lerp(165, 560, front.value), testX = (n: number): number => 150 + n * 245, testY = lerp(560, 165, front.value)
  const drop = (z: 1 | 2, x: number, y: number, x2: number, y2: number, key: string, fill: string, k: number): void => { const p = cam.at([x, y, -z]), q = cam.at([x2, y2, -(z + 1)]); line(key, z === 1 ? 2 : 3, `M${p.x.toFixed(1)} ${p.y.toFixed(1)}L${q.x.toFixed(1)} ${q.y.toFixed(1)}`, fill, k * show, false, 3) }
  const live = { x: lerp(330, 640, front.value), y: lerp(190, 520, front.value) }, snap = { x: lerp(760, 1090, front.value), y: lerp(190, 520, front.value) }
  for (const q of now) if (q.machine.world === 0) {
    const key = `${m.beat.run}${q.machine.n}`
    if (q.machine.what === 'database') { block(key, 3, cam, live.x, live.y, 250, 190, 130, colour('database'), own(q), show * lerp(0.55, 1, front.value)); continue }
    const who = q.machine.whose === 'database' ? 'everyone' : q.machine.whose, twin = now.some((o) => o !== q && o.machine.world === 0 && o.machine.whose === who && o.machine.n < q.machine.n && o.out === 0), y = liveY + (twin ? 46 : 0), newer = m.beat.run === 'update' && q.machine.from >= update.places.switch - 1 && who !== 'cai'
    block(key, 2, cam, liveX(who) + (twin ? 26 : 0), y, size, size, 62, colour(who), own(q), show * others, 'app', newer ? 4 : 3, who !== 'everyone')
    drop(1, liveX(who), liveY, liveX(who), liveY, `${key}a`, colour(who), own(q) * others); drop(2, liveX(who), liveY, live.x + (LIVE.indexOf(who) - 2) * 44, live.y, `${key}b`, colour(who), own(q) * others)
  }
  const copied = m.beat.run === 'update' && m.op > update.places.copy + 0.3 && m.op < update.places.switch + 6 ? clamp((m.op - update.places.copy - 0.3) * 2) : 0
  if (copied > 0) block('snapshot', 3, cam, snap.x, snap.y, 250, 190, 130, colour('database'), copied, show, 'ghost')
  const worlds = new Map<number, Alive[]>(); for (const q of now) if (q.machine.world > 0) worlds.set(q.machine.world, [...(worlds.get(q.machine.world) ?? []), q])
  const five = m.beat.who && m.beat.run === 'update' ? update.people[m.beat.who].five.find(([b, e]) => m.op >= b! - 0.2 && m.op < e! + 5.9) : undefined, firstWorld = five ? machinesOf.update.find((x) => x.from === five[0])?.world ?? 0 : Math.min(...worlds.keys())
  for (const [id, inside] of worlds) {
    const n = clamp(!five && worlds.size === 1 ? 2 : (id - firstWorld), 0, 4), x = testX(n), apps = inside.filter((q) => q.machine.what !== 'database'), data = inside.find((q) => q.machine.what === 'database')
    apps.forEach((q, i) => {
      const plain = q.machine.role === 'old' || q.machine.role === 'new' || m.beat.id === 'red', key = `${m.beat.run}${q.machine.n}`, fill = plain ? '#6b7280' : colour(q.machine.whose), off = apps.length > 1 ? (i ? 62 : -62) : 0
      const wrong = q.in > 0.9 && ((m.beat.id === 'red' && q.machine.what === 'app') || (q.machine.role === 'new+wish' && ((m.beat.id === 'mira-1' && m.op > 88) || m.beat.id === 'cai')))
      block(key, 2, cam, x + off, testY, apps.length > 1 ? 112 : size, apps.length > 1 ? 112 : size, 62, wrong ? 'var(--failed)' : fill, own(q), show * tests, q.machine.what === 'app' ? 'app' : 'plain', q.machine.role?.startsWith('new') ? 4 : 3, !plain, wrong)
      if (data) drop(2, x + off, testY, x, testY, `${key}b`, wrong ? 'var(--failed)' : fill, own(q) * tests)
      const l = cam.at([x, testY + size * 0.72, -2]); if (apps.length === 1 && q.in > 0.6 && wide) { const t = q.machine.what === 'workspace' ? 'its files' : m.beat.run === 'wish' ? (m.beat.id === 'red' ? 'without it' : 'with the wish') : q.machine.role ? SAYS[q.machine.role] : ''; tag(`t${key}`, l.x, l.y + 13, t, show * own(q) * tests) }
    })
    if (data) { const go = ease(data.in), key = `${m.beat.run}${data.machine.n}`, from = copied > 0 && focus === 'tests' ? snap : { x, y: testY }; block(key, 3, cam, lerp(from.x, x, go), lerp(from.y, testY, go), 170, 130, 90, colour('database'), own(data), show * tests) }
  }
  // Blocks that stand further in front are drawn later.
  for (const z of [2, 3] as const) { const g = layerOf(z), kids = [...g.children] as SVGGElement[], sorted = [...kids].sort((x, y) => Number(x.dataset.depth) - Number(y.dataset.depth)); if (sorted.some((k, i) => k !== kids[i])) g.append(...sorted) }
  if (wide) {
    const right = Math.max(...corner.map(([x, y]) => cam.at([x, y, 0]).x)), x = Math.min(right + 34, W - 290), says = [['The page', 'the only part that people see'], ['Our server', 'who are you, and which app is yours?'], ['The machines', 'one for each version, and forks to test'], ['The data', 'one live database, and forks of it']] as const
    says.forEach(([t, u], z) => { const p = cam.at([PW, PH * 0.4, -z]); call(`c${z}`, x, p.y + 8, t, u, show, p) })
  } else [['Our server'], ['The machines'], ['The data']].forEach(([t], i) => { const p = cam.at([0, 0, -(i + 1)]); call(`c${i}`, 14, p.y - 12, t!, '', show) })
  const test = testNow(m), p = cam.at([0, 0, -2]); call('test', wide ? words.offsetLeft : 14, wide ? p.y + 40 : words.offsetTop + words.offsetHeight + 26, test, wide && test ? 'on the plate of the machines' : '', test ? show : 0)
  for (const map of [blocks, lines, labels] as Map<string, SVGElement | Block>[]) for (const [key, e] of map) if (!used.has(key)) set('g' in e ? e.g : e, { opacity: 0 })
}
function tag(key: string, x: number, y: number, t: string, opacity: number): void { call(key, x, y, t, '', opacity); const e = labels.get(key)!.children[1]!; set(e, { 'font-size': 15, 'text-anchor': 'middle', 'font-weight': 680 }) }

let queued = false
function draw(): void { if (queued) return; queued = true; requestAnimationFrame(() => { queued = false; paint() }) }
function paint(): void {
  const m = player.moment, first = m.index === 0, back = apart.value, who = m.beat.who ?? null
  title.hidden = !first; step.hidden = first; say(step, m.beat.step); say(see, m.beat.see); say(behind, m.beat.behind)
  see.hidden = back > 0.5 && !(W > 900) && !first; behind.hidden = back < 0.3; behind.style.opacity = String(clamp((back - 0.3) * 3))
  const sentence = m.beat.run === 'wish' ? wish.sentence : who ? update.people[who].sentence : ''
  quote.hidden = !sentence || (W <= 900 && (back > 0.3 || !first)); say(quote, first ? sentence.slice(0, Math.ceil(sentence.length * clamp(m.t * 1.35))) || ' ' : sentence); quote.style.setProperty('--whose', who ? colour(who) : 'var(--ink)')
  const waits = !!m.beat.turn && !player.playing && (m.t > 0.88 || first); turn.hidden = !waits; if (m.beat.turn) say(turn, m.beat.turn)
  const moved = m.beat.run === 'update' && doneOf(m, 'switch') > 0.35
  if (m.beat.run === 'wish') shown.show(m.index < indexOf('try') ? { kind: 'page', who: 'everyone', when: 'before' } : { kind: 'picture', file: m.beat.id === 'keep' ? '04-parent-1-own' : m.t < 0.45 ? '01-parent-1-ready' : '02-parent-1-tries', alt: 'Iona’s version of the app, with the page “This week”' })
  else shown.show({ kind: 'page', who: who ?? (moved ? 'mira' : 'everyone'), when: moved ? 'after' : 'before' })
  front.to(m.beat.focus === 'tests' ? 0 : 1)
  const cam = camera(); app.style.transform = cam.plate(0); app.setAttribute('aria-label', who ? `${NAMES[who]}’s app` : 'The app')
  machinery(cam, m)
  steps.querySelectorAll('li').forEach((li, i) => {
    const inside = BEATS.filter((b) => b.step === STEPS[i]), start = BEATS.indexOf(inside[0]!), all = inside.reduce((n, b) => n + b.seconds, 0), done = inside.reduce((n, b, j) => n + b.seconds * clamp(m.p - start - j), 0)
    li.style.setProperty('--done', `${(done / all * 100).toFixed(1)}%`); if (m.beat.step === STEPS[i]) li.setAttribute('aria-current', 'step'); else li.removeAttribute('aria-current')
  })
  set(playShape, { d: player.playing ? 'M5.5 4h3v12h-3zM11.5 4h3v12h-3z' : 'M6 4v12l10-6z' }); find('#play', HTMLButtonElement).setAttribute('aria-label', player.playing ? 'Pause' : 'Play')
  const run = m.beat.run === 'wish' ? wish : update
  say(origin, `Replay of a stored run on virtax ${run.virtax}, ${run.date.slice(8, 10)} December 2026, ${m.beat.run === 'wish' ? 'the wish' : 'the update, a second run'}. The people were test programs.`)
}
for (const name of STEPS) {
  const inside = BEATS.filter((b) => b.step === name), li = document.createElement('li'), b = document.createElement('button'), i = document.createElement('i')
  li.style.flex = String(Math.sqrt(inside.reduce((n, x) => n + x.seconds, 0))); b.type = 'button'; b.append(name, i); b.addEventListener('click', () => { player.pause(); player.seek(BEATS.indexOf(inside[0]!) + (player.calm.matches ? 0.92 : 0)); if (!player.calm.matches) player.play() }); li.append(b); steps.append(li)
}
const slide = (v: number, atOnce: boolean): void => { apart.to(v, atOnce); open.value = String(v); open.style.setProperty('--at', `${v * 100}%`) }
open.addEventListener('input', () => slide(Number(open.value), true))
open.addEventListener('change', () => { const v = Number(open.value); if (v < 0.12) slide(0, false); else if (v > 0.88) slide(1, false) })
for (const [i, e] of [...document.querySelectorAll('.open span')].entries()) e.addEventListener('click', () => slide(i, false))
turn.addEventListener('click', () => player.turn())
find('#play', HTMLButtonElement).addEventListener('click', () => (player.playing ? player.pause() : player.play()))
find('#next', HTMLButtonElement).addEventListener('click', () => player.step(1)); find('#back', HTMLButtonElement).addEventListener('click', () => player.step(-1))
new ResizeObserver(() => { const r = stage.getBoundingClientRect(); W = r.width; H = r.height; paint() }).observe(stage)
player.on(draw)
const asked = new URLSearchParams(location.hash.slice(1)), p = Number(asked.get('p')), v = asked.get('view')
if (v !== null) slide({ see: 0, both: 0.6, behind: 1 }[v] ?? 0, true)
if (asked.has('p') && Number.isFinite(p)) player.seek(Math.min(p, LAST)); else if (player.calm.matches) player.seek(0.92); else player.play()
