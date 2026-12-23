//! 슈웅 PC 라이브러리. 등록한 휴대폰의 ADB에 주소와 포트 입력 없이 Tailscale로만 연결한다.
//!
//! CLI와 PC 앱은 [`Shuung`]만 쓴다. 휴대폰 주소는 [`TailnetAddr`]로만 다루므로 다른 주소로는 연결할 수 없다.

mod adb;
mod phone;
mod store;
mod tailnet;

use std::net::SocketAddr;
use std::path::PathBuf;

pub use adb::Adb;
pub use store::{Device, Store};
pub use tailnet::{Peer, TailnetAddr};

use tailnet::Tailscale;

/// 연결하지 못한 원인. 문구는 사용자에게 그대로 보여 준다.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum Problem {
    #[error("Tailscale 주소가 아니라서 거부했습니다")]
    NotTailnetAddress,
    #[error("PC의 Tailscale이 꺼져 있습니다. Tailscale을 켜 주세요")]
    TailscaleOff,
    #[error("Tailscale 상태를 확인하지 못했습니다: {0}")]
    TailscaleCheck(String),
    #[error("휴대폰으로 가는 경로가 Tailscale이 아니라서 연결하지 않았습니다")]
    NotTailscaleRoute,
    #[error("휴대폰의 Tailscale이 끊겨 있습니다. 휴대폰에서 Tailscale을 켜 주세요")]
    PhoneOffline,
    #[error("휴대폰의 슈웅 앱이 응답하지 않습니다. 앱을 열어 연결 대기를 켜 주세요")]
    AppNotResponding,
    #[error("휴대폰에 이 PC가 등록돼 있지 않습니다. 다시 등록해 주세요")]
    NotRegistered,
    #[error("휴대폰이 연결 코드를 거부했습니다. 다시 등록해 주세요")]
    BadCode,
    #[error("휴대폰의 무선 디버깅이 꺼져 있습니다. 개발자 옵션에서 켜 주세요")]
    WirelessDebuggingOff,
    #[error("휴대폰이 Wi-Fi에 연결돼 있지 않아 무선 디버깅을 쓸 수 없습니다")]
    NoWifi,
    #[error("휴대폰이 무선 디버깅 포트를 찾지 못했습니다. 무선 디버깅을 껐다 켜 주세요")]
    PortNotFound,
    #[error("휴대폰에서 등록을 거절했거나 슈웅 화면을 닫았습니다")]
    RegistrationDenied,
    #[error("휴대폰에서 제한 시간 안에 허용하지 않았습니다")]
    RegistrationTimeout,
    #[error("휴대폰에서 슈웅 앱 화면을 연 뒤 다시 시도해 주세요")]
    RegistrationScreenClosed,
    #[error("휴대폰이 다른 등록 요청을 처리하고 있습니다")]
    RegistrationBusy,
    #[error("adb를 실행하지 못했습니다: {0}")]
    Adb(String),
    #[error("휴대폰이 ADB 연결을 거부했습니다. 이 PC와 무선 디버깅이 페어링돼 있는지 확인해 주세요")]
    AdbRefused,
    #[error("연결된 기기가 등록한 휴대폰과 달라 연결을 끊었습니다")]
    WrongDevice,
    #[error("등록된 기기가 아닙니다: {0}")]
    UnknownDevice(String),
    #[error("기기 이름은 1~40자이고 다른 기기와 달라야 합니다")]
    BadName,
    #[error("저장소 오류: {0}")]
    Store(String),
    #[error("휴대폰이 예상하지 못한 응답을 보냈습니다")]
    UnexpectedResponse,
}

pub type Result<T> = std::result::Result<T, Problem>;

pub struct Shuung {
    store: Store,
    adb: Adb,
}

/// 연결된 기기. `adb`와 scrcpy에는 `serial`과 [`Adb::PORT`]를 함께 넘긴다.
pub struct Connection {
    pub serial: String,
    pub model: String,
}

impl Shuung {
    /// `~/.config/shuung`과 PATH의 `adb`를 쓴다.
    pub fn open() -> Result<Self> {
        let home = std::env::home_dir().ok_or_else(|| Problem::Store("사용자 폴더를 찾지 못했습니다".into()))?;
        Ok(Self::new(home.join(".config").join("shuung"), "adb".into()))
    }

