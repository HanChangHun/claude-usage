import { seriesFor, nearestPointIndex, binSize, tickStep, boundaries, binRises } from './history-data.js';
import { accountLabel, parseCodexConfig, codexAccounts, historyProvider } from './codex.js';
import { ANTIGRAVITY_KEY, CODEX_KEY, readFlag } from './settings.js';

const $ = id => document.getElementById(id);
const NS = 'http://www.w3.org/2000/svg';
const MINUTE = 60_000, HOUR = 60 * MINUTE, DAY = 24 * HOUR;
const MAX_SPAN = 90 * DAY, MIN_SPAN = 10 * MINUTE;
// Chart geometry in viewBox units (0 0 820 260).
const WIDTH = 820, TOP = 12, BOTTOM = 222, LEFT = 48, RIGHT = 808;
const fmt = value => new Intl.NumberFormat(undefined, { maximumFractionDigits: 2 }).format(value);
const dateTime = ts => new Date(ts).toLocaleString(undefined, { month: 'short', day: 'numeric', hour: '2-digit', minute: '2-digit', second: '2-digit' });
const shortDate = ts => new Date(ts).toLocaleDateString(undefined, { month: 'short', day: 'numeric' });
const clock = ts => new Date(ts).toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit' });
const isMidnight = ts => new Date(ts).getHours() === 0 && new Date(ts).getMinutes() === 0;
// datetime-local fields hold local time without a zone.
const toField = ts => new Date(ts - new Date(ts).getTimezoneOffset() * MINUTE).toISOString().slice(0, 16);
const fromField = value => (value ? new Date(value).getTime() : NaN);
let provider = readFlag(CODEX_KEY) ? 'codex' : 'claude';
// Button and limit names; the Codex ones follow codex-accounts.json.
const names = { claude: 'Claude', codex: 'Codex', antigravity: 'Antigravity' };
const isCodex = () => provider.startsWith('codex');
let mode = 'usage', data = null, points = [], bins = [], step = HOUR, sequence = 0;
let selectedLimit = '';
let xScale, yScale, selected = null, dragBand = null, current = -1, drag = null;

function svg(tag, attrs, text) {
  const node = document.createElementNS(NS, tag);
  Object.entries(attrs).forEach(([key, value]) => node.setAttribute(key, value));
  if (text != null) node.textContent = text;
  return node;
}

function setPressed(attribute, value) {
  document.querySelectorAll(`button[data-${attribute}]`).forEach(button => {
    button.setAttribute('aria-pressed', String(button.dataset[attribute] === value));
  });
}

function showWarning(message) {
  $('historyWarning').textContent = message || '';
  $('historyWarning').classList.toggle('hidden', !message);
}

function binName(size) {
  if (size < HOUR) return `${size / MINUTE} minutes`;
  if (size === HOUR) return 'hour';
  if (size < DAY) return `${size / HOUR} hours`;
  return size === DAY ? 'day' : `${size / DAY} days`;
}

function binRange(bin) {
  if (step < DAY) return `${shortDate(bin.from)} ${clock(bin.from)}–${clock(bin.to)}`;
  return step === DAY ? shortDate(bin.from) : `${shortDate(bin.from)}–${shortDate(bin.to - 1)}`;
}

const items = () => (mode === 'usage' ? points : bins);
// Shown until someone picks another reading or bar.
const newest = () => (mode === 'usage' ? points.length - 1 : bins.findLastIndex(bin => bin.rise != null));

// Shows one reading (Usage %) or one bar (Change) under the chart.
function inspect(index) {
  const item = items()[index];
  if (!item) return;
  selected.replaceChildren();
  current = index;
  if (mode === 'usage') {
    const change = item.delta == null ? 'Change unavailable across a break' : `+${fmt(item.delta)} pp since previous reading`;
    const reset = Number.isFinite(item.reset) ? ` · Resets ${dateTime(item.reset)}` : '';
    $('historyDetail').textContent = `${dateTime(item.ts)} · ${fmt(item.value)}% used · ${change}${reset}`;
    const x = xScale(item.ts);
    selected.append(svg('line', { x1: x, x2: x, y1: TOP, y2: BOTTOM, class: 'chart-cursor' }));
    selected.append(svg('circle', { cx: x, cy: yScale(item.value), r: 4, class: 'chart-selected' }));
    return;
  }
  const rise = item.rise == null ? 'No comparable readings'
    : `+${fmt(item.rise)} pp over ${item.readings} reading${item.readings === 1 ? '' : 's'}`;
  $('historyDetail').textContent = `${binRange(item)} · ${rise}`;
  const x0 = xScale(Math.max(item.from, data.start)), x1 = xScale(Math.min(item.to, data.end));
  selected.append(svg('rect', { x: x0, y: TOP, width: Math.max(1, x1 - x0), height: BOTTOM - TOP, class: 'chart-band' }));
}

