//! 트레이 메뉴의 업데이트 항목. GitHub 릴리스에서 새 버전을 찾아 알리고, 사용자가 누를 때만 받아서 설치한다.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use tauri::async_runtime::block_on;
use tauri::menu::MenuItem;
use tauri::{AppHandle, Manager, Wry};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_updater::{Update, UpdaterExt};

const RELEASES: &str = "https://github.com/cloim/Shuung/releases/latest";
const FIRST_CHECK: Duration = Duration::from_secs(5);
const CHECK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);
/// 메뉴를 열 때마다 묻지 않게 두는 간격.
const COOLDOWN: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, PartialEq, Eq)]
enum Status {
    /// 설치하지 않고 실행 파일만 연 경우. 바꿔 끼울 설치본이 없다.
    Unsupported,
    Idle,
    Checking,
    UpToDate,
    Failed,
    Available(String),
    Downloading(String),
    Installing(String),
}

impl Status {
    /// 메뉴에 보일 글과 누를 수 있는지 여부.
    fn label(&self, current: &str) -> (String, bool) {
        match self {
            Self::Unsupported => (format!("업데이트 미지원 (v{current})"), false),
            Self::Idle => ("업데이트 확인".into(), true),
            Self::Checking => ("업데이트 확인 중...".into(), false),
            Self::UpToDate => (format!("최신 버전 (v{current})"), false),
            Self::Failed => (format!("업데이트 확인 실패 (v{current})"), true),
            Self::Available(new) => (format!("업데이트 하기 (v{new})"), true),
            Self::Downloading(new) => (format!("업데이트 다운로드 중 (v{new})"), false),
            Self::Installing(new) => (format!("업데이트 설치 중 (v{new})"), false),
        }
    }

    /// 사용자가 시작한 일이나 이미 찾은 새 버전은 자동 확인이 덮어쓰지 않는다.
    fn auto_may_change(&self) -> bool {
        matches!(self, Self::Idle | Self::UpToDate | Self::Failed)
    }
}

fn cooled_down(last: Option<Instant>, now: Instant) -> bool {
    last.is_none_or(|last| now.duration_since(last) >= COOLDOWN)
}

struct Inner {
    status: Status,
    found: Option<Update>,
    checked: Option<Instant>,
}

pub struct Updates {
    inner: Mutex<Inner>,
    item: MenuItem<Wry>,
    current: String,
}

impl Updates {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn set(&self, status: Status) {
        self.lock().status = status.clone();
        self.show(&status);
    }

    /// 메뉴는 주 스레드에서 바뀐다. 주 스레드도 이 잠금을 쓰므로 잠근 채 부르지 않는다.
    fn show(&self, status: &Status) {
        let (text, enabled) = status.label(&self.current);
        let _ = self.item.set_text(text);
        let _ = self.item.set_enabled(enabled);
    }

    /// 확인한 결과를 반영한다.
    fn found(&self, update: Option<Update>) {
        let status = update.as_ref().map_or(Status::UpToDate, |update| Status::Available(update.version.clone()));
        self.lock().found = update;
        self.set(status);
    }
}

/// 메뉴 항목을 맡고, 설치본이면 확인을 시작한다.
pub fn start(app: &AppHandle, item: MenuItem<Wry>) {
    let installed = std::env::current_exe().is_ok_and(|exe| exe.with_file_name("uninstall.exe").exists());
    let status = if installed && !cfg!(debug_assertions) { Status::Idle } else { Status::Unsupported };
    let updates = Updates {
        inner: Mutex::new(Inner { status: status.clone(), found: None, checked: None }),
        item,
        current: app.package_info().version.to_string(),
    };
    updates.show(&status);
    app.manage(updates);
    if status == Status::Unsupported {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(FIRST_CHECK);
        loop {
            check_quietly(&app);
            std::thread::sleep(CHECK_EVERY);
        }
    });
}

/// 트레이 메뉴를 열 때. 결과는 다음에 메뉴를 열 때 보일 수 있다.
pub fn menu_opened(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || check_quietly(&app));
}

/// 메뉴 항목을 눌렀을 때.
pub fn clicked(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let status = app.state::<Updates>().lock().status.clone();
        match status {
            Status::Idle | Status::Failed => check_now(&app),
            Status::Available(version) => install(&app, version),
            _ => {}
        }
    });
}

fn find(app: &AppHandle) -> tauri_plugin_updater::Result<Option<Update>> {
    block_on(async { app.updater_builder().timeout(Duration::from_secs(20)).build()?.check().await })
}

