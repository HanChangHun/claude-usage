import { renderAccount } from './account.js';

// Codex reports up to two windows per bucket: a 5-hour session window (Plus
// and similar plans) and the 7-day weekly window. A row is shown only for a
// window the account actually reports, so plans without a session limit keep
// the single weekly row.
const WINDOWS = [
  { minutes: 300, label: 'session (5h)', window: 'session' },
  { minutes: 10080, label: 'weekly', window: 'weekly' },
];

// The widget tracks one ChatGPT login per Codex home folder (CODEX_HOME).
// Personal is always shown; an empty home means the default Codex login. Any
// number of other accounts follow in their listed order, each off while its
// home is empty. Usage history keeps every account apart under its `id`; the
// local API exposes each stable ID and keeps Personal as providers.codex. Codex settings are kept in codex-accounts.json in
// the app's settings folder, so they can also be written by hand or by a
// script (an entry without an id gets one from its folder):
//   { "enabled": true,
//     "personal": { "label": "Codex", "home": "" },
//     "others": [
//       { "id": "team", "label": "Codex Team", "home": "~\\.codex-team" },
//       { "label": "Codex Team 2", "home": "~\\.codex-team2" } ] }
const PERSONAL_LABEL = 'Codex';
const ID = /^[a-z0-9]{1,16}$/;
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
const isObject = value => value != null && typeof value === 'object' && !Array.isArray(value);
export const otherLabel = index => `Codex ${index + 2}`;

function cleanSlot(value, defaultLabel) {
  const slot = isObject(value) ? value : {};
  return { label: trimmed(slot.label) || defaultLabel, home: trimmed(slot.home) };
}

// The same folder always gets the same id, so its history stays together.
function folderId(home) {
  let hash = 0x811c9dc5;
  for (const char of home.toLowerCase()) hash = Math.imul(hash ^ char.codePointAt(0), 0x01000193) >>> 0;
  return `f${hash.toString(36)}`;
}

// A new account's id; it is never derived from another account's.
export const newAccountId = (others = []) => {
  let id = Date.now().toString(36);
  while (others.some(other => other.id === id)) id = (parseInt(id, 36) + 1).toString(36);
  return id;
};

// Keeps entries in order and gives each a unique id (it names the account's
// usage history). An entry with an empty home is kept but stays off.
function cleanOthers(list) {
  const used = new Set(['personal']);
  return (Array.isArray(list) ? list : []).filter(isObject).map((entry, index) => {
    const slot = cleanSlot(entry, otherLabel(index));
    const base = typeof entry.id === 'string' && ID.test(entry.id) ? entry.id : folderId(slot.home);
    let id = base;
    for (let n = 2; used.has(id); n += 1) id = `${base.slice(0, 12)}${n}`;
    used.add(id);
    return { id, ...slot };
  });
}

// v0.6.1 and v0.6.2 kept a list of extra accounts next to the default login.
// An account named "personal" fills Personal; the others follow in order, and
// the first of them keeps the history of the former Team slot.
function legacyAccounts(list) {
  const accounts = (Array.isArray(list) ? list : [])
    .filter(account => trimmed(account?.home))
    .map(account => ({ label: trimmed(account.name), home: trimmed(account.home) }));
  const personal = accounts.find(account => /personal/i.test(account.label));
  const others = accounts.filter(account => account !== personal)
    .map((account, index) => (index === 0 ? { id: 'team', ...account } : account));
  return { personal, others };
}

function legacyStoredAccounts() {
  try {
    return legacyAccounts(JSON.parse(localStorage.getItem(LEGACY_ACCOUNTS_KEY) || '[]'));
  } catch {
    return {};
  }
}

// Turns `{ personal, others }` (or the v0.7 to v0.11 `{ personal, team }`)
// into clean settings. The former Team slot becomes the first other account
// with the id "team", so its history continues.
function accountsFrom(source = {}) {
  let others = source.others;
  if (!Array.isArray(others)) {
    others = isObject(source.team) && trimmed(source.team.home) ? [{ id: 'team', ...source.team }] : [];
  }
  return { personal: cleanSlot(source.personal, PERSONAL_LABEL), others: cleanOthers(others) };
}