// Time labels on clock boundaries: hours for short ranges, dates for long ones.
function drawTimeAxis(chart) {
  const size = tickStep(data.end - data.start);
  boundaries(data.start, data.end, size).filter(ts => ts >= data.start).forEach(ts => {
    const x = xScale(ts);
    const anchor = x < LEFT + 24 ? 'start' : x > RIGHT - 24 ? 'end' : 'middle';
    chart.append(svg('line', { x1: x, x2: x, y1: BOTTOM, y2: BOTTOM + 5, class: 'chart-grid' }));
    chart.append(svg('text', { x, y: 248, 'text-anchor': anchor }, size < DAY && !isMidnight(ts) ? clock(ts) : shortDate(ts)));
  });
}

function render() {
  if (!data) return;
  setPressed('mode', mode);
  selectedLimit = $('historyLimit').value;
  points = seriesFor(data.samples, selectedLimit);
  const latest = points.at(-1);
  const comparable = points.filter(point => point.delta != null);
  $('historyLatest').textContent = latest ? `${fmt(latest.value)}%` : '—';
  $('historyLastTime').textContent = latest ? dateTime(latest.ts) : 'Waiting for a reading';
  $('historyRise').textContent = comparable.length ? `+${fmt(comparable.reduce((sum, point) => sum + point.delta, 0))} pp` : '—';
  $('historyCount').textContent = fmt(points.length);
  step = binSize(data.end - data.start);
  bins = binRises(points, data.start, data.end, step);
  $('historyChartTitle').textContent = mode === 'usage' ? 'Quota used (%)' : `Rise per ${binName(step)} (percentage points)`;
  const chart = $('historyChart');
  chart.replaceChildren();
  const ceiling = mode === 'usage' ? Math.max(100, ...points.map(p => p.value))
    : Math.max(5, ...bins.map(bin => Math.ceil((bin.rise ?? 0) / 5) * 5));
  xScale = ts => LEFT + (ts - data.start) / (data.end - data.start) * (RIGHT - LEFT);
  yScale = value => BOTTOM - value / ceiling * (BOTTOM - TOP);
  for (let i = 0; i <= 4; i++) {
    const value = ceiling * i / 4, y = yScale(value);
    chart.append(svg('line', { x1: LEFT, x2: RIGHT, y1: y, y2: y, class: 'chart-grid' }));
    chart.append(svg('text', { x: LEFT - 9, y: y + 4, 'text-anchor': 'end' }, fmt(value)));
  }
  drawTimeAxis(chart);
  if (mode === 'usage') {
    let path = '';
    points.forEach((point, index) => {
      const x = xScale(point.ts), y = yScale(point.value);
      // Step plot: no invented gradual rise or smoothed peaks between observations.
      path += point.connected ? `H${x}V${y}` : `M${x},${y}`;
      if (points.length <= 288 || (!point.connected && !points[index + 1]?.connected)) {
        chart.append(svg('circle', { cx: x, cy: y, r: 2.2, class: 'chart-point' }));
      }
    });
    chart.append(svg('path', { d: path, class: 'chart-line' }));
  } else {
    // One bar per bin; a bin without comparable readings stays empty.
    bins.forEach(bin => {
      if (bin.rise == null) return;
      const x0 = xScale(Math.max(bin.from, data.start)), x1 = xScale(Math.min(bin.to, data.end));
      const gap = Math.min(4, (x1 - x0) * 0.2), width = Math.max(1, x1 - x0 - gap);
      const height = bin.rise > 0 ? Math.max(1, BOTTOM - yScale(bin.rise)) : 1.5;
      chart.append(svg('rect', { x: x0 + gap / 2, y: BOTTOM - height, width, height,
        class: bin.rise > 0 ? 'chart-bar' : 'chart-bar zero' }));
    });
  }
  selected = svg('g', { 'aria-hidden': 'true' });
  dragBand = svg('rect', { x: 0, y: TOP, width: 0, height: BOTTOM - TOP, class: 'chart-drag', visibility: 'hidden' });
  chart.append(selected, dragBand);
  chart.setAttribute('aria-label', `${names[provider]}, ${$('historyLimit').selectedOptions[0]?.textContent || 'quota'}, ${points.length} readings. ${mode === 'usage' ? 'Percentage used' : `Rise per ${binName(step)}`}. Use the arrow keys for details.`);
  const empty = $('historyEmpty');
  empty.classList.toggle('hidden', points.length > 0 && (mode === 'usage' || comparable.length > 0));
  empty.textContent = points.length ? 'A change needs two readings from the same quota cycle, without a gap.'
    : `No ${names[provider]} readings in this range yet. Recording starts with a successful quota refresh.${isCodex() ? ' Enable Show Codex usage in Settings.'
      : provider === 'antigravity' ? ' Enable Show Antigravity usage in Settings.' : ''}`;
  current = -1;
  chart.setAttribute('tabindex', points.length ? '0' : '-1');
  $('historyDetail').textContent = 'Move over the chart to inspect it, or drag across it to choose a period.';
  inspect(newest());
}

