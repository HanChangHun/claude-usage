# Claude Usage

[English](../README.md) | [한국어](README.ko.md) | [简体中文](README.zh-CN.md)

<div align="center">

<img src="../assets/favicon-512.png" width="180" alt="Claude Usage 아이콘">

[![Windows](https://img.shields.io/badge/Windows-10%2B-blue?style=for-the-badge)](https://www.microsoft.com/windows)
[![Tauri](https://img.shields.io/badge/Tauri-2-FFC131?style=for-the-badge)](https://tauri.app)
[![Rust](https://img.shields.io/badge/Rust-1.95%2B-orange?style=for-the-badge)](https://www.rust-lang.org)
[![License](https://img.shields.io/badge/License-MIT-purple?style=for-the-badge)](../LICENSE)
[![Release](https://img.shields.io/github/v/release/HanChangHun/claude-usage?style=for-the-badge)](https://github.com/HanChangHun/claude-usage/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/HanChangHun/claude-usage/total?style=for-the-badge)](https://github.com/HanChangHun/claude-usage/releases)

**실시간 Claude.ai 사용량 — Windows 데스크톱에 고정.**

이 위젯이 사용량 확인 몇 번을 덜어줬다면, GitHub 스타 하나가 다른 Claude 사용자들이 발견하는 데 도움이 됩니다.

[기능](#-기능) • [설치](#설치-windows) • [로그인](#이메일로-로그인) • [동작 원리](#-동작-원리) • [개인정보](#-개인정보--보안) • [빌드](#-소스에서-빌드)

</div>

---

<img src="../assets/screenshot-desktop.png" width="440" alt="예시 값을 넣은 위젯. Claude 한도 세 개, Codex 한도 두 개, Gemini 한도 두 개의 사용률과 막대, 초기화까지 남은 시간을 보여 준다">

## ✨ 기능

### 🎯 핵심

- **📊 실시간 사용량 표시** — claude.ai가 알려주는 모든 한도를 한눈에: 세션(5시간), 전체 모델 주간, 모델별 주간 한도(Opus, Sonnet, Fable 등 — 새 모델도 자동으로 표시). 추가 사용량 잔량 포함.
- **⏱️ 자동 새로고침** — 백그라운드 루프가 매분(설정에서 2분·5분으로 변경 가능) 사용량을 폴링하고, 각 한도 옆에 리셋 카운트다운을 표시합니다.
- **🪟 440×420 컴팩트 윈도우** — 데스크톱을 차지하지 않는 깔끔한 다크 위젯. 창 크기와 위치를 기억해 다음 실행 때 그대로 열려요. 최소 300×180까지 줄일 수 있으며 작은 높이에서는 행 간격을 좁힙니다.
- **🎯 시스템 트레이** — 좌클릭으로 윈도우, 우클릭으로 메뉴. 창을 닫으면 종료되지 않고 트레이로 숨어요. 이미 실행 중일 때 다시 실행하면 새로 켜지지 않고 기존 창이 앞으로 와요.
- 위젯은 **Alt+Tab 목록과 작업표시줄에서 숨깁니다**. 닫기·최소화 후 트레이 아이콘을 클릭하거나 앱을 다시 실행하면 기존 창을 엽니다. FancyZones로 창을 배치할 수 있으며 다음 실행 때 창 크기와 위치를 복원합니다. 로그인 창은 기존처럼 표시됩니다.
- **📌 항상 위에 표시** — 타이틀바의 핀 버튼으로 위젯을 다른 창 위에 고정해요. 다음 실행 때도 고정 상태가 유지돼요.
- **📦 작은 설치 파일** — 약 3.5 MB입니다.

### ⚙️ 설정 패널

오른쪽 상단 톱니바퀴 아이콘:

- **Show Fable weekly** 토글로 Claude의 Fable 주간 한도 행을 켜고 끕니다. 기본값은 켜짐입니다.
- **🧪 Combine 5h and weekly rows (실험 기능)** 토글을 켜면 서비스마다 5시간 한도와 주간 한도를 한 행으로 합치고, 막대 두 개를 위(5h)와 아래(7d)로 나란히 보여 줍니다. 기본값은 꺼짐입니다.
- **🚀 Start with Windows** — Windows에 로그인하면 위젯을 시작합니다.
- **⏱️ Refresh every** — Claude·Codex·Antigravity 갱신 주기를 1분(기본값), 2분, 5분 중에서 고릅니다. 사용량 기록은 8분 이내의 두 기록만 비교하므로 더 긴 주기는 두지 않았습니다.
- **🔓 claude.ai 로그아웃** — 임베디드 웹뷰 세션을 비우고 다시 로그인 화면을 띄웁니다.
- **🔄 업데이트 확인** — 수동 트리거; 평소엔 시작 시와 하루 한 번 자동으로 체크합니다.
- **☕ Ko-fi 후원** — 이 위젯이 시간을 아껴줬다면 [커피 한 잔](https://ko-fi.com/edgetpu)이 유지보수에 힘이 됩니다.

### 사용량 기록

하단 막대 왼쪽의 작은 세 막대 아이콘을 누르면 별도 창에서 Claude·Codex·Antigravity 사용률 기록을
확인할 수 있습니다. 평소의 새로고침 결과에서 5분마다 한 번씩 저장하며 추가 API
요청은 하지 않습니다. 6시간부터 90일까지의 기간이나, From·To 칸 또는 차트를 끌어서
고른 기간(최대 90일)과 한도를 선택할 수 있습니다. **Usage %**는 사용률을, **Change**는 구간별 증가량(%p)을 보여 줍니다.
구간 길이는 선택한 기간에 따라 달라집니다. 그래프에 마우스를 올리거나, 그래프를 선택한 뒤 방향키를 눌러 정확한 시각을 확인합니다.

앱이 트레이에 있어도 기록하며, 종료 후 다시 실행해도 기록이 남습니다. PC나 앱이
꺼진 시간은 채우지 않습니다. Codex와 Antigravity 기록은 설정의 “Show Codex usage”와 “Show Antigravity usage”를 따릅니다.
공용 계정의 다른 사람 사용량도 포함되므로 본인 세션 시각과 비교해서 확인해야 하며,
개인별 기여도를 자동으로 구분하지는 않습니다. 리셋·누락·계정 전환·앱 재시작 구간은
연결하지 않습니다. 기록은 설치 후부터 시작하며 로컬에 약 90일 동안 보관합니다.

### 업데이트

앱은 시작할 때와 하루에 한 번 GitHub Releases에서 새 버전을 확인합니다. 새 버전이 있으면 창 위쪽에 **Install & restart** 버튼이 나타납니다. 버튼을 누르기 전에는 아무것도 내려받거나 설치하지 않습니다. 누르면 내려받은 파일의 서명을 확인한 뒤 설치하며, 관리자 권한은 필요 없습니다.

---

## 설치 (Windows)

> **v0.4.5 이하(MSI)에서 올라오시나요?** 예전 MSI는 별개의 시스템 전체 설치라서, **앱 및 기능**에서 *Claude Usage*를 한 번 제거한 뒤 새 설치 파일을 실행하세요. 로그인, 설정, 창 위치는 그대로 유지돼요.

1. [Releases](https://github.com/HanChangHun/claude-usage/releases/latest)에서 최신 **설치 파일(setup .exe)** 다운로드.
2. 더블클릭 → **추가 정보 → 실행**을 누르세요 (코드 사이닝 안 된 바이너리라 Windows SmartScreen이 경고합니다).
3. 위젯이 열립니다. 창을 닫았다면 시스템 트레이의 아이콘을 누르세요.

### 이메일로 로그인

**Google로 가입하셨나요?** Claude 계정에 등록된 이메일 주소를 그대로 사용하세요. 위젯의 로그인 창에서는 [Google 로그인을 지원하지 않습니다](https://github.com/HanChangHun/claude-usage/issues/3#issuecomment-7731637235).

1. 로그인 창이 열리지 않았다면 위젯에서 **Sign in to claude.ai**를 누릅니다.
2. **Continue with email**을 선택하고 Claude의 안내에 따라 로그인합니다.
3. 위젯으로 돌아와 사용량을 확인합니다.

![이메일 로그인 순서와 예시 사용량을 보여 주는 애니메이션](../assets/claude-sign-in.gif)

---

## 🔧 동작 원리

Claude.ai 내부에는 자체 사이드바 위젯이 쓰는 사용량 엔드포인트가 있습니다:

```
GET https://claude.ai/api/organizations/<org_id>/usage
```

이 엔드포인트는 로그인된 claude.ai 세션의 쿠키가 있어야 답합니다. 데스크톱 앱은 claude.ai를 가리키는 **숨겨진 WebView2 윈도우**를 임베드합니다 — 처음 로그인도 여기서 일어나죠. 앱 안의 Rust 루프가:

1. 갱신할 때마다(기본 1분) 임베디드 웹뷰에서 쿠키를 읽고 (`Webview::cookies_for_url`),
2. org ID를 결정하고 (`lastActiveOrg` 쿠키 → 마지막으로 유효했던 값 → 쿠키가 없거나 낡았을 땐 same-origin `GET /api/organizations`로 탐색),
3. 모든 세션 쿠키를 붙여 `reqwest`로 `/usage` 엔드포인트를 호출하고,
4. 한도를 Tauri 이벤트로 보내고,
5. 메인 윈도우가 구독해서 위젯을 다시 렌더링합니다.

세션이 정말 만료되면 (연속 3회 인증 실패 — 일시적 오류나 챌린지 페이지는 세지 않음) 임베디드 웹뷰가 표시돼서 다시 로그인할 수 있습니다. 자동 표시는 최대 6시간에 한 번이며, 그동안에도 위젯에는 항상 로그인 버튼이 보입니다.

**스택**: Tauri 2 + Rust + WebView2 (시스템) + 가벼운 vanilla-JS 프론트엔드.

---

## 🔒 개인정보 & 보안

- claude.ai 로그인은 앱의 로그인 창에 속하며 WebView2가 PC에 보관합니다. 앱은 갱신할 때마다 이 창의 쿠키를 읽어 claude.ai에만 보냅니다.
- 갱신할 때마다 `/api/organizations/<org>/usage`를 요청합니다. 이메일과 요금제를 알려 주는 `/api/account`는 약 한 시간에 한 번, `/api/organizations`는 조직을 아직 모를 때만 요청합니다. 숨겨진 로그인 창은 일반 claude.ai 페이지를 불러옵니다.
- 그 밖에는 업데이트를 위해 GitHub Releases에, 글꼴을 위해 Google Fonts에 접속합니다. 사용 통계는 수집하지 않습니다.
- Codex와 Antigravity 행은 설치된 `codex`와 `agy`를 실행해 읽고, 두 프로그램이 직접 OpenAI와 Google에 접속합니다. 위젯은 두 프로그램의 로그인 정보를 읽지 않으며, Codex 로그인 파일이 있는지와 바뀌었는지만 확인합니다.
- 계정 이메일과 요금제는 설정에만 표시하며, 메모리에만 두고 디스크에 저장하지 않습니다.
- 사용량 기록은 PC에만 저장하며 이메일을 담지 않습니다.
- Local API는 기본으로 꺼져 있고, 127.0.0.1에서만 접속을 받으며, 이메일을 내보내지 않습니다.

---

## 🛠 소스에서 빌드

```bash
git clone https://github.com/HanChangHun/claude-usage
cd claude-usage/app
npm install
npm run tauri dev          # 개발 모드
npm run tauri build        # 릴리스 설치 파일 (src-tauri/target/release/bundle/nsis/)
```

Rust 1.95+, Node 20+, Visual Studio Build Tools 2022의 **C++를 사용한 데스크톱 개발** 워크로드가 필요합니다.

### 서명된 릴리스 만들기

```powershell
# 최초 1회 설정
cp app/.env.example app/.env   # app/.env를 열어 키 경로와 비밀번호 입력

# 릴리스 때마다 (버전 범프 후 — CLAUDE.md의 5개 파일 참조)
cd app
.\release.ps1 -Notes "이번 릴리스 변경 사항"
```

`release.ps1`은 `app/.env`(gitignored)를 읽어 `tauri build`를 실행하고, 서명된 설치 파일 `.exe` + `.sig`를 `app/installers/`에 복사한 뒤 `app/installers/latest.json`까지 자동 생성합니다(서명 포함). 설치 파일 `.exe`, `.sig`, `latest.json` 세 파일을 해당 버전 태그의 GitHub 릴리스에 업로드하세요. 전체 단계는 [CLAUDE.md](../CLAUDE.md#releasing) 참조.

---

## 📝 라이선스

MIT © 2026 Han Changhun

## Codex 한도 추가 기능

**설정 → Show Codex usage**를 켜면 Codex 주간 사용률과 초기화까지
남은 시간이 나타납니다. Plus처럼 5시간 세션 한도가 함께 보고되는 요금제에서는
**Codex session (5h)** 행이 주간 행 위에 자동으로 추가되고, 세션 한도가 없는
요금제에서는 주간 행만 표시됩니다. 설정은 저장되며, 기능을 끄면 Codex 조회가 멈춥니다.
Claude와 Codex는 같은 백그라운드 신호로 설정한 주기마다 갱신합니다. 상단 새로고침과
트레이의 Refresh now도 두 서비스를 함께 갱신합니다. Codex는 정상 상태에서
사용률 막대만 표시하고, 연결에 문제가 있을 때만 안내를 표시합니다.

Codex CLI를 설치하고 `codex login`으로 ChatGPT 계정에 로그인해 주세요.
기존 CLI 로그인은 그대로 사용하므로 위젯에서 웹사이트에 다시 로그인하거나
API 키를 입력할 필요가 없습니다. API 키 로그인만으로는 구독 한도를 조회할
수 없습니다. Desktop 로그인은 CLI에서 해당 인증을 사용할 수 있을 때 재사용합니다.
로그인이 만료되면 CLI에서 다시 로그인한 뒤 상단 새로고침을 눌러 주세요.

위젯은 ChatGPT 계정을 개수 제한 없이 표시합니다. **Personal**과 직접 추가한 다른 계정입니다.
각 계정은 T3 Code처럼 로그인 정보가 들어 있는 Codex 홈 폴더(`CODEX_HOME`)를 읽습니다.
**설정 → Show Codex usage** 아래에서 폴더를 입력하거나 **Browse…**로 고르고, 행 이름을
정해 주세요(예: `Codex Team`이면 행이 `Codex Team weekly`로 표시됩니다). **Add account**로
계정을 아래에 하나 더 추가하고, **Remove**로 뺄 수 있습니다.

- **Personal**은 항상 표시됩니다. 폴더를 비워 두면 기본 Codex 로그인(`~\.codex`,
  Codex CLI와 Codex 데스크톱 앱이 함께 쓰는 폴더)을 읽습니다. 데스크톱 앱에서 다른
  계정으로 로그인해도 이 행이 바뀌지 않게 하려면 별도 폴더를 지정해 주세요.
- **다른 계정**은 목록 순서대로 표시되며, 폴더가 비어 있으면 꺼져 있습니다.

경로 앞의 `~`는 사용자 폴더를 뜻합니다. 각 폴더에는 Codex 로그인이 이미 있어야 합니다.
새로 만들려면 Codex가 폴더를 만들지 않으므로 폴더를 먼저 만들고, `CODEX_HOME`을 그
폴더로 지정한 뒤 `codex login`을 실행해 주세요(PowerShell:
`mkdir $HOME\.codex-team; $env:CODEX_HOME="$HOME\.codex-team"; codex login`). 모든 계정은
같은 갱신 주기에 차례로 갱신되고, 설정에는 계정마다 요금제와 이메일이 나타납니다.
사용량 기록은 계정마다 따로 남고, 기록 창에서 계정별 버튼으로 나눠 볼 수 있습니다.
Local API의 `providers.codex`는 Personal 계정을 가리키며, 설정한 모든 계정의 사용량은
`codex_accounts`에서 조회할 수 있습니다.

Codex 표시 여부와 계정 설정은
`%APPDATA%\io.github.hanchanghun.claude-usage\codex-accounts.json`에 저장되므로,
설정 화면을 열지 않고 스크립트로도 지정할 수 있습니다. 파일을 고치면 다음 갱신 때
반영되고, JSON 형식이 잘못되면 설정 화면에 오류를 표시하고 이전 설정을 유지합니다.
`enabled`가 없으면 표시 여부는 바꾸지 않고, `label`이 비어 있으면 기본 이름을 씁니다.
`others`의 각 항목에는 사용량 기록을 구분하는 `id`가 있고, `id`가 없으면 폴더 경로로 정합니다.
v0.7~v0.11의 `team` 칸은 첫 번째 다른 계정이 되며 기존 기록을 그대로 이어 갑니다.
v0.6.x의 `accounts` 목록은 다음 실행 때 옮겨지며, 이름에 "personal"이 들어간 계정은
Personal로, 나머지는 순서대로 다른 계정으로 들어갑니다.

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

공식 `codex app-server`의 `account/rateLimits/read`를 사용합니다. 모델 작업이나
대화 기록 조회 없이 한도만 읽으며, 무료 한도 초기화 크레딧을 사용하지 않습니다.
표준 npm 설치 경로와 PATH에서 실행 파일을 찾습니다. 별도 설치 경로를 쓰시면
`CODEX_USAGE_CLI` 환경 변수에 네이티브 `codex.exe` 경로를 지정해 주세요.

계정 이메일과 요금제는 설정 버튼을 눌렀을 때만 표시됩니다. Claude는 이 위젯에 로그인한 claude.ai 계정을, Codex는 Codex CLI에 로그인한 ChatGPT 계정을 사용합니다. Claude 계정 정보는 약 한 시간마다, Codex 계정 정보는 사용량과 함께 새로 고침되며 디스크에 저장하지 않습니다.

## Antigravity 한도 추가 기능

**설정 → Show Antigravity usage**를 켜면 Antigravity(`agy`)의 **Gemini session (5h)**과 **Gemini weekly** 사용률, 초기화 카운트다운이 Claude, Codex와 같은 형식으로 표시됩니다. 별도의 Claude/GPT 모델 풀은 생략합니다. 기본값은 꺼짐이며, 끄면 표시된 행을 지우고 `agy` 실행을 멈춥니다.

Antigravity CLI(`agy`)를 설치하고 Google 계정으로 한 번 로그인해 두면 됩니다. 위젯은 수정하지 않은 공식 CLI를 헤드리스 모드로 실행합니다(`AGY_CLI_DISABLE_AUTO_UPDATE=true`, `agy --print /usage --output-format json`, 제한 시간 30초). 이 명령은 모델 턴과 토큰을 쓰지 않고 로컬에서 답합니다. 위젯은 `agy`의 자격 증명을 읽지 않고, 한도를 Google에 직접 묻지도 않습니다. 실행 파일은 `PATH`와 기본 로컬 설치 경로(`%LOCALAPPDATA%\agy\bin\agy.exe` 등)에서 자동으로 찾으며, 별도 경로는 `ANTIGRAVITY_USAGE_CLI` 환경 변수로 지정합니다.

`agy`는 드물게 실행됩니다. 백그라운드 갱신은 마지막 조회 결과를 5분 동안 재사용하고, 상단 새로고침 버튼, 트레이의 Refresh now, 로컬 API의 `refresh`도 30초에 한 번까지만 실행합니다. 로그인 오류가 나면 직접 새로 고칠 때까지 백그라운드 갱신은 `agy`를 실행하지 않습니다. `/usage`가 모델 턴으로 처리되면 위젯을 다시 시작할 때까지 `agy` 실행을 멈춥니다.

0.5.1~0.7.x에서는 당시 Antigravity FAQ가 개인 플랜에서 제3자 앱이 헤드리스 `agy -p`를 감싸 쓰는 것을 지원하지 않는다고 적고 있어 이 기능을 뺐습니다. 2026-12-01에 Google이 [Antigravity 추가 약관](https://antigravity.google/terms) 6항과 [FAQ](https://antigravity.google/docs/faq)를 고쳐, 수정하지 않은 실행 환경을 지원 인터페이스(헤드리스 CLI 포함)로 실행하는 것을 허용한다고 명시했습니다. OAuth 토큰을 다른 소프트웨어에서 쓰는 것, 내부 API 호출, 계정 공유는 여전히 금지입니다.

## 로컬 API와 CLI (스크립트·에이전트용)

**설정 → Local API (CLI & agents)**를 켜면 위젯에 보이는 사용량을 로컬 도구가 그대로 읽을 수 있습니다. 기본값은 꺼짐입니다. 켜져 있는 동안 앱이 `http://127.0.0.1:47615`에서 읽기 전용 JSON API를 제공합니다. 이 포트를 쓸 수 없으면 빈 포트를 사용하며, 실제 포트는 토글 아래와 `%LOCALAPPDATA%\io.github.hanchanghun.claude-usage\local-api.json`에 표시됩니다.

| 엔드포인트 | 내용 |
|---|---|
| `GET /v1/usage` | 서비스별 상태, 요금제, 갱신 경과 시간, 한도 창(`used_percent`, `resets_at`, `resets_in_seconds`). `?refresh=1`이면 먼저 모두 다시 읽습니다. |
| `GET /v1/recommend` | 선호 순서와 사용률 상한으로 다음에 쓸 서비스를 고릅니다. |
| `GET /v1/health` | 동작 여부와 앱 버전. |

설치된 `claude-usage-app.exe`는 이 API의 CLI로도 동작합니다. 설치 파일은 이 프로그램을 `PATH`에 등록하지 않으므로 전체 경로로 실행하세요. PowerShell에서는 다음과 같습니다.

```powershell
& "$env:LOCALAPPDATA\Claude Usage\claude-usage-app.exe" usage | Out-String
```

아래 명령은 경로를 줄여 적었습니다.

```bash
claude-usage-app usage                 # 사람이 읽는 요약
claude-usage-app usage --json --refresh
claude-usage-app recommend --prefer claude,codex --max-used 90 --max-used-codex 80 --claude-model opus
claude-usage-app help
```

`recommend`는 `--prefer` 순서(기본 `claude,codex`)대로 보면서 상한(`--max-used`, 기본 90, 서비스별로 `--max-used-claude|codex|antigravity`) **이상이 아닌** 첫 서비스를 고릅니다. 사용량을 알 수 없는 서비스(추적 꺼짐, 로그아웃, `--max-age`초보다 오래된 값, 기본 600초)는 순서를 유지하되 `"confident": false`로 알려 줍니다. `--claude-model opus`를 주면 다른 모델의 Claude 모델별 주간 한도는 무시하고, 세션과 전체 모델 주간 한도는 항상 반영합니다. 기본 출력은 stdout에 서비스 이름, stderr에 이유입니다. 종료 코드는 `0` 선택됨, `1` 잘못된 인자 또는 그 밖의 오류, `2` 위젯 미실행 또는 API 꺼짐, `3` 모든 후보가 상한 도달(`retry_at`에 가장 빠른 초기화 시각)입니다.

CLI는 GUI 실행 파일에 들어 있으므로 출력이 캡처되는 환경(스크립트, 에이전트, Git Bash)에서 쓰는 것이 좋습니다. 대화형 PowerShell은 위의 `| Out-String`처럼 파이프로 넘길 때만 출력을 기다립니다.

보안: 127.0.0.1에만 바인딩하고, `GET`만 받으며, `Host`가 루프백이 아닌 요청(DNS 리바인딩)과 브라우저 요청(`Origin`, 교차 사이트 `Sec-Fetch-Site`)을 거부합니다. CORS 헤더를 보내지 않고, 계정 이메일을 포함하지 않으며, `refresh`는 15초에 한 번으로 제한합니다. Codex와 Antigravity 값은 각 토글이 켜져 있을 때만 포함됩니다.
