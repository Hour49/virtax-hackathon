import { BEATS, NAMES, PEOPLE, clamp, doneOf, ease, lerp, update, type Moment, type Who } from './story'
import { type Layout, type Place } from './layout'
import { chance, crooked, leaf, limb, wood, type Curve } from './draw'
import { LEAVES, LINE, WHOSE } from './colours'

/** The shapes are those of the film (demo/film/compositions/hook.html): wood with an outline, and long branches that rise, reach out and
 *  carry a strip at their end. Places are parts of the tree's height: x from the trunk, y up from the ground. */
type Bough = { c: Curve; w0: number; w1: number; seed: number }
type Blade = { x: number; y: number; angle: number; size: number; shade: number }
const boughs: Bough[] = [], blades: Blade[] = []
{
  const any = chance(20261228)
  const leaves = (c: Curve, n: number, from: number): void => { for (let i = 0; i < n; i++) { const u = from + (1 - from) * (i + any() * 0.5) / (n - 0.5), p = crooked(c, Math.min(1, u), 0, 0), q = crooked(c, Math.max(0, u - 0.03), 0, 0), along = Math.atan2(p.x - q.x, p.y - q.y); blades.push({ x: p.x, y: p.y, angle: along + (i % 2 ? 1 : -1) * (0.55 + any() * 0.75) * (i === n - 1 ? 0.2 : 1), size: 0.0021 * (0.8 + any() * 0.6), shade: Math.floor(any() * LEAVES.length) }) } }
  const main: [number, number][][] = [
    [[-0.004, 0.46], [-0.05, 0.6], [-0.12, 0.7], [-0.215, 0.69]], [[0.006, 0.5], [0.05, 0.63], [0.13, 0.74], [0.225, 0.72]],
    [[-0.004, 0.6], [-0.045, 0.8], [-0.14, 0.92], [-0.265, 0.9]], [[0.004, 0.63], [0.05, 0.83], [0.16, 0.93], [0.28, 0.88]],
    [[0, 0.72], [-0.02, 0.86], [-0.04, 0.95], [-0.12, 1.01]], [[0.002, 0.74], [0.02, 0.87], [0.05, 0.98], [0.13, 1.02]],
  ]
  for (const [i, b] of main.entries()) {
    const c = b.map(([x, y]) => ({ x, y })) as Curve; boughs.push({ c, w0: 0.03, w1: 0.008, seed: i * 1.7 }); leaves(c, 9, 0.34)
    for (const u of [0.4, 0.68]) for (const side of u < 0.5 ? [any() < 0.5 ? -1 : 1] : [-1, 1]) {
      const p = crooked(c, u + any() * 0.08, 0, 0), q = crooked(c, u + 0.1, 0, 0), a = Math.atan2(q.x - p.x, q.y - p.y) + side * (0.6 + any() * 0.4), long = 0.085 + any() * 0.05, end = { x: p.x + Math.sin(a) * long, y: p.y + Math.cos(a) * long + 0.012 }
      const t: Curve = [p, { x: lerp(p.x, end.x, 0.3), y: lerp(p.y, end.y, 0.45) + 0.012 }, { x: lerp(p.x, end.x, 0.7), y: lerp(p.y, end.y, 0.8) + 0.012 }, end]; boughs.push({ c: t, w0: 0.014, w1: 0.005, seed: any() * 9 }); leaves(t, 5, 0.3)
    }
  }
}

export type Hung = { at: Place; grown: number; line: number }
export type Tree = { hung: Record<Who, Hung>; trunkW: number }
/** Two branches on each side, one over the other, so that no strip covers a branch. Mira and Cai have the lower ones. */
const lower = (w: Who): boolean => w === 'mira' || w === 'cai'
/** How far each wish's branch has grown, and how far it has moved up to release 2. */
export function growth(m: Moment, who: Who): { grown: number; up: number; sketch: number } {
  const inWish = m.beat.run === 'wish'
  const grown = inWish ? (who === 'iona' ? ease(doneOf(m, 'keep') * 1.5) : 0) : who === 'iona' ? 1 : ease(doneOf(m, 'four') * 1.9 - (lower(who) ? 0.35 : 0))
  const up = inWish || !update.people[who].came ? 0 : ease(doneOf(m, 'switch') * 2.4)
  const sketch = inWish ? (who === 'iona' && grown < 0.05 ? ease((doneOf(m, 'red') + doneOf(m, 'green')) / 2) : 0) : up > 0.02 || doneOf(m, 'switch') > 0.3 ? 0 : Math.max(0, ...BEATS.filter((b) => b.step === 'Move and compare' && b.who === who).map((b) => ease(doneOf(m, b.id) * 1.4)))
  return { grown, up, sketch }
}

/** Draws what is above the ground, and says where the wishes hang. `t` is the time for the sway, `pointer` pushes the leaves aside.
 *  The wood that everybody has is white like the machine of the app for all, its leaves are light green, and each wish's branch has the colour of the wish. */
