import test from 'node:test';
import assert from 'node:assert/strict';
import { parseCodexConfig, codexAccounts, codexLimits } from '../app/src/codex.js';

test('hand-written codex-accounts.json fills the Personal and Team slots', () => {
  const config = parseCodexConfig(`\uFEFF{
    "enabled": true,
    "personal": { "label": " Codex Pro ", "home": " ~\\\\.codex-personal " },
    "team": { "label": "", "home": "D:\\\\codex-team" }
  }`);
  assert.deepEqual(config, {
    enabled: true,
    personal: { label: 'Codex Pro', home: '~\\.codex-personal' },
    team: { label: 'Codex Team', home: 'D:\\codex-team' },
  });
});

test('missing fields leave the toggle alone and keep the defaults', () => {
  const defaults = { personal: { label: 'Codex', home: '' }, team: { label: 'Codex Team', home: '' } };
  assert.deepEqual(parseCodexConfig('{}'), { enabled: undefined, ...defaults });
  assert.deepEqual(parseCodexConfig('{"enabled":"yes","personal":[],"team":"x"}'), { enabled: undefined, ...defaults });
});

test('a v0.6.2 account list moves into the two slots', () => {
  const config = parseCodexConfig(`{
    "enabled": true,
    "accounts": [
      { "name": "Codex Personal", "home": "~\\\\.codex-personal" },
      { "name": "No folder" },
      { "name": "Codex Team", "home": "~\\\\.codex-team" },
      { "name": "Codex Lab", "home": "D:\\\\codex-lab" }
    ]
  }`);
  assert.deepEqual(config.personal, { label: 'Codex Personal', home: '~\\.codex-personal' });
  assert.deepEqual(config.team, { label: 'Codex Team', home: '~\\.codex-team' });
  const onlyTeam = parseCodexConfig('{"accounts":[{"name":"Codex Team","home":"~\\\\.codex-team"}]}');
  assert.deepEqual(onlyTeam.personal, { label: 'Codex', home: '' });
  assert.deepEqual(onlyTeam.team, { label: 'Codex Team', home: '~\\.codex-team' });
});

test('text that is not a JSON object is rejected', () => {
  for (const text of ['', '[]', 'null', '{"enabled": true,}']) {
    assert.throws(() => parseCodexConfig(text));
  }
});

test('Team is queried only when it has a folder; Personal is primary', () => {
  const off = parseCodexConfig('{}');
  assert.deepEqual(codexAccounts(off), [{ key: 'personal', name: 'Codex', home: '', primary: true }]);
  const both = parseCodexConfig('{"team":{"home":"~\\\\.codex-team"}}');
  assert.deepEqual(codexAccounts(both).map(account => [account.key, account.primary]),
    [['personal', true], ['team', false]]);
});

test('each account labels its rows with its own name', () => {
  const usage = { rateLimits: { limitId: 'codex',
    primary: { usedPercent: 12, windowDurationMins: 300, resetsAt: null },
    secondary: { usedPercent: 88, windowDurationMins: 10080, resetsAt: null } } };
  assert.deepEqual(codexLimits(usage, 'Codex Team').map(limit => limit.label),
    ['Codex Team session (5h)', 'Codex Team weekly']);
  assert.deepEqual(codexLimits(usage).map(limit => limit.label), ['Codex session (5h)', 'Codex weekly']);
});
