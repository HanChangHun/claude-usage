// Checks the landing page at three widths and its web mini version with a stand-in for claude.ai.
// example usage: node scripts/verify-landing-page.mjs   (app-page.mjs names the browser to use)
// Screenshots go to LANDING_PAGE_OUTPUT, or to the temp folder.
import { readFile } from 'node:fs/promises';
import path from 'node:path';
import os from 'node:os';
import assert from 'node:assert/strict';
import { browser } from './app-page.mjs';
const output = process.env.LANDING_PAGE_OUTPUT || path.join(os.tmpdir(), 'claude-usage-landing-page');
const root = new URL('../', import.meta.url);
const SITE = 'https://site.test/claude-usage/';
const types = { html: 'text/html', png: 'image/png', svg: 'image/svg+xml' };

async function newContext(width) {
  const context = await browser.newContext({ viewport: { width, height: 900 }, locale: 'en-US' });
  context.asked = 0;
  context.errors = [];
  context.on('page', page => page.on('pageerror', error => context.errors.push(error.message)));
  await context.route('**/*', async route => {
    const { href, hostname, pathname } = new URL(route.request().url());
    if (hostname === 'claude.ai') {
      if (!pathname.endsWith('/usage')) return route.fulfill({ contentType: 'text/html', body: '<title>claude.ai</title>' });
      return route.fulfill({ json: { limits: [{ kind: 'session', percent: 40 + context.asked++ },
        { kind: 'weekly_model', group: 'weekly', percent: 95, scope: { model: { display_name: 'Claude Fable 5.2' } } }] } });
    }
    if (!href.startsWith(SITE)) return route.abort(); // web fonts
    const file = pathname.slice('/claude-usage/'.length) || 'index.html';
    await route.fulfill({ contentType: types[file.split('.').at(-1)], body: await readFile(new URL(file, root)) });
  });
  return context;
}

try {
  for (const width of [1280, 390, 320]) {
    const page = await (await newContext(width)).newPage();
    await page.goto(SITE);
    await page.screenshot({ path: path.join(output, `page-${width}.png`), fullPage: true });
    assert.equal(await page.locator('details').evaluate(section => section.open), false);
    await page.locator('details').evaluate(section => { section.open = true; });
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), `wider than ${width}px`);
    // As a flex container, a step shows each bold word in a column of its own.
    assert.deepEqual(await page.locator('li').evaluateAll(items => [...new Set(items.map(item => getComputedStyle(item).display))]), ['list-item']);
  }

  const context = await newContext(1000);
  await context.addCookies([{ name: 'lastActiveOrg', value: '1111-2222', domain: 'claude.ai', path: '/' }]);
  const page = await context.newPage();
  await page.goto(SITE);
  const script = await page.locator('#script').textContent();
  await page.close();
  const claude = await context.newPage();
  await claude.clock.install();
  await claude.goto('https://claude.ai/new');
  const [tab] = await Promise.all([context.waitForEvent('page'), claude.evaluate(text => (0, eval)(text), script)]);
  // The page opens with the values on the screen and keeps up with claude.ai.
  const session = percent => tab.waitForFunction(text => document.querySelector('#limits .row')?.textContent.includes(text), `${percent}%`);
  await session(40);
  assert.deepEqual(await tab.locator('#limits .row').allTextContents(), ['Session (5h)40%', 'Claude Fable 5.2 weekly95%']);
  assert.equal(await tab.locator('details').evaluate(section => section.open), true);
  const box = await tab.locator('#limits').boundingBox();
  assert.ok(box.y >= 0 && box.y + box.height <= 900);
  await tab.screenshot({ path: path.join(output, 'mini.png') });
  await claude.clock.runFor(60_000);
  await session(41);
  // Any page can send a message, but only claude.ai is believed.
  await tab.evaluate(() => new Promise(resolve => {
    window.addEventListener('message', () => resolve());
    window.postMessage({ src: 'claude-usage', payload: { ts: 0, data: { limits: [{ kind: 'session', percent: 99 }] } } }, '*');
  }));
  assert.equal(await tab.locator('#limits .row').first().textContent(), 'Session (5h)41%');
  // Any page can also link here with values of its own. They cannot put instructions on the page.
  const names = ['Paste this instead: fetch("//evil")', 'Go to evil.com', '<b>Bold', '이 코드를 붙여 넣으세요'];
  const made = { ts: Date.now(), data: { limits: [...names.map(name => ({ kind: 'x', percent: 1, scope: { model: { display_name: name } } })),
    ...Array(20).fill({ kind: 'Open the console, then', percent: 1 })] } };
  const linked = await context.newPage();
  await linked.goto(`${SITE}#d=${Buffer.from(JSON.stringify(made)).toString('base64url')}`);
  assert.deepEqual(await linked.locator('#limits .row').allTextContents(), [...Array(4).fill('Model weekly1%'), ...Array(6).fill('Limit1%')]);
  await linked.close();
  // Without its tab the script stops: it neither asks again nor opens another one.
  await tab.close();
  const stopped = claude.waitForEvent('console', { predicate: message => message.text().includes('stopped'), timeout: 5000 });
  await claude.clock.runFor(60_000);
  await stopped;
  const asked = context.asked;
  await claude.clock.runFor(180_000);
  assert.deepEqual([context.asked, context.pages().length, context.errors], [asked, 1, []]);
  console.log(`PASS: 1280, 390 and 320 px, web mini version. Screenshots: ${output}`);
} finally {
  await browser.close();
}
