//! 슈웅 PC 라이브러리. 등록한 휴대폰의 ADB에 주소와 포트 입력 없이 Tailscale로만 연결한다.
//!
//! CLI와 PC 앱은 [`Shuung`]만 쓴다. 휴대폰 주소는 [`TailnetAddr`]로만 다루므로 다른 주소로는 연결할 수 없다.

mod adb;
pub mod mcp;
mod options;
mod phone;
mod screen;
mod store;
mod tailnet;
mod tools;

use std::io::Read;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub use adb::Adb;
pub use options::MirrorOptions;
pub use screen::Screenshot;
pub use store::{Access, Device, Store};
pub use tailnet::{Peer, TailnetAddr};
pub use tools::{Check, State, Tools, choose_scrcpy};

use tailnet::Tailscale;

/// 연결하지 못한 원인. 문구는 사용자에게 그대로 보여 준다.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum Problem {
    #[error("Tailscale 주소가 아니라서 거부했습니다")]
    NotTailnetAddress,
    #[error("PC에 Tailscale이 설치돼 있지 않습니다")]
    TailscaleMissing,
    #[error("PC의 Tailscale이 꺼져 있습니다. Tailscale을 켜 주세요")]
    TailscaleOff,
    #[error("Tailscale 상태를 확인하지 못했습니다: {0}")]
    TailscaleCheck(String),
    #[error("휴대폰으로 가는 경로가 Tailscale이 아니라서 연결하지 않았습니다")]
    NotTailscaleRoute,
    #[error("휴대폰의 Tailscale이 끊겨 있습니다. 휴대폰에서 Tailscale을 켜 주세요")]
    PhoneOffline,
    #[error("휴대폰이 응답하지 않습니다. 휴대폰이 인터넷에 연결돼 있는지 확인하고, 슈웅 앱을 열어 연결 대기를 켜 주세요")]
    AppNotResponding,
    #[error("휴대폰에 이 PC가 등록돼 있지 않습니다. 다시 등록해 주세요")]
    NotRegistered,
    #[error("휴대폰이 연결 코드를 거부했습니다. 다시 등록해 주세요")]
    BadCode,
    #[error("휴대폰의 무선 디버깅이 꺼져 있습니다. 개발자 옵션에서 켜 주세요")]
    WirelessDebuggingOff,
    #[error("휴대폰이 Wi-Fi에 연결돼 있지 않습니다. 모바일 데이터만으로는 연결할 수 없으니 Wi-Fi에 연결해 주세요")]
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
    #[error("추가 옵션을 확인해 주세요. {0}")]
    BadOption(String),
    #[error("scrcpy가 설치돼 있지 않습니다")]
    ScrcpyMissing,
    #[error("미러링 창을 먼저 닫아 주세요")]
    MirrorOpen,
    #[error("이 파일은 scrcpy 3.0 이상의 scrcpy.exe가 아닙니다")]
    NotScrcpy,
    #[error("사용자가 이 휴대폰을 에이전트에 허용하지 않았습니다. 슈웅의 기기 설정에서 켤 수 있습니다")]
    AgentOff,
    #[error("휴대폰이 잠겨 있거나 화면이 꺼져 있어 읽지 않았습니다. 휴대폰 잠금을 풀어 주세요")]
    ScreenLocked,
    #[error("금융, 비밀번호 앱이나 알림창처럼 보호된 화면이 보여 읽지 않았습니다")]
    ScreenProtected,
    #[error("휴대폰의 화면 상태를 확인하지 못해 읽지 않았습니다")]
    ScreenUnknown,
    #[error("읽는 동안 화면이 다른 앱으로 바뀌었습니다. 다시 시도해 주세요")]
    ScreenChanged,
    #[error("화면이 계속 움직여 글을 읽지 못했습니다. 잠시 뒤 다시 하거나 화면 캡처를 써 주세요")]
    ScreenMoving,
    #[error("저장소 오류: {0}")]
    Store(String),
    #[error("휴대폰이 예상하지 못한 응답을 보냈습니다")]
    UnexpectedResponse,
}

pub type Result<T> = std::result::Result<T, Problem>;

pub struct Shuung {
    store: Store,
    adb: Adb,
    scrcpy: Option<PathBuf>,
}

/// 연결된 기기. `adb`와 scrcpy에는 `serial`과 [`Adb::PORT`]를 함께 넘긴다.
pub struct Connection {
    pub serial: String,
    pub model: String,
}

impl Shuung {
    /// `~/.config/shuung`과 PC에서 찾은 adb, scrcpy를 쓴다.
    pub fn open() -> Result<Self> {
        let config_dir = config_dir()?;
        let tools = Tools::find(&config_dir);
        Ok(Self::new(config_dir, tools))
    }

