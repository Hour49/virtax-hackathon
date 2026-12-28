import { BEATS, PEOPLE, clamp, ease, lerp, momentAt, partAt, update, wish, type Moment, type Who, type Whose } from './story'
import { ORDER, type Layout, type Place } from './layout'
import { chance, crooked, limb, type Curve } from './draw'
import { BAND, DEEP, EARTH, ON_EARTH, WHOSE } from './colours'

/** Which second of the story each page view of the run falls into. */
const before = BEATS.map((_, i) => BEATS.slice(0, i).reduce((a, b) => a + b.seconds, 0))
export const secondOf = (p: number): number => { const m = momentAt(p); return before[m.index]! + m.t * m.beat.seconds }
const secondAt = (run: 'wish' | 'update', op: number): number | null => {
  const i = BEATS.findIndex((b) => b.run === run && op >= b.ops[0] && op < b.ops[1] + 0.99); if (i < 0) return null
  return before[i]! + partAt(i, op) * 0.9 * BEATS[i]!.seconds
}
type View = { at: number; who: Who | 'everyone' }
const views: View[] = [
  ...Array.from({ length: wish.views_before }, (_, i) => ({ at: BEATS[0]!.seconds * (i + 0.2) / wish.views_before, who: 'everyone' as const })),
  ...Array.from({ length: wish.views }, (_, i) => ({ at: secondAt('wish', lerp(wish.places.asked, wish.places.tried, (i + 0.5) / wish.views)), who: 'everyone' as const })),
  ...update.views.map(([op, who]) => ({ at: secondAt('update', op as number), who: who as Who | 'everyone' })),
].flatMap((v) => (v.at === null ? [] : [{ at: v.at, who: v.who }])).sort((a, b) => a.at - b.at)
const TAKES = 1.5

export type Roots = { live: Map<string, { x: number; y: number; w: number; whose: Whose; here: number; dim: number }>; tests: { x: number; y: number; w: number; whose: Whose; plain: boolean; here: number; dim: number; n: number; wrong: boolean; data: Place | null }[]; store: Place | null; snapshot: number }

