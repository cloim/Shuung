//! 알림 영역 아이콘과 메뉴. 등록한 휴대폰을 메뉴에 두어 앱 화면을 거치지 않고 연다.

use std::sync::{Mutex, PoisonError};

use shuung::Shuung;
use tauri::menu::{MenuBuilder, MenuItem, MenuItemBuilder, Submenu, SubmenuBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Wry};

use crate::mirrors::Phase;
use crate::{App, mirror, quit, show, update};

/// 휴대폰 항목의 메뉴 ID. 뒤에 기기 ID를 붙인다.
const PHONE: &str = "phone:";

struct Phones {
    /// 기기가 늘어도 첫 메뉴가 길어지지 않게 하위 메뉴에 모은다.
    menu: Submenu<Wry>,
    /// 지금 하위 메뉴에 있는 기기 ID와 항목.
    items: Mutex<Vec<(String, MenuItem<Wry>)>>,
}

pub fn add(app: &AppHandle) -> tauri::Result<()> {
    let item = |id: &str, text: &str| MenuItemBuilder::with_id(id, text).build(app);
    let update = item("update", "업데이트 확인")?;
    let phones = SubmenuBuilder::new(app, "휴대폰 화면 열기").enabled(false).build()?;
    let menu = MenuBuilder::new(app)
        .item(&update)
        .separator()
        .items(&[&item("open", "열기")?, &phones, &item("setup", "환경 점검")?])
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
        id => {
            if let Some(id) = id.strip_prefix(PHONE) {
                mirror(app, id.to_owned());
            }
        }
    })
    .on_tray_icon_event(|tray, event| match event {
        TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } => {
            show(tray.app_handle());
        }
        TrayIconEvent::Click { button: MouseButton::Right, .. } => update::menu_opened(tray.app_handle()),
        _ => {}
    })
    .build(app)?;
    app.manage(Phones { menu: phones, items: Mutex::default() });
    refresh_phones(app);
    update::start(app, update);
    Ok(())
}

/// 메뉴의 휴대폰을 지금 등록한 기기와 상태에 맞춘다.
/// 메뉴는 주 스레드에서 바뀌므로, 주 스레드가 잠금을 기다리지 않게 다른 스레드에서 한다.
pub fn refresh_phones(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let phones = app.state::<Phones>();
        // 잠근 뒤에 읽어야 겹쳐 불려도 마지막 상태가 남는다.
        let mut items = phones.items.lock().unwrap_or_else(PoisonError::into_inner);
        // 목록을 읽지 못하면 있던 항목을 그대로 둔다. 이유는 앱 화면에 나온다.
        let Ok(devices) = Shuung::open().and_then(|shuung| shuung.devices()) else { return };
        let mirrors = &app.state::<App>().mirrors;
        let wanted: Vec<_> = devices
            .into_iter()
            .map(|device| {
                let (text, enabled) = label(&device.name, mirrors.phase(&device.id));
                (device.id, text, enabled)
            })
            .collect();
        let _ = phones.apply(&app, &mut items, wanted);
    });
}

impl Phones {
    fn apply(
        &self,
        app: &AppHandle,
        items: &mut Vec<(String, MenuItem<Wry>)>,
        wanted: Vec<(String, String, bool)>,
    ) -> tauri::Result<()> {
        if items.iter().map(|(id, _)| id).eq(wanted.iter().map(|(id, ..)| id)) {
            for ((_, item), (_, text, enabled)) in items.iter().zip(wanted) {
                item.set_text(text)?;
                item.set_enabled(enabled)?;
            }
            return Ok(());
        }
        for (_, item) in items.drain(..) {
            self.menu.remove(&item)?;
        }
        for (id, text, enabled) in wanted {
            let item = MenuItemBuilder::with_id(format!("{PHONE}{id}"), text).enabled(enabled).build(app)?;
            self.menu.append(&item)?;
            items.push((id, item));
        }
        self.menu.set_enabled(!items.is_empty())
    }
}

/// 메뉴에 보일 글과 누를 수 있는지 여부. 열려 있는 기기를 누르면 그 창을 앞으로 가져온다.
fn label(name: &str, phase: Option<Phase>) -> (String, bool) {
    // 메뉴에서 &는 단축키 표시라 두 번 써야 그대로 보인다.
    let name = name.replace('&', "&&");
    match phase {
        None => (name, true),
        Some(Phase::Starting) => (format!("{name} (여는 중)"), false),
        Some(Phase::Running) => (format!("{name} (보는 중)"), true),
        Some(Phase::Closing) => (format!("{name} (닫는 중)"), false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_follow_the_phase() {
        let cases = [
            (None, "집폰", true),
            (Some(Phase::Starting), "집폰 (여는 중)", false),
            (Some(Phase::Running), "집폰 (보는 중)", true),
            (Some(Phase::Closing), "집폰 (닫는 중)", false),
        ];
        for (phase, text, enabled) in cases {
            assert_eq!(label("집폰", phase), (text.to_string(), enabled));
        }
        assert_eq!(label("A&B", None).0, "A&&B");
    }
}
