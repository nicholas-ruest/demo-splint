import { defineConfig, devices } from '@playwright/test';
const external = process.env.BASE_URL;
export default defineConfig({
  testDir: 'e2e',
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  use: { baseURL: external ?? 'http://localhost:4317/', trace: 'retain-on-failure' },
  webServer: external ? undefined : { command: 'npm run preview', url: 'http://localhost:4317/', reuseExistingServer: !process.env.CI },
  projects: [
    { name: 'desktop', use: { ...devices['Desktop Chrome'], viewport: { width: 1440, height: 900 } } },
    { name: 'mobile', use: { ...devices['Pixel 7'] } },
  ],
});
