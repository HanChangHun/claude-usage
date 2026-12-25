// Tauri 2 frontend entry — listens for usage/status events from Rust
// and renders the widget. Uses globals exposed by `withGlobalTauri: true`.

import { initAntigravity } from './antigravity.js';
import { initCodex } from './codex.js';
import { initLocalApi } from './local-api.js';
import { renderAccount } from './account.js';
import { COMBINE_KEY, SHOW_FABLE_KEY, isFableLimit, layoutLimits, readFlag, writeFlag } from './rows.js';

const { event, core } = window.__TAURI__;
// Plugin imports (loaded dynamically; available because withGlobalTauri exposes them)
const updaterApi = window.__TAURI__.updater;
const dialogApi = window.__TAURI__.dialog;
const processApi = window.__TAURI__.process;

const $ = (id) => document.getElementById(id);

let lastPayload = null;
let statusState = null; // last failed read: 'logged_out' | 'error', null after a good one
let inFlightRefresh = false;
let refreshTimeoutId = null;

// ---------- formatting ----------
function fmtUntil(ms) {
  const diff = ms - Date.now();
  if (!Number.isFinite(diff) || diff <= 0) return 'expired';
  const totalMin = Math.floor(diff / 60000);
  const d = Math.floor(totalMin / 1440);
  const h = Math.floor((totalMin % 1440) / 60);
  const m = totalMin % 60;
  if (d > 0) return `${d}d ${h}h`;
  if (h > 0) return `${h}h ${m}m`;
  return `${m}m`;
}

function fmtUpdated(ts) {
  const diff = Date.now() - ts;
  if (diff < 45_000) return 'Updated just now';
  const totalMin = Math.floor(diff / 60_000);
  if (totalMin < 60) return `Updated ${totalMin}m ago`;
  const h = Math.floor(totalMin / 60);
  if (h < 24) return `Updated ${h}h ago`;
  const d = Math.floor(h / 24);
  return `Updated ${d}d ago`;
}

function isStale(ts) { return Date.now() - ts > 10 * 60_000; }

function pctClass(p) {
  if (p === 0) return 'zero';
  if (p >= 90) return 'crit';
  if (p >= 70) return 'warn';
  return '';
}

function clockIcon() {
  return `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9.5"/><polyline points="12 6.5 12 12 16 14"/></svg>`;
}

const LIMIT_DEFS = [
  { key: 'five_hour',        label: 'Session (5h)' },
  { key: 'seven_day',        label: 'Weekly' },
  { key: 'seven_day_opus',   label: 'Opus weekly' },
  { key: 'seven_day_sonnet', label: 'Sonnet weekly' },
];

