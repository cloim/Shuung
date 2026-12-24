//! 에이전트에게 보여 줄 휴대폰 화면 읽기. 보호해야 할 화면이면 내용을 가져오지 않는다.

use std::fmt::Write;
use std::io::Cursor;

use image::ImageFormat;
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;

use crate::{Problem, Result};

/// 잠금 상태, 맨 앞의 앱과 창마다의 주인, 보안 표시, 보이는지 여부만 뽑는다.
pub(crate) const LOOK: &str = "dumpsys window | grep -E '^ +(showing|screenState|fl|isVisible|mCurrentFocus)=|^ +Window #|package='";

/// 캡처를 막는 창. 은행, 인증서, 비밀번호 앱은 대부분 이 표시를 쓴다.
const FLAG_SECURE: u32 = 0x2000;

/// 보안 표시가 없어도 가리는 앱. 패키지 이름에 이 말이 들어 있으면 가린다.
const PROTECTED: [&str; 11] = [
    "bank", "card", "pay", "wallet", "securities", "toss", "authenticator", "password", "samsungpass", "bitwarden",
    "keepass",
];

/// 그림의 긴 변. 글자를 읽을 수 있으면서 에이전트가 받을 수 있는 크기다.
const LONG_SIDE: u32 = 1568;
const MAX_ELEMENTS: usize = 400;

pub struct Screenshot {
    pub jpeg: Vec<u8>,
    pub size: (u32, u32),
    /// 휴대폰 화면의 실제 크기.
    pub screen: (u32, u32),
}

#[derive(Default)]
struct Window<'a> {
    title: &'a str,
    package: &'a str,
    secure: bool,
    visible: bool,
}

/// 읽어도 되는 화면이면 맨 앞에 있는 앱의 패키지 이름. 상태를 알 수 없으면 읽지 않는다.
pub(crate) fn readable_app(look: &str) -> Result<String> {
    let mut windows: Vec<Window> = Vec::new();
    let (mut locked, mut awake, mut focus, mut flags_seen) = (None, None, None, false);
    for line in look.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("Window #") {
            // `Window #3 Window{1a2b u0 제목}:`
            let title = rest.split_once(" u0 ").map_or("", |(_, title)| title.trim_end_matches([':', '}']));
            windows.push(Window { title, ..Default::default() });
        } else if let Some(value) = line.strip_prefix("showing=") {
            locked.get_or_insert(value == "true");
        } else if let Some(value) = line.strip_prefix("screenState=") {
            awake.get_or_insert(value == "SCREEN_STATE_ON");
        } else if let Some(value) = line.strip_prefix("mCurrentFocus=") {
            focus = app_of(value).or(focus);
        } else if let Some(window) = windows.last_mut() {
            if let Some(flags) = line.strip_prefix("fl=") {
                flags_seen = true;
                window.secure = is_secure(flags);
            } else if let Some(value) = line.strip_prefix("isVisible=") {
                window.visible = value == "true";
            } else if let Some((_, rest)) = line.split_once("package=") {
                window.package = rest.split_whitespace().next().unwrap_or_default();
            }
        }
    }
    let (Some(locked), Some(awake), true) = (locked, awake, flags_seen) else { return Err(Problem::ScreenUnknown) };
    if locked || !awake {
        return Err(Problem::ScreenLocked);
    }
    let mut visible = windows.iter().filter(|window| window.visible).peekable();
    if visible.peek().is_none() {
        return Err(Problem::ScreenUnknown);
    }
    // 화면을 나눠 쓰거나 작은 창으로 떠 있어도 보이는 창은 모두 확인한다.
    if visible.any(|window| window.secure || window.title == "NotificationShade" || is_protected(window.package)) {
        return Err(Problem::ScreenProtected);
    }
    focus.map(str::to_owned).ok_or(Problem::ScreenUnknown)
}

/// `Window{1a2b u0 com.example/com.example.Main}`에서 `com.example`.
fn app_of(focus: &str) -> Option<&str> {
    let (_, title) = focus.split_once(" u0 ")?;
    title.split(['/', '}', ' ']).next().filter(|app| !app.is_empty())
}

