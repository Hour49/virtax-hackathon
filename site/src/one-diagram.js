// The one diagram: how it works, in seven boxes on virtax. The website and the film draw it with this file, so it has no dependencies.
// oneDiagram(state, p, { narrow }) gives the inside of an <svg>, viewBox from boxOf(narrow).
// state 'wish': p 1 Ask · 2 The test first · 3 Build · 4 Try · 5 Keep.   state 'update': p 1 Copy · 2 Move · 3 Compare · 4 Decide · 5 Switch.
// p may lie between two steps: the part that belongs to a step is drawn as far as p has come into it.
const C = { sky: '#dce8ee', line: '#1b2340', earth: '#1e2140', ground: '#2a2e55', band: '#383d6b', on: '#eceffa', quiet: '#b3b9da', dim: '#7880b0', wish: '#f08aa6', update: '#6fb1f7', data: '#eceffa', app: '#f4f7f8', good: '#bcdc9b', bad: '#ff7a66' }
const clamp = (x, a = 0, b = 1) => Math.min(b, Math.max(a, x)), ease = (x) => { const t = clamp(x); return t * t * (3 - 2 * t) }
export const boxOf = (narrow) => narrow ? [390, 560] : [900, 640]
const WIDE = { W: 900, H: 640, sky: 168, you: [150, 82], app: [390, 28, 270, 118], server: [70, 196, 760, 52], ground: [70, 282, 760, 336], test: [120, 318, 210, 116], machine: [430, 306, 250, 136], door: [430, 478, 250, 26], db: [555, 566], r: 44, t: 19, s: 16, copy: [250, 566], virtax: [96, 596] }
const NARROW = { W: 390, H: 560, sky: 142, you: [48, 72], app: [132, 20, 206, 98], server: [12, 160, 366, 42], ground: [12, 226, 366, 326], test: [26, 246, 128, 96], machine: [196, 246, 166, 112], door: [196, 394, 166, 22], db: [279, 474], r: 32, t: 16, s: 14, copy: [90, 474], virtax: [26, 538] }
export function oneDiagram(state, p, { narrow = false } = {}) {
  const L = narrow ? NARROW : WIDE, now = Math.min(5, Math.max(1, Math.ceil(p))), isUpdate = state === 'update', hue = isUpdate ? C.update : C.wish, on = (n) => ease(p - n + 1), lit = (n) => now === n
  const text = (x, y, words, { size = L.t, weight = 640, fill = C.on, anchor = 'start' } = {}) => `<text x="${x}" y="${y}" font-size="${size}" font-weight="${weight}" fill="${fill}" text-anchor="${anchor}">${words}</text>`
  const box = ([x, y, w, h], fill, stroke, r = 12, more = '') => `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${r}" fill="${fill}" stroke="${stroke}" stroke-width="2.4" ${more}/>`
  /** A way through the picture. It is quiet, and in its own step it is drawn in the colour of the wish or of the update. */
  const way = (d, n) => { const k = on(n), active = lit(n); return `<path d="${d}" fill="none" stroke="${C.dim}" stroke-width="3"/>${k > 0.01 && active ? `<path d="${d}" pathLength="1" fill="none" stroke="${hue}" stroke-width="7" stroke-linecap="round" stroke-dasharray="${k.toFixed(3)} 2"/>` : ''}` }
  const disc = (x, y, n) => { const a = lit(n), r = narrow ? 13 : 17; return `<circle cx="${x}" cy="${y}" r="${r}" fill="${a ? hue : n < now ? C.on : C.earth}" stroke="${a ? C.line : C.dim}" stroke-width="2.4"/><text x="${x}" y="${y + (narrow ? 5 : 6)}" text-anchor="middle" font-size="${narrow ? 14 : 17}" font-weight="700" fill="${a || n < now ? C.line : C.quiet}">${n}</text>` }
  const person = (x, y, k = 1, fill = C.app) => `<g transform="translate(${x} ${y}) scale(${k})" fill="${fill}" stroke="${C.line}" stroke-width="2.6"><path d="M-26 38C-26 14-14 4 0 4S26 14 26 38Z"/><circle cy="-13" r="15"/></g>`
  const drum = (x, y, r, fill, stroke = C.earth, dash = '') => `<g fill="${fill}" stroke="${stroke}" stroke-width="2.4" ${dash}><path d="M${x - r} ${y - r * 0.6}V${y + r * 0.6}A${r} ${r * 0.34} 0 0 0 ${x + r} ${y + r * 0.6}V${y - r * 0.6}"/><ellipse cx="${x}" cy="${y - r * 0.6}" rx="${r}" ry="${r * 0.34}"/></g>`
  const page = ([x, y, w, h], head, wished) => { const a = narrow ? 7 : 10, k = h / 100; return `<rect x="${x + a}" y="${y + a}" width="${w - a * 2}" height="${h - a * 2 - (narrow ? 22 : 28)}" rx="7" fill="#fff"/><rect x="${x + a}" y="${y + a}" width="${w - a * 2}" height="${12 * k}" fill="${head}"/><rect x="${x + a * 2}" y="${y + a + 22 * k}" width="${w * 0.3}" height="${6 * k}" rx="2" fill="#c9cfdd"/><rect x="${x + a * 2}" y="${y + a + 33 * k}" width="${w * 0.22}" height="${6 * k}" rx="2" fill="#c9cfdd"/>${wished > 0.02 ? `<rect x="${x + w * 0.5}" y="${y + a + 20 * k}" width="${w * 0.36 * wished}" height="${26 * k}" rx="4" fill="${C.wish}"/>` : ''}` }
  const [ax, ay, aw, ah] = L.app, [sx, sy, sw, sh] = L.server, [tx, ty, tw, th] = L.test, [mx, my, mw, mh] = L.machine, [dx, dy, dw, dh] = L.door, [bx, by] = L.db, mid = mx + mw / 2
  let o = `<rect width="${L.W}" height="${L.H}" fill="${C.earth}"/><rect width="${L.W}" height="${L.sky}" fill="${C.sky}"/>`
  // The ground that everything stands on.
  o += box(L.ground, C.ground, C.ground, 16) + text(L.virtax[0], L.virtax[1], 'virtax', { size: L.t + 1, weight: 700 })
  const dark = { fill: C.line }
  // The ways, under the boxes.
  if (!isUpdate) {
    o += way(`M${L.you[0] + 34} ${L.you[1]}H${ax}`, 5) + way(`M${ax + aw * 0.3} ${ay + ah}V${sy}`, 1) + way(`M${tx + tw / 2} ${sy + sh}V${ty}`, 2) + way(`M${mx + mw * 0.24} ${sy + sh}V${my}`, 3) + way(`M${tx + tw} ${ty + th * 0.55}H${mx}`, 3) + way(`M${mx + mw * 0.76} ${my}V${ay + ah}`, 4) + way(`M${mid} ${my + mh}V${by - L.r}`, 4)
  } else {
    const [cx, cy] = L.copy
    o += way(`M${bx - L.r} ${by}H${cx + L.r}`, 1) + way(`M${mx + mw * 0.24} ${sy + sh}V${my}`, 2) + way(`M${tx + tw} ${ty + th * 0.55}H${mx}`, 3) + way(`M${tx + tw / 2} ${ty + th}V${cy - L.r}`, 3) + way(`M${tx + tw / 2} ${ty}V${sy + sh}`, 4) + way(`M${L.you[0]} ${sy}V${L.you[1] + 38}`, 4) + way(`M${mx + mw * 0.76} ${my}V${ay + ah}`, 5) + `<path d="M${mid} ${my + mh}V${by - L.r}" stroke="${C.dim}" stroke-width="3"/>`
  }
  // 1 the person, 2 the app with the button
  const kept = isUpdate ? 1 : ease(p - 4), moved = isUpdate ? ease(p - 4) : 0
  o += person(...L.you, narrow ? 0.8 : 1, isUpdate && lit(4) ? C.update : C.app) + text(L.you[0] + (narrow ? 0 : 42), L.you[1] + (narrow ? -38 : 34), isUpdate && lit(4) ? 'the owner' : 'you', { ...dark, anchor: narrow ? 'middle' : 'start' })
  o += box(L.app, C.app, C.line) + page([ax, ay, aw, ah], moved > 0.5 ? C.update : '#cdd6e0', kept) + text(ax + 14, ay + ah - (narrow ? 9 : 11), 'your app', dark) + `<rect x="${ax + aw - (narrow ? 13 : 17)}" y="${ay + ah * 0.26}" width="${narrow ? 13 : 17}" height="${ah * 0.42}" rx="5" fill="#0b57c2"/>`
  // 3 our server
  o += box(L.server, C.band, C.band) + text(sx + (narrow ? 14 : 26), sy + sh / 2 + 6, 'our server')
  // 4 the test, 5 the wish's own machine
  const red = !isUpdate && p > 1.4, green = isUpdate ? p > 2.5 : p > 2.6, tick = (x, y, good) => good ? `<path d="M${x - 9} ${y}l7 8 13-16" fill="none" stroke="${C.good}" stroke-width="5" stroke-linecap="round" stroke-linejoin="round"/>` : `<path d="M${x - 8} ${y - 8}l16 16m0-16l-16 16" stroke="${C.bad}" stroke-width="5" stroke-linecap="round"/>`
  o += box(L.test, C.earth, lit(isUpdate ? 3 : 2) ? hue : C.quiet) + text(tx + 14, ty + (narrow ? 24 : 30), 'the test')
  const quietly = { size: L.s, weight: 500, fill: C.quiet }, r1 = ty + th * 0.55, r2 = ty + th * 0.82
  o += text(tx + 14, r1 + 5, isUpdate ? 'old app' : 'without it', quietly) + text(tx + 14, r2 + 5, isUpdate ? 'new app' : 'with it', quietly) + (isUpdate ? (green ? tick(tx + tw - 24, r1, true) + tick(tx + tw - 24, r2, true) : '') : (red ? tick(tx + tw - 24, r1, false) : '') + (green ? tick(tx + tw - 24, r2, true) : ''))
  const born = isUpdate ? 1 : ease(p - 2)
  o += box(L.machine, isUpdate ? (p > 1.3 ? C.update : C.wish) : born > 0.02 ? C.wish : C.earth, born > 0.02 ? C.wish : C.quiet, 14, born > 0.02 ? '' : 'stroke-dasharray="2 8" stroke-linecap="round"') + (born > 0.02 ? page(L.machine, isUpdate && p > 1.3 ? C.update : '#cdd6e0', born) : '') + text(mx + (narrow ? 9 : 14), my + mh - (narrow ? 9 : 12), narrow ? 'the wish’s machine' : 'the wish’s own machine', { fill: born > 0.02 ? C.line : C.on, size: narrow ? 15 : L.t })
  // 6 the door, 7 the database
  const gap = narrow ? 13 : 18
  o += `<path d="M${dx} ${dy}H${mid - gap}V${dy + dh}H${dx}ZM${mid + gap} ${dy}H${dx + dw}V${dy + dh}H${mid + gap}Z" fill="${C.band}" stroke="${C.quiet}" stroke-width="2"/>` + (narrow ? text(dx - 10, dy + dh - 5, 'the door', { anchor: 'end' }) : text(dx + dw + 14, dy + dh - 6, 'the door'))
  o += drum(bx, by, L.r, C.data) + text(bx + L.r + 12, by + 7, narrow ? 'data' : 'the database')
  if (isUpdate) { const [cx, cy] = L.copy, k = on(1); if (k > 0.02) o += `<g opacity="${k.toFixed(2)}">${drum(cx, cy, L.r, C.ground, C.data, 'stroke-dasharray="7 6"')}${text(cx - L.r - 10, cy + 7, 'copy', { anchor: 'end' })}</g>` }
  // The numbers stand on the ways.
  const y1 = (ay + ah + sy) / 2 + (narrow ? 2 : 0), y2 = (sy + sh + my) / 2
  const places = isUpdate ? [[(bx + L.copy[0]) / 2, by], [mx + mw * 0.24, y2], [(tx + tw + mx) / 2, ty + th * 0.55], [L.you[0], (L.sky + sy) / 2], [mx + mw * 0.76, y1]] : [[ax + aw * 0.3, y1], [tx + tw / 2, y2], [mx + mw * 0.24, y2], [mx + mw * 0.76, y2], [(L.you[0] + 34 + ax) / 2, L.you[1]]]
  return o + places.map(([x, y], i) => disc(x, y, i + 1)).join('')
}
