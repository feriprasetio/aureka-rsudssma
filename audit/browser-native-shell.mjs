import { chromium } from 'playwright';
import assert from 'node:assert/strict';
import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';

const distDir = process.argv[2] ? path.resolve(process.argv[2]) : null;
const subpath = process.argv[3] || '/';

const mimeTypes = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'application/javascript; charset=utf-8',
  '.mjs': 'application/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.wasm': 'application/wasm',
  '.svg': 'image/svg+xml',
  '.json': 'application/json; charset=utf-8',
  '.webmanifest': 'application/manifest+json; charset=utf-8',
  '.png': 'image/png',
  '.woff2': 'font/woff2',
  '.txt': 'text/plain; charset=utf-8',
};

let server = null;
let baseUrl = 'http://127.0.0.1:8765/';
const useGitHubOrigin = Boolean(distDir && subpath === '/aureka-rsudssma/');

function resolveDistFile(reqUrl) {
  const cleanUrl = (reqUrl || '/').split('?')[0];
  let rel = cleanUrl;
  if (subpath !== '/' && rel.startsWith(subpath)) {
    rel = rel.slice(subpath.length);
  }
  rel = rel.replace(/^\/+/, '');
  let filePath = path.join(distDir, rel || 'index.html');
  if (!fs.existsSync(filePath) || fs.statSync(filePath).isDirectory()) {
    filePath = path.join(distDir, 'index.html');
  }
  const ext = path.extname(filePath).toLowerCase();
  return { filePath, contentType: mimeTypes[ext] || 'application/octet-stream' };
}

if (distDir && !useGitHubOrigin) {
  server = http.createServer((req, res) => {
    const { filePath, contentType } = resolveDistFile(req.url);
    res.writeHead(200, { 'Content-Type': contentType });
    fs.createReadStream(filePath).pipe(res);
  });
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  const { port } = server.address();
  baseUrl = `http://127.0.0.1:${port}${subpath.endsWith('/') ? subpath : `${subpath}/`}`;
} else if (useGitHubOrigin) {
  baseUrl = 'https://feriprasetio.github.io/aureka-rsudssma/';
}

const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM_PATH,
  args: ['--no-sandbox'],
});

const errors = [];
try {
  const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
  if (useGitHubOrigin) {
    await context.route('https://feriprasetio.github.io/aureka-rsudssma/**', async (route) => {
      const url = new URL(route.request().url());
      const { filePath, contentType } = resolveDistFile(url.pathname);
      await route.fulfill({ status: 200, contentType, body: fs.readFileSync(filePath) });
    });
  }
  const page = await context.newPage();
  page.on('pageerror', (err) => errors.push(err.message || String(err)));

  await page.goto(baseUrl, { waitUntil: 'networkidle' });
  await page.locator('#dashboard-title').waitFor({ timeout: 20000 });
  await page.locator('#dashboard-period').waitFor();
  await page.locator('#sidebar').waitFor();
  await page.locator('#header-appearance-trigger').waitFor();

  // Verify 3 themes x 2 modes and ensure old teal #0f766e is never used
  const paletteCheck = await page.evaluate(() => {
    const root = document.documentElement;
    const prev = { theme: root.dataset.theme, mode: root.dataset.mode };
    const out = [];
    for (const theme of ['alkadrie', 'minimalis', 'modern']) {
      for (const mode of ['light', 'dark']) {
        root.dataset.theme = theme;
        root.dataset.mode = mode;
        const style = getComputedStyle(root);
        out.push({
          theme,
          mode,
          brand: style.getPropertyValue('--brand').trim().toLowerCase(),
          bg: style.backgroundColor,
        });
      }
    }
    root.dataset.theme = prev.theme || 'alkadrie';
    root.dataset.mode = prev.mode || 'light';
    return out;
  });

  for (const row of paletteCheck) {
    assert.notEqual(row.brand, '#0f766e', `Old teal detected in ${row.theme}/${row.mode}`);
  }

  // Desktop: Ctrl+B collapses and expands sidebar rail
  await page.keyboard.press('Control+b');
  await page.waitForFunction(() => document.getElementById('sidebar')?.classList.contains('collapsed'));
  await page.keyboard.press('Control+b');
  await page.waitForFunction(() => !document.getElementById('sidebar')?.classList.contains('collapsed'));

  // Desktop: Ctrl+K opens Command Palette and Esc closes it
  await page.keyboard.press('Control+k');
  await page.locator('#workspace-search-panel').waitFor();
  await page.locator('#workspace-global-query').fill('Mutu');
  await page.keyboard.press('Escape');
  await page.locator('#workspace-search-panel').waitFor({ state: 'hidden' });

  // Mobile 390x844: bottom dock visible & no horizontal overflow
  await page.setViewportSize({ width: 390, height: 844 });
  await page.locator('.aureka-bottom-dock').waitFor({ state: 'visible' });
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth > window.innerWidth + 2
  );
  assert.equal(overflow, false, 'Mobile viewport should not overflow horizontally');

  assert.deepEqual(errors, [], `Unexpected page errors: ${JSON.stringify(errors)}`);
  console.log('AUREKA native shell browser regression PASSED:', baseUrl);
} finally {
  await browser.close();
  if (server) server.close();
}
