//! Tailscale 주소 판정과 PC의 Tailscale 상태.

use std::fmt;
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Problem, Result, command, output_within};

/// Tailscale 대역(100.64.0.0/10, fd7a:115c:a1e0::/48)으로 확인된 주소.
/// 저장 파일에서 읽을 때도 같은 검사를 거친다.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "IpAddr", into = "IpAddr")]
pub struct TailnetAddr(IpAddr);

impl TailnetAddr {
    pub fn ip(self) -> IpAddr {
        self.0
    }
}

impl TryFrom<IpAddr> for TailnetAddr {
    type Error = Problem;

    fn try_from(ip: IpAddr) -> Result<Self> {
        let tailnet = match ip {
            IpAddr::V4(v4) => v4.octets()[0] == 100 && v4.octets()[1] & 0xc0 == 64,
            IpAddr::V6(v6) => v6.segments()[..3] == [0xfd7a, 0x115c, 0xa1e0],
        };
        if tailnet { Ok(Self(ip)) } else { Err(Problem::NotTailnetAddress) }
    }
}

impl From<TailnetAddr> for IpAddr {
    fn from(address: TailnetAddr) -> Self {
        address.0
    }
}

/// 실제 주소가 로그에 남지 않게 한다.
impl fmt::Debug for TailnetAddr {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("TailnetAddr(..)")
    }
}

/// 같은 Tailscale에 있는 다른 기기.
#[derive(Debug, Clone)]
pub struct Peer {
    pub name: String,
    pub address: TailnetAddr,
    pub android: bool,
    pub online: bool,
}

#[derive(Debug)]
pub(crate) struct Tailscale {
    pub name: String,
    own: Vec<TailnetAddr>,
    pub peers: Vec<Peer>,
}

impl Tailscale {
    pub fn current() -> Result<Self> {
        let mut tailscale = command(&executable());
        tailscale.args(["status", "--json"]);
        let output = output_within(tailscale, Duration::from_secs(10)).map_err(|error| match error.kind() {
            std::io::ErrorKind::NotFound => Problem::TailscaleMissing,
            _ => Problem::TailscaleCheck(error.to_string()),
        })?;
        let status = serde_json::from_str(&output)
            .map_err(|_| Problem::TailscaleCheck("tailscale status 응답을 읽지 못했습니다".into()))?;
        Self::parse(&status)
    }

    fn parse(status: &Value) -> Result<Self> {
        if status["BackendState"] != "Running" {
            return Err(Problem::TailscaleOff);
        }
        let own = addresses(&status["Self"]);
        if own.is_empty() {
            return Err(Problem::TailscaleOff);
        }
        let peers = status["Peer"].as_object().into_iter().flatten().filter_map(|(_, peer)| {
            Some(Peer {
                name: dns_label(peer),
                // 휴대폰 앱은 Tailscale IPv4에서 응답한다.
                address: addresses(peer).into_iter().find(|address| address.ip().is_ipv4())?,
                android: peer["OS"] == "android",
                online: peer["Online"] == true,
            })
        });
        Ok(Self { name: dns_label(&status["Self"]), own, peers: peers.collect() })
    }

    pub fn is_online(&self, address: TailnetAddr) -> bool {
        self.peers.iter().any(|peer| peer.address == address && peer.online)
    }

    /// 이 주소로 나가는 경로의 출발 주소. PC의 Tailscale 주소가 아니면 거부한다.
    /// Tailscale이 막 꺼졌을 때 요청과 연결 코드가 일반 네트워크로 나가는 것을 막는다.
    pub fn source_for(&self, address: TailnetAddr) -> Result<TailnetAddr> {
        let any = if address.ip().is_ipv4() { "0.0.0.0:0" } else { "[::]:0" };
        let route = UdpSocket::bind(any).and_then(|socket| {
            // UDP connect는 경로만 정하고 패킷을 보내지 않는다.
            socket.connect(SocketAddr::new(address.ip(), 9))?;
            socket.local_addr()
        });
        let source = route.map_err(|_| Problem::NotTailscaleRoute)?.ip();
        self.own.iter().copied().find(|own| own.ip() == source).ok_or(Problem::NotTailscaleRoute)
    }
}

