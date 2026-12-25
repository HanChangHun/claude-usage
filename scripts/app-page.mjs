// Opens a page of the app in headless Chromium with a mocked backend, for the verify-*-ui.mjs checks.
// Uses an existing Playwright installation and Chromium; installs nothing.
// PLAYWRIGHT_MODULE points to playwright/index.mjs; CHROMIUM_PATH to the browser.
import { readFile } from 'node:fs/promises';
import { fileURLToPath, pathToFileURL } from 'node:url';
import path from 'node:path';
const { chromium } = await import(process.env.PLAYWRIGHT_MODULE
  ? pathToFileURL(process.env.PLAYWRIGHT_MODULE).href : 'playwright');
const app = fileURLToPath(new URL('../app/', import.meta.url));
const { csp } = JSON.parse(await readFile(path.join(app, 'src-tauri/tauri.conf.json'), 'utf8')).app.security;
const types = { '.html': 'text/html', '.css': 'text/css', '.js': 'text/javascript' };

export const browser = await chromium.launch({ headless: true, executablePath: process.env.CHROMIUM_PATH || undefined });

// Runs in the page: `replies` holds a function for each command that needs an
// answer, `invoked` collects all calls, `emit` sends an event of the backend.
function mockBackend() {
  const handlers = {};
  window.replies = {};
  window.invoked = [];
  window.emit = (name, payload) => handlers[name]?.forEach(handle => handle({ payload }));
  window.__TAURI__ = {
    event: { listen: async (name, handle) => { (handlers[name] ??= []).push(handle); return () => {}; } },
    app: { getVersion: async () => 'test' },
    window: { getCurrentWindow: () => ({ setAlwaysOnTop: async () => {}, minimize: async () => {}, close: async () => {} }) },
    updater: { check: async () => null },
    core: { invoke: async (command, args) => {
      window.invoked.push([command, args]);
      return window.replies[command]?.(args) ?? null;
    } },
  };
}

// `setup` runs in the page before the app's scripts. `page.errors` collects
// script errors and whatever the app's CSP blocks.
export async function newPage(viewport, setup) {
  const context = await browser.newContext({ viewport, locale: 'en-US', baseURL: 'http://app.test/' });
  await context.route('**/*', async route => {
    const url = new URL(route.request().url());
    if (url.hostname !== 'app.test') return route.abort();
    const name = path.basename(url.pathname);
    await route.fulfill({ contentType: types[path.extname(name)], headers: { 'content-security-policy': csp },
      body: await readFile(path.join(app, 'src', name)) });
  });
  await context.addInitScript(mockBackend);
  await context.addInitScript(setup);
  const page = await context.newPage();
  page.errors = [];
  page.on('pageerror', error => page.errors.push(error.message));
  page.on('console', message => {
    if (message.type() === 'error' && !message.text().includes('ERR_FAILED')) page.errors.push(message.text());
  });
  return page;
}
