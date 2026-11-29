import test from 'node:test';
import assert from 'node:assert/strict';
import { parseCodexConfig, codexLimits } from '../app/src/codex.js';

test('hand-written codex-accounts.json keeps valid accounts only', () => {
  const config = parseCodexConfig(`\uFEFF{
    "enabled": true,
    "accounts": [
      { "name": " Codex Team ", "home": " ~\\\\.codex-team " },
      { "home": "D:\\\\codex-lab" },
      { "name": "No folder" },
      "not an account"
    ]
  }`);
  assert.equal(config.enabled, true);
  assert.deepEqual(config.accounts, [
    { name: 'Codex Team', home: '~\\.codex-team' },
    { name: 'Codex 3', home: 'D:\\codex-lab' },
  ]);
});

test('missing fields leave the toggle alone and mean no extra accounts', () => {
  assert.deepEqual(parseCodexConfig('{}'), { enabled: undefined, accounts: [] });
  assert.deepEqual(parseCodexConfig('{"enabled":"yes","accounts":{}}'), { enabled: undefined, accounts: [] });
});

test('text that is not a JSON object is rejected', () => {
  for (const text of ['', '[]', 'null', '{"enabled": true,}']) {
    assert.throws(() => parseCodexConfig(text));
  }
});

test('each account labels its rows with its own name', () => {
  const usage = { rateLimits: { limitId: 'codex',
    primary: { usedPercent: 12, windowDurationMins: 300, resetsAt: null },
    secondary: { usedPercent: 88, windowDurationMins: 10080, resetsAt: null } } };
  assert.deepEqual(codexLimits(usage, 'Codex Team').map(limit => limit.label),
    ['Codex Team session (5h)', 'Codex Team weekly']);
  assert.deepEqual(codexLimits(usage).map(limit => limit.label), ['Codex session (5h)', 'Codex weekly']);
});