export function drawTree(g: CanvasRenderingContext2D, l: Layout, m: Moment, t: number, pointer: Place | null, lit: Who | null, seen: number, tags: number): Tree {
  const h = l.tall, x = l.trunk, foot = l.ground + 3, k = h / 560, second = m.beat.run === 'wish' ? 0 : ease(doneOf(m, 'copy') * 1.4), trunkW = clamp(0.09 * h, 14, 54), line = clamp(3 * k, 1.2, 3)
  // With release 2 the tree of everybody has grown a little.
  const tall = h * lerp(0.94, 1, second)
  g.globalAlpha = seen; g.lineJoin = 'round'
  const sway = (y: number): number => { const up = clamp((foot - y) / h); return (Math.sin(t * 0.9) * 4 + Math.sin(t * 2.1 + y * 0.012) * 1.6) * up * up * k }
  const lay = (p: Place): Place => { const y = foot - p.y * tall; return { x: x + p.x * h + sway(y), y } }
  const stem = ([[-0.002, -0.02], [-0.014, 0.3], [0.012, 0.56], [0, 0.8]] as const).map(([a, b]) => lay({ x: a, y: b })) as Curve
  const press = 80 * clamp(k * 1.2, 0.5, 1), blow = (px: number, py: number, angle: number, s: number, fill: string): void => {
    let a = angle + Math.sin(t * 1.7 + px * 0.05 + py * 0.03) * 0.1, dx = 0, dy = 0
    if (pointer) { const rx = px - pointer.x, ry = py - pointer.y, d = Math.hypot(rx, ry); if (d < press) { const f = (1 - d / press) ** 2; dx = rx / (d || 1) * f * 16; dy = ry / (d || 1) * f * 16; a += Math.sign(rx || 1) * f * 1.3 } }
    g.fillStyle = fill; g.strokeStyle = LINE; g.lineWidth = line * 0.8; leaf(g, px + dx, py + dy, a, s)
  }
  g.globalAlpha = seen * (lit ? 0.45 : 1)
  const trunk = { c: stem, w0: trunkW, w1: trunkW * 0.34, seed: 1.4, much: 3 * k }
  wood(g, [...boughs.map((q) => ({ c: q.c.map(lay) as Curve, w0: q.w0 * h, w1: Math.max(1.2, q.w1 * h), seed: q.seed, much: 2 * k })), trunk], WHOSE.everyone, LINE, line)
  for (const b of blades) { const p = lay(b); blow(p.x, p.y, b.angle, b.size * h, LEAVES[b.shade]!) }
  const hung = {} as Record<Who, Hung>
  PEOPLE.forEach((who, n) => {
    const { grown, up, sketch } = growth(m, who), low = lower(who), dir = who === 'mira' || who === 'iona' ? -1 : 1, dx = dir * l.outer * (low ? 1 : 0.95), tint = WHOSE[who]
    // The tip is at a height of its own, and the branch rises over it before it comes down to its strip.
    const curve = (moved: number): Curve => { const tip = (low ? 0.4 : 0.8) + 0.075 * moved, y = foot - tip * h, bow = Math.min(0.12 * h, Math.abs(dx) * 0.42); return [{ x, y: y + 0.17 * h }, { x: x + dx * 0.1, y: y - bow * 0.55 }, { x: x + dx * 0.64, y: y - bow }, { x: x + dx + sway(y), y }] }
    g.globalAlpha = seen * (lit && lit !== who ? 0.3 : 1)
    if (sketch > 0.02) {
      const s = curve(m.beat.run === 'wish' ? 0 : 1); g.setLineDash([2, 8]); g.lineCap = 'round'; g.lineWidth = 3.4 * clamp(k, 0.7, 1); g.strokeStyle = who === 'cai' && doneOf(m, 'cai') > 0.55 ? '#b8301c' : LINE
      g.beginPath(); for (let i = 0; i <= 16; i++) { const p = crooked(s, i / 16 * sketch, n, 3 * k); if (i) g.lineTo(p.x, p.y); else g.moveTo(p.x, p.y) } g.stroke(); g.setLineDash([])
    }
    const c = curve(up), any = chance(77 + n * 13), rope = clamp(26 * k, 7, 24) * clamp((grown - 0.8) * 5) * (1 - tags), end = crooked(c, Math.max(grown, 0.02), n * 2.1, 3 * k)
    if (rope > 1) { g.strokeStyle = LINE; g.lineWidth = line; g.beginPath(); g.moveTo(end.x, end.y); g.lineTo(end.x, end.y + rope + 8); g.stroke() }
    if (grown > 0.02) for (let i = 0; i < 11; i++) { const u = 0.3 + i * 0.066 + any() * 0.02, p = crooked(c, u, n * 2.1, 3 * k), q = crooked(c, Math.min(1, u + 0.02), n * 2.1, 3 * k), along = Math.atan2(q.x - p.x, p.y - q.y), a = along + (i % 2 ? 1 : -1) * (0.84 + any() * 0.5), s = (0.85 + any() * 0.45) * k * clamp((grown - u) * 7); if (s > 0.03) blow(p.x, p.y, a, s, tint) }
    wood(g, [{ c, w0: 0.03 * h, w1: 0.0095 * h + 1, seed: n * 2.1, much: 3 * k, grown }], tint, LINE, line)
    // Where a phone has no room for the strips, a small piece of the same paper with the first letter hangs at the tip.
    if (tags > 0.02 && grown > 0.75) {
      g.globalAlpha = seen * tags * (lit && lit !== who ? 0.3 : 1); g.fillStyle = tint; g.strokeStyle = LINE; g.lineWidth = 1.2; g.beginPath(); g.rect(end.x - 8.5, end.y, 17, 16); g.fill(); g.stroke()
      g.fillStyle = LINE; g.font = '700 13px Familjen, sans-serif'; g.textAlign = 'center'; g.textBaseline = 'alphabetic'; g.fillText(NAMES[who][0]!, end.x, end.y + 12.5)
    }
    hung[who] = { at: end, grown, line: rope }
  })
  // The trunk once more without its outline, so that the wishes' branches come out of it.
  g.globalAlpha = seen; g.fillStyle = WHOSE.everyone; limb(g, stem, trunkW, trunkW * 0.34, 1.4, 3 * k, 0.9)
  g.globalAlpha = 1
  return { hung, trunkW }
}
