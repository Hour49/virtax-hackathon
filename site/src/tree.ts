import { BEATS, PEOPLE, clamp, doneOf, ease, lerp, update, type Moment, type Who } from './story'
import { ORDER, type Layout, type Place } from './layout'
import { chance, crooked, leaf, limb, mix, type Curve } from './draw'
import { BARK, LEAVES, SKY } from './colours'

/** The crown, once for all sizes: places are parts of the tree's height, seen from the top of the trunk. */
type Twig = { c: Curve; w0: number; w1: number; seed: number }
type Blade = { x: number; y: number; angle: number; size: number; shade: number; late: number }
const twigs: Twig[] = [], blades: Blade[] = []
{
  const any = chance(20261228)
  const grow = (x: number, y: number, angle: number, long: number, wide: number, deep: number): void => {
    const bend = (any() - 0.5) * 0.7, end = { x: x + Math.sin(angle + bend) * long, y: y - Math.cos(angle + bend) * long }, a = { x: x + Math.sin(angle) * long * 0.36, y: y - Math.cos(angle) * long * 0.36 }
    const c: Curve = [{ x, y }, a, { x: lerp(a.x, end.x, 0.55) + (any() - 0.5) * long * 0.16, y: lerp(a.y, end.y, 0.55) }, end]
    twigs.push({ c, w0: wide, w1: wide * 0.58, seed: any() * 9 })
    const out = Math.atan2(end.x - a.x, a.y - end.y)
    if (deep >= 1) for (let u = deep === 1 ? 0.6 : 0.24; u <= 1.01; u += 0.15 + any() * 0.09) { const p = crooked(c, Math.min(1, u), 0, 0), side = any() < 0.5 ? -1 : 1; blades.push({ x: p.x, y: p.y, angle: out + side * (0.35 + any() * 1.1), size: 0.00195 * (0.75 + any() * 0.6), shade: Math.floor(any() * 4), late: any() }) }
    if (deep < 3) { const n = deep === 0 ? 3 : any() < 0.55 ? 3 : 2; for (let i = 0; i < n; i++) grow(end.x, end.y, out + (i - (n - 1) / 2) * (0.55 + any() * 0.3) + (any() - 0.5) * 0.3, long * (0.62 + any() * 0.2), wide * 0.56, deep + 1) }
  }
  grow(-0.004, 0.02, -1.02, 0.15, 0.036, 0); grow(0.002, 0, -0.33, 0.135, 0.034, 0); grow(0.004, 0.012, 0.42, 0.15, 0.036, 0); grow(0.006, 0.035, 1.12, 0.14, 0.032, 0)
}

export type Hung = { at: Place; grown: number }
export type Tree = { hung: Record<Who, Hung>; height: number; trunkW: number }
const outer = (w: Who): boolean => w === 'mira' || w === 'elia'
/** How far each wish's branch has grown, and how far it has moved up to release 2. */
export function growth(m: Moment, who: Who): { grown: number; up: number; sketch: number } {
  const inWish = m.beat.run === 'wish'
  const grown = inWish ? (who === 'iona' ? ease(doneOf(m, 'keep') * 1.5) : 0) : who === 'iona' ? 1 : ease(doneOf(m, 'four') * 1.9 - (outer(who) ? 0.35 : 0))
  const up = inWish || !update.people[who].came ? 0 : ease(doneOf(m, 'switch') * 2.4)
  const sketch = inWish ? (who === 'iona' && grown < 0.05 ? ease((doneOf(m, 'red') + doneOf(m, 'green')) / 2) : 0) : up > 0.02 || doneOf(m, 'switch') > 0.3 ? 0 : Math.max(0, ...BEATS.filter((b) => b.step === 'Compare' && b.who === who).map((b) => ease(doneOf(m, b.id) * 1.4)))
  return { grown, up, sketch }
}

