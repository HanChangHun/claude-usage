import test from 'node:test';
import assert from 'node:assert/strict';
import { isFableLimit, layoutLimits } from '../app/src/rows.js';
import { antigravityLimits } from '../app/src/antigravity.js';
import { codexLimits } from '../app/src/codex.js';

const session = { label: 'Session (5h)', utilization: 4, resets_at: null, window: 'session' };
const weekly = { label: 'Weekly (all models)', utilization: 94, resets_at: null, window: 'weekly' };
const fable = { label: 'Fable weekly', utilization: 0, resets_at: null };

test('combining puts 5h and weekly into one row and keeps other rows in place', () => {
  assert.deepEqual(layoutLimits([session, weekly, fable], 'Claude', true), [
    { label: 'Claude', pair: [session, weekly] },
    fable,
  ]);
  // The pair keeps 5h first even when weekly is listed first.
  assert.deepEqual(layoutLimits([fable, weekly, session], 'Claude', true), [
    fable,
    { label: 'Claude', pair: [session, weekly] },
  ]);
});

test('rows stay separate when combining is off or a window is missing', () => {
  assert.deepEqual(layoutLimits([session, weekly], 'Claude', false), [session, weekly]);
  assert.deepEqual(layoutLimits([weekly, fable], 'Claude', true), [weekly, fable]);
  assert.deepEqual(layoutLimits([], 'Claude', true), []);
});

test('Codex and Gemini rows carry their window kind', () => {
  const codex = codexLimits({
    rateLimits: {
      primary: { usedPercent: 12, windowDurationMins: 300, resetsAt: 1 },
      secondary: { usedPercent: 29, windowDurationMins: 10080, resetsAt: 2 },
    },
  }, 'Codex Team');
  assert.deepEqual(codex.map(row => row.window), ['session', 'weekly']);
  assert.equal(layoutLimits(codex, 'Codex Team', true)[0].label, 'Codex Team');

  const gemini = antigravityLimits({ groups: [{ name: 'Gemini Models', buckets: [
    { window: 'weekly', remainingFraction: 0.25 },
    { window: '5h', remainingFraction: 0.48 },
  ] }] });
  assert.deepEqual(gemini.map(row => [row.window, Math.round(row.utilization)]), [['session', 52], ['weekly', 75]]);
});

test('only the Fable model limit counts as Fable weekly', () => {
  assert.equal(isFableLimit({ scope: { model: { display_name: 'Fable' } } }), true);
  assert.equal(isFableLimit({ scope: { model: { display_name: 'Opus' } } }), false);
  assert.equal(isFableLimit({ kind: 'weekly_all' }), false);
});
