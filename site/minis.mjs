// node minis.mjs: from the stored pages, public/mini/*.webp (each page small) and src/marks.json (where the wish is on it, and which
// words are not on the page of the other release). Run it again when the stored run changes. Needs ImageMagick.
import { chromium } from 'playwright-core'
import { execFileSync } from 'node:child_process'
import { mkdtempSync, readFileSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
const PEOPLE = { mira: 'teacher-1', iona: 'parent-1', cai: 'parent-2', elia: 'pupil-3', everyone: 'teacher-2' }
// What each wish has added to its page. The sentences of the wishes are in story.json.
const WISH = { mira: ['nav a[href="/missed-deadlines"]', 'main section'], iona: ['main section h2', 'main form button'], cai: ['nav a[href="/this-week"]', 'main section'], elia: ['.handed-in'], everyone: [] }
const W = 1280, H = 800, there = mkdtempSync(join(tmpdir(), 'minis-')), marks = {}
const b = await chromium.launch({ executablePath: process.env.CH }), p = await b.newPage({ viewport: { width: W, height: H }, deviceScaleFactor: 1 })
const small = (from, to, crop) => execFileSync('convert', [from, ...(crop ? ['-crop', crop, '+repage'] : []), '-resize', '400x300!', '-quality', '72', '-define', 'webp:method=6', to])
const words = {}, narrow = {}
for (const when of ['before', 'after']) for (const [who, file] of Object.entries(PEOPLE)) {
  await p.setContent(readFileSync(`src/pages/${file}-${when}.html`, 'utf8').replace('</head>', () => `<style>${readFileSync(`src/pages/${file}-${when}.css`, 'utf8')}</style></head>`))
  await p.setViewportSize({ width: 640, height: 480 }); await p.screenshot({ path: join(there, 'x.png') }); small(join(there, 'x.png'), `public/mini/${who}-${when}.webp`)
  const said = () => p.evaluate(() => { const out = [], walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT); for (let n = walk.nextNode(); n; n = walk.nextNode()) { const t = n.data.replace(/\s+/g, ' ').trim(); if (!t || /School time/.test(t)) continue; const r = document.createRange(); r.selectNodeContents(n); const q = r.getBoundingClientRect(); out.push([t, [q.x, q.y, q.width, q.height].map(Math.round)]) } return out })
  narrow[`${who}-${when}`] = await said(); await p.setViewportSize({ width: W, height: H })
  words[`${who}-${when}`] = await p.evaluate(({ wish, W }) => {
    const rect = (e) => { const r = e.getBoundingClientRect(); return [r.x, r.y, r.width, r.height].map(Math.round) }, said = []
    const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT)
    for (let n = walk.nextNode(); n; n = walk.nextNode()) { const t = n.data.replace(/\s+/g, ' ').trim(); if (t && !/School time|UTC$/.test(t.replace(/^(Deadline|Due date and time): /, ''))) { const r = document.createRange(); r.selectNodeContents(n); said.push([t, rect(r)]) } else if (/^(Deadline|Due date and time): /.test(t)) { const r = document.createRange(); r.selectNodeContents(n); said.push([t, rect(r)]) } }
    return { said, wish: wish.flatMap((q) => [...document.querySelectorAll(q)].slice(0, 6).map(rect)).filter((r) => r[0] < W) }
  }, { wish: WISH[who], W })
}
for (const who of Object.keys(PEOPLE)) for (const [when, other] of [['before', 'after'], ['after', 'before']]) {
  const has = new Set(words[`${who}-${other}`].said.map(([t]) => t)), here = words[`${who}-${when}`]
  marks[`${who}-${when}`] = { wish: here.wish, differs: here.said.filter(([t, r]) => !has.has(t) && r[1] < H).map(([t, r]) => ({ says: t, at: r })), small: narrow[`${who}-${when}`].filter(([t, r]) => !narrow[`${who}-${other}`].some(([u]) => u === t) && r[1] < 480).map(([, r]) => r) }
}
// Iona's app in the run of the wish was kept as a picture, with our own bar of 53 pixels above it.
small('../evidence/golden-1/results/golden-1-2026-12-25-065015/shots/04-parent-1-own.png', 'public/mini/iona-wish.webp', '940x705+260+53')
writeFileSync('src/marks.json', JSON.stringify(marks) + '\n'); await b.close()