/// 기기에 따라 16진수나 이름으로 나온다.
fn is_secure(flags: &str) -> bool {
    let first = flags.split_whitespace().next().unwrap_or_default();
    match u32::from_str_radix(first.trim_start_matches("0x"), 16) {
        Ok(bits) => bits & FLAG_SECURE != 0,
        Err(_) => flags.split([' ', '|']).any(|name| name == "SECURE" || name == "FLAG_SECURE"),
    }
}

fn is_protected(package: &str) -> bool {
    let package = package.to_ascii_lowercase();
    PROTECTED.iter().any(|word| package.contains(word))
}

/// `uiautomator dump` 결과에서 글이 있거나 누를 수 있는 것만 한 줄씩 적는다.
pub(crate) fn describe(dump: &str) -> Result<String> {
    let start = dump.find("<?xml").ok_or(Problem::ScreenMoving)?;
    let end = dump.rfind("</hierarchy>").ok_or(Problem::ScreenMoving)? + "</hierarchy>".len();
    let xml = dump.get(start..end).ok_or(Problem::ScreenMoving)?;
    let tree = roxmltree::Document::parse(xml).map_err(|_| Problem::ScreenMoving)?;
    let mut text = String::new();
    let mut count = 0;
    for node in tree.descendants().filter(|node| node.has_tag_name("node")) {
        let get = |name| node.attribute(name).unwrap_or_default();
        let is = |name| get(name) == "true";
        let class = get("class").rsplit('.').next().unwrap_or_default();
        let states = ["clickable", "scrollable", "checkable", "checked", "selected", "focused"];
        let states: Vec<_> = states.into_iter().filter(|state| is(state)).collect();
        // 입력한 비밀번호는 가려진 글자 수도 알리지 않는다.
        let label = if is("password") { "" } else { get("text") };
        let useful = !label.is_empty() || !get("content-desc").is_empty() || class == "EditText" || !states.is_empty();
        let Some([left, top, right, bottom]) = bounds(get("bounds")) else { continue };
        if !useful || left >= right || top >= bottom {
            continue;
        }
        count += 1;
        if count > MAX_ELEMENTS {
            text.push_str("(뒤는 생략했습니다)\n");
            break;
        }
        let _ = write!(text, "[{left},{top},{right},{bottom}] {class}");
        for (name, value) in [("text", label), ("desc", get("content-desc"))] {
            if !value.is_empty() {
                let _ = write!(text, " {name}={value:?}");
            }
        }
        if let Some((_, id)) = get("resource-id").split_once(":id/") {
            let _ = write!(text, " #{id}");
        }
        if is("password") {
            text.push_str(" password");
        }
        for state in states {
            let _ = write!(text, " {state}");
        }
        text.push('\n');
    }
    Ok(text)
}

/// `[0,76][1080,2400]`
fn bounds(value: &str) -> Option<[i32; 4]> {
    let mut numbers = value.split(['[', ']', ',']).filter(|part| !part.is_empty()).map(|part| part.parse().ok());
    Some([numbers.next()??, numbers.next()??, numbers.next()??, numbers.next()??])
}

