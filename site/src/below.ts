import data from './below.json'
import { clamp, ease, lerp } from './story'
import { crooked, limb, type Curve } from './draw'
import { BAND, DEEP, EARTH, FAILED, ON_EARTH, QUIET, WHOSE } from './colours'
import { find, say } from './dom'
import { ATTACKS, WALLS } from './walls'
import { OKAY, OKAY_IS_IN } from './phases'

const REPO = 'https://github.com/Hour49/virtax-hackathon/blob/main/'
const el = <T extends Element>(id: string, kind: { new (): T }): T => find(`#${id}`, kind)
const calm = matchMedia('(prefers-reduced-motion: reduce)')

/** A canvas that is drawn while it is in view and something in it moves. `now` goes up in seconds from the last beginning. */
class Field {
  readonly g: CanvasRenderingContext2D; W = 0; H = 0; now = 0; seen = false
  #last = 0; #asked = 0; #until = 0
  constructor(private readonly at: HTMLCanvasElement, private readonly draw: () => void, private readonly first: () => void) {
    this.g = at.getContext('2d')!
    new ResizeObserver(() => { const r = at.getBoundingClientRect(), d = Math.min(2, devicePixelRatio || 1); this.W = r.width; this.H = r.height; at.width = Math.round(r.width * d); at.height = Math.round(r.height * d); this.ask() }).observe(at)
    new IntersectionObserver(([e]) => { if (e?.isIntersecting && !this.seen) { this.seen = true; this.first() } }, { threshold: 0.35 }).observe(at)
  }
  /** Begins anew and goes on for so many seconds. With reduced motion it shows the end at once. */
  run(seconds: number): void { this.now = calm.matches ? seconds : 0; this.#until = seconds; this.#last = performance.now(); this.ask() }
  ask(): void { if (!this.#asked) this.#asked = requestAnimationFrame((t) => this.#frame(t)) }
  #frame(t: number): void {
    this.#asked = 0; if (this.now < this.#until) this.now = Math.min(this.#until, this.now + Math.max(0, Math.min(0.05, (t - this.#last) / 1000))); this.#last = t
    const d = Math.min(2, devicePixelRatio || 1); this.g.setTransform(d, 0, 0, d, 0, 0); this.g.clearRect(0, 0, this.W, this.H); if (this.W) this.draw()
    if (this.now < this.#until) this.ask()
  }
}
function band(g: CanvasRenderingContext2D, W: number, y: number, h: number): void {
  g.fillStyle = BAND; g.beginPath(); for (let i = 0; i <= 40; i++) { const x = i / 40 * W, d = Math.sin(i * 0.7 + 2) * 2.2 + Math.sin(i * 1.9) * 1.3; if (i) g.lineTo(x, y + d); else g.moveTo(x, y + d) } for (let i = 40; i >= 0; i--) g.lineTo(i / 40 * W, y + h + Math.sin(i * 0.9 + 2) * 2.4); g.fill()
}
function drum(g: CanvasRenderingContext2D, x: number, y: number, r: number, fill: string): void {
  g.fillStyle = fill; g.beginPath(); g.ellipse(x, y - r * 0.68, r, r * 0.34, 0, Math.PI, 0); g.lineTo(x + r, y + r * 0.68); g.ellipse(x, y + r * 0.68, r, r * 0.34, 0, 0, Math.PI); g.closePath(); g.fill(); g.strokeStyle = EARTH; g.lineWidth = 2.5; g.beginPath(); g.ellipse(x, y - r * 0.68, r, r * 0.34, 0, 0, Math.PI); g.stroke()
}
const words = (g: CanvasRenderingContext2D, text: string, x: number, y: number, size: number, fill: string, align: CanvasTextAlign = 'left'): void => { g.font = `600 ${size}px Familjen, sans-serif`; g.fillStyle = fill; g.textAlign = align; g.fillText(text, x, y) }

/* Safety: each attack is a root that runs against one of the walls. With its defence taken away it grows on to other people's app and data. The two that still work never got there: they end behind the wall, with what they do. */
if (OKAY_IS_IN) {
  const li = document.createElement('li'), d = document.createElement('details'), top = document.createElement('summary'), name = document.createElement('b'), text = document.createElement('p')
  d.setAttribute('name', 'wall'); name.textContent = OKAY.wall; text.textContent = OKAY.text; top.append(name); d.append(top, text); li.append(d); find('.walls', HTMLElement).prepend(li); say(el('safe-title', HTMLElement), OKAY.title)
}
{
  const scenes = ATTACKS, GAP = 1.1, rows = WALLS.map((w) => find(`[data-wall=${w}]`, HTMLDetailsElement)), range = el('attack', HTMLInputElement), off = el('off', HTMLInputElement), said = el('attack-words', HTMLElement), held = el('attack-held', HTMLElement), file = el('attack-file', HTMLAnchorElement)
  let at = 0, opened = 0, closing = false
  const passes = (i: number): boolean => scenes[i]!.state === 'still-works' || (off.checked && scenes[i]!.state === 'stopped')
  const field = new Field(el('attacks', HTMLCanvasElement), () => {
    const { g, W, H, now } = field, edge = W > 600 ? 26 : 10, wall = H * 0.5, thick = W > 600 ? 34 : 26, step = (W - edge * 2) / (scenes.length + GAP * (WALLS.length - 1)), r = W > 600 ? 26 : 20, data_ = { x: W > 600 ? W * 0.3 : r + 6, y: H - r * 1.1 - 6 }
    WALLS.forEach((w, k) => {
      const from = scenes.findIndex((s) => s.wall === w), n = scenes.filter((s) => s.wall === w).length, x = edge + step * (from + GAP * k) - 4, wide = step * n + 8, on = scenes[at]!.wall === w
      g.save(); g.translate(x, 0); band(g, wide, wall, thick); g.restore()
      g.fillStyle = on ? ON_EARTH : QUIET; g.beginPath(); g.arc(x + wide / 2, wall + thick / 2 + 3, W > 600 ? 12 : 9.5, 0, 7); g.fill(); words(g, String(k + (OKAY_IS_IN ? 2 : 1)), x + wide / 2, wall + thick / 2 + (W > 600 ? 8.5 : 7.5), W > 600 ? 16 : 13, EARTH, 'center')
    })
    const order = scenes.map((_, i) => i).filter((i) => i !== at); order.push(at)
    for (const i of order) {
      const s = scenes[i]!, x = edge + step * (i + 0.5 + GAP * WALLS.indexOf(s.wall)), on = i === at, late = (i * 7 % 31) / 31 * 0.7, down = opened ? 1 : ease((now - late) / 0.9), broken = passes(i), was = opened && s.state === 'stopped', start = was ? late * 0.8 : late + 0.85
      const beyond = broken ? (closing || (opened && s.state === 'still-works') ? 1 : ease((now - start) / 0.9)) : was && closing ? 1 - ease((now - late * 0.6) / 0.5) : 0, tint = beyond > 0.02 ? FAILED : on ? ON_EARTH : '#8d96c2', w = on ? (W > 600 ? 7 : 5) : W > 600 ? 3.6 : 2.4
      const c: Curve = [{ x: x + Math.sin(i * 2.3) * step * 0.7, y: -4 }, { x: x - 6, y: wall * 0.35 }, { x: x + 5, y: wall * 0.7 }, { x, y: wall - 2 }]
      g.globalAlpha = on ? 1 : 0.78; g.fillStyle = tint
      if (s.state === 'not-shown') { g.strokeStyle = tint; g.lineWidth = w * 0.7; g.lineCap = 'round'; g.setLineDash([1, w * 1.7]); g.beginPath(); for (let n = 0; n <= 20; n++) { const p = crooked(c, n / 20 * down, i, 5); if (n) g.lineTo(p.x, p.y); else g.moveTo(p.x, p.y) } g.stroke(); g.setLineDash([]) } else limb(g, c, w * 1.3, w, i, 5, down)
      if (beyond > 0.02 && s.does.length) {
        // It ends here, and says what it does. On a phone the second one stands lower, because there is no room beside the first.
        const size = W > 600 ? 17 : 14, low = W <= 600 && s.wall === 'page' ? 58 : 0, y = wall + thick + (W > 600 ? 46 : 24) + low, room = (g.font = `600 ${size}px Familjen, sans-serif`, Math.max(...s.does.map((t) => g.measureText(t).width)) / 2), mid = clamp(x, room, W - room)
        limb(g, [{ x, y: wall - 3 }, { x: x + 5, y: lerp(wall, y, 0.4) }, { x: x - 4, y: lerp(wall, y, 0.75) }, { x, y }], w, w * 0.8, i + 3, 3, beyond)
        g.beginPath(); g.arc(x, y, (on ? 8 : 6) * beyond, 0, 7); g.fill(); g.globalAlpha = clamp(beyond * 2 - 1)
        s.does.forEach((t, n) => words(g, t, mid, y + size + 10 + n * size * 1.2, size, FAILED, 'center')); g.globalAlpha = on ? 1 : 0.78
      } else if (beyond > 0.02) limb(g, [{ x, y: wall - 3 }, { x, y: lerp(wall, data_.y, 0.55) }, { x: lerp(x, data_.x, 0.55), y: lerp(wall, data_.y, 0.8) }, { x: data_.x + (x < data_.x ? -r : r) * 0.8, y: data_.y - r * 0.3 }], w, w * 0.55, i + 3, 6, beyond)
      // The defence of this attack: a bar in the wall, which goes away when it is taken away.
      if (s.state !== 'still-works') { g.globalAlpha = (1 - beyond) * clamp(down * 2 - 1) * (on ? 1 : 0.8); g.fillStyle = s.state === 'not-shown' ? QUIET : ON_EARTH; g.fillRect(x - step * 0.34, wall + 2, step * 0.68, on ? 6 : 4) }
    }
    g.globalAlpha = 1; drum(g, data_.x, data_.y, r, WHOSE.database); if (W > 600) words(g, 'other people’s app and data', data_.x + r + 12, data_.y + 6, 17, ON_EARTH); else ['other people’s', 'app and data'].forEach((t, n) => words(g, t, data_.x + r + 10, data_.y - 3 + n * 17, 14, ON_EARTH))
  }, () => field.run(2.6))
  const tell = (): void => {
    const s = scenes[at]!, open = passes(at); range.value = String(at + 1); range.setAttribute('aria-valuetext', `${at + 1} of ${scenes.length}: ${s.words}`); say(said, s.words); file.href = REPO + s.file
    say(held, `${s.state === 'still-works' ? `Still works: ${s.does.join(' ')}. ${s.by}` : s.state === 'not-shown' ? `${s.by} So we can’t show what stops it.` : off.checked ? `It goes through when this is taken away: ${s.by}.` : `Stopped: ${s.by}.`} ${s.virtax ? 'On virtax.' : 'Without virtax.'}`)
    held.classList.toggle('bad', open); field.ask()
  }
  const go = (i: number): void => { at = (i + scenes.length) % scenes.length; rows[WALLS.indexOf(scenes[at]!.wall)]!.open = true; tell() }
  // Only one wall is open at a time (they share a name). Whoever opens one sees its first attack.
  WALLS.forEach((w, k) => {
    const n = scenes.filter((s) => s.wall === w && s.state === 'still-works').length, row = rows[k]!
    if (n) { const still = document.createElement('small'); still.textContent = n === 1 ? '1 attack still works' : `${n} attacks still work`; row.querySelector('summary')!.append(still) }
    row.addEventListener('toggle', () => { if (row.open && scenes[at]!.wall !== w) { at = scenes.findIndex((s) => s.wall === w); tell() } })
  })
  range.addEventListener('input', () => go(Number(range.value) - 1)); el('attack-next', HTMLButtonElement).addEventListener('click', () => go(at + 1)); el('attack-back', HTMLButtonElement).addEventListener('click', () => go(at - 1))
  off.addEventListener('change', () => { opened = 1; closing = !off.checked; tell(); field.run(2.2) })
  tell()
}

/* The switch: twelve steps on one root, from the old release to the new one. */
{
  const { steps, mark, killed, saves } = data.kill, range = el('place', HTMLInputElement), step = el('kill-step', HTMLElement), said = el('kill-said', HTMLElement)
  const PLAIN: Record<string, string> = { begin: 'It begins', 'hold pages': 'Pages are held', 'pause saves': 'Saves are held', 'write down open yeses': 'Open answers are written down', 'stand still': 'The database stands still', 'take the point': 'virtax takes a snapshot', 'wait for the point': 'The snapshot is ready', 'go on': 'The database goes on', 'change the database': 'The data get their new form', switch: 'The new app becomes live', 'let saves in': 'Saves are let in', 'let pages in and clear up': 'Pages are let in' }
  for (const s of steps) if (!PLAIN[s]) throw new Error(`the step ${s} has no words`)
  let at = mark, dead = false
  const field = new Field(el('switching', HTMLCanvasElement), () => {
    const { g, W, H, now } = field, wide = W > 600, r = wide ? 30 : 20, a = r + 8, b = W - r - 8, y = H * 0.5, c: Curve = [{ x: a, y }, { x: lerp(a, b, 0.3), y: y + H * 0.1 }, { x: lerp(a, b, 0.7), y: y - H * 0.1 }, { x: b, y }], u = (i: number): number => 0.11 + 0.78 * i / (steps.length - 1), forward = at > mark
    const go = u(at), come = ease(now / 1.1), after = ease((now - 2) / 1.2), pulse = !dead ? go : now < 2 ? lerp(0.02, go, come) : lerp(go, forward ? 0.98 : 0.02, after), done = pulse
    g.fillStyle = BAND; limb(g, c, wide ? 13 : 9, wide ? 13 : 9, 1, 8); g.fillStyle = WHOSE.database; limb(g, c, wide ? 13 : 9, wide ? 13 : 9, 1, 8, Math.max(0.03, done))
    steps.forEach((s, i) => {
      const p = crooked(c, u(i), 1, 8), big = i === at, R = big ? (wide ? 12 : 9) : wide ? 7 : 5; g.fillStyle = i <= mark ? ON_EARTH : WHOSE.database; g.beginPath(); g.arc(p.x, p.y, R, 0, 7); g.fill(); g.fillStyle = DEEP; g.beginPath(); g.arc(p.x, p.y, R * 0.55, 0, 7); g.fill()
      if (killed.includes(i)) { g.fillStyle = ON_EARTH; g.fillRect(p.x - 1, p.y + R + 6, 2, wide ? 16 : 10) }
      void s
    })
    const p = crooked(c, clamp(pulse, 0, 1), 1, 8), gone = dead && now > 1.1 && now < 2; g.fillStyle = gone ? FAILED : '#ffffff'; g.beginPath(); g.arc(p.x, p.y, wide ? 8 : 6, 0, 7); g.fill()
    if (gone || (dead && now >= 2)) { const q = crooked(c, go, 1, 8), z = wide ? 13 : 9; g.strokeStyle = FAILED; g.lineWidth = wide ? 5 : 4; g.lineCap = 'round'; g.beginPath(); g.moveTo(q.x - z, q.y - z - 24); g.lineTo(q.x + z, q.y + z - 24); g.moveTo(q.x + z, q.y - z - 24); g.lineTo(q.x - z, q.y + z - 24); g.stroke() }
    words(g, gone ? 'dead' : dead && now >= 2 ? 'started again' : 'our server', clamp(p.x, wide ? 60 : 48, W - (wide ? 60 : 48)), p.y - (wide ? 54 : 46), wide ? 16 : 14, gone ? FAILED : ON_EARTH, 'center')
    drum(g, a, y, r, ON_EARTH); drum(g, b, y, r, WHOSE.database); const size = wide ? 15 : 13; words(g, 'the old app', 2, y + r + 26, size, ON_EARTH); words(g, 'the new app', W - 2, y + r + 26, size, ON_EARTH, 'right')
    // One label for the places that stand side by side.
    for (const [from, to] of killed.reduce<[number, number][]>((all, i) => { const last = all.at(-1); if (last && last[1] === i - 1) last[1] = i; else all.push([i, i]); return all }, [])) { const k = crooked(c, (u(from) + u(to)) / 2, 1, 8); words(g, wide ? 'killed here on virtax' : 'on virtax', k.x, k.y + (wide ? 58 : 66), size, QUIET, 'center') }
  }, () => field.ask())
  const tell = (): void => {
    range.value = String(at + 1); range.setAttribute('aria-valuetext', `Step ${at + 1} of ${steps.length}: ${PLAIN[steps[at]!]!}`); say(step, `${at + 1}. ${PLAIN[steps[at]!]!}`)
    const n = killed.indexOf(at), how = n >= 0 ? `On virtax ${n === 0 ? 'our script had stopped the server first' : 'our script held the database here'}. We counted after the restart: each of ${saves[n]} answered saves was there once.` : 'So it was in our tests with stand-ins.'
    say(said, !dead ? ' ' : at > mark ? `It starts again and goes on. The new app is live. ${how}` : `${at === mark ? 'Killed just before the new app is live. ' : ''}It starts again and goes back. The old app is live, and everybody has the version that they had. ${how}`)
  }
  range.addEventListener('input', () => { at = Number(range.value) - 1; dead = false; tell(); field.run(0.01) })
  el('kill-it', HTMLButtonElement).addEventListener('click', () => { dead = true; field.run(3.3); tell() })
  tell()
}

/* Another app: the page before the wish, and the page with it wiped over it. */
{
  const at = el('any-at', HTMLInputElement), wipe = el('wipe', HTMLElement), [with_, without] = [...wipe.querySelectorAll<HTMLElement>('.tag')] as [HTMLElement, HTMLElement]; let asked = 0
  // Each side says what it shows, as long as there is room for the word on it.
  const show = (n: number): void => { const wide = at.clientWidth, left = wide * n / 100; with_.classList.toggle('away', left < with_.offsetWidth + 20); without.classList.toggle('away', wide - left < without.offsetWidth + 20); at.value = String(n); wipe.style.setProperty('--at', `${n}%`); at.setAttribute('aria-valuetext', n < 5 ? 'before the wish' : n > 95 ? 'with the wish' : `${Math.round(n)} percent of the page with the wish`) }
  at.addEventListener('input', () => { cancelAnimationFrame(asked); show(Number(at.value)) })
  el('any-make', HTMLButtonElement).addEventListener('click', () => {
    // On a phone the page stands under the words, perhaps out of sight.
    wipe.scrollIntoView({ block: 'nearest' }); cancelAnimationFrame(asked); if (calm.matches) return show(100)
    const began = performance.now(), step = (t: number): void => { const u = clamp((t - began) / 1400); show(100 * ease(u)); if (u < 1) asked = requestAnimationFrame(step) }
    asked = requestAnimationFrame(step)
  })
  show(0); new ResizeObserver(() => show(Number(at.value))).observe(wipe)
}

/* The numbers against us: one mark for each thing that was counted. */
{
  const { survived, harmless, rightOnVirtax, right } = data.against, still = data.scenes.filter((s) => s.state === 'still-works').length
  // Two judges counted: right for both, for one of them, for none.
  const judged = ([least, most, of]: number[]): [string, number][] => [['good', least!], ['asked', most! - least!], ['bad', of! - most!]]
  const UNITS: Record<string, [string, number][]> = {
    survived: [['good', survived[0]!], ['bad', survived[1]! - survived[0]!]], harmless: [['bad', harmless[0]!], ['asked', harmless[1]!], ['good', harmless[2]! - harmless[0]! - harmless[1]!]],
    rightOnVirtax: judged(rightOnVirtax), right: judged(right), attacks: [['bad', still], ['good', data.scenes.length - still]],
  }
  for (const e of document.querySelectorAll<HTMLElement>('[data-units]')) for (const [how, n] of UNITS[e.dataset.units!]!) for (let i = 0; i < n; i++) { const u = document.createElement('i'); u.className = how; e.append(u) }
}