function esc(s) {
  return String(s).replace(/[&<>"']/g, c =>
    ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
}

// Labels for the `limits` array entries. Scoped entries carry the model name
// (e.g. "Fable", "Opus") in scope.model.display_name, so new models show up
// without a code change.
function limitLabel(l) {
  if (l.kind === 'session') return 'Session (5h)';
  if (l.kind === 'weekly_all') return 'Weekly (all models)';
  const scopeName = l.scope?.model?.display_name || l.scope?.surface?.display_name;
  if (scopeName) return `${scopeName} weekly`;
  if (l.group === 'weekly') return 'Weekly';
  return l.kind || 'Limit';
}

function renderRow(label, limit) {
  const pct = Math.max(0, Math.min(100, Number(limit.utilization) || 0));
  const resetAt = limit.resets_at ? new Date(limit.resets_at).getTime() : null;
  const cls = pctClass(pct);
  return `
    <div class="row">
      <div class="row-head">
        <span class="label" title="${esc(label)}">${esc(label)}</span>
        <span class="pct ${cls}">${Math.round(pct)}%</span>
        ${resetAt ? `<span class="reset" title="Resets at ${new Date(resetAt).toLocaleString()}">${clockIcon()}<span data-reset="${resetAt}">${fmtUntil(resetAt)}</span></span>` : ''}
      </div>
      <div class="bar"><div class="fill ${cls}" style="width:${pct}%"></div></div>
    </div>`;
}

// One row for a 5-hour and a weekly limit: both percentages in the head and
// two thin bars, 5h on top and 7d below, in the same order as the head.
const PAIR_TAGS = ['5h', '7d'];
function renderPairRow(label, pair) {
  const parts = pair.map((limit, i) => {
    const pct = Math.max(0, Math.min(100, Number(limit.utilization) || 0));
    const resetAt = limit.resets_at ? new Date(limit.resets_at).getTime() : null;
    return { tag: PAIR_TAGS[i], pct, cls: pctClass(pct), resetAt };
  });
  const resets = parts.filter(p => p.resetAt);
  const title = resets.map(p => `${p.tag} resets at ${new Date(p.resetAt).toLocaleString()}`).join('\n');
  return `
    <div class="row pair-row">
      <div class="row-head">
        <span class="label" title="${esc(label)}">${esc(label)}</span>
        ${parts.map(p => `<span class="pair-pct"><span class="win">${p.tag}</span><span class="pct ${p.cls}">${Math.round(p.pct)}%</span></span>`).join('')}
        ${resets.length ? `<span class="reset" title="${esc(title)}">${clockIcon()}${resets.map(p => `<span data-reset="${p.resetAt}">${fmtUntil(p.resetAt)}</span>`).join('<span class="reset-sep">·</span>')}</span>` : ''}
      </div>
      <div class="bars">
        ${parts.map(p => `<div class="bar" title="${p.tag} ${Math.round(p.pct)}%"><div class="fill ${p.cls}" style="width:${p.pct}%"></div></div>`).join('')}
      </div>
    </div>`;
}

function renderLimits(items, name) {
  return layoutLimits(items, name, readFlag(COMBINE_KEY, false))
    .map(item => (item.pair ? renderPairRow(item.label, item.pair) : renderRow(item.label, item)))
    .join('');
}

// Codex and Antigravity fill their rows through this, so a change of the
// combine toggle can redraw them from the same readings.
function fillLimits(element, items, name) {
  element.dataset.limits = JSON.stringify({ items, name });
  element.innerHTML = renderLimits(items, name);
}

function redrawLimits() {
  if (lastPayload) renderWidget(lastPayload);
  document.querySelectorAll('[data-limits]').forEach(element => {
    // Rows cleared after an error stay cleared.
    if (element.childElementCount === 0) return;
    try {
      const { items, name } = JSON.parse(element.dataset.limits);
      element.innerHTML = renderLimits(items, name);
    } catch { /* leave the rows as they are */ }
  });
}

const CLAUDE_WINDOWS = { session: 'session', weekly_all: 'weekly', five_hour: 'session', seven_day: 'weekly' };

function renderWidget(payload) {
  const { data, ts } = payload;
  const widget = $('widget');
  $('claudeAccount').innerHTML = renderAccount(payload.account, 'Claude');
  const items = [];
  if (Array.isArray(data.limits) && data.limits.length > 0) {
    const showFable = readFlag(SHOW_FABLE_KEY, true);
    for (const l of data.limits) {
      if (!l || typeof l.percent !== 'number') continue;
      if (!showFable && isFableLimit(l)) continue;
      items.push({ label: limitLabel(l), utilization: l.percent, resets_at: l.resets_at, window: CLAUDE_WINDOWS[l.kind] });
    }
  } else {
    // Legacy shape: top-level five_hour / seven_day / seven_day_* objects.
    for (const def of LIMIT_DEFS) {
      const v = data[def.key];
      if (v && typeof v.utilization === 'number') items.push({ ...v, label: def.label, window: CLAUDE_WINDOWS[def.key] });
    }
  }
  const rows = items.length ? [renderLimits(items, 'Claude')] : [];
  let extra = '';
  if (data.extra_usage?.is_enabled) {
    const used = Number(data.extra_usage.used_credits) || 0;
    const lim = Number(data.extra_usage.monthly_limit) || 0;
    extra = `<div class="tier"><span class="tier-label">Extra usage</span><strong>$${(used/100).toFixed(2)}</strong><span class="tier-of">of $${(lim/100).toFixed(2)}</span></div>`;
  }
  if (rows.length === 0) {
    widget.innerHTML = `<div class="empty"><div class="empty-title">No limits reported</div><p class="empty-msg">The response didn't contain any quota fields.</p></div>`;
  } else {
    widget.innerHTML = rows.join('') + extra;
  }
  $('updatedText').textContent = fmtUpdated(ts);
  $('updatedBadge').dataset.state = isStale(ts) ? 'stale' : 'fresh';
  $('refreshBtn').disabled = false;
}

function pulseLive() {
  const el = $('updatedBadge');
  el.classList.remove('pulse');
  void el.offsetWidth;
  el.classList.add('pulse');
}

function tickCountdowns() {
  document.querySelectorAll('[data-reset]').forEach(el => {
    const t = Number(el.dataset.reset);
    if (Number.isFinite(t)) el.textContent = fmtUntil(t);
  });
  // Don't clobber an 'Error' / 'Not signed in' badge with 'Updated Xm ago'.
  if (lastPayload && statusState !== 'error' && statusState !== 'logged_out') {
    $('updatedText').textContent = fmtUpdated(lastPayload.ts);
    $('updatedBadge').dataset.state = isStale(lastPayload.ts) ? 'stale' : 'fresh';
  }
}

function applyStatus(status) {
  if (!status) return;
  statusState = status.state;
  if (status.state === 'logged_out' || status.state === 'error') {
    $('claudeAccount').replaceChildren();
  }
  if (status.state === 'logged_out') {
    if (!lastPayload) {
      $('emptyState')?.classList.remove('hidden');
      const t = $('emptyState')?.querySelector('.empty-title');
      const m = $('emptyMsg');
      if (t) t.textContent = 'Sign in needed';
      if (m) m.textContent = status.message || 'Sign in to claude.ai to start tracking usage.';
      $('loginBtn').classList.remove('hidden');
    } else {
      // The empty-state sign-in button is gone once data has rendered
      // (renderWidget replaces #widget's content) — offer this one instead.
      $('signinBar').classList.remove('hidden');
    }
    $('updatedBadge').dataset.state = '';
    $('updatedText').textContent = 'Not signed in';
    // Let the user retry by hand once they've signed in.
    $('refreshBtn').disabled = false;
  } else if (status.state === 'error') {
    $('updatedBadge').dataset.state = 'error';
    $('updatedText').textContent = 'Error';
    if (!lastPayload) {
      const m = $('emptyMsg');
      if (m) m.textContent = status.message || 'Something went wrong.';
    }
    // An error state must not lock the user out of manual retries.
    $('refreshBtn').disabled = false;
  }
  if (status.state === 'logged_out' || status.state === 'error') {
    // A refresh can resolve to a status-only answer (no usage-update) —
    // stop the spinner now instead of letting it run out the 8s fallback.
    endRefreshSpin();
  }
}

// ---------- settings panel ----------
function showSettingsStatus(message, kind = 'info') {
  const el = $('settingsStatus');
  el.textContent = message;
  el.classList.remove('hidden', 'error', 'success');
  if (kind === 'error') el.classList.add('error');
  else if (kind === 'success') el.classList.add('success');
}

function hideSettingsStatus() {
  $('settingsStatus').classList.add('hidden');
}

async function syncAutostartToggle() {
  try {
    const enabled = await core.invoke('is_autostart_enabled');
    $('autostartToggle').checked = !!enabled;
  } catch (e) {
    console.warn('autostart query failed', e);
  }
}

// Non-modal top banner instead of a dialog: shows the version, installs on
// click, and can be dismissed with ✕ (the next check will offer it again).
function showUpdateBanner(update) {
  $('updateMsg').textContent = `v${update.version} available`;
  if (update.body) $('updateMsg').title = update.body;
  $('updateBanner').classList.remove('hidden');
  $('updateInstall').onclick = async () => {
    const b = $('updateInstall');
    b.disabled = true;
    b.textContent = 'Installing…';
    try {
      await update.downloadAndInstall();
      await processApi.relaunch();
    } catch (e) {
      console.warn('update install failed', e);
      $('updateMsg').textContent = 'Update failed — try again later';
      b.disabled = false;
      b.textContent = 'Install & restart';
    }
  };
}

async function checkForUpdates(userInitiated = false) {
  if (!updaterApi) {
    if (userInitiated) showSettingsStatus('Updater plugin unavailable.', 'error');
    return;
  }
  try {
    if (userInitiated) showSettingsStatus('Checking for updates…', 'info');
    const update = await updaterApi.check();
    if (!update) {
      if (userInitiated) showSettingsStatus('You are on the latest version.', 'success');
      return;
    }
    if (userInitiated) hideSettingsStatus();
    showUpdateBanner(update);
  } catch (e) {
    console.warn('update check failed', e);
    if (userInitiated) showSettingsStatus(`Update failed: ${e?.message || e}`, 'error');
  }
}

function endRefreshSpin() {
  inFlightRefresh = false;
  $('refreshBtn').classList.remove('spinning');
  if (refreshTimeoutId) { clearTimeout(refreshTimeoutId); refreshTimeoutId = null; }
}

// ---------- event wiring ----------
event.listen('usage-update', (e) => {
  lastPayload = e.payload;
  statusState = null;
  renderWidget(lastPayload);
  $('signinBar').classList.add('hidden');
  pulseLive();
  endRefreshSpin();
});

event.listen('status', (e) => {
  applyStatus(e.payload);
});

$('refreshBtn').addEventListener('click', async () => {
  if (inFlightRefresh) return;
  inFlightRefresh = true;
  $('refreshBtn').classList.add('spinning');
  refreshTimeoutId = setTimeout(() => {
    inFlightRefresh = false;
    $('refreshBtn').classList.remove('spinning');
  }, 8000);
  try { await core.invoke('manual_refresh'); } catch (e) { console.warn(e); }
});

$('loginBtn').addEventListener('click', async () => {
  try { await core.invoke('open_login'); } catch (e) { console.warn(e); }
});

$('signinBarBtn').addEventListener('click', async () => {
  try { await core.invoke('open_login'); } catch (e) { console.warn(e); }
});

$('historyBtn').addEventListener('click', async () => {
  try { await core.invoke('open_usage_history'); }
  catch (error) {
    console.warn('history window', error);
    $('hint').textContent = 'Could not open usage history';
    setTimeout(showRefreshInterval, 5000);
  }
});

// ---------- refresh interval ----------
// The backend loop refreshes Claude, Codex and Antigravity on this interval.
const REFRESH_KEY = 'refresh-interval-secs';
const REFRESH_CHOICES = [60, 120, 300];

function savedRefreshInterval() {
  try {
    const seconds = Number(localStorage.getItem(REFRESH_KEY));
    return REFRESH_CHOICES.includes(seconds) ? seconds : REFRESH_CHOICES[0];
  } catch {
    return REFRESH_CHOICES[0];
  }
}

function showRefreshInterval() {
  const seconds = Number($('refreshInterval').value);
  $('hint').textContent = `Auto-refresh every ${seconds === 60 ? 'minute' : `${seconds / 60} minutes`}`;
}

async function applyRefreshInterval(seconds) {
  $('refreshInterval').value = String(seconds);
  showRefreshInterval();
  try { await core.invoke('set_refresh_interval', { seconds }); }
  catch (error) { console.warn('refresh interval', error); }
}

$('refreshInterval').addEventListener('change', () => {
  const seconds = Number($('refreshInterval').value);
  try { localStorage.setItem(REFRESH_KEY, String(seconds)); } catch { /* keep it for this run */ }
  void applyRefreshInterval(seconds);
});

// Settings toggle visibility

$('settingsBtn').addEventListener('click', () => {
  const panel = $('settingsPanel');
  panel.classList.toggle('hidden');
  if (!panel.classList.contains('hidden')) {
    syncAutostartToggle();
    panel.scrollIntoView({ block: 'start' });
  }
});

$('autostartToggle').addEventListener('change', async (e) => {
  try {
    const newState = await core.invoke('toggle_autostart_cmd');
    $('autostartToggle').checked = !!newState;
    showSettingsStatus(
      newState ? 'Will start with Windows.' : 'Disabled startup with Windows.',
      'success'
    );
    setTimeout(hideSettingsStatus, 2500);
  } catch (err) {
    showSettingsStatus(`Failed: ${err?.message || err}`, 'error');
    // Revert toggle
    e.target.checked = !e.target.checked;
  }
});

$('signOutBtn').addEventListener('click', async () => {
  try {
    const ok = await dialogApi.confirm(
      'This will sign out of claude.ai and clear the session in this app. ' +
        'Usage tracking will pause until you sign in again.',
      { title: 'Sign out?', kind: 'warning' }
    );
    if (!ok) return;
    await core.invoke('sign_out_cmd');
    showSettingsStatus('Signed out. Use the claude.ai window to sign in again.', 'info');
  } catch (e) {
    showSettingsStatus(`Sign out failed: ${e?.message || e}`, 'error');
  }
});

$('checkUpdateBtn').addEventListener('click', () => checkForUpdates(true));

$('kofiBtn').addEventListener('click', async () => {
  try { await core.invoke('open_kofi'); } catch (e) { console.warn(e); }
});

$('updateDismiss').addEventListener('click', () => {
  $('updateBanner').classList.add('hidden');
});

// ---------- Scrollbar visibility ----------
// Keep the native scrollbar visible briefly for keyboard and programmatic scrolls.
{
  const scroller = document.querySelector('.usage-content');
  let hideTimer;
  scroller.addEventListener('scroll', () => {
    scroller.classList.add('is-scrolling');
    clearTimeout(hideTimer);
    hideTimer = setTimeout(() => scroller.classList.remove('is-scrolling'), 1000);
  }, { passive: true });
}

// ---------- init ----------
setInterval(tickCountdowns, 30_000);
// The backend reports a missing sign-in only after its third failed poll. On a
// first start that takes minutes, so the button appears without waiting for it.
// It is gone once data has rendered.
setTimeout(() => $('loginBtn')?.classList.remove('hidden'), 10_000);
initCodex({ fillLimits });
initAntigravity({ fillLimits });
initLocalApi();

// Display-only toggles: Fable weekly row and combined 5h + weekly rows.
for (const [id, key, fallback] of [['fableToggle', SHOW_FABLE_KEY, true], ['combineToggle', COMBINE_KEY, false]]) {
  const toggle = $(id);
  toggle.checked = readFlag(key, fallback);
  toggle.addEventListener('change', () => {
    writeFlag(key, toggle.checked);
    redrawLimits();
  });
}

// Initial autostart state sync (without showing the panel)
syncAutostartToggle();
void applyRefreshInterval(savedRefreshInterval());

// Fill the settings-panel version label from the actual app version, so it
// never goes stale on a version bump (one fewer place to keep in sync).
(async () => {
  try {
    const appApi = window.__TAURI__.app;
    if (appApi?.getVersion) {
      const v = await appApi.getVersion();
      const el = $('versionLabel');
      if (el) el.textContent = `v${v}`;
    }
  } catch (e) { console.warn('version label failed', e); }
})();

// Silent update check on startup (delay 5s so the user sees their data first)
setTimeout(() => checkForUpdates(false), 5000);
// The widget tends to stay open for days — re-check daily so updates land
// without a restart.
setInterval(() => checkForUpdates(false), 24 * 60 * 60 * 1000);

// ---- Window controls (frameless custom titlebar) -----------------------
{
  const appWindow = window.__TAURI__.window.getCurrentWindow();
  // close = close-to-tray: Rust 쪽 CloseRequested 핸들러가 hide 로 바꿔준다.
  document.getElementById('winMinBtn')?.addEventListener('click', () => appWindow.minimize());
  document.getElementById('winCloseBtn')?.addEventListener('click', () => appWindow.close());

  // Always-on-top pin — remembered across launches in localStorage, like the
  // Codex toggle. The UI and the saved value only change once the window
  // call succeeded, so the button never claims a state the window isn't in.
  // The accessible name stays fixed; aria-pressed carries the state.
  const PIN_KEY = 'always-on-top';
  const pinBtn = document.getElementById('winPinBtn');
  let pinBusy = false; // drop clicks that land while the window call is in flight
  async function applyPin(on) {
    if (pinBusy) return;
    pinBusy = true;
    try {
      await appWindow.setAlwaysOnTop(on);
    } catch (e) {
      console.warn('setAlwaysOnTop failed', e);
      return;
    } finally {
      pinBusy = false;
    }
    pinBtn.classList.toggle('on', on);
    pinBtn.setAttribute('aria-pressed', String(on));
    pinBtn.title = on ? 'Unpin from top' : 'Keep on top';
    try { localStorage.setItem(PIN_KEY, String(on)); } catch (e) { /* ignore */ }
  }
  pinBtn?.addEventListener('click', () => applyPin(!pinBtn.classList.contains('on')));
  let pinned = false;
  try { pinned = localStorage.getItem(PIN_KEY) === 'true'; } catch (e) { /* ignore */ }
  if (pinned && pinBtn) applyPin(true);
}
