// Held-out user journeys. Every test honours baseURL, so it also runs against a subpath deploy.
import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';
import { readFileSync } from 'node:fs';
import { crc32 } from 'node:zlib';

/** Minimal stored ZIP, so hostile entry names can be written exactly. */
function zip(entries: [string, string][]): Buffer {
  const local: Buffer[] = [];
  const central: Buffer[] = [];
  let offset = 0;
  for (const [name, body] of entries) {
    const n = Buffer.from(name);
    const d = Buffer.from(body);
    const l = Buffer.alloc(30);
    l.writeUInt32LE(0x04034b50, 0);
    l.writeUInt16LE(20, 4);
    l.writeUInt32LE(crc32(d), 14);
    l.writeUInt32LE(d.length, 18);
    l.writeUInt32LE(d.length, 22);
    l.writeUInt16LE(n.length, 26);
    const c = Buffer.alloc(46);
    c.writeUInt32LE(0x02014b50, 0);
    c.writeUInt16LE(20, 4);
    c.writeUInt16LE(20, 6);
    l.copy(c, 16, 14, 26);
    c.writeUInt16LE(n.length, 28);
    c.writeUInt32LE(offset, 42);
    local.push(l, n, d);
    central.push(c, n);
    offset += 30 + n.length + d.length;
  }
  const dir = Buffer.concat(central);
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0);
  end.writeUInt16LE(entries.length, 8);
  end.writeUInt16LE(entries.length, 10);
  end.writeUInt32LE(dir.length, 12);
  end.writeUInt32LE(offset, 16);
  return Buffer.concat([...local, dir, end]);
}

const options = (page: Page) => page.locator('#ask .option');
const asking = (page: Page) => page.locator('#ask h2');
const done = 'All 4 steps load offline';

async function load(page: Page) {
  await page.goto('./');
  await expect(asking(page)).toHaveText('3 choices to make');
}
async function choose(page: Page, times: number) {
  for (let i = 0; i < times; i++) await options(page).first().click();
}
const upload = (page: Page, name: string, buffer: Buffer) =>
  page.locator('#file').setInputFiles({ name, mimeType: 'application/zip', buffer });

test('three choices repair the sample, then it replays to the last step', async ({ page }) => {
  await load(page);
  await expect(page.getByRole('button', { name: /Build in berths\.json/ })).toBeVisible();
  await choose(page, 3);
  await expect(asking(page)).toHaveText(done);
  await page.getByRole('button', { name: 'Replay the repaired demo' }).click();
  await expect(page.locator('#step-title')).toHaveText(/^1\./);
  await expect(page.locator('#step-title')).toHaveText(/^4\./, { timeout: 10_000 });
  await expect(page.locator('#verdict')).toContainText('Loads');
  await expect(page.locator('#play')).toHaveText('Replay demo', { timeout: 5_000 });
});

test('the repaired berth page shows five berth rows in the preview', async ({ page }) => {
  await load(page);
  await choose(page, 3);
  await page.locator('#reel button').nth(1).click();
  await expect(page.frameLocator('#preview').locator('#berths li')).toHaveCount(5);
});

test('As received shows the untouched upload and keeps the choices', async ({ page }) => {
  await load(page);
  await choose(page, 3);
  await page.locator('#reel button').first().click();
  await page.locator('#as-received').click();
  await expect(page.locator('#as-received')).toHaveAttribute('aria-pressed', 'true');
  await expect(page.locator('#repaired')).toHaveAttribute('aria-pressed', 'false');
  await expect(page.locator('#verdict')).toContainText(/Broken|Needs your call/);
  await expect(page.locator('#fix')).toBeHidden();
  await page.locator('#repaired').click();
  await expect(page.locator('#verdict')).toContainText('Loads');
  await expect(asking(page)).toHaveText(done);
});

test('hostile or unreadable uploads keep the accepted demo and choices', async ({ page }) => {
  await load(page);
  await choose(page, 1);
  const bundle = await page.locator('#bundle').textContent();
  const bad: [string, Buffer][] = [
    ['garbage.zip', Buffer.from('not a zip at all')],
    ['traversal.zip', zip([['index.html', '<p>x'], ['../evil.js', '1']])],
    ['nopage.zip', zip([['readme.txt', 'x']])],
    ['empty.zip', zip([])],
    ['huge.zip', Buffer.alloc(8 * 1024 * 1024 + 1)],
  ];
  for (const [name, bytes] of bad) {
    await upload(page, name, bytes);
    await expect(page.getByRole('alert')).toContainText(name);
    await expect(page.getByRole('alert')).toContainText('still loaded');
    await expect(page.locator('#bundle')).toHaveText(bundle!);
    await expect(asking(page)).toHaveText('2 choices to make');
    await expect(page.locator('#undo')).toBeEnabled();
  }
});

test('markup in an uploaded file is shown as text, never run by the app', async ({ page }) => {
  await load(page);
  await upload(page, '<img src=x onerror=window.pwned=1>.zip', zip([
    ['index.html', '<a href="two.html">t</a>'],
    ['demo-journey.json', JSON.stringify({ steps: [{ title: '<img src=x onerror=window.pwned=1>', page: 'index.html' }] })],
  ]));
  await expect(page.locator('#step-title')).toHaveText('1. <img src=x onerror=window.pwned=1>');
  expect(await page.evaluate(() => (window as unknown as { pwned?: number }).pwned)).toBeUndefined();
});

