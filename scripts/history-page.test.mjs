import test from 'node:test';
import assert from 'node:assert/strict';

// Enough of the history page to drive the real event handlers without a browser.
function element() {
  return {
    value: '', dataset: {}, classList: { toggle() {}, remove() {} },
    addEventListener(type, handler) { this[type] = handler; },
    setAttribute() {}, append() {},
    replaceChildren(...children) {
      this.children = children;
      this.value = children[0]?.value ?? '';
    },
    get selectedOptions() { return this.children.filter(option => option.value === this.value); },
  };
}

test('a late history response cannot cross accounts during an invalid period edit', async t => {
  const fields = {};
  const get = id => fields[id] ??= element();
  const providers = ['claude', 'codex'].map(provider => Object.assign(element(), { dataset: { provider } }));
  get('historyRange').value = '24';
  const pending = [];
  const invoke = (command, args) => {
    if (command === 'read_codex_config') return null;
    assert.equal(command, 'read_usage_history');
    return new Promise(resolve => pending.push({ ...args, resolve }));
  };
  globalThis.document = {
    body: element(), getElementById: get, createElement: element, createElementNS: element,
    querySelectorAll: selector => selector.includes('data-provider') ? providers : [],
    querySelector: element, addEventListener() {},
  };
  globalThis.window = { __TAURI__: { core: { invoke } } };
  Object.defineProperty(globalThis, 'localStorage', { configurable: true, value: { getItem: () => null } });
  t.mock.method(globalThis, 'setInterval', () => {});
  await import('../app/src/history.js');

  async function finish(request, label, value) {
    const { start, end } = request;
    request.resolve({ start, end, samples: [{ ts: end, segment: 'a',
      windows: [{ id: 'weekly', label, used_percent: value }] }] });
    await Promise.resolve();
  }
  assert.equal(pending[0].provider, 'claude');
  await finish(pending[0], 'Claude weekly', 21);
  assert.equal(get('historyLatest').textContent, '21%');
  const previous = get('historyRefresh').click();
  get('historyFrom').value = '';
  get('historyFrom').change();
  providers[1].click();
  assert.equal(pending.length, 2);
  await finish(pending[1], 'Claude weekly', 72);
  await previous;
  assert.match(get('historyWarning').textContent, /Choose a From time/);
  assert.equal(get('historyLatest').textContent, '—');
  assert.equal(get('historyLimit').children.length, 0);
  assert.equal(get('historyRefresh').disabled, false);

  get('historyRange').value = '6';
  const current = get('historyRange').change();
  assert.equal(pending[2].provider, 'codex');
  await finish(pending[2], 'Codex weekly', 12);
  await current;
  assert.equal(get('historyWarning').textContent, '');
  assert.equal(get('historyLatest').textContent, '12%');
  assert.equal(get('historyLimit').selectedOptions[0].textContent, 'Codex weekly');
});
