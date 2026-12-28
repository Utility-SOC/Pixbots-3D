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
    /// Game mode slug or plain type ("ffa", "teams", "coop", "carrier", or mode slug).
    pub mode: String,
    /// Table / map name ("bare" or map id).
    pub map: String,
    /// Number of CPU bots in the match.
    pub cpu_bots: u8,
}

impl ServerInfo {
    /// The same with every text short and printable: it comes from somebody else's computer.
    pub fn tidy(self) -> ServerInfo {
        let short = |s: String| s.chars().filter(|c| !c.is_control()).take(48).collect();
        ServerInfo { name: short(self.name), mode: short(self.mode), map: short(self.map), ..self }
    }
}

/// The most answers one look round the LAN keeps.
const MOST_FOUND: usize = 200;

/// The server's side: answer every probe waiting on `sock` (non-blocking).
pub fn answer(sock: &UdpSocket, info: &ServerInfo) {
    answer_all(sock, std::slice::from_ref(info));
}

/// Answer every probe waiting with each of `infos` (a host of several servers).
pub fn answer_all(sock: &UdpSocket, infos: &[ServerInfo]) {
    let mut buf = [0u8; 64];
    while let Ok((n, from)) = sock.recv_from(&mut buf) {
        if &buf[..n] == PROBE {
            for info in infos {
                if let Ok(j) = serde_json::to_vec(info) {
                    let _ = sock.send_to(&j, from);
                }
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
    while Instant::now() < end && out.len() < MOST_FOUND {
        if let Ok((n, from)) = s.recv_from(&mut buf) {
            if let Ok(info) = serde_json::from_slice::<ServerInfo>(&buf[..n]) {
                add(&mut out, SocketAddr::new(from.ip(), info.port), info.tidy());
            }
        }
    }
    out
}

/// Add an answer to the list. A server on this machine answers twice (the broadcast and the loopback probe): one answer from the same
/// port with the same description is the same server, kept under its LAN address (the one other players can reach).
fn add(out: &mut Vec<(SocketAddr, ServerInfo)>, addr: SocketAddr, info: ServerInfo) {
    if let Some(k) = out.iter().position(|(a, i)| *a == addr || (a.port() == addr.port() && *i == info && (a.ip().is_loopback() || addr.ip().is_loopback()))) {
        if out[k].0.ip().is_loopback() && !addr.ip().is_loopback() {
            out[k].0 = addr;
        }
        return;
    }
    out.push((addr, info));
}

pub fn discover(wait: Duration) -> Vec<(SocketAddr, ServerInfo)> {
    discover_on(crate::DISCOVERY_PORT, wait)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_server_answering_twice_is_listed_once_under_its_lan_address() {
        let info = ServerInfo { name: "Back room".into(), port: 47810, ..Default::default() };
        let mut out = Vec::new();
        add(&mut out, "127.0.0.1:47810".parse().unwrap(), info.clone());
        add(&mut out, "192.168.1.41:47810".parse().unwrap(), info.clone());
        add(&mut out, "192.168.1.50:47810".parse().unwrap(), info.clone()); // another machine with the same name: its own row
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].0.to_string(), "192.168.1.41:47810");
    }
}
