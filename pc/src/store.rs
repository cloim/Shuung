//! 등록한 기기 목록과 연결 코드.
//! 목록은 `devices.json`에, 연결 코드는 Windows 자격 증명 관리자에만 저장한다.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};

use crate::phone::hex;
use crate::{MirrorOptions, Problem, Result, TailnetAddr};

const SERVICE: &str = "shuung";

/// 앱이 여러 기기를 동시에 다루므로 읽고 고쳐 쓰는 동안 다른 스레드를 막는다.
static CHANGING: Mutex<()> = Mutex::new(());

/// 이 PC의 에이전트가 휴대폰에 할 수 있는 일. 처음에는 꺼져 있고, 뒤의 것이 앞의 것을 포함한다.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Access {
    #[default]
    Off,
    Read,
    Control,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Device {
    /// 이름을 바꿔도 그대로인 무작위 값. 바로가기와 창을 기기와 잇는 데 쓴다.
    #[serde(default)]
    pub id: String,
    pub name: String,
    pub address: TailnetAddr,
    pub model: String,
    /// 첫 연결에서 기억한 일련번호의 해시.
    pub serial_hash: Option<String>,
    /// 기기별 아이콘 색의 번호. 다른 기기가 쓰지 않는 가장 작은 수로 정한다.
    #[serde(default)]
    pub color: u8,
    #[serde(default)]
    pub agent: Access,
    #[serde(default)]
    pub options: MirrorOptions,
}

pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn devices(&self) -> Result<Vec<Device>> {
        let devices = self.read()?;
        if devices.iter().all(|device| !device.id.is_empty()) {
            return Ok(devices);
        }
        // 1단계에서 등록한 기기에는 ID가 없다. 한 번만 만들어 저장한다.
        let _changing = CHANGING.lock().unwrap_or_else(PoisonError::into_inner);
        let mut devices = self.read()?;
        for index in 0..devices.len() {
            if devices[index].id.is_empty() {
                devices[index].id = new_id()?;
                devices[index].color = free_color(&devices[..index]);
            }
        }
        self.write(&devices)?;
        Ok(devices)
    }

    fn read(&self) -> Result<Vec<Device>> {
        match std::fs::read(self.dir.join("devices.json")) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|error| Problem::Store(format!("devices.json: {error}"))),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(Vec::new()),
            Err(error) => Err(Problem::Store(format!("devices.json: {error}"))),
        }
    }

    /// 다른 휴대폰이 쓰는 이름이면 거부한다. 같은 휴대폰은 다시 등록할 수 있다.
    pub fn check_name(&self, name: &str, address: TailnetAddr) -> Result<()> {
        let valid = (1..=40).contains(&name.chars().count()) && name.trim() == name && !name.contains(char::is_control);
        let taken = self.devices()?.iter().any(|device| device.name == name && device.address != address);
        if valid && !taken { Ok(()) } else { Err(Problem::BadName) }
    }

    /// 같은 주소로 등록한 기기가 있으면 ID와 옵션을 이어 쓴다.
    pub fn register(&self, name: &str, address: TailnetAddr, model: String, code: &str) -> Result<Device> {
        entry(address)?.set_password(code).map_err(|error| Problem::Store(error.to_string()))?;
        self.add(name, address, model)
    }

    fn add(&self, name: &str, address: TailnetAddr, model: String) -> Result<Device> {
        let mut devices = self.devices()?;
        let _changing = CHANGING.lock().unwrap_or_else(PoisonError::into_inner);
        let index = match devices.iter().position(|device| device.address == address) {
            Some(index) => {
                devices[index].name = name.into();
                devices[index].model = model;
                devices[index].serial_hash = None;
                // 다른 휴대폰일 수 있으므로 에이전트 허용은 다시 받는다.
                devices[index].agent = Access::Off;
                index
            }
            None => {
                let (id, color) = (new_id()?, free_color(&devices));
                let options = MirrorOptions::default();
                devices.push(Device { id, name: name.into(), address, model, serial_hash: None, color, agent: Access::Off, options });
                devices.len() - 1
            }
        };
        self.write(&devices)?;
        Ok(devices.swap_remove(index))
    }

    pub fn modify(&self, id: &str, change: impl FnOnce(&mut Device)) -> Result<()> {
        let _changing = CHANGING.lock().unwrap_or_else(PoisonError::into_inner);
        let mut devices = self.read()?;
        let device = devices.iter_mut().find(|device| device.id == id);
        change(device.ok_or_else(|| Problem::UnknownDevice(id.into()))?);
        self.write(&devices)
    }

    pub fn remove(&self, device: &Device) -> Result<()> {
        match entry(device.address)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => {}
            Err(error) => return Err(Problem::Store(error.to_string())),
        }
        let _changing = CHANGING.lock().unwrap_or_else(PoisonError::into_inner);
        let mut devices = self.read()?;
        devices.retain(|other| other.address != device.address);
        self.write(&devices)
    }

    pub fn code(&self, device: &Device) -> Result<String> {
        entry(device.address)?.get_password().map_err(|error| match error {
            keyring::Error::NoEntry => Problem::NotRegistered,
            other => Problem::Store(other.to_string()),
        })
    }

    fn write(&self, devices: &[Device]) -> Result<()> {
        let failed = |error: std::io::Error| Problem::Store(format!("devices.json: {error}"));
        let json = serde_json::to_vec_pretty(devices).map_err(|error| Problem::Store(error.to_string()))?;
        std::fs::create_dir_all(&self.dir).map_err(failed)?;
        let temporary = self.dir.join("devices.json.tmp");
        std::fs::write(&temporary, json).map_err(failed)?;
        std::fs::rename(&temporary, self.dir.join("devices.json")).map_err(failed)
    }
}