// Throws when the text is not a JSON object. A missing "enabled" leaves the
// toggle as it is; missing accounts keep the defaults (Personal only).
export function parseCodexConfig(text) {
  const config = JSON.parse(text.replace(/^﻿/, ''));
  if (!isObject(config)) {
    throw new Error('codex-accounts.json must hold a JSON object.');
  }
  const current = 'personal' in config || 'team' in config || 'others' in config;
  return {
    enabled: typeof config.enabled === 'boolean' ? config.enabled : undefined,
    ...accountsFrom(current ? config : legacyAccounts(config.accounts)),
  };
}

// The accounts the widget queries, in display order. Personal is the primary
// account; another account appears only when it has a home folder. `key` names
// its usage history.
export function codexAccounts({ personal, others }) {
  return [
    { key: 'personal', name: personal.label, home: personal.home, primary: true },
    ...others.filter(other => other.home)
      .map(other => ({ key: other.id, name: other.label, home: other.home, primary: false })),
  ];
}

// The usage history provider for one account.
export const historyProvider = key => (key === 'personal' ? 'codex' : `codex_${key}`);

export async function initCodex({ fillLimits }) {
  const get = id => document.getElementById(id);
  const invoke = (command, args) => window.__TAURI__.core.invoke(command, args);
  const toggle = get('codexToggle');
  const section = get('codexSection');
  const accountLines = get('codexAccount');
  const folders = get('codexFolders');
  const othersList = get('codexOthers');
  const configNote = get('codexConfigNote');
  let enabled = localStorage.getItem('codex-usage-enabled') === 'true';
  let accounts = accountsFrom();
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
    const text = `${JSON.stringify({ enabled, ...accounts }, null, 2)}\n`;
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
    const before = JSON.stringify({ enabled, accounts });
    if (file.text == null) {
      // No file yet (or it was deleted): start from the v0.6.1 list, if any.
      accounts = accountsFrom(legacyStoredAccounts());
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
      const { enabled: savedEnabled, ...saved } = config;
      if (savedEnabled !== undefined && savedEnabled !== enabled) setEnabled(savedEnabled);
      accounts = saved;
      // Persist the existing legacy migration before backend account binding.
      const source = JSON.parse(file.text.replace(/^\uFEFF/, ''));
      if ('accounts' in source && !('personal' in source || 'team' in source || 'others' in source)) await save();
    }
    return JSON.stringify({ enabled, accounts }) !== before;
  }

  const slotGroup = key => folders.querySelector(`.codex-slot[data-slot="${key}"]`);
  const slotOf = key => (key === 'personal' ? accounts.personal : accounts.others.find(other => other.id === key));

  // One group of fields for another account. Its listeners look the account
  // up by id, so they keep working when the list changes around it.
  function otherGroup(id) {
    const group = document.createElement('div');
    group.className = 'codex-slot';
    group.dataset.slot = id;
    group.setAttribute('role', 'group');
    group.innerHTML = `
      <div class="codex-slot-head">
        <span class="codex-slot-title"></span>
        <button class="settings-btn codex-remove" data-action="remove" type="button">Remove</button>
      </div>
      <input class="codex-input codex-label-input" data-field="label" type="text" spellcheck="false" autocomplete="off" maxlength="24">
      <input class="codex-input" data-field="home" type="text" spellcheck="false" autocomplete="off" placeholder="Off. Folder, e.g. ~\\.codex-team">
      <button class="settings-btn" data-action="browse" type="button">Browse…</button>`;
    bindGroup(group, id);
    group.querySelector('[data-action="remove"]').addEventListener('click', () => {
      accounts = { ...accounts, others: accounts.others.filter(other => other.id !== id) };
      void save();
      build();
      refresh();
      get('codexAdd').focus();
    });
    return group;
  }

  // Matches the Settings groups to the account list, keeping the groups of
  // accounts that are still there (and the field being edited) in place.
  function renderOthers() {
    const groups = accounts.others.map((other, index) => {
      const group = othersList.querySelector(`.codex-slot[data-slot="${other.id}"]`) || otherGroup(other.id);
      const title = `Account ${index + 2}`;
      group.setAttribute('aria-label', `${title} for Codex`);
      group.querySelector('.codex-slot-title').textContent = title;
      const label = group.querySelector('[data-field="label"]');
      label.placeholder = otherLabel(index);
      label.setAttribute('aria-label', `${title} row label`);
      group.querySelector('[data-field="home"]').setAttribute('aria-label', `${title} Codex home folder`);
      group.querySelector('[data-action="remove"]').setAttribute('aria-label', `Remove ${title.toLowerCase()}`);
      return group;
    });
    // Move only what changed, so a focused field or a pressed button stays put.
    groups.forEach((group, index) => {
      if (othersList.children[index] !== group) othersList.insertBefore(group, othersList.children[index] || null);
    });
    while (othersList.children.length > groups.length) othersList.lastElementChild.remove();
  }

  // Shows the saved values in Settings, leaving the field being edited alone.
  function fillInputs() {
    renderOthers();
    for (const key of ['personal', ...accounts.others.map(other => other.id)]) {
      const group = slotGroup(key);
      const slot = slotOf(key);
      for (const field of ['label', 'home']) {
        const input = group.querySelector(`[data-field="${field}"]`);
        if (document.activeElement !== input) input.value = slot[field];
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
    views = codexAccounts(accounts).map(account => {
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
      const usage = await invoke('read_codex_usage', {
        home: account.home || null, primary: account.primary, id: account.primary ? null : account.key,
      });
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

  // Saves one field typed or picked in Settings.
  function commit(key, field, value) {
    const current = slotOf(key);
    if (!current) return;
    const index = accounts.others.indexOf(current);
    const next = cleanSlot({ ...current, [field]: value }, key === 'personal' ? PERSONAL_LABEL : otherLabel(index));
    // Unchanged after trimming: just show the saved value again.
    if (next.label === current.label && next.home === current.home) {
      fillInputs();
      return;
    }
    accounts = key === 'personal'
      ? { ...accounts, personal: next }
      : { ...accounts, others: accounts.others.map(other => (other.id === key ? { id: key, ...next } : other)) };
    void save();
    build();
    refresh();
  }

  function bindGroup(group, key) {
    for (const field of ['label', 'home']) {
      const input = group.querySelector(`[data-field="${field}"]`);
      input.addEventListener('change', () => commit(key, field, input.value));
      input.addEventListener('keydown', event => {
        if (event.key === 'Enter') input.blur();
      });
    }
    group.querySelector('[data-action="browse"]').addEventListener('click', async () => {
      try {
        const folder = await window.__TAURI__.dialog.open({ directory: true, title: 'Choose a Codex home folder' });
        if (typeof folder === 'string') commit(key, 'home', folder);
      } catch (error) {
        console.warn('folder picker failed', error);
      }
    });
  }

  await loadConfig();
  toggle.checked = enabled;
  bindGroup(slotGroup('personal'), 'personal');
  build();
  toggle.addEventListener('change', () => {
    setEnabled(toggle.checked);
    void save();
    build();
    refresh();
  });

  // A new account starts off; it is queried once its folder is set.
  get('codexAdd').addEventListener('click', () => {
    const id = newAccountId(accounts.others);
    accounts = { ...accounts, others: [...accounts.others, { id, ...cleanSlot({}, otherLabel(accounts.others.length)) }] };
    void save();
    build();
    // Typing replaces the default name right away.
    const label = slotGroup(id)?.querySelector('[data-field="label"]');
    label?.focus();
    label?.select();
  });

  get('settingsBtn').addEventListener('click', () => {
    const panel = get('settingsPanel');
    if (!panel.classList.contains('hidden')) panel.scrollIntoView({ block: 'nearest' });
  });
  await track(enabled);
  await window.__TAURI__.event.listen('codex-refresh', () => void sync());
  refresh();
}
