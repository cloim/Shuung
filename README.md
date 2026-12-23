# 슈웅

휴대폰이 어느 네트워크에 있든 주소와 포트를 입력하지 않고 PC에서 ADB로 연결합니다. 휴대폰과 PC는 Tailscale로만 통신합니다.

지금은 연결까지 됩니다. 미러링 화면과 MCP는 아직 없습니다.

| 폴더 | 내용 |
|---|---|
| `android/` | 휴대폰 앱(Kotlin, Android 12 이상). 등록한 PC에만 현재 무선 디버깅 포트를 알려 줍니다 |
| `pc/` | PC 라이브러리와 명령줄 `shuung`(Rust, Windows) |

## 준비

- 휴대폰과 PC에서 같은 계정의 Tailscale을 켭니다.
- 휴대폰의 개발자 옵션에서 무선 디버깅을 켜고 PC와 한 번 페어링합니다. 이미 페어링했다면 그대로 씁니다.
- PC의 `PATH`에 `adb`가 있어야 합니다.

## 등록

1. 휴대폰에서 슈웅 앱을 엽니다.
2. PC에서 `shuung add --name 내폰`을 실행합니다. 슈웅 앱이 열린 휴대폰을 Tailscale에서 자동으로 찾습니다.
3. 휴대폰과 PC의 확인 번호가 같으면 휴대폰에서 **허용**을 누릅니다.

## 사용

```text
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

## 알려진 제한

- Android의 무선 디버깅(adbd)은 Tailscale만이 아니라 모든 인터페이스에서 수신합니다. 앱이 루트 없이 막을 수 없습니다. 페어링한 PC의 키가 없으면 연결할 수 없습니다.
- 휴대폰이 Wi-Fi 없이 모바일 데이터만 쓰면 연결할 수 없습니다. Android가 Wi-Fi가 끊길 때 무선 디버깅의 수신을 멈추기 때문입니다.
  - Android 17(Galaxy S24 Ultra)은 설정이 켜진 것으로 보여도 멈춰 있습니다. Wi-Fi에 다시 연결하면 자동으로 돌아옵니다.
  - Android 12(Galaxy A90)는 설정도 꺼집니다. Wi-Fi에 다시 연결한 뒤 휴대폰에서 직접 켜야 합니다.
- 휴대폰을 다시 시작하면 슈웅 앱을 한 번 열어야 합니다.

## 빌드와 시험

```text
cd android && ./gradlew testDebugUnitTest assembleDebug     (JDK 17)
cd pc && cargo test && cargo build --release
```
