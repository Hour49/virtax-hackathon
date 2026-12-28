import { BEATS, LAST, NAMES, PEOPLE, STEPS, alive, clamp, doneOf, ease, indexOf, lerp, momentAt, testNow, update, wish, type Moment, type Who, type Whose } from './story'
import { Follow, Player } from './player'
import { CROWN, layoutOf, type Layout, type Place, type Rect } from './layout'
import { drawTree, growth } from './tree'
import { drawRoots, isPerson } from './roots'
import { Room } from './room'
import { AppWindow, type Shown } from './window'
import { PARTS, type Zone } from './zoom'
import { WHOSE } from './colours'
import { find, s, say, set } from './dom'
import './below'

const el = <T extends Element>(id: string, kind: { new (): T }): T => find(`#${id}`, kind)
const stage = el('stage', HTMLElement), ink = el('ink', HTMLCanvasElement), svg = el('scene', SVGSVGElement), title = el('title', HTMLElement), see = el('see', HTMLElement), behind = el('behind', HTMLElement), turn = el('turn', HTMLButtonElement)
const above = el('above', HTMLElement), below = el('below', HTMLElement), app = el('app', HTMLElement), whoseApp = el('whose', HTMLElement), people = el('people', HTMLElement), ground = el('ground', HTMLButtonElement)
const at = el('at', HTMLInputElement), core = el('core', SVGSVGElement), steps = el('steps', HTMLOListElement), origin = el('origin', HTMLElement), originRun = el('origin-run', HTMLElement), testSays = el('test-now', HTMLElement), playShape = el('play-shape', SVGPathElement), play = el('play', HTMLButtonElement), tip = el('tip', HTMLElement)
const zoomBox = el('zoom', HTMLElement), zoomTitle = el('zoom-title', HTMLElement), zoomSays = el('zoom-says', HTMLElement), zoomCode = el('zoom-code', HTMLAnchorElement), zoomRaw = el('zoom-raw', HTMLAnchorElement), zoomDots = el('zoom-dots', HTMLElement), whens = el('whens', HTMLElement), close = el('close', HTMLButtonElement)
const REPO = 'https://github.com/Hour49/virtax-hackathon/blob/main/'

const player = new Player(), calm = player.calm, shown = new AppWindow(el('glass', HTMLElement)), g = ink.getContext('2d')!
let W = 0, H = 0, dirty = true, chosen: Who | null = null, lit: Whose | null = null, pointer: Place | null = null, when: 'before' | 'after' | null = null, zone: Zone | null = null, zoneStep = 0, camera: { x: number; y: number; k: number } = { x: 0, y: 0, k: 1 }
const touch = (): void => { dirty = true; ask() }
const view = new Follow(0, touch, calm, 90), tests = new Follow(0, touch, calm, 55), fore = new Follow(0, touch, calm, 70), into = new Follow(0, touch, calm, 60)
const room = new Room((e, words, whose) => { lit = whose; tip.hidden = !e; if (e) { say(tip, words); const r = stage.getBoundingClientRect(); tip.style.transform = `translate(${clamp(e.clientX - r.left + 14, 8, W - 268)}px, ${clamp(e.clientY - r.top + 18, 8, H - 90)}px)` } touch() })
const world = s('g'), worldOver = s('g'), serverName = s('text', { class: 'band' }), doorName = s('text', { class: 'band' }), dataName = s('text', { class: 'band' })
world.append(serverName, doorName, dataName, room.g); worldOver.append(room.over); svg.append(world, worldOver)