    pub fn new(config_dir: PathBuf, tools: Tools) -> Self {
        let adb = Adb::new(tools.adb.unwrap_or_else(|| "adb".into()));
        Self { store: Store::new(config_dir), adb, scrcpy: tools.scrcpy }
    }

    pub fn devices(&self) -> Result<Vec<Device>> {
        self.store.devices()
    }

    /// 이름으로 찾는다.
    pub fn device(&self, name: &str) -> Result<Device> {
        let device = self.devices()?.into_iter().find(|device| device.name == name);
        device.ok_or_else(|| Problem::UnknownDevice(name.into()))
    }

    /// 이름을 바꿔도 그대로인 ID로 찾는다.
    pub fn device_by_id(&self, id: &str) -> Result<Device> {
        let device = self.devices()?.into_iter().find(|device| device.id == id);
        device.ok_or_else(|| Problem::UnknownDevice(id.into()))
    }

    pub fn rename(&self, device: &Device, name: &str) -> Result<()> {
        self.store.check_name(name, device.address)?;
        self.store.modify(&device.id, |device| device.name = name.into())
    }

    /// 옵션을 검증하고 저장한다. 열려 있는 미러링에는 다음에 열 때 적용된다.
    pub fn set_options(&self, device: &Device, options: MirrorOptions) -> Result<()> {
        options.args()?;
        self.store.modify(&device.id, |device| device.options = options)
    }

    /// 이 PC의 에이전트가 이 휴대폰에 할 수 있는 일을 정한다. 이미 붙어 있는 에이전트에도 다음 요청부터 적용된다.
    pub fn set_agent(&self, device: &Device, agent: Access) -> Result<()> {
        self.store.modify(&device.id, |device| device.agent = agent)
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
        self.store.register(name, peer.address, model, &code)
    }

    pub fn remove(&self, device: &Device) -> Result<()> {
        self.adb.disconnect(device.address)?;
        self.store.remove(device)
    }

    /// 휴대폰에 현재 포트를 물어본다. ADB에는 연결하지 않으므로 상태 점검에도 쓴다.
    pub fn check(&self, device: &Device) -> Result<SocketAddr> {
        let tailscale = Tailscale::current()?;
        let source = tailscale.source_for(device.address)?;
        let code = self.store.code(device)?;
        let port = phone::adb_port(device.address, source, &code).map_err(|problem| match problem {
            Problem::AppNotResponding if !tailscale.is_online(device.address) => Problem::PhoneOffline,
            other => other,
        })?;
        Ok(SocketAddr::new(device.address.ip(), port))
    }

    pub fn is_connected(&self, device: &Device) -> Result<bool> {
        self.adb.is_connected(device.address)
    }

    /// 현재 포트를 물어 ADB로 연결하고, 등록한 휴대폰이 맞는지 확인한다.
    pub fn connect(&self, device: &Device) -> Result<Connection> {
        let target = self.check(device)?;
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
            self.store.modify(&device.id, |device| device.serial_hash = Some(serial_hash))?;
        }
        Ok(Connection { serial, model })
    }

    pub fn disconnect(&self, device: &Device) -> Result<()> {
        self.adb.disconnect(device.address)
    }

    /// 에이전트에게 줄 화면의 글. 맨 앞에 있는 앱의 패키지 이름을 함께 돌려준다.
    pub fn read_screen(&self, device: &Device) -> Result<(String, String)> {
        self.look(device, |serial| {
            let dump = self.adb.shell(serial, "uiautomator dump /dev/tty")?;
            screen::describe(&String::from_utf8_lossy(&dump))
        })
    }

    /// 에이전트에게 줄 화면 그림.
    pub fn screenshot(&self, device: &Device) -> Result<(String, Screenshot)> {
        self.look(device, |serial| screen::shrink(&self.adb.shell(serial, "screencap -p")?))
    }

    /// 허용한 휴대폰이고 보호된 화면이 아닐 때만 가져온다. 가져오는 사이에 바뀌었으면 버린다.
    /// 매번 휴대폰의 슈웅 앱에 물어 연결하므로, 휴대폰에서 연결 대기를 끄면 바로 멈춘다.
    fn look<T>(&self, device: &Device, capture: impl FnOnce(&str) -> Result<T>) -> Result<(String, T)> {
        self.agent_allowed(device)?;
        let serial = self.connect(device)?.serial;
        let app = || screen::readable_app(&String::from_utf8_lossy(&self.adb.shell(&serial, screen::LOOK)?));
        let before = app()?;
        let captured = capture(&serial);
        if app()? != before {
            return Err(Problem::ScreenChanged);
        }
        self.agent_allowed(device)?;
        Ok((before, captured?))
    }

    fn agent_allowed(&self, device: &Device) -> Result<()> {
        match self.device_by_id(&device.id)?.agent {
            Access::Off => Err(Problem::AgentOff),
            Access::Read => Ok(()),
        }
    }

    /// 에이전트 활동 기록.
    pub fn log_path(&self) -> PathBuf {
        self.store.dir().join("agent.log")
    }

    /// 연결된 휴대폰의 미러링 창을 여는 명령. scrcpy도 슈웅 전용 ADB 서버만 쓴다.
    pub fn mirror_command(&self, device: &Device, connection: &Connection) -> Result<Command> {
        let mut scrcpy = command(self.scrcpy.as_ref().ok_or(Problem::ScrcpyMissing)?);
        scrcpy.arg(format!("--serial={}", connection.serial)).arg(format!("--window-title={} - 슈웅", device.name));
        scrcpy.args(device.options.args()?);
        self.adb.only_own_server(&mut scrcpy);
        // scrcpy의 출력에는 휴대폰 주소가 나오므로 받지 않는다.
        scrcpy.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        Ok(scrcpy)
    }
}

