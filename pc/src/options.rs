//! 기기별 미러링 옵션. 자주 쓰는 것은 필드로, 나머지는 허용 목록에 있는 scrcpy 옵션만 받는다.

use serde::{Deserialize, Serialize};

use crate::{Problem, Result};

/// 기본값은 S24U에서 쓰던 옵션 8개와 같다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MirrorOptions {
    /// 화면의 긴 쪽 픽셀 수. 없으면 휴대폰 해상도 그대로.
    pub max_size: Option<u16>,
    pub video_mbps: u8,
    /// 없으면 제한하지 않는다.
    pub max_fps: Option<u8>,
    pub audio: bool,
    /// PC 키보드를 휴대폰에 연결한 실제 키보드처럼 쓴다.
    pub physical_keyboard: bool,
    pub turn_screen_off: bool,
    /// 미러링하는 동안의 자동 화면 꺼짐 시간(분). 없으면 휴대폰 설정을 따른다.
    pub screen_timeout_minutes: Option<u16>,
    pub power_off_on_close: bool,
    /// 띄어쓰기로 구분한 추가 scrcpy 옵션.
    pub extra: String,
}

impl Default for MirrorOptions {
    fn default() -> Self {
        Self {
            max_size: Some(1024),
            video_mbps: 2,
            max_fps: Some(45),
            audio: false,
            physical_keyboard: true,
            turn_screen_off: true,
            screen_timeout_minutes: Some(30),
            power_off_on_close: true,
            extra: String::new(),
        }
    }
}

impl MirrorOptions {
    pub fn args(&self) -> Result<Vec<String>> {
        let wrong = |what: &str| Problem::BadOption(format!("{what} 값이 올바르지 않습니다"));
        let mut args = Vec::new();
        if let Some(size) = self.max_size {
            if !(240..=8192).contains(&size) {
                return Err(wrong("화면 크기"));
            }
            args.push(format!("--max-size={size}"));
        }
        if !(1..=100).contains(&self.video_mbps) {
            return Err(wrong("화질"));
        }
        args.push(format!("--video-bit-rate={}M", self.video_mbps));
        if let Some(fps) = self.max_fps {
            if !(1..=240).contains(&fps) {
                return Err(wrong("움직임"));
            }
            args.push(format!("--max-fps={fps}"));
        }
        if !self.audio {
            args.push("--no-audio".into());
        }
        if self.physical_keyboard {
            args.push("--keyboard=uhid".into());
        }
        if self.turn_screen_off {
            args.push("-S".into());
        }
        if let Some(minutes) = self.screen_timeout_minutes {
            if !(1..=1440).contains(&minutes) {
                return Err(wrong("자동 화면 꺼짐"));
            }
            args.push(format!("--screen-off-timeout={}", u32::from(minutes) * 60));
        }
        if self.power_off_on_close {
            args.push("--power-off-on-close".into());
        }
        args.extend(extra_args(&self.extra)?);
        Ok(args)
    }
}

/// 값이 없는 옵션.
const FLAGS: &[&str] = &[
    "--always-on-top", "--audio-dup", "--disable-screensaver", "--fullscreen", "--keep-active", "--legacy-paste",
    "--no-clipboard-autosync", "--no-control", "--no-key-repeat", "--no-mouse-hover", "--no-power-on",
    "--no-vd-destroy-content", "--no-vd-system-decorations", "--prefer-text", "--raw-key-events", "--show-touches",
    "--stay-awake", "--window-borderless",
];

/// 값이 있어야 하는 옵션.
const VALUES: &[&str] = &[
    "--angle", "--audio-bit-rate", "--audio-buffer", "--audio-codec", "--audio-source", "--background-color",
    "--capture-orientation", "--crop", "--display-id", "--display-ime-policy", "--display-orientation", "--gamepad",
    "--mouse", "--mouse-bind", "--new-display", "--orientation", "--render-driver", "--render-fit", "--start-app",
    "--video-buffer", "--video-codec", "--video-encoder", "--window-height", "--window-width", "--window-x",
    "--window-y",
];

/// 화면의 다른 설정과 겹치는 옵션. 뒤에 적은 값이 이겨서 화면 표시와 달라지므로 받지 않는다.
const IN_SETTINGS: &[&str] = &[
    "--max-size", "--video-bit-rate", "--max-fps", "--no-audio", "--keyboard", "--turn-screen-off",
    "--screen-off-timeout", "--power-off-on-close",
];