fn addresses(node: &Value) -> Vec<TailnetAddr> {
    let list = node["TailscaleIPs"].as_array().into_iter().flatten();
    list.filter_map(|ip| ip.as_str()?.parse::<IpAddr>().ok()?.try_into().ok()).collect()
}

/// `phone.example.ts.net.`의 첫 부분. 한글 기기 이름도 여기서는 영문과 숫자로 나온다.
fn dns_label(node: &Value) -> String {
    let name = node["DNSName"].as_str().unwrap_or_default();
    name.split('.').next().unwrap_or_default().to_owned()
}

fn executable() -> PathBuf {
    let installed = Path::new(r"C:\Program Files\Tailscale\tailscale.exe");
    if installed.exists() { installed.into() } else { "tailscale".into() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn tailnet(ip: &str) -> bool {
        ip.parse::<IpAddr>().is_ok_and(|ip| TailnetAddr::try_from(ip).is_ok())
    }

    #[test]
    fn accepts_only_tailscale_ranges() {
        for ip in ["100.64.0.0", "100.100.1.2", "100.127.255.255", "fd7a:115c:a1e0::1", "fd7a:115c:a1e0:ffff::1"] {
            assert!(tailnet(ip), "{ip}");
        }
        for ip in [
            "100.63.255.255", "100.128.0.0", "192.168.0.2", "10.0.0.1", "172.16.0.1", "127.0.0.1", "0.0.0.0",
            "203.0.113.5", "::1", "::", "fe80::1", "fd7a:115c:a1e1::1", "::ffff:100.64.0.1", "2001:db8::1",
        ] {
            assert!(!tailnet(ip), "{ip}");
        }
    }

    #[test]
    fn debug_output_hides_address() -> Result<()> {
        let address = TailnetAddr::try_from(IpAddr::from([100, 64, 0, 7]))?;
        assert!(!format!("{address:?}").contains("100"));
        Ok(())
    }

    fn status() -> Value {
        json!({
            "BackendState": "Running",
            "Self": { "DNSName": "office-pc.example.ts.net.", "TailscaleIPs": ["100.64.0.1", "fd7a:115c:a1e0::1"] },
            "Peer": {
                "a": { "DNSName": "phone.example.ts.net.", "OS": "android", "Online": true, "TailscaleIPs": ["100.64.0.2"] },
                "b": { "DNSName": "bad.example.ts.net.", "OS": "android", "Online": true, "TailscaleIPs": ["192.168.0.9"] },
            }
        })
    }

    #[test]
    fn reads_status_and_drops_non_tailnet_peers() -> Result<()> {
        let tailscale = Tailscale::parse(&status())?;
        assert_eq!(tailscale.name, "office-pc");
        let names: Vec<_> = tailscale.peers.iter().map(|peer| peer.name.as_str()).collect();
        assert_eq!(names, ["phone"]);
        assert!(tailscale.is_online(tailscale.peers[0].address));
        Ok(())
    }

    #[test]
    fn stopped_tailscale_is_reported() {
        let mut stopped = status();
        stopped["BackendState"] = json!("Stopped");
        assert!(matches!(Tailscale::parse(&stopped), Err(Problem::TailscaleOff)));
    }

    #[test]
    fn refuses_route_outside_tailscale() -> Result<()> {
        // 출발 주소가 PC의 Tailscale 주소 목록에 없으면 거부한다.
        let mut tailscale = Tailscale::parse(&status())?;
        tailscale.own.clear();
        let phone = tailscale.peers[0].address;
        assert_eq!(tailscale.source_for(phone).err(), Some(Problem::NotTailscaleRoute));
        Ok(())
    }
}