// A preset ends now; Custom uses the From and To fields.
function period() {
  const range = $('historyRange').value;
  if (range !== 'custom') {
    const end = Date.now();
    return { start: end - Number(range) * HOUR, end };
  }
  const start = fromField($('historyFrom').value), end = fromField($('historyTo').value);
  if (!(start < end)) return { error: 'Choose a From time before the To time.' };
  if (end - start > MAX_SPAN) return { error: 'A period can cover at most 90 days, the length of kept history.' };
  return { start, end };
}

function fillPeriod(start, end) {
  for (const [id, ts] of [['historyFrom', start], ['historyTo', end]]) {
    if (document.activeElement !== $(id)) $(id).value = toField(ts);
  }
}

function setLoading(active) {
  $('historyRefresh').disabled = active;
  if (data) return;
  $('historyLastTime').textContent = active ? 'Loading…' : '—';
  $('historyEmpty').classList.toggle('hidden', !active);
  $('historyEmpty').textContent = active ? 'Loading history…' : '';
}

async function refresh() {
  // An invalid edit supersedes an in-flight read even though it starts no read.
  const request = ++sequence;
  const range = period();
  if (range.error) {
    setLoading(false);
    showWarning(range.error);
    return;
  }
  setLoading(true);
  try {
    const result = await window.__TAURI__.core.invoke('read_usage_history', { provider, start: Math.round(range.start), end: Math.round(range.end) });
    if (request !== sequence) return;
    data = result;
    if ($('historyRange').value !== 'custom') fillPeriod(result.start, result.end);
    const limit = $('historyLimit');
    const windows = new Map();
    result.samples.forEach(sample => sample.windows.forEach(row => windows.set(row.id, row.label)));
    limit.replaceChildren(...Array.from(windows, ([id, label]) => {
      const option = document.createElement('option'); option.value = id;
      option.textContent = isCodex() ? accountLabel(label, names[provider]) : label;
      return option;
    }));
    const fallback = provider === 'claude' ? 'weekly_all' : 'weekly';
    if (windows.has(selectedLimit)) limit.value = selectedLimit;
    else if (windows.has(fallback)) limit.value = fallback;
    limit.disabled = !windows.size;
    showWarning(result.warning);
    const picked = current === newest() ? null : items()[current];
    render();
    if (picked) inspect(items().findIndex(item => item.ts === picked.ts && item.from === picked.from && item.to === picked.to));
  } catch (error) {
    if (request !== sequence) return;
    showWarning(`Could not load history. ${String(error)}`);
  } finally {
    if (request === sequence) setLoading(false);
  }
}

// Picks a custom period, as if typed into the From and To fields.
function choosePeriod(start, end) {
  $('historyRange').value = 'custom';
  $('historyFrom').value = toField(start);
  $('historyTo').value = toField(end);
  void refresh();
}

function bindProvider(button) {
  button.addEventListener('click', () => selectProvider(button.dataset.provider));
}

