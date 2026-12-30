// Drive the primary workflow and capture each state: node scripts/flow.mjs <url> <outDir>
import { chromium, devices } from '@playwright/test';
const [url, out] = process.argv.slice(2);
const browser = await chromium.launch();
for (const [size, opts] of [['desktop', { viewport: { width: 1440, height: 900 } }], ['mobile', devices['Pixel 7']]]) {
  const page = await browser.newPage(opts);
  const errors = [];
  page.on('console', (m) => m.type() === 'error' && errors.push(m.text().slice(0, 160)));
  page.on('pageerror', (e) => errors.push(e.message));
  await page.goto(url);
  await page.getByRole('heading', { name: /choices to make/ }).waitFor();
  await page.waitForTimeout(800);
  await page.screenshot({ path: `${out}/${size}-failed.png` });
  for (let i = 0; i < 3; i++) await page.locator('#ask .option').first().click();
  await page.getByRole('heading', { name: 'All 4 steps load offline' }).waitFor();
  await page.locator('#reel button').nth(1).click();
  await page.waitForTimeout(800);
  await page.screenshot({ path: `${out}/${size}-repaired.png` });
  console.log(size, 'berths:', await page.frameLocator('#preview').locator('#berths li').count(), 'errors:', errors);
  if (size === 'mobile') {
    await page.locator('#repair').scrollIntoViewIfNeeded();
    await page.screenshot({ path: `${out}/mobile-panel.png` });
  }
  await page.close();
}
await browser.close();
