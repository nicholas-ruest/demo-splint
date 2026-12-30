// Record the primary journey as a Playwright trace: node scripts/trace.mjs <url> <zip>
import { chromium } from '@playwright/test';
const [url, out] = process.argv.slice(2);
const browser = await chromium.launch();
const context = await browser.newContext({ viewport: { width: 1280, height: 800 } });
await context.tracing.start({ screenshots: true, snapshots: true, sources: false });
const page = await context.newPage();
await page.goto(url);
await page.getByRole('heading', { name: /choices to make/ }).waitFor();
for (let i = 0; i < 3; i++) await page.locator('#ask .option').first().click();
await page.getByRole('button', { name: 'Replay the repaired demo' }).click();
await page.waitForTimeout(7000);
await context.tracing.stop({ path: out });
await browser.close();
