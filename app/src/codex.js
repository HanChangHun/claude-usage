import { renderAccount } from './account.js';

// Codex reports up to two windows per bucket: a 5-hour session window (Plus
// and similar plans) and the 7-day weekly window. A row is shown only for a
// window the account actually reports, so plans without a session limit keep
// the single weekly row.
const WINDOWS = [
  { minutes: 300, label: 'session (5h)', window: 'session' },
  { minutes: 10080, label: 'weekly', window: 'weekly' },
];

// The widget tracks at most two ChatGPT logins, each read from a Codex home
// folder (CODEX_HOME). Personal is always shown; an empty home means the
// default Codex login. Team is optional and stays off while its home is empty.
// Usage history keeps each account apart; the local API follows Personal.
// Codex settings are kept in codex-accounts.json in the app's settings folder,
// so they can also be written by hand or by a script:
//   { "enabled": true,
//     "personal": { "label": "Codex", "home": "" },
//     "team": { "label": "Codex Team", "home": "~\\.codex-team" } }
export const SLOTS = [
  { key: 'personal', defaultLabel: 'Codex' },
  { key: 'team', defaultLabel: 'Codex Team' },
];
// A list saved by v0.6.1 in browser storage moves to the file on first launch.
const LEGACY_ACCOUNTS_KEY = 'codex-usage-accounts';

export function codexLimits(usage, name = 'Codex') {
  const bucket = usage.rateLimitsByLimitId == null
    ? usage.rateLimits
    : usage.rateLimitsByLimitId.codex;
  if (!bucket || (bucket.limitId && bucket.limitId !== 'codex')) return [];
  const windows = [bucket.primary, bucket.secondary]
    .filter(window => Number.isFinite(window?.usedPercent));
  return WINDOWS.flatMap(({ minutes, label, window: kind }) => {
    const window = windows.find(window => window.windowDurationMins === minutes);
    return window ? [{
      label: `${name} ${label}`,
      window: kind,
      utilization: Math.max(0, Math.min(100, window.usedPercent)),
      resets_at: window.resetsAt == null ? null : new Date(window.resetsAt * 1000).toISOString(),
    }] : [];
  });
}

const trimmed = value => (typeof value === 'string' ? value.trim() : '');

function cleanSlot(value, defaultLabel) {
  const slot = value && typeof value === 'object' && !Array.isArray(value) ? value : {};
  return { label: trimmed(slot.label) || defaultLabel, home: trimmed(slot.home) };
}

// Fills both slots from `source`, keeping the defaults for a missing one.
function slotsFrom(source = {}) {
  return Object.fromEntries(SLOTS.map(({ key, defaultLabel }) => [key, cleanSlot(source[key], defaultLabel)]));
}

// v0.6.1 and v0.6.2 kept a list of extra accounts next to the default login.
// An account named "personal" fills the Personal slot; the first other one
// fills Team. Further accounts are dropped.
function legacySlots(list) {
  const accounts = (Array.isArray(list) ? list : [])
    .filter(account => trimmed(account?.home))
    .map(account => ({ label: trimmed(account.name), home: trimmed(account.home) }));
  const personal = accounts.find(account => /personal/i.test(account.label));
  const team = accounts.find(account => account !== personal);
  return { personal, team };
}

function legacyStoredSlots() {
  try {
    return legacySlots(JSON.parse(localStorage.getItem(LEGACY_ACCOUNTS_KEY) || '[]'));
  } catch {
    return {};
  }
}

// Throws when the text is not a JSON object. A missing "enabled" leaves the
// toggle as it is; a missing slot keeps its defaults (Team off).
export function parseCodexConfig(text) {
  const config = JSON.parse(text.replace(/^﻿/, ''));
  if (!config || typeof config !== 'object' || Array.isArray(config)) {
    throw new Error('codex-accounts.json must hold a JSON object.');
  }
  const current = 'personal' in config || 'team' in config;
  return {
    enabled: typeof config.enabled === 'boolean' ? config.enabled : undefined,
    ...slotsFrom(current ? config : legacySlots(config.accounts)),
  };
}

