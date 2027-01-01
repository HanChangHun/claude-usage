// Drives the widget with a mocked backend and checks what it shows.
// example usage: node scripts/verify-widget-ui.mjs   (app-page.mjs names the browser to use)
// Screenshots go to WIDGET_UI_OUTPUT, or to the temp folder.
import path from 'node:path';
import os from 'node:os';
import assert from 'node:assert/strict';
import { browser, newPage } from './app-page.mjs';
const output = process.env.WIDGET_UI_OUTPUT || path.join(os.tmpdir(), 'claude-usage-widget-ui');
const NOW = Date.parse('2026-12-25T00:00:00Z');
// Half a minute more, so a countdown shows the same minute during the check.
const later = hours => new Date(NOW + hours * 3_600_000 + 30_000).toISOString();

// Codex and agy questions stay open until the check answers them with
// `answer` or `fail`, so it can choose the order.
function setup() {
  const open = {};
  const ask = key => new Promise((resolve, reject) => (open[key] ??= []).push({ resolve, reject }));
  window.answer = (key, value) => open[key].shift().resolve(value);
  window.fail = (key, error) => open[key].shift().reject(error);
  window.config = '{"enabled":false,"others":[{"id":"team","label":"Codex <b>Team","home":"~\\\\.codex-team"}]}';
  Object.assign(window.replies, {
    read_codex_config: () => ({ path: 'C:\\codex-accounts.json', text: window.config }),
    write_codex_config: ({ text }) => new Promise(resolve => setTimeout(() => { window.config = text; resolve(); }, 5)),
    // The backend asks for an account only if the saved file enables it.
    read_codex_usage: ({ id }) => (/"enabled": ?false/.test(window.config) ? Promise.reject('Disabled') : ask(id ?? 'personal')),
    read_antigravity_usage: () => ask('agy'),
    set_local_api: ({ enabled }) => {
      if (localStorage.getItem('port-taken')) throw 'Could not listen on 127.0.0.1:47615';
      return enabled ? 47615 : null;
    },
  });
}

// Rows as the backend makes them.
const row = (id, label, used_percent, resets_at = null, model) => ({ id, label, used_percent, resets_at, model });
const claude = (windows, extra_usage = null) => ({ ts: NOW, account: { email: 'a@example.com', plan: 'claude_max' }, windows, extra_usage });
const claudeLimits = [
  row('session', 'Session (5h)', 38, later(2.5)),
  row('weekly_all', 'Weekly (all models)', 72, later(75)),
  row('weekly_scoped:fable', 'Fable weekly', 95.6, null, 'Fable'),
  row('weekly_scoped:i_x', '<i>x weekly', 0),
];
const codex = used => ({ account: { email: `${used}@example.com`, planType: 'plus' }, windows: [
  row('session', 'Codex session (5h)', used, later(3)), row('weekly', 'Codex weekly', used + 30, later(90))] });
const agy = used => [row('session', 'Gemini session (5h)', used, later(4)), row('weekly', 'Gemini weekly', used + 45)];