function selectProvider(next) {
  provider = next;
  data = null;
  points = bins = [];
  current = -1;
  selected = dragBand = drag = null;
  // Clear the old provider while loading so it cannot be mistaken for the new one.
  showWarning('');
  document.body.dataset.provider = provider;
  $('historyLimit').replaceChildren();
  $('historyLimit').disabled = true;
  $('historyChart').replaceChildren();
  $('historyChart').setAttribute('aria-label', 'Recorded quota usage over time');
  $('historyLatest').textContent = $('historyRise').textContent = '—';
  $('historyCount').textContent = '0';
  $('historyChart').setAttribute('tabindex', '-1');
  $('historyDetail').textContent = '';
  setPressed('provider', provider);
  void refresh();
}
document.querySelectorAll('button[data-provider]').forEach(bindProvider);
document.querySelectorAll('[data-mode]').forEach(button => button.addEventListener('click', () => { mode = button.dataset.mode; render(); }));
$('historyLimit').addEventListener('change', render);
$('historyRange').addEventListener('change', refresh);
for (const id of ['historyFrom', 'historyTo']) {
  $(id).addEventListener('change', () => {
    $('historyRange').value = 'custom';
    void refresh();
  });
}
$('historyRefresh').addEventListener('click', refresh);

// Arrow keys step through readings (Usage %) or bars (Change) on the focused
// chart; Home and End jump to the ends.
$('historyChart').addEventListener('keydown', event => {
  const list = items();
  if (!list.length) return;
  const steps = { ArrowLeft: -1, ArrowDown: -1, ArrowRight: 1, ArrowUp: 1, PageDown: -12, PageUp: 12 };
  const last = list.length - 1;
  let index;
  if (event.key === 'Home') index = 0;
  else if (event.key === 'End') index = last;
  else if (event.key in steps) index = Math.max(0, Math.min(last, (current < 0 ? last : current) + steps[event.key]));
  else return;
  event.preventDefault();
  inspect(index);
});

function timeAt(event) {
  const rect = $('historyChart').getBoundingClientRect();
  const x = (event.clientX - rect.left) / rect.width * WIDTH;
  const ts = data.start + (x - LEFT) / (RIGHT - LEFT) * (data.end - data.start);
  return Math.max(data.start, Math.min(data.end, ts));
}

$('historyChart').addEventListener('pointerdown', event => {
  if (!data || event.button !== 0) return;
  const ts = timeAt(event);
  drag = { from: ts, to: ts, x: event.clientX };
  $('historyChart').setPointerCapture(event.pointerId);
});
$('historyChart').addEventListener('pointermove', event => {
  if (!data) return;
  const ts = timeAt(event);
  if (drag) {
    drag.to = ts;
    const x0 = xScale(Math.min(drag.from, ts)), x1 = xScale(Math.max(drag.from, ts));
    dragBand?.setAttribute('x', x0);
    dragBand?.setAttribute('width', x1 - x0);
    dragBand?.setAttribute('visibility', 'visible');
    return;
  }
  const index = mode === 'usage' ? nearestPointIndex(points, ts)
    : bins.findIndex(bin => ts >= bin.from && ts < bin.to);
  if (index >= 0 && index !== current) inspect(index);
});
// Dragging across the chart picks that span as a custom period.
$('historyChart').addEventListener('pointerup', event => {
  if (!drag) return;
  const { from, to, x } = drag;
  drag = null;
  dragBand?.setAttribute('visibility', 'hidden');
  if (Math.abs(event.clientX - x) < 8 || Math.abs(to - from) < MIN_SPAN) return;
  choosePeriod(Math.min(from, to), Math.max(from, to));
});
$('historyChart').addEventListener('pointercancel', () => {
  drag = null;
  dragBand?.setAttribute('visibility', 'hidden');
});

// Each Codex account with a folder in codex-accounts.json gets a button after
// Personal, in the same order as the widget rows.
async function loadAccounts() {
  try {
    const file = await window.__TAURI__.core.invoke('read_codex_config');
    if (file?.text == null) return;
    const personalButton = document.querySelector('button[data-provider="codex"]');
    let previous = personalButton;
    for (const account of codexAccounts(parseCodexConfig(file.text))) {
      const key = historyProvider(account.key);
      names[key] = account.name;
      if (account.primary) {
        personalButton.textContent = account.name;
        continue;
      }
      const button = document.createElement('button');
      button.type = 'button';
      button.dataset.provider = key;
      button.textContent = account.name;
      bindProvider(button);
      previous.after(button);
      previous = button;
    }
  } catch { /* keep the default names and only the Personal button */ }
}

await loadAccounts();
// Antigravity appears while its widget toggle is on.
document.querySelector('button[data-provider="antigravity"]').hidden = !readFlag(ANTIGRAVITY_KEY);
selectProvider(provider);
// A custom period that is over cannot change any more, so it is not read again.
function reload() {
  if (!document.hidden && !(period().end < Date.now() - 5 * MINUTE)) void refresh();
}
setInterval(reload, 60_000);
document.addEventListener('visibilitychange', reload);
