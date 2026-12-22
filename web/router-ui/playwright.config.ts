import { defineConfig, devices } from '@playwright/test';

// Set this to use a Chromium that is already on the machine.
const executablePath = process.env['HU_CHROMIUM'];

export default defineConfig({
  testDir: 'tests',
  forbidOnly: Boolean(process.env['CI']),
  retries: 0,
  reporter: process.env['CI'] ? 'github' : 'list',
  use: {
    baseURL: 'http://localhost:4174',
    trace: 'retain-on-failure',
    launchOptions: executablePath ? { executablePath } : {},
  },
  // A phone, which is what the page is for.
  projects: [{ name: 'phone', use: { ...devices['Pixel 7'] } }],
  webServer: {
    command: 'pnpm build && pnpm preview',
    url: 'http://localhost:4174',
    reuseExistingServer: !process.env['CI'],
  },
});
