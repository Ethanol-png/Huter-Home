import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig } from 'vitest/config';

export default defineConfig({
  plugins: [svelte()],
  // Tauri looks for the dev server on exactly this address.
  server: { port: 5173, strictPort: true, host: 'localhost' },
  build: {
    target: 'es2023',
    // Keep every asset a file of its own: the content policy has no `data:` fonts.
    assetsInlineLimit: 0,
  },
  test: { include: ['src/**/*.test.ts'] },
});
