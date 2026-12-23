//! 기기별 미러링의 시작부터 끝까지. 기기마다 따로 돌아가므로 하나가 실패해도 다른 기기는 그대로다.

use std::collections::HashMap;
use std::process::{Child, Command};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde::Serialize;
use shuung::Problem;

/// scrcpy가 연결을 잃었을 때의 종료 코드.
const DISCONNECTED: i32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Starting,
    Running,
    Closing,
}

#[derive(Debug, PartialEq, Eq)]
pub enum End {
    /// 사용자가 창을 닫았거나 앱에서 끝냈다.
    Closed,
    /// scrcpy를 실행하기 전에 실패했다.
    NotConnected(Problem),
    /// 창이 열리지 못했다.
    NotOpened,
    Disconnected,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// 이미 열려 있거나 여는 중이다. 창이 있으면 그 프로세스 번호.
    Already(Option<u32>),
    Ended(End),
}

/// 미러링 창을 다루는 일. 시험에서는 실제 창 없이 바꿔 끼운다.
pub trait Windows {
    fn started(&self, child: &Child);
    /// 창이 떴으면 준비를 마치고 true.
    fn opened(&self, pid: u32) -> bool;
    fn close(&self, pid: u32);
}

struct Entry {
    phase: Phase,
    pid: Option<u32>,
    stop: bool,
}

pub struct Mirrors {
    entries: Mutex<HashMap<String, Entry>>,
    open_limit: Duration,
    close_limit: Duration,
}

impl Mirrors {
    pub fn new() -> Self {
        Self {
            entries: Mutex::default(),
            open_limit: Duration::from_secs(30),
            close_limit: Duration::from_secs(5),
        }
    }

    pub fn phase(&self, id: &str) -> Option<Phase> {
        self.entries().get(id).map(|entry| entry.phase)
    }

    pub fn is_empty(&self) -> bool {
        self.entries().is_empty()
    }

    /// 창을 닫아 달라고 한다. 여는 중이면 열지 않고 끝낸다.
    pub fn stop(&self, id: &str) {
        if let Some(entry) = self.entries().get_mut(id) {
            entry.stop = true;
        }
    }

    pub fn stop_all(&self) {
        self.entries().values_mut().for_each(|entry| entry.stop = true);
    }

    /// 미러링 한 번을 끝날 때까지 맡는다. `prepare`는 휴대폰에 연결해 실행할 명령을 만들고, `finish`는 끝난 뒤 정리한다.
    pub fn run(
        &self,
        id: &str,
        prepare: impl FnOnce() -> Result<Command, Problem>,
        windows: &impl Windows,
        finish: impl FnOnce(),
        changed: impl Fn(),
    ) -> Outcome {
        {
            let mut entries = self.entries();
            if let Some(entry) = entries.get(id) {
                return Outcome::Already(entry.pid.filter(|_| entry.phase == Phase::Running));
            }
            entries.insert(id.to_owned(), Entry { phase: Phase::Starting, pid: None, stop: false });
        }
        // 도중에 패닉이 나도 기기가 '여는 중'으로 남지 않게 한다.
        let _entry = Remove { mirrors: self, id };
        changed();
        let end = match prepare() {
            Err(problem) => End::NotConnected(problem),
            Ok(_) if self.stopping(id) => End::Closed,
            Ok(mut command) => match command.spawn() {
                Ok(child) => self.watch(id, child, windows, &changed),
                Err(_) => End::NotOpened,
            },
        };
        self.set_phase(id, Phase::Closing);
        changed();
        finish();
        Outcome::Ended(end)
    }