/// 휴대폰이 보낸 PNG를 줄인다.
pub(crate) fn shrink(png: &[u8]) -> Result<Screenshot> {
    let failed = |_| Problem::ScreenUnknown;
    let picture = image::load(Cursor::new(png), ImageFormat::Png).map_err(failed)?;
    let screen = (picture.width(), picture.height());
    let picture = if screen.0.max(screen.1) > LONG_SIDE {
        picture.resize(LONG_SIDE, LONG_SIDE, FilterType::Triangle)
    } else {
        picture
    }
    .into_rgb8();
    let mut jpeg = Vec::new();
    picture.write_with_encoder(JpegEncoder::new_with_quality(&mut jpeg, 80)).map_err(failed)?;
    Ok(Screenshot { jpeg, size: picture.dimensions(), screen })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(locked: bool, windows: &[(&str, &str, &str, bool)]) -> String {
        let mut text = format!("      showing={locked}\n      screenState=SCREEN_STATE_ON\n");
        for (index, (title, package, flags, visible)) in windows.iter().enumerate() {
            let _ = write!(
                text,
                "  Window #{index} Window{{1a2b u0 {title}}}:\n    mOwnerUid=1 showForAllUsers=false package={package} appop=NONE\n      fl={flags}\n    isVisible={visible}\n"
            );
        }
        text + "  mCurrentFocus=Window{1a2b u0 com.example.memo/com.example.memo.Main}\n"
    }

    const MEMO: (&str, &str, &str, bool) = ("com.example.memo/com.example.memo.Main", "com.example.memo", "81810100", true);

    #[test]
    fn ordinary_screen_is_readable() {
        let hidden = [("NotificationShade", "com.android.systemui", "81840048", false), ("x", "com.example.bank", "2000", false)];
        assert_eq!(readable_app(&look(false, &[hidden[0], MEMO, hidden[1]])), Ok("com.example.memo".into()));
    }

    #[test]
    fn protected_screens_are_not_read() {
        let covered = [
            ("a", "com.example.any", "81812100", true),
            ("a", "com.example.any", "LAYOUT_IN_SCREEN SECURE HARDWARE_ACCELERATED", true),
            ("a", "kr.example.SmartBank", "81810100", true),
            ("NotificationShade", "com.android.systemui", "81840048", true),
        ];
        for window in covered {
            assert_eq!(readable_app(&look(false, &[MEMO, window])), Err(Problem::ScreenProtected), "{window:?}");
        }
        assert_eq!(readable_app(&look(true, &[MEMO])), Err(Problem::ScreenLocked));
        assert_eq!(readable_app(&look(false, &[MEMO]).replace("STATE_ON", "STATE_OFF")), Err(Problem::ScreenLocked));
    }

    #[test]
    fn unknown_state_is_not_read() {
        let good = look(false, &[MEMO]);
        for missing in ["showing=", "screenState=", "fl=", "isVisible=", "mCurrentFocus="] {
            assert_eq!(readable_app(&good.replace(missing, "other=")), Err(Problem::ScreenUnknown), "{missing}");
        }
        assert_eq!(readable_app(""), Err(Problem::ScreenUnknown));
    }

    #[test]
    fn describes_text_and_controls_but_not_passwords() {
        let node = |rest: &str| format!(r#"<node class="android.widget.TextView" bounds="[0,10][100,50]" {rest} />"#);
        let dump = format!(
            "<?xml version='1.0' encoding='UTF-8' ?><hierarchy rotation=\"0\">{}{}{}{}</hierarchy>UI hierchary dumped to: /dev/tty",
            node(r#"text="안녕 &quot;나&quot;" resource-id="com.example:id/title""#),
            node(r#"text="" content-desc="보내기" clickable="true""#),
            node(r#"text="••••" password="true" clickable="true""#),
            node(r#"text="" clickable="false""#),
        );
        let expected = "[0,10,100,50] TextView text=\"안녕 \\\"나\\\"\" #title\n\
            [0,10,100,50] TextView desc=\"보내기\" clickable\n\
            [0,10,100,50] TextView password clickable\n";
        assert_eq!(describe(&dump).as_deref(), Ok(expected));
        assert_eq!(describe("ERROR: could not get idle state."), Err(Problem::ScreenMoving));
    }

    #[test]
    fn large_picture_is_shrunk() -> std::result::Result<(), Box<dyn std::error::Error>> {
        let mut png = Vec::new();
        image::RgbaImage::new(1440, 3120).write_to(&mut Cursor::new(&mut png), ImageFormat::Png)?;
        let shot = shrink(&png)?;
        assert_eq!((shot.screen, shot.size.1), ((1440, 3120), LONG_SIDE));
        assert!(shot.jpeg.starts_with(&[0xFF, 0xD8]));
        assert!(shrink(b"not a png").is_err());
        Ok(())
    }
}