const HOW: Record<string, string> = { carried_over: 'came along by itself', rebuilt: 'written again', 'kept the old one': 'keeps the old one' }
const strips = Object.fromEntries(PEOPLE.map((who) => {
  const b = document.createElement('button'), words = document.createElement('span'), rest = document.createElement('i'), name = document.createElement('b'), how = document.createElement('em'); b.type = 'button'; b.className = 'strip'; b.style.setProperty('--whose', WHOSE[who]); name.textContent = NAMES[who]; how.textContent = HOW[update.people[who].how] ?? ''; b.append(words, rest, name, how); people.append(b)
  b.addEventListener('click', () => { chosen = chosen === who ? null : who; when = null; touch() })
  b.addEventListener('pointerenter', () => { lit = who; touch() }); b.addEventListener('pointerleave', () => { lit = null; touch() })
  return [who, { b, words, rest, how }]
})) as Record<Who, { b: HTMLButtonElement; words: HTMLElement; rest: HTMLElement; how: HTMLElement }>
const doors = Object.fromEntries((Object.keys(PARTS) as Zone[]).map((z) => { const b = document.createElement('button'); b.type = 'button'; b.className = 'into'; b.innerHTML = '<span>Look into it</span>'; const short = document.createElement('i'); short.textContent = PARTS[z].title; b.append(short); b.classList.toggle('named', z === 'server' || z === 'doorman'); b.setAttribute('aria-label', `Look into it: ${PARTS[z].title}`); b.addEventListener('click', () => enter(z)); stage.append(b); return [z, b] })) as Record<Zone, HTMLButtonElement>

const looking = (m: Moment): Who | null => chosen ?? m.beat.who ?? null
function place(l: Layout, x: number, y: number): Place { const k = camera.k; return { x: (x - camera.x) * k + l.W / 2, y: (y - camera.y) * k + l.H / 2 } }

function windowAt(l: Layout, m: Moment): Rect {
  const large = fore.value, head = l.wide ? 38 : 30
  if (l.wide) {
    const both = clamp(view.value * 2), from = l.trunk + l.outer + lerp(l.paper / 2, 44, both) + 26, right = l.W - l.pad, small = Math.min(right - from, lerp(500, 660, both)), big = right - (l.pad + l.outer * 2 + l.paper + 30), w = Math.max(0, lerp(small, big, large)), top = lerp(84, 66, both * (1 - large))
    const h = Math.max(0, Math.min(w / 1.6, l.ground - top - head - 52)), y = lerp(lerp(clamp((l.ground - h - head) / 2 - 10, 80, 999), top, both), 84, large); return { x: right - w - (1 - large) * Math.max(0, (right - from - small) / 2), y, w, h: h + head }
  }
  const top = above.offsetTop + above.offsetHeight + 12, h = Math.max(0, Math.min(l.ground - top - (view.value < 0.4 ? l.tall * CROWN + 6 : 16) - head, (l.W - 32) / 1.45)), w = Math.min(l.W - 32, Math.max(h * 1.6, l.W - 32)); void m
  return { x: (l.W - w) / 2, y: top, w, h: h + head }
}
function drawWindow(l: Layout, m: Moment, r: Rect): void {
  const who = looking(m), inWish = m.beat.run === 'wish' && (chosen === null || chosen === 'iona'), moved = m.beat.run === 'update' && doneOf(m, 'switch') > 0.4, head = l.wide ? 38 : 30
  let what: Shown, name: string, colour: Whose = who ?? 'everyone'
  if (m.beat.id === 'asks' && chosen === null) { what = { kind: 'pair', who: 'mira' }; name = 'Toma is asked about Mira’s wish'; colour = 'mira' }
  else if (inWish) {
    const block = [[64, 428, 196, 48], [312, 492, 904, 400]], own = [[64, 285, 196, 48], [312, 350, 904, 460]]
    if (m.index < indexOf('try')) { what = { kind: 'page', who: 'everyone', when: 'before' }; name = 'The normal app, as Toma sees it'; colour = 'everyone' }
    else if (m.beat.id === 'try' && m.t < 0.4) { what = { kind: 'picture', file: '01-parent-1-ready', alt: 'Our page “Your wish is ready to try”, with what the AI decided', wish: [], near: { x: 290, y: 60, phone: [340, 70], across: 1190 } }; name = 'Iona’s wish is ready' }
    else if (m.beat.id === 'try') { what = { kind: 'picture', file: '02-parent-1-tries', alt: 'Iona tries the version with the new page “This week”', wish: block, near: { x: 44, y: 200, phone: [296, 372], across: 1190 } }; name = 'Iona tries it' }
    else { what = { kind: 'picture', file: '04-parent-1-own', alt: 'Iona’s own version, with the new page “This week”', wish: own, near: { x: 44, y: 60, phone: [296, 230], across: 1190 } }; name = 'Iona’s app' }
  } else {
    const which = when ?? (moved ? 'after' : 'before'); what = { kind: 'page', who: who ?? (moved ? 'mira' : 'everyone'), when: which }; if (!who && moved) colour = 'mira'
    const w = who ?? (moved ? 'mira' : null); name = w ? `${NAMES[w]}’s app` : 'The normal app, as Toma sees it'; name += which === 'after' && w !== 'cai' ? ', release 2' : ', release 1'
  }
  above.style.width = l.wide && fore.value > 0.5 && l.ground > l.H * 0.62 ? `${Math.max(l.textW, r.x - l.pad - 26)}px` : ''
  shown.show(what); say(whoseApp, name); app.style.setProperty('--whose', WHOSE[colour]); shown.fit(r.w, Math.max(fore.value, l.wide ? clamp(view.value * 2) : 0))
  whens.hidden = !(moved && (l.wide ? fore.value > 0.5 : true)); for (const b of whens.querySelectorAll('button')) b.setAttribute('aria-pressed', String((when ?? 'after') === b.value))
  // On a phone there is room for the window or for what is behind it.
  const seen = (l.wide ? clamp((l.ground - 200) / 90) : clamp(1 - view.value * 4)) * (1 - into.value); app.style.transform = `translate(${r.x}px, ${r.y}px)`; app.style.width = `${r.w}px`; app.style.height = `${r.h}px`; app.style.opacity = String(seen); app.style.visibility = seen > 0.01 && r.h > head + 30 ? 'visible' : 'hidden'
}