    fn watch(&self, id: &str, mut child: Child, windows: &impl Windows, changed: &impl Fn()) -> End {
        let pid = child.id();
        windows.started(&child);
        if let Some(entry) = self.entries().get_mut(id) {
            entry.pid = Some(pid);
        }
        let started = Instant::now();
        let mut opened = false;
        let mut closing: Option<Instant> = None;
        loop {
            match child.try_wait() {
                Ok(None) => {}
                Ok(Some(_)) if closing.is_some() => return End::Closed,
                Ok(Some(status)) if status.success() => return End::Closed,
                Ok(Some(status)) if opened || status.code() == Some(DISCONNECTED) => return End::Disconnected,
                Ok(Some(_)) | Err(_) => return End::NotOpened,
            }
            if !opened && windows.opened(pid) {
                opened = true;
                self.set_phase(id, Phase::Running);
                changed();
            }
            match closing {
                None if self.stopping(id) => {
                    windows.close(pid);
                    closing = Some(Instant::now());
                }
                Some(since) if since.elapsed() > self.close_limit => {
                    end_process(&mut child);
                    return End::Closed;
                }
                None if !opened && started.elapsed() > self.open_limit => {
                    end_process(&mut child);
                    return End::NotOpened;
                }
                _ => {}
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    fn stopping(&self, id: &str) -> bool {
        self.entries().get(id).is_some_and(|entry| entry.stop)
    }

    fn set_phase(&self, id: &str, phase: Phase) {
        if let Some(entry) = self.entries().get_mut(id) {
            entry.phase = phase;
        }
    }

    fn entries(&self) -> MutexGuard<'_, HashMap<String, Entry>> {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

struct Remove<'a> {
    mirrors: &'a Mirrors,
    id: &'a str,
}

impl Drop for Remove<'_> {
    fn drop(&mut self) {
        self.mirrors.entries().remove(self.id);
    }
}

/// 직접 띄운 프로세스만 끝낸다. 이미 끝났으면 실패해도 된다.
fn end_process(child: &mut Child) {
    if child.kill().is_ok() {
        let _ = child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};

    /// 창이 바로 뜨거나 영영 안 뜨고, 닫기 요청은 세기만 하는 가짜.
    struct Fake {
        opens: bool,
        closes: AtomicUsize,
    }

    impl Fake {
        fn new(opens: bool) -> Self {
            Self { opens, closes: AtomicUsize::new(0) }
        }
    }

    impl Windows for Fake {
        fn started(&self, _: &Child) {}
        fn opened(&self, _: u32) -> bool {
            self.opens
        }
        fn close(&self, _: u32) {
            self.closes.fetch_add(1, SeqCst);
        }
    }

    fn mirrors() -> Mirrors {
        let short = Duration::from_millis(400);
        Mirrors { entries: Mutex::default(), open_limit: short, close_limit: short }
    }

    fn exits_with(code: i32) -> Command {
        let mut command = Command::new("cmd");
        // 창이 뜬 것을 알아챌 시간을 준 뒤 끝난다.
        command.args(["/c", &format!("ping -n 2 127.0.0.1 >nul & exit {code}")]);
        command
    }

    fn stays_open() -> Command {
        let mut command = Command::new("ping");
        command.args(["-n", "60", "127.0.0.1"]).stdout(std::process::Stdio::null());
        command
    }

    fn wait_for(what: impl Fn() -> bool) -> bool {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !what() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        what()
    }

    #[test]
    fn tells_how_it_ended() {
        let long = Mirrors::new();
        let run = |code, opens| long.run("a", || Ok(exits_with(code)), &Fake::new(opens), || {}, || {});
        assert_eq!(run(0, true), Outcome::Ended(End::Closed));
        assert_eq!(run(2, true), Outcome::Ended(End::Disconnected));
        assert_eq!(run(1, true), Outcome::Ended(End::Disconnected));
        assert_eq!(run(1, false), Outcome::Ended(End::NotOpened));
        assert!(long.is_empty());
    }

    #[test]
    fn failed_connection_never_starts_and_can_be_retried() {
        let mirrors = mirrors();
        for _ in 0..2 {
            let finished = AtomicBool::new(false);
            let outcome =
                mirrors.run("a", || Err(Problem::NoWifi), &Fake::new(true), || finished.store(true, SeqCst), || {});
            assert_eq!(outcome, Outcome::Ended(End::NotConnected(Problem::NoWifi)));
            assert!(finished.load(SeqCst));
        }
    }

    #[test]
    fn window_that_never_opens_is_given_up() {
        let outcome = mirrors().run("a", || Ok(stays_open()), &Fake::new(false), || {}, || {});
        assert_eq!(outcome, Outcome::Ended(End::NotOpened));
    }

    #[test]
    fn same_device_opens_once_and_others_are_independent() {
        let mirrors = mirrors();
        let windows = Fake::new(true);
        std::thread::scope(|scope| {
            let first = scope.spawn(|| mirrors.run("a", || Ok(stays_open()), &windows, || {}, || {}));
            assert!(wait_for(|| mirrors.phase("a") == Some(Phase::Running)));

            let again = mirrors.run("a", || Err(Problem::NoWifi), &windows, || {}, || {});
            assert!(matches!(again, Outcome::Already(Some(_))), "{again:?}");

            // 다른 기기가 실패하거나 끊겨도 첫 기기는 그대로다.
            let failed = mirrors.run("b", || Err(Problem::PhoneOffline), &windows, || {}, || {});
            assert_eq!(failed, Outcome::Ended(End::NotConnected(Problem::PhoneOffline)));
            let lost = mirrors.run("b", || Ok(exits_with(2)), &windows, || {}, || {});
            assert_eq!(lost, Outcome::Ended(End::Disconnected));
            assert_eq!(mirrors.phase("a"), Some(Phase::Running));

            mirrors.stop("a");
            assert!(matches!(first.join(), Ok(Outcome::Ended(End::Closed))));
        });
        assert_eq!(windows.closes.load(SeqCst), 1);
        assert!(mirrors.is_empty());
    }

    #[test]
    fn stopping_while_connecting_opens_nothing() {
        let mirrors = mirrors();
        let windows = Fake::new(true);
        let connecting = AtomicBool::new(true);
        std::thread::scope(|scope| {
            let run = scope.spawn(|| {
                let prepare = || {
                    wait_for(|| !connecting.load(SeqCst));
                    Ok(stays_open())
                };
                mirrors.run("a", prepare, &windows, || {}, || {})
            });
            assert!(wait_for(|| mirrors.phase("a") == Some(Phase::Starting)));
            assert_eq!(mirrors.run("a", || Ok(stays_open()), &windows, || {}, || {}), Outcome::Already(None));
            mirrors.stop("a");
            connecting.store(false, SeqCst);
            assert!(matches!(run.join(), Ok(Outcome::Ended(End::Closed))));
        });
        assert_eq!(windows.closes.load(SeqCst), 0);
    }
}