/// scrcpy는 `--ser`처럼 줄인 이름도 받으므로 금지 목록으로는 기기 선택 옵션을 막을 수 없다.
/// 그래서 정확한 전체 이름이 허용 목록에 있는 것만 통과시킨다.
fn extra_args(text: &str) -> Result<Vec<String>> {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    if tokens.len() > 40 {
        return Err(Problem::BadOption("추가 옵션이 너무 많습니다".into()));
    }
    tokens.into_iter().map(|token| check(token).map(|()| token.to_owned())).collect()
}

fn check(token: &str) -> Result<()> {
    let refuse = |reason: &str| Err(Problem::BadOption(format!("{token}: {reason}")));
    let (name, value) = token.split_once('=').map_or((token, None), |(name, value)| (name, Some(value)));
    if IN_SETTINGS.contains(&name) {
        return refuse("위의 설정에서 바꿔 주세요");
    }
    match value {
        None if FLAGS.contains(&name) || name == "--new-display" => Ok(()),
        // aoa는 ADB를 거치지 않고 USB로 연결된 기기를 직접 잡는다.
        Some("aoa") => refuse("USB 연결 전용이라 쓸 수 없습니다"),
        Some(value) if VALUES.contains(&name) => {
            let allowed = |c: char| c.is_ascii_alphanumeric() || "_.:,+/?-".contains(c);
            if (1..=80).contains(&value.len()) && value.chars().all(allowed) {
                Ok(())
            } else {
                refuse("값이 올바르지 않습니다")
            }
        }
        None if VALUES.contains(&name) => refuse("=을 붙여 값을 적어 주세요"),
        _ => refuse("쓸 수 없는 옵션입니다"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_extra(extra: &str) -> Result<Vec<String>> {
        MirrorOptions { extra: extra.into(), ..Default::default() }.args()
    }

    #[test]
    fn default_is_the_eight_options_used_for_s24u() {
        let expected = "--max-size=1024 --video-bit-rate=2M --max-fps=45 --no-audio --keyboard=uhid -S \
            --screen-off-timeout=1800 --power-off-on-close";
        let expected: Vec<String> = expected.split_whitespace().map(str::to_owned).collect();
        assert_eq!(MirrorOptions::default().args(), Ok(expected));
    }

    #[test]
    fn everything_can_be_turned_off() {
        let options = MirrorOptions {
            max_size: None,
            video_mbps: 8,
            max_fps: None,
            audio: true,
            physical_keyboard: false,
            turn_screen_off: false,
            screen_timeout_minutes: None,
            power_off_on_close: false,
            extra: String::new(),
        };
        assert_eq!(options.args(), Ok(vec!["--video-bit-rate=8M".to_owned()]));
    }

    #[test]
    fn accepts_listed_extra_options() -> Result<()> {
        let args = with_extra(" --stay-awake  --start-app=+?firefox --new-display --new-display=1920x1080/420 ")?;
        assert_eq!(args[8..], ["--stay-awake", "--start-app=+?firefox", "--new-display", "--new-display=1920x1080/420"]);
        Ok(())
    }

    #[test]
    fn refuses_options_that_change_device_or_route() {
        for option in [
            "-s", "-sTEST", "-d", "-e", "-Se", "--serial=TEST", "--serial", "--ser=TEST", "--select-usb", "--select-u",
            "--select-tcpip", "--tcpip", "--tcpip=192.0.2.1", "--tcp=192.0.2.1", "--otg", "--ot", "--port=1", "-p1",
            "--tunnel-host=192.0.2.1", "--tunnel-port=1", "--force-adb-forward", "--kill-adb-on-close", "--kill",
            "--window-title=x", "--window-t=x", "--shortcut-mod=lctrl", "--push-target=/x", "--list-displays",
            "--record=x.mp4", "--no-window", "--no-video", "--version", "-h", "--help", "--mouse=aoa", "--gamepad=aoa",
            "-K", "-M", "-G", "192.0.2.1:5555", "--", "-",
        ] {
            assert!(matches!(with_extra(option), Err(Problem::BadOption(_))), "{option}");
        }
    }

    #[test]
    fn refuses_duplicates_of_settings_and_bad_values() {
        for option in [
            "--max-size=800", "--keyboard=aoa", "--keyboard=sdk", "--no-audio", "--power-off-on-close", "--crop=",
            "--crop", "--crop=a|b", "--stay-awake=1", "--start-app=\"x\"",
        ] {
            assert!(matches!(with_extra(option), Err(Problem::BadOption(_))), "{option}");
        }
        assert!(MirrorOptions { max_size: Some(1), ..Default::default() }.args().is_err());
        assert!(MirrorOptions { video_mbps: 0, ..Default::default() }.args().is_err());
        assert!(MirrorOptions { max_fps: Some(0), ..Default::default() }.args().is_err());
        assert!(MirrorOptions { screen_timeout_minutes: Some(0), ..Default::default() }.args().is_err());
    }
}
