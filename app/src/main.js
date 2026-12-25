// Tauri 2 frontend entry — listens for usage/status events from Rust
// and renders the widget. Uses globals exposed by `withGlobalTauri: true`.

import { initAntigravity } from './antigravity.js';
import { initCodex } from './codex.js';
import { initLocalApi } from './local-api.js';
import { renderAccount } from './account.js';
import { isFable, redrawLimits, renderLimits, tickCountdowns } from './rows.js';
import { COMBINE_KEY, PIN_KEY, REFRESH_KEY, SHOW_FABLE_KEY, readFlag, readSetting, writeSetting } from './settings.js';

const { event, core } = window.__TAURI__;
// Plugin imports (loaded dynamically; available because withGlobalTauri exposes them)
const updaterApi = window.__TAURI__.updater;
const dialogApi = window.__TAURI__.dialog;
const processApi = window.__TAURI__.process;

const $ = (id) => document.getElementById(id);

let lastPayload = null;
let failed = false; // the last read of claude.ai
let inFlightRefresh = false;
let refreshTimeoutId = null;

// ---------- Claude rows and the badge ----------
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

function renderWidget({ windows, extra_usage: extraUsage }) {
  const showFable = readFlag(SHOW_FABLE_KEY, true);
  const rows = renderLimits(windows.filter(row => showFable || !isFable(row)), 'Claude');
  let extra = '';
  if (extraUsage?.enabled) {
    const { used_usd: used, monthly_limit_usd: limit } = extraUsage;
    extra = `<div class="tier"><span class="tier-label">Extra usage</span><strong>$${used.toFixed(2)}</strong>${limit == null ? '' : `<span class="tier-of">of $${limit.toFixed(2)}</span>`}</div>`;
  }
  $('widget').innerHTML = rows ? rows + extra
    : `<div class="empty"><div class="empty-title">No limits reported</div><p class="empty-msg">The response didn't contain any quota fields.</p></div>`;
}

// `detail` is the tooltip: a narrow window has no room for "Updated …" and
// never for the reason of a problem.
function setBadge(state, text, detail = text) {
  $('updatedBadge').dataset.state = state;
  $('updatedBadge').title = detail;
  $('updatedText').textContent = text;
}

// 'Error' and 'Not signed in' stay until the next good reading.
function showUpdated() {
  if (!lastPayload || failed) return;
  setBadge(isStale(lastPayload.ts) ? 'stale' : 'fresh', fmtUpdated(lastPayload.ts));
}

function pulseLive() {
  const el = $('updatedBadge');
  el.classList.remove('pulse');
  void el.offsetWidth;
  el.classList.add('pulse');
}

// For role="status" elements: the same text written again is read out again.
function announce(id, text) {
  if ($(id).textContent !== text) $(id).textContent = text;
}

// The backend reports failures only; a good reading arrives as 'usage-update'.
function showFailure({ state, message }) {
  const signedOut = state === 'logged_out';
  failed = true;
  $('claudeAccount').replaceChildren();
  if (signedOut) setBadge('signed-out', 'Not signed in', message);
  else setBadge('error', 'Error', message);
  if (!lastPayload) {
    announce('emptyMsg', message);
    if (signedOut) {
      $('emptyState').querySelector('.empty-title').textContent = 'Sign in needed';
      $('loginBtn').classList.remove('hidden');
    }
  } else {
    announce('claudeProblem', message);
    // The first rows replaced the button above, so this bar offers one.
    if (signedOut) $('signinBar').classList.remove('hidden');
  }
  endRefreshSpin();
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
  failed = false;
  renderWidget(lastPayload);
  $('claudeAccount').innerHTML = renderAccount(lastPayload.account, 'Claude');
  showUpdated();
  announce('claudeProblem', '');
  $('signinBar').classList.add('hidden');
  pulseLive();
  endRefreshSpin();
});

event.listen('status', (e) => showFailure(e.payload));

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
const REFRESH_CHOICES = [60, 120, 300];

function savedRefreshInterval() {
  const seconds = Number(readSetting(REFRESH_KEY));
  return REFRESH_CHOICES.includes(seconds) ? seconds : REFRESH_CHOICES[0];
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
  writeSetting(REFRESH_KEY, seconds);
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
setInterval(() => { tickCountdowns(); showUpdated(); }, 30_000);
// The backend reports a missing sign-in only after its third failed poll. On a
// first start that takes minutes, so the button appears without waiting for it.
// It is gone once data has rendered.
setTimeout(() => $('loginBtn')?.classList.remove('hidden'), 10_000);
initCodex();
initAntigravity();
initLocalApi();

// Display-only toggles: Fable weekly row and combined 5h + weekly rows.
for (const [id, key, fallback] of [['fableToggle', SHOW_FABLE_KEY, true], ['combineToggle', COMBINE_KEY, false]]) {
  const toggle = $(id);
  toggle.checked = readFlag(key, fallback);
  toggle.addEventListener('change', () => {
    writeSetting(key, toggle.checked);
    if (lastPayload) renderWidget(lastPayload);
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

  // Always-on-top pin, remembered across launches. The UI and the saved value
  // only change once the window call succeeded, so the button never claims a
  // state the window isn't in. The accessible name stays fixed; aria-pressed
  // carries the state.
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
    writeSetting(PIN_KEY, on);
  }
  pinBtn?.addEventListener('click', () => applyPin(!pinBtn.classList.contains('on')));
  if (readFlag(PIN_KEY)) applyPin(true);
}
