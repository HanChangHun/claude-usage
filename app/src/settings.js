// The widget's own choices and the names they are stored under in the browser
// storage. Without storage a choice lasts until the app closes.
export const CODEX_KEY = 'codex-usage-enabled';
export const ANTIGRAVITY_KEY = 'antigravity-usage-enabled';
export const LOCAL_API_KEY = 'local-api-enabled';
export const COMBINE_KEY = 'combine-windows';
export const SHOW_FABLE_KEY = 'show-fable-weekly';
export const ORDER_KEY = 'provider-order';
export const REFRESH_KEY = 'refresh-interval-secs';
export const PIN_KEY = 'always-on-top';

export function readSetting(key) {
  try { return localStorage.getItem(key); } catch { return null; }
}

export function writeSetting(key, value) {
  try { localStorage.setItem(key, String(value)); } catch { /* keep the in-memory choice */ }
}

export function readFlag(key, fallback = false) {
  const value = readSetting(key);
  return value === null ? fallback : value === 'true';
}
