// Display preferences for quota rows, shared by Claude, Codex and Antigravity.
// Both are widget-only: the Local API, the CLI and usage history keep every row.

export const COMBINE_KEY = 'combine-windows';
export const SHOW_FABLE_KEY = 'show-fable-weekly';

export function readFlag(key, fallback) {
  try {
    const value = localStorage.getItem(key);
    return value === null ? fallback : value === 'true';
  } catch {
    return fallback;
  }
}

export function writeFlag(key, value) {
  try { localStorage.setItem(key, String(value)); } catch { /* keep the in-memory choice */ }
}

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
