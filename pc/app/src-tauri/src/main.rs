//! 슈웅 PC 앱. 등록한 휴대폰을 기기별 창으로 미러링한다.
//! 화면에는 주소, 포트, 연결 코드를 보내지 않는다.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod icons;
mod mirrors;
mod update;
mod win;

use std::collections::HashMap;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use shuung::{Access, Check, Device, MirrorOptions, Peer, Problem, Shuung, State as Readiness, Tools, config_dir};
use tauri::menu::{MenuBuilder, MenuItemBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_window_state::{AppHandleExt, StateFlags};

use mirrors::{End, Mirrors, Outcome, Phase};
use win::{Identity, Job};

/// 앱 화면을 거치지 않고 기기를 여는 실행 인자. 뒤에 기기 ID를 붙인다.
pub const MIRROR_ARG: &str = "--mirror";

/// 화면 없이 에이전트의 MCP 서버로 일하게 하는 실행 인자.
const MCP_ARG: &str = "--mcp";

/// 다음에 열 때 되돌릴 창 상태. 숨긴 채 끝나도 다음에는 보여야 하므로 보임 여부는 뺀다.
fn window_state() -> StateFlags {
    StateFlags::all() - StateFlags::VISIBLE
}

#[derive(Clone, PartialEq, Serialize)]
#[serde(tag = "state", content = "reason", rename_all = "lowercase")]
enum Health {
    Unknown,
    Checking,
    Ready,
    Problem(String),
}

struct App {
    mirrors: Mirrors,
    health: Mutex<HashMap<String, Health>>,
    /// 마지막으로 찾은 휴대폰. 화면에는 이름만 보내고 주소는 여기에만 둔다.
    phones: Mutex<Vec<Peer>>,
    /// 준비가 끝나지 않은 채 창을 닫으면 트레이에 남지 않고 끝난다.
    ready: AtomicBool,
    /// 바로가기로 열어 앱 화면을 한 번도 보이지 않았으면, 미러링이 끝날 때 앱도 끝난다.
    shown: AtomicBool,
    job: Option<Job>,
}

impl App {
    fn health(&self) -> MutexGuard<'_, HashMap<String, Health>> {
        self.health.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn set_health(&self, id: &str, health: Health) {
        self.health().insert(id.to_owned(), health);
    }
}

#[derive(Serialize)]
struct DeviceView {
    id: String,
    name: String,
    model: String,
    /// 화면과 아이콘이 함께 쓰는 그림 번호. 등록할 때 정해져 바뀌지 않는다.
    picture: u8,
    options: MirrorOptions,
    /// 이 PC의 에이전트에 허용한 일.
    agent: Access,
    phase: Option<Phase>,
    health: Health,
}

#[derive(Serialize)]
struct PhoneView {
    phone: String,
    /// 이미 등록했으면 슈웅에서 쓰는 이름.
    registered: Option<String>,
}

fn main() -> tauri::Result<()> {
    if std::env::args().nth(1).as_deref() == Some(MCP_ARG) {
        return serve_agent();
    }
    let app = App {
        mirrors: Mirrors::new(),
        health: Mutex::default(),
        phones: Mutex::default(),
        ready: AtomicBool::new(false),
        shown: AtomicBool::new(false),
        // 만들지 못해도 미러링은 된다. 앱이 비정상 종료했을 때 창이 남을 뿐이다.
        job: Job::new().ok(),
    };
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _| open_as_asked(app, &args)))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_window_state::Builder::new().with_state_flags(window_state()).build())
        .manage(app)
        .invoke_handler(tauri::generate_handler![
            environment, choose_scrcpy, open_page, devices, check_devices, find_phones, register, start_mirror,
            stop_mirror, save_device, remove_device, create_shortcut
        ])
        .setup(|app| {
            add_tray(app.handle())?;
            open_as_asked(app.handle(), &std::env::args().collect::<Vec<_>>());
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let app = window.state::<App>();
                if app.ready.load(SeqCst) || !app.mirrors.is_empty() {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .run(tauri::generate_context!())
}

/// 에이전트가 표준 입력을 닫을 때까지 일한다. 앱 화면과 트레이는 띄우지 않는다.
fn serve_agent() -> tauri::Result<()> {
    let shuung = Shuung::open().map_err(std::io::Error::other)?;
    // 이미 떠 있는 앱이 있으면 그 앱이 창을 연다.
    let open_mirror = |device: &Device| {
        let app = std::process::Command::new(std::env::current_exe()?).args([MIRROR_ARG, &device.id]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
        app.map(drop)
    };
    shuung::mcp::serve(&shuung, &open_mirror, BufReader::new(std::io::stdin()), std::io::stdout().lock())?;
    Ok(())
}

fn add_tray(app: &AppHandle) -> tauri::Result<()> {
    let item = |id: &str, text: &str| MenuItemBuilder::with_id(id, text).build(app);
    let update = item("update", "업데이트 확인")?;
    let menu = MenuBuilder::new(app)
        .item(&update)
        .separator()
        .items(&[&item("open", "열기")?, &item("setup", "환경 점검")?])
        .separator()
        .item(&item("quit", "닫기 (미러링도 모두 끝남)")?)
        .build()?;
    let tray = TrayIconBuilder::new().menu(&menu).show_menu_on_left_click(false).tooltip("슈웅");
    let tray = match app.default_window_icon() {
        Some(icon) => tray.icon(icon.to_owned()),
        None => tray,
    };
    tray.on_menu_event(|app, event| match event.id().as_ref() {
        "update" => update::clicked(app),
        "open" => show(app),
        "setup" => {
            show(app);
            let _ = app.emit("open-setup", ());
        }
        "quit" => quit(app.to_owned()),
        _ => {}
    })
    .on_tray_icon_event(|tray, event| match event {
        TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } => {
            show(tray.app_handle());
        }
        TrayIconEvent::Click { button: MouseButton::Right, .. } => update::menu_opened(tray.app_handle()),
        _ => {}
    })
    .build(app)?;
    update::start(app, update);
    Ok(())
}

fn quit(app: AppHandle) {
    std::thread::spawn(move || {
        prepare_to_exit(&app);
        app.exit(0);
    });
}

/// 미러링 창을 모두 정상으로 닫고 앱 창의 자리를 기억한다.
fn prepare_to_exit(app: &AppHandle) {
    let state = app.state::<App>();
    state.mirrors.stop_all();
    for _ in 0..80 {
        if state.mirrors.is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let _ = app.save_window_state(window_state());
}

fn is_mirroring(app: &AppHandle) -> bool {
    !app.state::<App>().mirrors.is_empty()
}

fn show(app: &AppHandle) {
    app.state::<App>().shown.store(true, SeqCst);
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn is_showing(app: &AppHandle) -> bool {
    app.get_webview_window("main").is_some_and(|window| window.is_visible().unwrap_or(false))
}

/// 실행 인자에 기기가 있으면 그 기기만 열고, 없으면 앱 화면을 보인다.
fn open_as_asked(app: &AppHandle, args: &[String]) {
    match asked_device(args) {
        Some(id) => mirror(app, id),
        None => show(app),
    }
}

fn asked_device(args: &[String]) -> Option<String> {
    let at = args.iter().position(|arg| arg == MIRROR_ARG)?;
    args.get(at + 1).cloned()
}

fn changed(app: &AppHandle) {
    let _ = app.emit("changed", ());
}

/// scrcpy 창에 기기별 이름표를 붙이고 여닫는다.
struct MirrorWindow<'a> {
    app: &'a App,
    identity: Identity<'a>,
}

impl mirrors::Windows for MirrorWindow<'_> {
    fn started(&self, child: &Child) {
        if let Some(job) = &self.app.job {
            let _ = job.add(child);
        }
    }

    fn opened(&self, pid: u32) -> bool {
        let Some(window) = win::window_of(pid) else { return false };
        // 실패하면 작업표시줄에서 다른 scrcpy 창과 묶일 뿐이라 미러링은 계속한다.
        let _ = win::separate_on_taskbar(window, &self.identity);
        true
    }

    fn close(&self, pid: u32) {
        if let Some(window) = win::window_of(pid) {
            win::close(window);
        }
    }
}

/// 기기의 미러링 창을 연다. 이미 열려 있으면 그 창을 앞으로 가져온다.
fn mirror(app: &AppHandle, id: String) {
    // 스레드가 앱보다 오래 살 수 있어 핸들을 따로 갖는다.
    let app = app.clone();
    std::thread::spawn(move || {
        let state = app.state::<App>();
        match run_mirror(&app, &id) {
            Ok(Outcome::Already(Some(pid))) => {
                if let Some(window) = win::window_of(pid) {
                    win::focus(window);
                }
                return;
            }
            Ok(Outcome::Already(None)) => return,
            Ok(Outcome::Ended(End::Closed)) => state.set_health(&id, Health::Ready),
            Ok(Outcome::Ended(end)) => {
                let (reason, look_closer) = explain(&end);
                state.set_health(&id, Health::Problem(reason.clone()));
                show_failure(&app);
                if look_closer && let Some(cause) = current_problem(&id) {
                    state.set_health(&id, Health::Problem(format!("{reason}. {cause}")));
                }
            }
            Err(problem) => {
                state.set_health(&id, Health::Problem(problem.to_string()));
                show_failure(&app);
            }
        }
        changed(&app);
        if !state.shown.load(SeqCst) && state.mirrors.is_empty() {
            app.exit(0);
        }
    });
}

fn run_mirror(app: &AppHandle, id: &str) -> shuung::Result<Outcome> {
    let state = app.state::<App>();
    let shuung = Shuung::open()?;
    let device = shuung.device_by_id(id)?;
    let root = config_dir()?.join("icons");
    let icon = icons::ico(&root, device.color);
    let exe = std::env::current_exe().unwrap_or_default();
    let window =
        MirrorWindow { app: &state, identity: Identity { id, name: &device.name, exe: &exe, icon: &icon } };
    // 다른 도구가 이미 연결해 쓰던 기기는 미러링이 끝나도 끊지 않는다.
    let connected_here = AtomicBool::new(false);
    let prepare = || {
        let already = shuung.is_connected(&device)?;
        let connection = shuung.connect(&device)?;
        connected_here.store(!already, SeqCst);
        let mut command = shuung.mirror_command(&device, &connection)?;
        // 아이콘을 만들지 못하면 scrcpy의 기본 아이콘을 쓴다.
        if icons::prepare(&root, device.color, Some(Path::new(command.get_program()))).is_ok() {
            command.env("SCRCPY_ICON_DIR", icons::folder(&root, device.color));
        }
        Ok(command)
    };
    let finish = || {
        if connected_here.load(SeqCst) {
            let _ = shuung.disconnect(&device);
        }
    };
    state.health().remove(id);
    Ok(state.mirrors.run(id, prepare, &window, finish, || changed(app)))
}

/// 사용자에게 보일 이유와, 휴대폰 상태를 더 알아볼지 여부.
fn explain(end: &End) -> (String, bool) {
    match end {
        End::Closed => (String::new(), false),
        End::NotConnected(problem) => (problem.to_string(), false),
        End::NotOpened => ("화면을 열지 못했습니다. 휴대폰 잠금을 푼 뒤 다시 열어 주세요".into(), true),
        End::Disconnected => ("휴대폰과 연결이 끊겨 화면이 닫혔습니다".into(), true),
    }
}

fn current_problem(id: &str) -> Option<Problem> {
    let check = || {
        let shuung = Shuung::open()?;
        shuung.check(&shuung.device_by_id(id)?)
    };
    check().err()
}

/// 실패한 이유를 볼 수 있게, 앱 화면이 숨어 있으면 띄운다.
fn show_failure(app: &AppHandle) {
    changed(app);
    if !is_showing(app) {
        show(app);
    }
}

/// 오래 걸리는 일을 화면과 다른 스레드에서 한다.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> shuung::Result<T> + Send + 'static,
) -> Result<T, String> {
    let done = tauri::async_runtime::spawn_blocking(work).await;
    done.map_err(|error| error.to_string())?.map_err(|problem| problem.to_string())
}

/// PC의 준비 상태. 모두 준비돼야 메인 화면을 쓴다.
#[tauri::command]
async fn environment(app: AppHandle) -> Result<Vec<Check>, String> {
    let checks = blocking(|| Ok(Tools::find(&config_dir()?).check())).await?;
    app.state::<App>().ready.store(checks.iter().all(|check| check.state == Readiness::Ready), SeqCst);
    Ok(checks)
}

/// 사용자가 고른 scrcpy.exe를 쓴다. 고르지 않으면 false.
#[tauri::command]
async fn choose_scrcpy(app: AppHandle) -> Result<bool, String> {
    blocking(move || {
        let dialog = app.dialog().file().set_title("scrcpy.exe 고르기").add_filter("scrcpy.exe", &["exe"]);
        let Some(path) = dialog.blocking_pick_file().and_then(|file| file.into_path().ok()) else {
            return Ok(false);
        };
        shuung::choose_scrcpy(&config_dir()?, &path)?;
        Ok(true)
    })
    .await
}

/// 공식 다운로드 페이지를 기본 브라우저로 연다.
#[tauri::command]
fn open_page(item: &str) -> Result<(), String> {
    let page = match item {
        "tailscale" => "https://tailscale.com/download/windows",
        "scrcpy" | "adb" => "https://github.com/Genymobile/scrcpy/releases/latest",
        _ => return Err("알 수 없는 항목입니다".into()),
    };
    browse(page).map_err(|error| format!("브라우저를 열지 못했습니다: {error}"))
}

fn browse(page: &str) -> std::io::Result<()> {
    std::process::Command::new("explorer.exe").arg(page).spawn().map(|_| ())
}

#[tauri::command]
async fn devices(app: AppHandle) -> Result<Vec<DeviceView>, String> {
    blocking(move || {
        let state = app.state::<App>();
        let view = |device: Device| DeviceView {
            phase: state.mirrors.phase(&device.id),
            health: state.health().get(&device.id).cloned().unwrap_or(Health::Unknown),
            picture: device.color,
            id: device.id,
            name: device.name,
            model: device.model,
            options: device.options,
            agent: device.agent,
        };
        Ok(Shuung::open()?.devices()?.into_iter().map(view).collect())
    })
    .await
}

/// 열려 있지 않은 기기에 연결할 수 있는지 동시에 물어본다. 결과는 기기마다 나오는 대로 화면에 반영한다.
#[tauri::command]
async fn check_devices(app: AppHandle) -> Result<(), String> {
    blocking(move || {
        let state = app.state::<App>();
        let shuung = Shuung::open()?;
        let mut waiting = shuung.devices()?;
        waiting.retain(|device| {
            state.mirrors.phase(&device.id).is_none() && state.health().get(&device.id) != Some(&Health::Checking)
        });
        for device in &waiting {
            state.set_health(&device.id, Health::Checking);
        }
        changed(&app);
        std::thread::scope(|scope| {
            for device in &waiting {
                scope.spawn(|| {
                    let result = shuung.check(device);
                    let health = result.map_or_else(|problem| Health::Problem(problem.to_string()), |_| Health::Ready);
                    // 그사이 미러링을 시작했으면 그쪽 결과가 우선이다.
                    if state.health().get(&device.id) == Some(&Health::Checking) {
                        state.set_health(&device.id, health);
                    }
                    changed(&app);
                });
            }
        });
        Ok(())
    })
    .await
}

#[tauri::command]
async fn find_phones(app: AppHandle) -> Result<Vec<PhoneView>, String> {
    blocking(move || {
        let shuung = Shuung::open()?;
        let found = shuung.find_phones()?;
        let devices = shuung.devices()?;
        let view = |peer: &Peer| PhoneView {
            phone: peer.name.to_owned(),
            registered: devices.iter().find(|device| device.address == peer.address).map(|device| device.name.to_owned()),
        };
        let views = found.iter().map(view).collect();
        *app.state::<App>().phones.lock().unwrap_or_else(PoisonError::into_inner) = found;
        Ok(views)
    })
    .await
}

/// 휴대폰에서 허용할 때까지 기다린다. 확인 번호는 `confirm-number` 이벤트로 보낸다.
#[tauri::command]
async fn register(app: AppHandle, phone: String, name: String) -> Result<(), String> {
    blocking(move || {
        let state = app.state::<App>();
        let phones = state.phones.lock().unwrap_or_else(PoisonError::into_inner);
        let peer = phones.iter().find(|peer| peer.name == phone).cloned();
        // 응답을 기다리는 동안 다른 기기를 찾을 수 있게 잠금을 먼저 푼다.
        drop(phones);
        let peer = peer.ok_or(Problem::AppNotResponding)?;
        let device = Shuung::open()?.register(&peer, name.trim(), |number| {
            let _ = app.emit("confirm-number", number);
        })?;
        state.set_health(&device.id, Health::Ready);
        changed(&app);
        Ok(())
    })
    .await
}

#[tauri::command]
fn start_mirror(app: AppHandle, id: String) {
    mirror(&app, id);
}

#[tauri::command]
fn stop_mirror(state: State<App>, id: &str) {
    state.mirrors.stop(id);
}

/// 이름, 옵션과 에이전트 허용을 함께 저장한다. 하나라도 잘못되면 모두 바꾸지 않는다.
#[tauri::command]
async fn save_device(
    app: AppHandle,
    id: String,
    name: String,
    options: MirrorOptions,
    agent: Access,
) -> Result<(), String> {
    blocking(move || {
        let shuung = Shuung::open()?;
        let device = shuung.device_by_id(&id)?;
        options.args()?;
        shuung.rename(&device, name.trim())?;
        shuung.set_options(&device, options)?;
        shuung.set_agent(&device, agent)?;
        changed(&app);
        Ok(())
    })
    .await
}

#[tauri::command]
async fn remove_device(app: AppHandle, id: String) -> Result<(), String> {
    blocking(move || {
        let state = app.state::<App>();
        if state.mirrors.phase(&id).is_some() {
            return Err(Problem::MirrorOpen);
        }
        let shuung = Shuung::open()?;
        shuung.remove(&shuung.device_by_id(&id)?)?;
        state.health().remove(&id);
        changed(&app);
        Ok(())
    })
    .await
}

/// 바탕화면에 이 기기를 바로 여는 바로가기를 만들고 파일 이름을 돌려준다.
#[tauri::command]
async fn create_shortcut(app: AppHandle, id: String) -> Result<String, String> {
    let desktop = app.path().desktop_dir().map_err(|error| error.to_string())?;
    blocking(move || {
        let device = Shuung::open()?.device_by_id(&id)?;
        let failed = |error: String| Problem::Store(format!("바로가기를 만들지 못했습니다: {error}"));
        let root = config_dir()?.join("icons");
        icons::prepare(&root, device.color, None).map_err(|error| failed(error.to_string()))?;
        let exe = std::env::current_exe().map_err(|error| failed(error.to_string()))?;
        let path = shortcut_path(&desktop, &device.name);
        let identity =
            Identity { id: &device.id, name: &device.name, exe: &exe, icon: &icons::ico(&root, device.color) };
        win::create_shortcut(&path, &identity).map_err(|error| failed(error.message()))?;
        Ok(path.file_stem().unwrap_or_default().to_string_lossy().into_owned())
    })
    .await
}

/// 기기 이름에서 파일 이름에 쓸 수 없는 글자를 바꾼다.
fn shortcut_path(folder: &Path, name: &str) -> PathBuf {
    folder.join(format!("{} - 슈웅.lnk", name.replace(['\\', '/', ':', '*', '?', '"', '<', '>', '|'], "_")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_device_from_arguments() {
        let args = |list: &[&str]| list.iter().map(|arg| arg.to_string()).collect::<Vec<_>>();
        assert_eq!(asked_device(&args(&["app.exe"])), None);
        assert_eq!(asked_device(&args(&["app.exe", "--mirror"])), None);
        assert_eq!(asked_device(&args(&["app.exe", "--mirror", "0a1b2c3d"])), Some("0a1b2c3d".into()));
    }

    #[test]
    fn shortcut_name_is_a_valid_file_name() {
        assert_eq!(shortcut_path(Path::new("x"), r"집\폰: 1/2"), Path::new("x").join("집_폰_ 1_2 - 슈웅.lnk"));
    }
}