// The accounts the widget queries, in display order. Personal is the primary
// account; Team appears only when it has a home folder.
export function codexAccounts(slots) {
  return SLOTS
    .filter(({ key }) => key === 'personal' || slots[key]?.home)
    .map(({ key }) => ({ key, name: slots[key].label, home: slots[key].home, primary: key === 'personal' }));
}

export async function initCodex({ fillLimits }) {
  const get = id => document.getElementById(id);
  const invoke = (command, args) => window.__TAURI__.core.invoke(command, args);
  const toggle = get('codexToggle');
  const section = get('codexSection');
  const accountLines = get('codexAccount');
  const folders = get('codexFolders');
  const configNote = get('codexConfigNote');
  let enabled = localStorage.getItem('codex-usage-enabled') === 'true';
  let slots = slotsFrom();
  let views = [];
  let generation = 0;
  let configPath = '';
  let configText = null; // last text read from or written to the file
  // Tell the local API whether Codex is tracked ("disabled" vs. "pending").
  const track = on => invoke('set_provider_tracking', { provider: 'codex', enabled: on })
    .catch(error => console.warn('codex tracking', error));

  function setEnabled(on) {
    enabled = on;
    toggle.checked = on;
    localStorage.setItem('codex-usage-enabled', String(on));
    void track(on);
  }

  function showConfigNote(error = '') {
    configNote.dataset.state = error ? 'error' : '';
    configNote.textContent = error
      || (configPath ? `Saved in ${configPath}. Edits there apply on the next refresh.` : '');
  }

  async function save() {
    const text = `${JSON.stringify({ enabled, ...slots }, null, 2)}\n`;
    try {
      await invoke('write_codex_config', { text });
      configText = text;
      showConfigNote();
      return true;
    } catch (error) {
      showConfigNote(typeof error === 'string' ? error : 'Could not save codex-accounts.json.');
      return false;
    }
  }

  // Applies hand edits to codex-accounts.json. Returns true when the toggle
  // or an account changed.
  async function loadConfig() {
    let file;
    try {
      file = await invoke('read_codex_config');
    } catch (error) {
      showConfigNote(typeof error === 'string' ? error : 'Could not read codex-accounts.json.');
      return false;
    }
    configPath = file.path;
    const before = JSON.stringify({ enabled, slots });
    if (file.text == null) {
      // No file yet (or it was deleted): start from the v0.6.1 list, if any.
      slots = slotsFrom(legacyStoredSlots());
      if (await save()) {
        try { localStorage.removeItem(LEGACY_ACCOUNTS_KEY); } catch { /* ignore */ }
      }
    } else if (file.text !== configText) {
      configText = file.text;
      let config;
      try {
        config = parseCodexConfig(file.text);
      } catch {
        showConfigNote(`${file.path} is not valid JSON. Keeping the current Codex settings.`);
        return false;
      }
      showConfigNote();
      const { enabled: savedEnabled, ...savedSlots } = config;
      if (savedEnabled !== undefined && savedEnabled !== enabled) setEnabled(savedEnabled);
      slots = savedSlots;
    }
    return JSON.stringify({ enabled, slots }) !== before;
  }

  const slotInputs = key => {
    const group = folders.querySelector(`.codex-slot[data-slot="${key}"]`);
    return {
      label: group.querySelector('[data-field="label"]'),
      home: group.querySelector('[data-field="home"]'),
      browse: group.querySelector('[data-action="browse"]'),
    };
  };

  // Shows the saved values in Settings, leaving the field being edited alone.
  function fillInputs() {
    for (const { key } of SLOTS) {
      const inputs = slotInputs(key);
      for (const field of ['label', 'home']) {
        if (document.activeElement !== inputs[field]) inputs[field].value = slots[key][field];
      }
    }
  }

  // Rebuilds the widget rows and the Settings account lines for the current
  // accounts. Results of queries started before the rebuild are dropped
  // through the generation check.
  function build() {
    generation += 1;
    section.replaceChildren();
    accountLines.replaceChildren();
    views = codexAccounts(slots).map(account => {
      const rows = document.createElement('div');
      rows.className = 'codex-rows';
      const status = document.createElement('p');
      status.className = 'codex-status hidden';
      status.setAttribute('role', 'status');
      status.setAttribute('aria-live', 'polite');
      const block = document.createElement('div');
      block.className = 'codex-account';
      block.append(rows, status);
      section.append(block);
      const line = document.createElement('div');
      accountLines.append(line);
      return { account, rows, status, line, inFlight: false };
    });
    fillInputs();
    section.classList.toggle('hidden', !enabled);
    folders.classList.toggle('hidden', !enabled);
  }

  async function refreshOne(view, requestGeneration) {
    if (view.inFlight) return;
    view.inFlight = true;
    const { account, rows, status, line } = view;
    const prefix = views.length > 1 ? `${account.name}: ` : '';
    status.textContent = `Connecting to ${account.name}…`;
    status.classList.toggle('hidden', rows.childElementCount > 0);
    status.dataset.state = '';
    try {
      const usage = await invoke('read_codex_usage', { home: account.home || null, primary: account.primary });
      if (!enabled || requestGeneration !== generation) return;
      line.innerHTML = renderAccount(usage.account, account.name);
      const limits = codexLimits(usage, account.name);
      fillLimits(rows, limits, account.name);
      status.classList.toggle('hidden', limits.length > 0);
      status.textContent = `${prefix}No Codex limits reported. Check this ChatGPT login in Codex CLI, then use the top refresh button.`;
    } catch (error) {
      if (!enabled || requestGeneration !== generation) return;
      line.replaceChildren();
      rows.replaceChildren();
      status.classList.remove('hidden');
      status.dataset.state = 'error';
      status.textContent = prefix + (typeof error === 'string' ? error : 'Could not refresh Codex. Please retry.');
    } finally {
      view.inFlight = false;
    }
  }

  function refresh() {
    if (!enabled) return;
    const requestGeneration = generation;
    for (const view of views) void refreshOne(view, requestGeneration);
  }

  // Every refresh first picks up edits made to codex-accounts.json.
  async function sync() {
    if (await loadConfig()) build();
    refresh();
  }

  // Saves one slot field typed or picked in Settings.
  function commit(key, field, value) {
    const { defaultLabel } = SLOTS.find(slot => slot.key === key);
    const next = cleanSlot({ ...slots[key], [field]: value }, defaultLabel);
    // Unchanged after trimming: just show the saved value again.
    if (JSON.stringify(next) === JSON.stringify(slots[key])) {
      fillInputs();
      return;
    }
    slots = { ...slots, [key]: next };
    void save();
    build();
    refresh();
  }

  await loadConfig();
  toggle.checked = enabled;
  build();
  toggle.addEventListener('change', () => {
    setEnabled(toggle.checked);
    void save();
    build();
    refresh();
  });

  for (const { key } of SLOTS) {
    const inputs = slotInputs(key);
    for (const field of ['label', 'home']) {
      const input = inputs[field];
      input.addEventListener('change', () => commit(key, field, input.value));
      input.addEventListener('keydown', event => {
        if (event.key === 'Enter') input.blur();
      });
    }
    inputs.browse.addEventListener('click', async () => {
      try {
        const folder = await window.__TAURI__.dialog.open({ directory: true, title: 'Choose a Codex home folder' });
        if (typeof folder === 'string') commit(key, 'home', folder);
      } catch (error) {
        console.warn('folder picker failed', error);
      }
    });
  }

  get('settingsBtn').addEventListener('click', () => {
    const panel = get('settingsPanel');
    if (!panel.classList.contains('hidden')) panel.scrollIntoView({ block: 'nearest' });
  });
  await track(enabled);
  await window.__TAURI__.event.listen('codex-refresh', () => void sync());
  refresh();
}
