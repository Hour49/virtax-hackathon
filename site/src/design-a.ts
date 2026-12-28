import { BEATS, LAST, NAMES, PEOPLE, STEPS, alive, clamp, doneOf, ease, indexOf, lerp, linesOf, machinesOf, madeSoFar, momentAt, testNow, update, wish, type Alive, type Moment, type Side, type Who, type Whose } from './story'
import { Follow, Player } from './player'
import { AppWindow, type Shown } from './window'
import { find, s, say, set } from './dom'

const stage = find('#stage', HTMLElement), scene = find('#scene', SVGSVGElement), title = find('#title', HTMLElement), see = find('#see', HTMLElement), behind = find('#behind', HTMLElement)
const turn = find('#turn', HTMLButtonElement), app = find('#app', HTMLElement), glass = find('#glass', HTMLElement), whoseApp = find('#whose', HTMLElement), people = find('#people', HTMLElement)
const ground = find('#ground', HTMLButtonElement), at = find('#at', HTMLInputElement), core = find('#core', SVGSVGElement), steps = find('#steps', HTMLOListElement), origin = find('#origin', HTMLElement)
const count = find('#count', HTMLElement), ledger = find('#ledger', HTMLOListElement), playShape = find('#play-shape', SVGPathElement)
const above = find('.above', HTMLElement), below = find('.below', HTMLElement)

const player = new Player(), shownApp = new AppWindow(glass)
const view = new Follow(0, () => draw(), player.calm)
const pan = new Follow(0, () => draw(), player.calm, 60)
const colour = (w: Whose): string => `var(--${w})`
/** The visitor may look at somebody else than the story does. */
let chosen: Who | null = null, W = 0, H = 0

/* The picture is made of groups that stay, and of machines that come and go by their number. */
const sky = s('g'), tree = s('g'), earth = s('g', { class: 'earth' }), roots = s('g'), machines = s('g'), marks = s('g')
const soil = s('rect', { x: 0, fill: 'var(--earth)' }), serverSlab = s('rect', { fill: 'var(--earth-3)' }), doorSlab = s('rect', { fill: 'var(--earth-3)' })
const serverWord = s('text', { fill: 'var(--on-earth)', 'font-size': 16, 'font-weight': 600 }), doorWord = s('text', { fill: 'var(--on-earth)', 'font-size': 16, 'font-weight': 600 })
const testWord = s('text', { fill: 'var(--on-earth)', 'font-size': 18, 'font-weight': 640 })
scene.append(sky, tree, earth); earth.append(soil, serverSlab, doorSlab, serverWord, doorWord, roots, machines, marks, testWord); sky.append()
const trunk = s('path', { fill: 'var(--bark)' }), twigs = [-1, 1, -1, 1, -1, 1].map(() => s('path', { fill: 'var(--bark)' })); tree.append(...twigs, trunk)
const rings = [0, 1].map(() => s('path', { fill: 'none', stroke: 'var(--sky)', 'stroke-width': 3, 'stroke-linecap': 'round' }))
const crown = s('g'); tree.append(crown)
const limb = Object.fromEntries(PEOPLE.map((w) => [w, { now: s('path', { fill: 'var(--bark)' }), next: s('path', { fill: 'none', stroke: 'var(--bark)', 'stroke-width': 3, 'stroke-dasharray': '2 8', 'stroke-linecap': 'round' }), thread: s('path', { fill: 'none', stroke: 'var(--bark)', 'stroke-width': 1.5 }) }])) as Record<Who, { now: SVGPathElement; next: SVGPathElement; thread: SVGPathElement }>
for (const w of PEOPLE) tree.insertBefore(limb[w].now, trunk), tree.append(limb[w].next, limb[w].thread)
tree.append(...rings)
const strips = Object.fromEntries(PEOPLE.map((w) => {
  const b = document.createElement('button'); b.type = 'button'; b.className = 'strip'; b.style.setProperty('--whose', colour(w))
  const words = document.createElement('span'), name = document.createElement('b'); name.textContent = NAMES[w]
  b.append(words, name); b.addEventListener('click', () => { chosen = chosen === w ? null : w; draw() }); people.append(b)
  return [w, { b, words }]
})) as Record<Who, { b: HTMLButtonElement; words: HTMLElement }>

type Place = { x: number; y: number }
type Layout = { wide: boolean; ground: number; server: number; app: number; door: number; data: number; live: Record<Who | 'everyone', number>; tests: { x: number; w: number }; text: number; size: number; tree: { top: number; low: number; high: number } }
const ORDER: (Who | 'everyone')[] = ['mira', 'iona', 'everyone', 'cai', 'elia']

