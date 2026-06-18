import { defineConfig } from '@playwright/test';

export default defineConfig({
  testDir: './tests',
  timeout: 30_000,
  use: {
    baseURL: 'http://localhost:3031',
    headless: true,
  },
  webServer: {
    command: 'npm run dev',
    port: 3031,
    timeout: 15_000,
    reuseExistingServer: true,
  },
});
