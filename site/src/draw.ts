import { clamp, lerp } from './story'
import type { Place } from './layout'

export type Curve = [Place, Place, Place, Place]
export function on(c: Curve, u: number): Place {
  const v = 1 - u, a = v * v * v, b = 3 * v * v * u, d = 3 * v * u * u, e = u * u * u
  return { x: c[0].x * a + c[1].x * b + c[2].x * d + c[3].x * e, y: c[0].y * a + c[1].y * b + c[2].y * d + c[3].y * e }
}
/** Numbers that look like chance and are the same each time. */
export function chance(seed: number): () => number { let a = seed >>> 0; return () => { a = (a + 0x6d2b79f5) >>> 0; let t = Math.imul(a ^ (a >>> 15), 1 | a); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296 } }
/** A point on a grown limb: the curve, a little crooked. Both ends stay where they are. */
export function crooked(c: Curve, u: number, seed: number, much: number): Place {
  const p = on(c, u), q = on(c, Math.min(1, u + 0.02)), o = on(c, Math.max(0, u - 0.02)), len = Math.hypot(q.x - o.x, q.y - o.y) || 1
  const off = (Math.sin(u * 7.3 + seed) * 0.6 + Math.sin(u * 16.1 + seed * 2.7) * 0.4) * Math.sin(u * Math.PI) * much
  return { x: p.x - (q.y - o.y) / len * off, y: p.y + (q.x - o.x) / len * off }
}
/** A limb or a root that gets thinner, filled up to `grown` of its length. */
export function limb(g: CanvasRenderingContext2D, c: Curve, w0: number, w1: number, seed: number, much: number, grown = 1): void {
  if (grown < 0.015) return
  const n = 22, side: Place[] = []
  g.beginPath()
  for (let i = 0; i <= n; i++) {
    const u = i / n * grown, p = crooked(c, u, seed, much), a = crooked(c, Math.max(0, u - 0.02), seed, much), b = crooked(c, Math.min(1, u + 0.02), seed, much), len = Math.hypot(b.x - a.x, b.y - a.y) || 1
    const w = lerp(w0, w1, Math.pow(u, 0.8)) / 2 * (grown < 1 ? Math.min(1, (1 - i / n) * 4 + 0.25) : 1), nx = -(b.y - a.y) / len * w, ny = (b.x - a.x) / len * w
    if (i === 0) g.moveTo(p.x + nx, p.y + ny); else g.lineTo(p.x + nx, p.y + ny)
    side.push({ x: p.x - nx, y: p.y - ny })
  }
  const tip = crooked(c, grown, seed, much); g.arc(tip.x, tip.y, Math.max(0.4, w1 / 2 * (grown < 1 ? 0.25 : 1)), 0, 0.01)
  for (let i = side.length - 1; i >= 0; i--) g.lineTo(side[i]!.x, side[i]!.y)
  g.closePath(); g.fill()
}
export function leaf(g: CanvasRenderingContext2D, x: number, y: number, angle: number, size: number): void {
  const s = Math.sin(angle), c = Math.cos(angle), at = (a: number, b: number): [number, number] => [x + (a * c + b * s) * size, y + (a * s - b * c) * size]
  g.beginPath(); g.moveTo(x, y); g.bezierCurveTo(...at(-7, 5), ...at(-7, 15), ...at(0, 23)); g.bezierCurveTo(...at(7, 15), ...at(6, 5), x, y); g.fill()
}
const parsed = new Map<string, [number, number, number]>()
const rgb = (hex: string): [number, number, number] => { let c = parsed.get(hex); if (!c) { const n = parseInt(hex.slice(1), 16); c = [n >> 16, (n >> 8) & 255, n & 255]; parsed.set(hex, c) } return c }
export const mix = (a: string, b: string, t: number, alpha = 1): string => { const p = rgb(a), q = rgb(b), k = clamp(t); return `rgba(${p.map((v, i) => Math.round(lerp(v, q[i]!, k))).join()},${alpha})` }
