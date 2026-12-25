// Opt-in local API for CLIs and agents (Settings → Local API). The backend
// only listens on 127.0.0.1 while this toggle is on.
import { LOCAL_API_KEY, readFlag, writeSetting } from './settings.js';

export async function initLocalApi() {
  const toggle = document.getElementById('localApiToggle');
  const help = document.getElementById('localApiHelp');
  const idleText = help.textContent;
  let busy = false;

  function show(text, state = '') {
    help.textContent = text;
    help.dataset.state = state;
  }

  async function apply(enabled) {
    busy = true;
    toggle.disabled = true;
    try {
      const port = await window.__TAURI__.core.invoke('set_local_api', { enabled });
      toggle.checked = enabled;
      writeSetting(LOCAL_API_KEY, enabled);
      show(enabled && port ? `Serving read-only usage at http://127.0.0.1:${port}/v1/usage` : idleText);
    } catch (error) {
      // The saved choice stays, so the next start tries again.
      toggle.checked = false;
      show(typeof error === 'string' ? error : 'Could not start the local API.', 'error');
    } finally {
      busy = false;
      toggle.disabled = false;
    }
  }

  toggle.addEventListener('change', () => {
    if (!busy) void apply(toggle.checked);
  });
  toggle.checked = readFlag(LOCAL_API_KEY);
  if (toggle.checked) await apply(true);
}
