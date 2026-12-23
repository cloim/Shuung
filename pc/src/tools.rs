//! PC에 설치된 scrcpy와 adb 찾기, 시작할 때의 준비 상태 점검.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::tailnet::Tailscale;
use crate::{Problem, Result, command, output_within};

/// `--screen-off-timeout`이 처음 들어간 버전.
const MIN_SCRCPY: (u32, u32) = (3, 0);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Ready,
    Missing,
    Outdated,
    /// 설치돼 있지만 꺼져 있다.
    Off,
    Failed,
}

/// 준비 항목 하나의 점검 결과. `detail`은 찾은 버전이나 실패한 이유다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Check {
    pub item: &'static str,
    pub state: State,
    pub detail: String,
}

#[derive(Default, Serialize, Deserialize)]
struct Settings {
    /// 사용자가 직접 고른 scrcpy.exe.
    scrcpy: Option<PathBuf>,
}

pub struct Tools {
    pub scrcpy: Option<PathBuf>,
    pub adb: Option<PathBuf>,
}

impl Tools {
    pub fn find(config_dir: &Path) -> Self {
        let path_dirs: Vec<PathBuf> = std::env::var_os("PATH").iter().flat_map(std::env::split_paths).collect();
        Self::find_in(config_dir, &path_dirs, &installed_dirs())
    }

    /// 사용자가 고른 위치, PATH, 흔한 설치 폴더 순서로 찾는다.
    fn find_in(config_dir: &Path, path_dirs: &[PathBuf], installed: &[PathBuf]) -> Self {
        let in_dirs = |dirs: &[PathBuf], file: &str| dirs.iter().map(|dir| dir.join(file)).find(|path| path.is_file());
        let chosen = read_settings(config_dir).scrcpy.filter(|path| path.is_file());
        let scrcpy =
            chosen.or_else(|| in_dirs(path_dirs, "scrcpy.exe")).or_else(|| in_dirs(installed, "scrcpy.exe"));
        // 전용 서버와 버전이 다른 adb가 붙으면 서버를 다시 띄워 모든 연결이 끊긴다.
        // 그래서 CLI와 앱이 모두 여기서 고른 adb 하나만 쓰고, scrcpy에도 그 경로를 넘긴다.
        let bundled = scrcpy.as_ref().map(|path| path.with_file_name("adb.exe")).filter(|path| path.is_file());
        let adb = bundled.or_else(|| in_dirs(path_dirs, "adb.exe"));
        Self { scrcpy, adb }
    }

    /// 세 항목을 동시에 확인한다.
    pub fn check(&self) -> Vec<Check> {
        std::thread::scope(|scope| {
            let checks = [
                ("tailscale", scope.spawn(check_tailscale)),
                ("scrcpy", scope.spawn(|| check_scrcpy(self.scrcpy.as_deref()))),
                ("adb", scope.spawn(|| check_adb(self.adb.as_deref()))),
            ];
            let failed = || (State::Failed, "확인하지 못했습니다".to_owned());
            checks
                .into_iter()
                .map(|(item, check)| {
                    let (state, detail) = check.join().unwrap_or_else(|_| failed());
                    Check { item, state, detail }
                })
                .collect()
        })
    }
}

/// 사용자가 고른 scrcpy.exe를 확인하고 기억한다.
pub fn choose_scrcpy(config_dir: &Path, path: &Path) -> Result<()> {
    let named = path.file_name().is_some_and(|name| name.eq_ignore_ascii_case("scrcpy.exe"));
    if !named || check_scrcpy(Some(path)).0 != State::Ready {
        return Err(Problem::NotScrcpy);
    }
    let failed = |error: std::io::Error| Problem::Store(format!("settings.json: {error}"));
    let settings = Settings { scrcpy: Some(path.to_owned()) };
    let json = serde_json::to_vec_pretty(&settings).map_err(|error| Problem::Store(error.to_string()))?;
    std::fs::create_dir_all(config_dir).map_err(failed)?;
    std::fs::write(config_dir.join("settings.json"), json).map_err(failed)
}

/// 읽을 수 없으면 고른 적이 없는 것으로 보고 다시 찾는다.
fn read_settings(config_dir: &Path) -> Settings {
    let bytes = std::fs::read(config_dir.join("settings.json")).unwrap_or_default();
    serde_json::from_slice(&bytes).unwrap_or_default()
}

/// PATH에 없을 때 살펴보는 폴더: 각 드라이브의 `Program Files\scrcpy*`, winget, scoop.
fn installed_dirs() -> Vec<PathBuf> {
    let subdirs = |dir: PathBuf, word: &str| -> Vec<PathBuf> {
        let entries = std::fs::read_dir(dir).into_iter().flatten().flatten();
        let mut dirs: Vec<PathBuf> = entries
            .filter(|entry| entry.file_name().to_string_lossy().to_ascii_lowercase().contains(word))
            .map(|entry| entry.path())
            .filter(|path| path.is_dir())
            .collect();
        dirs.sort();
        // 이름에 버전이 붙으므로 새 버전을 먼저 본다.
        dirs.reverse();
        dirs
    };
    let mut dirs = Vec::new();
    for drive in 'C'..='Z' {
        dirs.extend(subdirs(PathBuf::from(format!(r"{drive}:\Program Files")), "scrcpy"));
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        for package in subdirs(local.join(r"Microsoft\WinGet\Packages"), "scrcpy") {
            dirs.extend(subdirs(package, "scrcpy"));
        }
    }
    if let Some(home) = std::env::home_dir() {
        dirs.push(home.join(r"scoop\apps\scrcpy\current"));
    }
    dirs
}

