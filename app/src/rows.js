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

// Items are { label, utilization, resets_at, window } where window is
// 'session' (5 hours), 'weekly' (7 days) or absent for any other limit.
// When `combine` is on and both windows are present, they become one item
// { label: name, pair: [session, weekly] } at the first of their positions.
// Every other item keeps its place, so per-model limits stay separate rows.
export function layoutLimits(items, name, combine) {
  if (!combine) return items;
  const session = items.findIndex(item => item.window === 'session');
  const weekly = items.findIndex(item => item.window === 'weekly');
  if (session < 0 || weekly < 0) return items;
  const first = Math.min(session, weekly);
  const pair = { label: name, pair: [items[session], items[weekly]] };
  return items.flatMap((item, index) => {
    if (index === first) return [pair];
    return index === session || index === weekly ? [] : [item];
  });
}

// Claude reports per-model weekly limits with the model name in the scope.
export function isFableLimit(limit) {
  return /\bfable\b/i.test(limit?.scope?.model?.display_name || '');
}
