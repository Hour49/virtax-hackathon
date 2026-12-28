import { BEATS, PEOPLE, clamp, doneOf, ease, lerp, update, type Moment, type Who } from './story'
import { type Layout, type Place } from './layout'
import { chance, crooked, leaf, wood, type Curve } from './draw'
import { LINE, WHOSE } from './colours'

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
    if (deep >= 1) for (let u = deep === 1 ? 0.6 : 0.24; u <= 1.01; u += 0.2 + any() * 0.1) { const p = crooked(c, Math.min(1, u), 0, 0), side = any() < 0.5 ? -1 : 1; blades.push({ x: p.x, y: p.y, angle: out + side * (0.35 + any() * 1.1), size: 0.0026 * (0.75 + any() * 0.55), shade: Math.floor(any() * 4), late: any() }) }
    if (deep < 2) { const n = deep === 0 ? 3 : 2; for (let i = 0; i < n; i++) grow(end.x, end.y, out + (i - (n - 1) / 2) * (0.55 + any() * 0.3) + (any() - 0.5) * 0.3, long * (0.62 + any() * 0.2), wide * 0.56, deep + 1) }
  }
  grow(-0.004, 0.03, -1.08, 0.15, 0.03, 0); grow(0.002, 0, -0.36, 0.14, 0.03, 0); grow(0.004, 0.012, 0.44, 0.15, 0.03, 0); grow(0.006, 0.045, 1.16, 0.15, 0.028, 0)
}

export type Hung = { at: Place; grown: number }
export type Tree = { hung: Record<Who, Hung>; height: number; trunkW: number }
const outer = (w: Who): boolean => w === 'mira' || w === 'cai'
/** How far each wish's branch has grown, and how far it has moved up to release 2. */
export function growth(m: Moment, who: Who): { grown: number; up: number; sketch: number } {
  const inWish = m.beat.run === 'wish'
  const grown = inWish ? (who === 'iona' ? ease(doneOf(m, 'keep') * 1.5) : 0) : who === 'iona' ? 1 : ease(doneOf(m, 'four') * 1.9 - (outer(who) ? 0.35 : 0))
  const up = inWish || !update.people[who].came ? 0 : ease(doneOf(m, 'switch') * 2.4)
  const sketch = inWish ? (who === 'iona' && grown < 0.05 ? ease((doneOf(m, 'red') + doneOf(m, 'green')) / 2) : 0) : up > 0.02 || doneOf(m, 'switch') > 0.3 ? 0 : Math.max(0, ...BEATS.filter((b) => b.step === 'Compare' && b.who === who).map((b) => ease(doneOf(m, b.id) * 1.4)))
  return { grown, up, sketch }
}

/** Draws what is above the ground, and says where the wishes hang. `t` is the time for the sway, `pointer` pushes the leaves aside.
 *  The wood that everybody has is white, and each wish's branch has the colour of the wish, as in the film (demo/film). */
