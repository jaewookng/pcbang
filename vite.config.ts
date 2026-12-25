import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig } from 'vite'

// Two builds from one source: the screens, which the Python server hands out, and the small page
// that ships inside the Windows app for as long as the server is not up yet.
export default defineConfig(({ mode }) => ({
  plugins: [svelte({ configFile: false })],
  build:
    mode === 'shell'
      ? { outDir: 'src-tauri/local', emptyOutDir: true, rollupOptions: { input: 'starting.html' } }
      : { outDir: 'server/pcbang/web', emptyOutDir: true },
  server: {
    proxy: {
      '/api': 'http://127.0.0.1:8787',
      '/ws': { target: 'ws://127.0.0.1:8787', ws: true },
    },
  },
}))