test('saved choices can be restored after a reload', async ({ page }) => {
  await load(page);
  await choose(page, 2);
  await page.reload();
  await expect(asking(page)).toHaveText('3 choices to make');
  await page.getByRole('button', { name: 'Restore them' }).click();
  await expect(asking(page)).toHaveText('One choice left');
  await expect(page.locator('#done')).toContainText('Your choices (2)');
  await expect(page.getByRole('alert')).toBeHidden();
});

test('undo steps back one choice at a time and stays undone after reload', async ({ page }) => {
  await load(page);
  await expect(page.locator('#undo')).toBeDisabled();
  await choose(page, 3);
  await page.locator('#undo').click();
  await expect(asking(page)).toHaveText('One choice left');
  await page.locator('#undo').click();
  await page.locator('#undo').click();
  await expect(asking(page)).toHaveText('3 choices to make');
  await expect(page.locator('#undo')).toBeDisabled();
  await page.reload();
  await expect(asking(page)).toHaveText('3 choices to make');
  await expect(page.getByRole('button', { name: 'Restore them' })).toHaveCount(0);
});

async function keyboardRepair(page: Page) {
  await load(page);
  for (let i = 0; i < 60; i++) {
    if (await options(page).first().evaluate((n) => n === document.activeElement)) break;
    await page.keyboard.press('Tab');
  }
  await expect(options(page).first()).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(asking(page)).toHaveText('2 choices to make');
  await expect(options(page).first()).toBeFocused();
  await page.keyboard.press('Space');
  await expect(asking(page)).toHaveText('One choice left');
  await expect(options(page).first()).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(asking(page)).toHaveText(done);
  await expect(page.getByRole('button', { name: 'Replay the repaired demo' })).toBeFocused();
}

test('keyboard only: focus follows each choice to the next one', async ({ page }) => {
  await keyboardRepair(page);
});

test('keyboard only: focus is not lost when Replay is activated', async ({ page }) => {
  await keyboardRepair(page);
  await page.keyboard.press('Enter');
  await expect(page.locator('#play')).toHaveText('Stop');
  expect(await page.evaluate(() => document.activeElement?.tagName)).not.toBe('BODY');
});

test('export and receipt download', async ({ page }) => {
  await load(page);
  await choose(page, 3);
  let waiting = page.waitForEvent('download');
  await page.locator('#export').click();
  const archive = await waiting;
  expect(archive.suggestedFilename()).toBe('demo-repaired.zip');
  expect(readFileSync(await archive.path()).subarray(0, 4).toString('latin1')).toBe('PK\u0003\u0004');
  const bytes = readFileSync(await archive.path());
  waiting = page.waitForEvent('download');
  await page.locator('#receipt').click();
  const receipt = await waiting;
  expect(receipt.suggestedFilename()).toBe('demo-splint-receipt.json');
  const json = JSON.parse(readFileSync(await receipt.path(), 'utf8'));
  expect(json.schema).toBe('demo-splint/receipt@1');
  expect(json.steps).toHaveLength(4);
  expect(json.steps.every((s: { truth: string }) => s.truth === 'Works')).toBe(true);
  expect(json.changed_files.length).toBeGreaterThan(0);
  await upload(page, 'again.zip', bytes);
  await expect(page.locator('#bundle')).toContainText('all 4 steps loaded as received');
});

test('no console errors on load', async ({ page }) => {
  const errors: string[] = [];
  page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
  page.on('pageerror', (e) => errors.push(e.message));
  await load(page);
  await page.waitForTimeout(1500);
  expect(errors).toEqual([]);
});

test('the page never scrolls sideways', async ({ page }) => {
  const overflow = () => page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
  await load(page);
  expect(await overflow(), 'initial').toBeLessThanOrEqual(0);
  await page.locator('#as-received').click();
  expect(await overflow(), 'as received').toBeLessThanOrEqual(0);
  await page.locator('#repaired').click();
  await choose(page, 3);
  expect(await overflow(), 'repaired').toBeLessThanOrEqual(0);
  await upload(page, `${'long'.repeat(60)}.zip`, Buffer.from('bad'));
  await expect(page.getByRole('alert')).toBeVisible();
  expect(await overflow(), 'error with a long file name').toBeLessThanOrEqual(0);
  const long = `${'x'.repeat(150)}.html`;
  await upload(page, 'long.zip', zip([['index.html', `<a href="${long}">n</a>`], [long, `<img src="${'y'.repeat(200)}.png">`]]));
  await page.locator('#reel button').nth(1).click();
  expect(await overflow(), 'long paths').toBeLessThanOrEqual(0);
});

test('accessibility: no serious violations initially, repaired, or after an error', async ({ page }) => {
  // The preview frames hold the uploaded demo, not this app's interface.
  const scan = async (state: string) => {
    const result = await new AxeBuilder({ page }).exclude('#preview').exclude('.thumb').analyze();
    const bad = result.violations
      .filter((v) => v.impact === 'serious' || v.impact === 'critical')
      .map((v) => `${v.id}: ${v.nodes.map((n) => n.target.join(' ')).join(', ')}`);
    expect.soft(bad, state).toEqual([]);
  };
  await load(page);
  await scan('initial');
  await choose(page, 3);
  await scan('repaired');
  await upload(page, 'garbage.zip', Buffer.from('bad'));
  await expect(page.getByRole('alert')).toBeVisible();
  await scan('error');
});