export function drawTree(g: CanvasRenderingContext2D, l: Layout, m: Moment, t: number, pointer: Place | null, lit: Who | null, seen: number): Tree {
  const h = l.tall, x = l.trunk, foot = l.ground + 2, k = h / 560, second = m.beat.run === 'wish' ? 0 : ease(doneOf(m, 'copy') * 1.4), trunkW = clamp(46 * k, 14, 46), line = clamp(2.8 * k, 1.2, 2.8)
  const y1 = foot - h * 0.42, y2 = foot - h * 0.6, top = { x: x + 2 * k, y: foot - h * lerp(0.6, 0.72, second) }, size = h * lerp(1, 0.9, second)
  g.globalAlpha = seen; g.lineJoin = 'round'
  const sway = (y: number): number => { const up = clamp((foot - y) / h); return (Math.sin(t * 0.9) * 3.4 + Math.sin(t * 2.1 + y * 0.012) * 1.5) * up * up * k }
  const stem: Curve = [{ x: x - 2 * k, y: foot + 10 }, { x: x - 13 * k, y: lerp(foot, top.y, 0.36) }, { x: x + 13 * k, y: lerp(foot, top.y, 0.7) }, { x: top.x + sway(top.y), y: top.y }]
  const lay = (p: Place): Place => { const q = { x: top.x + p.x * size, y: top.y + p.y * size }; return { x: q.x + sway(q.y), y: q.y } }
  const press = 80 * clamp(k * 1.2, 0.5, 1), blow = (px: number, py: number, angle: number, s: number, fill: string): void => {
    let a = angle + Math.sin(t * 1.7 + px * 0.05 + py * 0.03) * 0.1, dx = 0, dy = 0
    if (pointer) { const rx = px - pointer.x, ry = py - pointer.y, d = Math.hypot(rx, ry); if (d < press) { const f = (1 - d / press) ** 2; dx = rx / (d || 1) * f * 16; dy = ry / (d || 1) * f * 16; a += Math.sign(rx || 1) * f * 1.3 } }
    g.fillStyle = fill; g.strokeStyle = LINE; g.lineWidth = line * 0.92; leaf(g, px + dx, py + dy, a, s)
  }
  const hung = {} as Record<Who, Hung>
  PEOPLE.forEach((who, n) => {
    const { grown, up, sketch } = growth(m, who), far = outer(who), dir = who === 'mira' || who === 'iona' ? -1 : 1, tx = x + dir * (far ? l.outer : l.inner), tint = WHOSE[who]
    // An arch: out from the trunk, and a little down again under its paper.
    const curve = (from: number): Curve => { const y = from + (far ? 72 : -104) * k; return [{ x, y: from + (far ? 46 : 34) * k }, { x: lerp(x, tx, 0.14), y: from - (far ? 74 : 92) * k }, { x: lerp(x, tx, far ? 0.62 : 0.5), y: y - (far ? 74 : 26) * k }, { x: tx + sway(y), y }] }
    g.globalAlpha = seen * (lit && lit !== who ? 0.3 : 1)
    if (sketch > 0.02) {
      const s = curve(m.beat.run === 'wish' ? y1 : y2); g.setLineDash([2, 8]); g.lineCap = 'round'; g.lineWidth = 3.4 * clamp(k, 0.7, 1); g.strokeStyle = who === 'cai' && doneOf(m, 'cai') > 0.55 ? '#b8301c' : LINE
      g.beginPath(); for (let i = 0; i <= 16; i++) { const p = crooked(s, i / 16 * sketch, n, 3 * k); if (i) g.lineTo(p.x, p.y); else g.moveTo(p.x, p.y) } g.stroke(); g.setLineDash([])
    }
    const c = curve(lerp(y1, y2, up)), any = chance(77 + n * 13)
    if (grown > 0.02) for (let i = 0; i < 10; i++) { const u = 0.34 + i * 0.068 + any() * 0.02, p = crooked(c, u, n * 2.1, 4 * k), q = crooked(c, Math.min(1, u + 0.02), n * 2.1, 4 * k), along = Math.atan2(q.x - p.x, p.y - q.y), a = along + (i % 2 ? 1 : -1) * (0.85 + any() * 0.5), s = (0.95 + any() * 0.5) * k * clamp((grown - u) * 7); if (s > 0.03) blow(p.x, p.y, a, s, tint) }
    wood(g, [{ c, w0: trunkW * 0.42, w1: 6 * k + 1, seed: n * 2.1, much: 4 * k, grown }], tint, LINE, line)
    hung[who] = { at: crooked(c, Math.max(grown, 0.02), n * 2.1, 4 * k), grown }
  })
  g.globalAlpha = seen * (lit ? 0.45 : 1)
  for (const b of blades) { const p = lay(b); blow(p.x, p.y, b.angle, b.size * size, WHOSE.everyone) }
  g.globalAlpha = seen
  wood(g, [...twigs.map((q) => ({ c: q.c.map(lay) as Curve, w0: q.w0 * size, w1: Math.max(1.4, q.w1 * size), seed: q.seed, much: 2 * k })), { c: stem, w0: trunkW * 1.25, w1: trunkW * 0.56, seed: 1.4, much: 3 * k }], WHOSE.everyone, LINE, line)
  // One ring for each release.
  g.lineCap = 'round'; g.strokeStyle = LINE; g.lineWidth = line
  for (const [y, shown] of [[y1 + 66 * k, 1], [y2 + 66 * k, second]] as const) { g.globalAlpha = seen * shown; const u = (foot - y) / (foot - top.y), at = crooked(stem, u, 1.4, 3 * k), w = trunkW * lerp(1.25, 0.56, u) * 0.5; g.beginPath(); g.moveTo(at.x - w, y); g.quadraticCurveTo(at.x, y + 7 * k, at.x + w, y); g.stroke() }
  g.globalAlpha = 1
  return { hung, height: h, trunkW }
}
