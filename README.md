# 슈웅

휴대폰이 어느 네트워크에 있든 주소와 포트를 입력하지 않고 PC에서 화면을 보고 조작합니다. 휴대폰과 PC는 Tailscale로만 통신합니다.

휴대폰 여러 대를 기기별 창으로 동시에 미러링하고, 허용한 휴대폰을 AI 에이전트가 MCP로 보고 조작하게 할 수 있습니다.

| 폴더 | 내용 |
|---|---|
| `android/` | 휴대폰 앱(Kotlin, Android 12 이상). 등록한 PC에만 현재 무선 디버깅 포트를 알려 줍니다. `agent/`는 PC가 ADB로 올려 실행하는 도우미(Java)입니다 |
| `pc/` | PC 라이브러리와 명령줄 `shuung`(Rust, Windows) |
| `pc/app/` | PC 앱(Tauri, React). 휴대폰 등록, 미러링과 기기별 설정 |

## 준비

- 휴대폰과 PC에서 같은 계정의 Tailscale을 켭니다.
- 휴대폰의 개발자 옵션에서 무선 디버깅을 켜고 PC와 한 번 페어링합니다. 이미 페어링했다면 그대로 씁니다.
- PC에 [scrcpy](https://github.com/Genymobile/scrcpy/releases) 3.0 이상이 있어야 합니다. adb는 scrcpy에 들어 있는 것을 씁니다. `PATH`와 흔한 설치 폴더에서 찾고, 못 찾으면 앱에서 직접 고릅니다.

## PC 앱 설치와 업데이트

[릴리스](https://github.com/cloim/Shuung/releases/latest)에서 `Shuung_<버전>_x64-setup.exe`를 받아 실행합니다. 관리자 권한은 필요 없습니다. 코드 서명 인증서가 없어 Windows가 경고할 수 있습니다.

새 버전이 나오면 Windows 알림으로 알려 줍니다. 알림 영역의 슈웅 아이콘을 오른쪽 클릭하고 맨 위의 **업데이트 하기**를 누르면 받아서 설치한 뒤 다시 열립니다. 등록한 휴대폰과 설정은 `~/.config/shuung`에 있어 업데이트하거나 다시 설치해도 그대로입니다.

## 사용

1. 휴대폰에서 슈웅 앱을 엽니다.
2. PC에서 슈웅을 열고 **휴대폰 등록**을 누릅니다. 슈웅 앱이 열린 휴대폰을 자동으로 찾습니다.
3. 휴대폰과 PC의 확인 번호가 같으면 휴대폰에서 **허용**을 누릅니다.
4. 목록에서 **화면 열기**를 누릅니다. 이미 열려 있으면 **창 보기**가 그 창을 앞으로 가져옵니다.

- 기기마다 창, 그림과 작업표시줄 단추가 따로입니다. 열린 창의 작업표시줄 단추를 고정하면 다음부터 그 기기를 바로 엽니다. 기기를 등록할 때 정해진 그림이 앱 화면의 휴대폰과 아이콘에 똑같이 쓰입니다.
- 기기 설정에서 이름, 화질, 휴대폰 화면 끄기 등을 기기별로 바꾸고 바탕화면 바로가기를 만들 수 있습니다. 바로가기는 `shuung-app.exe --mirror <기기 ID>`를 실행합니다.
- 앱 창을 닫으면 알림 영역에 남습니다. 알림 영역의 슈웅 아이콘을 오른쪽 클릭하고 **휴대폰 화면 열기**에서 기기를 고르면 앱 창 없이 바로 열립니다. 완전히 끝내려면 같은 메뉴에서 **닫기**를 누릅니다. 열려 있는 미러링 창도 함께 닫힙니다.
- 추가 scrcpy 옵션은 허용 목록에 있는 것만 받습니다. 기기 선택이나 연결 경로를 바꾸는 옵션은 쓸 수 없습니다.

## AI 에이전트 연결 (MCP)

이 PC에서 실행하는 에이전트가 휴대폰을 보고 조작할 수 있습니다. 설치한 PC 앱이 MCP 서버를 겸하며, 처음 한 번 에이전트에 등록합니다(PowerShell).

```text
claude mcp add --scope user shuung '--' "$env:LOCALAPPDATA\슈웅\shuung-app.exe" --mcp
codex mcp add shuung '--' "$env:LOCALAPPDATA\슈웅\shuung-app.exe" --mcp
```

휴대폰마다 기기 설정의 **이 PC의 AI 에이전트**에서 허용할 일을 고릅니다. 처음에는 모두 **안 함**입니다.

| 허용 | 도구 |
|---|---|
| 항상 | `phone_list` |
| 보기만 | `phone_status`, `phone_get_tree`, `phone_screenshot`, `phone_wait`, `phone_list_apps`, `phone_notifications`, `phone_release` |
| 보고 조작 | 위의 것과 `phone_click`, `phone_type`, `phone_scroll`, `phone_drag`, `phone_pinch`, `phone_key`, `phone_global_action`, `phone_open_app`, `phone_open_url`, `phone_clipboard`, `phone_read_list`, `phone_reply_notification`, `phone_notification_action`, `phone_files`, `phone_request_control`, `phone_script`, `phone_run_script`, `phone_scripts` |

- 휴대폰에 따로 설치할 것은 없습니다. 알림을 읽고 답장하게 하려면 휴대폰의 슈웅(0.2.0 이상)에서 **알림 읽기 허용하기**를 한 번 누릅니다.
- 여러 단계는 JavaScript 스크립트 하나로 실행하고 이름을 붙여 저장할 수 있습니다. 사용법은 MCP 자료 `shuung://guide`와 `shuung://script-api`에 있습니다.
- 파일은 휴대폰의 `Pictures/Shuung`과 `Download/Shuung`, PC의 `다운로드/Shuung` 폴더로만 주고받습니다. 휴대폰의 공유 메뉴에서 **슈웅 에이전트에게 주기**를 고르면 에이전트에게 파일을 줄 수 있습니다.
- `phone_request_control`은 로그인처럼 사용자가 직접 할 일이 있을 때 미러링 창을 엽니다. 창을 닫을 때까지 에이전트는 멈춥니다.
- 화면 캡처를 막은 앱, 이름으로 알 수 있는 금융과 비밀번호 앱, 그 앱의 알림이 있는 알림창, 잠금 화면, 슈웅 앱에서는 보기와 조작을 모두 멈춥니다. 캡처를 막지 않은 메신저 같은 앱은 다룰 수 있으니 허용할 휴대폰을 골라 주세요.
- 허용을 끄거나 휴대폰의 슈웅에서 연결 대기를 끄면 다음 동작부터 바로 거부합니다. 실행 중인 스크립트도 멈춥니다.
- 언제 어느 휴대폰에 무엇을 했는지는 `~/.config/shuung/agent.log`에 남습니다. 화면 내용과 입력한 글은 남기지 않습니다.
- 한 휴대폰은 한 에이전트만 씁니다. 30초 동안 요청이 없으면 다른 에이전트가 쓸 수 있습니다.
- PC 앱을 업데이트하면 연결이 끊기므로 에이전트에서 MCP를 다시 연결합니다.

## 명령줄

```text
shuung add --name 내폰       휴대폰 등록
shuung list                 등록한 기기
shuung connect 내폰         연결
shuung disconnect 내폰      슈웅이 만든 연결만 끊기
shuung status [내폰]        연결할 수 있는지 점검하고 안 되면 원인 표시
shuung remove 내폰          등록 삭제
```

슈웅은 기본 ADB 서버(5037)와 별도로 5148번 포트에 전용 서버를 띄웁니다. 다른 도구에서 슈웅의 연결을 쓰려면 `adb -P 5148`이나 환경 변수 `ANDROID_ADB_SERVER_PORT=5148`을 지정합니다. `shuung status`나 `connect`로 서버가 먼저 떠 있어야 합니다.

## 보안

- PC는 Tailscale 주소(`100.64.0.0/10`, `fd7a:115c:a1e0::/48`)만 등록하고, 경로가 PC의 Tailscale 주소에서 나가지 않으면 요청을 보내지 않습니다. 실패해도 Wi-Fi 주소로 다시 시도하지 않습니다.
- 휴대폰 서버는 Tailscale 주소의 8297번 포트에만 열립니다. Tailscale이 끊기거나 주소가 바뀌면 닫고, 다시 연결되면 새 주소로 엽니다.
- 등록할 때마다 무작위 32바이트 연결 코드를 만듭니다. PC는 Windows 자격 증명 관리자에, 휴대폰은 해시만 저장합니다.
- 전용 ADB 서버는 mDNS, USB, 에뮬레이터 탐색을 꺼서 같은 Wi-Fi 기기에 자동 연결하지 않습니다.
- PC 앱은 새 버전을 확인하려고 시작할 때, 6시간마다, 알림 영역 메뉴를 열 때 GitHub에 접속합니다. 휴대폰이나 PC의 정보는 보내지 않습니다. 받은 설치 파일은 서명이 맞을 때만 실행합니다.
- MCP 서버는 이 PC 안에서 표준 입출력으로만 대화하고 네트워크 포트를 열지 않습니다. 에이전트가 읽은 화면, 알림과 파일은 그 에이전트의 AI 서비스로 전달됩니다.
- 도우미는 ADB 연결 하나의 표준 입출력으로만 대화하고 포트를 열지 않습니다. 연결이 끊기면 끝납니다. 휴대폰 앱의 알림 기능은 ADB에서만 부를 수 있습니다.

## 알려진 제한

- Android의 무선 디버깅(adbd)은 Tailscale만이 아니라 모든 인터페이스에서 수신합니다. 앱이 루트 없이 막을 수 없습니다. 페어링한 PC의 키가 없으면 연결할 수 없습니다.
- 휴대폰이 Wi-Fi 없이 모바일 데이터만 쓰면 연결할 수 없습니다. Android가 Wi-Fi가 끊길 때 무선 디버깅의 수신을 멈추기 때문입니다.
  - Android 17(Galaxy S24 Ultra)은 설정이 켜진 것으로 보여도 멈춰 있습니다. Wi-Fi에 다시 연결하면 자동으로 돌아옵니다.
  - Android 12(Galaxy A90)는 설정도 꺼집니다. Wi-Fi에 다시 연결한 뒤 휴대폰에서 직접 켜야 합니다.
- Android 12(Galaxy A90)는 USB 디버깅을 끄면 무선 디버깅 스위치가 켜져 있어도 연결되지 않습니다. USB 디버깅도 켜 두세요. 케이블은 연결하지 않아도 됩니다.
- 휴대폰의 네트워크가 끊기면 미러링 창은 약 10초 뒤에 닫히고 앱에 이유가 나옵니다.
- 휴대폰을 다시 시작하면 슈웅 앱을 한 번 열어야 합니다.

## 빌드와 시험

```text
cd android && ./gradlew testDebugUnitTest assembleDebug     (JDK 17)
cd pc/app && pnpm agent     (android/agent를 고친 뒤 pc/src/agent.jar 갱신, JDK 17)
cd pc && cargo test --workspace && cargo build --release
cd pc/app && pnpm install && pnpm test && pnpm desktop:build     (결과: pc/target/release/shuung-app.exe)
```

PC 앱을 배포할 때는 `pc/app/package.json`의 버전을 올려 `main`에 푸시한 뒤 `pc/app`에서 `pnpm release`를 실행합니다. 서명 키는 환경 변수로 받습니다(`pc/app/scripts/release.mjs`).
