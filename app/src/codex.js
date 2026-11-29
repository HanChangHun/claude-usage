import { renderAccount } from './account.js';

// Codex reports up to two windows per bucket: a 5-hour session window (Plus
// and similar plans) and the 7-day weekly window. A row is shown only for a
// window the account actually reports, so plans without a session limit keep
// the single weekly row.
const WINDOWS = [
  { minutes: 300, label: 'session (5h)' },
  { minutes: 10080, label: 'weekly' },
];

// Each extra ChatGPT login lives in its own Codex home folder (CODEX_HOME).
// The default login (empty home) always comes first; only the extra
// accounts are saved.
const ACCOUNTS_KEY = 'codex-usage-accounts';
const DEFAULT_ACCOUNT = { home: '', name: 'Codex' };

export function codexLimits(usage, name = 'Codex') {
  const bucket = usage.rateLimitsByLimitId == null
    ? usage.rateLimits
    : usage.rateLimitsByLimitId.codex;
  if (!bucket || (bucket.limitId && bucket.limitId !== 'codex')) return [];
  const windows = [bucket.primary, bucket.secondary]
    .filter(window => Number.isFinite(window?.usedPercent));
  return WINDOWS.flatMap(({ minutes, label }) => {
    const window = windows.find(window => window.windowDurationMins === minutes);
    return window ? [{
      label: `${name} ${label}`,
      utilization: Math.max(0, Math.min(100, window.usedPercent)),
      resets_at: window.resetsAt == null ? null : new Date(window.resetsAt * 1000).toISOString(),
    }] : [];
  });
}

function loadAccounts() {
  let saved = [];
  try { saved = JSON.parse(localStorage.getItem(ACCOUNTS_KEY) || '[]'); } catch { /* ignore */ }
  if (!Array.isArray(saved)) saved = [];
  return [DEFAULT_ACCOUNT, ...saved
    .filter(account => typeof account?.home === 'string' && account.home.trim())
    .map(account => ({
      home: account.home.trim(),
      name: (typeof account.name === 'string' && account.name.trim()) || 'Codex',
    }))];
}

function sameFolder(a, b) {
  const normalize = path => path.trim().replace(/\//g, '\\').replace(/\\+$/, '').toLowerCase();
  return normalize(a) === normalize(b);
}

export async function initCodex({ renderRow }) {
  const get = id => document.getElementById(id);
  const toggle = get('codexToggle');
  const section = get('codexSection');
  const accountLines = get('codexAccount');
  const folders = get('codexFolders');
  const folderList = get('codexFolderList');
  const homeInput = get('codexHomeInput');
  const nameInput = get('codexNameInput');
  let enabled = localStorage.getItem('codex-usage-enabled') === 'true';
  let accounts = loadAccounts();
  let views = [];
  let generation = 0;
  // Tell the local API whether Codex is tracked ("disabled" vs. "pending").
  const track = on => window.__TAURI__.core
    .invoke('set_provider_tracking', { provider: 'codex', enabled: on })
    .catch(error => console.warn('codex tracking', error));

  function save() {
    try { localStorage.setItem(ACCOUNTS_KEY, JSON.stringify(accounts.slice(1))); } catch { /* ignore */ }
  }

  function folderItem(account, index) {
    const item = document.createElement('div');
    item.className = 'codex-folder';
    const name = document.createElement('span');
    name.className = 'codex-folder-name';
    name.textContent = account.name;
    const path = document.createElement('span');
    path.className = 'codex-folder-path';
    path.textContent = account.home;
    path.title = account.home;
    const remove = document.createElement('button');
    remove.type = 'button';
    remove.className = 'icon-btn codex-folder-remove';
    remove.title = `Remove ${account.name}`;
    remove.setAttribute('aria-label', `Remove ${account.name}`);
    remove.textContent = '✕';
    remove.addEventListener('click', () => {
      accounts = accounts.filter((_, i) => i !== index);
      save();
      build();
      refresh();
    });
    item.append(name, path, remove);
    return item;
  }

  // Rebuilds the widget rows, the Settings account lines and the folder list
  // for the current accounts. Results of queries started before the rebuild
  // are dropped through the generation check.
  function build() {
    generation += 1;
    section.replaceChildren();
    accountLines.replaceChildren();
    folderList.replaceChildren();
    views = accounts.map((account, index) => {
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
      if (index > 0) folderList.append(folderItem(account, index));
      return { account, rows, status, line, inFlight: false };
    });
    section.classList.toggle('hidden', !enabled);
    folders.classList.toggle('hidden', !enabled);
  }

  async function refreshOne(view, requestGeneration) {
    if (view.inFlight) return;
    view.inFlight = true;
    const { account, rows, status, line } = view;
    const prefix = accounts.length > 1 ? `${account.name}: ` : '';
    status.textContent = `Connecting to ${account.name}…`;
    status.classList.toggle('hidden', rows.childElementCount > 0);
    status.dataset.state = '';
    try {
      const usage = await window.__TAURI__.core.invoke('read_codex_usage', { home: account.home || null });
      if (!enabled || requestGeneration !== generation) return;
      line.innerHTML = renderAccount(usage.account, account.name);
      const limits = codexLimits(usage, account.name);
      rows.innerHTML = limits.map(limit => renderRow(limit.label, limit)).join('');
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

  toggle.checked = enabled;
  build();
  toggle.addEventListener('change', () => {
    enabled = toggle.checked;
    localStorage.setItem('codex-usage-enabled', String(enabled));
    void track(enabled);
    build();
    refresh();
  });

  homeInput.addEventListener('input', () => homeInput.setCustomValidity(''));
  get('codexAddForm').addEventListener('submit', event => {
    event.preventDefault();
    const home = homeInput.value.trim();
    if (!home) {
      homeInput.focus();
      return;
    }
    if (accounts.some(account => account.home && sameFolder(account.home, home))) {
      homeInput.setCustomValidity('This folder is already added.');
      homeInput.reportValidity();
      return;
    }
    const name = nameInput.value.trim() || `Codex ${accounts.length + 1}`;
    accounts = [...accounts, { home, name }];
    homeInput.value = '';
    nameInput.value = '';
    save();
    build();
    refresh();
  });
  get('codexBrowseBtn').addEventListener('click', async () => {
    try {
      const folder = await window.__TAURI__.dialog.open({ directory: true, title: 'Choose a Codex home folder' });
      if (typeof folder === 'string') {
        homeInput.value = folder;
        homeInput.setCustomValidity('');
      }
    } catch (error) {
      console.warn('folder picker failed', error);
    }
  });

  get('settingsBtn').addEventListener('click', () => {
    const panel = get('settingsPanel');
    if (!panel.classList.contains('hidden')) panel.scrollIntoView({ block: 'nearest' });
  });
  await track(enabled);
  await window.__TAURI__.event.listen('codex-refresh', refresh);
  refresh();
}
