// Drives the usage history window with a mocked backend and checks what it shows.
// example usage: node scripts/verify-history-ui.mjs   (app-page.mjs names the browser to use)
// Screenshots go to HISTORY_UI_OUTPUT, or to the temp folder.
import path from 'node:path';
import os from 'node:os';
import assert from 'node:assert/strict';
import { browser, newPage } from './app-page.mjs';
const output = process.env.HISTORY_UI_OUTPUT || path.join(os.tmpdir(), 'claude-usage-history-ui');

function setup() {
  localStorage.setItem('codex-usage-enabled', 'true');
  window.testHistoryMode = 'normal';
  window.replies.read_usage_history = ({ provider, start, end }) => {
    if (window.testHistoryMode === 'error') throw new Error('Test read failure');
    const count = { empty: 0, single: 1, long: 25920 }[window.testHistoryMode] ?? 100;
    return { start, end, warning: null, samples: Array.from({ length: count }, (_, i) => ({
      ts: end - (count - 1 - i) * 300000, provider, segment: i < 55 ? 'a' : 'b',
      windows: [{ id: 'weekly', label: `${provider} weekly`, used_percent: Math.min(94, 20 + Math.floor(i / 6) * 4),
        resets_at: new Date(end + 86400000).toISOString() }],
    })) };
  };
}

// A reading every five minutes since midnight, for the automatic refresh.
function setupToday() {
  const midnight = new Date(2026, 11, 25).getTime();
  window.replies.read_usage_history = ({ provider, start, end }) => {
    const samples = [];
    for (let ts = Math.max(start, midnight); ts <= end; ts += 300000) {
      const reading = Math.floor((ts - midnight) / 300000);
      samples.push({ ts: midnight + reading * 300000, provider, segment: 'a',
        windows: [{ id: 'weekly', label: 'weekly', used_percent: 10 + reading / 4, resets_at: '2026-12-30T00:00:00Z' }] });
    }
    return { start, end, warning: null, samples };
  };
}

async function checkAutomaticRefresh() {
  const page = await newPage({ width: 920, height: 720 }, setupToday);
  await page.clock.install({ time: new Date(2026, 11, 25, 12, 2) });
  await page.goto('history.html');
  await page.clock.runFor(100);
  const detail = () => page.locator('#historyDetail').textContent();
  const chart = page.locator('#historyChart');
  // It shows the newest reading or bar, unless someone looks at another one.
  for (const mode of ['usage', 'change']) {
    await page.locator(`[data-mode="${mode}"]`).click();
    const newest = await detail();
    await page.clock.runFor(5 * 60_000);
    assert.notEqual(await detail(), newest);
    await chart.press('ArrowLeft');
    await chart.press('ArrowLeft');
    const chosen = await detail();
    await page.clock.runFor(5 * 60_000);
    assert.equal(await detail(), chosen);
  }
  // It reads a period again only while that can still change.
  const reads = async () => {
    await page.clock.runFor(100);
    const count = () => page.evaluate(() => window.invoked.filter(([command]) => command === 'read_usage_history').length);
    const before = await count();
    await page.clock.runFor(5 * 60_000);
    return await count() - before;
  };
  await page.locator('#historyFrom').fill('2026-12-25T09:00');
  await page.locator('#historyTo').fill('2026-12-25T23:00');
  assert.equal(await reads(), 5);
  await page.locator('#historyTo').fill('2026-12-25T11:00');
  assert.equal(await reads(), 0);
  // While another history loads, the arrow keys find nothing to show.
  await page.evaluate(() => { window.replies.read_usage_history = () => new Promise(() => {}); });
  await page.getByRole('button', { name: 'Claude', exact: true }).click();
  await chart.press('ArrowLeft');
  assert.equal(await detail(), '');
  assert.deepEqual(page.errors, []);
}

try {
  await checkAutomaticRefresh();
  const page = await newPage({ width: 920, height: 720 }, setup);
  await page.goto('history.html');
  await page.waitForFunction(() => document.getElementById('historyCount').textContent === '100');
  assert.equal(await page.locator('button[data-provider="codex"]').getAttribute('aria-pressed'), 'true');
  assert.equal(await page.locator('.chart-line').count(), 1);
  const segments = await page.locator('.chart-line').getAttribute('d');
  assert.equal((segments.match(/M/g) || []).length, 2);
  await page.locator('#historyChart').focus();
  await page.keyboard.press('Home');
  assert.match(await page.locator('#historyDetail').textContent(), /20% used/);
  await page.screenshot({ path: path.join(output, 'history-usage.png'), fullPage: true });
  await page.getByRole('button', { name: 'Change', exact: true }).click();
  // 98 comparable readings over about 8 hours fall into hourly bars.
  assert.ok(await page.locator('.chart-bar').count() >= 8);
  await page.screenshot({ path: path.join(output, 'history-change.png'), fullPage: true });
  await page.setViewportSize({ width: 540, height: 420 });
  assert.equal(await page.evaluate(() => document.documentElement.scrollWidth > innerWidth), false);
  await page.screenshot({ path: path.join(output, 'history-small.png'), fullPage: true });
  await page.locator('.history-notes').scrollIntoViewIfNeeded();
  assert.equal(await page.evaluate(() => document.querySelector('.history-notes').getBoundingClientRect().bottom <= innerHeight + 1), true);
  await page.emulateMedia({ forcedColors: 'active' });
  await page.screenshot({ path: path.join(output, 'history-high-contrast.png'), fullPage: true });
  await page.emulateMedia({ forcedColors: 'none' });
  await page.evaluate(() => { window.testHistoryMode = 'empty'; });
  await page.getByRole('button', { name: 'Claude', exact: true }).click();
  await page.waitForFunction(() => document.getElementById('historyEmpty').textContent.includes('No Claude readings'));
  assert.equal(await page.locator('#historyChart').getAttribute('tabindex'), '-1');
  await page.evaluate(() => { window.testHistoryMode = 'single'; });
  await page.getByRole('button', { name: 'Refresh', exact: true }).click();
  await page.waitForFunction(() => document.getElementById('historyCount').textContent === '1');
  assert.match(await page.locator('#historyEmpty').textContent(), /two readings/);
  await page.evaluate(() => { window.testHistoryMode = 'long'; });
  await page.locator('#historyRange').selectOption('2160');
  await page.waitForFunction(() => document.getElementById('historyCount').textContent.replace(/\D/g, '') === '25920');
  await page.getByRole('button', { name: 'Usage %', exact: true }).click();
  assert.equal(await page.locator('.chart-line').count(), 1);
  await page.evaluate(() => { window.testHistoryMode = 'error'; });
  await page.getByRole('button', { name: 'Refresh', exact: true }).click();
  await page.waitForFunction(() => document.getElementById('historyWarning').textContent.includes('Test read failure'));

  assert.deepEqual(page.errors, []);
  console.log(`PASS: chart, changes, gaps, keyboard, empty/single/error states, 90-day range, 540x420, high contrast. Screenshots: ${output}`);
} finally {
  await browser.close();
}
