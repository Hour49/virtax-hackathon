// Written by tools/drawings.py from one-tree.js (sha256 begins ecf97c3eb43b3ed1). Change that file, never this one.
window.ONE_TREE = (() => {
// The one tree: ONE wish on the app that everybody uses. The website and the film draw it with this file, so it has no dependencies.
// layers(p) gives the four layers of an <svg viewBox="0 0 800 680">, from back to front, and oneTree(p) all of them in one text.
// p is the place in the story, any number from 0 to 7, so that each frame of a movement can be drawn:
//   0 the app · 1 Ask: a thin twig · 2 The test first · 3 Build · 4 Try · 5 Keep: a branch of its own · 6 others use the branch · 7 the app gets an update, and the branch grows along
// `shared` is the setting of step 6: 'next' draws three others, dashed. 'real' draws one, solid, because in the one run on virtax one person joined. A box is a machine of their own, never one for all.
// With the update of step 7 nobody else is drawn on the branch, because no run on virtax shows an update of a shared one. In the app, whoever has joined comes along, and only new people wait for the owner's next yes.
// `okay` is the setting of the phase "Checking your wish". With it that phase stands at p = 1.5 and is number 2, and the others move up by one.
// `words: false` leaves out all words. places(p) says where they belong, for whoever sets them in letters of their own.
const BOX = [800, 680]
const TURN = 760
const C = { wood: '#f4f7f8', line: '#1b2340', leaves: ['#cfe6b0', '#bcdc9b', '#dcedc4'], wish: '#f2b134', update: '#6fb1f7', sky: '#dce8ee', bad: '#b8301c', good: '#2f7d4f', quiet: '#4a5573' }
const clamp = (x, a = 0, b = 1) => Math.min(b, Math.max(a, x)), lerp = (a, b, t) => a + (b - a) * t, ease = (x) => { const t = clamp(x); return t * t * (3 - 2 * t) }, f = (n) => n.toFixed(1)
const on = (c, u) => { const v = 1 - u, k = [v * v * v, 3 * v * v * u, 3 * v * u * u, u * u * u]; return [0, 1].map((i) => c.reduce((s, q, j) => s + q[i] * k[j], 0)) }
const bent = (c, u, seed, much) => { const p = on(c, u), a = on(c, Math.max(0, u - 0.02)), b = on(c, Math.min(1, u + 0.02)), dx = b[0] - a[0], dy = b[1] - a[1], l = Math.hypot(dx, dy) || 1, o = (Math.sin(u * 7.3 + seed) * 0.6 + Math.sin(u * 16.1 + seed * 2.7) * 0.4) * Math.sin(u * Math.PI) * much; return { x: p[0] - dy / l * o, y: p[1] + dx / l * o, a: Math.atan2(dy, dx) } }
/** The outline of a limb that gets thinner, up to `grown` of its length. */
function limb(l, extra = 0, grown = 1) {
  const n = 26, left = [], right = []
  for (let i = 0; i <= n; i++) { const u = i / n * grown, p = bent(l.c, u, l.seed, l.much), w = lerp(l.w0, l.w1, Math.pow(u, 0.8)) / 2 * (grown < 1 ? Math.min(1, (1 - i / n) * 4 + 0.3) : 1) + extra; left.push(`${f(p.x - Math.sin(p.a) * w)} ${f(p.y + Math.cos(p.a) * w)}`); right.push(`${f(p.x + Math.sin(p.a) * w)} ${f(p.y - Math.cos(p.a) * w)}`) }
  const t = lerp(l.w0, l.w1, Math.pow(grown, 0.8)) / 2 * (grown < 1 ? 0.3 : 1) + extra; return `M${left.join('L')}A${f(t)} ${f(t)} 0 0 0 ${right.reverse().join('L')}Z`
}
const leaf = (x, y, angle, size, fill, line = C.line) => size < 0.05 ? '' : `<path d="M0 0C-7 5-7 15 0 23C7 15 6 5 0 0Z" transform="translate(${f(x)} ${f(y)}) rotate(${f(angle * 57.3)}) scale(${size.toFixed(2)})" fill="${fill}" stroke="${line}" stroke-width="${(2 / size).toFixed(2)}" stroke-linejoin="round"/>`
/** The curves are written with the wish on the right, and turned round: it grows to the left, towards the app that stands beside the tree. */
const turn = (l) => ({ ...l, c: l.c.map(([x, y]) => [TURN - x, y]) })
const limbs = [
  { c: [[300, 690], [288, 540], [310, 420], [298, 300]], w0: 74, w1: 40, seed: 1, much: 7, bare: true },
  { c: [[296, 438], [232, 392], [150, 372], [84, 268]], w0: 28, w1: 7, seed: 2, much: 9 },
  { c: [[299, 340], [262, 262], [196, 226], [164, 122]], w0: 26, w1: 7, seed: 3, much: 8 },
  { c: [[298, 330], [298, 240], [322, 166], [296, 74]], w0: 40, w1: 7, seed: 4, much: 9 },
  { c: [[301, 322], [340, 258], [404, 232], [432, 128]], w0: 24, w1: 7, seed: 5, much: 8 },
  { c: [[196, 372], [172, 330], [176, 280], [142, 226]], w0: 12, w1: 5, seed: 6, much: 5 },
  { c: [[214, 236], [160, 226], [120, 206], [92, 162]], w0: 11, w1: 5, seed: 7, much: 5 },
  { c: [[309, 176], [346, 150], [368, 112], [372, 62]], w0: 11, w1: 5, seed: 8, much: 5 },
  { c: [[306, 196], [268, 158], [240, 116], [234, 66]], w0: 11, w1: 5, seed: 9, much: 5 },
  { c: [[386, 238], [430, 234], [466, 214], [492, 176]], w0: 10, w1: 5, seed: 10, much: 5 },
  { c: [[128, 330], [92, 336], [60, 330], [28, 300]], w0: 10, w1: 5, seed: 15, much: 4 },
  { c: [[414, 190], [398, 160], [404, 128], [396, 92]], w0: 9, w1: 5, seed: 16, much: 4 },
].map(turn)
/** What grows on the trunk with an update: a new top, with leaves in the update's colour. */
const fresh = [{ c: [[297, 100], [292, 78], [306, 60], [300, 40]], w0: 11, w1: 5, seed: 11, much: 4 }, { c: [[170, 146], [150, 108], [154, 84], [140, 46]], w0: 9, w1: 4, seed: 12, much: 4 }, { c: [[428, 150], [444, 114], [440, 86], [456, 50]], w0: 9, w1: 4, seed: 13, much: 4 }].map(turn)
const twig = (own, along, low = 0) => turn({ c: [[306, 470], [410, 474], [540, 462], [lerp(660, 690, along), lerp(344, 306, along) + low]], w0: lerp(11, 30, own), w1: lerp(4.5, 11, own), seed: 14, much: 9 })
function leavesOn(l, from, count, size, fill, grown = 1, swing = 0) { let out = ''; for (let i = 0; i < count; i++) { const u = lerp(from, 1, (i + 0.5) / count), p = bent(l.c, u, l.seed, l.much), side = i % 2 ? 1 : -1, much = ease(clamp(grown * 1.6 - (u - from) / (1 - from) * 0.6)), k = (Math.sin(i * 12.9 + l.seed * 4.1) + 1) / 2; if (i === count - 1) out += leaf(p.x, p.y, p.a - Math.PI / 2 + swing, size * 1.05 * much, fill(i)); else out += leaf(p.x, p.y, p.a - Math.PI / 2 + side * (0.75 + k * 0.5) + swing, size * (0.85 + k * 0.35) * much, fill(i)) } return out }
/** The phases on the twig: when each is done, where it stands, and whether its name is above the twig. */
const stations = (okay) => [...(okay ? [{ p: 1.5, u: 0.175, name: 'Checking your wish', above: true }] : []), { p: 2, u: 0.33, name: 'The test first' }, { p: 3, u: 0.61, name: 'Build' }, { p: 4, u: 0.82, name: 'Try' }].map((s, i, all) => ({ ...s, n: i + 2, from: i ? all[i - 1].p : 1 }))
const twigAt = (p, real, small = false) => { const own = ease(p - 4), along = ease(p - 6), others = ease(p - 5) * (1 - along), t = small ? twig(own, 0, 26) : twig(own, along); return real ? { ...t, w0: t.w0 + 22 * others, w1: t.w1 + 12 * others } : t }
/** Where the others stand on the twig. */
const JOINED = { next: [0.26, 0.52, 0.78], real: [0.3] }
/** Where things are, in the units of BOX: the tip of the twig as far as it has grown, the phases, the others of step 6, the new leaves of step 7, and the trunk. */
function places(p, { shared = 'next', okay = false } = {}) {
  const t = twigAt(p, shared === 'real'), at = (u) => { const q = bent(t.c, u, 14, 9); return { x: q.x, y: q.y } }
  return { tip: at(Math.max(0.02, ease(p))), phases: stations(okay).map((s) => ({ n: s.n, name: s.name, above: !!s.above, ...at(s.u) })), others: JOINED[shared].map((u, i) => { const q = at(u); return { x: q.x, y: q.y + 74 + 6 * i } }), fresh: { x: 272, y: 62 }, trunk: { x: TURN - 260, y: 566 } }
}
const text = (x, y, words, size, weight = 640, anchor = 'middle') => `<text x="${f(x)}" y="${f(y)}" text-anchor="${anchor}" font-size="${f(size)}" font-weight="${weight}" fill="${C.line}">${words}</text>`
/** The name of a phase above the twig: in two lines that end at its number, between the twig and the trunk. */
const named = (q, name, size, active) => name.split(/ (.+)/).slice(0, 2).map((line, i) => text(q.x + 14, q.y - 46 - (1 - i) * 25 * size, line, 21 * size, active ? 700 : 600, 'end')).join('')
/** `size` makes the words larger, for a tree that stands small on a phone. There only the phase of now has its name. `left` is the free room beside the picture, in its units: the name of the wish may stand there. */
function layers(p, { size = 1, words = true, now = Math.round(p * 2) / 2, shared = 'next', okay = false, name = 'Mira', left = 0 } = {}) {
  const real = shared === 'real', ask = ease(p), own = ease(p - 4), along = ease(p - 6), others = ease(p - 5) * (1 - along), t = twigAt(p, real, size > 1.35), all = stations(okay)
  const green = (l) => (i) => C.leaves[(i * 5 + l.seed) % 3], wood = [...limbs.map((l, i) => i ? l : { ...l, w0: l.w0 + 9 * along, w1: l.w1 + 5 * along })], young = along > 0.02 ? fresh : []
  // The wish begins behind the trunk. In a small picture its tip is lower and stays where it is with an update, so that its name has air above it.
  const wish = ask > 0.01 ? `<path d="${limb(t, own > 0.5 ? 2.4 : 2, ask)}" fill="${C.line}"/><path d="${limb(t, 0, ask)}" fill="${C.wish}"/>${!real && others > 0.02 ? `<path d="${limb({ ...t, w0: t.w0 + 34, w1: t.w1 + 30 })}" fill="none" opacity="${others.toFixed(2)}" stroke="${C.line}" stroke-width="3" stroke-dasharray="1 7" stroke-linecap="round"/>` : ''}` : ''
  // First all lines, then all fillings, so that no line runs through where limbs meet. Each filling is a path of its own: in one path a browser leaves a hairline where two of them overlap.
  const tree = `<path d="${wood.map((l) => limb(l, 3.2)).join('')}${young.map((l) => limb(l, 3.2, along)).join('')}" fill="${C.line}"/>${[...wood.map((l) => limb(l)), ...young.map((l) => limb(l, 0, along))].map((d) => `<path d="${d}" fill="${C.wood}" stroke="${C.wood}" stroke-width="2"/>`).join('')}`
    + limbs.map((l) => l.bare ? '' : leavesOn(l, l.w0 > 15 ? 0.42 : 0.2, l.w0 > 15 ? 12 : 8, 1.8, green(l))).join('') + young.map((l) => leavesOn(l, 0.1, 5, 1.6, () => C.update, along)).join('')
  let front = ''
  // The change that the AI builds: the first small leaves. A yes makes them a branch full of them.
  const built = ease(p - 2); if (built > 0.02) front += leavesOn(t, 0.5, own > 0.02 ? 11 : 6, lerp(1, 2, own), () => C.wish, built)
  if (along > 0.4) { const e = bent(t.c, 0.3, 14, 9), k = ease(along * 2 - 0.8); front += leaf(e.x, e.y - 8, e.a - 0.9, 1.7 * k, C.update) + leaf(e.x - 46, e.y - 8, e.a - 2.1, 1.6 * k, C.update) }
  if (others > 0.02) {
    const pen = real ? `stroke="${C.line}" stroke-width="2.6"` : `stroke="${C.line}" stroke-width="3" stroke-dasharray="1 7" stroke-linecap="round"`
    front += `<g opacity="${others.toFixed(2)}">`
    for (const [i, u] of JOINED[shared].entries()) { const q = bent(t.c, u, 14, 9), y = q.y + 46 + 6 * i, fill = real ? C.wood : 'none'; front += `<path d="M${f(q.x)} ${f(q.y + (real ? 14 : 28))}V${f(y)}" fill="none" ${pen}/><g transform="translate(${f(q.x)} ${f(y)})"><rect x="-27" width="54" height="56" rx="10" fill="${real ? C.wish : 'none'}" ${pen}/><circle cy="21" r="8.5" fill="${fill}" ${pen}/><path d="M-15 46C-15 35-9 32 0 32S15 35 15 46" fill="${fill}" ${pen}/></g>` }
    front += '</g>'
  }
  if (!words) return [wish, tree, front, '']
  // The words. Each name of a thing stands once, where the thing happens.
  let said = text(TURN - 252, size > 1 ? 566 : 562, 'the app that', 20 * size, 600, 'start') + text(TURN - 252, (size > 1 ? 566 : 562) + 24 * size, 'everybody uses', 20 * size, 600, 'start')
  // The wish has its name from the first moment, and it goes along with the tip. While the wish is checked, there is no copy yet.
  const tip = bent(t.c, Math.max(0.02, ask), 14, 9), x = Math.max(14 - left, tip.x - 86 * size - (ask > 0.9 ? left : 0)), come = ease(ask * 5 - 0.6), copied = ask > 0.9 && (!okay || p > 1.75)
  if (come > 0.02) {
    const y = tip.y - lerp(24, size > 1.35 ? 50 : 58, own), others_ = p >= 5.5 && p <= 6.5, second = p < 4.5 ? 'a copy (a fork)' : !others_ ? 'a branch of its own' : real ? 'a shared branch' : 'next: a shared branch'
    said += `<g opacity="${come.toFixed(2)}">${text(x, y - (copied ? 24 * size : 0), p < 4.5 ? `${name}’s wish` : others_ ? 'Others can use it' : `${name}’s version`, 22 * size, 700, 'start')}${copied ? text(x, y, second, 20 * size, 560, 'start') : ''}</g>`
  }
  if (along > 0.6) said += `<g opacity="${ease(along * 2.5 - 1.5).toFixed(2)}">${text(272, 62, 'new in the app', 20 * size, 640, 'end')}</g>`
  const gone = 1 - ease(own * 1.6)
  if (gone > 0.02) for (const s of all) {
    const k = ease((p - s.from) / (s.p - s.from) * 1.5); if (k < 0.02) continue
    const q = bent(t.c, s.u, 14, 9), r = 17 * k * Math.sqrt(size), active = now === s.p, d = s.above ? -1 : 1
    said += `<g opacity="${gone.toFixed(2)}"><circle cx="${f(q.x)}" cy="${f(q.y)}" r="${f(r)}" fill="${active ? C.line : C.wood}" stroke="${C.line}" stroke-width="2.6"/><text x="${f(q.x)}" y="${f(q.y + 6.5 * Math.sqrt(size))}" text-anchor="middle" font-size="${f(19 * Math.sqrt(size))}" font-weight="700" fill="${active ? C.wood : C.line}" opacity="${k.toFixed(2)}">${s.n}</text>${size < 1.35 || active ? `<path d="M${f(q.x)} ${f(q.y + d * r)}V${f(q.y + d * 38)}" stroke="${C.line}" stroke-width="2"/>${s.above ? named(q, s.name, size, active) : text(q.x, q.y + 40 + 20 * size, s.name, 21 * size, active ? 700 : 600)}` : ''}</g>`
  }
  // What was tested stays so: one tick on the branch, with its word, as long as nobody else stands there.
  const kept = ease(own * 2 - 1) * (1 - ease(p - 5))
  if (kept > 0.02) { const q = bent(t.c, 0.4, 14, 9); said += `<g opacity="${kept.toFixed(2)}"><circle cx="${f(q.x)}" cy="${f(q.y)}" r="16" fill="${C.wood}" stroke="${C.line}" stroke-width="2.6"/><path d="M${f(q.x - 7)} ${f(q.y + 0.5)}l5 5.5 9-11" fill="none" stroke="${C.line}" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"/>${text(q.x - 60 * (size - 1), q.y + 38 + 20 * size, 'tested, and tried', 20 * size, 600)}</g>` }
  return [wish, tree, front, said]
}
const oneTree = (p, options) => layers(p, options).join('')
return { BOX, places, layers, oneTree };
})();
