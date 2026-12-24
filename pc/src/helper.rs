//! 휴대폰에서 도는 도우미(`android/agent`)와의 대화.
//!
//! ADB 연결 하나로 띄워 표준 입출력으로 한 줄씩 주고받는다. 포트를 열지 않고, 연결이 끊기면 도우미도 끝난다.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::Duration;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::phone::hex;
use crate::{Adb, Problem, Result};

/// `android/agent`를 빌드한 파일. `pnpm agent`로 만든다.
const PROGRAM: &[u8] = include_bytes!("agent.jar");
const FOLDER: &str = "/data/local/tmp";

pub(crate) struct Helper {
    child: Child,
    input: ChildStdin,
    replies: Receiver<Value>,
    asked: u64,
}

impl Helper {
    pub(crate) fn start(adb: &Adb, serial: &str) -> Result<Self> {
        let path = install(adb, serial)?;
        let failed = |error: std::io::Error| Problem::Adb(error.to_string());
        let script = format!("CLASSPATH={path} exec app_process / com.cloimism.shuung.agent.Main");
        let mut child = adb
            .command(&["-s", serial, "shell", &script])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(failed)?;
        let (Some(input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(Problem::HelperFailed);
        };
        let (send, replies) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(std::result::Result::ok) {
                if let Ok(reply) = serde_json::from_str(&line)
                    && send.send(reply).is_err()
                {
                    break;
                }
            }
        });
        let helper = Self { child, input, replies, asked: 0 };
        match helper.replies.recv_timeout(Duration::from_secs(10)) {
            Ok(ready) if ready["ready"] == true => Ok(helper),
            _ => Err(Problem::HelperFailed),
        }
    }

    /// 답이 없거나 연결이 끊기면 `None`. 그 뒤로는 이 도우미를 쓰지 않는다.
    pub(crate) fn ask(&mut self, tool: &str, args: &Value, limit: Duration) -> Option<Value> {
        self.asked += 1;
        let request = json!({ "id": self.asked, "tool": tool, "args": args });
        writeln!(self.input, "{request}").and_then(|()| self.input.flush()).ok()?;
        match self.replies.recv_timeout(limit) {
            Ok(mut reply) if reply["id"] == self.asked => {
                reply.as_object_mut()?.remove("id");
                Some(reply)
            }
            Ok(_) | Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => None,
        }
    }

    pub(crate) fn alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        // 휴대폰의 도우미는 연결이 끊기면 스스로 끝난다.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// 같은 파일이 이미 있으면 다시 보내지 않는다. 내용까지 확인하므로 다른 파일이 실행되지 않는다.
fn install(adb: &Adb, serial: &str) -> Result<String> {
    let hash = hex(&Sha256::digest(PROGRAM));
    let path = format!("{FOLDER}/shuung-agent-{}.jar", &hash[..12]);
    let installed = || -> Result<bool> {
        Ok(adb.run(&["-s", serial, "shell", &format!("sha256sum {path} 2>/dev/null; true")])?.starts_with(&hash))
    };
    if installed()? {
        return Ok(path);
    }
    let failed = |error: std::io::Error| Problem::Adb(error.to_string());
    let local = std::env::temp_dir().join(format!("shuung-agent-{}-{}.jar", &hash[..12], std::process::id()));
    std::fs::write(&local, PROGRAM).map_err(failed)?;
    let sent = adb.run(&["-s", serial, "shell", &format!("rm -f {FOLDER}/shuung-agent-*.jar")]).and_then(|_| {
        adb.run(&["-s", serial, "push", &local.to_string_lossy(), &path])
    });
    let _ = std::fs::remove_file(&local);
    sent?;
    if installed()? { Ok(path) } else { Err(Problem::HelperFailed) }
}