function layout(): Layout {
  const wide = W > 900, v = view.value
  // The ground line is the curtain. At 0 only a strip of earth is there, at 1 only the foot of the tree.
  const low = H - (wide ? 34 : 30), mid = wide ? H * 0.47 : H * 0.44, high = wide ? 116 : 96
  const line = v <= 0.5 ? lerp(low, mid, v * 2) : lerp(mid, high, v * 2 - 1)
  const pad = clamp(W * 0.04, 16, 56), room = H - line, size = wide ? clamp(room / 9, 30, 52) : 34
  const text = wide ? clamp(W * 0.225, 250, 330) : 0, left = pad + text + 28
  const live = { mira: 0, iona: 0, everyone: 0, cai: 0, elia: 0 }
  const area = wide ? (W - left - pad) * 0.48 : W - 24, from = wide ? left : 12
  ORDER.forEach((who, i) => { live[who] = from + area * (i + 0.5) / 5 - (wide ? 0 : pan.value * W) })
  const tests = wide ? { x: left + area + 34, w: W - pad - left - area - 34 } : { x: 14 + (1 - pan.value) * W, w: W - 28 }
  const first = line + (wide ? 26 : 26), under = wide ? 0 : 88
  const span = Math.max(room - under, 170)
  return { wide, ground: line, server: line + under, app: first + under + span * 0.27, door: first + under + span * 0.46, data: first + under + span * 0.66, live, tests, text: pad, size,
    tree: { top: wide ? 92 : 0, low: 0.4, high: 0.74 } }
}

type Curve = [Place, Place, Place, Place]
const on = (c: Curve, u: number): Place => { const v = 1 - u, k = [v * v * v, 3 * v * v * u, 3 * v * u * u, u * u * u]; return { x: c.reduce((a, q, i) => a + q.x * k[i]!, 0), y: c.reduce((a, q, i) => a + q.y * k[i]!, 0) } }
/** A limb that gets thinner, drawn up to `g` of its length. */
function limbOf(c: Curve, w0: number, w1: number, g = 1): string {
  if (g < 0.02) return 'M0 0'
  const n = 18, left: string[] = [], right: string[] = []
  for (let i = 0; i <= n; i++) {
    const u = i / n * g, q = on(c, u), a = on(c, Math.max(0, u - 0.01)), z = on(c, Math.min(1, u + 0.01)), len = Math.hypot(z.x - a.x, z.y - a.y) || 1, w = lerp(w0, w1, u) / 2 * (g < 1 ? 1 - (i / n) * 0.5 : 1)
    const nx = -(z.y - a.y) / len * w, ny = (z.x - a.x) / len * w
    left.push(`${(q.x + nx).toFixed(1)} ${(q.y + ny).toFixed(1)}`); right.unshift(`${(q.x - nx).toFixed(1)} ${(q.y - ny).toFixed(1)}`)
  }
  return `M${left.join('L')}A${w1 / 2} ${w1 / 2} 0 0 0 ${right.join('L')}Z`
}
const LEAF = 'M0 0C-6 -5 -7 -15 0 -22C7 -15 6 -5 0 0Z', leaves: SVGPathElement[] = []
/** The leaves of this picture, one after the other. Those that aren't used are hidden. */
let leafAt = 0
function leaf(q: Place, angle: number, k: number): void {
  let e = leaves[leafAt++]
  if (!e) { e = s('path', { d: LEAF, fill: '#2f7a68' }); leaves.push(e); crown.append(e) }
  set(e, { transform: `translate(${q.x.toFixed(1)} ${q.y.toFixed(1)}) rotate(${angle.toFixed(1)}) scale(${Math.max(0, k).toFixed(3)})`, opacity: k > 0.02 ? 1 : 0 })
}

