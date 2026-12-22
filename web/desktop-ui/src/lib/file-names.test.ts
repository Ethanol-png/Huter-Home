import { expect, test } from 'vitest';

// Windows doesn't tell `Apps.svelte` and `apps.svelte.ts` apart when one of
// them is imported as `./apps.svelte`, so only the build there would fail.
test('no component and module share a name on Windows', () => {
  const names = Object.keys(import.meta.glob(['../**/*.svelte', '../**/*.svelte.ts'])).map((name) =>
    name.replace(/\.ts$/, '').toLowerCase(),
  );
  expect(names.length).toBeGreaterThan(20);
  expect(names.filter((name, at) => names.indexOf(name) !== at)).toEqual([]);
});
