//! 기기별 아이콘. 앱 아이콘과 같은 종이비행기를 기기마다 다른 색으로 그려 작업표시줄에서 구분되게 한다.

use std::io;
use std::path::{Path, PathBuf};

/// 앱 아이콘의 파란색은 쓰지 않는다.
const COLORS: [[u8; 3]; 8] = [
    [0x0f, 0x76, 0x6e],
    [0xc2, 0x41, 0x0c],
    [0x7e, 0x22, 0xce],
    [0xbe, 0x12, 0x3c],
    [0x4d, 0x7c, 0x0f],
    [0xa1, 0x62, 0x07],
    [0xa2, 0x1c, 0xaf],
    [0x47, 0x55, 0x69],
];

fn rgb(color: u8) -> [u8; 3] {
    COLORS[usize::from(color) % COLORS.len()]
}

pub fn css(color: u8) -> String {
    let [r, g, b] = rgb(color);
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// scrcpy가 창 아이콘을 읽는 폴더.
pub fn folder(root: &Path, color: u8) -> PathBuf {
    root.join((usize::from(color) % COLORS.len()).to_string())
}

/// 바로가기와 작업표시줄 고정에 쓰는 아이콘.
pub fn ico(root: &Path, color: u8) -> PathBuf {
    folder(root, color).join("shuung.ico")
}

/// 색마다 한 번만 만든다. `scrcpy`는 연결이 끊겼을 때 창에 보이는 그림을 가져올 폴더다.
pub fn prepare(root: &Path, color: u8, scrcpy: Option<&Path>) -> io::Result<()> {
    let folder = folder(root, color);
    std::fs::create_dir_all(&folder)?;
    let picture = png(256, rgb(color))?;
    if !folder.join("scrcpy.png").exists() {
        std::fs::write(folder.join("scrcpy.png"), &picture)?;
    }
    if !ico(root, color).exists() {
        std::fs::write(ico(root, color), as_ico(&picture))?;
    }
    if let Some(original) = scrcpy.map(|path| path.with_file_name("disconnected.png")).filter(|path| path.exists()) {
        std::fs::copy(original, folder.join("disconnected.png"))?;
    }
    Ok(())
}

/// 256px PNG 하나를 담은 ICO.
fn as_ico(png: &[u8]) -> Vec<u8> {
    let mut ico = vec![0, 0, 1, 0, 1, 0, 0, 0, 0, 0, 1, 0, 32, 0];
    ico.extend((png.len() as u32).to_le_bytes());
    ico.extend(22u32.to_le_bytes());
    ico.extend(png);
    ico
}

fn png(size: u32, [r, g, b]: [u8; 3]) -> io::Result<Vec<u8>> {
    const SAMPLES: u32 = 4;
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let (mut inside, mut plane) = (0, 0);
            for sample in 0..SAMPLES * SAMPLES {
                let at = |pixel: u32, step: u32| {
                    (f64::from(pixel) + (f64::from(step) + 0.5) / f64::from(SAMPLES)) * 48.0 / f64::from(size)
                };
                let point = (at(x, sample % SAMPLES), at(y, sample / SAMPLES));
                inside += u32::from(in_rounded_square(point));
                plane += u32::from(in_plane(point));
            }
            let total = SAMPLES * SAMPLES;
            let mix = |channel: u8| ((u32::from(channel) * (total - plane) + 255 * plane) / total) as u8;
            pixels.extend([mix(r), mix(g), mix(b), (inside * 255 / total) as u8]);
        }
    }
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, size, size);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(io::Error::other)?;
    writer.write_image_data(&pixels).map_err(io::Error::other)?;
    writer.finish().map_err(io::Error::other)?;
    Ok(file)
}

/// 48x48에서 모서리 반지름이 12인 사각형.
fn in_rounded_square((x, y): (f64, f64)) -> bool {
    let beyond = |value: f64| (12.0 - value).max(value - 36.0).max(0.0);
    beyond(x).hypot(beyond(y)) <= 12.0
}

fn in_plane((x, y): (f64, f64)) -> bool {
    const CORNERS: [(f64, f64); 4] = [(38.0, 10.0), (9.0, 22.0), (19.0, 26.0), (23.0, 38.0)];
    let mut inside = false;
    for index in 0..CORNERS.len() {
        let ((ax, ay), (bx, by)) = (CORNERS[index], CORNERS[(index + 1) % CORNERS.len()]);
        if (ay > y) != (by > y) && x < (bx - ax) * (y - ay) / (by - ay) + ax {
            inside = !inside;
        }
    }
    inside
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn devices_get_different_icons() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        prepare(dir.path(), 0, None)?;
        prepare(dir.path(), 1, None)?;
        let (first, second) = (std::fs::read(ico(dir.path(), 0))?, std::fs::read(ico(dir.path(), 1))?);
        assert_ne!(first, second);
        assert_eq!(first[22..30], *b"\x89PNG\r\n\x1a\n");
        assert!(folder(dir.path(), 0).join("scrcpy.png").exists());
        assert_eq!(css(0), "#0f766e");
        Ok(())
    }
}