function drawStrips(l: Layout, m: Moment, hung: ReturnType<typeof drawTree>['hung'], seen: number): void {
  const inWish = m.beat.run === 'wish', small = l.ground < l.H * 0.62 || !l.wide || (m.index > 0 && l.ground < 560), focus = m.beat.id === 'asks' ? chosen ?? 'mira' : looking(m)
  for (const who of PEOPLE) {
    const { b, words, rest, how } = strips[who], up = growth(m, who).up, there = inWish ? who === 'iona' : hung[who].grown > 0.75, sentence = inWish && who === 'iona' ? wish.sentence : update.people[who].sentence
    // The first wish is written beside the button. Then it is pinned to the trunk, and in the end it hangs from the branch that has grown for it.
    const start = inWish ? 1 - ease((m.p - indexOf('red')) * 5) : 0, pinned = inWish ? 1 - ease(doneOf(m, 'keep') * 1.5) : 0
    const written = m.index === 0 ? clamp(m.t * 1.35) : 1, open = !small || start > 0.3
    const width = start > 0.3 ? Math.min(l.wide ? 250 : small && l.ground < l.H * 0.62 ? 300 : 210, l.textW) : open ? (small ? 150 : l.paper) : l.wide ? 86 : 62; b.style.width = `${width}px`; b.classList.toggle('folded', !open); b.classList.toggle('large', start > 0.3 && !small); const asks = m.beat.id === 'asks', asked_ = asks && update.people[who].asked_the_owner, told = asks || (!inWish && doneOf(m, 'switch') > 0.5); b.classList.toggle('told', told); b.classList.toggle('short', told && who !== focus); say(how, asks ? (asked_ ? 'looks different' : '') : HOW[update.people[who].how] ?? '')
    // What isn't written yet has its room already, so that nothing under the strip moves while somebody writes.
    const till = Math.ceil(sentence.length * written); say(words, sentence.slice(0, till)); say(rest, sentence.slice(till))
    const tipAt = hung[who].at, hang = { x: tipAt.x, y: tipAt.y + hung[who].line }, nail = { x: l.trunk + 2, y: l.ground - l.tall * 0.4 }, desk = { x: l.pad + width / 2 + 3, y: above.offsetTop + see.offsetTop + see.offsetHeight + (small ? 12 : 24) }
    let x = lerp(hang.x, nail.x, pinned), y = lerp(hang.y, nail.y, pinned); x = lerp(x, desk.x, start); y = lerp(y, desk.y, start)
    const tilt = { mira: -2.4, iona: 1.7, cai: -1.7, elia: 2.3 }[who] + Math.sin(up * Math.PI * 3) * 7 * (1 - up); b.style.transform = `translate(${x.toFixed(1)}px, ${y.toFixed(1)}px) translateX(-50%) rotate(${tilt.toFixed(2)}deg)`
    const o = there ? (start > 0.3 ? 1 : seen) : 0; b.style.opacity = String(o); b.style.visibility = o > 0.02 ? 'visible' : 'hidden'; b.style.zIndex = who === focus ? '3' : who === 'mira' || who === 'cai' ? '2' : '1'; b.setAttribute('aria-pressed', String(!inWish && focus === who))
  }
}

