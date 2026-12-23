import { svelte } from '@sveltejs/vite-plugin-svelte';
import { parse } from 'smol-toml';
import { defineConfig, type Plugin } from 'vitest/config';

/** For the sample data of the guides: the words are the app's, from docs/copy. */
const toml = (): Plugin => ({
  name: 'toml',
  transform(code, id) {
    if (!id.endsWith('.toml')) return null;
    return { code: `export default ${JSON.stringify(parse(code))};`, map: null };
  },
});

export default defineConfig({
  plugins: [svelte(), toml()],
  // Tauri looks for the dev server on exactly this address.
  server: { port: 5173, strictPort: true, host: 'localhost', fs: { allow: ['../..'] } },
  build: {
    target: 'es2023',
    // Keep every asset a file of its own: the content policy has no `data:` fonts.
    assetsInlineLimit: 0,
  },
  test: { include: ['src/**/*.test.ts'] },
});
