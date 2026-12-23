//! 슈웅 전용 ADB 서버.
//!
//! 사용자가 쓰는 기본 서버(5037)와 따로 띄우고 USB, 에뮬레이터, mDNS 탐색을 모두 끈다.
//! 그래서 이 서버에는 슈웅이 Tailscale 주소로 연결한 기기만 있고, 같은 Wi-Fi 기기에 자동 연결하지 않는다.

use std::io::Read;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

use crate::phone::hex;
use crate::{Problem, Result, TailnetAddr, command};

pub struct Adb {
    program: PathBuf,
}

impl Adb {
    /// 슈웅 전용 서버의 포트. 기기를 다루는 다른 프로그램에는 `ANDROID_ADB_SERVER_PORT`로 넘긴다.
    pub const PORT: u16 = 5148;

    pub fn new(program: PathBuf) -> Self {
        Self { program }
    }

    /// 연결하고 ADB 일련번호를 돌려준다.
    pub(crate) fn connect(&self, phone: TailnetAddr, port: u16) -> Result<String> {
        let target = SocketAddr::new(phone.ip(), port).to_string();
        // 무선 디버깅을 껐다 켜면 포트가 바뀐다. 이 휴대폰의 끊긴 연결과 옛 포트를 정리한다.
        for (serial, state) in self.connections(phone)? {
            if serial != target || state != "device" {
                self.run(&["disconnect", &serial])?;
            }
        }
        // adb는 실패해도 종료 코드 0을 줄 수 있어 실제 상태로 판단한다.
        self.run(&["connect", &target])?;
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if self.connections(phone)?.iter().any(|(serial, state)| *serial == target && state == "device") {
                return Ok(target);
            }
            if Instant::now() > deadline {
                self.disconnect(phone)?;
                return Err(Problem::AdbRefused);
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }

    /// 이 휴대폰에 만든 연결만 끊는다.
    pub(crate) fn disconnect(&self, phone: TailnetAddr) -> Result<()> {
        for (serial, _) in self.connections(phone)? {
            self.run(&["disconnect", &serial])?;
        }
        Ok(())
    }

    pub(crate) fn is_connected(&self, phone: TailnetAddr) -> Result<bool> {
        Ok(self.connections(phone)?.iter().any(|(_, state)| state == "device"))
    }

    /// 연결된 기기의 모델과 일련번호 해시.
    pub(crate) fn identity(&self, serial: &str) -> Result<(String, String)> {
        let output = self.run(&["-s", serial, "shell", "getprop ro.product.model; getprop ro.serialno"])?;
        let mut lines = output.lines().map(str::trim);
        match (lines.next(), lines.next()) {
            (Some(model), Some(id)) if !model.is_empty() && !id.is_empty() => {
                Ok((model.to_owned(), hex(&Sha256::digest(id))))
            }
            _ => Err(Problem::WrongDevice),
        }
    }

    fn connections(&self, phone: TailnetAddr) -> Result<Vec<(String, String)>> {
        self.start()?;
        Ok(connections_of(&self.run(&["devices"])?, phone))
    }

    /// 서버가 이미 떠 있으면 아무 일도 하지 않는다.
    fn start(&self) -> Result<()> {
        // 상주하는 서버가 출력 파이프를 물고 있으면 파이프를 읽는 쪽이 끝나지 않는다.
        // 그래서 다른 명령보다 먼저 출력 없이 띄우고, 이 프로그램의 표준 입출력도 물려주지 않는다.
        keep_standard_handles();
        let status = self.adb(&["start-server"]).stdout(Stdio::null()).stderr(Stdio::null()).status();
        match status {
            Ok(status) if status.success() => Ok(()),
            Ok(_) => Err(Problem::Adb("전용 서버를 시작하지 못했습니다".into())),
            Err(error) => Err(Problem::Adb(error.to_string())),
        }
    }

    fn adb(&self, args: &[&str]) -> std::process::Command {
        let mut adb = command(&self.program);
        adb.args(["-P", &Self::PORT.to_string()]).args(args).stdin(Stdio::null());
        for name in ["ADB_SERVER_SOCKET", "ANDROID_ADB_SERVER_ADDRESS", "ANDROID_ADB_SERVER_PORT", "ADB_TRACE"] {
            adb.env_remove(name);
        }
        for name in ["ADB_MDNS", "ADB_MDNS_AUTO_CONNECT", "ADB_USB", "ADB_EMU"] {
            adb.env(name, "0");
        }
        adb
    }

    fn run(&self, args: &[&str]) -> Result<String> {
        let failed = |error: std::io::Error| Problem::Adb(error.to_string());
        let mut child = self.adb(args).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(failed)?;
        let Some(mut stdout) = child.stdout.take() else {
            return Err(Problem::Adb("출력을 읽지 못했습니다".into()));
        };
        let reader = std::thread::spawn(move || {
            let mut text = String::new();
            stdout.read_to_string(&mut text).map(|_| text)
        });
        let deadline = Instant::now() + Duration::from_secs(10);
        while child.try_wait().map_err(failed)?.is_none() {
            if Instant::now() > deadline {
                child.kill().map_err(failed)?;
                child.wait().map_err(failed)?;
                return Err(Problem::Adb("응답 시간이 지났습니다".into()));
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        match reader.join() {
            Ok(text) => text.map_err(failed),
            Err(_) => Err(Problem::Adb("출력을 읽지 못했습니다".into())),
        }
    }
}

/// 이 프로세스가 받은 표준 입출력 핸들을 자식 프로세스가 물려받지 않게 한다.
/// `Stdio`로 직접 넘기는 핸들은 std가 따로 복제하므로 영향이 없다.
fn keep_standard_handles() {
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation};
        let handles =
            [std::io::stdin().as_raw_handle(), std::io::stdout().as_raw_handle(), std::io::stderr().as_raw_handle()];
        for handle in handles {
            // SAFETY: 이 프로세스의 표준 핸들이며 메모리를 가리키지 않는다. 핸들이 없으면(창 프로그램) 호출이
            // 실패할 뿐이고, 그때는 물려줄 핸들도 없으므로 결과를 확인하지 않는다.
            unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0) };
        }
    }
}

