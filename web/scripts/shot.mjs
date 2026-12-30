// Usage: node scripts/shot.mjs <outDir> <name=url> ...
import { chromium } from '@playwright/test';
const [out, ...targets] = process.argv.slice(2);
const browser = await chromium.launch();
for (const t of targets) {
  const [name, url] = [t.slice(0, t.indexOf('=')), t.slice(t.indexOf('=') + 1)];
  for (const [size, viewport] of [['desktop', { width: 1440, height: 900 }], ['mobile', { width: 390, height: 844 }]]) {
    const page = await browser.newPage({ viewport });
    const errors = [];
    page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
    page.on('pageerror', (e) => errors.push(e.message));
    await page.goto(url, { waitUntil: 'networkidle', timeout: 30000 });
    await page.waitForTimeout(1200);
    await page.screenshot({ path: `${out}/${name}-${size}.png` });
    console.log(name, size, 'errors:', errors.length, errors.slice(0, 5));
    await page.close();
  }
}
await browser.close();
