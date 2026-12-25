import { ProviderView } from './provider-view.js';
import { ANTIGRAVITY_KEY, readFlag, writeSetting } from './settings.js';

export async function initAntigravity() {
  const { core, event } = window.__TAURI__;
  const toggle = document.getElementById('antigravityToggle');
  const section = document.getElementById('antigravitySection');
  let view = null; // only while the switch is on

  // Resolves once the local API knows whether Antigravity is tracked
  // ("disabled" vs. "pending").
  function show(on) {
    section.replaceChildren();
    section.classList.toggle('hidden', !on);
    view = on ? new ProviderView(section, {
      name: 'Gemini',
      source: 'Antigravity',
      emptyText: 'No Antigravity limits reported. Check your Google login in agy, then use the top refresh button.',
      errorText: 'Could not refresh Antigravity. Please retry.',
      // `manual` marks a refresh someone asked for. The backend runs agy at
      // most every 5 minutes for background polls and every 30 seconds
      // otherwise, returning its last reading in between.
      read: manual => core.invoke('read_antigravity_usage', { manual }),
    }) : null;
    return core.invoke('set_provider_tracking', { provider: 'antigravity', enabled: on })
      .catch(error => console.warn('antigravity tracking', error));
  }

  toggle.checked = readFlag(ANTIGRAVITY_KEY);
  toggle.addEventListener('change', () => {
    writeSetting(ANTIGRAVITY_KEY, toggle.checked);
    void show(toggle.checked);
    void view?.refresh(true);
  });
  await show(toggle.checked);
  await event.listen('antigravity-refresh', ({ payload }) => void view?.refresh(payload === true));
  void view?.refresh();
}