function treeOf(l: Layout, m: Moment): void {
  const height = l.wide ? Math.min(l.ground - 78, 560) : Math.min(l.ground * 0.4, 270), x = l.live.everyone, foot = l.ground + 8, k = height / 560
  const up = m.beat.run === 'wish' ? 0 : ease(doneOf(m, 'switch') * 2.2), grown = m.beat.run === 'wish' ? 0 : ease(doneOf(m, 'copy') * 1.5)
  const y1 = foot - height * 0.4, y2 = foot - height * 0.66, top = foot - height * lerp(0.68, 0.9, grown), thick = clamp(46 * k, 12, 46), near = Math.abs(l.live.cai - x)
  leafAt = 0
  const stem: Curve = [{ x: x - 4 * k, y: foot }, { x: x - 16 * k, y: lerp(foot, top, 0.35) }, { x: x + 16 * k, y: lerp(foot, top, 0.7) }, { x: x + 2 * k, y: top }]
  set(trunk, { d: `${limbOf(stem, thick, thick * 0.42)}M${x + thick} ${foot}Q${x + thick * 0.46} ${foot - 8 * k} ${x + thick * 0.3} ${foot - 70 * k}H${x - thick * 0.5}Q${x - thick * 0.62} ${foot - 8 * k} ${x - thick * 1.15} ${foot}Z`, 'fill-rule': 'nonzero' })
  // The crown is the app that everybody has.
  twigs.forEach((e, i) => {
    const side = i % 2 ? 1 : -1, pair = i >> 1, start = { x: x + 2 * k, y: top + [34, 12, 2][pair]! * k }, end = { x: x + side * near * [1.12, 0.78, 0.3][pair]!, y: top - [14, 74, 112][pair]! * k }
    const c: Curve = [start, { x: start.x + side * 10 * k, y: start.y - 22 * k }, { x: lerp(start.x, end.x, 0.6), y: end.y + 16 * k }, end]
    set(e, { d: limbOf(c, thick * 0.34, 3 * k) })
    ;[0.4, 0.53, 0.66, 0.78, 0.89, 1].forEach((u, j) => { const q = on(c, u); leaf(q, side * (j % 2 ? 84 : 8) + (j === 5 ? side * -40 : 0), k * (1.55 - j * 0.07)) })
  })
  set(rings[0]!, { d: `M${x - thick * 0.3} ${y1 + 34 * k}h${thick * 0.56}`, 'stroke-width': clamp(4 * k, 2, 4) }); set(rings[1]!, { d: `M${x - thick * 0.22} ${y2 + 34 * k}h${thick * 0.46}`, opacity: grown, 'stroke-width': clamp(4 * k, 2, 4) })
  const spread = l.live.iona - l.live.mira, scale = clamp(height / 470, 0.56, 1), paper = clamp((spread - 5) / scale, 56, 104)
  people.style.setProperty('--paper', `${paper}px`)
  for (const who of PEOPLE) {
    const p = update.people[who], tx = l.live[who], dir = Math.sign(tx - x), outer = who === 'mira' || who === 'elia'
    // In the first run only Iona's branch is there. It grows while the wish is built, and it is tied on when it is kept.
    const grow = m.beat.run === 'wish' ? (who === 'iona' ? ease((doneOf(m, 'red') + doneOf(m, 'green')) / 2) : 0) : who === 'iona' ? 1 : ease(doneOf(m, 'four') * 2 - (outer ? 0.4 : 0))
    const lift = p.came ? up : 0, curve = (from: number): Curve => {
      const b = from + (outer ? 26 : 0) * k, t = b - (outer ? 34 : 92) * k
      return [{ x: x + dir * thick * 0.1, y: b }, { x: lerp(x, tx, 0.4), y: b - 6 * k }, { x: lerp(x, tx, 0.62), y: t - (outer ? 26 : 20) * k }, { x: tx, y: t }]
    }
    const c = curve(lerp(y1, y2, lift))
    set(limb[who].now, { d: limbOf(c, thick * (outer ? 0.5 : 0.42), 5 * k + 1, grow) })
    ;[0.52, 0.72, 0.9].forEach((u, j) => leaf(on(c, Math.min(u, grow)), dir * (j % 2 ? 62 : 8), k * 1.05 * clamp((grow - u) * 6)))
    // While a wish is tested, its branch on the new release is only a sketch.
    const trying = m.beat.run === 'update' && up < 0.02 ? Math.max(...BEATS.filter((b) => b.step === 'Compare' && b.who === who).map((b) => ease(doneOf(m, b.id) * 1.4)), 0) : 0, sketch = curve(y2)
    set(limb[who].next, { d: trying > 0.02 ? `M${Array.from({ length: 15 }, (_, i) => { const q = on(sketch, i / 14 * trying); return `${q.x.toFixed(1)} ${q.y.toFixed(1)}` }).join('L')}` : 'M0 0', stroke: who === 'cai' && doneOf(m, 'cai') > 0.5 ? 'var(--failed-on-sky)' : 'var(--bark)' })
    const strip = strips[who], inWish = m.beat.run === 'wish', hang = 15 * k + 3, show = inWish ? (who === 'iona' ? 1 : 0) : who === 'iona' ? 1 : clamp((grow - 0.7) * 4)
    const words = inWish && who === 'iona' ? wish.sentence : p.sentence, written = who === 'iona' && m.index === 0 ? clamp(m.t * 1.35) : 1
    say(strip.words, words.slice(0, Math.ceil(words.length * written)))
    // Iona's strip is written first, beside the tree, and rides on the tip of its branch as that grows.
    const tip = on(c, grow), early = inWish && who === 'iona' ? 1 - grow : 0, px = lerp(tip.x, tx, early), py = tip.y + hang - early * 20 * k
    set(limb[who].thread, { d: show > 0.5 && early < 0.03 ? `M${tip.x} ${tip.y}V${tip.y + hang + 5}` : 'M0 0' })
    const tilt = { mira: -2.4, iona: 1.6, cai: -1.6, elia: 2.2 }[who] + Math.sin(up * Math.PI * 3) * (p.came ? 7 : 1.5) * (1 - up)
    strip.b.style.transform = `translate(${px}px, ${py}px) rotate(${tilt}deg) scale(${scale}) translateX(-50%)`; strip.b.style.transformOrigin = '0 0'
    strip.b.style.opacity = String(show); strip.b.style.pointerEvents = show > 0.5 && l.ground > 170 ? 'auto' : 'none'; strip.b.tabIndex = show > 0.5 && l.ground > 170 ? 0 : -1
    strip.b.setAttribute('aria-pressed', String(m.beat.run === 'update' && looking(m) === who))
  }
  for (let i = leafAt; i < leaves.length; i++) set(leaves[i]!, { opacity: 0 })
  const seen = l.wide ? clamp((l.ground - 130) / 90) : clamp((l.ground - 110) / 60)
  tree.setAttribute('opacity', String(seen)); people.style.opacity = String(seen)
}

