import { defineConfig } from 'vite'

export default defineConfig({
  build: {
    target: 'es2022', assetsInlineLimit: 0, modulePreload: { polyfill: false },
    rollupOptions: { input: { a: 'design-a.html', b: 'design-b.html' } },
  },
})
