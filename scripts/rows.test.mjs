import test from 'node:test';
import assert from 'node:assert/strict';
import { isFable, layoutLimits, renderLimits } from '../app/src/rows.js';

const session = { id: 'session', label: 'Session (5h)', used_percent: 4, resets_at: null };
const weekly = { id: 'weekly_all', label: 'Weekly (all models)', used_percent: 94, resets_at: null };
const fable = { id: 'weekly_scoped:fable', label: 'Fable weekly', used_percent: 0, resets_at: null, model: 'Fable' };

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

test('Codex and Gemini call their weekly row "weekly"', () => {
  const codexWeekly = { ...weekly, id: 'weekly' };
  assert.deepEqual(layoutLimits([session, codexWeekly], 'Codex Team', true),
    [{ label: 'Codex Team', pair: [session, codexWeekly] }]);
});

test('a bar stays between 0 and 100 percent', () => {
  const width = used_percent => renderLimits([{ ...session, used_percent }], 'Claude').match(/width:([^"]+)/)[1];
  assert.deepEqual([104, 40, -3].map(width), ['100%', '40%', '0%']);
});

test('only the Fable model limit counts as Fable weekly', () => {
  assert.equal(isFable(fable), true);
  assert.equal(isFable({ ...fable, model: 'Opus' }), false);
  assert.equal(isFable(weekly), false);
});