const looking = (m: Moment): Who | null => chosen ?? m.beat.who ?? null
function windowOf(l: Layout, m: Moment): void {
  const who = looking(m), moved = m.beat.run === 'update' && doneOf(m, 'switch') > 0.35
  let what: Shown, name: string
  if (m.beat.run === 'wish' && (chosen === null || chosen === 'iona')) {
    if (m.index < indexOf('try')) what = { kind: 'page', who: 'everyone', when: 'before' }, name = 'The normal app, as Toma sees it'
    else if (m.beat.id === 'try' && m.t < 0.45) what = { kind: 'picture', file: '01-parent-1-ready', alt: 'The page “Your wish is ready to try”' }, name = 'Iona’s wish'
    else if (m.beat.id === 'try') what = { kind: 'picture', file: '02-parent-1-tries', alt: 'Iona tries the version with the page “This week”' }, name = 'Iona tries it'
    else what = { kind: 'picture', file: '04-parent-1-own', alt: 'Iona’s own version, with the page “This week”' }, name = 'Iona’s app'
  } else { what = { kind: 'page', who: who ?? 'everyone', when: moved ? 'after' : 'before' }; name = who ? `${NAMES[who]}’s app` : 'Toma’s app, the normal one'; if (moved) name += who === 'cai' ? ', still on release 1' : ', on release 2'; else if (m.beat.run === 'update') name += ', on release 1' }
  shownApp.show(what); say(whoseApp, name)
  app.style.setProperty('--whose', m.beat.run === 'wish' && m.index < indexOf('try') ? 'var(--everyone)' : who ? colour(who) : 'var(--everyone)')
  const top = l.wide ? 92 : above.offsetTop + above.offsetHeight + 14
  const roomY = (l.wide ? l.ground - top - 40 : l.ground - top - (l.ground > H * 0.7 ? Math.min(l.ground * 0.36, 230) + 6 : 14)), wideMost = l.wide ? l.tests.w : W - 32
  const w = Math.min(wideMost, Math.max(0, (roomY - 34) * 1.6)), scale = w / 1280, shownAt = clamp((w - 90) / 60)
  const down = l.wide ? Math.max(top, (l.ground - w / 1.6) / 2 - 24) : top
  app.style.transform = `translate(${l.wide ? l.tests.x + (l.tests.w - w) / 2 : (W - w) / 2}px, ${down}px)`; app.style.width = `${w}px`; glass.style.height = `${w / 1.6}px`; glass.style.setProperty('--scale', String(scale)); app.style.opacity = String(shownAt); app.style.visibility = shownAt > 0 ? 'visible' : 'hidden'
}