function drawWords(l: Layout, m: Moment): void {
  const first = m.index === 0, waits = !!m.beat.turn && (player.auto ? m.t > 0.55 : !player.playing && (m.t > 0.88 || first)), high = l.ground < (l.wide ? 210 : 170)
  title.hidden = !first || l.ground < l.H * 0.6; above.classList.toggle('tight', l.ground < l.H * 0.62); above.classList.toggle('low', l.wide && l.ground < 560 && !first); below.classList.toggle('tight', l.wide && l.H - l.ground < 420); say(see, m.beat.see); say(behind, m.beat.behind); see.classList.toggle('lead', first)
  // The first button keeps its room while it can't be seen, or the window below would move up under the strip.
  turn.hidden = !waits && !(first && turn.parentElement === above); turn.classList.toggle('later', !waits); if (m.beat.turn) say(turn, m.beat.turn); turn.style.marginTop = first && turn.parentElement === above ? `${strips.iona.b.offsetHeight + (l.ground < l.H * 0.62 ? (l.wide ? 24 : 16) : l.wide ? 52 : 24)}px` : ''; turn.classList.toggle('soon', player.auto && player.playing)
  const alone = !l.wide && m.beat.focus === 'tests', now = testNow(m); say(testSays, now); testSays.hidden = !alone || now === ''
  above.style.opacity = String((high ? 0 : 1) * (1 - into.value)); above.style.visibility = high || into.value > 0.98 ? 'hidden' : 'visible'
  const dark = clamp((l.H - l.ground - 90) / 120); below.style.opacity = String(dark * (1 - into.value)); below.style.visibility = dark > 0.02 && into.value < 0.98 ? 'visible' : 'hidden'; below.style.transform = `translateY(${l.server + (l.wide ? l.band + 18 : -76)}px)`
  // Behind it, the button of the visitor's turn stands under the lower sentence.
  if ((high || (!l.wide && !first && l.ground < l.H * 0.62)) && waits && into.value < 0.5) below.append(turn); else if (turn.parentElement !== above) above.append(turn)
  // On a phone in "Both" it stands on the ground line, because the room below is for the machines.
  below.classList.toggle('small', l.short && !high)
  for (const [e, y, words] of [[serverName, l.server, 'Our server'], [doorName, l.door, 'Doorman'], [dataName, l.data - 2, 'The data']] as const) { say(e, words); set(e, { x: l.pad, y: e === dataName ? y + 6 : y + l.band / 2 + 5.5, opacity: l.wide ? dark : 0 }) }
}
function drawDoors(l: Layout, m: Moment): void {
  const dark = clamp((l.H - l.ground - 200) / 120), live = l.wide || tests.target < 0.5, inUpdate = m.beat.run === 'update', five = m.beat.step === 'Compare' && m.beat.who !== 'cai' && m.beat.who !== undefined
  const where: Record<Zone, [number, number, boolean]> = { server: [l.wide ? l.pad + 122 : 10, l.server + l.band / 2, live && (l.wide || below.offsetHeight < 74)], doorman: [l.wide ? l.pad + 122 : 10, l.door + l.band / 2, live], snapshot: [l.snapshot.x - 46, l.data + l.drum + 46, inUpdate && l.wide && l.H - l.ground > 560 && doneOf(m, 'copy') > 0.6 && m.index < indexOf('switch')], five: l.wide ? [Math.min(l.test(0) - l.testW / 2 + testNow(m).length * 8.1 + 14, l.W - 104), l.server + l.band + 21, five && testNow(m) !== ''] : [l.W - l.pad - 100, below.offsetTop + l.server - 76 + testSays.offsetTop + testSays.offsetHeight / 2, five], switch: [l.wide ? l.store.x + l.drum * 1.25 + 12 : l.W - 110, l.data, m.beat.step === 'Switch'] }
  for (const z of Object.keys(where) as Zone[]) { const [x, y, there] = where[z], o = there ? dark * (1 - into.value * 1.5) : 0, b = doors[z]; b.style.transform = `translate(${x.toFixed(1)}px, ${y.toFixed(1)}px) translateY(-50%)`; b.style.opacity = String(clamp(o)); b.style.visibility = o > 0.05 ? 'visible' : 'hidden' }
}

