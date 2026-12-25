# Claude Usage

[English](../README.md) | [한국어](README.ko.md) | [简体中文](README.zh-CN.md)

<div align="center">

<img src="../assets/favicon-512.png" width="180" alt="Claude Usage 아이콘">

[![Release](https://img.shields.io/github/v/release/HanChangHun/claude-usage?style=for-the-badge)](https://github.com/HanChangHun/claude-usage/releases/latest)
[![License](https://img.shields.io/badge/License-MIT-purple?style=for-the-badge)](../LICENSE)

claude.ai 한도를 얼마나 썼고 언제 초기화되는지 보여 주는 작은 Windows 위젯입니다. Codex와 Antigravity 한도는 설정에서 켤 수 있습니다.

이 위젯이 사용량 확인 몇 번을 덜어줬다면, GitHub 스타 하나가 다른 Claude 사용자들이 발견하는 데 도움이 됩니다.

[설치](#설치-windows) • [로그인](#이메일로-로그인) • [설정](#창과-설정) • [Codex](#codex) • [Antigravity](#antigravity) • [기록](#사용량-기록) • [Local API](#local-api와-cli) • [개인정보](#개인정보) • [빌드](#소스에서-빌드)

</div>

<img src="../assets/screenshot-desktop.png" width="440" alt="예시 값을 넣은 위젯: Claude 한도 세 개, Codex 한도 두 개, Gemini 한도 두 개의 사용률, 막대, 초기화까지 남은 시간">

## 설치 (Windows)

1. [Releases](https://github.com/HanChangHun/claude-usage/releases/latest)에서 최신 **setup .exe**를 내려받습니다. 크기는 약 3.5 MB입니다.
2. 파일을 더블클릭합니다. 코드 서명이 없는 파일이라 Windows SmartScreen이 알 수 없는 게시자라고 경고합니다. **추가 정보**를 누른 다음 **실행**을 누르세요.
3. 위젯이 열립니다. 창을 닫았다면 시스템 트레이의 아이콘을 누르세요.

Windows 10 이상에서 실행됩니다. 현재 사용자에게만 설치하므로 관리자 권한이 필요 없습니다.

0.4.5까지의 버전은 PC 전체에 설치하는 MSI였습니다. 이 버전이 남아 있다면 새 설치 파일을 실행하기 전에 **앱 및 기능**에서 *Claude Usage*를 제거하세요. 로그인, 설정, 창 위치는 그대로 유지됩니다.

### 업데이트

앱은 시작할 때와 하루에 한 번 GitHub Releases에서 새 버전을 확인합니다. 새 버전이 있으면 창 위쪽에 **Install & restart** 버튼이 나타납니다. 버튼을 누르기 전에는 아무것도 내려받거나 설치하지 않습니다. 누르면 내려받은 파일의 서명을 확인한 뒤 설치하며, 관리자 권한은 필요 없습니다.

0.4.12에서 서명 키가 바뀌어 0.4.11까지의 버전은 앱에서 새 업데이트를 설치하지 못합니다. 최신 설치 파일을 한 번 실행하면 이후 업데이트는 앱에서 설치됩니다.

## 이메일로 로그인

1. 로그인 창이 아직 열려 있지 않으면 위젯에서 **Sign in to claude.ai**를 누릅니다. 처음 실행하면 약 10초 뒤에 이 버튼이 나타납니다.
2. **Continue with email**을 선택하고 Claude의 안내에 따라 로그인합니다.
3. 위젯으로 돌아와 사용량을 확인합니다.

Google로 가입했다면 같은 이메일 주소를 입력하세요. 위젯의 로그인 창은 [Google 로그인을 지원하지 않습니다](https://github.com/HanChangHun/claude-usage/issues/3#issuecomment-7731637235).

![이메일 로그인 순서와 예시 사용량을 보여 주는 애니메이션](../assets/claude-sign-in.gif)

## Claude 한도

위젯은 claude.ai가 알려 주는 모든 한도를 표시합니다. 5시간 세션 한도, 모든 모델을 합친 주간 한도, 그리고 Opus, Sonnet, Fable 같은 모델별 주간 한도입니다. 새 모델이 나오면 위젯을 업데이트하지 않아도 행이 추가됩니다. 각 행에는 사용률, 막대, 초기화까지 남은 시간이 있습니다. 계정에서 추가 사용량(extra usage)을 켰다면 그 아래에 사용한 금액이 나오고, 월 한도를 정했다면 월 한도도 함께 나옵니다.

행은 1분마다 갱신되며, 설정에서 2분이나 5분으로 바꿀 수 있습니다. 위쪽의 새로고침 버튼이나 트레이 메뉴의 **Refresh now**를 누르면 바로 갱신합니다.

## 창과 설정

창은 처음에 440×420 크기로 열리고, 300×180까지 줄일 수 있습니다. 크기와 위치는 다음 실행 때도 유지됩니다. 제목 표시줄의 핀 버튼을 누르면 다른 창 위에 고정되고, 다시 실행해도 고정 상태가 유지됩니다. 작업 표시줄과 Alt+Tab에는 나타나지 않으며, FancyZones로 배치할 수 있습니다.

창을 닫거나 최소화하면 시스템 트레이로 숨고 위젯은 계속 실행됩니다. 트레이 아이콘을 누르거나 앱을 다시 실행하면 창이 나타납니다. 아이콘을 마우스 오른쪽 버튼으로 누르면 메뉴가 열립니다. **Reset Window Position**은 창을 주 모니터에 처음 크기로 되돌리고, **Quit**은 앱을 종료합니다.

톱니바퀴 버튼을 누르면 설정이 열립니다. 맨 위에 Claude 계정과 각 Codex 계정의 이메일과 요금제가 표시됩니다.

- **Show Fable weekly**: Claude Fable의 주간 한도를 표시하거나 숨깁니다. 기본값은 켜짐입니다.
- **Combine 5h and weekly rows**(실험 기능): 서비스마다 두 한도를 한 행으로 합치고 막대 두 개로 보여 줍니다. 위쪽 막대가 5시간 한도입니다. 기본값은 꺼짐입니다.
- **Start with Windows**: Windows에 로그인하면 위젯을 시작합니다.
- **Refresh every**: Claude, Codex, Antigravity의 갱신 주기입니다. 1분(기본값), 2분, 5분 중에서 고릅니다. 사용량 기록은 8분 이내의 두 기록만 비교하므로 더 긴 주기는 없습니다.
- **Sign out of claude.ai**: 위젯의 claude.ai 세션을 끝내고 로그인 창을 다시 표시합니다.
- **Check for updates**: 새 버전이 있는지 바로 확인합니다.
- **☕ Ko-fi 후원**: 이 위젯이 시간을 아껴줬다면 [커피 한 잔](https://ko-fi.com/edgetpu)이 유지보수에 힘이 됩니다.

**Show Codex usage**, **Show Antigravity usage**, **Local API**는 아래에 각각 설명합니다.

## Codex

**Settings → Show Codex usage**를 켜면 ChatGPT 요금제의 Codex 한도가 추가됩니다. 주간 한도가 표시되고, 5시간 세션 한도가 함께 보고되는 요금제(예: Plus)에서는 그 위에 세션 한도도 표시됩니다. Spark 한도는 표시하지 않습니다. 기본값은 꺼짐이며, 꺼져 있는 동안에는 위젯이 Codex를 실행하지 않습니다.

[Codex CLI](https://developers.openai.com/codex/cli)를 설치하고 `codex login`으로 ChatGPT 계정에 한 번 로그인하세요. 이미 로그인되어 있으면 그대로 사용하므로 위젯에 Codex용 로그인, 쿠키, API 키가 필요 없습니다. API 키로만 로그인한 경우에는 표시할 구독 한도가 없습니다. Codex 데스크톱 앱의 로그인은 CLI도 쓸 수 있을 때만 사용합니다. 로그인이 만료되면 `codex login`을 다시 실행하고 새로고침 버튼을 누르세요.

### 여러 계정

위젯은 ChatGPT 계정을 개수 제한 없이 표시합니다. 각 계정은 T3 Code 같은 도구처럼 로그인 정보가 들어 있는 Codex 홈 폴더(`CODEX_HOME`)를 읽습니다. 설정에서 폴더를 입력하거나 **Browse…** 버튼으로 고르고, 행의 이름을 정하세요. 이름이 `Codex Team`이면 행은 `Codex Team weekly`로 표시됩니다.

- **Personal**은 항상 표시됩니다. 폴더를 비워 두면 Codex CLI와 Codex 데스크톱 앱이 함께 쓰는 기본 로그인(`~\.codex`)을 사용합니다. 데스크톱 앱에서 다른 계정으로 로그인해도 이 행이 바뀌지 않게 하려면 별도 폴더를 지정하세요.
- **Add account**는 목록 아래에 계정을 하나 더 추가하고, **Remove**는 계정을 뺍니다. 계정은 이 순서대로 표시됩니다. 폴더가 비어 있는 계정은 꺼져 있습니다.

경로 앞의 `~`는 사용자 폴더를 뜻합니다. 각 폴더에는 Codex 로그인이 이미 있어야 합니다. Codex는 폴더를 만들지 않으므로, 로그인을 추가하려면 폴더를 먼저 만든 다음 `CODEX_HOME`을 그 폴더로 지정하고 로그인하세요. PowerShell에서는 다음과 같습니다.

```powershell
mkdir $HOME\.codex-team
$env:CODEX_HOME = "$HOME\.codex-team"
codex login
```

갱신할 때마다 계정을 하나씩 차례로 읽습니다. 사용량 기록은 계정마다 따로 남습니다.

### 설정 파일

Codex 표시 여부와 계정은 `%APPDATA%\io.github.hanchanghun.claude-usage\codex-accounts.json`에 저장되므로 스크립트로도 지정할 수 있습니다. 파일을 고치면 다음 갱신 때 반영됩니다. JSON 형식이 잘못되면 설정 화면에 오류를 표시하고 이전 설정을 유지합니다.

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

- `enabled`가 없으면 표시 여부를 바꾸지 않습니다. `label`이 비어 있으면 기본 이름을 씁니다.
- `id`는 계정의 사용량 기록을 구분하는 이름입니다. `id`가 없는 항목은 폴더 경로로 정합니다.
- 이전 버전의 설정은 그대로 이어집니다. v0.7~v0.11의 `team` 칸은 첫 번째 다른 계정이 되고 기록도 유지됩니다. v0.6.x의 `accounts` 목록에서는 이름에 "personal"이 들어간 계정이 Personal이 되고, 나머지가 그 뒤를 잇습니다.

### 한도를 읽는 방법

위젯은 공식 `codex app-server`를 실행해 `account/read`와 `account/rateLimits/read`를 요청하고, 늦어도 25초 뒤에는 종료합니다. 모델 턴을 시작하지 않고, 대화 기록을 읽지 않으며, 한도 초기화 크레딧도 쓰지 않습니다. 로그인 정보는 Codex가 관리합니다. Codex가 알려 주지 않은 한도는 0%로 표시하지 않고 행을 만들지 않습니다.

실행 파일은 `PATH`와 npm 폴더 `%APPDATA%\npm`에서 찾습니다. 다른 곳에 있다면 위젯을 시작하기 전에 `CODEX_USAGE_CLI` 환경 변수에 네이티브 `codex.exe`의 경로를 지정하세요.

## Antigravity

**Settings → Show Antigravity usage**를 켜면 Antigravity의 Gemini 한도인 **Gemini session (5h)**, **Gemini weekly** 행이 추가됩니다. Claude와 GPT 모델용 별도 한도는 표시하지 않습니다. 기본값은 꺼짐입니다. 끄면 행을 지우고 `agy` 실행을 멈춥니다.

Antigravity CLI(`agy`)를 설치하고 Google 계정으로 한 번 로그인하세요. 위젯은 수정하지 않은 CLI를 헤드리스 모드로 실행합니다. 명령은 `agy --print /usage --output-format json`이고, `AGY_CLI_DISABLE_AUTO_UPDATE=true`를 지정하며, 제한 시간은 30초입니다. `agy`는 이 명령에 모델 턴과 토큰을 쓰지 않고 답합니다. 위젯은 `agy`의 로그인 정보를 읽지 않고, 한도를 Google에 직접 묻지도 않습니다. `agy.exe`는 `PATH`와 일반적인 설치 폴더에서 찾습니다. 다른 곳에 있다면 위젯을 시작하기 전에 `ANTIGRAVITY_USAGE_CLI` 환경 변수에 경로를 지정하세요.

`agy`는 드물게 실행됩니다. 백그라운드에서는 5분에 한 번, 새로고침 버튼과 트레이 메뉴의 **Refresh now**, Local API의 `refresh`로는 30초에 한 번까지만 실행합니다. 로그인 오류가 나면 직접 새로 고칠 때까지 실행하지 않습니다. `agy`가 모델 턴으로 답하면 위젯을 다시 시작할 때까지 실행하지 않습니다.

0.5.1~0.7.x 버전에는 이 기능이 없었습니다. 당시 Google의 FAQ가 개인 요금제에서 제3자 앱이 헤드리스 `agy -p`를 감싸 쓰는 것을 지원하지 않는다고 했기 때문입니다. 2026-12-01에 Google이 [Antigravity 추가 약관](https://antigravity.google/terms) 6항과 [FAQ](https://antigravity.google/docs/faq)를 고쳐, 수정하지 않은 실행 환경을 헤드리스 CLI를 포함한 지원 인터페이스로 실행하는 것을 허용했습니다. OAuth 토큰을 다른 소프트웨어에서 쓰는 것, 내부 API를 호출하는 것, 계정을 공유하는 것은 여전히 금지입니다.

## 사용량 기록

아래쪽 막대의 왼쪽에 있는 작은 세 막대 아이콘을 누르면 기록 창이 열립니다. Claude, 각 Codex 계정, 그리고 켜져 있는 동안의 Antigravity 기록을 볼 수 있습니다. 한도와 기간을 고르세요. 기간은 목록(6시간~90일)에서 고르거나, From과 To 칸에 입력하거나 차트를 끌어서 최대 90일까지 자유롭게 정할 수 있습니다. **Usage %** 보기는 한도의 사용률을 보여 줍니다. **Change** 보기는 구간마다 사용률이 몇 퍼센트포인트 늘었는지 보여 주며, 구간의 길이는 기간에 따라 달라집니다. 차트에 마우스를 올리거나, 차트를 선택하고 방향키를 누르면 정확한 현지 시각을 볼 수 있습니다.

- 5분마다 기록 하나를 남깁니다. 평소의 갱신 결과를 저장하므로 추가 요청은 없습니다.
- 위젯이 트레이에 있어도 계속 기록합니다. Codex와 Antigravity는 켜져 있는 동안 기록합니다. 앱이나 PC가 꺼져 있던 시간은 비워 둡니다.
- 기록은 PC의 `%LOCALAPPDATA%\io.github.hanchanghun.claude-usage\usage-history-v1\`에 약 90일 동안 보관합니다. 이메일, 로그인 정보, 프롬프트, 대화는 들어 있지 않습니다.
- 수치는 계정 전체의 값입니다. 공용 계정에서는 모든 사람의 사용량이 포함되며, 앱은 누가 얼마나 썼는지 구분할 수 없습니다. 본인의 세션 시각과 비교해 보세요.
- 누락된 기록, 한도 초기화, 계정 변경, 앱 재시작이 있으면 선이 끊깁니다. **Observed rise**는 비교할 수 있는 기록 사이의 증가량만 더한 값이므로 전체 사용량이 아닙니다.

## Local API와 CLI

**Settings → Local API (CLI & agents)** 설정을 켜면 PC의 스크립트와 에이전트가 위젯에 보이는 수치를 읽을 수 있습니다. 기본값은 꺼짐입니다. 켜져 있는 동안 앱이 `http://127.0.0.1:47615`에서 응답하고, 이 포트를 쓸 수 없으면 빈 포트를 사용합니다. 사용 중인 포트는 토글 아래에 표시되고 `%LOCALAPPDATA%\io.github.hanchanghun.claude-usage\local-api.json`에도 저장됩니다.

| 엔드포인트 | 내용 |
|---|---|
| `GET /v1/usage` | 서비스별 상태, 요금제, 경과 시간, 한도(`used_percent`, `resets_at`, `resets_in_seconds`). `?refresh=1`이면 먼저 모든 서비스를 다시 읽습니다. |
| `GET /v1/recommend` | 선호 순서와 사용률 상한에 따라 다음에 쓸 서비스. |
| `GET /v1/health` | 앱이 실행 중인지와 앱 버전. |

`refresh`가 없는 요청에는 위젯이 마지막으로 읽은 값으로 답하며, `age_seconds`가 그 값이 얼마나 지났는지 알려 줍니다. Codex와 Antigravity는 켜져 있을 때만 수치가 있습니다.

`providers.codex`는 항상 Personal 계정이며, `/v1/recommend`도 이 계정을 사용합니다. `codex_accounts`에는 설정한 모든 계정이 `personal` 또는 각자의 `id`로 들어 있습니다. 필드는 같고 이름, 이메일, 로그인 정보, 폴더는 들어 있지 않습니다. 끄거나, 빼거나, 로그아웃하거나, 바꾸거나, 읽다가 오류가 난 계정은 이전 수치를 남기지 않습니다.

설치된 `claude-usage-app.exe`는 이 API의 명령줄 클라이언트이기도 합니다. 설치 파일은 이 프로그램을 `PATH`에 등록하지 않으므로 전체 경로로 실행하세요. PowerShell에서는 다음과 같습니다.

```powershell
& "$env:LOCALAPPDATA\Claude Usage\claude-usage-app.exe" usage | Out-String
```

창이 있는 프로그램이라서 PowerShell은 출력을 파이프나 변수로 받을 때만 기다립니다. 출력을 캡처하는 스크립트와 에이전트, Git Bash에서는 따로 할 일이 없습니다. 경로를 뺀 명령은 다음과 같습니다.

```bash
claude-usage-app usage                 # 사람이 읽는 요약
claude-usage-app usage --json --refresh
claude-usage-app recommend --prefer claude,codex --max-used 90 --max-used-codex 80 --claude-model opus
claude-usage-app help
```

`recommend`는 `--prefer` 순서(기본값 `claude,codex`)대로 보면서 상한에 도달하지 않은 첫 서비스를 출력합니다. 상한은 `--max-used`(기본값 90)이고, 서비스마다 `--max-used-claude`, `--max-used-codex`, `--max-used-antigravity`로 따로 정할 수 있습니다. 수치를 알 수 없는 서비스(꺼져 있거나, 로그아웃됐거나, `--max-age`초(기본값 600)보다 오래된 경우)는 건너뛰지 않습니다. 그런 서비스가 선택되면 JSON 응답에 `"confident": false`가 들어갑니다. `--claude-model opus`를 주면 다른 Claude 모델의 주간 한도는 무시하고, 세션 한도와 모든 모델의 주간 한도는 항상 반영합니다. `--json`을 쓰지 않으면 이유는 stderr로 출력합니다.

| 종료 코드 | 의미 |
|---|---|
| `0` | 완료. `recommend`에서는 서비스가 선택됨. |
| `1` | 잘못된 인자 또는 그 밖의 오류. |
| `2` | 위젯이 실행 중이 아니거나 Local API가 꺼져 있음. |
| `3` | `recommend`에서만: 목록의 모든 서비스가 상한에 도달함. 가장 먼저 풀리는 시각은 JSON 응답의 `retry_at`에 있음. |

서버는 127.0.0.1에서만 접속을 받고 `GET`만 처리합니다. `Host`가 루프백 주소가 아닌 요청(DNS 리바인딩)과 웹페이지에서 온 요청(`Origin`, 교차 사이트 `Sec-Fetch-Site`)을 거부하고, CORS 헤더를 보내지 않으며, 이메일을 내보내지 않습니다. `refresh`는 15초에 한 번까지만 동작합니다.

## 개인정보

- claude.ai 로그인은 앱의 로그인 창에 속하며 WebView2가 PC에 보관합니다. 앱은 갱신할 때마다 이 창의 쿠키를 읽어 claude.ai에만 보냅니다.
- 갱신할 때마다 `/api/organizations/<org>/usage`를 요청합니다. 이메일과 요금제를 알려 주는 `/api/account`는 약 한 시간에 한 번, `/api/organizations`는 조직을 아직 모를 때만 요청합니다. 숨겨진 로그인 창은 일반 claude.ai 페이지를 불러옵니다.
- 그 밖에는 업데이트를 위해 GitHub Releases에, 위젯의 글꼴을 위해 Google Fonts에 접속합니다. 사용 통계는 수집하지 않습니다.
- Codex와 Antigravity 행은 설치된 `codex`와 `agy`를 실행해 읽고, 두 프로그램이 직접 OpenAI와 Google에 접속합니다. 위젯은 두 프로그램의 로그인 정보를 읽지 않으며, Codex 로그인 파일이 있는지와 바뀌었는지만 확인합니다.
- 계정 이메일과 요금제는 설정에 표시하며, 메모리에만 두고 디스크에 저장하지 않습니다.
- 사용량 기록은 PC에만 저장하며 이메일을 담지 않습니다.
- Local API는 기본으로 꺼져 있고, 127.0.0.1에서만 접속을 받으며, 이메일을 내보내지 않습니다.

## 동작 원리

claude.ai에는 자체 페이지의 사용량 표시에 쓰는 내부 엔드포인트가 있습니다.

```
GET https://claude.ai/api/organizations/<org_id>/usage
```

이 엔드포인트는 로그인된 세션의 쿠키가 있어야 답합니다. 그래서 앱에는 claude.ai를 여는 숨겨진 WebView2 창이 있고, 로그인도 이 창에서 합니다. 갱신할 때마다 앱의 Rust 부분이 다음 일을 합니다.

1. 이 창의 쿠키를 읽습니다(`cookies_for_url`).
2. 조직을 찾습니다. `lastActiveOrg` 쿠키를 쓰고, 없으면 마지막으로 성공한 값, 그것도 없으면 `GET /api/organizations`를 사용합니다.
3. 이 쿠키로 사용량을 요청합니다(`reqwest`).
4. 행을 Tauri 이벤트로 위젯에 보냅니다.

세션이 만료되면 확인이 세 번 연속 실패한 뒤 위젯에 로그인 버튼이 나타납니다. 직접 새로 고치면 바로 나타납니다. 세 번 연속 실패하면 로그인 창도 자동으로 열립니다. 자동으로 열리는 것은 6시간에 한 번까지입니다. 네트워크 오류와 챌린지 페이지는 세지 않습니다.

앱은 Tauri 2, Rust, Windows의 WebView2, 프레임워크 없는 JavaScript로 만들었습니다.

## 소스에서 빌드

Rust 1.95 이상, Node 20 이상, **C++를 사용한 데스크톱 개발** 워크로드가 포함된 Visual Studio Build Tools 2022가 필요합니다.

```bash
git clone https://github.com/HanChangHun/claude-usage
cd claude-usage/app
npm install
npm run tauri dev          # 개발 모드
npm run tauri build        # 릴리스 설치 파일 (src-tauri/target/release/bundle/nsis/)
```

### 서명된 릴리스

```powershell
# 최초 1회 설정
cp app/.env.example app/.env   # app/.env를 열어 키 경로와 비밀번호 입력

# 릴리스 때마다 (버전을 올린 뒤. 고칠 파일 5개는 CLAUDE.md 참조)
cd app
.\release.ps1 -Notes "이번 릴리스 변경 사항"
```

`release.ps1`은 `app/.env`(Git에서 제외됨)를 읽어 `tauri build`를 실행하고, 서명된 설치 파일 `.exe`와 `.sig`를 `app/installers/`에 복사한 뒤 서명이 들어간 `app/installers/latest.json`을 만듭니다. 세 파일을 모두 해당 버전의 GitHub 릴리스에 업로드하세요. 전체 단계는 [CLAUDE.md](../CLAUDE.md#releasing)에 있습니다.

## 라이선스

MIT © 2026 Han Changhun