/* Under the ground. */
type Drawn = { g: SVGGElement; shape: SVGPathElement; lid: SVGPathElement; add: SVGPathElement; label: SVGTextElement }
const drawn = new Map<string, Drawn>()
const SAYS: Record<Side, string> = { old: 'old app', 'old+wish': 'old + wish', new: 'new app', 'new+wish': 'new + wish' }
function box(key: string): Drawn {
  let d = drawn.get(key)
  if (!d) {
    d = { g: s('g'), shape: s('path'), lid: s('path', { fill: 'none' }), add: s('path', {}), label: s('text', { 'text-anchor': 'middle', 'font-size': 15, 'font-weight': 600, fill: 'var(--on-earth)' }) }
    d.g.append(d.shape, d.lid, d.add, d.label); machines.append(d.g); drawn.set(key, d)
  }
  return d
}
const square = (r: number): string => { const c = r * 0.36; return `M${-r + c} ${-r}H${r - c}Q${r} ${-r} ${r} ${-r + c}V${r - c}Q${r} ${r} ${r - c} ${r}H${-r + c}Q${-r} ${r} ${-r} ${r - c}V${-r + c}Q${-r} ${-r} ${-r + c} ${-r}Z` }
const drum = (r: number): string => `M${-r} ${-r * 0.68}A${r} ${r * 0.34} 0 0 1 ${r} ${-r * 0.68}V${r * 0.68}A${r} ${r * 0.34} 0 0 1 ${-r} ${r * 0.68}Z`
const rim = (r: number): string => `M${-r} ${-r * 0.68}A${r} ${r * 0.34} 0 0 0 ${r} ${-r * 0.68}`
/** An app is drawn as a small page: three lines of menu on release 1, four on release 2, which has "Upcoming work", and a wish as a block of its colour. */
type Kind = { what: 'database' | 'snapshot' | 'workspace' } | { what: 'app'; menu: 3 | 4; wish: boolean }
function put(key: string, kind: Kind, where: Place, r: number, fill: string, here: number, dim: number, words = '', wrong = false): void {
  const d = box(key), k = ease(here), outline = kind.what === 'snapshot', round = kind.what === 'database' || outline
  set(d.g, { transform: `translate(${where.x.toFixed(1)} ${where.y.toFixed(1)}) scale(${lerp(0.3, 1, k).toFixed(3)})`, opacity: k * dim })
  if (round) {
    set(d.shape, { d: drum(r), fill: outline ? 'var(--earth)' : fill, stroke: outline ? fill : 'none', 'stroke-width': 2.5, 'stroke-dasharray': outline ? '5 5' : undefined })
    set(d.lid, { d: rim(r), stroke: outline ? fill : 'var(--earth)', 'stroke-width': 2.5 }); set(d.add, { d: 'M0 0' })
  } else {
    set(d.shape, { d: square(r), fill: kind.what === 'workspace' ? 'var(--earth)' : 'var(--everyone)', stroke: wrong ? 'var(--failed)' : fill, 'stroke-width': r * 0.14 })
    const lines = kind.what === 'app' ? Array.from({ length: kind.menu }, (_, i) => `M${-r * 0.66} ${-r * 0.34 + i * r * 0.3}h${r * 0.38}`).join('') : `M${-r * 0.34} ${-r * 0.34}L${-r * 0.62} 0L${-r * 0.34} ${r * 0.34}M${r * 0.34} ${-r * 0.34}L${r * 0.62} 0L${r * 0.34} ${r * 0.34}`
    set(d.lid, { d: lines + (kind.what === 'app' ? `M${-r * 0.66} ${-r * 0.66}H${r * 0.66}` : ''), stroke: kind.what === 'app' ? '#6d7896' : fill, 'stroke-width': r * 0.11, 'stroke-linecap': 'round', 'stroke-linejoin': 'round' })
    set(d.add, kind.what === 'app' ? { d: wrong ? `M${r * 0.02} ${-r * 0.3}L${r * 0.6} ${r * 0.5}M${r * 0.6} ${-r * 0.3}L${r * 0.02} ${r * 0.5}` : `M${-r * 0.06} ${-r * 0.4}H${r * 0.7}V${r * 0.62}H${-r * 0.06}Z`, fill: wrong ? 'none' : kind.wish ? fill : '#d3dae6', stroke: wrong ? '#d63a24' : 'none', 'stroke-width': r * 0.16, 'stroke-linecap': 'round' } : { d: 'M0 0' })
  }
  say(d.label, words); set(d.label, { y: r + 21 })
}
const rootOf = new Map<string, SVGPathElement>()
function root(key: string, d: string, stroke: string, opacity: number, width = 3): void {
  let e = rootOf.get(key)
  if (!e) { e = s('path', { fill: 'none', 'stroke-linecap': 'round' }); roots.append(e); rootOf.set(key, e) }
  set(e, { d, stroke, opacity, 'stroke-width': width })
}

