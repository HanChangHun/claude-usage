import { ORDER_KEY, readSetting, writeSetting } from './settings.js';

// Only display IDs are stored. Configuration, polling order and labels stay independent.
export function orderedIds(ids, saved) {
  const remaining = new Set(ids);
  const kept = Array.isArray(saved) ? saved.filter(id => remaining.delete(id)) : [];
  return [...kept, ...remaining];
}

export function initRowOrder() {
  const list = document.getElementById('providerOrder');
  const status = document.getElementById('orderStatus');
  const scroller = list.closest('.usage-content');
  let saved, ids, labels, drag;
  try { saved = JSON.parse(readSetting(ORDER_KEY)); } catch { /* Use the default order. */ }

  function apply() {
    document.getElementById('widget').style.order = ids.indexOf('claude');
    document.getElementById('antigravitySection').style.order = ids.indexOf('antigravity');
    for (const block of document.getElementById('codexSection').children) {
      block.style.order = ids.indexOf(block.dataset.service);
    }
  }

  function render() {
    apply();
    list.replaceChildren(...ids.map((id, index) => {
      const li = document.createElement('li');
      li.dataset.service = id;
      const label = labels.get(id);
      for (const [text, action, delta] of [[label, 'Reorder', 0], ['↑', 'Move up', -1], ['↓', 'Move down', 1]]) {
        const button = document.createElement('button');
        button.type = 'button';
        button.textContent = text;
        button.title = action + ' · ' + label;
        button.setAttribute('aria-label', button.title);
        if (delta) {
          button.disabled = !ids[index + delta];
          button.onclick = () => move(index, index + delta);
        } else {
          button.className = 'order-handle';
          button.setAttribute('aria-keyshortcuts', 'ArrowUp ArrowDown');
        }
        li.append(button);
      }
      return li;
    }));
  }

  function move(from, to) {
    if (from === to || !ids[to]) return;
    const [id] = ids.splice(from, 1);
    ids.splice(to, 0, id);
    saved = ids.slice();
    writeSetting(ORDER_KEY, JSON.stringify(saved));
    render();
    list.children[to].firstElementChild.focus({ preventScroll: true });
    list.children[to].scrollIntoView({ block: 'nearest' });
    status.textContent = labels.get(id) + ' moved to ' + (to + 1) + ' of ' + ids.length;
  }

  function cancel() {
    if (!drag) return;
    drag.row.classList.remove('moving');
    drag.target?.classList.remove('before', 'after');
    drag = null;
  }
  list.onkeydown = event => {
    if (event.key === 'Escape') cancel();
    if (drag || !['ArrowUp', 'ArrowDown'].includes(event.key)) return;
    event.preventDefault();
    const from = ids.indexOf(event.target.closest('li').dataset.service);
    move(from, from + (event.key === 'ArrowUp' ? -1 : 1));
  };
  // Pointer capture works in a WebView even when native file drops are enabled.
  list.onpointerdown = event => {
    if (drag || event.button !== 0 || !event.target.closest('.order-handle')) return;
    const row = event.target.closest('li');
    const from = ids.indexOf(row.dataset.service);
    drag = { row, from, to: from, pointer: event.pointerId };
    row.classList.add('moving');
    list.setPointerCapture(event.pointerId);
  };
  list.onpointermove = event => {
    if (drag?.pointer !== event.pointerId) return;
    const y = event.clientY;
    const view = scroller.getBoundingClientRect();
    if (y < view.top + 16) scroller.scrollTop -= 12;
    if (y > view.bottom - 16) scroller.scrollTop += 12;
    drag.target?.classList.remove('before', 'after');
    const others = Array.from(list.children).filter(row => row !== drag.row);
    drag.to = others.filter(row => {
      const rect = row.getBoundingClientRect();
      return y > rect.top + rect.height / 2;
    }).length;
    drag.target = list.children[drag.to];
    if (drag.to !== drag.from) drag.target.classList.add(drag.to < drag.from ? 'before' : 'after');
  };
  list.onpointerup = event => {
    if (drag?.pointer !== event.pointerId) return;
    const { from, to } = drag;
    cancel();
    move(from, to);
  };
  list.onlostpointercapture = cancel;
  window.addEventListener('blur', cancel);

  return codex => {
    cancel();
    labels = new Map([['claude', 'Claude'], ...codex, ['antigravity', 'Gemini · Antigravity']]);
    ids = orderedIds(labels.keys(), saved);
    render();
  };
}
