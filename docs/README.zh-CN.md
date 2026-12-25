# Claude Usage

[English](../README.md) | [한국어](README.ko.md) | [简体中文](README.zh-CN.md)

<div align="center">

<img src="../assets/favicon-512.png" width="180" alt="Claude Usage 图标">

[![Windows](https://img.shields.io/badge/Windows-10%2B-blue?style=for-the-badge)](https://www.microsoft.com/windows)
[![Tauri](https://img.shields.io/badge/Tauri-2-FFC131?style=for-the-badge)](https://tauri.app)
[![Rust](https://img.shields.io/badge/Rust-1.95%2B-orange?style=for-the-badge)](https://www.rust-lang.org)
[![License](https://img.shields.io/badge/License-MIT-purple?style=for-the-badge)](../LICENSE)
[![Release](https://img.shields.io/github/v/release/HanChangHun/claude-usage?style=for-the-badge)](https://github.com/HanChangHun/claude-usage/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/HanChangHun/claude-usage/total?style=for-the-badge)](https://github.com/HanChangHun/claude-usage/releases)

**实时显示 Claude.ai 配额 — 常驻 Windows 桌面。**

如果它帮你省下了几次配额查询,欢迎点个 GitHub Star,让更多 Claude 用户发现它。

[功能](#-功能) • [安装](#安装-windows) • [登录](#使用邮箱登录) • [工作原理](#-工作原理) • [隐私](#-隐私与安全) • [构建](#-从源码构建)

</div>

---

<img src="../assets/screenshot-desktop.png" width="440" alt="填入示例数值的小工具：三个 Claude 限额、两个 Codex 限额和两个 Gemini 限额的已用百分比、进度条和距重置的时间">

## ✨ 功能

### 🎯 核心

- **📊 实时配额显示** — 一眼掌握 claude.ai 报告的所有限额：会话(5 小时)、全模型每周限额、按模型的每周限额(Opus、Sonnet、Fable 等 — 新模型自动显示),以及额外使用量余额。
- **⏱️ 自动刷新** — 后台循环每分钟轮询一次配额（可在设置中改为 2 或 5 分钟）,每个限额旁边显示重置倒计时。
- **🪟 紧凑的 440×420 窗口** — 简洁的深色小工具,不会占据桌面空间。会记住窗口大小和位置,下次启动时原样打开。窗口最小可缩至 300×180,较矮窗口会使用更紧凑的行间距。
- **🎯 系统托盘** — 左键点击打开窗口,右键点击显示菜单。关闭窗口时隐藏到托盘,程序不退出。再次启动时不会新开一份,只会把已打开的窗口带到前台。
- 小工具不出现在 **Alt+Tab 和任务栏** 中。关闭或最小化后,单击系统托盘图标或再次启动应用即可恢复窗口。支持使用 FancyZones 布局,下次启动时恢复窗口大小和位置。登录窗口保持原样。
- **📌 置顶显示** — 用标题栏的图钉按钮把小工具固定在其他窗口之上,下次启动时仍保持置顶。
- **📦 安装包小** — 约 3.5 MB。

### ⚙️ 设置面板

右上角齿轮图标:

- **Show Fable weekly** 开关用于显示或隐藏 Claude 的 Fable 每周限额行，默认开启。
- **🧪 Combine 5h and weekly rows（实验功能）** 开启后，每个服务的 5 小时限额与每周限额合并为一行，上下两条进度条分别对应 5h 与 7d，默认关闭。
- **🚀 Start with Windows** — 登录 Windows 时启动小工具。
- **⏱️ Refresh every** — 将 Claude、Codex 和 Antigravity 的刷新间隔设为 1 分钟（默认）、2 分钟或 5 分钟。使用量历史只比较相隔 8 分钟以内的记录，因此不提供更长的间隔。
- **🔓 退出 claude.ai** — 清除内嵌 WebView 会话,重新提示登录。
- **🔄 检查更新** — 手动触发;否则在启动时和每天自动检查一次。
- **☕ Ko-fi 赞助** — 如果这个小工具帮你省了时间,欢迎[请开发者喝杯咖啡](https://ko-fi.com/edgetpu)。

### 使用量历史

点击底栏左侧的小型三条柱线图标，在独立窗口中查看 Claude、Codex（每个账号单独一个按钮）和 Antigravity 配额历史。
每五分钟保存一次已有刷新结果，不增加 API 请求。可选择 6 小时到 90 天的预设范围，也可以填写 From 和 To 或在图表上拖动，选择最长 90 天的任意时段。
**Usage %** 显示使用率，**Change** 显示每个时间段内使用率增加了多少个百分点。时间段的长度会随所选范围自动调整。
将鼠标移到图表上，或聚焦图表后按方向键，即可查看准确的本地时间。

应用在托盘中时仍会记录，重启后记录保留。应用或电脑关闭期间不补数据。
Codex 与 Antigravity 记录分别遵循“Show Codex usage”和“Show Antigravity usage”设置。共享账号的数据包含所有人的使用量，
需要与自己的会话时间对照，无法自动判断使用者。缺失记录、配额重置、账号切换
和应用重启会使曲线断开。历史从安装后的第一次读数开始，在本地保存约 90 天。

### 更新

应用在启动时以及每天检查一次 GitHub Releases。有新版本时，窗口顶部会出现 **Install & restart** 按钮。点击之前不会下载或安装任何内容；点击后先验证下载文件的签名，再安装更新，无需管理员权限。

---

## 安装 (Windows)

> **从 v0.4.5 或更早的 MSI 版本升级?** 旧的 MSI 是单独的全机安装:请先在**应用和功能**中卸载一次 *Claude Usage*,再运行新的安装程序。登录状态、设置和窗口位置都会保留。

1. 从 [Releases](https://github.com/HanChangHun/claude-usage/releases/latest) 下载最新的 **安装程序(setup .exe)**。
2. 双击 → **更多信息 → 仍要运行**(由于二进制文件未代码签名,Windows SmartScreen 会发出警告)。
3. 小工具会自动打开。如果关闭了窗口，点击系统托盘图标即可再次打开。

### 使用邮箱登录

**通过 Google 注册了 Claude？** 请使用与 Claude 账号关联的同一个邮箱地址。小工具的登录窗口[不支持 Google 登录](https://github.com/HanChangHun/claude-usage/issues/3#issuecomment-7731637235)。

1. 如果登录窗口尚未打开，在小工具中点击 **Sign in to claude.ai**。
2. 选择 **Continue with email**，按 Claude 的提示完成登录。
3. 返回小工具查看使用量。

![使用邮箱登录的步骤和示例用量](../assets/claude-sign-in.gif)

---

## 🔧 工作原理

Claude.ai 内部有一个用于其侧边栏配额小工具的接口:

```
GET https://claude.ai/api/organizations/<org_id>/usage
```

它只在带有已登录 claude.ai 会话的 Cookie 时才会应答。桌面应用内嵌了一个**隐藏的 WebView2 窗口**指向 claude.ai — 你也在这里完成一次性登录。应用内的 Rust 循环:

1. 每次刷新时（默认每分钟）从内嵌 WebView 读取 Cookie(`Webview::cookies_for_url`),
2. 解析 org ID(`lastActiveOrg` Cookie → 最近一次有效值 → Cookie 缺失或失效时通过同源 `GET /api/organizations` 发现),
3. 使用 `reqwest` 调用 `/usage` 端点,附带所有会话 Cookie,
4. 通过 Tauri 事件发送限额,
5. 主窗口订阅事件并重新渲染小工具。

如果会话真正过期(连续三次认证失败 — 瞬时故障和挑战页面不计入),应用会显示内嵌 WebView 让你重新登录,且最多每 6 小时自动弹出一次;期间小工具上始终有登录按钮。

**技术栈**:Tauri 2 + Rust + WebView2 (系统) + 轻量级原生 JS 前端。

---

## 🔒 隐私与安全

- claude.ai 的登录状态属于应用自己的登录窗口，由 WebView2 保存在你的电脑上。每次刷新时，应用读取该窗口的 Cookie，并且只发送给 claude.ai。
- 每次刷新都会请求 `/api/organizations/<org>/usage`；`/api/account`（邮箱和套餐）大约每小时请求一次；只有还不知道所属组织时才请求 `/api/organizations`。隐藏的登录窗口会加载普通的 claude.ai 页面。
- 此外只访问 GitHub Releases（更新）和 Google Fonts（小工具的字体）。不收集任何使用统计。
- Codex 和 Antigravity 的行通过运行已安装的 `codex` 和 `agy` 读取，由这两个程序自行连接 OpenAI 和 Google。小工具不读取它们的登录信息，只检查 Codex 登录文件是否存在以及是否有变化。
- 账号邮箱和套餐只显示在设置中，只保存在内存里，不写入磁盘。
- 使用量历史只保存在你的电脑上，不包含邮箱。
- 本地 API 默认关闭，只监听 127.0.0.1，从不返回邮箱。

---

## 🛠 从源码构建

```bash
git clone https://github.com/HanChangHun/claude-usage
cd claude-usage/app
npm install
npm run tauri dev          # 开发模式
npm run tauri build        # 发布安装程序 (src-tauri/target/release/bundle/nsis/)
```

需要 Rust 1.95+、Node 20+、Visual Studio Build Tools 2022 的 **使用 C++ 的桌面开发** 工作负载。

### 制作签名发布版本

```powershell
# 一次性设置
cp app/.env.example app/.env   # 然后编辑 app/.env 填入你的密钥路径和密码

# 每次发布(先更新版本号 — 参见 CLAUDE.md 中的 5 个文件)
cd app
.\release.ps1 -Notes "本次发布的变更内容"
```

`release.ps1` 读取 `app/.env`(已 gitignore),运行 `tauri build`,将签名后的安装程序 `.exe` + `.sig` 复制到 `app/installers/`,并自动生成 `app/installers/latest.json`(含签名)。将安装程序 `.exe`、`.sig` 和 `latest.json` 三个文件上传到对应版本标签的 GitHub release。完整步骤参见 [CLAUDE.md](../CLAUDE.md#releasing)。

---

## 📝 许可证

MIT © 2026 Han Changhun

## 可选 Antigravity 配额

开启 **Settings → Show Antigravity usage** 即可在小工具中显示 Antigravity (`agy`) 的 **Gemini session (5h)** 与 **Gemini weekly** 已用百分比和重置倒计时，忽略单独的 Claude/GPT 模型池。默认关闭，关闭后清除显示并停止运行 `agy`。

先安装 Antigravity CLI (`agy`) 并使用 Google 账号登录一次。小工具以无头模式运行未经修改的官方 CLI：`AGY_CLI_DISABLE_AUTO_UPDATE=true` 下调用 `agy --print /usage --output-format json`（30 秒超时，不消耗模型轮次或 Token），不读取 `agy` 凭据，也不直接向 Google 查询限额。如需自定义路径可设置环境变量 `ANTIGRAVITY_USAGE_CLI`。后台刷新在 5 分钟内复用上次结果，手动刷新、托盘 Refresh now 与本地 API 的 `refresh` 最多每 30 秒运行一次；登录失败后，后台刷新在手动刷新前不再运行 `agy`。

0.5.1–0.7.x 曾因当时的 Antigravity FAQ 称消费者方案不支持第三方应用封装无头 `agy -p` 而移除此功能。2026-12-01，Google 修改了 [Antigravity 附加条款](https://antigravity.google/terms) 第 6 条与 [FAQ](https://antigravity.google/docs/faq)，明确允许通过受支持的接口（包括无头 CLI）运行未经修改的 Antigravity；在其他软件中使用其 OAuth 令牌、调用内部 API、共享账号仍被禁止。

## 本地 API 与 CLI（供脚本和智能体使用）

在 **设置 → Local API (CLI & agents)** 中开启后（默认关闭），应用会在 `http://127.0.0.1:47615`（端口被占用时改用空闲端口，实际端口显示在开关下方并写入 `%LOCALAPPDATA%\io.github.hanchanghun.claude-usage\local-api.json`）提供只读 JSON API：`GET /v1/usage`（各服务的状态、套餐与限额窗口，`?refresh=1` 先重新读取）、`GET /v1/recommend`（按偏好顺序与用量上限选择下一个服务）、`GET /v1/health`。

已安装的 `claude-usage-app.exe` 同时也是该 API 的命令行客户端。安装程序不会把它加入 `PATH`，请使用完整路径，例如在 PowerShell 中：

```powershell
& "$env:LOCALAPPDATA\Claude Usage\claude-usage-app.exe" usage | Out-String
```

可用的命令（省略路径）：`claude-usage-app usage`、`claude-usage-app usage --json --refresh`、`claude-usage-app recommend --prefer claude,codex --max-used 90 --claude-model opus`、`claude-usage-app help`。退出码：`0` 已选出服务，`1` 参数错误或其他错误，`2` 应用未运行或 API 未开启，`3` 所有候选均已达上限。

服务仅绑定 127.0.0.1，只接受 `GET`，拒绝非回环 `Host`（DNS 重绑定）和浏览器请求，不发送 CORS 头，不包含账户邮箱，`refresh` 每 15 秒最多一次。
