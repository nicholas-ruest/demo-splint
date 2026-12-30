import { expect, test } from '@playwright/test';

// Tracing injects a script into the sandbox="" thumbnail frames, which Chromium then logs as an
// error. That is the test runner's noise, not the app's, so tracing is off here.
test.use({ trace: 'off' });

test('no console errors on load', async ({ page }) => {
  const errors: string[] = [];
  page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
  page.on('pageerror', (e) => errors.push(e.message));
  await page.goto('./');
  await expect(page.locator('#ask h2')).toHaveText('3 choices to make');
  await page.waitForTimeout(1500);
  expect(errors).toEqual([]);
});
