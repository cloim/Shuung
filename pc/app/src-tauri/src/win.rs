//! 다른 프로그램(scrcpy)의 창과 바로가기를 다루는 Windows 기능.
//! 이 앱에서 `unsafe`는 이 파일에만 있다. 모두 Windows API 호출이며, 넘기는 포인터는 호출이 끝날 때까지 살아 있는 지역 값이다.

use std::os::windows::io::AsRawHandle;
use std::path::Path;
use std::process::Child;

use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, PROPERTYKEY, WPARAM};
use windows::Win32::Storage::EnhancedStorage::{
    PKEY_AppUserModel_ID, PKEY_AppUserModel_RelaunchCommand, PKEY_AppUserModel_RelaunchDisplayNameResource,
    PKEY_AppUserModel_RelaunchIconResource,
};
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile,
};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK, JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
    SetInformationJobObject,
};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowTextLengthW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, PostMessageW, SW_RESTORE,
    SetForegroundWindow, ShowWindowAsync, WM_CLOSE,
};
use windows::core::{BOOL, HSTRING, Interface, Result};

/// 작업표시줄이 기기별로 묶고, 고정한 아이콘이 그 기기를 다시 열게 하는 정보.
pub struct Identity<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub exe: &'a Path,
    pub icon: &'a Path,
}

impl Identity<'_> {
    fn app_id(&self) -> String {
        format!("Shuung.Mirror.{}", self.id)
    }

    fn arguments(&self) -> String {
        format!("{} {}", crate::MIRROR_ARG, self.id)
    }
}

/// 이 프로세스가 띄운, 제목이 있는 보이는 창.
pub fn window_of(pid: u32) -> Option<HWND> {
    struct Search {
        pid: u32,
        found: Option<HWND>,
    }
    unsafe extern "system" fn visit(window: HWND, search: LPARAM) -> BOOL {
        // SAFETY: `search`는 아래 EnumWindows 호출에 넘긴 지역 값이고, 그 호출 안에서만 불린다.
        let search = unsafe { &mut *(search.0 as *mut Search) };
        let mut pid = 0;
        // SAFETY: 열거 중인 창의 핸들이다. 그사이 창이 사라지면 0이나 false를 돌려줄 뿐이다.
        let shown = unsafe {
            GetWindowThreadProcessId(window, Some(&mut pid));
            pid == search.pid && IsWindowVisible(window).as_bool() && GetWindowTextLengthW(window) > 0
        };
        if shown {
            search.found = Some(window);
        }
        BOOL::from(!shown)
    }
    let mut search = Search { pid, found: None };
    // SAFETY: `search`는 EnumWindows가 끝날 때까지 살아 있다. 창을 찾아 중간에 멈춘 것도 오류로 나오므로 결과는 보지 않는다.
    let _ = unsafe { EnumWindows(Some(visit), LPARAM(&raw mut search as isize)) };
    search.found
}

/// 창을 앞으로 가져온다. 최소화돼 있으면 되돌린다.
pub fn focus(window: HWND) {
    // SAFETY: 창 핸들만 넘긴다. 창이 이미 닫혔으면 실패할 뿐이다.
    unsafe {
        if IsIconic(window).as_bool() {
            let _ = ShowWindowAsync(window, SW_RESTORE);
        }
        let _ = SetForegroundWindow(window);
    }
}

/// 창의 닫기 단추를 누른 것과 같다. scrcpy가 휴대폰 설정을 되돌리고 끝난다.
pub fn close(window: HWND) {
    // SAFETY: 창 핸들만 넘긴다. 창이 이미 닫혔으면 실패할 뿐이다.
    let _ = unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
}

/// 창을 기기별 작업표시줄 아이콘으로 나눈다.
pub fn separate_on_taskbar(window: HWND, identity: &Identity) -> Result<()> {
    let _com = Com::start();
    // SAFETY: 창이 사라졌으면 오류를 돌려준다. 받은 저장소는 COM 참조로 관리된다.
    let store: IPropertyStore = unsafe { SHGetPropertyStoreForWindow(window)? };
    let command = format!("\"{}\" {}", identity.exe.display(), identity.arguments());
    set(&store, &PKEY_AppUserModel_RelaunchCommand, &command)?;
    set(&store, &PKEY_AppUserModel_RelaunchDisplayNameResource, &format!("{} - 슈웅", identity.name))?;
    set(&store, &PKEY_AppUserModel_RelaunchIconResource, &format!("{},0", identity.icon.display()))?;
    // 다시 실행할 정보를 먼저 넣고 ID를 마지막에 넣어야 작업표시줄이 함께 읽는다.
    set(&store, &PKEY_AppUserModel_ID, &identity.app_id())
}