function earthOf(l: Layout, m: Moment): void {
  const seen = clamp((H - l.ground - 60) / 140), focus = m.beat.focus, test = testNow(m)
  say(testWord, test); set(testWord, { x: l.tests.x + (l.wide ? 14 : 0), y: l.app - l.size / 2 - 22, opacity: seen })
  set(soil, { y: l.ground, width: W, height: Math.max(0, H - l.ground) })
  const slab = l.wide ? 30 : 26, from = l.wide ? l.live.mira - 60 : 0, to = l.wide ? l.tests.x + l.tests.w : W
  set(serverSlab, { x: from, y: l.server + 14, width: to - from, height: slab, rx: l.wide ? 8 : 0, opacity: seen }); set(doorSlab, { x: from, y: l.door, width: to - from, height: slab, rx: l.wide ? 8 : 0, opacity: seen })
  say(serverWord, l.wide ? 'Our server: who are you, and which version is yours?' : 'Our server'); set(serverWord, { x: from + 14, y: l.server + 14 + slab / 2 + 5.5, opacity: seen })
  say(doorWord, l.wide ? 'Doorman: which machine is asking, and for whom?' : 'Doorman: which machine is asking?'); set(doorWord, { x: from + 14, y: l.door + slab / 2 + 5.5, opacity: seen })
  const now = alive(m), used = new Set<string>(), r = l.size / 2
  const light = (part: 'live' | 'tests' | 'database'): number => focus === 'all' || focus === part || (focus === 'database' && part === 'live') ? 1 : 0.34
  // The live database stands under the trunk.
  const live: Place = { x: l.live.everyone, y: l.data }, snapshot: Place = { x: l.wide ? l.live.elia : l.live.cai, y: l.data }
  const own = (a: Alive): number => a.in * (1 - a.out)
  const worlds = new Map<number, Alive[]>()
  for (const a of now) if (a.machine.world > 0) worlds.set(a.machine.world, [...(worlds.get(a.machine.world) ?? []), a])
  for (const a of now) {
    if (a.machine.world > 0) continue
    const key = `m${m.beat.run}${a.machine.n}`; used.add(key)
    if (a.machine.what === 'database') { put(key, { what: 'database' }, live, r * 1.25, colour('database'), own(a), focus === 'tests' ? 0.5 : 1, 'live data'); continue }
    const column = a.machine.whose === 'database' ? 'everyone' : a.machine.whose, twin = now.filter((b) => b.machine.world === 0 && b.machine.whose === a.machine.whose && b !== a && b.out === 0 && a.out === 0)
    const aside = twin.length ? (twin[0]!.machine.n > a.machine.n ? -r * 0.28 : r * 0.28) : 0, x = l.live[column] + aside
    const newer = m.beat.run === 'update' && a.machine.from >= update.places.switch - 1 && a.machine.whose !== 'cai'
    put(key, { what: 'app', menu: newer ? 4 : 3, wish: a.machine.whose !== 'everyone' }, { x, y: l.app + aside * 0.5 }, r, colour(a.machine.whose), own(a), light('live'), '')
    root(key, `M${l.live[column]} ${l.ground}V${l.app - r}M${x} ${l.app + r}C${x} ${l.door + 60} ${live.x} ${l.door + 20} ${live.x} ${l.data - r}`, colour(a.machine.whose), own(a) * light('live') * seen)
  }
  const copied = m.beat.run === 'update' && m.op > update.places.copy + 0.3 && m.op < update.places.switch + 6 ? clamp((m.op - update.places.copy - 0.3) * 2) : 0
  if (copied > 0) { put('snapshot', { what: 'snapshot' }, snapshot, r * 1.05, colour('database'), copied, 1, 'snapshot'); used.add('snapshot'); root('snapshot', `M${live.x + r * 1.4} ${live.y}H${snapshot.x - r * 1.3}`, colour('database'), copied * seen, 2.5) } else root('snapshot', 'M0 0', 'none', 0)
  // A world keeps its column while it is there. Five in a row stand side by side, with the old app first.
  const order = [...worlds.keys()].sort((a, b) => a - b), columns = 5, base = order[0] ?? 0
  const five = m.beat.who && m.beat.run === 'update' ? update.people[m.beat.who].five.find(([a, b]) => m.op >= a! - 0.2 && m.op < b! + 5.9) : undefined
  for (const id of order) {
    const inside = worlds.get(id)!, n = order.length === 1 && !five ? 2 : five ? (id - firstOfFive(m, five[0]!)) : (id - base) % columns, x = l.tests.x + l.tests.w * (clamp(n, 0, 4) + 0.5) / columns
    const apps = inside.filter((a) => a.machine.what !== 'database'), data = inside.find((a) => a.machine.what === 'database')
    apps.forEach((a, i) => {
      const key = `m${m.beat.run}${a.machine.n}`, aside = apps.length > 1 ? (i ? r * 0.62 : -r * 0.62) : 0; used.add(key)
      const words = a.machine.what === 'workspace' ? 'the app’s files' : m.beat.run === 'wish' ? (m.beat.id === 'red' ? 'without it' : 'with the wish') : a.machine.role ? (five && n === 1 ? 'old, again' : SAYS[a.machine.role]) : ''
      const plain = a.machine.role === 'old' || a.machine.role === 'new' || (m.beat.run === 'wish' && m.beat.id === 'red')
      const kind: Kind = a.machine.what === 'workspace' ? { what: 'workspace' } : { what: 'app', menu: a.machine.role?.startsWith('new') ? 4 : 3, wish: !plain }
      const wrong = (m.beat.id === 'red' && a.machine.what === 'app' && a.in > 0.9) || (a.machine.role === 'new+wish' && a.in > 0.9 && ((m.beat.id === 'mira-1' && m.op > 88) || m.beat.id === 'cai'))
      put(key, kind, { x: x + aside, y: l.app + aside * 0.3 }, apps.length > 1 ? r * 0.8 : r, plain ? '#8f98bd' : colour(a.machine.whose), own(a), light('tests'), apps.length > 1 ? '' : l.wide || !five ? words : words.replace(' + ', '+'), wrong)
      if (data) root(key, `M${x + aside} ${l.app + r + 26}V${l.data - r}`, plain ? colour('everyone') : colour(a.machine.whose), own(a) * light('tests') * seen)
    })
    if (data) {
      const key = `m${m.beat.run}${data.machine.n}`; used.add(key)
      const start = copied > 0 && light('tests') === 1 ? snapshot : { x, y: l.data }, go = ease(data.in)
      put(key, { what: 'database' }, { x: lerp(start.x, x, go), y: l.data }, r * 0.9, colour('database'), own(data), light('tests'), '')
    }
  }
  for (const [key, d] of drawn) if (!used.has(key)) set(d.g, { opacity: 0 })
  for (const [key, e] of rootOf) if (!used.has(key) && key !== 'snapshot') set(e, { opacity: 0 })
  set(earth, {}); set(machines, { opacity: seen }); set(marks, { opacity: seen })
  below.style.opacity = String(clamp((H - l.ground - 90) / 120)); behind.style.visibility = H - l.ground > 100 ? 'visible' : 'hidden'
  const running = now.filter((a) => a.out === 0).length
  say(count, `${running} machines run now, ${madeSoFar(m)} so far in this run`)
  const n = l.wide ? clamp(Math.floor((H - l.ground - 250) / 35), 0, 11) : 0, lines = linesOf(m, n), key = lines.map((x) => x.at).join()
  if (ledger.dataset.key !== key) { ledger.dataset.key = key; ledger.replaceChildren(...lines.map((x) => { const li = document.createElement('li'), a = document.createElement('span'); a.textContent = String(x.at); li.append(a, x.says); return li })) }
  below.style.transform = `translateY(${l.ground + (l.wide ? 40 : 14)}px)`
}
const firstOfFive = (m: Moment, op: number): number => machinesOf[m.beat.run].find((x) => x.from === op)?.world ?? 0

