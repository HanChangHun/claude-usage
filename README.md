# Claude Usage

[English](README.md) | [한국어](docs/README.ko.md) | [简体中文](docs/README.zh-CN.md)

<div align="center">

<img src="assets/favicon-512.png" width="180" alt="Claude Usage icon">

[![Windows](https://img.shields.io/badge/Windows-10%2B-blue?style=for-the-badge)](https://www.microsoft.com/windows)
[![Tauri](https://img.shields.io/badge/Tauri-2-FFC131?style=for-the-badge)](https://tauri.app)
[![Rust](https://img.shields.io/badge/Rust-1.95%2B-orange?style=for-the-badge)](https://www.rust-lang.org)
[![License](https://img.shields.io/badge/License-MIT-purple?style=for-the-badge)](LICENSE)
[![Release](https://img.shields.io/github/v/release/HanChangHun/claude-usage?style=for-the-badge)](https://github.com/HanChangHun/claude-usage/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/HanChangHun/claude-usage/total?style=for-the-badge)](https://github.com/HanChangHun/claude-usage/releases)

**Your live Claude.ai quota — pinned to your Windows desktop.**

If this saves you a few quota checks, a GitHub star helps other Claude users find it.

[Features](#-features) • [Install](#install-windows) • [Sign in](#sign-in-with-email) • [How it works](#-how-it-works) • [Privacy](#-privacy--security) • [Build](#-building-from-source)

</div>

---

<img src="assets/screenshot-desktop.png" width="440" alt="The widget with sample values: used percentage, bar and time until reset for three Claude limits, two Codex limits and two Gemini limits">

## ✨ Features

### 🎯 Core

- **📊 Live Quota Display** — Every limit claude.ai reports, at a glance: Session (5h), all-models weekly, and per-model weekly limits (Opus, Sonnet, Fable, …) — new models appear automatically. Extra-usage balance included.
- **⏱️ Auto-Refresh** — Background loop polls quota every minute, or every 2 or 5 minutes as set in Settings; reset countdowns shown next to each limit.
- **🪟 Compact 440×420 Window** — Clean dark widget that stays out of the way. Remembers its size and position between launches. Shrinks to 300×180, with tighter rows in short windows.
- **🎯 System Tray** — Left-click for window, right-click for menu. Closing or minimizing the window hides it to the tray instead of quitting. Launching a second copy just brings the existing window to the front.
- The widget stays out of **Alt+Tab and the taskbar**. Restore it from the system tray or by launching the app again. FancyZones can arrange the widget, and its size and position are restored on the next launch. The sign-in window still appears normally.
- **📌 Keep on Top** — Pin the widget above other windows with the pin button in the titlebar. Remembered between launches.
- **📦 Small Installer** — About 3.5 MB.

### ⚙️ Settings Panel

Gear icon, top right:

- **Account details** — View the signed-in Claude and enabled Codex account email and reported subscription plan in Settings.
- **Show Fable weekly** turns the Claude Fable weekly row on or off. On by default.
- **🧪 Combine 5h and weekly rows (experimental)** merges each provider's 5h and weekly limits into one row with two stacked bars, 5h on top. Off by default.
- **🚀 Start with Windows** — Starts the widget when you log in to Windows.
- **⏱️ Refresh every** — 1 minute (default), 2 minutes or 5 minutes for Claude, Codex and Antigravity. Longer intervals are not offered, because usage history compares readings at most 8 minutes apart.
- **🔓 Sign out of claude.ai** — Clears the embedded webview session and re-prompts for login.
- **🔄 Check for updates** — Manual trigger; otherwise checked automatically on startup and once a day.
- **☕ Support on Ko-fi** — If the widget saves you time, [a coffee](https://ko-fi.com/edgetpu) keeps it maintained.

### Updates

The app checks GitHub Releases at startup and once a day. When a new version is
available, a bar at the top offers **Install & restart**. Nothing is downloaded or
installed until you click it. The app verifies the signature of the download before
it installs the update, and no admin prompt appears.

### Usage history

Click the small three-bar icon at the left of the bottom bar. A separate window
shows Claude, enabled Codex (each account on its own button) and enabled
Antigravity quota history, with a limit selector. Pick a range from 6 hours to
90 days, or any period up to 90 days with the From and To fields or by dragging
across the chart. **Usage %** shows the share of your quota used. **Change**
shows the increase in percentage points over intervals that adapt to the selected
period. Hover over the chart, or focus it and use the arrow keys, for exact local
timestamps.

The regular refresh supplies one successful reading in each five-minute
interval. There are no extra provider requests. Recording continues
in the tray and survives restarts, with about 90 days of local daily files in
`%LOCALAPPDATA%\io.github.hanchanghun.claude-usage\usage-history-v1\`.
No emails, credentials, prompts, or conversation history are saved there.

These are account-wide quota readings, including other people on a shared account.
Compare their timestamps with your own sessions to see rises during idle periods;
the app cannot attribute consumption to a person or convert tokens into quota.
Missing readings, resets, account changes, and app restarts break the chart line.
The app does not backfill time when it or the PC was off. “Observed rise” sums only
comparable increases and is not a complete consumption total. Historical account
segments have no identity labels. History starts with the first reading after the
installation.

---

## Install (Windows)

> **Upgrading from v0.4.5 or older (MSI)?** The old MSI is a separate per-machine install: uninstall *Claude Usage* from **Apps & features** once, then run the new setup. Your sign-in, settings and window position are kept.

1. Download the latest **setup .exe** from [Releases](https://github.com/HanChangHun/claude-usage/releases/latest).
2. Double-click → **More info → Run anyway** (Windows SmartScreen will warn about an unknown publisher; the binary isn't code-signed).
3. The widget opens. If you close it, click its icon in the system tray.

### Sign in with email

**Signed up with Google?** Use the same email address you use for Claude. The widget’s sign-in window [doesn’t support Google sign-in](https://github.com/HanChangHun/claude-usage/issues/3#issuecomment-7731637235).

1. Click **Sign in to claude.ai** in the widget if the sign-in window isn't already open.
2. Choose **Continue with email** and follow Claude’s instructions.
3. Return to the widget to check your usage.

![Email sign-in walkthrough with an illustrated email step and sample usage](assets/claude-sign-in.gif)

---

## 🔧 How it works

Claude.ai has an internal endpoint that powers its own sidebar quota widget:

```
GET https://claude.ai/api/organizations/<org_id>/usage
```

It answers only with the cookies of a signed-in claude.ai session. The desktop app embeds a **hidden WebView2 window** pointed at claude.ai — this is also where you sign in once. A Rust loop in the app:

1. Reads cookies from the embedded webview on each refresh (every minute by default) (`Webview::cookies_for_url`).
2. Resolves the org ID: the `lastActiveOrg` cookie → last known-good value → `GET /api/organizations` (same-origin discovery, used when the cookie is missing or stale).
3. Calls the `/usage` endpoint with `reqwest`, attaching all session cookies.
4. Emits a Tauri event with the limits.
5. The main window subscribes and re-renders the widget.

If the session really expires (three consecutive auth failures — transient blips and challenge pages don't count), the app surfaces the embedded webview so you can sign in again, at most once every 6 hours; the widget itself always shows a sign-in button meanwhile.

**Stack**: Tauri 2 + Rust + WebView2 (system) + a tiny vanilla-JS frontend.

---

## 🔒 Privacy & Security

- The claude.ai session belongs to the app's own sign-in window, and WebView2 keeps it on your PC. On each refresh the app reads the cookies of that window and sends them only to claude.ai.
- The app requests `/api/organizations/<org>/usage` on each refresh, `/api/account` (email and plan) about once an hour, and `/api/organizations` when it does not know the organization yet. The hidden sign-in window loads the normal claude.ai page.
- Other requests go to GitHub Releases for updates and to Google Fonts for the widget's fonts. There are no analytics.
- The Codex and Antigravity rows run the installed `codex` and `agy` programs, which contact OpenAI and Google themselves. The widget does not read their login data. It only checks whether the Codex login file exists and has changed.
- Account email and plan are shown in Settings, kept in memory and not written to disk.
- The usage history is stored only on your PC and contains no emails.
- The Local API is off by default, listens on 127.0.0.1 only and never returns emails.

---

## 🛠 Building from source

```bash
git clone https://github.com/HanChangHun/claude-usage
cd claude-usage/app
npm install
npm run tauri dev          # dev mode
npm run tauri build        # release installer in src-tauri/target/release/bundle/nsis/
```

Requires Rust 1.95+, Node 20+, Visual Studio Build Tools 2022 with the **Desktop development with C++** workload.

### Cutting a signed release

```powershell
# One-time setup
cp app/.env.example app/.env   # then edit app/.env with your key path + password

# Each release (after bumping the version — see CLAUDE.md for the 5 files)
cd app
.\release.ps1 -Notes "What changed in this release"
```

`release.ps1` reads `app/.env` (gitignored), runs `tauri build`, copies the signed setup `.exe` + `.sig` to `app/installers/`, and generates `app/installers/latest.json` automatically (signature included). Upload all three — the setup `.exe`, its `.sig`, and `latest.json` — to the matching GitHub release tag. See [CLAUDE.md](CLAUDE.md#releasing) for the full step-by-step.

---

## 📝 License

MIT © 2026 Han Changhun

## Optional Codex usage

Enable **Settings → Show Codex usage** to add Codex subscription limits to the
widget. It shows the Codex weekly limit, the used percentage and
a reset countdown in the same style as Claude. On plans that also report a 5-hour session window (Plus, for example), a **Codex session (5h)** row appears above the weekly row automatically; plans without one keep the single weekly row. Spark limits are omitted. The option is saved locally;
turning it off stops polling. Both providers follow the shared background refresh when enabled. The top refresh button and tray Refresh now refresh both; no separate Codex button is needed.

Install [Codex CLI](https://developers.openai.com/codex/cli) and run `codex login`
with your ChatGPT account once. An existing CLI login is reused; the widget needs
no additional browser login, cookies or API key. API-key-only authentication does
not provide subscription quotas. If authentication expires, sign in again through
Codex CLI and click Refresh. A Desktop login is reused only if the CLI can access it.

The widget can show any number of ChatGPT accounts: **Personal** and the other
accounts you add. Each reads the Codex home folder (`CODEX_HOME`) that holds its
login, as T3 Code and similar tools do. Set them under **Settings → Show Codex
usage**. Type a folder or pick it with **Browse…**, and name the row (for example
`Codex Team`, so the row reads `Codex Team weekly`). **Add account** adds another
one below the others, and **Remove** takes one out.

- **Personal** is always shown. Leave its folder empty to use the default Codex
  login (`~\.codex`, the one Codex CLI and the Codex desktop app share). Give it a
  folder of its own if signing in to the desktop app with another account should
  not change this row.
- **Other accounts** are shown in their listed order and stay off while their
  folder is empty.

A leading `~` means your user folder. Each folder must already hold a Codex
login; to create one, create the folder first, because Codex does not, then run
`codex login` with `CODEX_HOME` set to it (PowerShell:
`mkdir $HOME\.codex-team; $env:CODEX_HOME="$HOME\.codex-team"; codex login`). All
accounts refresh one after another on the same refresh cycle, and each account's
plan and email appear in Settings. Usage history keeps each account apart, with
its own button in the history window. The Local API keeps `providers.codex` as Personal and additionally exposes every configured account under `codex_accounts`, keyed by `personal` and the stable IDs in `others`.

The Codex toggle and the accounts live in
`%APPDATA%\io.github.hanchanghun.claude-usage\codex-accounts.json`, so a script can
set them up without opening Settings. Edits to the file apply on the next refresh; if
it is not valid JSON, Settings shows an error and keeps the previous settings. A
missing `enabled` leaves the toggle as it is, and an empty `label` uses the default.
Each entry in `others` has an `id` that names its usage history; an entry without
one gets an id from its folder. The `team` slot of v0.7 to v0.11 becomes the first
other account and keeps its history. A v0.6.x `accounts` list moves over on the
next launch: an account named "personal" becomes Personal, and the rest follow.

```json
{
  "enabled": true,
  "personal": { "label": "Codex", "home": "" },
  "others": [
    { "id": "team", "label": "Codex Team", "home": "~\\.codex-team" },
    { "label": "Codex Team 2", "home": "~\\.codex-team2" }
  ]
}
```

The backend invokes the official `codex app-server` `account/rateLimits/read`
method with a 25-second timeout, then terminates the helper. It does not start a
model turn or read conversation history. Credentials remain managed by Codex;
the widget receives the quota windows and the account's email and plan. No reset
credits are used.
Windows native CLI and standard npm installations are discovered automatically;
for a custom install, set `CODEX_USAGE_CLI` to the native `codex.exe` path before
launching the widget. Missing windows are shown as unavailable, not 0%.

## Optional Antigravity usage

Enable **Settings → Show Antigravity usage** to add Antigravity (`agy`) Gemini
subscription limits to the widget. It shows **Gemini session (5h)** and
**Gemini weekly** used percentages with reset countdowns in the same style as
Claude and Codex, and omits the separate Claude and GPT model pool. It is off by
default; turning it off clears the rows and stops running `agy`.

Install the Antigravity CLI (`agy`) and sign in with your Google account once.
The widget runs the official, unmodified CLI in headless mode,
`agy --print /usage --output-format json`, with `AGY_CLI_DISABLE_AUTO_UPDATE=true`
and a 30-second timeout. That command answers locally with zero model turns and
zero tokens. The widget never reads `agy` credentials and never asks Google
for the limits itself. `agy.exe` is discovered from `PATH` and standard local install folders;
for a custom path, set `ANTIGRAVITY_USAGE_CLI` before launching the widget.

`agy` runs rarely. Background refreshes reuse the last reading for 5 minutes,
and the top refresh button, tray Refresh now and the Local API's `refresh` run it
at most once every 30 seconds. After a sign-in error, background refreshes stop
running `agy` until you refresh by hand. If `agy` ever answers `/usage` with a
model turn, the widget stops running it until restart. Usage history records only
the readings `agy` actually returns, about one every 5 minutes.

Versions 0.5.1–0.7.x removed this feature because Google's Antigravity FAQ then
said wrapping headless `agy -p` inside third-party apps was not supported on
consumer plans. On 2026-12-01 Google rewrote section 6 of the
[Antigravity Additional Terms](https://antigravity.google/terms) and the
[FAQ](https://antigravity.google/docs/faq): running the unmodified harness through
its supported interfaces, including the CLI in headless mode, is permitted, while
using its OAuth tokens in other software, calling internal APIs, and pooling
accounts remain prohibited.

## Local API & CLI (for scripts and agents)

Enable **Settings → Local API (CLI & agents)** to let local tools read the same
numbers the widget shows. It is off by default. While it is on, the app serves a
read-only JSON API on `http://127.0.0.1:47615` (another free port if that one is
taken; the actual port is shown under the toggle and written to
`%LOCALAPPDATA%\io.github.hanchanghun.claude-usage\local-api.json`).

| Endpoint | Returns |
|---|---|
| `GET /v1/usage` | Every provider's status, plan, update age and limit windows (`used_percent`, `resets_at`, `resets_in_seconds`). `?refresh=1` re-reads all providers first. |
| `GET /v1/recommend` | Which provider to use next, from a preference order and usage ceilings. |
| `GET /v1/health` | Liveness and app version. |

`codex_accounts` is an additive schema-version-1 field. Each value has the same
safe status/plan/update-age/window shape as `providers.codex`; no labels, email,
credentials or home paths are exposed. Account removal omits the ID. Disable,
home/auth-file replacement and sign-out clear previous quota, and late results
from an earlier account binding are discarded. Errors clear quota and use a
fixed message. Staleness remains visible through `age_seconds`; callers should
apply their own maximum age. The recommendation endpoint still uses Personal.
Ordinary GETs reuse widget observations and read only local binding metadata;
they do not fetch additional provider usage. Invalid/missing config fails closed.

The installed `claude-usage-app.exe` doubles as a CLI client of that API. The
installer does not add it to `PATH`, so call it by its full path. In PowerShell:

```powershell
& "$env:LOCALAPPDATA\Claude Usage\claude-usage-app.exe" usage | Out-String
```

The commands, with the path left out:

```bash
claude-usage-app usage                 # readable summary
claude-usage-app usage --json --refresh
claude-usage-app recommend --prefer claude,codex --max-used 90 --max-used-codex 80 --claude-model opus
claude-usage-app help
```

`recommend` walks `--prefer` in order (default `claude,codex`) and picks the first
provider that is **not** at or above its ceiling (`--max-used`, default 90; per
provider with `--max-used-claude|codex|antigravity`). A provider whose quota is
unknown (not tracked, signed out, or older than `--max-age` seconds, default 600)
keeps its place, and the answer reports `"confident": false`. With
`--claude-model opus`, Claude per-model weekly limits for other models are ignored;
the session and all-models weekly limits always count. Plain output is the
provider name on stdout with the reason on stderr; exit code `0` = a provider was
chosen, `1` = wrong arguments or another error, `2` = the widget is not running or
the API is off, `3` = every preferred provider is at its limit (`retry_at` says when
the first one resets).

The CLI lives in the GUI executable, so run it where output is captured (scripts,
agents, Git Bash). An interactive PowerShell window waits for the output only when
it goes into a pipe, such as `| Out-String` above.

Safety: the server binds to 127.0.0.1 only, accepts only `GET`, rejects requests
whose `Host` is not the loopback address (DNS rebinding) and any browser request
(`Origin` / cross-site `Sec-Fetch-Site`), sends no CORS headers, never includes
account emails, and rate-limits `refresh` to once every 15 seconds. Codex and
Antigravity numbers are present only while their own toggles are on.
