//! The lobby server: the list of game servers for the server browser. Game servers register every [`REGISTER_EVERY`] seconds; a server
//! not heard from for [`FORGET_AFTER`] seconds drops off the list. One request per connection, one JSON line each way:
//! `{"op":"register","info":{...}}` (the address is the one the request came from) and `{"op":"list"}`.
//! The user's VPS is meant to run only this (EXEC_PLAN, 2026-11-28); a mod group can run its own and players type in its address.

use crate::discover::ServerInfo;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{self, BufRead, BufReader, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const REGISTER_EVERY: u64 = 15;
pub const FORGET_AFTER: u64 = 45;
/// The most servers one address may list (a typo loop or a prank cannot fill the list).
pub const PER_ADDRESS: usize = 8;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Listing {
    /// Where to connect ("ip:port").
    pub addr: String,
    pub info: ServerInfo,
    /// Seconds since the server last registered.
    pub age: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "lowercase")]
enum Request {
    Register { info: ServerInfo },
    List,
}

#[derive(Default)]
struct Book {
    servers: HashMap<SocketAddr, (ServerInfo, Instant)>,
}

impl Book {
    fn register(&mut self, ip: IpAddr, info: ServerInfo, now: Instant) -> bool {
        let addr = SocketAddr::new(ip, info.port);
        self.forget(now);
        if !self.servers.contains_key(&addr) && self.servers.keys().filter(|a| a.ip() == ip).count() >= PER_ADDRESS {
            return false;
        }
        let mut info = info;
        info.name = info.name.chars().filter(|c| !c.is_control()).take(48).collect();
        self.servers.insert(addr, (info, now));
        true
    }
    fn forget(&mut self, now: Instant) {
        self.servers.retain(|_, (_, t)| now.duration_since(*t).as_secs() < FORGET_AFTER);
    }
    fn list(&mut self, now: Instant) -> Vec<Listing> {
        self.forget(now);
        let mut v: Vec<Listing> =
            self.servers.iter().map(|(a, (i, t))| Listing { addr: a.to_string(), info: i.clone(), age: now.duration_since(*t).as_secs() }).collect();
        v.sort_by(|a, b| a.info.name.cmp(&b.info.name).then(a.addr.cmp(&b.addr)));
        v
    }
}

pub struct LobbyHandle {
    pub port: u16,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl LobbyHandle {
    pub fn stop(mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
    /// Run until the process ends (the `--lobby-server` command).
    pub fn wait(mut self) {
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Start a lobby server on `port` (0: any free port; the handle says which).
pub fn spawn(port: u16, log: fn(&str)) -> io::Result<LobbyHandle> {
    let listener = TcpListener::bind(("0.0.0.0", port))?;
    let port = listener.local_addr()?.port();
    listener.set_nonblocking(true)?;
    let stop = Arc::new(AtomicBool::new(false));
    let book = Arc::new(Mutex::new(Book::default()));
    let s2 = stop.clone();
    let thread = std::thread::spawn(move || {
        while !s2.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((conn, from)) => {
                    let book = book.clone();
                    std::thread::spawn(move || {
                        if let Err(e) = serve(conn, from, &book) {
                            log(&format!("[lobby] {from}: {e}"));
                        }
                    });
                }
                Err(_) => std::thread::sleep(Duration::from_millis(20)),
            }
        }
    });
    log(&format!("[lobby] listening on port {port}"));
    Ok(LobbyHandle { port, stop, thread: Some(thread) })
}

fn serve(conn: TcpStream, from: SocketAddr, book: &Mutex<Book>) -> io::Result<()> {
    conn.set_nonblocking(false)?;
    conn.set_read_timeout(Some(Duration::from_secs(5)))?;
    conn.set_write_timeout(Some(Duration::from_secs(5)))?;
    let mut line = String::new();
    BufReader::new(conn.try_clone()?).take(64 * 1024).read_line(&mut line)?;
    let reply = match serde_json::from_str::<Request>(line.trim()) {
        Ok(Request::Register { info }) => {
            let ok = book.lock().map(|mut b| b.register(from.ip(), info, Instant::now())).unwrap_or(false);
            serde_json::json!({ "ok": ok })
        }
        Ok(Request::List) => serde_json::json!({ "servers": book.lock().map(|mut b| b.list(Instant::now())).unwrap_or_default() }),
        Err(e) => serde_json::json!({ "error": e.to_string() }),
    };
    let mut w = conn;
    w.write_all(format!("{reply}\n").as_bytes())
}

use std::io::Read as _;

fn ask(lobby: &str, req: &Request) -> io::Result<serde_json::Value> {
    let addr = lobby.to_socket_addrs()?.next().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no such lobby"))?;
    let mut c = TcpStream::connect_timeout(&addr, Duration::from_secs(3))?;
    c.set_read_timeout(Some(Duration::from_secs(5)))?;
    c.write_all(format!("{}\n", serde_json::to_string(req)?).as_bytes())?;
    let mut line = String::new();
    BufReader::new(c).read_line(&mut line)?;
    Ok(serde_json::from_str(line.trim())?)
}

/// A game server telling the lobby it is there.
pub fn register(lobby: &str, info: &ServerInfo) -> io::Result<bool> {
    Ok(ask(lobby, &Request::Register { info: info.clone() })?.get("ok").and_then(|v| v.as_bool()).unwrap_or(false))
}

/// The lobby's list.
pub fn list(lobby: &str) -> io::Result<Vec<Listing>> {
    let v = ask(lobby, &Request::List)?;
    Ok(serde_json::from_value(v.get("servers").cloned().unwrap_or_default()).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn servers_register_and_are_listed_then_forgotten() {
        let mut b = Book::default();
        let t0 = Instant::now();
        let ip: IpAddr = "10.0.0.5".parse().unwrap();
        assert!(b.register(ip, ServerInfo { name: "Frank's\u{7} table".into(), port: 47810, ..Default::default() }, t0));
        assert!(b.register(ip, ServerInfo { name: "back room".into(), port: 47820, ..Default::default() }, t0));
        let l = b.list(t0);
        assert_eq!(l.len(), 2);
        assert_eq!(l[0].info.name, "Frank's table", "control characters are dropped");
        assert_eq!(l[0].addr, "10.0.0.5:47810");
        // registering again refreshes, never duplicates
        b.register(ip, ServerInfo { name: "back room".into(), port: 47820, players: 3, ..Default::default() }, t0);
        assert_eq!(b.list(t0).len(), 2);
        // one address cannot fill the list
        for p in 0..20 {
            b.register(ip, ServerInfo { port: 50000 + p, ..Default::default() }, t0);
        }
        assert_eq!(b.list(t0).len(), PER_ADDRESS);
        // silence: forgotten
        assert!(b.list(t0 + Duration::from_secs(FORGET_AFTER + 1)).is_empty());
    }

    #[test]
    fn over_the_network() {
        let h = spawn(0, |_| {}).unwrap();
        let lobby = format!("127.0.0.1:{}", h.port);
        assert!(register(&lobby, &ServerInfo { name: "test".into(), port: 47999, league: 2, ..Default::default() }).unwrap());
        let l = list(&lobby).unwrap();
        assert_eq!(l.len(), 1);
        assert_eq!((l[0].addr.as_str(), l[0].info.league), ("127.0.0.1:47999", 2));
        h.stop();
    }
}
