//! 기기별 아이콘. 앱 화면의 휴대폰과 같은 그림이라 작업표시줄에서 어느 기기인지 알아볼 수 있다.
//! 그림의 원본은 `src/art.ts`이고, 파일은 `pnpm icons`로 만든다.

use std::io;
use std::path::{Path, PathBuf};

macro_rules! pictures {
    ($($number:literal)*) => {
        [$((
            include_bytes!(concat!("../icons/devices/", $number, ".png")).as_slice(),
            include_bytes!(concat!("../icons/devices/", $number, ".ico")).as_slice(),
        )),*]
    };
}

/// 그림마다 창에 쓰는 PNG와 바로가기에 쓰는 ICO.
const PICTURES: [(&[u8], &[u8]); 8] = pictures!(0 1 2 3 4 5 6 7);

fn number(color: u8) -> usize {
    usize::from(color) % PICTURES.len()
}

/// scrcpy가 창 아이콘을 읽는 폴더.
pub fn folder(root: &Path, color: u8) -> PathBuf {
    root.join(number(color).to_string())
}

/// 바로가기와 작업표시줄 고정에 쓰는 아이콘. Windows가 경로로 아이콘을 기억하므로 예전 그림과 이름을 달리한다.
pub fn ico(root: &Path, color: u8) -> PathBuf {
    folder(root, color).join("phone.ico")
}

/// 아이콘 파일을 지금 그림에 맞춘다. `scrcpy`는 연결이 끊겼을 때 창에 보이는 그림을 가져올 폴더다.
pub fn prepare(root: &Path, color: u8, scrcpy: Option<&Path>) -> io::Result<()> {
    let folder = folder(root, color);
    std::fs::create_dir_all(&folder)?;
    let (png, icon) = PICTURES[number(color)];
    write_changed(&folder.join("scrcpy.png"), png)?;
    write_changed(&ico(root, color), icon)?;
    // 예전 그림으로 만든 바로가기도 새 그림을 가리키게 한다.
    let before = folder.join("shuung.ico");
    if before.exists() {
        write_changed(&before, icon)?;
    }
    if let Some(original) = scrcpy.map(|path| path.with_file_name("disconnected.png")).filter(|path| path.exists()) {
        std::fs::copy(original, folder.join("disconnected.png"))?;
    }
    Ok(())
}

fn write_changed(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if std::fs::read(path).is_ok_and(|now| now == bytes) {
        return Ok(());
    }
    std::fs::write(path, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn devices_get_different_icons_and_old_ones_are_replaced() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let old = folder(dir.path(), 0).join("shuung.ico");
        std::fs::create_dir_all(folder(dir.path(), 0))?;
        std::fs::write(&old, "예전 그림")?;
        prepare(dir.path(), 0, None)?;
        prepare(dir.path(), 1, None)?;
        let (first, second) = (std::fs::read(ico(dir.path(), 0))?, std::fs::read(ico(dir.path(), 1))?);
        assert_ne!(first, second);
        assert_eq!(std::fs::read(old)?, first);
        assert!(std::fs::read(folder(dir.path(), 0).join("scrcpy.png"))?.starts_with(b"\x89PNG"));
        assert!(!folder(dir.path(), 1).join("shuung.ico").exists());
        // 그림보다 기기가 많으면 처음 그림부터 다시 쓴다.
        assert_eq!(ico(dir.path(), 8), ico(dir.path(), 0));
        Ok(())
    }
}