/// 설정을 두는 폴더.
pub fn config_dir() -> Result<PathBuf> {
    let home = std::env::home_dir().ok_or_else(|| Problem::Store("사용자 폴더를 찾지 못했습니다".into()))?;
    Ok(home.join(".config").join("shuung"))
}

/// 콘솔 창을 띄우지 않고 외부 프로그램을 실행한다.
fn command(program: &std::path::Path) -> Command {
    #[allow(unused_mut)]
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

/// 제한 시간 안에 끝난 프로그램의 표준 출력. 시간이 지나면 그 프로그램만 종료한다.
fn output_within(command: Command, limit: Duration) -> std::io::Result<String> {
    String::from_utf8(bytes_within(command, limit)?).map_err(std::io::Error::other)
}

fn bytes_within(mut command: Command, limit: Duration) -> std::io::Result<Vec<u8>> {
    let mut child = command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
    let Some(mut stdout) = child.stdout.take() else {
        return Err(std::io::Error::other("출력을 읽지 못했습니다"));
    };
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        stdout.read_to_end(&mut bytes).map(|_| bytes)
    });
    let deadline = Instant::now() + limit;
    while child.try_wait()?.is_none() {
        if Instant::now() > deadline {
            child.kill()?;
            child.wait()?;
            return Err(std::io::Error::new(std::io::ErrorKind::TimedOut, "응답 시간이 지났습니다"));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    reader.join().map_err(|_| std::io::Error::other("출력을 읽지 못했습니다"))?
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::IpAddr;

    #[test]
    fn mirror_uses_only_the_registered_phone_and_own_server() -> Result<()> {
        let tools = Tools { scrcpy: Some("scrcpy.exe".into()), adb: Some(r"C:\tools\adb.exe".into()) };
        let shuung = Shuung::new(PathBuf::new(), tools);
        let device = Device {
            id: "0a1b2c3d".into(),
            name: "집 폰".into(),
            address: TailnetAddr::try_from(IpAddr::from([100, 64, 0, 2]))?,
            model: "SM-TEST".into(),
            serial_hash: None,
            color: 0,
            agent: Access::Off,
            options: MirrorOptions { extra: "--stay-awake".into(), ..Default::default() },
        };
        let connection = Connection { serial: "100.64.0.2:40001".into(), model: "SM-TEST".into() };
        let command = shuung.mirror_command(&device, &connection)?;

        let args: Vec<_> = command.get_args().map(|arg| arg.to_string_lossy()).collect();
        assert_eq!(args[..2], ["--serial=100.64.0.2:40001", "--window-title=집 폰 - 슈웅"]);
        assert_eq!(args.len(), 2 + 8 + 1);
        let env = |name: &str| command.get_envs().find(|(key, _)| *key == name).map(|(_, value)| value);
        assert_eq!(env("ADB"), Some(Some(r"C:\tools\adb.exe".as_ref())));
        assert_eq!(env("ANDROID_ADB_SERVER_PORT"), Some(Some("5148".as_ref())));
        for name in ["ADB_SERVER_SOCKET", "ANDROID_ADB_SERVER_ADDRESS", "ANDROID_SERIAL", "SCRCPY_SERVER_PATH"] {
            assert_eq!(env(name), Some(None), "{name}");
        }

        let bad = Device { options: MirrorOptions { extra: "--tcpip".into(), ..Default::default() }, ..device };
        assert!(matches!(shuung.mirror_command(&bad, &connection), Err(Problem::BadOption(_))));
        Ok(())
    }

    #[test]
    fn slow_program_is_stopped() {
        let mut ping = command("ping".as_ref());
        ping.args(["-n", "30", "127.0.0.1"]);
        let started = Instant::now();
        let result = output_within(ping, Duration::from_millis(300));
        assert_eq!(result.map_err(|error| error.kind()), Err(std::io::ErrorKind::TimedOut));
        assert!(started.elapsed() < Duration::from_secs(5));
    }
}
