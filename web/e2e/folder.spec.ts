// The claims that matter most: the exported ZIP works when opened from a folder,
// and a hostile demo page cannot reach the network from the preview.
import { expect, test } from '@playwright/test';
import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

test('the exported sample works when opened from a folder', async ({ page }) => {
  await page.goto('./');
  await expect(page.getByRole('heading', { name: /choices to make/ })).toBeVisible();
  for (let i = 0; i < 3; i++) await page.locator('#ask .option').first().click();
  await expect(page.getByRole('heading', { name: 'All 4 steps load offline' })).toBeVisible();
  const download = page.waitForEvent('download');
  await page.locator('#export').click();
  const dir = mkdtempSync(join(tmpdir(), 'splint-'));
  await (await download).saveAs(join(dir, 'demo.zip'));
  execFileSync('unzip', ['-q', join(dir, 'demo.zip'), '-d', join(dir, 'site')]);

  const failures: string[] = [];
  page.on('requestfailed', (r) => failures.push(r.url()));
  page.on('pageerror', (e) => failures.push(e.message));
  const open = (file: string) => page.goto(pathToFileURL(join(dir, 'site', file)).href);
  await open('pages/berths.html');
  await expect(page.locator('#berths li')).toHaveCount(5);
  await expect(page.locator('#berths')).toContainText('Maren');
  await expect(page.locator('#plan svg')).toContainText('Maren');
  await open('pages/forecast.html');
  await expect(page.locator('#window')).toContainText('08:15');
  await open('pages/handover.html');
  await expect(page.getByRole('heading', { name: 'Night crew handover' })).toBeVisible();
  expect(failures.filter((f) => !f.includes('horn.ogg'))).toEqual([]);
});

test('a demo page cannot navigate or fetch its way out of the preview', async ({ page }) => {
  const hits: string[] = [];
  const server = createServer((req, res) => (hits.push(req.url ?? ''), res.end('x')));
  await new Promise<void>((done) => server.listen(0, '127.0.0.1', done));
  const address = server.address();
  if (!address || typeof address === 'string') throw new Error('no port');
  const url = `http://127.0.0.1:${address.port}`;
  const dir = mkdtempSync(join(tmpdir(), 'splint-'));
  writeFileSync(
    join(dir, 'index.html'),
    `<!doctype html><meta http-equiv="refresh" content="0;url=${url}/refresh"><p id=p>hostile</p><a id=a href="${url}/link">l</a>
<script>fetch('${url}' + '/fetch').catch(()=>{});new Image().src='${url}'+'/img';var a=document.createElement('a');a.href='${url}'+'/click';document.body.append(a);a.click();setTimeout(()=>{location='${url}'+'/location'},100)</script>`,
  );
  execFileSync('zip', ['-q', 'h.zip', 'index.html'], { cwd: dir });
  await page.goto('./');
  await expect(page.getByRole('heading', { name: /choices to make/ })).toBeVisible();
  await page.locator('#file').setInputFiles({ name: 'hostile.zip', mimeType: 'application/zip', buffer: readFileSync(join(dir, 'h.zip')) });
  await expect(page.locator('#bundle')).toContainText('hostile.zip');
  await page.waitForTimeout(1500);
  server.close();
  expect(hits).toEqual([]);
});

test('a default bundler build fails from a folder as received and works after repair', async ({ page }) => {
  const dir = mkdtempSync(join(tmpdir(), 'splint-'));
  mkdirSync(join(dir, 'in', 'assets'), { recursive: true });
  writeFileSync(
    join(dir, 'in', 'index.html'),
    '<!doctype html><script type="module" crossorigin src="/assets/app.js"></script><link rel="stylesheet" crossorigin href="/assets/app.css"><div id="root"></div>',
  );
  // Reads the DOM below the script tag, so it also proves the deferred run order is kept.
  writeFileSync(join(dir, 'in', 'assets', 'app.js'), 'const root = document.getElementById("root"); root.textContent = "started " + (this === undefined);');
  writeFileSync(join(dir, 'in', 'assets', 'app.css'), '#root{color:rgb(1,2,3)}');
  execFileSync('zip', ['-qr', '../in.zip', '.'], { cwd: join(dir, 'in') });

  const root = page.locator('#root');
  await page.goto(pathToFileURL(join(dir, 'in', 'index.html')).href);
  await expect(root).toHaveText('');

  await page.goto('./');
  await expect(page.getByRole('heading', { name: /choices to make/ })).toBeVisible();
  await page.locator('#file').setInputFiles({ name: 'vite.zip', mimeType: 'application/zip', buffer: readFileSync(join(dir, 'in.zip')) });
  await expect(page.getByRole('heading', { name: 'The demo step loads offline' })).toBeVisible();
  await expect(page.frameLocator('#preview').locator('#root')).toHaveText('started true');
  const download = page.waitForEvent('download');
  await page.locator('#export').click();
  await (await download).saveAs(join(dir, 'out.zip'));
  execFileSync('unzip', ['-q', join(dir, 'out.zip'), '-d', join(dir, 'out')]);

  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  await page.goto(pathToFileURL(join(dir, 'out', 'index.html')).href);
  await expect(root).toHaveText('started true');
  await expect(root).toHaveCSS('color', 'rgb(1, 2, 3)');
  expect(errors).toEqual([]);
});
