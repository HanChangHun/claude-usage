import { fillLimits } from './rows.js';

// The rows and the status line of Antigravity or of one Codex account. A switch
// that goes off or an account that changes gets a new view the next time, so an
// answer that comes too late only reaches elements that left the page.
export class ProviderView {
  #busy = false;
  #rows = document.createElement('div');
  #status = document.createElement('p');

  // `read(manual)` asks the backend and returns the rows. `name` stands on a
  // combined row, `source` is whom the widget connects to.
  constructor(section, { name, source = name, prefix = '', emptyText, errorText, read }) {
    Object.assign(this, { name, source, prefix, emptyText, errorText, read });
    this.#rows.className = 'codex-rows';
    this.#status.className = 'codex-status';
    this.#status.setAttribute('role', 'status');
    const block = document.createElement('div');
    block.className = 'codex-account';
    block.append(this.#rows, this.#status);
    section.append(block);
  }

  #say(text, state = '') {
    this.#status.textContent = text;
    this.#status.dataset.state = state;
  }

  async refresh(manual = false) {
    if (this.#busy) return;
    this.#busy = true;
    this.#say(this.#rows.childElementCount ? '' : `Connecting to ${this.source}…`);
    try {
      const rows = await this.read(manual);
      fillLimits(this.#rows, rows, this.name);
      this.#say(rows.length ? '' : this.prefix + this.emptyText);
    } catch (error) {
      this.#rows.replaceChildren();
      this.#say(this.prefix + (typeof error === 'string' ? error : this.errorText), 'error');
    } finally {
      this.#busy = false;
    }
  }
}
