import { defineConfig } from 'vite'

export default defineConfig({
  build: {
    target: 'es2022', assetsInlineLimit: 0, modulePreload: { polyfill: false },
    rollupOptions: { input: ['index.html', '404.html', 'film/index.html'] },
  },
})