function enter(z: Zone): void { player.pause(); zone = z; zoneStep = 0; const p = PARTS[z].p; if (z === 'doorman' || z === 'server') { if (player.moment.beat.run === 'wish' || player.moment.beat.focus === 'tests') player.seek(p) } else player.seek(p); if (view.target < 0.9) toView(1); chosen = null; into.to(1); tellZone(); zoomBox.hidden = false; el('zoom-next', HTMLButtonElement).focus({ preventScroll: true }) }
function leave(): void { into.to(0); zoomBox.hidden = true; if (zone) { doors[zone].style.visibility = 'visible'; doors[zone].focus({ preventScroll: true }) } touch() }
function tellZone(): void {
  if (!zone) return
  const z = PARTS[zone], step = z.steps[zoneStep]!; say(zoomTitle, z.title); say(zoomSays, step.says); zoomCode.href = REPO + z.code; zoomRaw.href = REPO + (step.raw ?? z.raw); zoomDots.replaceChildren(...z.steps.map((_, i) => { const d = document.createElement('i'); if (i === zoneStep) d.className = 'now'; return d })); zoomDots.setAttribute('aria-label', `Step ${zoneStep + 1} of ${z.steps.length}`)
  el('zoom-back', HTMLButtonElement).disabled = zoneStep === 0; say(el('zoom-next', HTMLButtonElement), zoneStep === z.steps.length - 1 ? 'Back out' : 'Next'); touch()
}

