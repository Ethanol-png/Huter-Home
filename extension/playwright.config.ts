import { defineConfig } from '@playwright/test';

/**
 * Runs in Playwright's Chromium by default. Set GUARD_BROWSER to the path of another Chromium
 * browser to test that one, for example /usr/bin/microsoft-edge.
 */
export default defineConfig({
  testDir: 'test/e2e',
  fullyParallel: true,
  forbidOnly: Boolean(process.env.CI),
  timeout: 30_000,
  reporter: [['list']],
});
