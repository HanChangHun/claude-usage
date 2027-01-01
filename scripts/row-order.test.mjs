import assert from 'node:assert/strict';
import test from 'node:test';
import { orderedIds } from '../app/src/row-order.js';

const defaults = ['claude', 'codex', 'codex_team', 'antigravity'];

test('missing or malformed display preferences preserve the configured order', () => {
  for (const saved of [null, undefined, {}, 'claude', [null, 7, 'gone']]) {
    assert.deepEqual(orderedIds(defaults, saved), defaults);
  }
});

test('each Codex account can move independently of every other service', () => {
  const saved = ['codex_team', 'antigravity', 'codex', 'claude'];
  assert.deepEqual(orderedIds(defaults, saved), saved);
  assert.deepEqual(orderedIds(defaults.slice().reverse(), saved), saved);
});

test('removed or duplicate IDs are skipped and new accounts follow in configured order', () => {
  const saved = ['codex_team', 'codex_team', 'unknown', 'claude', 'antigravity', 'codex'];
  const current = ['claude', 'codex', 'codex_lab2', 'codex_lab1', 'antigravity'];
  assert.deepEqual(orderedIds(current, saved), ['claude', 'antigravity', 'codex', 'codex_lab2', 'codex_lab1']);
  assert.deepEqual(orderedIds(defaults, saved), ['codex_team', 'claude', 'antigravity', 'codex']);
});
