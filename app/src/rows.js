// Display of the quota rows of Claude, Codex and Antigravity. It changes the
// widget only: the Local API, the CLI and usage history keep every row.
import { COMBINE_KEY, readFlag } from './settings.js';

// Takes the rows that the backend makes for the widget, the Local API and the
// usage history alike. When `combine` is on and both the 5-hour and the weekly
// row are present, they become one item { label: name, pair: [session, weekly] }
// at the first of their positions. Every other row keeps its place, so
// per-model limits stay separate rows.
export function layoutLimits(rows, name, combine) {
  if (!combine) return rows;
  const session = rows.findIndex(row => row.id === 'session');
  const weekly = rows.findIndex(row => row.id === 'weekly' || row.id === 'weekly_all');
  if (session < 0 || weekly < 0) return rows;
  const first = Math.min(session, weekly);
  const pair = { label: name, pair: [rows[session], rows[weekly]] };
  return rows.flatMap((row, index) => {
    if (index === first) return [pair];
    return index === session || index === weekly ? [] : [row];
  });
}

export const isFable = row => /\bfable\b/i.test(row.model ?? '');

function fmtUntil(ms) {
  const diff = ms - Date.now();
  if (diff <= 0) return 'expired';
  const totalMin = Math.floor(diff / 60000);
  const d = Math.floor(totalMin / 1440);
  const h = Math.floor((totalMin % 1440) / 60);
  const m = totalMin % 60;
  if (d > 0) return `${d}d ${h}h`;
  if (h > 0) return `${h}h ${m}m`;
  return `${m}m`;
}

function pctClass(p) {
  if (p === 0) return 'zero';
  if (p >= 90) return 'crit';
  if (p >= 70) return 'warn';
  return '';
}

const CLOCK = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9.5"/><polyline points="12 6.5 12 12 16 14"/></svg>';

function esc(s) {
  return String(s).replace(/[&<>"']/g, c =>
    ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
}

function reading(row) {
  const pct = Math.max(0, Math.min(100, row.used_percent));
  return { pct, cls: pctClass(pct), resetAt: row.resets_at ? new Date(row.resets_at).getTime() : null };
}

const countdown = resetAt => `<span data-reset="${resetAt}">${fmtUntil(resetAt)}</span>`;
const bar = ({ pct, cls }, title = '') => `<div class="bar"${title}><div class="fill ${cls}" style="width:${pct}%"></div></div>`;

function renderRow(row) {
  const { pct, cls, resetAt } = reading(row);
  const label = esc(row.label);
  return `
    <div class="row">
      <div class="row-head">
        <span class="label" title="${label}">${label}</span>
        <span class="pct ${cls}">${Math.round(pct)}%</span>
        ${resetAt ? `<span class="reset" title="Resets at ${new Date(resetAt).toLocaleString()}">${CLOCK}${countdown(resetAt)}</span>` : ''}
      </div>
      ${bar({ pct, cls })}
    </div>`;
}

// One row for a 5-hour and a weekly limit: both percentages in the head and
// two thin bars, 5h on top and 7d below, in the same order as the head.
const PAIR_TAGS = ['5h', '7d'];
function renderPairRow({ label: name, pair }) {
  const parts = pair.map((row, i) => ({ tag: PAIR_TAGS[i], ...reading(row) }));
  const resets = parts.filter(p => p.resetAt);
  const title = resets.map(p => `${p.tag} resets at ${new Date(p.resetAt).toLocaleString()}`).join('\n');
  const label = esc(name);
  return `
    <div class="row pair-row">
      <div class="row-head">
        <span class="label" title="${label}">${label}</span>
        ${parts.map(p => `<span class="pair-pct"><span class="win">${p.tag}</span><span class="pct ${p.cls}">${Math.round(p.pct)}%</span></span>`).join('')}
        ${resets.length ? `<span class="reset" title="${esc(title)}">${CLOCK}${resets.map(p => countdown(p.resetAt)).join('<span class="reset-sep">·</span>')}</span>` : ''}
      </div>
      <div class="bars">
        ${parts.map(p => bar(p, ` title="${p.tag} ${Math.round(p.pct)}%"`)).join('')}
      </div>
    </div>`;
}

export function renderLimits(rows, name) {
  return layoutLimits(rows, name, readFlag(COMBINE_KEY))
    .map(item => (item.pair ? renderPairRow(item) : renderRow(item)))
    .join('');
}

// What Codex and Antigravity show, so a change of the combine switch can draw
// the same readings again.
const shown = new WeakMap();

export function fillLimits(element, rows, name) {
  shown.set(element, { rows, name });
  element.innerHTML = renderLimits(rows, name);
}

export function redrawLimits() {
  // Rows cleared after an error stay cleared.
  for (const element of document.querySelectorAll('.codex-rows:not(:empty)')) {
    const { rows, name } = shown.get(element);
    fillLimits(element, rows, name);
  }
}

export function tickCountdowns() {
  for (const element of document.querySelectorAll('[data-reset]')) {
    element.textContent = fmtUntil(Number(element.dataset.reset));
  }
}
