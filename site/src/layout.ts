import { clamp, ease, lerp, type Who } from './story'

export type Place = { x: number; y: number }
export type Rect = { x: number; y: number; w: number; h: number }
/** The crown is higher than the tree is tall. Words stand above it, and check.mjs sees when a leaf gets under one. */
export const CROWN = 1.144
export const ORDER: (Who | 'everyone')[] = ['mira', 'iona', 'everyone', 'elia', 'cai']
export type Layout = {
  /** short: a phone on which "Both" has no room for the paper strips, and the machines below carry the names. */
  W: number; H: number; wide: boolean; short: boolean; pad: number; textW: number
  /** The ground line, and the parts below it from top to bottom. */
  ground: number; server: number; door: number; band: number; app: number; data: number; bed: number
  /** The trunk, how tall the tree is, how far from the trunk its wishes hang, and how wide a paper strip is. */
  trunk: number; tall: number; outer: number; paper: number
  /** The machines that people use, and the columns for the test worlds. */
  live: (i: number) => Place; liveW: number; test: (n: number) => number; testW: number; testY: number
  store: Place; snapshot: Place; drum: number
}

/** view: 0 what you see, 0.5 both, 1 behind it. tests: 0 the live machines are in focus, 1 the test worlds. fore: the window stands large beside the tree. */
export function layoutOf(W: number, H: number, view: number, tests: number, fore: number): Layout {
  const wide = W > 900, pad = clamp(W * 0.04, 16, 56), textW = wide ? clamp(W * 0.225, 250, 330) : W - 2 * pad
  const low = H - (wide ? 66 : 46), mid = H * (wide ? 0.48 : 0.4), both = 1 - Math.abs(view * 2 - 1), high = wide ? 104 : 92, ground = view <= 0.5 ? lerp(low, mid, view * 2) : lerp(mid, high, view * 2 - 1)
  const left = wide ? pad + textW + 28 : pad, right = W - pad, room = right - left
  const paper = wide ? clamp(room * 0.155, 110, 152) : 84, outer = wide ? paper * lerp(1.26, 1, both) : W * 0.35
  const trunk = wide ? lerp(left + lerp(room * 0.24, outer + 48, both), pad + outer + paper / 2 + 6, fore) : W / 2
  const under = wide ? 0 : 84, band = wide ? 30 : 26, server = ground + (wide ? 15 : 12) + under, first = server + band, span = Math.max(H - first, 150)
  const f = ease(tests), far = (i: number): number => left + room * (i + 0.5) / 5, near = wide ? 60 : (W - 28) / 6
  const liveW = lerp(wide ? Math.min(150, span * 0.34, room / 5 - 26) : W / 5 - 13, wide ? 54 : 40, f)
  // On a phone the test worlds have the room for themselves: what people use goes away, and the snapshot stands under its forks, on the right, because the line that counts the machines is on the left.
  const alone = wide ? 0 : f
  const from = wide ? lerp(left + room, trunk + near * 2 + 62, f) : 10, testRoom = (wide ? right : W - 10) - from, testW = Math.max(0, Math.min(wide ? 122 : 62, testRoom / 5 - (wide ? 14 : 9), span * 0.3))
  // On a small phone in "Both" the parts move up, so that the line that counts the machines has room under the live data.
  const small = wide ? 0 : both * (1 - f) * clamp((240 - span) / 40), app = first + span * (wide ? 0.29 : lerp(0.31, 0.25, small)), data = first + span * lerp(0.72, 0.665, small)
  return {
    W, H, wide, short: !wide && H < 760, pad, textW, ground, server, band, door: first + span * lerp(0.525, 0.46, small), app, data: lerp(data, first + span * 0.58, alone), bed: first + span * 0.915,
    trunk, outer, paper, tall: wide ? Math.min((ground - 58) / CROWN, lerp(600, Math.min(482, ground * 0.625, (ground - 186) / CROWN), fore)) : Math.min(ground * 0.44, 280, lerp(lerp((low - 262) * 0.76, Math.min(260, ground * 0.32), fore), (mid - 112) / CROWN, clamp(view * 2))),
    live: (i) => ({ x: lerp(far(i), trunk + (i - 2) * near, f), y: app - (wide ? 0 : f * span * 0.17) }), liveW,
    test: (n) => from + testRoom * (n + 0.5) / 5, testW, testY: app + (wide ? span * 0.02 : span * 0.02),
    store: { x: lerp(wide ? left + room * 0.5 : W * 0.5, wide ? trunk : W * 0.24, f), y: data }, snapshot: { x: lerp(wide ? left + room * 0.7 : W * 0.8, wide ? trunk + near * 2 : W - 34, f), y: lerp(data, first + span * 0.78, alone) }, drum: clamp(span / 17, 13, 27),
  }
}