/* The time line: how many machines run, by whose they are. It is the ledger's order and not a time. */
const share = BEATS.reduce((a, b) => a + b.seconds, 0)
const begins = BEATS.map((_, i) => BEATS.slice(0, i).reduce((a, b) => a + b.seconds, 0) / share)
const toLine = (p: number): number => { const m = momentAt(p); return begins[m.index]! + m.t * m.beat.seconds / share }
const toStory = (x: number): number => { let i = begins.findLastIndex((b) => b <= x); if (i < 0) i = 0; return i + clamp((x - begins[i]!) * share / BEATS[i]!.seconds, 0, 0.999) }
function coreOf(): void {
  const n = 240, whoseOrder: Whose[] = ['database', 'everyone', 'mira', 'iona', 'cai', 'elia'], bars: SVGRectElement[] = []
  for (let i = 0; i < n; i++) {
    const m = momentAt(toStory((i + 0.5) / n)), counts = new Map<Whose, number>()
    for (const a of alive(m)) if (a.out === 0) { const k = a.machine.what === 'database' ? 'database' : a.machine.whose; counts.set(k, (counts.get(k) ?? 0) + 1) }
    let y = 38
    for (const w of whoseOrder) { const h = (counts.get(w) ?? 0) * 2; if (h) { y -= h; bars.push(s('rect', { x: i * 4, y, width: 2.6, height: h, fill: colour(w) })) } }
  }
  set(core, { viewBox: '0 0 960 38', preserveAspectRatio: 'none' }); core.replaceChildren(...bars)
}
for (const step of STEPS) {
  const first = BEATS.findIndex((b) => b.step === step), li = document.createElement('li')
  li.textContent = step; if (begins[first]! > 0.75) li.style.right = `${(1 - begins[first]!) * 100 - 6}%`; else li.style.left = `${begins[first]! * 100}%`; steps.append(li)
}

