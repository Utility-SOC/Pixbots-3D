//! Finding game servers on the LAN without a lobby: the client broadcasts a probe on [`crate::DISCOVERY_PORT`]; every game server
//! listening answers with its [`ServerInfo`].

use serde::{Deserialize, Serialize};
use std::net::{SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

pub const PROBE: &[u8] = b"PIXBOTS? 1";

/// What a server says about itself (to a probe, and to the lobby).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ServerInfo {
    pub name: String,
    /// The game port (the address is the one the answer came from).
    pub port: u16,
    pub players: u8,
    pub max_players: u8,
    pub league: u8,
    pub budget: u32,
    /// A match is being played (new players wait for the next).
    pub playing: bool,
}

/// The server's side: answer every probe waiting on `sock` (non-blocking).
pub fn answer(sock: &UdpSocket, info: &ServerInfo) {
    let mut buf = [0u8; 64];
    while let Ok((n, from)) = sock.recv_from(&mut buf) {
        if &buf[..n] == PROBE {
            if let Ok(j) = serde_json::to_vec(info) {
                let _ = sock.send_to(&j, from);
            }
        }
    }
}

/// Bind the server's discovery socket (None if the port is taken, say by a second server on the same machine: it is then found through
/// the lobby or by its address only).
pub fn listen(port: u16) -> Option<UdpSocket> {
    let s = UdpSocket::bind(("0.0.0.0", port)).ok()?;
    s.set_nonblocking(true).ok()?;
    Some(s)
}

/// The client's side: probe the LAN (and this machine) on `port`, and collect the answers that come within `wait`. Each game address is
/// the answer's sender with the server's game port.
pub fn discover_on(port: u16, wait: Duration) -> Vec<(SocketAddr, ServerInfo)> {
    let Ok(s) = UdpSocket::bind(("0.0.0.0", 0)) else { return Vec::new() };
    let _ = s.set_broadcast(true);
    let _ = s.send_to(PROBE, ("255.255.255.255", port));
    let _ = s.send_to(PROBE, ("127.0.0.1", port));
    let _ = s.set_read_timeout(Some(Duration::from_millis(50)));
    let end = Instant::now() + wait;
    let mut out: Vec<(SocketAddr, ServerInfo)> = Vec::new();
    let mut buf = [0u8; 2048];
    while Instant::now() < end {
        if let Ok((n, from)) = s.recv_from(&mut buf) {
            if let Ok(info) = serde_json::from_slice::<ServerInfo>(&buf[..n]) {
                let addr = SocketAddr::new(from.ip(), info.port);
                if !out.iter().any(|(a, _)| *a == addr) {
                    out.push((addr, info));
                }
            }
        }
    }
    out
}

pub fn discover(wait: Duration) -> Vec<(SocketAddr, ServerInfo)> {
    discover_on(crate::DISCOVERY_PORT, wait)
}
