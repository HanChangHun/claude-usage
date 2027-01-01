# CLAUDE.md

Guidance for AI assistants (and humans) working in this repo. Keep it short and current — update it when the build/release flow changes.

## What this is

**Claude Usage** — a Windows desktop widget that shows your live claude.ai quota (Session/Weekly plus per-model weekly limits, rendered dynamically from the API's `limits` array) and, when switched on in Settings, the limits of Codex and Antigravity. Tauri 2 + Rust backend + a tiny vanilla-JS frontend, distributed as a signed per-user NSIS installer with an in-app auto-updater. Windows-only (uses system WebView2). End-user docs live in [README.md](README.md); this file is about working on the code.

## Layout

- **`app/`** — the Tauri app; all development happens here.
  - `app/src/` — frontend. **Plain vanilla JS, no bundler/build step** — `frontendDist` points at this raw folder, so edits show up on reload. The frontend talks to the backend via `window.__TAURI__` globals (`withGlobalTauri: true`).
    - The widget is `index.html` with `style.css` and `codex.css`. `main.js` shows the Claude rows and the badge, and runs Settings, the update bar and the window buttons. `local-api.js` is the Local API switch.
    - `rows.js` draws the rows of all three providers and combines the 5h and weekly rows. `provider-view.js` shows the rows or the status line of one Codex account or of Antigravity; `codex.js` (accounts, `codex-accounts.json`) and `antigravity.js` tell it how to read them. `account.js` draws the email and plan in Settings.
    - The usage history window is `history.html`, `history.css`, `history.js` and `history-data.js` (the calculations).
    - `settings.js` has the names under which the pages store their choices. Installed copies have these names saved, so do not change them.
    - `row-order.js` manages Display order in Settings. It uses stable provider IDs and changes only the visual order of the widget's account blocks.
  - `app/src-tauri/src/lib.rs` — Rust backend: the quota poll loop (every 1, 2 or 5 minutes, set in Settings through `set_refresh_interval`), the hidden claude.ai webview (cookie host + sign-in surface), the system tray, window creation (incl. `min_inner_size`), and the `#[tauri::command]`s the frontend invokes.
  - `app/src-tauri/src/claude.rs` reads the claude.ai quota with the cookies of that webview: org lookup, status checks, email and plan (`/api/account`, about once an hour). `Session` holds what one read has to know about the last and decides when the sign-in window comes up. The requests are tested against a local server, without Tauri.
  - The main widget defaults to 440×420 and can shrink to 240×180. `app/src/style.css` tightens controls and quota rows at widths up to 320px or heights up to 260px; extra rows and settings stay inside the scrollable content area.
  - `app/src-tauri/src/alt_tab.rs` keeps the main widget out of Alt+Tab and the taskbar with `ITaskbarList::DeleteTab` and a hidden owner window, while preserving FancyZones eligibility. Its Windows subclass handles show/hide, pin changes, Explorer recovery, and teardown. The external `claude` sign-in window is not changed.
  - `app/src-tauri/src/placement.rs` saves and restores the size and position of the widget and the history window, and brings a window back that would be off-screen after a monitor change. Countdown and text-reader use the same `alt_tab.rs`, and the same `placement.rs` without the history window: make a fix in all three.
  - `app/src-tauri/src/snapshot.rs` holds the latest normalized rows per provider (no emails). The page gets the same rows from `usage-update`, `read_codex_usage` and `read_antigravity_usage`; it makes none itself. `local_api.rs` serves it read-only on 127.0.0.1 (default port 47615, opt-in via the Settings toggle in `app/src/local-api.js`; Host/Origin checks, GET only). `policy.rs` implements `/v1/recommend`. `cli.rs` makes `claude-usage-app usage|recommend|api|help` a client of that API; `main.rs` dispatches to it before Tauri starts, so unknown arguments still launch the widget. Codex rows reach the snapshot through the existing `read_codex_usage` widget calls. The API adds `codex_accounts` keyed by reserved `personal` and stable configured other IDs; `providers.codex` remains Personal. Local config/auth-file metadata changes invalidate old rows and in-flight epochs without extra provider calls. Disabled, removed, signed-out or replaced accounts cannot retain prior quota; API failures use fixed safe messages. Age remains explicit through `age_seconds`. Every other account keeps its own history under `codex_<id>`, where the former Team slot keeps `codex_team`, and the frontend reports its toggle with `set_provider_tracking`. Personal and the `others` list of Codex accounts are set in `codex-accounts.json` (`app/src/codex.js`). Antigravity rows reach the snapshot through `read_antigravity_usage`, and the frontend reports its toggle the same way. Only fresh agy readings go to usage history (`antigravity`).
  - `app/src-tauri/src/codex.rs` reads the Codex limits through `codex app-server`, once per configured home folder (`CODEX_HOME`). Of a login it looks only at size and times of `auth.json`; Codex can also keep it in the Windows credential store, so a missing file does not mean signed out.
  - `app/src-tauri/src/cli_tool.rs` finds and starts `codex` and `agy` for both readers, without a window and never from the current folder.
  - `app/src-tauri/src/antigravity.rs` reads Antigravity quota only by running the unmodified `agy --print /usage --output-format json` (headless CLI, permitted by section 6 of the Antigravity Additional Terms since 2026-12-01). Never read agy's OAuth tokens or call Google's internal APIs (`cloudcode-pa` and similar); both remain prohibited. The command caches the last reading: background polls run agy at most every 5 minutes and stop after a sign-in error, manual refreshes at most every 30 seconds, and a `/usage` answer with a model turn stops agy until restart.
  - `app/src-tauri/tauri.conf.json` — Tauri config, including the updater endpoint + **public** signing key.
  - `app/src-tauri/capabilities/` — the permission allowlists for the main window (`default.json`) and the history window (`history.json`, empty). The app's own commands need no entry there. Tauri refuses them to the claude.ai page, but only from 2.11.1 on.
- **`index.html` (repo root) + `assets/`** — the landing page, with the web mini version: a script that visitors run on claude.ai and that hands their limits to this page. **Not** the app UI — don't confuse it with `app/src/index.html`.
- **`docs/`** — translated READMEs (ko, zh-CN). They match `README.md` line by line, so change all three together.

## Dev

```bash
cd app
npm install
npm run tauri dev      # run locally
npm run tauri build    # release installer -> src-tauri/target/release/bundle/nsis/
```

Unit tests: `npm test` in `app/` for the page code (`scripts/*.test.mjs`) and `cargo test --lib` in `app/src-tauri/`. `scripts/verify-widget-ui.mjs` and `scripts/verify-history-ui.mjs` drive the two windows in headless Chromium with a mocked backend, and `scripts/verify-landing-page.mjs` checks the landing page with a stand-in for claude.ai. They need an existing Playwright installation (`PLAYWRIGHT_MODULE`) and Chromium (`CHROMIUM_PATH`) and install nothing.

Requires Rust 1.95+, Node 20+, and Visual Studio Build Tools 2022 with the **Desktop development with C++** workload. There is no frontend build — edit `app/src/*` directly.

Quota history lives in `src-tauri/src/history.rs` and `src/history*`. Successful
polls append one local observation in each five-minute bucket; no additional API
calls. Daily JSONL files are kept for about 90 days. In-memory identities only
separate opaque recording segments and are never written to disk. The history
window has its own capability file and opens from the bottom bar.

The app is single-instance (`tauri-plugin-single-instance`, registered first in the builder): a second launch exits immediately and focuses the running one. Dev and release builds share the same identifier, so quit the installed copy from the tray before `npm run tauri dev`, or the dev build will just focus it and exit. Window size/position persist in `%APPDATA%\io.github.hanchanghun.claude-usage\.window-state.json`; **Reset Window Position** in the tray menu resets the widget. The installer is per-user (`%LOCALAPPDATA%\Claude Usage`, no admin prompt); the updater's temp folders `%TEMP%\Claude Usage-*-updater-*` are swept at launch.

## Releasing

The release is a manual local build+sign+publish (no CI). Signing config lives in `app/.env` (gitignored; copy from `app/.env.example`).

1. **Bump the version in these 5 files (keep them in sync):**
   - `app/package.json`
   - `app/package-lock.json` — or just run `npm install` in `app/` after bumping `package.json`
   - `app/src-tauri/tauri.conf.json`
   - `app/src-tauri/Cargo.toml`
   - `app/src-tauri/Cargo.lock` — the `[[package]] name = "claude-usage-app"` entry

   > The settings-panel version label in `app/src/index.html` fills itself at runtime via `getVersion()` — **do not** hardcode/bump it.

2. **Build, sign, and generate the manifest:**
   ```powershell
   cd app
   .\release.ps1 -Notes "What changed in this release"
   ```
   This builds + signs the installer (`Claude Usage_X.Y.Z_x64-setup.exe`), copies it to `app/installers/` as `claude-usage_X.Y.Z_x64-setup.exe` + `.sig`, and writes `app/installers/latest.json` (UTF-8 **without BOM**, signature read straight from the `.sig`). `release.ps1` expands `$HOME` in the `.env` key path, so either `$HOME\.tauri\...` or an absolute path works. It runs Tauri with `--ci`, so an empty `TAURI_SIGNING_PRIVATE_KEY_PASSWORD=` works without a password prompt in Windows PowerShell as well as PowerShell 7.

3. **Commit + tag + push:**
   ```bash
   git commit -am "vX.Y.Z: ..." && git tag -a vX.Y.Z -m "vX.Y.Z" && git push origin main --tags
   ```

4. **Publish the GitHub release with all three assets:**
   ```powershell
   gh release create vX.Y.Z --title "..." --notes "..." `
     installers\claude-usage_X.Y.Z_x64-setup.exe `
     installers\claude-usage_X.Y.Z_x64-setup.exe.sig `
     installers\latest.json
   ```

5. **Verify auto-update will work** — the updater endpoint is `releases/latest/download/latest.json`, so `latest.json` must ride on the newest non-draft release:
   ```powershell
   $m = Invoke-RestMethod releases/latest/download/latest.json   # (full GitHub URL)
   # $m.version should be the new version, and its signature must equal the local .sig
   ```

### Signing / updater notes

- The **private** key is at `$HOME\.tauri\claude-usage-app.key`; its password is in `app/.env`. The matching **public** key is committed in `tauri.conf.json`. **Rotating the signing key breaks auto-update for every existing user** (they must reinstall once) — avoid it.
- `latest.json` must be UTF-8 **without a BOM** (the updater's `serde_json` parse rejects a leading BOM). Let `release.ps1` generate it; never hand-edit the base64 signature.
- v0.4.6 moved from a per-machine MSI to a per-user NSIS installer. An MSI install (≤ v0.4.5) is a different Windows program: it must be uninstalled once from Apps & features before the setup exe is installed (app data under `%APPDATA%`/`%LOCALAPPDATA%\io.github.hanchanghun.claude-usage` survives). Don't publish an MSI under the same updater endpoint again.

## Conventions

- Windows + PowerShell for the release flow; the app itself is Windows-only.
- Keep changes surgical and the diff small; this is a small, focused widget.

### Native shell validation

Compile `scripts/verify-widget-shell.rs` with `rustc --edition 2021` and run it in an interactive Windows session. It creates only isolated test windows and queries their actual shell switcher flags after show, restore, style changes, minimize and Explorer recreation messages. Its undocumented read-only COM query is diagnostic code, never shipped in the app. Native unit tests separately check FancyZones window eligibility and caption/resize hit testing.

For a local-only installation, `cd app && npm run tauri build -- --no-bundle` builds the embedded production executable without installer signing or release publication. Preserve the existing settings/login/history directories and autostart registration when replacing the installed executable. Do not rotate keys or publish tags/releases for a local-only request.