let queued = false
function draw(): void { if (queued) return; queued = true; requestAnimationFrame(() => { queued = false; paint() }) }
function paint(): void {
  const m = player.moment
  pan.to(!(W > 900) && m.beat.focus === 'tests' ? 1 : 0)
  const l = layout(), first = m.index === 0
  document.body.dataset.beat = m.beat.id
  title.hidden = !first || (!l.wide && l.ground < H * 0.6); say(see, m.beat.see); say(behind, m.beat.behind)
  const waits = !!m.beat.turn && !player.playing && (m.t > 0.88 || first); turn.hidden = !waits; if (m.beat.turn) say(turn, m.beat.turn)
  above.style.opacity = String(l.wide ? clamp((l.ground - 150) / 100) : clamp((l.ground - 110) / 60)); above.style.visibility = l.ground > 160 ? 'visible' : 'hidden'
  if (l.ground <= 160 && waits) { above.style.visibility = 'visible'; above.style.opacity = '1' }
  for (const e of [see]) e.style.display = l.ground <= 160 ? 'none' : ''
  treeOf(l, m); windowOf(l, m); earthOf(l, m)
  ground.style.transform = `translateY(${l.ground}px)`; say(ground.firstElementChild!, view.target < 0.25 ? 'Look behind it' : view.target > 0.75 ? 'Back to what you see' : 'All of it')
  at.value = String(toLine(m.p)); at.setAttribute('aria-valuetext', `${m.beat.step}. ${m.beat.see}`)
  steps.querySelectorAll('li').forEach((li, i) => { if (STEPS[i] === m.beat.step) li.setAttribute('aria-current', 'step'); else li.removeAttribute('aria-current') })
  set(playShape, { d: player.playing ? 'M5.5 4h3v12h-3zM11.5 4h3v12h-3z' : 'M6 4v12l10-6z' }); find('#play', HTMLButtonElement).setAttribute('aria-label', player.playing ? 'Pause' : 'Play')
  const run = m.beat.run === 'wish' ? wish : update
  say(origin, `Replay of a stored run on virtax ${run.virtax}, ${run.date.slice(8, 10)} December 2026, ${m.beat.run === 'wish' ? 'the wish' : 'the update, a second run'}. The people were test programs. Bars: machines running, in the order of our ledger.`)
}

at.max = '1'; at.step = '0.001'
at.addEventListener('input', () => { player.pause(); player.seek(toStory(Number(at.value))) })
turn.addEventListener('click', () => { chosen = null; player.turn() })
find('#play', HTMLButtonElement).addEventListener('click', () => (player.playing ? player.pause() : player.play()))
find('#next', HTMLButtonElement).addEventListener('click', () => player.step(1)); find('#back', HTMLButtonElement).addEventListener('click', () => player.step(-1))
const radios = [...document.querySelectorAll<HTMLInputElement>('input[name=view]')], VIEW: Record<string, number> = { see: 0, both: 0.5, behind: 1 }
function toView(v: number, atOnce = false): void { view.to(v, atOnce); for (const r of radios) r.checked = Math.abs((VIEW[r.value] ?? 0) - v) < 0.01 }
for (const r of radios) r.addEventListener('change', () => toView(VIEW[r.value] ?? 0))
let dragged = false
ground.addEventListener('pointerdown', (e) => {
  dragged = false; ground.setPointerCapture(e.pointerId); const from = e.clientY, was = view.value
  const move = (f: PointerEvent): void => { if (Math.abs(f.clientY - from) > 5) dragged = true; if (dragged) view.to(clamp(was - (f.clientY - from) / (H - 150)), true) }
  const up = (): void => { ground.removeEventListener('pointermove', move); if (dragged) { const v = view.value; toView(v < 0.25 ? 0 : v < 0.75 ? 0.5 : 1) } }
  ground.addEventListener('pointermove', move); ground.addEventListener('pointerup', up, { once: true }); ground.addEventListener('pointercancel', up, { once: true })
})
ground.addEventListener('click', () => { if (dragged) { dragged = false; return } toView(view.target > 0.75 ? 0 : view.target > 0.25 ? 1 : 0.5) })
new ResizeObserver(() => { const r = stage.getBoundingClientRect(); W = r.width; H = r.height; paint() }).observe(stage)
player.on(draw); coreOf()
// The address can hold a place, so that a moment can be shared and photographed: #p=8.5&view=both
const asked = new URLSearchParams(location.hash.slice(1)), p = Number(asked.get('p')), v = asked.get('view')
if (v !== null && v in VIEW) toView(VIEW[v]!, true)
if (asked.has('p') && Number.isFinite(p)) player.seek(Math.min(p, LAST)); else if (player.calm.matches) player.seek(0.92); else player.play()