try {
  const page = await newPage({ width: 440, height: 420 }, setup);
  await page.clock.install({ time: NOW });
  const settle = () => page.clock.runFor(50);
  const emit = async (name, payload) => { await page.evaluate(([name, payload]) => window.emit(name, payload), [name, payload]); await settle(); };
  const answer = async (key, value) => { await page.evaluate(([key, value]) => window.answer(key, value), [key, value]); await settle(); };
  const fail = async (key, error) => { await page.evaluate(([key, error]) => window.fail(key, error), [key, error]); await settle(); };
  // Clicks a control that may sit in the closed Settings panel.
  const click = async id => { await page.locator(`#${id}`).evaluate(element => element.click()); await settle(); };
  const texts = selector => page.locator(selector).evaluateAll(all => all.map(element => element.innerText.replace(/\s+/g, ' ').trim()));
  const rows = section => texts(`#${section} .row`);
  const problems = section => texts(`#${section} .codex-status:not(:empty)`);
  const badge = () => page.locator('#updatedBadge').evaluate(element => [element.dataset.state, element.textContent]);
  // The badge's words are clipped away in a narrow window.
  const badgeWords = () => page.locator('#updatedText').evaluate(element => (getComputedStyle(element).clipPath === 'none' && element.offsetWidth ? element.textContent : ''));
  const wide = () => page.evaluate(() => document.documentElement.scrollWidth > innerWidth || document.querySelector('#winCloseBtn').offsetWidth < 28);
  const invoked = command => page.evaluate(command => window.invoked.filter(call => call[0] === command).map(call => call[1]), command);
  const saved = key => page.evaluate(key => localStorage.getItem(key), key);
  const shot = name => page.screenshot({ path: path.join(output, `${name}.png`), animations: 'disabled' });
  const checkNarrowWindow = async (width, height) => {
    await page.setViewportSize({ width, height });
    const overflow = await page.evaluate(() => {
      const layout = document.querySelectorAll('.app, .topbar, .usage-content, .settings, .row-head, .bottombar');
      return [...layout].filter(el => el.scrollWidth > el.clientWidth).map(el => el.className);
    });
    assert.deepEqual(overflow, [], `horizontal overflow at ${width}x${height}: ${overflow}`);
    for (const button of await page.locator('.topbar-actions button').all()) {
      const box = await button.boundingBox();
      assert.ok(box && box.width >= 24 && box.x + box.width <= width, `window button clipped at ${width}px`);
    }
  };

  // First start, without a session.
  await page.goto('index.html');
  await settle();
  assert.equal(await page.locator('.empty-title').textContent(), 'Setting up…');
  assert.equal(await page.locator('#loginBtn').isVisible(), false);
  assert.deepEqual([await rows('codexSection'), await rows('antigravitySection')], [[], []]);
  // The backend waits for the third failed poll before it says anything.
  await page.clock.runFor(10_000);
  assert.equal(await page.locator('#loginBtn').isVisible(), true);
  await emit('status', { state: 'error', message: 'No connection' });
  assert.equal(await page.locator('#emptyMsg').textContent(), 'No connection');
  await emit('status', { state: 'logged_out', message: 'Sign in to claude.ai' });
  assert.deepEqual(await texts('#emptyState'), ['Sign in needed Sign in to claude.ai Sign in to claude.ai']);
  await click('loginBtn');
  assert.equal((await invoked('open_login')).length, 1);

  // Claude rows with their labels, levels and countdowns.
  await emit('usage-update', claude(claudeLimits, { enabled: true, used_usd: 12.5, monthly_limit_usd: 50 }));
  const claudeRows = ['Session (5h) 38% 2h 30m', 'Weekly (all models) 72% 3d 3h', 'Fable weekly 96%', '<i>x weekly 0%'];
  assert.deepEqual(await rows('widget'), claudeRows);
  assert.deepEqual(await page.locator('#widget .pct').evaluateAll(all => all.map(element => element.classList[1])), [undefined, 'warn', 'crit', 'zero']);
  assert.deepEqual(await page.locator('#widget .fill').evaluateAll(all => all.map(element => element.style.width)), ['38%', '72%', '95.6%', '0%']);
  assert.deepEqual(await texts('#widget .tier'), ['Extra usage $12.50 of $50.00']);
  assert.deepEqual(await badge(), ['fresh', 'Updated just now']);
  assert.equal(await page.locator('#claudeAccount').textContent(), 'Claude · Maxa@example.com');
  await shot('claude');
  await emit('usage-update', claude(claudeLimits, { enabled: true, used_usd: 12.5, monthly_limit_usd: null }));
  assert.deepEqual(await texts('#widget .tier'), ['Extra usage $12.50']);

  await emit('usage-update', claude([]));
  assert.equal(await page.locator('.empty-title').textContent(), 'No limits reported');

  // Codex: two accounts answer in any order, each under its own name.
  await emit('usage-update', claude(claudeLimits));
  await click('codexToggle');
  assert.deepEqual(await problems('codexSection'), ['Connecting to Codex…', 'Connecting to Codex <b>Team…']);
  await answer('team', codex(40));
  await answer('personal', codex(17));
  const codexRows = ['Codex session (5h) 17% 3h 0m', 'Codex weekly 47% 3d 18h', 'Codex <b>Team session (5h) 40% 3h 0m', 'Codex <b>Team weekly 70% 3d 18h'];
  assert.deepEqual(await rows('codexSection'), codexRows);
  assert.deepEqual(await texts('#codexAccount .account-info'), ['Codex · Plus17@example.com', 'Codex <b>Team · Plus40@example.com']);
  assert.deepEqual((await invoked('read_codex_usage')).map(({ home, primary, id }) => [home, primary, id]),
    [[null, true, null], ['~\\.codex-team', false, 'team']]);

  await click('antigravityToggle');
  await answer('agy', agy(10));
  const agyRows = ['Gemini session (5h) 10% 4h 0m', 'Gemini weekly 55%'];
  assert.deepEqual(await rows('antigravitySection'), agyRows);

  // The display switches redraw all rows from the same readings.
  await click('combineToggle');
  await click('fableToggle');
  assert.deepEqual(await rows('widget'), ['Claude 5H 38% 7D 72% 2h 30m · 3d 3h', '<i>x weekly 0%']);
  assert.deepEqual(await rows('codexSection'), ['Codex 5H 17% 7D 47% 3h 0m · 3d 18h', 'Codex <b>Team 5H 40% 7D 70% 3h 0m · 3d 18h']);
  assert.deepEqual(await rows('antigravitySection'), ['Gemini 5H 10% 7D 55% 4h 0m']);
  await shot('combined');
  // Windows can reserve up to 16 × 9 pixels of the minimum frame for resizing.
  // Both reset times and the provider name must survive the compact layout.
  for (const [width, height] of [[224, 171], [240, 180], [254, 338], [300, 294]]) {
    await checkNarrowWindow(width, height);
    assert.equal(await page.locator('.pair-row .label').first().evaluate(el => el.scrollWidth <= el.clientWidth), true);
    assert.equal(await page.locator('.pair-row .reset').first().evaluate(el => el.querySelectorAll('[data-reset]').length), 2);
    await shot(`combined-${width}`);
  }
  // A portrait monitor's 256px zone leaves a 254px client. The two short
  // provider names and their reset times should fit on one line.
  for (const height of [254, 338]) {
    await checkNarrowWindow(254, height);
    const lines = await page.locator('#widget .pair-row, #antigravitySection .pair-row').evaluateAll(items =>
      items.map(row => {
        const label = row.querySelector('.label');
        const reset = row.querySelector('.reset');
        return [getComputedStyle(label).fontSize, getComputedStyle(reset).fontSize,
          Math.abs(label.getBoundingClientRect().top - reset.getBoundingClientRect().top) < 4];
      }));
    assert.deepEqual(lines, [['12px', '11px', true], ['12px', '11px', true]]);
  }
  await page.setViewportSize({ width: 440, height: 420 });
  await click('combineToggle');
  await click('fableToggle');
  assert.deepEqual([await rows('widget'), await rows('codexSection'), await rows('antigravitySection')], [claudeRows, codexRows, agyRows]);

  // An open question is not asked twice. An error clears the rows of its
  // account only, and a display switch does not bring them back.
  await emit('codex-refresh');
  await emit('codex-refresh');
  await emit('antigravity-refresh', true);
  await emit('antigravity-refresh', false);
  assert.equal((await invoked('read_codex_usage')).length, 4);
  assert.deepEqual(await invoked('read_antigravity_usage'), [{ manual: true }, { manual: true }]);
  await fail('team', 'Sign in to <x>');
  await answer('personal', codex(18));
  await fail('agy', 'agy not found');
  await click('combineToggle');
  await click('combineToggle');
  assert.equal((await rows('codexSection')).length, 2);
  assert.deepEqual(await problems('codexSection'), ['Codex <b>Team: Sign in to <x>']);
  assert.deepEqual([await rows('antigravitySection'), await problems('antigravitySection')], [[], ['agy not found']]);
  assert.equal(await page.locator('#codexAccount .account-info').count(), 1);
  await shot('errors');
  await emit('codex-refresh');
  await emit('antigravity-refresh', false);
  await fail('team', { code: 1 });
  await answer('personal', { account: null, windows: [] });
  await answer('agy', []);
  assert.match((await problems('codexSection')).join('|'), /^Codex: No Codex limits reported\..*\|Codex <b>Team: Could not refresh Codex\. Please retry\.$/);
  assert.match((await problems('antigravitySection')).join('|'), /^No Antigravity limits reported\./);

  // An answer that comes after its switch went off, or off and on, is not
  // shown. Switching on asks again at once.
  await emit('codex-refresh');
  await emit('antigravity-refresh', false);
  await click('codexToggle');
  await click('antigravityToggle');
  await answer('team', codex(2));
  assert.deepEqual([await rows('codexSection'), await rows('antigravitySection')], [[], []]);
  await click('codexToggle');
  await click('antigravityToggle');
  await answer('personal', codex(1));
  await answer('agy', agy(90));
  assert.deepEqual([await rows('codexSection'), await rows('antigravitySection')], [[], []]);
  assert.deepEqual((await invoked('read_antigravity_usage')).at(-1), { manual: true });
  await answer('personal', codex(17));
  await answer('team', codex(40));
  await answer('agy', agy(10));
  assert.deepEqual([await rows('codexSection'), await rows('antigravitySection')], [codexRows, agyRows]);

  // Settings: another account changes nothing until it has a folder.
  await click('codexAdd');
  assert.deepEqual(await rows('codexSection'), codexRows);
  const added = page.locator('#codexOthers .codex-slot').last();
  assert.equal(await added.locator('[data-field="label"]').inputValue(), 'Codex 3');
  await added.locator('[data-field="home"]').evaluate(input => { input.value = ' D:\\third '; input.dispatchEvent(new Event('change')); });
  await settle();
  assert.deepEqual(await problems('codexSection'), ['Connecting to Codex…', 'Connecting to Codex <b>Team…', 'Connecting to Codex 3…']);
  assert.deepEqual(JSON.parse(await page.evaluate(() => window.config)).others.map(({ label, home }) => [label, home]),
    [['Codex <b>Team', '~\\.codex-team'], ['Codex 3', 'D:\\third']]);
  await added.locator('[data-action="remove"]').evaluate(button => button.click());
  await settle();
  for (const used of [1, 17]) await answer('personal', codex(used));
  for (const used of [2, 40]) await answer('team', codex(used));
  assert.deepEqual(await rows('codexSection'), codexRows);

  // codex-accounts.json edited by hand, then broken.
  await page.evaluate(() => { window.config = '{"others":[{"id":"lab","label":"Lab","home":"D:\\\\lab"}]}'; });
  await emit('codex-refresh');
  await answer('personal', codex(5));
  await answer('lab', codex(6));
  assert.deepEqual((await rows('codexSection')).map(row => row.split(' ')[0]), ['Codex', 'Codex', 'Lab', 'Lab']);
  await page.evaluate(() => { window.config = '{'; });
  await emit('codex-refresh');
  assert.match(await page.locator('#codexConfigNote').textContent(), /is not valid JSON/);
  assert.equal((await rows('codexSection')).length, 4);

  // A failed read keeps the rows but takes the account away. It stays visible
  // when a display switch draws the rows again, and a new reading ends it.
  await emit('status', { state: 'error', message: 'HTTP 503' });
  await click('fableToggle');
  await click('fableToggle');
  assert.deepEqual([await badge(), await rows('widget')], [['error', 'Error'], claudeRows]);
  assert.deepEqual([await badgeWords(), await page.locator('#updatedBadge').getAttribute('title')], ['Error', 'HTTP 503']);
  // A screen reader hears the reason once, and never "Updated 3m ago".
  assert.deepEqual(await texts('[role="status"]:text("HTTP 503")'), ['HTTP 503']);
  await page.evaluate(() => { window.announced = 0; new MutationObserver(() => { window.announced += 1; }).observe(document.getElementById('claudeProblem'), { childList: true }); });
  await emit('status', { state: 'error', message: 'HTTP 503' });
  assert.equal(await page.evaluate(() => window.announced), 0);
  assert.equal(await page.locator('[role="status"] #updatedText, [aria-live] #updatedText').count(), 0);
  await emit('status', { state: 'logged_out', message: 'Sign in to claude.ai' });
  await click('fableToggle');
  await click('fableToggle');
  assert.equal((await badge())[1], 'Not signed in');
  assert.equal(await page.locator('#claudeAccount').textContent(), '');
  assert.deepEqual([await badgeWords(), await wide()], ['Not signed in', false]);
  await shot('signed-out');
  await click('signinBarBtn');
  assert.equal((await invoked('open_login')).length, 2);
  // The age is written twice a minute, but not over a problem.
  await page.clock.runFor(60_000);
  assert.equal((await badge())[1], 'Not signed in');
  await emit('usage-update', claude(claudeLimits));
  assert.equal(await page.locator('#signinBar').isVisible(), false);
  assert.equal(await page.locator('#claudeProblem').textContent(), '');
  await page.clock.runFor(2 * 60_000);
  assert.deepEqual(await badge(), ['fresh', 'Updated 3m ago']);
  assert.deepEqual([await badgeWords(), await page.locator('#updatedBadge').getAttribute('title')], ['', 'Updated 3m ago']);
  assert.equal((await rows('widget'))[0], 'Session (5h) 38% 2h 27m');

  // An update that fails to install. Later would stop nothing, so it is away meanwhile.
  const banner = () => texts('#updateBanner > :not(.hidden)');
  await page.evaluate(() => {
    const downloadAndInstall = () => new Promise((resolve, reject) => { window.failInstall = reject; });
    window.__TAURI__.updater.check = async () => ({ version: '9.9.9', downloadAndInstall });
  });
  await click('checkUpdateBtn');
  assert.deepEqual(await banner(), ['v9.9.9 available', 'Install & restart', '✕']);
  await checkNarrowWindow(224, 171);
  await page.setViewportSize({ width: 440, height: 420 });
  await click('updateInstall');
  assert.deepEqual(await banner(), ['v9.9.9 available', 'Installing…']);
  await page.evaluate(() => window.failInstall('offline'));
  await settle();
  assert.deepEqual(await banner(), ['Update failed — try again later', 'Install & restart', '✕']);
  await click('updateDismiss');
  assert.equal(await page.locator('#updateBanner').isVisible(), false);

  // Settings, and the choices after a restart.
  await click('localApiToggle');
  assert.match(await page.locator('#localApiHelp').textContent(), /http:\/\/127\.0\.0\.1:47615\/v1\/usage/);
  await page.locator('#refreshInterval').evaluate(select => { select.value = '300'; select.dispatchEvent(new Event('change')); });
  await click('winPinBtn');
  await click('fableToggle');
  await click('combineToggle');
  await page.reload();
  await settle();
  assert.deepEqual(await invoked('set_refresh_interval'), [{ seconds: 300 }]);
  assert.deepEqual(await invoked('set_local_api'), [{ enabled: true }]);
  assert.equal(await page.locator('#hint').textContent(), 'Auto-refresh every 5 minutes');
  assert.equal(await page.locator('#winPinBtn').getAttribute('aria-pressed'), 'true');
  for (const [id, on] of [['fableToggle', false], ['combineToggle', true], ['antigravityToggle', true]]) assert.equal(await page.locator(`#${id}`).isChecked(), on);
  assert.equal(await saved('codex-usage-enabled'), 'false'); // the file decides, and it says "enabled": false

  // A Local API that cannot start says so, and the next start tries again.
  await page.evaluate(() => localStorage.setItem('port-taken', '1'));
  await page.reload();
  await settle();
  assert.equal(await page.locator('#localApiToggle').isChecked(), false);
  assert.match(await page.locator('#localApiHelp').textContent(), /^Could not listen/);
  await page.evaluate(() => localStorage.removeItem('port-taken'));
  await page.reload();
  await settle();
  assert.deepEqual(await invoked('set_local_api'), [{ enabled: true }]);

  // Sizes: the usual rows fit the default window, and the smallest window
  // shows Settings without scrolling sideways.
  await click('codexToggle');
  await click('combineToggle');
  await click('antigravityToggle');
  await emit('usage-update', claude(claudeLimits.slice(0, 3)));
  await answer('personal', { account: null, windows: codex(17).windows.slice(1) });
  assert.equal(await page.evaluate(() => { const area = document.querySelector('.usage-content'); return area.scrollHeight <= area.clientHeight; }), true);
  await checkNarrowWindow(300, 180);
  await checkNarrowWindow(224, 171);
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await checkNarrowWindow(224, 171);
  await page.getByRole('button', { name: 'Usage history', exact: true }).click();
  assert.equal((await invoked('open_usage_history')).length, 1);
  await emit('status', { state: 'logged_out', message: 'Sign in to claude.ai' });
  assert.deepEqual([await badgeWords(), await page.evaluate(() => document.documentElement.scrollWidth > innerWidth)], ['', false]);
  await shot('small-settings');
  await page.setViewportSize({ width: 440, height: 1100 });
  await shot('settings');

  // Display order controls operate on whole account blocks, including their
  // status messages. Reordering must not save a config or ask for fresh data.
  const groupOrder = () => page.locator('#widget, #codexSection > div, #antigravitySection').evaluateAll(elements =>
    elements.filter(el => el.getClientRects().length).sort((a, b) => a.getBoundingClientRect().top - b.getBoundingClientRect().top)
      .map(el => el.dataset.service || el.id));
  const order = page.locator('#providerOrder');
  const grip = id => order.locator('[data-service="' + id + '"] .order-handle');
  await click('antigravityToggle');
  await answer('agy', agy(8));
  await page.locator('.row-order summary').click();
  assert.deepEqual(await groupOrder(), ['widget', 'codex', 'codex_team', 'antigravitySection']);
  assert.equal(await grip('codex_team').textContent(), 'Codex <b>Team');
  assert.equal(await order.locator('b').count(), 0);
  const callsBefore = await page.evaluate(() => window.invoked.length);
  await grip('codex_team').press('ArrowUp');
  assert.deepEqual(await groupOrder(), ['widget', 'codex_team', 'codex', 'antigravitySection']);
  await order.locator('[data-service="codex_team"] button').nth(1).click();
  assert.deepEqual(await groupOrder(), ['codex_team', 'widget', 'codex', 'antigravitySection']);
  const start = await grip('antigravity').boundingBox();
  const target = await grip('claude').boundingBox();
  await page.mouse.move(start.x + 10, start.y + 10);
  await page.mouse.down();
  await page.mouse.move(target.x + 10, target.y + 2, { steps: 6 });
  await page.mouse.up();
  assert.deepEqual(await groupOrder(), ['codex_team', 'antigravitySection', 'widget', 'codex']);
  assert.deepEqual(JSON.parse(await saved('provider-order')), ['codex_team', 'antigravity', 'claude', 'codex']);
  assert.equal(await page.evaluate(() => window.invoked.length), callsBefore);
  await emit('usage-update', claude(claudeLimits));
  await emit('codex-refresh');
  assert.deepEqual(await groupOrder(), ['codex_team', 'antigravitySection', 'widget', 'codex']);
  await click('codexToggle');
  assert.deepEqual(await groupOrder(), ['antigravitySection', 'widget']);
  await checkNarrowWindow(224, 171);
  await page.setViewportSize({ width: 440, height: 900 });
  await page.reload();
  await settle();
  await click('codexToggle');
  await answer('team', codex(32));
  await answer('personal', codex(15));
  await emit('status', { state: 'logged_out', message: 'Sign in again' });
  assert.deepEqual(await groupOrder(), ['codex_team', 'antigravitySection', 'widget', 'codex']);
  await emit('usage-update', claude(claudeLimits));
  await click('codexAdd');
  assert.equal(await order.locator('li').count(), 5);
  await click('settingsBtn');
  await page.locator('.row-order summary').click();
  await shot('display-order');

  assert.deepEqual(page.errors, []);
  console.log(`PASS: first start, Claude, Codex and Antigravity rows, display switches, drag and keyboard ordering, errors, outdated answers, accounts file, restart, 440x420, narrow rows and Settings down to 224x171. Screenshots: ${output}`);
} finally {
  await browser.close();
}