/// 자동 확인. 실패하면 아무것도 바꾸지 않고 다음 확인에 맡긴다.
fn check_quietly(app: &AppHandle) {
    let updates = app.state::<Updates>();
    {
        let mut inner = updates.lock();
        let now = Instant::now();
        if !inner.status.auto_may_change() || !cooled_down(inner.checked, now) {
            return;
        }
        inner.checked = Some(now);
    }
    let Ok(update) = find(app) else { return };
    // 기다리는 동안 사용자가 직접 확인을 눌렀으면 그쪽 결과가 우선이다.
    if !updates.lock().status.auto_may_change() {
        return;
    }
    let version = update.as_ref().map(|update| update.version.clone());
    updates.found(update);
    if let Some(version) = version {
        notify(app, &format!("새 버전 v{version}이 나왔습니다"), "알림 영역의 슈웅 아이콘을 오른쪽 클릭해 업데이트하세요");
    }
}

fn check_now(app: &AppHandle) {
    let updates = app.state::<Updates>();
    updates.set(Status::Checking);
    updates.lock().checked = Some(Instant::now());
    match find(app) {
        Ok(Some(update)) => {
            let version = update.version.clone();
            updates.found(Some(update));
            install(app, version);
        }
        Ok(None) => {
            updates.found(None);
            notify(app, "최신 버전입니다", &format!("지금 쓰는 버전은 v{}입니다", updates.current));
        }
        Err(error) => {
            updates.set(Status::Failed);
            offer_download_page(app, &format!("새 버전을 확인하지 못했습니다.\n\n{error}"));
        }
    }
}

fn install(app: &AppHandle, version: String) {
    let updates = app.state::<Updates>();
    if !confirm(app, &version) {
        return;
    }
    let update = {
        let mut inner = updates.lock();
        // 묻는 동안 다른 클릭이 먼저 시작했으면 그대로 둔다.
        let Some(update) = inner.found.clone().filter(|_| inner.status == Status::Available(version.clone())) else {
            return;
        };
        inner.status = Status::Downloading(version.clone());
        update
    };
    updates.show(&Status::Downloading(version.clone()));
    // 받은 파일의 서명이 앱에 든 공개 키와 맞지 않으면 여기서 실패한다.
    let result = block_on(update.download(|_, _| {}, || {})).and_then(|installer| {
        updates.set(Status::Installing(version.clone()));
        crate::prepare_to_exit(app);
        // 성공하면 설치 프로그램을 띄우고 앱을 끝낸다. 설치가 끝나면 새 버전이 열린다.
        update.install(installer)
    });
    if let Err(error) = result {
        updates.set(Status::Available(version));
        offer_download_page(app, &format!("업데이트하지 못했습니다.\n\n{error}"));
    }
}

fn confirm(app: &AppHandle, version: &str) -> bool {
    let screens = if crate::is_mirroring(app) { "\n지금 열려 있는 휴대폰 화면은 닫힙니다." } else { "" };
    app.dialog()
        .message(format!("v{version}으로 업데이트합니다. 끝나면 슈웅이 다시 열립니다.{screens}"))
        .title("슈웅 업데이트")
        .buttons(MessageDialogButtons::OkCancelCustom("업데이트".into(), "나중에".into()))
        .blocking_show()
}

fn offer_download_page(app: &AppHandle, message: &str) {
    let open = app
        .dialog()
        .message(message)
        .title("슈웅 업데이트")
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom("다운로드 페이지 열기".into(), "닫기".into()))
        .blocking_show();
    if open {
        let _ = crate::browse(RELEASES);
    }
}

fn notify(app: &AppHandle, title: &str, body: &str) {
    let _ = app.notification().builder().title(title).body(body).show();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_follow_the_state() {
        let new = || "0.4.0".to_string();
        let cases = [
            (Status::Unsupported, "업데이트 미지원 (v0.3.0)", false, false),
            (Status::Idle, "업데이트 확인", true, true),
            (Status::Checking, "업데이트 확인 중...", false, false),
            (Status::UpToDate, "최신 버전 (v0.3.0)", false, true),
            (Status::Failed, "업데이트 확인 실패 (v0.3.0)", true, true),
            (Status::Available(new()), "업데이트 하기 (v0.4.0)", true, false),
            (Status::Downloading(new()), "업데이트 다운로드 중 (v0.4.0)", false, false),
            (Status::Installing(new()), "업데이트 설치 중 (v0.4.0)", false, false),
        ];
        for (status, text, enabled, auto) in cases {
            assert_eq!(status.label("0.3.0"), (text.to_string(), enabled));
            assert_eq!(status.auto_may_change(), auto, "{status:?}");
        }
    }

    #[test]
    fn automatic_checks_wait_for_the_cooldown() {
        let last = Instant::now();
        assert!(cooled_down(None, last));
        assert!(!cooled_down(Some(last), last + COOLDOWN - Duration::from_millis(1)));
        assert!(cooled_down(Some(last), last + COOLDOWN));
    }
}
