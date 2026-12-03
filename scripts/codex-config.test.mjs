import test from 'node:test';
import assert from 'node:assert/strict';
import { parseCodexConfig, codexAccounts, codexLimits, historyProvider, newAccountId } from '../app/src/codex.js';

test('hand-written codex-accounts.json lists Personal and any other accounts', () => {
  const config = parseCodexConfig(`\uFEFF{
    "enabled": true,
    "personal": { "label": " Codex Pro ", "home": " ~\\\\.codex-personal " },
    "others": [
      { "id": "team", "label": "", "home": "D:\\\\codex-team" },
      { "id": "lab2", "label": "Codex Lab", "home": "" }
    ]
  }`);
  assert.deepEqual(config, {
    enabled: true,
    personal: { label: 'Codex Pro', home: '~\\.codex-personal' },
    others: [
      { id: 'team', label: 'Codex 2', home: 'D:\\codex-team' },
      { id: 'lab2', label: 'Codex Lab', home: '' },
    ],
  });
});

test('missing fields leave the toggle alone and keep the defaults', () => {
  const defaults = { personal: { label: 'Codex', home: '' }, others: [] };
  assert.deepEqual(parseCodexConfig('{}'), { enabled: undefined, ...defaults });
  assert.deepEqual(parseCodexConfig('{"enabled":"yes","personal":[],"others":"x"}'), { enabled: undefined, ...defaults });
});

test('the v0.7 Team slot becomes the first other account and keeps its history', () => {
  const config = parseCodexConfig(`{
    "personal": { "label": "Codex", "home": "~\\\\.codex-personal" },
    "team": { "label": "Codex Team", "home": "~\\\\.codex-team" }
  }`);
  assert.deepEqual(config.others, [{ id: 'team', label: 'Codex Team', home: '~\\.codex-team' }]);
  assert.equal(historyProvider(config.others[0].id), 'codex_team');
  assert.deepEqual(parseCodexConfig('{"team":{"label":"Codex Team","home":""}}').others, []);
});

test('entries without a valid id get one from their folder, unique in the list', () => {
  const text = `{ "others": [
    { "label": "A", "home": "~\\\\.codex-team2" },
    { "id": "Bad Id", "label": "B", "home": "~\\\\.CODEX-TEAM2" },
    { "id": "team", "label": "C", "home": "x" },
    { "id": "team", "label": "D", "home": "y" } ] }`;
  const ids = parseCodexConfig(text).others.map(other => other.id);
  assert.equal(ids[0], parseCodexConfig(text).others[0].id, 'same folder, same id');
  assert.match(ids[0], /^f[a-z0-9]+$/);
  assert.equal(new Set(ids).size, 4);
  assert.ok(ids.every(id => /^[a-z0-9]{1,16}$/.test(id)));
  assert.deepEqual(ids.slice(2), ['team', 'team2']);
  const added = newAccountId([{ id: Date.now().toString(36) }]);
  assert.match(added, /^[a-z0-9]{1,16}$/);
});

test('a v0.6.2 account list keeps every account', () => {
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
  assert.deepEqual(config.others.map(other => [other.label, other.home]),
    [['Codex Team', '~\\.codex-team'], ['Codex Lab', 'D:\\codex-lab']]);
  assert.equal(config.others[0].id, 'team');
  const onlyTeam = parseCodexConfig('{"accounts":[{"name":"Codex Team","home":"~\\\\.codex-team"}]}');
  assert.deepEqual(onlyTeam.personal, { label: 'Codex', home: '' });
  assert.deepEqual(onlyTeam.others, [{ id: 'team', label: 'Codex Team', home: '~\\.codex-team' }]);
});

test('text that is not a JSON object is rejected', () => {
  for (const text of ['', '[]', 'null', '{"enabled": true,}']) {
    assert.throws(() => parseCodexConfig(text));
  }
});

test('other accounts are queried only when they have a folder; Personal is primary', () => {
  const off = parseCodexConfig('{}');
  assert.deepEqual(codexAccounts(off), [{ key: 'personal', name: 'Codex', home: '', primary: true }]);
  const three = parseCodexConfig(`{ "others": [
    { "id": "team", "label": "Codex Team", "home": "~\\\\.codex-team" },
    { "id": "off", "home": "" },
    { "id": "team2", "label": "Codex Team 2", "home": "~\\\\.codex-team2" } ] }`);
  assert.deepEqual(codexAccounts(three).map(account => [account.key, account.name, account.primary]),
    [['personal', 'Codex', true], ['team', 'Codex Team', false], ['team2', 'Codex Team 2', false]]);
  assert.deepEqual(codexAccounts(three).map(account => historyProvider(account.key)),
    ['codex', 'codex_team', 'codex_team2']);
});

test('each account labels its rows with its own name', () => {
  const usage = { rateLimits: { limitId: 'codex',
    primary: { usedPercent: 12, windowDurationMins: 300, resetsAt: null },
    secondary: { usedPercent: 88, windowDurationMins: 10080, resetsAt: null } } };
  assert.deepEqual(codexLimits(usage, 'Codex Team').map(limit => limit.label),
    ['Codex Team session (5h)', 'Codex Team weekly']);
  assert.deepEqual(codexLimits(usage).map(limit => limit.label), ['Codex session (5h)', 'Codex weekly']);
});


test('Personal ID is reserved and stable IDs survive label/order changes', () => {
  const first = parseCodexConfig(JSON.stringify({ others: [
    { id: 'personal', home: 'x' }, { id: 'mx72dtgv', label: 'One', home: 'b' }, { id: 'team', label: 'Two', home: 'a' },
  ] }));
  assert.deepEqual(first.others.map(a => a.id), ['personal2', 'mx72dtgv', 'team']);
  const second = parseCodexConfig(JSON.stringify({ others: [
    { id: 'team', label: 'One', home: 'a' }, { id: 'mx72dtgv', label: 'Two', home: 'b' },
  ] }));
  assert.deepEqual(second.others.map(a => a.id), ['team', 'mx72dtgv']);
});
