#!/usr/bin/env node
// Writes shapes.json: what the website's two drawings give for the README's pictures, so that draw.py needs only Python.
//
//     node docs/pictures/shapes.mjs            writes shapes.json beside this script
//     node docs/pictures/shapes.mjs --check    says whether the stored file is what it would write now, and changes nothing
//
// The drawings are site/src/one-tree.js and site/src/one-diagram.js. The website and the film draw with the same two
// files, so the README shows the same tree and the same diagram. Run this after one of them has changed, then draw.py.
// Nothing of a drawing is changed here: the tree comes without its words (draw.py sets them, larger, at the places
// that the drawing names), the diagrams with theirs.
import { createHash } from 'node:crypto'
import { readFileSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { BOX, layers, places } from '../../site/src/one-tree.js'
import { boxOf, oneDiagram, spots } from '../../site/src/one-diagram.js'

const here = dirname(fileURLToPath(import.meta.url)), source = join(here, '../../site/src')
const sha = (file) => createHash('sha256').update(readFileSync(join(source, file))).digest('hex')
const round = (value) => typeof value === 'number' ? Math.round(value * 10) / 10 : Array.isArray(value) ? value.map(round) : value && typeof value === 'object' ? Object.fromEntries(Object.entries(value).map(([k, v]) => [k, round(v)])) : value

// The stages of the one wish that the top picture shows: 1 Ask, 4 Try, 5 Keep, 6 others can use it (one person, solid:
// sharing ran once on virtax, with one person joining).
const STAGES = [1, 4, 5, 6]
const NAME = 'Mira'
const crown = layers(1, { words: false })[1]
const stages = {}
for (const p of STAGES) {
  const [wish, tree, front] = layers(p, { words: false, shared: 'real' })
  // The tree itself is the same in every stage up to 6, so the picture holds it once.
  if (tree !== crown) throw new Error(`the tree of stage ${p} is not that of stage 1`)
  stages[p] = { wish, front, places: round(places(p, { shared: 'real' })), places_okay: round(places(p, { shared: 'real', okay: true })) }
}
const made = {
  about: 'Written by shapes.mjs from site/src/one-tree.js and site/src/one-diagram.js: change those files, never this one. '
    + 'draw.py reads it. "okay" is the drawing with the phase "Checking your wish".',
  from: { 'one-tree.js': sha('one-tree.js'), 'one-diagram.js': sha('one-diagram.js') },
  tree: { box: BOX, crown, stages },
  diagram: {
    box: boxOf(false),
    wish: { plain: oneDiagram('wish', 5, { name: NAME }), okay: oneDiagram('wish', 5, { name: NAME, okay: true }) },
    // In a picture that stands still the person of an update is the owner, who decides at step 4.
    update: oneDiagram('update', 3, { name: NAME, owner: true }),
    app: round(spots('wish').app),
  },
}
const text = JSON.stringify(made, null, 1) + '\n', path = join(here, 'shapes.json')
if (process.argv[2] === '--check') {
  let stored = ''
  try { stored = readFileSync(path, 'utf8') } catch { /* no file yet: it differs */ }
  if (stored !== text) { console.error('shapes.json is not what shapes.mjs writes now: run it, then draw.py'); process.exit(1) }
} else if (process.argv.length > 2) {
  console.error('shapes.mjs: no arguments, or --check'); process.exit(2)
} else {
  writeFileSync(path, text)
  console.log(`shapes.json: ${text.length} signs`)
}
