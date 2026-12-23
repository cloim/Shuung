//! 휴대폰의 슈웅 앱과 주고받는 요청.

use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use serde_json::Value;
use sha2::{Digest, Sha256};
use socket2::{Domain, Socket, Type};

use crate::{Problem, Result, TailnetAddr};

const PORT: u16 = 8297;

pub fn new_code() -> Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|error| Problem::Store(error.to_string()))?;
    Ok(hex(&bytes))
}

/// 양쪽 화면에 같은 값이 나오는지 사람이 비교하는 여섯 자리 번호. 휴대폰 앱의 계산과 같아야 한다.
pub fn confirm_number(code: &str) -> String {
    let digest = Sha256::digest(format!("shuung-register:{code}"));
    let head = digest.iter().take(4).fold(0u64, |sum, byte| sum * 256 + u64::from(*byte));
    format!("{:06}", head % 1_000_000)
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// 휴대폰에서 슈웅 앱의 포트가 열려 있는지 확인한다.
pub fn responds(phone: TailnetAddr, source: TailnetAddr) -> bool {
    open(SocketAddr::new(phone.ip(), PORT), source.ip()).is_ok()
}

pub fn adb_port(phone: TailnetAddr, source: TailnetAddr, code: &str) -> Result<u16> {
    let to = SocketAddr::new(phone.ip(), PORT);
    port_from(request(to, source.ip(), "GET /v1/adb-port", code, "", Duration::from_secs(12))?)
}

/// 휴대폰에서 사용자가 답할 때까지 기다리고, 허용하면 휴대폰의 모델 이름을 돌려준다.
pub fn register(phone: TailnetAddr, source: TailnetAddr, pc_name: &str, code: &str) -> Result<String> {
    let to = SocketAddr::new(phone.ip(), PORT);
    let name = format!("X-Shuung-Pc: {pc_name}\r\n");
    let body = request(to, source.ip(), "POST /v1/register", code, &name, Duration::from_secs(100))?;
    body["model"].as_str().map(str::to_owned).ok_or(Problem::UnexpectedResponse)
}

fn port_from(body: Value) -> Result<u16> {
    let port = body["port"].as_u64().and_then(|port| u16::try_from(port).ok());
    port.filter(|port| *port != 0).ok_or(Problem::UnexpectedResponse)
}

/// 출발 주소를 PC의 Tailscale 주소로 고정해 다른 인터페이스로 나가지 않게 한다.
fn open(to: SocketAddr, source: IpAddr) -> std::io::Result<std::net::TcpStream> {
    let socket = Socket::new(Domain::for_address(to), Type::STREAM, None)?;
    socket.bind(&SocketAddr::new(source, 0).into())?;
    socket.connect_timeout(&to.into(), Duration::from_secs(3))?;
    Ok(socket.into())
}

fn request(to: SocketAddr, source: IpAddr, line: &str, code: &str, headers: &str, wait: Duration) -> Result<Value> {
    let answer = open(to, source).and_then(|mut stream| {
        stream.set_read_timeout(Some(wait))?;
        write!(stream, "{line} HTTP/1.1\r\nHost: {to}\r\nAuthorization: Bearer {code}\r\n{headers}Connection: close\r\n\r\n")?;
        let mut answer = String::new();
        stream.take(4096).read_to_string(&mut answer)?;
        Ok(answer)
    });
    parse(&answer.map_err(|_| Problem::AppNotResponding)?)
}

fn parse(answer: &str) -> Result<Value> {
    let (head, body) = answer.split_once("\r\n\r\n").ok_or(Problem::UnexpectedResponse)?;
    let status = head.split(' ').nth(1).unwrap_or_default();
    let body: Value = serde_json::from_str(body).map_err(|_| Problem::UnexpectedResponse)?;
    if status == "200" {
        return Ok(body);
    }
    Err(match body["reason"].as_str().unwrap_or_default() {
        "not_registered" => Problem::NotRegistered,
        "bad_code" => Problem::BadCode,
        "wireless_debugging_off" => Problem::WirelessDebuggingOff,
        "no_wifi" => Problem::NoWifi,
        "port_not_found" => Problem::PortNotFound,
        "denied" => Problem::RegistrationDenied,
        "timeout" => Problem::RegistrationTimeout,
        "screen_closed" => Problem::RegistrationScreenClosed,
        "busy" => Problem::RegistrationBusy,
        _ => Problem::UnexpectedResponse,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    /// 한 번 응답하는 가짜 휴대폰에 요청하고 (결과, 받은 요청)을 돌려준다.
    fn exchange(status: &str, body: &str) -> std::io::Result<(Result<Value>, String)> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let to = listener.local_addr()?;
        let answer = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\n\r\n{body}", body.len());
        std::thread::scope(|scope| {
            let phone = scope.spawn(move || -> std::io::Result<String> {
                let (mut stream, _) = listener.accept()?;
                let mut received = Vec::new();
                let mut chunk = [0u8; 1024];
                while !received.ends_with(b"\r\n\r\n") {
                    let size = stream.read(&mut chunk)?;
                    received.extend_from_slice(&chunk[..size]);
                }
                stream.write_all(answer.as_bytes())?;
                Ok(String::from_utf8_lossy(&received).into_owned())
            });
            let result = request(to, to.ip(), "GET /v1/adb-port", "c0de", "", Duration::from_secs(2));
            let received = phone.join().map_err(|_| std::io::Error::other("가짜 휴대폰 오류"))??;
            Ok((result, received))
        })
    }

    #[test]
    fn reads_port_and_sends_exact_host_and_code() -> std::io::Result<()> {
        let (result, received) = exchange("200 OK", r#"{"port":40001,"model":"SM-TEST"}"#)?;
        assert_eq!(result.and_then(port_from), Ok(40001));
        assert!(received.contains("\r\nHost: 127.0.0.1:"));
        assert!(received.contains("\r\nAuthorization: Bearer c0de\r\n"));
        Ok(())
    }

    #[test]
    fn distinguishes_phone_answers() -> std::io::Result<()> {
        for (status, reason, problem) in [
            ("401 Unauthorized", "bad_code", Problem::BadCode),
            ("403 Forbidden", "not_registered", Problem::NotRegistered),
            ("503 Service Unavailable", "wireless_debugging_off", Problem::WirelessDebuggingOff),
            ("503 Service Unavailable", "no_wifi", Problem::NoWifi),
            ("503 Service Unavailable", "port_not_found", Problem::PortNotFound),
            ("409 Conflict", "screen_closed", Problem::RegistrationScreenClosed),
            ("500 Internal Server Error", "other", Problem::UnexpectedResponse),
        ] {
            let (result, _) = exchange(status, &format!(r#"{{"reason":"{reason}"}}"#))?;
            assert_eq!(result, Err(problem));
        }
        Ok(())
    }

    #[test]
    fn rejects_invalid_ports_and_garbage() {
        for body in [r#"{"port":0}"#, r#"{"port":65536}"#, r#"{"port":"1"}"#, "{}"] {
            let answer = format!("HTTP/1.1 200 OK\r\n\r\n{body}");
            assert_eq!(parse(&answer).and_then(port_from), Err(Problem::UnexpectedResponse), "{body}");
        }
        assert_eq!(parse("garbage"), Err(Problem::UnexpectedResponse));
    }

    #[test]
    fn closed_port_means_app_not_responding() -> std::io::Result<()> {
        let to = TcpListener::bind("127.0.0.1:0")?.local_addr()?;
        let result = request(to, to.ip(), "GET /v1/adb-port", "c0de", "", Duration::from_secs(1));
        assert_eq!(result, Err(Problem::AppNotResponding));
        Ok(())
    }

    /// 휴대폰 앱의 Kotlin 테스트와 같은 값이어야 한다.
    #[test]
    fn confirm_number_matches_phone_implementation() {
        assert_eq!(confirm_number(&"a1".repeat(32)), "485253");
    }

    #[test]
    fn codes_are_long_and_unique() -> Result<()> {
        let (first, second) = (new_code()?, new_code()?);
        assert_eq!(first.len(), 64);
        assert_ne!(first, second);
        Ok(())
    }
}
