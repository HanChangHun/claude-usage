const STORAGE_KEY = 'antigravity-usage-enabled';

export async function initAntigravity({ fillLimits }) {
  const get = id => document.getElementById(id);
  const toggle = get('antigravityToggle');
  const status = get('antigravityStatus');
  const rows = get('antigravityRows');
  const section = get('antigravitySection');
  let enabled = localStorage.getItem(STORAGE_KEY) === 'true';
  let generation = 0;
  let inFlight = false;
  // Tell the local API whether Antigravity is tracked ("disabled" vs. "pending").
  const track = on => window.__TAURI__.core
    .invoke('set_provider_tracking', { provider: 'antigravity', enabled: on })
    .catch(error => console.warn('antigravity tracking', error));

  // `manual` marks a refresh someone asked for. The backend runs agy at most
  // every 5 minutes for background polls and every 30 seconds otherwise,
  // returning its last reading in between.
  async function refresh(manual = false) {
    if (!enabled || inFlight) return;
    inFlight = true;
    const requestGeneration = generation;
    status.textContent = 'Connecting to Antigravity…';
    status.classList.toggle('hidden', rows.childElementCount > 0);
    status.dataset.state = '';
    try {
      const usage = await window.__TAURI__.core.invoke('read_antigravity_usage', { manual });
      if (!enabled || requestGeneration !== generation) return;
      const limits = usage.windows;
      fillLimits(rows, limits, 'Gemini');
      status.classList.toggle('hidden', limits.length > 0);
      status.textContent = 'No Antigravity limits reported. Check your Google login in agy, then use the top refresh button.';
    } catch (error) {
      if (!enabled || requestGeneration !== generation) return;
      rows.replaceChildren();
      status.classList.remove('hidden');
      status.dataset.state = 'error';
      status.textContent = typeof error === 'string' ? error : 'Could not refresh Antigravity. Please retry.';
    } finally {
      inFlight = false;
      if (enabled && requestGeneration !== generation) void refresh(true);
    }
  }

  toggle.checked = enabled;
  section.classList.toggle('hidden', !enabled);
  toggle.addEventListener('change', () => {
    enabled = toggle.checked;
    generation += 1;
    localStorage.setItem(STORAGE_KEY, String(enabled));
    void track(enabled);
    section.classList.toggle('hidden', !enabled);
    rows.replaceChildren();
    status.textContent = '';
    status.classList.add('hidden');
    status.dataset.state = '';
    if (enabled) void refresh(true);
  });
  await track(enabled);
  await window.__TAURI__.event.listen('antigravity-refresh', event => refresh(event.payload === true));
  if (enabled) void refresh();
}
