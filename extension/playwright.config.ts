import { defineConfig } from '@playwright/test';

/**
 * Runs in Playwright's Chromium by default. Set GUARD_BROWSER to the path of another Chromium
 * browser to test that one, for example /usr/bin/microsoft-edge.
 */
export default defineConfig({
  projects: [
    { name: 'e2e', testDir: 'test/e2e' },
    { name: 'lists', testDir: 'test/lists' },
    { name: 'perf', testDir: 'test/perf' },
  ],
  fullyParallel: true,
  forbidOnly: Boolean(process.env.CI),
  timeout: 30_000,
  reporter: [['list']],
});