fn check_tailscale() -> (State, String) {
    match Tailscale::current() {
        Ok(_) => (State::Ready, "연결됨".into()),
        Err(Problem::TailscaleMissing) => (State::Missing, String::new()),
        Err(Problem::TailscaleOff) => (State::Off, String::new()),
        Err(problem) => (State::Failed, problem.to_string()),
    }
}

fn check_scrcpy(program: Option<&Path>) -> (State, String) {
    let Some(program) = program else { return (State::Missing, String::new()) };
    match version(program, "--version").as_deref().and_then(scrcpy_version) {
        Some(found) if found < MIN_SCRCPY => (State::Outdated, format!("{}.{}", found.0, found.1)),
        Some(found) => (State::Ready, format!("{}.{}", found.0, found.1)),
        None => (State::Failed, "scrcpy를 실행하지 못했습니다".into()),
    }
}

fn check_adb(program: Option<&Path>) -> (State, String) {
    let Some(program) = program else { return (State::Missing, String::new()) };
    let version = version(program, "version");
    match version.as_deref().and_then(|text| text.lines().find_map(|line| line.strip_prefix("Version "))) {
        Some(found) => (State::Ready, found.trim().to_owned()),
        None => (State::Failed, "adb를 실행하지 못했습니다".into()),
    }
}

fn version(program: &Path, arg: &str) -> Option<String> {
    let mut command = command(program);
    command.arg(arg);
    output_within(command, Duration::from_secs(10)).ok()
}

/// `scrcpy 5.1 <https://...>`에서 버전을 읽는다. `3.3.4`처럼 세 자리여도 앞의 둘만 본다.
fn scrcpy_version(text: &str) -> Option<(u32, u32)> {
    let version = text.lines().find_map(|line| line.strip_prefix("scrcpy "))?.split_whitespace().next()?;
    let mut parts = version.trim_start_matches('v').split('.').map(|part| part.parse::<u32>().ok());
    Some((parts.next()??, parts.next().flatten().unwrap_or(0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_scrcpy_versions() {
        assert_eq!(scrcpy_version("scrcpy 5.1 <https://example.com>\r\n\r\nDependencies"), Some((5, 1)));
        assert_eq!(scrcpy_version("scrcpy 2.7"), Some((2, 7)));
        assert_eq!(scrcpy_version("scrcpy 3.3.4"), Some((3, 3)));
        assert_eq!(scrcpy_version("other"), None);
        assert!((2, 7) < MIN_SCRCPY && (3, 0) >= MIN_SCRCPY);
    }

    #[test]
    fn missing_and_broken_programs_are_told_apart() -> std::io::Result<()> {
        assert_eq!(check_scrcpy(None).0, State::Missing);
        assert_eq!(check_adb(None).0, State::Missing);
        let dir = tempfile::tempdir()?;
        let broken = dir.path().join("scrcpy.exe");
        std::fs::write(&broken, "not a program")?;
        assert_eq!(check_scrcpy(Some(&broken)).0, State::Failed);
        assert_eq!(choose_scrcpy(dir.path(), &broken), Err(Problem::NotScrcpy));
        assert!(!dir.path().join("settings.json").exists());
        Ok(())
    }

    #[test]
    fn prefers_chosen_scrcpy_and_its_adb() -> std::result::Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let [config, on_path, chosen] = ["config", "path", "chosen"].map(|name| dir.path().join(name));
        for folder in [&config, &on_path, &chosen] {
            std::fs::create_dir(folder)?;
        }
        std::fs::write(on_path.join("adb.exe"), "")?;
        let path_dirs = [on_path.clone()];

        let tools = Tools::find_in(&config, &path_dirs, &[]);
        assert_eq!((tools.scrcpy, tools.adb), (None, Some(on_path.join("adb.exe"))));

        std::fs::write(chosen.join("scrcpy.exe"), "")?;
        std::fs::write(chosen.join("adb.exe"), "")?;
        let installed = Tools::find_in(&config, &path_dirs, std::slice::from_ref(&chosen));
        assert_eq!(installed.adb, Some(chosen.join("adb.exe")));

        std::fs::write(on_path.join("scrcpy.exe"), "")?;
        let settings = Settings { scrcpy: Some(chosen.join("scrcpy.exe")) };
        std::fs::write(config.join("settings.json"), serde_json::to_vec(&settings)?)?;
        let tools = Tools::find_in(&config, &path_dirs, &[]);
        assert_eq!((tools.scrcpy, tools.adb), (Some(chosen.join("scrcpy.exe")), Some(chosen.join("adb.exe"))));

        // 고른 파일이 사라지면 다시 찾는다.
        std::fs::remove_file(chosen.join("scrcpy.exe"))?;
        assert_eq!(Tools::find_in(&config, &path_dirs, &[]).scrcpy, Some(on_path.join("scrcpy.exe")));
        Ok(())
    }
}
