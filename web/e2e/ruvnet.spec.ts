// The ruvnet-backed steps in the production build: a recording repairs real data loading, secrets
// stop an export until decided, and a changed copy is named.
import { expect, test, type Page } from '@playwright/test';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

const options = (page: Page) => page.locator('#ask .option');
async function load(page: Page) {
  await page.goto('./');
  await expect(page.locator('#ask h2')).toHaveText('3 choices to make');
}
async function save(page: Page, button: string, path: string) {
  const waiting = page.waitForEvent('download');
  await page.locator(button).click();
  await (await waiting).saveAs(path);
}

test('a recording supplies the server data, secrets blanked, and it runs from a folder', async ({ page }) => {
  await load(page);
  await page.locator('#recover summary').click();
  await page.locator('#har-sample').click();
  await expect(page.locator('#recover-status')).toContainText('1 request can now use the recorded answer');
  await page.locator('.option', { hasText: 'Use the recorded server answer' }).first().click();
  for (let i = 0; i < 4; i++) {
    if (!(await options(page).count())) break;
    await options(page).first().click();
  }
  await expect(page.locator('#ask h2')).toHaveText('All 4 steps load offline');
  await expect(page.locator('#secrets')).toBeHidden();
  const dir = mkdtempSync(join(tmpdir(), 'splint-'));
  await save(page, '#export', join(dir, 'demo.zip'));
  execFileSync('unzip', ['-q', join(dir, 'demo.zip'), '-d', join(dir, 'site')]);
  await page.goto(pathToFileURL(join(dir, 'site', 'pages', 'berths.html')).href);
  await expect(page.locator('#berths')).toContainText('Gannet');
  const script = readFileSync(join(dir, 'site', 'js', 'berths.js'), 'utf8');
  const embedded = Buffer.from(script.split('base64,')[1]!.split("'")[0]!, 'base64').toString();
  expect(embedded).toContain('REDACTED-BY-DEMO-SPLINT');
  expect(embedded).not.toContain('h4rbourL1ne');
});

test('a recording that is not one changes nothing', async ({ page }) => {
  await load(page);
  await page.locator('#recover summary').click();
  await page.locator('#har').setInputFiles({ name: 'bad.har', mimeType: 'application/json', buffer: Buffer.from('{}') });
  await expect(page.locator('#recover-status')).toContainText('not a HAR recording');
  await expect(page.locator('#ask h2')).toHaveText('3 choices to make');
});

test('a secret in the demo stops the export until the user decides', async ({ page }) => {
  const dir = mkdtempSync(join(tmpdir(), 'splint-'));
  const key = `sk-${'a1B2'.repeat(8)}`;
  writeFileSync(join(dir, 'index.html'), '<!doctype html><script src="config.js"></script>');
  writeFileSync(join(dir, 'config.js'), `const apiKey = "${key}";`);
  execFileSync('zip', ['-q', 'in.zip', 'index.html', 'config.js'], { cwd: dir });
  await page.goto('./');
  await expect(page.locator('#ask h2')).toHaveText('3 choices to make');
  await page.locator('#file').setInputFiles({ name: 'keys.zip', mimeType: 'application/zip', buffer: readFileSync(join(dir, 'in.zip')) });
  await expect(page.locator('#secrets h3')).toHaveText('1 value looks like a secret');
  await expect(page.locator('#secrets')).not.toContainText(key);
  await page.locator('#export').click();
  await expect(page.getByRole('alert')).toContainText('decide about the values');
  await page.locator('#mask').click();
  await save(page, '#export', join(dir, 'out.zip'));
  execFileSync('unzip', ['-q', join(dir, 'out.zip'), '-d', join(dir, 'out')]);
  expect(readFileSync(join(dir, 'out', 'config.js'), 'utf8')).toBe('const apiKey = "REDACTED-BY-DEMO-SPLINT";');
});

test('a copy is checked file by file against its receipt', async ({ page }) => {
  await load(page);
  for (let i = 0; i < 3; i++) await options(page).first().click();
  const dir = mkdtempSync(join(tmpdir(), 'splint-'));
  await save(page, '#export', join(dir, 'demo.zip'));
  await expect(page.getByRole('alert')).toContainText('Seal code');
  await save(page, '#receipt', join(dir, 'receipt.json'));
  await page.locator('#verify summary').click();
  await page.locator('#check').setInputFiles([join(dir, 'demo.zip'), join(dir, 'receipt.json')]);
  await expect(page.locator('#check-result')).toContainText(/All \d+ files match seal [0-9a-f]{12}/);

  // Re-zipped inside a folder with one byte changed and one file lost, as a mail round trip might.
  execFileSync('unzip', ['-q', join(dir, 'demo.zip'), '-d', join(dir, 'copy')]);
  writeFileSync(join(dir, 'copy', 'index.html'), readFileSync(join(dir, 'copy', 'index.html'), 'utf8') + ' ');
  const lost = readdirSync(join(dir, 'copy', 'Assets')).find((f) => f.endsWith('.wav'))!;
  execFileSync('rm', [join(dir, 'copy', 'Assets', lost)]);
  execFileSync('zip', ['-qr', 'altered.zip', 'copy'], { cwd: dir });
  await page.locator('#check').setInputFiles([join(dir, 'altered.zip'), join(dir, 'receipt.json')]);
  await expect(page.locator('#check-result')).toHaveAttribute('data-intact', 'false');
  await expect(page.locator('#check-result')).toContainText('Changed: index.html');
  await expect(page.locator('#check-result')).toContainText(`Missing: Assets/${lost}`);
});

test('saved choices that used a recording restore once it is added again', async ({ page }) => {
  const add = async () => {
    await page.locator('#recover summary').click();
    await page.locator('#har-sample').click();
    await expect(page.locator('#recover-status')).toContainText('1 request');
  };
  await load(page);
  await add();
  await page.locator('.option', { hasText: 'Use the recorded server answer' }).first().click();
  await page.reload();
  await expect(page.locator('#ask h2')).toHaveText('3 choices to make');
  await page.getByRole('button', { name: 'Restore them' }).click();
  await expect(page.getByRole('alert')).toContainText('Add the same recording first');
  await add();
  await page.getByRole('button', { name: 'Restore them' }).click();
  await expect(page.locator('#done')).toContainText('Your choices (1)');
});