/** Nobody presses "play" on a page that they don't know yet: after two seconds the story begins by itself, and it stops at the first touch. */
function softly(): void {
  const begin = window.setTimeout(() => { if (resting && !document.hidden) { player.auto = true; player.play() } }, 2000)
  const stop = (e: Event): void => {
    window.clearTimeout(begin); removeEventListener('pointerdown', stop, true); removeEventListener('keydown', stop, true)
    if (!player.auto) return
    player.auto = false
    // The button that says "Pause" does it by itself.
    if (!(e.target instanceof Node && play.contains(e.target) && (e.type === 'pointerdown' || ['Enter', ' '].includes((e as KeyboardEvent).key)))) player.pause()
  }
  addEventListener('pointerdown', stop, true); addEventListener('keydown', stop, true)
}
let asked = 0, was = 0, clock = 0, resting = true
function ask(): void { if (!asked) asked = requestAnimationFrame(frame) }
function frame(now: number): void {
  asked = 0; const dt = Math.min(0.05, (now - was) / 1000 || 0); was = now
  const awake = !calm.matches && !document.hidden && resting; if (awake) clock += dt
  if (awake || dirty) { dirty = false; paint() }
  if (awake) ask()
}
function paint(): void {
  if (!W) return
  const m = player.moment, started = m.index > 0, inSee = clamp(1 - view.target * 4)
  tests.to(zone === 'five' && into.target ? 1 : (zone === 'doorman' || zone === 'server' || zone === 'switch') && into.target ? 0 : m.beat.focus === 'tests' ? 1 : 0)
  fore.to(started && inSee > 0.5 ? 1 : 0)
  const l = layoutOf(W, H, view.value, tests.value, fore.value * (1 - clamp(view.value * 2))), z = zone ? PARTS[zone] : null, e = ease(into.value), aim = z ? z.at(l) : { x: W / 2, y: H / 2 }, k = z ? lerp(1, l.wide ? z.scale : zone === 'five' ? 1 : 1.2, e) : 1
  // The camera goes into a part, and leaves room for the words on the left, or above on a phone.
  camera = { k, x: lerp(W / 2, aim.x - (l.wide ? (l.pad + l.textW) / 2 / k : 0), e), y: lerp(H / 2, aim.y - (l.wide ? 0 : zoomBox.offsetHeight / 2 / k), e) }
  const seen = clamp((H - l.ground - 60) / 140), person = lit && isPerson(lit) ? lit : null, dpr = Math.min(2, devicePixelRatio || 1)
  drawWords(l, m); const win = windowAt(l, m); drawWindow(l, m, win)
  const step = into.value > 0.4 && z ? z.steps[zoneStep] : undefined, who = looking(m)
  const roots = room.draw(l, m, tests.value, seen, lit, { whose: m.beat.run === 'wish' && m.index < indexOf('try') ? 'everyone' : who ?? (doneOf(m, 'switch') > 0.4 ? 'mira' : 'everyone'), at: win }, clamp(view.value * 2), testNow(m))
  if (step && Array.isArray(step.lit)) { const on = step.lit; for (const t of roots.tests) if (!on.includes(t.n)) t.dim *= 0.25 }
  g.setTransform(dpr, 0, 0, dpr, 0, 0); g.clearRect(0, 0, W, H); g.setTransform(dpr * k, 0, 0, dpr * k, dpr * (W / 2 - camera.x * k), dpr * (H / 2 - camera.y * k))
  const sky = l.wide ? clamp((l.ground - 130) / 110) : clamp((l.ground - 120) / 90); const paper = l.wide ? sky : clamp((l.ground - (l.short ? l.H * 0.42 : 215)) / 25), tree = sky > 0.01 ? drawTree(g, l, m, clock, pointer, person, sky, l.short ? 1 - paper : 0) : null
  drawRoots(g, l, m, roots, tree?.trunkW ?? 20, seen, person, clock, tests.value)
  const t = `translate(${(W / 2 - camera.x * k).toFixed(2)} ${(H / 2 - camera.y * k).toFixed(2)}) scale(${k.toFixed(4)})`; set(world, { transform: t }); set(worldOver, { transform: t })
  // On a phone in "Both" the strips would hang into the earth. Their first letters are at the branches, and the machines below have the names.
  if (tree) drawStrips(l, m, tree.hung, paper * (1 - into.value)); else for (const who of PEOPLE) strips[who].b.style.visibility = 'hidden'
  drawDoors(l, m)
  svg.classList.toggle('stepping', !!step); for (const [i, name] of (['store', 'snapshot', 'live'] as const).entries()) svg.classList.toggle(`lit-${name}`, step?.lit === name && i >= 0)
  zoomBox.style.opacity = String(clamp(into.value * 2 - 1)); ground.style.transform = `translateY(${l.ground}px)`; ground.style.visibility = into.value > 0.5 ? 'hidden' : 'visible'; const leads = view.target < 0.25 ? 'Look behind it' : view.target > 0.75 ? 'Back to what you see' : 'All of it'; say(ground.firstElementChild!, leads); ground.setAttribute('aria-label', leads); ground.classList.toggle('bare', !l.wide && (view.target === 0.5 || (view.target === 0 && m.beat.run === 'update')))
  document.body.classList.toggle('deep', into.value > 0.4)
  close.hidden = chosen === null
  at.value = String(toLine(m.p)); at.setAttribute('aria-valuetext', `${m.beat.step}. ${m.beat.see}`); steps.querySelectorAll('li').forEach((li, i) => { if (STEPS[i] === m.beat.step) li.setAttribute('aria-current', 'step'); else li.removeAttribute('aria-current') })
  set(playShape, { d: player.playing ? 'M5.5 4h3v12h-3zM11.5 4h3v12h-3z' : 'M6 4v12l10-6z' }); play.setAttribute('aria-label', player.playing ? 'Pause' : 'Play')
  const run = m.beat.run === 'wish' ? wish : update; say(originRun, `Replay of ${m.beat.run === 'wish' ? 'a stored run' : 'a second stored run'} on virtax ${run.virtax}, ${run.date.slice(8, 10)} December 2026. The people were test programs.`); origin.classList.toggle('second', m.beat.run === 'update')
}

