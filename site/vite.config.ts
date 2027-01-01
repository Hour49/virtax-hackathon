import { readFileSync } from 'node:fs'
import { defineConfig } from 'vite'

/** film.json is the only place that names the film. folder.py puts the file at the same address. */
const film = JSON.parse(readFileSync(new URL('film.json', import.meta.url), 'utf8')) as { sha256: string; seconds: number }, whole = Math.round(film.seconds)
const FILM = `/film/wishtree-${film.sha256.slice(0, 8)}.mp4`, LENGTH = `${Math.floor(whole / 60)} minutes ${whole % 60} seconds`

export default defineConfig({
  plugins: [{ name: 'film', transformIndexHtml: { order: 'pre', handler: (html) => html.replaceAll('{{film}}', FILM).replaceAll('{{film-length}}', LENGTH) } }],
  build: {
    target: 'es2022', assetsInlineLimit: 0, modulePreload: { polyfill: false },
    rollupOptions: { input: ['index.html', '404.html', 'film/index.html'] },
  },
})
