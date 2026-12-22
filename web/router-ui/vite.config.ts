import { svelte } from '@sveltejs/vite-plugin-svelte';
import { parse } from 'smol-toml';
import { defineConfig, type Plugin } from 'vitest/config';

/** The words are the app's, from docs/copy, so that both say the same. */
const toml = (): Plugin => ({
  name: 'toml',
  transform(code, id) {
    if (!id.endsWith('.toml')) return null;
    return { code: `export default ${JSON.stringify(parse(code))};`, map: null };
  },
});

export default defineConfig({
  // Served at /hueter/ on the router.
  base: './',
  plugins: [svelte(), toml()],
  build: { target: 'es2023', assetsInlineLimit: 0 },
  server: { fs: { allow: ['../..'] } },
  test: { include: ['src/**/*.test.ts'] },
});