/** The earth with its bands, and the roots: each goes from the trunk through our server to a machine, and on through the doorman to the data. */
export function drawRoots(g: CanvasRenderingContext2D, l: Layout, m: Moment, r: Roots, trunkW: number, shown: number, lit: Who | null, t: number, tests: number): void {
  g.fillStyle = EARTH; g.fillRect(-l.W, l.ground, l.W * 3, l.H * 3); let seen = shown
  // While only the app is in view, a strip of earth still shows where the roots begin, so that one wants to pull it up.
  seen = Math.max(shown, 0.62)
  g.globalAlpha = seen
  // Two bands of another kind of earth, with an uneven edge: what everything has to go through.
  const wave = (y: number, h: number, seed: number, fill: string): void => { g.fillStyle = fill; g.beginPath(); for (let i = 0; i <= 40; i++) { const x = i / 40 * l.W, d = Math.sin(i * 0.7 + seed) * 2.2 + Math.sin(i * 1.9 + seed * 3) * 1.3; if (i) g.lineTo(x, y + d); else g.moveTo(x, y + d) } for (let i = 40; i >= 0; i--) g.lineTo(i / 40 * l.W, y + h + Math.sin(i * 0.9 + seed * 2) * 2.4); g.fill() }
  g.fillStyle = DEEP; g.fillRect(0, l.bed - 20, l.W, l.H - l.bed + 40)
  const any = chance(5); g.fillStyle = BAND
  for (let i = 0; i < 70; i++) { const x = any() * l.W, y = l.server + 50 + any() * (l.H - l.server - 70), s = 1.2 + any() * 2.6; g.globalAlpha = seen * 0.55; g.beginPath(); g.ellipse(x, y, s * 1.5, s, any() * 3, 0, 7); g.fill() }
  const away = l.wide ? 0 : clamp(tests * 1.6)
  g.globalAlpha = shown * (1 - away); wave(l.server, l.band, 1, BAND); wave(l.door, l.band, 4, BAND)
  const strength = (w: Whose, dim: number): number => (lit ? (w === lit ? 1 : 0.22) : dim)
  // The doorman is one door: whatever a machine wants from the data goes through it.
  const gate = (x: number, w: number): void => { g.fillStyle = EARTH; g.fillRect(x - w, l.door - 4, w * 2, l.band + 8); g.fillStyle = ON_EARTH; g.fillRect(x - w - 1.5, l.door - 4, 3, l.band + 8); g.fillRect(x + w - 1.5, l.door - 4, 3, l.band + 8) }
  const root = (c: Curve, w0: number, w1: number, a: string, b: string, seed: number, grown: number, alpha: number, much = 7): void => {
    if (grown < 0.015 || alpha < 0.01) return
    const s = g.createLinearGradient(c[0].x, c[0].y, c[3].x, c[3].y || c[0].y + 1); s.addColorStop(0, a); s.addColorStop(0.42, b); g.globalAlpha = seen * alpha; g.fillStyle = s; limb(g, c, w0, w1, seed, much, grown)
    // Fine rootlets. They mean nothing but that this is a root.
    g.strokeStyle = b; g.lineWidth = 1.1; g.globalAlpha = seen * alpha * 0.45; const some = chance(Math.round(seed * 1000) + 3)
    for (let i = 0; i < 6; i++) { const u = 0.14 + some() * 0.78; if (u > grown) continue; const p = crooked(c, u, seed, much), d = some() < 0.5 ? -1 : 1, n = 7 + some() * 15; g.beginPath(); g.moveTo(p.x, p.y); g.quadraticCurveTo(p.x + d * n * 0.5, p.y + 1, p.x + d * n, p.y + n * (0.35 + some() * 0.6)); g.stroke() }
  }
  const down = new Map<Who | 'everyone', [Curve, number]>(), store = r.store, doorTop = l.door + 2, on2 = new Map<Who | 'everyone', [Curve, number]>()
  const start = (i: number): Place => ({ x: l.trunk + (i - 2) * trunkW * 0.27, y: l.ground - 1 })
  ORDER.forEach((who, i) => {
    const b = r.live.get(who); if (!b) return
    const a = start(i), y = b.y - b.w * 0.5, c: Curve = [a, { x: a.x + (i - 2) * 8, y: lerp(a.y, y, 0.42) }, { x: b.x - (i - 2) * 4, y: lerp(a.y, y, 0.42) }, { x: b.x, y }], alpha = strength(b.whose, b.dim) * b.here * (1 - away)
    root(c, trunkW * (who === 'everyone' ? 1.2 : 0.42), who === 'everyone' ? (l.wide ? 14 : 7) : l.wide ? 8 : 4.5, WHOSE[b.whose], WHOSE[b.whose], i + 0.3, ease(b.here), alpha, l.wide ? 10 : 4); down.set(who, [c, i + 0.3])
    if (store) { const y0 = b.y + b.w * 0.54, e: Curve = [{ x: b.x, y: y0 }, { x: b.x, y: lerp(y0, doorTop, 0.85) }, { x: lerp(b.x, store.x, 0.8), y: lerp(y0, doorTop, 0.45) }, { x: store.x + (i - 2) * (l.wide ? 5 : 3), y: doorTop }]; root(e, l.wide ? 5.5 : 3.5, 2.6, WHOSE[b.whose], WHOSE[b.whose], i + 5.1, ease(b.here * 1.2 - 0.2), alpha, l.wide ? 8 : 3); on2.set(who, [e, i + 5.1]) }
  })
  if (store && away < 1) { const w = l.wide ? 19 : 12; gate(store.x, w); root([{ x: store.x, y: doorTop - 1 }, { x: store.x - 3, y: lerp(doorTop, store.y, 0.4) }, { x: store.x + 3, y: lerp(doorTop, store.y, 0.7) }, { x: store.x, y: store.y - l.drum * 0.8 }], l.wide ? 17 : 10, l.wide ? 13 : 8, WHOSE.database, WHOSE.database, 9.9, 1, (lit ? 0.35 : 1) * (1 - away), 2) }
  if (r.snapshot > 0 && store && away < 1) root([{ x: store.x + l.drum * 1.2, y: store.y }, { x: lerp(store.x, l.snapshot.x, 0.4), y: store.y + 16 }, { x: lerp(store.x, l.snapshot.x, 0.7), y: store.y - 14 }, { x: l.snapshot.x - l.drum * 1.2, y: store.y }], 6, 3.5, WHOSE.database, WHOSE.database, 3.3, r.snapshot, (lit ? 0.3 : 1) * (1 - away), 5)
  // A fork is a new tip: the app's grows from the root of the wish, the one of the data from the snapshot.
  for (const w of r.tests) {
    const from = ORDER.indexOf(w.plain ? 'everyone' : (w.whose as Who)), mother = down.get(ORDER[from]!), c0 = mother && l.wide ? crooked(mother[0], 0.62, mother[1], 10) : start(from), y = w.y - w.w * 0.5, tint = w.wrong ? '#ff7a66' : w.plain ? '#9aa3c9' : WHOSE[w.whose], alpha = strength(w.whose, w.dim) * w.here
    const lane = l.server + l.band + (l.wide ? 50 + w.n * 5 : 9 + w.n * 3)
    root([c0, { x: lerp(c0.x, w.x, 0.3), y: lane - 4 }, { x: w.x, y: lane - 6 }, { x: w.x, y }], l.wide ? 6 : 3.6, l.wide ? 4.5 : 3, tint, tint, w.n + 11.7, ease(w.here * 1.1), alpha, l.wide ? 7 : 3)
    if (w.data) {
      if (l.wide) gate(w.x, 9); const y0 = w.y + w.w * 0.54, end = { x: w.data.x, y: l.data - l.drum * 0.8 }, c: Curve = [{ x: w.x, y: y0 }, { x: w.x, y: lerp(y0, end.y, 0.4) }, { x: end.x, y: lerp(y0, end.y, 0.6) }, end]; root(c, 4, 2.6, tint, tint, w.n + 17.2, ease(w.here * 1.3 - 0.3), alpha, 5)
      if (r.snapshot > 0 && !l.wide) root([{ x: l.snapshot.x, y: l.snapshot.y - l.drum * 0.7 }, { x: l.snapshot.x, y: l.data + l.drum * 1.7 }, { x: w.data.x, y: l.data + l.drum * 2.2 }, { x: w.data.x, y: l.data + l.drum * 0.6 }], 4, 2.4, WHOSE.database, WHOSE.database, w.n + 23.4, ease(w.here * 1.2), alpha, 3)
      else if (r.snapshot > 0) root([{ x: l.snapshot.x + l.drum, y: l.snapshot.y + 4 }, { x: lerp(l.snapshot.x, w.data.x, 0.35), y: l.data + l.drum * 1.7 + w.n * 3 }, { x: lerp(l.snapshot.x, w.data.x, 0.75), y: l.data + l.drum * 1.7 + w.n * 3 }, { x: w.data.x, y: l.data + l.drum * 0.7 }], 4, 2.2, WHOSE.database, WHOSE.database, w.n + 23.4, ease(w.here * 1.2), alpha * 0.8, 4)
      // The same clicks go through all of these worlds at the same time.
      if (w.here > 0.97 && w.dim > 0.6) for (let i = 0; i < 2; i++) { const u = (t * 0.75 + i / 2) % 1, p = crooked(c, u, w.n + 17.2, 5); g.globalAlpha = seen * alpha; g.fillStyle = '#ffffff'; g.beginPath(); g.arc(p.x, p.y, l.wide ? 3.2 : 2.3, 0, 7); g.fill() }
    }
  }
  g.globalAlpha = seen
  // Each pulse is one page that somebody opened in the run: down to the machine, on to the data, and back.
  // While the first picture waits for the visitor, its page views are played again and again.
  const now = m.index === 0 ? t % (BEATS[0]!.seconds + TAKES) : secondOf(m.p)
  for (const v of views) {
    if (v.at > now) break
    const age = (now - v.at) / TAKES; if (age >= 1) continue
    const a = down.get(v.who), b = on2.get(v.who); if (!a || !b) continue
    const go = age < 0.5 ? age * 2 : 2 - age * 2, first = go < 0.55, [c, seed] = first ? a : b, u = first ? go / 0.55 : (go - 0.55) / 0.45, q = crooked(c, ease(u) * 0.4 + u * 0.6, seed, first ? (l.wide ? 10 : 4) : l.wide ? 8 : 3)
    g.globalAlpha = seen * strength(v.who, 1) * (1 - away); g.fillStyle = WHOSE[v.who]; g.beginPath(); g.arc(q.x, q.y, l.wide ? 6.5 : 4.4, 0, 7); g.fill(); g.fillStyle = '#ffffff'; g.beginPath(); g.arc(q.x, q.y, l.wide ? 3.4 : 2.4, 0, 7); g.fill()
  }
  g.globalAlpha = 1
}
export const isPerson = (w: Whose): w is Who => (PEOPLE as Whose[]).includes(w)
