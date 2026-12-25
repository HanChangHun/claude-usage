# Claude Usage

[English](../README.md) | [한국어](README.ko.md) | [简体中文](README.zh-CN.md)

<div align="center">

<img src="../assets/favicon-512.png" width="180" alt="Claude Usage 图标">

[![Release](https://img.shields.io/github/v/release/HanChangHun/claude-usage?style=for-the-badge)](https://github.com/HanChangHun/claude-usage/releases/latest)
[![License](https://img.shields.io/badge/License-MIT-purple?style=for-the-badge)](../LICENSE)

一个 Windows 小工具，显示 claude.ai 的限额已经用了多少、什么时候重置。Codex 和 Antigravity 的限额可以在设置中开启。

如果它帮你省下了几次配额查询,欢迎点个 GitHub Star,让更多 Claude 用户发现它。

[安装](#安装-windows) • [登录](#使用邮箱登录) • [设置](#窗口与设置) • [Codex](#codex) • [Antigravity](#antigravity) • [历史](#使用量历史) • [本地 API](#本地-api-与-cli) • [隐私](#隐私) • [构建](#从源码构建)

</div>

<img src="../assets/screenshot-desktop.png" width="440" alt="填入示例数值的小工具：三个 Claude 限额、两个 Codex 限额和两个 Gemini 限额的已用百分比、进度条和距重置的时间">

## 安装 (Windows)

1. 从 [Releases](https://github.com/HanChangHun/claude-usage/releases/latest) 下载最新的 **setup .exe**，大小约 3.3 MB。
2. 双击运行。文件没有代码签名，因此 Windows SmartScreen 会提示发布者未知：请点击**更多信息**，再点击**仍要运行**。
3. 小工具会自动打开。如果关闭了窗口，点击系统托盘图标即可再次打开。

适用于 Windows 10 及更高版本，只为当前用户安装，不需要管理员权限。

0.4.5 及更早的版本是为整台电脑安装的 MSI。如果仍装有这样的版本，请先在**应用和功能**中卸载 *Claude Usage*，再运行新的安装程序。登录状态、设置和窗口位置都会保留。

### 更新

应用在启动时以及每天检查一次 GitHub Releases。有新版本时，窗口顶部会出现 **Install & restart** 按钮。点击之前不会下载或安装任何内容；点击后先验证下载文件的签名，再安装更新，无需管理员权限。

0.4.12 更换了更新签名密钥，因此 0.4.11 及更早版本无法在应用内安装新版本。请运行一次最新的安装程序，之后即可在应用内更新。

## 使用邮箱登录

1. 如果登录窗口尚未打开，在小工具中点击 **Sign in to claude.ai**。首次启动时，这个按钮大约十秒后出现。
2. 选择 **Continue with email**，按 Claude 的提示完成登录。
3. 返回小工具查看使用量。

如果你是通过 Google 注册的，请输入同一个邮箱地址。小工具的登录窗口[不支持 Google 登录](https://github.com/HanChangHun/claude-usage/issues/3#issuecomment-7731637235)。

![使用邮箱登录的步骤和示例用量](../assets/claude-sign-in.gif)

## Claude 限额

小工具显示 claude.ai 报告的所有限额：5 小时会话限额、所有模型的每周限额，以及 Opus、Sonnet、Fable 等单个模型的每周限额。出现新模型时，无需更新小工具就会增加对应的行。每一行都有已用百分比、进度条和距重置的时间。如果账号开启了额外使用量（extra usage），下方会显示已花费的金额；设置了每月上限时也会一并显示。

各行每分钟刷新一次，可以在设置中改为每 2 分钟或 5 分钟。点击顶部的刷新按钮或托盘菜单中的 **Refresh now** 会立即刷新。

## 窗口与设置

窗口初始大小为 440×420，最小可缩至 300×180。大小和位置会保留到下次启动。标题栏的图钉按钮可以让它保持在其他窗口之上，重新启动后仍然有效。它不出现在任务栏和 Alt+Tab 中，可以用 FancyZones 排列。

关闭或最小化窗口后，它会隐藏到系统托盘，小工具继续运行。点击托盘图标或再次启动应用即可重新显示。右键点击图标会打开菜单：**Reset Window Position** 把窗口以初始大小放回主屏幕，**Quit** 退出应用。

点击齿轮按钮打开设置。顶部显示 Claude 账号和每个 Codex 账号的邮箱与套餐。

- **Show Fable weekly**：显示或隐藏 Claude Fable 的每周限额。默认开启。
- **Combine 5h and weekly rows**（实验功能）：把每个服务的两个限额合并为一行，用两条进度条显示，上面一条是 5 小时限额。默认关闭。
- **Start with Windows**：登录 Windows 时启动小工具。
- **Refresh every**：Claude、Codex 和 Antigravity 的刷新间隔，可选 1 分钟（默认）、2 分钟或 5 分钟。使用量历史只比较相隔 8 分钟以内的读数，因此没有更长的间隔。
- **Sign out of claude.ai**：结束小工具的 claude.ai 会话，并重新显示登录窗口。
- **Check for updates**：立即检查是否有新版本。
- **☕ Ko-fi 赞助** — 如果这个小工具帮你省了时间,欢迎[请开发者喝杯咖啡](https://ko-fi.com/edgetpu)。

**Show Codex usage**、**Show Antigravity usage** 和 **Local API** 在下面分别说明。

## Codex

开启 **Settings → Show Codex usage** 后，会加入 ChatGPT 套餐的 Codex 限额：每周限额；如果套餐还报告 5 小时会话限额（例如 Plus），会话限额显示在它的上方。不显示 Spark 限额。默认关闭；关闭期间，小工具不会运行 Codex。

安装 [Codex CLI](https://developers.openai.com/codex/cli)，并用 `codex login` 登录一次 ChatGPT 账号。已有的登录会直接使用，因此小工具不需要另外的 Codex 登录、Cookie 或 API 密钥。只用 API 密钥登录时，没有可显示的套餐限额。Codex 桌面应用的登录只有在 CLI 也能使用时才有效。登录过期后，请重新运行 `codex login`，再点击刷新按钮。

### 多个账号

小工具可以显示任意数量的 ChatGPT 账号。与 T3 Code 等工具一样，每个账号读取保存其登录信息的 Codex 主目录（`CODEX_HOME`）。在设置中输入文件夹，或用 **Browse…** 选择，并为该行命名：名称为 `Codex Team` 时，该行显示为 `Codex Team weekly`。

- **Personal** 始终显示。文件夹留空时，使用 `~\.codex` 中的默认登录，它由 Codex CLI 和 Codex 桌面应用共用。如果不希望在桌面应用中登录其他账号时改变这一行，请为它指定单独的文件夹。
- **Add account** 在列表下方增加一个账号，**Remove** 移除账号。账号按此顺序显示。没有填写文件夹的账号保持关闭。

开头的 `~` 表示你的用户文件夹。每个文件夹中必须已有 Codex 登录。Codex 不会创建该文件夹，因此要增加登录，请先创建文件夹，再把 `CODEX_HOME` 设为该文件夹并登录。在 PowerShell 中：

```powershell
mkdir $HOME\.codex-team
$env:CODEX_HOME = "$HOME\.codex-team"
codex login
```

每次刷新时依次读取各个账号。使用量历史按账号分开保存。

### 设置文件

Codex 开关和账号保存在 `%APPDATA%\io.github.hanchanghun.claude-usage\codex-accounts.json` 中，因此也可以用脚本设置。对文件的修改在下次刷新时生效。如果文件不是有效的 JSON，设置中会显示错误，并保留之前的设置。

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

- 没有 `enabled` 时，开关保持不变。`label` 为空时使用默认名称。
- `id` 是账号使用量历史的名称。没有 `id` 的条目会根据文件夹得到一个。
- 旧版本的设置会继续使用。v0.7 至 v0.11 的 `team` 项成为第一个其他账号，并保留其历史。在 v0.6.x 的 `accounts` 列表中，名称包含 "personal" 的账号成为 Personal，其余账号依次排在后面。

### 如何读取限额

小工具启动官方的 `codex app-server`，请求 `account/read` 和 `account/rateLimits/read`，最迟在 25 秒后结束它。这不会启动模型轮次，不读取对话，也不使用限额重置点数（reset credits）。登录信息由 Codex 管理。Codex 没有报告的限额不会显示为 0%，而是没有对应的行。

程序会在 `PATH` 和 npm 文件夹 `%APPDATA%\npm` 中查找。如果它在别处，请在启动小工具之前把环境变量 `CODEX_USAGE_CLI` 设为原生 `codex.exe` 的路径。

## Antigravity

开启 **Settings → Show Antigravity usage** 后，会加入 Antigravity 的 Gemini 限额：**Gemini session (5h)** 和 **Gemini weekly**。不显示它为 Claude 和 GPT 模型单独设置的限额。默认关闭。关闭后会移除这些行，并停止运行 `agy`。

安装 Antigravity CLI（`agy`），并用 Google 账号登录一次。小工具以无头模式运行未经修改的 CLI：`agy --print /usage --output-format json`，同时设置 `AGY_CLI_DISABLE_AUTO_UPDATE=true`，最长 30 秒。`agy` 回答这个命令时不使用模型轮次，也不消耗 Token。小工具从不读取 `agy` 的登录信息，也不直接向 Google 查询限额。`agy.exe` 会在 `PATH` 和常用的安装文件夹中查找。如果它在别处，请在启动小工具之前把环境变量 `ANTIGRAVITY_USAGE_CLI` 设为它的路径。

`agy` 很少运行：后台最多每 5 分钟一次；通过刷新按钮、托盘菜单中的 **Refresh now** 和本地 API 的 `refresh` 最多每 30 秒一次。出现登录错误后，只有手动刷新时才会再次运行。如果它以模型轮次作答，小工具在下次启动之前不再运行它。

0.5.1 至 0.7.x 版本没有这项功能，因为当时 Google 的 FAQ 称，消费者套餐不支持第三方应用封装无头 `agy -p`。2026-12-01，Google 修改了 [Antigravity 附加条款](https://antigravity.google/terms)第 6 条和 [FAQ](https://antigravity.google/docs/faq)：允许通过受支持的接口（包括无头模式的 CLI）运行未经修改的程序。在其他软件中使用其 OAuth 令牌、调用内部 API 和共享账号仍被禁止。

## 使用量历史

点击底栏左侧的小型三条柱线图标，会打开一个窗口，显示 Claude、每个 Codex 账号以及（开启期间）Antigravity 的使用量记录。请选择限额和时段：可以从列表中选择（6 小时至 90 天），也可以填写 From 和 To 或在图表上拖动，选择最长 90 天的任意时段。**Usage %** 显示限额的已用百分比。**Change** 显示每个时间段内上升了多少个百分点，时间段的长度取决于所选时段。将鼠标移到图表上，或聚焦图表后按方向键，即可查看准确的本地时间。

- 每五分钟保留一个读数。它来自平时的刷新，因此没有额外的请求。
- 小工具在托盘中时仍会记录。Codex 和 Antigravity 在开启期间记录。应用或电脑关闭的时间保持空白。
- 读数保存在你的电脑上的 `%LOCALAPPDATA%\io.github.hanchanghun.claude-usage\usage-history-v1\` 中，约 90 天。其中不包含邮箱、登录信息、提示词或对话。
- 数值属于整个账号。共享账号的数值包含所有人的使用量，应用无法判断是谁使用的。请与自己的会话时间对照。
- 缺失的读数、限额重置、账号变更和应用重启会使曲线断开。**Observed rise** 只累加可比较读数之间的上升，因此不是总使用量。

## 本地 API 与 CLI

开启 **Settings → Local API (CLI & agents)** 后，你电脑上的脚本和智能体可以读取小工具显示的数值。默认关闭。开启期间，应用在 `http://127.0.0.1:47615` 应答；该端口被占用时改用其他空闲端口。实际使用的端口显示在开关下方，并写入 `%LOCALAPPDATA%\io.github.hanchanghun.claude-usage\local-api.json`。

| 端点 | 返回内容 |
|---|---|
| `GET /v1/usage` | 每个服务的状态、套餐、距上次更新的时间和限额（`used_percent`、`resets_at`、`resets_in_seconds`）。`?refresh=1` 会先重新读取所有服务。 |
| `GET /v1/recommend` | 根据偏好顺序和已用百分比上限，返回接下来使用的服务。 |
| `GET /v1/health` | 应用是否在运行，以及应用版本。 |

不带 `refresh` 的请求返回小工具上次读取的数值，`age_seconds` 表示这些数值是多久以前的。Codex 和 Antigravity 只有在开启时才有数值。

`providers.codex` 始终是 Personal 账号，`/v1/recommend` 也使用它。`codex_accounts` 包含所有已设置的账号，键为 `personal` 或各自的 `id`，字段相同，但不含名称、邮箱、登录信息和文件夹。账号被关闭、移除、退出登录、更改或读取出错后，不会保留旧的数值。

已安装的 `claude-usage-app.exe` 同时也是该 API 的命令行客户端。安装程序不会把它加入 `PATH`，请使用完整路径。在 PowerShell 中：

```powershell
& "$env:LOCALAPPDATA\Claude Usage\claude-usage-app.exe" usage | Out-String
```

因为这是带窗口的程序，PowerShell 只有在输出进入管道或变量时才会等待。会捕获输出的脚本和智能体不需要特别处理，Git Bash 也一样。省略路径后的命令：

```bash
claude-usage-app usage                 # 便于阅读的摘要
claude-usage-app usage --json --refresh
claude-usage-app recommend --prefer claude,codex --max-used 90 --max-used-codex 80 --claude-model opus
claude-usage-app help
```

`recommend` 按 `--prefer` 的顺序（默认 `claude,codex`）查看，输出第一个未达到上限的服务。上限是 `--max-used`（默认 90），也可以用 `--max-used-claude`、`--max-used-codex` 和 `--max-used-antigravity` 为单个服务设置。数值未知的服务（已关闭、已退出登录，或数据早于 `--max-age` 秒，默认 600）不会被跳过。如果选中的正是这样的服务，JSON 应答中会有 `"confident": false`。使用 `--claude-model opus` 时，忽略其他 Claude 模型的每周限额；会话限额和所有模型的每周限额始终计入。不使用 `--json` 时，原因输出到 stderr。

| 退出码 | 含义 |
|---|---|
| `0` | 完成。对于 `recommend`，表示已选出服务。 |
| `1` | 参数错误或其他错误。 |
| `2` | 小工具未运行，或本地 API 未开启。 |
| `3` | 仅用于 `recommend`：列表中的所有服务都已达到上限。JSON 应答中的 `retry_at` 给出最早恢复可用的时间。 |

服务器只监听 127.0.0.1，只接受 `GET`。它拒绝 `Host` 不是回环地址的请求（DNS 重绑定）和来自网页的请求（`Origin`、跨站 `Sec-Fetch-Site`），不发送 CORS 头，也从不返回邮箱。`refresh` 最多每 15 秒生效一次。

## 隐私

- claude.ai 的登录状态属于应用自己的登录窗口，由 WebView2 保存在你的电脑上。每次刷新时，应用读取该窗口的 Cookie，并且只发送给 claude.ai。
- 每次刷新都会请求 `/api/organizations/<org>/usage`；`/api/account`（邮箱和套餐）大约每小时请求一次；只有还不知道所属组织时才请求 `/api/organizations`。隐藏的登录窗口会加载普通的 claude.ai 页面。
- 此外只访问 GitHub Releases（更新）和 Google Fonts（小工具的字体）。不收集任何使用统计。
- Codex 和 Antigravity 的行通过运行已安装的 `codex` 和 `agy` 读取，由这两个程序自行连接 OpenAI 和 Google。小工具不读取它们的登录信息，只检查 Codex 登录文件是否存在以及是否有变化。
- 账号邮箱和套餐显示在设置中，只保存在内存里，不写入磁盘。
- 使用量历史只保存在你的电脑上，不包含邮箱。
- 本地 API 默认关闭，只监听 127.0.0.1，从不返回邮箱。

## 工作原理

claude.ai 有一个内部接口，用于它自己页面上的使用量显示：

```
GET https://claude.ai/api/organizations/<org_id>/usage
```

它只在带有已登录会话的 Cookie 时才会应答。因此应用中有一个打开 claude.ai 的隐藏 WebView2 窗口，你也在这个窗口中登录。每次刷新时，应用的 Rust 部分会：

1. 读取该窗口的 Cookie（`cookies_for_url`）。
2. 确定组织：先用 `lastActiveOrg` Cookie，没有时用上次成功的值，再没有时用 `GET /api/organizations`。
3. 使用这些 Cookie 请求使用量（`reqwest`）。
4. 通过 Tauri 事件把各行发送给小工具。

会话过期后，连续三次检查失败时小工具会显示登录按钮，手动刷新时则立即显示。连续三次检查失败后，登录窗口也会自动打开，最多每 6 小时一次。网络错误和质询页面不计入。

应用使用 Tauri 2、Rust、Windows 自带的 WebView2 和不带框架的 JavaScript 编写。

## 从源码构建

需要 Rust 1.95 或更高版本、Node 20 或更高版本，以及带有**使用 C++ 的桌面开发**工作负载的 Visual Studio Build Tools 2022。

```bash
git clone https://github.com/HanChangHun/claude-usage
cd claude-usage/app
npm install
npm run tauri dev          # 开发模式
npm run tauri build        # 发布安装程序 (src-tauri/target/release/bundle/nsis/)
```

### 签名发布版本

```powershell
# 一次性设置
cp app/.env.example app/.env   # 然后编辑 app/.env，填入你的密钥路径和密码

# 每次发布（先更新版本号，5 个文件见 CLAUDE.md）
cd app
.\release.ps1 -Notes "本次发布的变更内容"
```

`release.ps1` 读取 `app/.env`（已被 Git 忽略），运行 `tauri build`，把签名后的安装程序 `.exe` 及其 `.sig` 复制到 `app/installers/`，并生成包含签名的 `app/installers/latest.json`。请把这三个文件都上传到该版本的 GitHub release。完整步骤见 [CLAUDE.md](../CLAUDE.md#releasing)。

## 许可证

MIT © 2026 Han Changhun
