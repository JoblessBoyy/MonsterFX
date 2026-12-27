import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig } from 'vite'
import { fileURLToPath } from 'node:url'
const here = fileURLToPath(new URL('.', import.meta.url))
export default defineConfig({
  root: here,
  plugins: [svelte()],
  base: './',
  server: { fs: { allow: [here + '..'] } },
  build: { outDir: here + 'dist', emptyOutDir: true, target: 'chrome110', assetsInlineLimit: 0 },
})