    pub fn new(config_dir: PathBuf, adb: PathBuf) -> Self {
        Self { store: Store::new(config_dir), adb: Adb::new(adb) }
    }

    pub fn devices(&self) -> Result<Vec<Device>> {
        self.store.devices()
    }

    /// 같은 Tailscale에서 슈웅 앱이 응답하는 휴대폰을 찾는다.
    pub fn find_phones(&self) -> Result<Vec<Peer>> {
        let tailscale = Tailscale::current()?;
        let phones: Vec<Peer> = tailscale.peers.iter().filter(|peer| peer.android && peer.online).cloned().collect();
        let source = |peer: &Peer| tailscale.source_for(peer.address);
        Ok(std::thread::scope(|scope| {
            let checks: Vec<_> = phones
                .iter()
                .map(|peer| scope.spawn(move || source(peer).is_ok_and(|from| phone::responds(peer.address, from))))
                .collect();
            let alive: Vec<bool> = checks.into_iter().map(|check| check.join().unwrap_or(false)).collect();
            phones.iter().zip(alive).filter(|(_, alive)| *alive).map(|(peer, _)| peer.clone()).collect()
        }))
    }

    /// 휴대폰에서 사용자가 허용하면 등록한다. `show_number`는 휴대폰 화면과 비교할 확인 번호를 받는다.
    pub fn register(&self, peer: &Peer, name: &str, show_number: impl FnOnce(&str)) -> Result<Device> {
        self.store.check_name(name, peer.address)?;
        let tailscale = Tailscale::current()?;
        let source = tailscale.source_for(peer.address)?;
        let code = phone::new_code()?;
        show_number(&phone::confirm_number(&code));
        let model = phone::register(peer.address, source, &tailscale.name, &code)?;
        let device = Device { name: name.into(), address: peer.address, model, serial_hash: None };
        self.store.save(&device, &code)?;
        Ok(device)
    }

    pub fn remove(&self, name: &str) -> Result<()> {
        let device = self.store.find(name)?;
        self.adb.disconnect(device.address)?;
        self.store.remove(&device)
    }

    /// 휴대폰에 현재 포트를 물어본다. ADB에는 연결하지 않으므로 상태 점검에도 쓴다.
    pub fn check(&self, name: &str) -> Result<SocketAddr> {
        let device = self.store.find(name)?;
        let tailscale = Tailscale::current()?;
        let source = tailscale.source_for(device.address)?;
        let code = self.store.code(&device)?;
        let port = phone::adb_port(device.address, source, &code).map_err(|problem| match problem {
            Problem::AppNotResponding if !tailscale.is_online(device.address) => Problem::PhoneOffline,
            other => other,
        })?;
        Ok(SocketAddr::new(device.address.ip(), port))
    }

    pub fn is_connected(&self, name: &str) -> Result<bool> {
        self.adb.is_connected(self.store.find(name)?.address)
    }

    /// 현재 포트를 물어 ADB로 연결하고, 등록한 휴대폰이 맞는지 확인한다.
    pub fn connect(&self, name: &str) -> Result<Connection> {
        let target = self.check(name)?;
        let mut device = self.store.find(name)?;
        let serial = self.adb.connect(device.address, target.port())?;
        let (model, serial_hash) = match self.adb.identity(&serial) {
            Ok(identity) => identity,
            Err(problem) => {
                self.adb.disconnect(device.address)?;
                return Err(problem);
            }
        };
        let same = model == device.model && device.serial_hash.as_ref().is_none_or(|known| *known == serial_hash);
        if !same {
            self.adb.disconnect(device.address)?;
            return Err(Problem::WrongDevice);
        }
        if device.serial_hash.is_none() {
            // 첫 연결에서 일련번호를 기억해, 이후 같은 모델의 다른 기기도 구분한다.
            device.serial_hash = Some(serial_hash);
            self.store.update(&device)?;
        }
        Ok(Connection { serial, model })
    }

    pub fn disconnect(&self, name: &str) -> Result<()> {
        self.adb.disconnect(self.store.find(name)?.address)
    }
}

/// 콘솔 창을 띄우지 않고 외부 프로그램을 실행한다.
fn command(program: &std::path::Path) -> std::process::Command {
    #[allow(unused_mut)]
    let mut command = std::process::Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}
