# Claude Usage

[English](README.md) | [한국어](docs/README.ko.md) | [简体中文](docs/README.zh-CN.md)

<div align="center">

<img src="assets/favicon-512.png" width="180" alt="Claude Usage icon">

[![Release](https://img.shields.io/github/v/release/HanChangHun/claude-usage?style=for-the-badge)](https://github.com/HanChangHun/claude-usage/releases/latest)
[![License](https://img.shields.io/badge/License-MIT-purple?style=for-the-badge)](LICENSE)

A small Windows widget that shows how much of your claude.ai limits you have used and when they reset. Codex and Antigravity limits can be switched on in Settings.

If this saves you a few quota checks, a GitHub star helps other Claude users find it.

[Install](#install-windows) • [Sign in](#sign-in-with-email) • [Settings](#window-and-settings) • [Codex](#codex) • [Antigravity](#antigravity) • [History](#usage-history) • [Local API](#local-api-and-cli) • [Privacy](#privacy) • [Build](#building-from-source)

</div>

<img src="assets/screenshot-desktop.png" width="440" alt="The widget with sample values: used percentage, bar and time until reset for three Claude limits, two Codex limits and two Gemini limits">

## Install (Windows)

1. Download the latest **setup .exe** from [Releases](https://github.com/HanChangHun/claude-usage/releases/latest). It is about 3.3 MB.
2. Double-click it. It is not code-signed, so Windows SmartScreen warns about an unknown publisher: choose **More info**, then **Run anyway**.
3. The widget opens. If you close it, click its icon in the system tray.

It runs on Windows 10 or later and is installed for the current user only, without an admin prompt.

Versions up to 0.4.5 were an MSI for the whole PC. If you still have one, uninstall *Claude Usage* in **Apps & features** before you run the new setup. Your sign-in, settings and window position are kept.

### Updates

The app checks GitHub Releases at startup and once a day. When a new version is available, a bar at the top offers **Install & restart**. Nothing is downloaded or installed until you click it. The app verifies the signature of the download before it installs the update, and no admin prompt appears.

The signing key changed in 0.4.12, so versions up to 0.4.11 cannot install newer updates. Run the current setup file once; after that, updates work in the app again.

## Sign in with email

1. Click **Sign in to claude.ai** in the widget if the sign-in window is not open yet. On the first start the button appears after about ten seconds.
2. Choose **Continue with email** and follow Claude's instructions.
3. Return to the widget to check your usage.

If you signed up with Google, use the same email address. The widget's sign-in window [does not support Google sign-in](https://github.com/HanChangHun/claude-usage/issues/3#issuecomment-7731637235).

![Email sign-in walkthrough with an illustrated email step and sample usage](assets/claude-sign-in.gif)

## Claude limits

The widget shows every limit that claude.ai reports: the 5-hour session, the weekly limit for all models and the weekly limits of single models such as Opus, Sonnet or Fable. A new model gets its row without an update of the widget. Each row has the used percentage, a bar and the time until the reset. If extra usage is on for your account, the amount spent follows below, with the monthly limit if there is one.

The rows are refreshed every minute, or every 2 or 5 minutes if you choose that in Settings. The refresh button at the top and **Refresh now** in the tray menu do it at once.

## Window and settings

The window opens at 440×420 and can be made as small as 300×180. Its size and position are kept for the next start. The pin button in the title bar keeps it above other windows, also after a restart. It does not appear in the taskbar or in Alt+Tab, and FancyZones can arrange it.

Closing or minimizing the window hides it in the system tray, where the widget keeps running. Click the tray icon or start the app again to show it. A right-click on the icon opens the menu: **Reset Window Position** puts the window back on the main screen in its first size, and **Quit** ends the app.

The gear button opens Settings. The email and plan of your Claude account and of each Codex account are shown at the top.

- **Show Fable weekly**: shows or hides the weekly limit of Claude Fable. On by default.
- **Combine 5h and weekly rows** (experimental): puts the two limits of a provider into one row with two bars, 5h on top. Off by default.
- **Start with Windows**: starts the widget when you log in to Windows.
- **Refresh every**: 1 minute (default), 2 minutes or 5 minutes, for Claude, Codex and Antigravity. A longer interval is not offered, because the usage history compares readings at most 8 minutes apart.
- **Sign out of claude.ai**: ends the claude.ai session of the widget and shows the sign-in window again.
- **Check for updates**: looks for a new version at once.
- **☕ Support on Ko-fi** — If the widget saves you time, [a coffee](https://ko-fi.com/edgetpu) keeps it maintained.

**Show Codex usage**, **Show Antigravity usage** and **Local API** have their own sections below.

## Codex

**Settings → Show Codex usage** adds the Codex limits of your ChatGPT plan: the weekly limit and, on plans that report one (Plus, for example), the 5-hour session limit above it. Spark limits are left out. It is off by default, and while it is off, the widget does not run Codex.

Install the [Codex CLI](https://developers.openai.com/codex/cli) and run `codex login` with your ChatGPT account once. An existing login is used as it is, so the widget needs no sign-in, cookies or API key for Codex. A login with an API key alone has no plan limits to show. A login in the Codex desktop app is used only if the CLI can use it too. When the login has expired, run `codex login` again and click the refresh button.

### Several accounts

The widget can show any number of ChatGPT accounts. Each one reads the Codex home folder (`CODEX_HOME`) that holds its login, as T3 Code and similar tools do. Type the folder in Settings or pick it with **Browse…**, and name the row: with the name `Codex Team` it reads `Codex Team weekly`.

- **Personal** is always shown. With an empty folder it uses the default login in `~\.codex`, which the Codex CLI and the Codex desktop app share. Give it a folder of its own if signing in to the desktop app with another account should not change this row.
- **Add account** adds another account below the others, and **Remove** takes one out. The accounts are shown in this order. An account without a folder stays off.

A leading `~` means your user folder. Each folder must already hold a Codex login. Codex does not create the folder, so to add a login, create the folder first and then sign in with `CODEX_HOME` set to it. In PowerShell:

```powershell
mkdir $HOME\.codex-team
$env:CODEX_HOME = "$HOME\.codex-team"
codex login
```

Each refresh reads the accounts one after another. The usage history keeps them apart.

### Settings file

The Codex switch and the accounts are stored in `%APPDATA%\io.github.hanchanghun.claude-usage\codex-accounts.json`, so a script can set them too. Changes in the file apply at the next refresh. If the file is not valid JSON, Settings shows an error and the previous settings stay.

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

- Without `enabled` the switch stays as it is. An empty `label` means the default name.
- `id` names the usage history of an account. An entry without one gets an id from its folder.
- Settings of older versions are taken over. The `team` slot of v0.7 to v0.11 becomes the first other account and keeps its history. In the `accounts` list of v0.6.x, the account with "personal" in its name becomes Personal and the rest follow.

### How the limits are read

The widget starts the official `codex app-server`, asks it for `account/read` and `account/rateLimits/read` and ends it after 25 seconds at the latest. This starts no model turn, reads no conversations and uses no reset credits. The login stays with Codex. A limit that Codex does not report has no row, rather than 0%.

The program is found in `PATH` and in the npm folder `%APPDATA%\npm`. If it is somewhere else, set `CODEX_USAGE_CLI` to the path of the native `codex.exe` before you start the widget.

## Antigravity

**Settings → Show Antigravity usage** adds the Gemini limits of Antigravity: **Gemini session (5h)** and **Gemini weekly**. Its separate limits for Claude and GPT models are left out. It is off by default. Turning it off removes the rows and stops running `agy`.

Install the Antigravity CLI (`agy`) and sign in with your Google account once. The widget runs the unmodified CLI in headless mode: `agy --print /usage --output-format json`, with `AGY_CLI_DISABLE_AUTO_UPDATE=true` and for 30 seconds at most. `agy` answers this command without a model turn and without tokens. The widget never reads the login of `agy` and never asks Google for the limits itself. `agy.exe` is found in `PATH` and in the usual install folders. If it is somewhere else, set `ANTIGRAVITY_USAGE_CLI` to its path before you start the widget.

`agy` runs rarely: at most every 5 minutes in the background, and at most every 30 seconds for the refresh button, **Refresh now** in the tray menu and `refresh` in the local API. After a sign-in error it runs again only when you refresh by hand. If it ever answers with a model turn, the widget stops running it until the next start.

Versions 0.5.1 to 0.7.x did not have this feature, because Google's FAQ then said that wrapping headless `agy -p` in third-party apps was not supported on consumer plans. On 2026-12-01 Google changed section 6 of the [Antigravity Additional Terms](https://antigravity.google/terms) and the [FAQ](https://antigravity.google/docs/faq): running the unmodified harness through its supported interfaces, including the CLI in headless mode, is permitted. Using its OAuth tokens in other software, calling internal APIs and pooling accounts remain prohibited.

## Usage history

The small three-bar icon at the left of the bottom bar opens a window with the recorded usage of Claude, of each Codex account and, while it is switched on, of Antigravity. Choose a limit and a period: one from the list (6 hours to 90 days), or any period up to 90 days with the From and To fields or by dragging across the chart. **Usage %** shows the used share of the limit. **Change** shows by how many percentage points it rose in each interval, and the length of the intervals depends on the period. Point at the chart, or focus it and use the arrow keys, to see the exact local times.

- One reading is kept for every five minutes. It comes from the normal refresh, so there are no extra requests.
- Recording goes on while the widget is in the tray. Codex and Antigravity are recorded while they are switched on. Times when the app or the PC was off stay empty.
- The readings are kept on your PC for about 90 days, in `%LOCALAPPDATA%\io.github.hanchanghun.claude-usage\usage-history-v1\`. They contain no emails, logins, prompts or conversations.
- The numbers belong to the whole account. On a shared account they include everyone's usage, and the app cannot tell who used what. Compare the times with your own sessions.
- Missing readings, resets, account changes and app restarts break the line. **Observed rise** adds up only increases between comparable readings, so it is not the total usage.

## Local API and CLI

**Settings → Local API (CLI & agents)** lets scripts and agents on your PC read the numbers that the widget shows. It is off by default. While it is on, the app answers at `http://127.0.0.1:47615`, or at another free port if that one is taken. The port in use is shown below the switch and written to `%LOCALAPPDATA%\io.github.hanchanghun.claude-usage\local-api.json`.

| Endpoint | Returns |
|---|---|
| `GET /v1/usage` | Status, plan, age and limits of every provider (`used_percent`, `resets_at`, `resets_in_seconds`). `?refresh=1` reads all providers again first. |
| `GET /v1/recommend` | The provider to use next, from an order of preference and ceilings for the used percentage. |
| `GET /v1/health` | Whether the app is running, and its version. |

A request without `refresh` returns what the widget read last, and `age_seconds` tells how old that is. Codex and Antigravity have numbers only while they are switched on.

`providers.codex` is always the Personal account, and `/v1/recommend` uses this one. `codex_accounts` has every configured account under `personal` or its `id`, with the same fields and without names, emails, logins or folders. An account that was switched off, removed, signed out, changed or read with an error does not keep its old numbers.

The installed `claude-usage-app.exe` is also a command-line client of this API. The installer does not add it to `PATH`, so use its full path. In PowerShell:

```powershell
& "$env:LOCALAPPDATA\Claude Usage\claude-usage-app.exe" usage | Out-String
```

Because the program has a window, PowerShell waits for its output only if that goes into a pipe or a variable. Scripts and agents that capture the output need nothing special, and neither does Git Bash. The commands, without the path:

```bash
claude-usage-app usage                 # readable summary
claude-usage-app usage --json --refresh
claude-usage-app recommend --prefer claude,codex --max-used 90 --max-used-codex 80 --claude-model opus
claude-usage-app help
```

`recommend` goes through `--prefer` (default `claude,codex`) and prints the first provider that is not at or above its ceiling. The ceiling is `--max-used` (default 90), or `--max-used-claude`, `--max-used-codex` and `--max-used-antigravity` for one provider. A provider with unknown numbers (switched off, signed out, or older than `--max-age` seconds, default 600) is not skipped. If it is the one chosen, the JSON answer says `"confident": false`. With `--claude-model opus`, the weekly limits of other Claude models are ignored; the session and the weekly limit for all models always count. Without `--json`, the reason goes to stderr.

| Exit code | Meaning |
|---|---|
| `0` | Done. With `recommend`, a provider was chosen. |
| `1` | Wrong arguments or another error. |
| `2` | The widget is not running or the Local API is off. |
| `3` | `recommend` only: every provider in the list is at its ceiling. `retry_at` in the JSON answer says when the first one is free again. |

The server listens on 127.0.0.1 only and accepts only `GET`. It refuses requests whose `Host` is not the loopback address (DNS rebinding) and requests from web pages (`Origin`, cross-site `Sec-Fetch-Site`), sends no CORS headers and never returns emails. `refresh` works at most once every 15 seconds.

## Privacy

- The claude.ai session belongs to the app's own sign-in window, and WebView2 keeps it on your PC. On each refresh the app reads the cookies of that window and sends them only to claude.ai.
- The app requests `/api/organizations/<org>/usage` on each refresh, `/api/account` (email and plan) about once an hour, and `/api/organizations` when it does not know the organization yet. The hidden sign-in window loads the normal claude.ai page.
- Other requests go to GitHub Releases for updates and to Google Fonts for the widget's fonts. There are no analytics.
- The Codex and Antigravity rows run the installed `codex` and `agy` programs, which contact OpenAI and Google themselves. The widget does not read their login data. It only checks whether the Codex login file exists and has changed.
- Account email and plan are shown in Settings, kept in memory and not written to disk.
- The usage history is stored only on your PC and contains no emails.
- The Local API is off by default, listens on 127.0.0.1 only and never returns emails.

## How it works

claude.ai has an internal endpoint for the usage display on its own pages:

```
GET https://claude.ai/api/organizations/<org_id>/usage
```

It answers only with the cookies of a signed-in session. The app therefore has a hidden WebView2 window with claude.ai, which is also the window you sign in with. On each refresh the Rust part of the app does this:

1. It reads the cookies of that window (`cookies_for_url`).
2. It finds the organization: from the `lastActiveOrg` cookie, or else the last one that worked, or else from `GET /api/organizations`.
3. It requests the usage with these cookies (`reqwest`).
4. It sends the rows to the widget as a Tauri event.

When the session has expired, the widget shows a sign-in button after three failed checks in a row, or at once when you refresh by hand. After three failed checks the sign-in window also opens by itself, at most once every 6 hours. Network errors and challenge pages do not count.

The app is made with Tauri 2, Rust, the WebView2 of Windows and plain JavaScript.

## Building from source

You need Rust 1.95 or later, Node 20 or later, and Visual Studio Build Tools 2022 with the **Desktop development with C++** workload.

```bash
git clone https://github.com/HanChangHun/claude-usage
cd claude-usage/app
npm install
npm run tauri dev          # dev mode
npm run tauri build        # release installer in src-tauri/target/release/bundle/nsis/
```

### Signed release

```powershell
# One-time setup
cp app/.env.example app/.env   # then edit app/.env with your key path + password

# Each release (after bumping the version, see CLAUDE.md for the 5 files)
cd app
.\release.ps1 -Notes "What changed in this release"
```

`release.ps1` reads `app/.env` (ignored by Git), runs `tauri build`, copies the signed setup `.exe` and its `.sig` to `app/installers/` and writes `app/installers/latest.json` with the signature. Upload all three files to the GitHub release of that version. [CLAUDE.md](CLAUDE.md#releasing) has every step.

## License

MIT © 2026 Han Changhun
