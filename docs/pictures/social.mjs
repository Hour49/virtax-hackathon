#!/usr/bin/env node
// Writes social-preview.png, the picture that a link to the repository shows, from the drawing of draw.py:
//
//     node docs/pictures/social.mjs
//
// It needs Python, and the Chromium of evidence/browser (its README says how to get it). GitHub takes no SVG here.
import { execFileSync } from 'node:child_process'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { BROWSERS } from '../../evidence/browser/browsers.js'

const here = dirname(fileURLToPath(import.meta.url))
const svg = execFileSync('python3', ['-B', join(here, 'draw.py'), '--social'], { encoding: 'utf8' })
const browser = await BROWSERS.chromium()
const page = await browser.newPage({ viewport: { width: 1280, height: 640 } })
await page.setContent(`<body style="margin:0">${svg.replace('<svg ', '<svg style="display:block" ')}`)
await page.screenshot({ path: join(here, 'social-preview.png') })
await browser.close()