/* The time line: how many machines run, by whose they are. It is the ledger's order and not a time. */
const share = BEATS.reduce((a, b) => a + b.seconds, 0), begins = BEATS.map((_, i) => BEATS.slice(0, i).reduce((a, b) => a + b.seconds, 0) / share)
const toLine = (p: number): number => { const m = momentAt(p); return begins[m.index]! + m.t * m.beat.seconds / share }
const toStory = (x: number): number => { const i = Math.max(0, begins.findLastIndex((b) => b <= x)); return i + clamp((x - begins[i]!) * share / BEATS[i]!.seconds, 0, 0.999) }
{
  const n = 240, order: Whose[] = ['database', 'everyone', 'mira', 'iona', 'cai', 'elia'], paths = new Map(order.map((w) => [w, '']))
  for (let i = 0; i < n; i++) { const counts = new Map<Whose, number>(); for (const a of alive(momentAt(toStory((i + 0.5) / n)))) if (a.out === 0) { const k = a.machine.what === 'database' ? 'database' : a.machine.whose; counts.set(k, (counts.get(k) ?? 0) + 1) } let y = 38; for (const w of order) { const h = (counts.get(w) ?? 0) * 2; if (h) { y -= h; paths.set(w, `${paths.get(w)}M${i * 4} ${y}h2.6v${h}h-2.6z`) } } }
  set(core, { viewBox: '0 0 960 38', preserveAspectRatio: 'none' }); core.replaceChildren(...order.map((w) => s('path', { d: paths.get(w)!, fill: WHOSE[w] })))
  for (const step of STEPS) { const b = begins[BEATS.findIndex((x) => x.step === step)]!, li = document.createElement('li'); li.textContent = step; if (b > 0.75) li.style.right = `${Math.max(0, (1 - b) * 100 - 6)}%`; else li.style.left = `${b * 100}%`; steps.append(li) }
}
at.addEventListener('input', () => { player.pause(); player.seek(toStory(Number(at.value))) })
turn.addEventListener('click', () => { chosen = null; when = null; player.turn() })
play.addEventListener('click', () => { if (into.target) leave(); if (player.playing) player.pause(); else player.play() })
el('next', HTMLButtonElement).addEventListener('click', () => { if (into.target) leave(); player.step(1) }); el('back', HTMLButtonElement).addEventListener('click', () => { if (into.target) leave(); player.step(-1) })
el('zoom-next', HTMLButtonElement).addEventListener('click', () => { if (zone && zoneStep < PARTS[zone].steps.length - 1) { zoneStep++; tellZone() } else leave() }); el('zoom-back', HTMLButtonElement).addEventListener('click', () => { zoneStep = Math.max(0, zoneStep - 1); tellZone() }); el('zoom-out', HTMLButtonElement).addEventListener('click', leave)
addEventListener('keydown', (e) => { if (e.key === 'Escape') { if (into.target) leave(); else if (chosen) { chosen = null; touch() } } })
for (const b of whens.querySelectorAll('button')) b.addEventListener('click', () => { when = b.value === 'before' ? 'before' : 'after'; touch() })
close.addEventListener('click', () => { chosen = null; when = null; touch() })
const radios = [...document.querySelectorAll<HTMLInputElement>('input[name=view]')], VIEW: Record<string, number> = { see: 0, both: 0.5, behind: 1 }
function toView(v: number, atOnce = false): void { view.to(v, atOnce); for (const r of radios) r.checked = Math.abs((VIEW[r.value] ?? 0) - v) < 0.01; touch() }
for (const r of radios) r.addEventListener('change', () => { if (into.target) leave(); toView(VIEW[r.value] ?? 0) })
let dragged = false
ground.addEventListener('pointerdown', (e) => {
  dragged = false; ground.setPointerCapture(e.pointerId); const from = e.clientY, start = view.value
  const move = (f: PointerEvent): void => { if (Math.abs(f.clientY - from) > 5) dragged = true; if (dragged) view.to(clamp(start - (f.clientY - from) / (H - 150)), true) }
  const up = (): void => { ground.removeEventListener('pointermove', move); if (dragged) { const v = view.value; toView(v < 0.25 ? 0 : v < 0.75 ? 0.5 : 1) } }
  ground.addEventListener('pointermove', move); ground.addEventListener('pointerup', up, { once: true }); ground.addEventListener('pointercancel', up, { once: true })
})
ground.addEventListener('click', () => { if (dragged) { dragged = false; return } toView(view.target > 0.75 ? 0 : view.target > 0.25 ? 1 : 0.5) })
stage.addEventListener('pointermove', (e) => { if (e.pointerType === 'mouse') { const r = stage.getBoundingClientRect(); pointer = { x: e.clientX - r.left, y: e.clientY - r.top } } }); stage.addEventListener('pointerleave', () => { pointer = null })
new ResizeObserver(() => { const r = stage.getBoundingClientRect(), d = Math.min(2, devicePixelRatio || 1); W = r.width; H = r.height; ink.width = Math.round(W * d); ink.height = Math.round(H * d); paint() }).observe(stage)
new IntersectionObserver(([e]) => { resting = !!e?.isIntersecting; document.body.classList.toggle('further', !resting); if (!resting && player.playing) player.pause(); touch() }).observe(stage); document.addEventListener('visibilitychange', touch); calm.addEventListener('change', touch)
void document.fonts.ready.then(touch); player.on(touch)
// The film and the tests go to a place in the story with this.
addEventListener('go', (e) => { const p = Number((e as CustomEvent).detail); if (Number.isFinite(p)) { player.pause(); player.seek(p) } })
// The address can hold a place, so that a moment can be shared and photographed: #p=8.5&view=both&into=five&step=3&who=mira
const hash = new URLSearchParams(location.hash.slice(1)), p = Number(hash.get('p')), v = hash.get('view'), i = hash.get('into'), w = hash.get('who')
if (v !== null && v in VIEW) toView(VIEW[v]!, true)
if (hash.has('p') && Number.isFinite(p)) { player.seek(Math.min(p, LAST)); const f = player.moment.beat.focus === 'tests' ? 1 : 0; tests.to(f, true); fore.to(player.moment.index > 0 && view.target < 0.2 ? 1 : 0, true) } else if (calm.matches) player.seek(0.92); else { player.seek(0.8); softly() }
if (w !== null && (PEOPLE as string[]).includes(w)) chosen = w as Who
if (i !== null && i in PARTS) { enter(i as Zone); zoneStep = clamp(Number(hash.get('step') ?? 0), 0, PARTS[i as Zone].steps.length - 1); into.to(1, true); tests.to(i === 'five' ? 1 : 0, true); tellZone() }
ask()
