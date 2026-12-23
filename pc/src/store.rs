//! 등록한 기기 목록과 연결 코드.
//! 목록은 `devices.json`에, 연결 코드는 Windows 자격 증명 관리자에만 저장한다.

use std::io::ErrorKind;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::{Problem, Result, TailnetAddr};

const SERVICE: &str = "shuung";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Device {
    pub name: String,
    pub address: TailnetAddr,
    pub model: String,
    /// 첫 연결에서 기억한 일련번호의 해시.
    pub serial_hash: Option<String>,
}

pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    pub fn devices(&self) -> Result<Vec<Device>> {
        match std::fs::read(self.dir.join("devices.json")) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|error| Problem::Store(format!("devices.json: {error}"))),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(Vec::new()),
            Err(error) => Err(Problem::Store(format!("devices.json: {error}"))),
        }
    }

    pub fn find(&self, name: &str) -> Result<Device> {
        let device = self.devices()?.into_iter().find(|device| device.name == name);
        device.ok_or_else(|| Problem::UnknownDevice(name.into()))
    }

    /// 다른 휴대폰이 쓰는 이름이면 거부한다. 같은 휴대폰은 다시 등록할 수 있다.
    pub fn check_name(&self, name: &str, address: TailnetAddr) -> Result<()> {
        let valid = (1..=40).contains(&name.chars().count()) && name.trim() == name && !name.contains(char::is_control);
        let taken = self.devices()?.iter().any(|device| device.name == name && device.address != address);
        if valid && !taken { Ok(()) } else { Err(Problem::BadName) }
    }

    /// 같은 주소로 등록한 기기가 있으면 바꾼다.
    pub fn save(&self, device: &Device, code: &str) -> Result<()> {
        entry(device)?.set_password(code).map_err(|error| Problem::Store(error.to_string()))?;
        self.update(device)
    }

    pub fn update(&self, device: &Device) -> Result<()> {
        let mut devices = self.devices()?;
        devices.retain(|other| other.address != device.address);
        // 읽어 온 목록과 저장할 목록을 각각 소유해야 해서 복제한다.
        devices.push(device.clone());
        self.write(&devices)
    }

    pub fn remove(&self, device: &Device) -> Result<()> {
        match entry(device)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => {}
            Err(error) => return Err(Problem::Store(error.to_string())),
        }
        let mut devices = self.devices()?;
        devices.retain(|other| other.address != device.address);
        self.write(&devices)
    }

    pub fn code(&self, device: &Device) -> Result<String> {
        entry(device)?.get_password().map_err(|error| match error {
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
fn entry(device: &Device) -> Result<keyring::Entry> {
    keyring::Entry::new(SERVICE, &device.address.ip().to_string()).map_err(|error| Problem::Store(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::IpAddr;

    fn device(name: &str, last: u8) -> Result<Device> {
        let address = TailnetAddr::try_from(IpAddr::from([100, 64, 0, last]))?;
        Ok(Device { name: name.into(), address, model: "SM-TEST".into(), serial_hash: None })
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
        store.update(&device("집폰", 2)?)?;
        store.update(&device("시험폰", 3)?)?;
        store.update(&device("새 이름", 2)?)?;
        assert_eq!(store.devices()?, [device("시험폰", 3)?, device("새 이름", 2)?]);
        assert_eq!(store.find("집폰"), Err(Problem::UnknownDevice("집폰".into())));
        Ok(())
    }

    #[test]
    fn rejects_bad_and_taken_names() -> std::result::Result<(), Box<dyn std::error::Error>> {
        let (_dir, store) = store()?;
        let phone = device("집폰", 2)?;
        store.update(&phone)?;
        assert_eq!(store.check_name("집폰", phone.address), Ok(()));
        assert_eq!(store.check_name("집폰", device("", 3)?.address), Err(Problem::BadName));
        for name in ["", " 앞", "a\nb", &"가".repeat(41)] {
            assert_eq!(store.check_name(name, phone.address), Err(Problem::BadName), "{name:?}");
        }
        Ok(())
    }

    #[test]
    fn edited_file_cannot_point_outside_tailscale() -> std::result::Result<(), Box<dyn std::error::Error>> {
        let (_dir, store) = store()?;
        store.update(&device("집폰", 2)?)?;
        let path = store.dir.join("devices.json");
        std::fs::write(&path, std::fs::read_to_string(&path)?.replace("100.64.0.2", "192.168.0.2"))?;
        assert!(matches!(store.devices(), Err(Problem::Store(_))));
        Ok(())
    }
}
