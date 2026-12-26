// Only compare consecutive observations of the same quota cycle and login.
// Missing samples, resets and decreases must never look like consumption.
export const SAMPLE_MS = 5 * 60 * 1000;
export const MAX_GAP_MS = 8 * 60 * 1000;
// Each poll reports the same reset a little differently: claude.ai moves it by
// fractions of a second, Codex by a second. A new quota cycle moves it by hours.
export const RESET_TOLERANCE_MS = 5 * 60 * 1000;

export function seriesFor(samples, id) {
  let previous = null;
  return samples.flatMap(sample => {
    const row = sample.windows.find(window => window.id === id);
    if (!row || !Number.isFinite(row.used_percent)) {
      previous = null;
      return [];
    }
    const point = { ts: sample.ts, segment: sample.segment, value: row.used_percent,
      reset: row.resets_at ? Date.parse(row.resets_at) : NaN, delta: null, connected: false };
    if (previous) {
      const elapsed = point.ts - previous.ts;
      const sameCycle = previous.reset > previous.ts && point.reset > point.ts
        && Math.abs(point.reset - previous.reset) <= RESET_TOLERANCE_MS;
      point.connected = elapsed > 0 && elapsed <= MAX_GAP_MS
        && point.segment === previous.segment && sameCycle && point.value >= previous.value;
      if (point.connected) point.delta = point.value - previous.value;
    }
    previous = point;
    return [point];
  });
}

const MINUTE = 60_000, HOUR = 60 * MINUTE;
const BIN_STEPS = [5, 10, 15, 30, 60, 120, 180, 360, 720, 1440].map(m => m * MINUTE);
const TICK_STEPS = [15, 30, 60, 120, 180, 360, 720, 1440, 2880, 10080, 20160, 43200].map(m => m * MINUTE);

// The smallest step that splits the span into at most `count` parts.
function stepFor(span, steps, count) {
  return steps.find(step => span / step <= count) ?? steps.at(-1);
}
// About 30 histogram bars, each at most a day wide (so 90 days shows 90 daily
// bars), and at most 7 time labels for any range.
export const binSize = span => stepFor(span, BIN_STEPS, 30);
export const tickStep = span => stepFor(span, TICK_STEPS, 7);

// Multi-hour and daily steps follow the wall clock, even on a 23- or 25-hour
// day. Smaller steps use elapsed time so both copies of a repeated hour appear.
function clockBoundary(ts, step, offset) {
  const date = new Date(ts);
  const hours = step / HOUR;
  const slot = Math.floor(date.getHours() / hours) + offset;
  return date.setHours(slot * hours, 0, 0, 0);
}

function floorLocal(ts, step) {
  if (step > HOUR) return clockBoundary(ts, step, 0);
  const midnight = new Date(ts).setHours(0, 0, 0, 0);
  return midnight + Math.floor((ts - midnight) / step) * step;
}

export function nextLocal(ts, step) {
  return step <= HOUR ? ts + step : clockBoundary(ts, step, 1);
}

// Clock-aligned times from the step at or before `start` through `end`.
export function boundaries(start, end, step) {
  const edges = [];
  for (let edge = floorLocal(start, step); edge <= end; edge = nextLocal(edge, step)) edges.push(edge);
  return edges;
}

// Adds up the rise of comparable readings in each bin. A bin without any
// comparable reading keeps `rise: null`, so a gap is never drawn as zero.
export function binRises(points, start, end, step) {
  const edges = boundaries(start, end, step);
  const bins = edges.map((from, i) => ({ from, to: edges[i + 1] ?? nextLocal(from, step), rise: null, readings: 0 }));
  let index = 0;
  for (const point of points) {
    if (point.delta == null) continue;
    while (index < bins.length - 1 && point.ts >= bins[index].to) index++;
    const bin = bins[index];
    if (!bin || point.ts < bin.from || point.ts >= bin.to) continue;
    bin.rise = (bin.rise ?? 0) + point.delta;
    bin.readings += 1;
  }
  return bins;
}

export function nearestPointIndex(points, ts) {
  if (!points.length) return -1;
  let low = 0, high = points.length - 1;
  while (low < high) {
    const middle = Math.floor((low + high) / 2);
    if (points[middle].ts < ts) low = middle + 1;
    else high = middle;
  }
  return low > 0 && ts - points[low - 1].ts < points[low].ts - ts ? low - 1 : low;
}

export function nearestPoint(points, ts) {
  return points[nearestPointIndex(points, ts)] ?? null;
}
