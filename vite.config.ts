import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig } from 'vite'

// Two builds from one source: the counter's page, which the Python server hands out, and the window on a PC, which is
// part of the Windows app.
export default defineConfig(({ mode }) => ({
  plugins: [svelte({ configFile: false })],
  build:
    mode === 'pc'
      ? { outDir: 'src-tauri/local', emptyOutDir: true, rollupOptions: { input: 'pc.html' } }
      : { outDir: 'server/pcbang/web', emptyOutDir: true },
  server: {
    proxy: {
      '/api': 'http://127.0.0.1:8787',
      '/ws': { target: 'ws://127.0.0.1:8787', ws: true },
    },
  },
}))