/// 자격 증명은 휴대폰의 Tailscale 주소로 구분하므로 이름을 바꿔 다시 등록해도 하나만 남는다.
fn entry(address: TailnetAddr) -> Result<keyring::Entry> {
    keyring::Entry::new(SERVICE, &address.ip().to_string()).map_err(|error| Problem::Store(error.to_string()))
}

fn new_id() -> Result<String> {
    let mut bytes = [0u8; 4];
    getrandom::fill(&mut bytes).map_err(|error| Problem::Store(error.to_string()))?;
    Ok(hex(&bytes))
}

fn free_color(devices: &[Device]) -> u8 {
    (0..=u8::MAX).find(|color| devices.iter().all(|device| device.color != *color)).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::IpAddr;

    fn address(last: u8) -> Result<TailnetAddr> {
        TailnetAddr::try_from(IpAddr::from([100, 64, 0, last]))
    }

    fn add(store: &Store, name: &str, last: u8) -> Result<Device> {
        store.add(name, address(last)?, "SM-TEST".into())
    }

    fn store() -> std::io::Result<(tempfile::TempDir, Store)> {
        let dir = tempfile::tempdir()?;
        let store = Store::new(dir.path().join("shuung"));
        Ok((dir, store))
    }

    #[test]
    fn keeps_one_entry_per_phone() -> std::result::Result<(), Box<dyn std::error::Error>> {
        let (_dir, store) = store()?;
        assert_eq!(store.devices()?, []);
        let first = add(&store, "집폰", 2)?;
        let second = add(&store, "시험폰", 3)?;
        assert_ne!(first.id, second.id);
        assert_eq!((first.color, second.color), (0, 1));
        let again = add(&store, "새 이름", 2)?;
        assert_eq!((&again.id, again.color, again.name.as_str()), (&first.id, 0, "새 이름"));
        assert_eq!(store.devices()?, [again, second]);
        Ok(())
    }

    #[test]
    fn changes_only_the_chosen_device() -> std::result::Result<(), Box<dyn std::error::Error>> {
        let (_dir, store) = store()?;
        let first = add(&store, "집폰", 2)?;
        let second = add(&store, "시험폰", 3)?;
        store.modify(&first.id, |device| device.options.audio = true)?;
        let devices = store.devices()?;
        assert!(devices[0].options.audio);
        assert_eq!(devices[1], second);
        // 다시 등록해도 옵션은 남는다.
        assert!(add(&store, "집폰", 2)?.options.audio);
        assert_eq!(store.modify("none", |_| {}), Err(Problem::UnknownDevice("none".into())));
        Ok(())
    }

    #[test]
    fn devices_from_first_release_get_lasting_ids() -> std::result::Result<(), Box<dyn std::error::Error>> {
        let (_dir, store) = store()?;
        std::fs::create_dir_all(&store.dir)?;
        let old = r#"[{"name":"집폰","address":"100.64.0.2","model":"SM-TEST","serial_hash":"ab"},
            {"name":"시험폰","address":"100.64.0.3","model":"SM-TEST","serial_hash":null}]"#;
        std::fs::write(store.dir.join("devices.json"), old)?;
        let devices = store.devices()?;
        assert_eq!(devices, store.devices()?);
        assert_ne!(devices[0].id, devices[1].id);
        assert_eq!((devices[0].color, devices[1].color), (0, 1));
        assert_eq!(devices[0].serial_hash.as_deref(), Some("ab"));
        assert_eq!(devices[0].options, MirrorOptions::default());
        assert!(devices.iter().all(|device| device.agent == Access::Off));
        Ok(())
    }

    #[test]
    fn rejects_bad_and_taken_names() -> std::result::Result<(), Box<dyn std::error::Error>> {
        let (_dir, store) = store()?;
        let phone = add(&store, "집폰", 2)?;
        assert_eq!(store.check_name("집폰", phone.address), Ok(()));
        assert_eq!(store.check_name("집폰", address(3)?), Err(Problem::BadName));
        for name in ["", " 앞", "a\nb", &"가".repeat(41)] {
            assert_eq!(store.check_name(name, phone.address), Err(Problem::BadName), "{name:?}");
        }
        Ok(())
    }

    #[test]
    fn edited_file_cannot_point_outside_tailscale() -> std::result::Result<(), Box<dyn std::error::Error>> {
        let (_dir, store) = store()?;
        add(&store, "집폰", 2)?;
        let path = store.dir.join("devices.json");
        std::fs::write(&path, std::fs::read_to_string(&path)?.replace("100.64.0.2", "192.168.0.2"))?;
        assert!(matches!(store.devices(), Err(Problem::Store(_))));
        Ok(())
    }
}