/** Draws what is above the ground, and says where the wishes hang. `t` is the time for the sway, `pointer` pushes the leaves aside. */
export function drawTree(g: CanvasRenderingContext2D, l: Layout, m: Moment, t: number, pointer: Place | null, lit: Who | null, seen: number): Tree {
  g.globalAlpha = seen
  const h = l.tall, x = l.trunk, foot = l.ground + 2, k = h / 560, second = m.beat.run === 'wish' ? 0 : ease(doneOf(m, 'copy') * 1.4), trunkW = clamp(50 * k, 13, 50)
  const y1 = foot - h * 0.3, y2 = foot - h * 0.5, top = { x: x + 3 * k, y: foot - h * lerp(0.56, 0.66, second) }, size = h * lerp(1, 0.92, second)
  const sway = (y: number): number => { const up = clamp((foot - y) / h); return (Math.sin(t * 0.9) * 3.2 + Math.sin(t * 2.1 + y * 0.012) * 1.5) * up * up * k }
  const stem: Curve = [{ x: x - 2 * k, y: foot + 4 }, { x: x - 20 * k, y: lerp(foot, top.y, 0.36) }, { x: x + 19 * k, y: lerp(foot, top.y, 0.7) }, { x: top.x + sway(top.y), y: top.y }]
  const lay = (p: Place): Place => { const q = { x: top.x + p.x * size, y: top.y + p.y * size }; return { x: q.x + sway(q.y), y: q.y } }
  const back = (q: Twig): void => limb(g, q.c.map(lay) as Curve, q.w0 * size, Math.max(1, q.w1 * size), q.seed, 2.5 * k)
  g.fillStyle = BARK; twigs.forEach(back)
  const press = 70 * clamp(k * 1.2, 0.5, 1), blow = (px: number, py: number, angle: number, s: number, shade: number): void => {
    let a = angle + Math.sin(t * 1.7 + px * 0.05 + py * 0.03) * 0.09, dx = 0, dy = 0
    if (pointer) { const rx = px - pointer.x, ry = py - pointer.y, d = Math.hypot(rx, ry); if (d < press) { const f = (1 - d / press) ** 2; dx = rx / (d || 1) * f * 26; dy = ry / (d || 1) * f * 26; a += Math.sign(rx || 1) * f * 1.3 } }
    g.fillStyle = LEAVES[shade % 4]!; leaf(g, px + dx, py + dy, a, s)
  }
  for (const b of blades) { const p = lay(b); blow(p.x, p.y, b.angle, b.size * size, b.shade) }
  // The trunk, wider at its foot, where it goes on as roots.
  g.fillStyle = BARK; limb(g, stem, trunkW * 1.12, trunkW * 0.62, 1.4, 5 * k)
  g.beginPath(); g.moveTo(x - trunkW * 1.35, foot + 3); g.quadraticCurveTo(x - trunkW * 0.55, foot - 8 * k, x - trunkW * 0.4, foot - 96 * k); g.lineTo(x + trunkW * 0.2, foot - 96 * k); g.quadraticCurveTo(x + trunkW * 0.5, foot - 8 * k, x + trunkW * 1.25, foot + 3); g.fill()
  // One ring for each release.
  g.lineCap = 'round'; g.strokeStyle = SKY; g.lineWidth = clamp(4 * k, 2, 4)
  for (const [y, shown] of [[y1 + 40 * k, 1], [y2 + 44 * k, second]] as const) { g.globalAlpha = seen * shown; const u = (foot - y) / (foot - top.y), at = crooked(stem, u, 1.4, 5 * k), w = trunkW * lerp(1.12, 0.62, u) * 0.36; g.beginPath(); g.moveTo(at.x - w, y); g.quadraticCurveTo(at.x, y + 4 * k, at.x + w, y); g.stroke() }
  g.globalAlpha = seen
  const hung = {} as Record<Who, Hung>
  PEOPLE.forEach((who, n) => {
    const { grown, up, sketch } = growth(m, who), tx = x + (ORDER.indexOf(who) - 2) * l.spread, dir = Math.sign(tx - x), far = outer(who)
    const curve = (from: number): Curve => { const b = from + (far ? 22 : 0) * k, y = b - (far ? 26 : 96) * k; return [{ x: x + dir * trunkW * 0.12, y: b + 10 * k }, { x: lerp(x, tx, 0.36), y: b - 2 * k }, { x: lerp(x, tx, 0.6), y: y - (far ? 34 : 16) * k }, { x: tx + sway(y), y }] }
    if (sketch > 0.02) {
      const s = curve(m.beat.run === 'wish' ? y1 : y2); g.setLineDash([1, 7]); g.lineWidth = 3; g.strokeStyle = who === 'cai' && doneOf(m, 'cai') > 0.55 ? '#b8301c' : BARK
      g.beginPath(); for (let i = 0; i <= 16; i++) { const p = crooked(s, i / 16 * sketch, n, 4 * k); if (i) g.lineTo(p.x, p.y); else g.moveTo(p.x, p.y) } g.stroke(); g.setLineDash([])
    }
    const c = curve(lerp(y1, y2, up)), any = chance(77 + n * 13)
    g.fillStyle = lit && lit !== who ? mix(BARK, SKY, 0.35) : BARK; limb(g, c, trunkW * (far ? 0.5 : 0.44), 5 * k + 1.5, n * 2.1, 7 * k, grown)
    for (let i = 0; i < 11; i++) { const u = 0.3 + i * 0.07 + any() * 0.03, side = any() < 0.5 ? -1 : 1, a = dir * 1.2 + side * (0.5 + any() * 0.9), s = (0.85 + any() * 0.5) * k * clamp((grown - u) * 7), shade = Math.floor(any() * 4); if (s > 0.03) { const p = crooked(c, u, n * 2.1, 7 * k); blow(p.x, p.y, a, s, shade) } }
    hung[who] = { at: crooked(c, Math.max(grown, 0.02), n * 2.1, 7 * k), grown }
  })
  g.globalAlpha = 1
  return { hung, height: h, trunkW }
}