/// 앱 화면을 거치지 않고 기기를 여는 바로가기.
pub fn create_shortcut(path: &Path, identity: &Identity) -> Result<()> {
    let _com = Com::start();
    // SAFETY: 이 스레드에서 COM을 시작했고, 문자열은 호출이 끝날 때까지 살아 있다.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(identity.exe))?;
        link.SetArguments(&HSTRING::from(identity.arguments()))?;
        link.SetDescription(&HSTRING::from(format!("{} 화면을 PC에서 엽니다", identity.name)))?;
        link.SetIconLocation(&HSTRING::from(identity.icon), 0)?;
        let store: IPropertyStore = link.cast()?;
        // 창과 같은 ID라서 바로가기를 작업표시줄에 고정해도 아이콘이 둘로 나뉘지 않는다.
        set(&store, &PKEY_AppUserModel_ID, &identity.app_id())?;
        store.Commit()?;
        link.cast::<IPersistFile>()?.Save(&HSTRING::from(path), true)
    }
}

fn set(store: &IPropertyStore, key: &PROPERTYKEY, value: &str) -> Result<()> {
    // SAFETY: 키와 값은 호출이 끝날 때까지 살아 있고, 저장소가 값을 복사해 간다.
    unsafe { store.SetValue(key, &PROPVARIANT::from(value)) }
}

/// 이 스레드에서 COM을 쓰는 동안 갖고 있는 값.
struct Com(bool);

impl Com {
    fn start() -> Self {
        // SAFETY: 성공했을 때만 Drop에서 짝을 맞춰 끝낸다. 이미 다른 방식으로 시작된 스레드면 그대로 쓴다.
        Self(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok())
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: start에서 성공한 초기화와 짝이고, 이 값은 만든 스레드를 벗어나지 않는다.
            unsafe { CoUninitialize() };
        }
    }
}

/// 앱이 비정상 종료해도 띄운 scrcpy가 남지 않게 묶는 작업 개체. 앱이 끝날 때 Windows가 핸들을 닫는다.
pub struct Job(HANDLE);

// SAFETY: 작업 개체 핸들은 어느 스레드에서 써도 되는 커널 핸들이고, 만든 뒤 바뀌지 않는다.
unsafe impl Send for Job {}
// SAFETY: 위와 같다.
unsafe impl Sync for Job {}

impl Job {
    pub fn new() -> Result<Self> {
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        // scrcpy가 부른 adb는 묶지 않는다. 전용 ADB 서버가 앱과 함께 꺼지면 안 된다.
        limits.BasicLimitInformation.LimitFlags =
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK;
        // SAFETY: `limits`는 호출이 끝날 때까지 살아 있고 크기도 그 형식의 크기다.
        unsafe {
            let job = CreateJobObjectW(None, None)?;
            let size = size_of_val(&limits) as u32;
            SetInformationJobObject(job, JobObjectExtendedLimitInformation, (&raw const limits).cast(), size)?;
            Ok(Self(job))
        }
    }

    pub fn add(&self, child: &Child) -> Result<()> {
        // SAFETY: `child`를 빌리는 동안 프로세스 핸들이 열려 있다.
        unsafe { AssignProcessToJobObject(self.0, HANDLE(child.as_raw_handle())) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcut_opens_one_device() -> std::result::Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("집 폰 - 슈웅.lnk");
        let identity = Identity {
            id: "0a1b2c3d",
            name: "집 폰",
            exe: Path::new(r"C:\Windows\System32\cmd.exe"),
            icon: Path::new(r"C:\Windows\System32\shell32.dll"),
        };
        create_shortcut(&path, &identity)?;
        let bytes = std::fs::read(&path)?;
        let contains = |text: &str| {
            let wide: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
            bytes.windows(wide.len()).any(|part| part == wide)
        };
        assert!(contains("--mirror 0a1b2c3d"));
        assert!(contains("Shuung.Mirror.0a1b2c3d"));
        Ok(())
    }

    #[test]
    fn job_ends_its_process_when_closed() -> std::result::Result<(), Box<dyn std::error::Error>> {
        let mut child = std::process::Command::new("ping")
            .args(["-n", "60", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()?;
        let job = Job::new()?;
        job.add(&child)?;
        // SAFETY: 이 시험에서 만든 핸들이고 다시 쓰지 않는다. 앱이 끝날 때 Windows가 하는 일을 흉내 낸다.
        unsafe { windows::Win32::Foundation::CloseHandle(job.0)? };
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while child.try_wait()?.is_none() {
            if std::time::Instant::now() > deadline {
                child.kill()?;
                return Err("작업 개체를 닫아도 프로세스가 남아 있습니다".into());
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        Ok(())
    }
}
