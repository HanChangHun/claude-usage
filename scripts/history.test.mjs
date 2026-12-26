import test from 'node:test';
import assert from 'node:assert/strict';
import { seriesFor, nearestPoint, nearestPointIndex, SAMPLE_MS, binSize, tickStep, boundaries, binRises } from '../app/src/history-data.js';

const HOUR = 3_600_000, DAY = 24 * HOUR;

test('histogram bins and time labels follow the range length', () => {
  assert.deepEqual([6, 24, 168, 720, 2160].map(hours => binSize(hours * HOUR) / 60_000),
    [15, 60, 360, 1440, 1440]);
  assert.deepEqual([6, 24, 168, 720, 2160].map(hours => tickStep(hours * HOUR) / 60_000),
    [60, 360, 1440, 10080, 20160]);
});

test('time labels and bins start on clock boundaries', () => {
  const end = new Date(2026, 11, 2, 19, 53).getTime();
  const ticks = boundaries(end - DAY, end, 6 * HOUR).filter(ts => ts >= end - DAY);
  assert.deepEqual(ticks.map(ts => new Date(ts).getHours()), [0, 6, 12, 18]);
  assert.ok(ticks.every(ts => new Date(ts).getMinutes() === 0));
});

test('multi-hour bins follow local clock boundaries on short and long days', t => {
  const original = process.env.TZ;
  t.after(() => {
    if (original == null) delete process.env.TZ;
    else process.env.TZ = original;
  });
  process.env.TZ = 'America/New_York';
  for (const [month, day, hours] of [[2, 14, 23], [10, 7, 25]]) {
    const at = h => new Date(2027, month, day, h).getTime();
    assert.equal(boundaries(at(0), at(24), HOUR).length, hours + 1);
    const edges = [0, 6, 12, 18, 24].map(at);
    assert.deepEqual(boundaries(at(0), at(24), 6 * HOUR), edges);
    assert.deepEqual(boundaries(at(6) + 1, at(24), 6 * HOUR), edges.slice(1));
    const points = [at(6) - 1, at(6), at(12)].map(ts => ({ ts, delta: 1 }));
    const bins = binRises(points, at(0), at(24) - 1, 6 * HOUR);
    assert.deepEqual(bins.map(bin => bin.to), edges.slice(1));
    assert.deepEqual(bins.map(bin => bin.rise), [1, 1, 1, null]);
  }
});

test('bins add up comparable rises and leave gaps empty', () => {
  const t0 = new Date(2026, 11, 2, 10, 0).getTime();
  const at = (minutes, value) => ({ ts: t0 + minutes * 60_000, segment: 'a',
    windows: [{ id: 'weekly', used_percent: value, resets_at: '2026-12-09T00:00:00Z' }] });
  const points = seriesFor([at(0, 40), at(5, 41), at(10, 43), at(65, 43), at(70, 44)], 'weekly');
  const bins = binRises(points, t0, t0 + 3 * HOUR, HOUR);
  assert.deepEqual(bins.map(bin => [bin.rise, bin.readings]), [[3, 2], [1, 1], [null, 0], [null, 0]]);
});

const start = Date.parse('2026-11-27T10:00:00Z');
const reset = '2026-12-01T00:00:00Z';
const sample = (index, value, extra = {}) => ({ ts: start + index * SAMPLE_MS,
  segment: 'login-a', windows: [{ id: 'weekly', used_percent: value, resets_at: reset }], ...extra });

test('flat readings remain zero, increases are percentage points', () => {
  const points = seriesFor([sample(0, 40), sample(1, 40), sample(2, 42.5)], 'weekly');
  assert.deepEqual(points.map(p => p.delta), [null, 0, 2.5]);
  assert.deepEqual(points.map(p => p.connected), [false, true, true]);
});

test('gaps, account changes and quota resets cannot be counted as consumption', () => {
  for (const next of [sample(3, 60), sample(1, 60, { segment: 'login-b' }),
    sample(1, 60, { windows: [{ id: 'weekly', used_percent: 60, resets_at: '2026-12-08T00:00:00Z' }] }),
    sample(1, 5), sample(1, 60, { windows: [{ id: 'weekly', used_percent: 60, resets_at: null }] })]) {
    const points = seriesFor([sample(0, 40), next], 'weekly');
    assert.equal(points[1].delta, null);
    assert.equal(points[1].connected, false);
  }
});

test('small shifts in the reported reset time keep the same quota cycle', () => {
  // Real claude.ai readings: the reset moves by fractions of a second between polls.
  const at = (index, value, resets_at) => sample(index, value, { windows: [{ id: 'weekly', used_percent: value, resets_at }] });
  const points = seriesFor([
    at(0, 94, '2026-12-01T00:00:00.030700+00:00'),
    at(1, 94, '2026-11-30T23:59:59.789179+00:00'),
    at(2, 95, '2026-12-01T00:00:01Z'),
  ], 'weekly');
  assert.deepEqual(points.map(p => p.delta), [null, 0, 1]);
  assert.deepEqual(points.map(p => p.connected), [false, true, true]);
});

test('absent limits and expired cycles do not produce an interpolated line', () => {
  const missing = seriesFor([sample(0, 40), sample(0.5, 0, { windows: [] }), sample(1, 45)], 'weekly');
  assert.equal(missing.length, 2);
  assert.equal(missing[1].delta, null);
  const expired = [sample(0, 40), sample(1, 45)].map(s => ({ ...s,
    windows: [{ id: 'weekly', used_percent: 40, resets_at: '2026-11-26T00:00:00Z' }] }));
  assert.equal(seriesFor(expired, 'weekly')[1].delta, null);
  // Two adjacent sampling buckets can be only seconds apart. A later reset
  // within the drift tolerance cannot make an already expired reading valid.
  const nearReset = (index, offset) => sample(index, 40, {
    windows: [{ id: 'weekly', used_percent: 40, resets_at: new Date(start + offset).toISOString() }],
  });
  assert.equal(seriesFor([nearReset(0, -1000), nearReset(0.1, 60_000)], 'weekly')[1].delta, null);
});

test('nearest reading uses real observation times including edge cases', () => {
  const points = seriesFor([sample(0, 40), sample(1, 42)], 'weekly');
  assert.equal(nearestPoint([], start), null);
  assert.equal(nearestPoint(points, start - 1000), points[0]);
  assert.equal(nearestPoint(points, start + SAMPLE_MS * 0.8), points[1]);
  assert.equal(nearestPoint(points, start + 10 * SAMPLE_MS), points[1]);
});

test('a 90-day hover finds the chart index without scanning the series', () => {
  const count = 90 * DAY / SAMPLE_MS;
  let reads = 0;
  const points = new Proxy({ length: count }, {
    get(target, key) {
      if (key === 'length') return target.length;
      reads++;
      return { ts: start + Number(key) * SAMPLE_MS };
    },
  });
  assert.equal(nearestPointIndex([], start), -1);
  assert.equal(nearestPointIndex(points, start + (count - 1.5) * SAMPLE_MS), count - 1);
  assert.ok(reads <= Math.ceil(Math.log2(count)) + 2);
});
