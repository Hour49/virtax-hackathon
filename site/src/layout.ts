import { clamp, ease, lerp, type Who } from './story'

export type Place = { x: number; y: number }
export type Rect = { x: number; y: number; w: number; h: number }
export const ORDER: (Who | 'everyone')[] = ['mira', 'iona', 'everyone', 'cai', 'elia']
export type Layout = {
  W: number; H: number; wide: boolean; pad: number; textW: number
  /** The ground line, and the parts below it from top to bottom. */
  ground: number; server: number; door: number; band: number; app: number; data: number; bed: number
  /** The trunk, how tall the tree is and how far its wishes hang apart. */
  trunk: number; tall: number; spread: number
  /** The machines that people use, and the columns for the test worlds. */
  live: (i: number) => Place; liveW: number; test: (n: number) => number; testW: number; testY: number
  store: Place; snapshot: Place; drum: number
}

/** view: 0 what you see, 0.5 both, 1 behind it. tests: 0 the live machines are in focus, 1 the test worlds. fore: the window stands large beside the tree. */
export function layoutOf(W: number, H: number, view: number, tests: number, fore: number): Layout {
  const wide = W > 900, pad = clamp(W * 0.04, 16, 56), textW = wide ? clamp(W * 0.225, 250, 330) : W - 2 * pad
  const low = H - (wide ? 34 : 30), mid = H * (wide ? 0.45 : 0.4), high = wide ? 104 : 92, ground = view <= 0.5 ? lerp(low, mid, view * 2) : lerp(mid, high, view * 2 - 1)
  const left = wide ? pad + textW + 28 : pad, right = W - pad, room = right - left
  const spread = wide ? clamp(room * 0.096, 64, 104) : (W - 24) / 5
  const trunk = wide ? lerp(left + spread * 2.5, pad + spread * 2.55, fore) : W / 2
  const under = wide ? 0 : 84, band = wide ? 30 : 26, server = ground + (wide ? 15 : 12) + under, first = server + band, span = Math.max(H - first, 150)
  const f = ease(tests), far = (i: number): number => left + room * (i + 0.5) / 5, near = wide ? 56 : (W - 28) / 6
  const liveW = lerp(wide ? Math.min(150, span * 0.34, room / 5 - 26) : W / 5 - 13, wide ? 46 : 38, f)
  const from = wide ? lerp(left + room, trunk + near * 2 + 62, f) : 10, testRoom = (wide ? right : W - 10) - from, testW = Math.max(0, Math.min(wide ? 122 : 62, testRoom / 5 - (wide ? 14 : 9), span * 0.3))
  const app = first + span * (wide ? 0.29 : 0.31)
  return {
    W, H, wide, pad, textW, ground, server, band, door: first + span * 0.525, app, data: first + span * 0.72, bed: first + span * 0.915,
    trunk, tall: wide ? Math.min(ground - 74, lerp(590, 500, fore)) : Math.min(ground * 0.42, 280), spread,
    live: (i) => ({ x: lerp(far(i), trunk + (i - 2) * near, f), y: app - (wide ? 0 : f * span * 0.17) }), liveW,
    test: (n) => from + testRoom * (n + 0.5) / 5, testW, testY: app + (wide ? 0 : span * 0.03),
    store: { x: lerp(wide ? left + room * 0.5 : W * 0.5, wide ? trunk : W * 0.24, f), y: first + span * (wide ? 0.72 : lerp(0.72, 0.81, f)) }, snapshot: { x: lerp(wide ? left + room * 0.7 : W * 0.8, wide ? trunk + near * 2 : W * 0.8, f), y: first + span * (wide ? 0.72 : lerp(0.72, 0.81, f)) }, drum: clamp(span / 17, 13, 27),
  }
}