/// `adb devices` 출력에서 이 휴대폰의 연결만 고른다.
fn connections_of(output: &str, phone: TailnetAddr) -> Vec<(String, String)> {
    let entries = output.lines().filter_map(|line| line.trim_end().split_once('\t'));
    let ours = entries.filter(|(serial, _)| serial.parse::<SocketAddr>().is_ok_and(|address| address.ip() == phone.ip()));
    ours.map(|(serial, state)| (serial.to_owned(), state.to_owned())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::IpAddr;

    #[test]
    fn picks_only_connections_of_the_phone() -> Result<()> {
        let output = "List of devices attached\r\n\
            100.64.0.2:40001\tdevice\r\n\
            100.64.0.2:40002\toffline\r\n\
            100.64.0.20:40001\tdevice\r\n\
            192.168.0.2:40001\tdevice\r\n\
            adb-TEST-abc._adb-tls-connect._tcp\tdevice\r\n\
            TESTUSB\tdevice\r\n\r\n";
        let phone = TailnetAddr::try_from(IpAddr::from([100, 64, 0, 2]))?;
        let expected = [("100.64.0.2:40001", "device"), ("100.64.0.2:40002", "offline")];
        assert_eq!(connections_of(output, phone), expected.map(|(serial, state)| (serial.into(), state.into())));
        Ok(())
    }

    #[test]
    fn server_is_separate_and_discovers_nothing() {
        let adb = Adb::new("adb".into());
        let command = adb.adb(&["devices"]);
        let args: Vec<_> = command.get_args().collect();
        assert_eq!(args, ["-P", "5148", "devices"]);
        for name in ["ADB_MDNS", "ADB_MDNS_AUTO_CONNECT", "ADB_USB", "ADB_EMU"] {
            assert!(command.get_envs().any(|(key, value)| key == name && value == Some("0".as_ref())), "{name}");
        }
    }
}
