//! Several servers at once, from one program (`pixbots_host`). Each has its own port, mode and seats, and each is its own row in the LAN
//! browser: only one socket on a machine can hear the browser's probe, so the host answers it for all of them.

use crate::discover;
use crate::msg::Settings;
use crate::server::{self, Handle, Status};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const MAX_SERVERS: usize = 8;
pub const MAX_FILE: usize = 128 * 1024;

/// `hosting.json`: the servers to run, each written as the server's [`Settings`] (anything left out is the usual).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct HostFile {
    pub servers: Vec<Settings>,
}

pub fn parse(text: &str) -> Result<HostFile, String> {
    if text.len() > MAX_FILE {
        return Err("the file is too large".into());
    }
    let f: HostFile = serde_json::from_str(text).map_err(|e| format!("not a hosting file: {e}"))?;
    if f.servers.len() > MAX_SERVERS {
        return Err(format!("at most {MAX_SERVERS} servers"));
    }
    Ok(f)
}

pub fn write(f: &HostFile) -> String {
    format!("{}\n", serde_json::to_string_pretty(f).unwrap_or_default())
}

/// A mode given by name, ready to serve: a custom mode's file read, the mods in force required of players.
fn prepare(mut s: Settings) -> Result<Settings, String> {
    if s.mode.starts_with(pixbots_build::custommode::PREFIX) {
        s.custom = pixbots_build::custommode::load(&s.mode)?.1;
    } else {
        s.custom.clear();
        if !s.mode.is_empty() && pixbots_modes::ModeId::from_slug(&s.mode).is_none() {
            return Err(format!("no mode called {}", s.mode));
        }
    }
    if s.plugins.is_empty() {
        s.plugins = pixbots_build::modfs::loaded().into_iter().map(|m| m.name).collect();
    }
    s.name = s.name.chars().filter(|c| !c.is_control()).take(32).collect();
    Ok(s)
}

type Board = Arc<Mutex<Vec<(u64, Arc<Mutex<Status>>)>>>;

pub struct Host {
    running: Vec<(u64, Handle)>,
    board: Board,
    stop: Arc<AtomicBool>,
    answering: Option<std::thread::JoinHandle<()>>,
    next: u64,
    log: fn(&str),
    /// False when something else on this machine already answers the LAN browser: players must then join by address.
    pub discoverable: bool,
}

impl Host {
    pub fn new(discovery: Option<u16>, log: fn(&str)) -> Host {
        let board: Board = Default::default();
        let stop = Arc::new(AtomicBool::new(false));
        let sock = discovery.and_then(discover::listen);
        let discoverable = sock.is_some();
        let (b, st) = (board.clone(), stop.clone());
        let answering = sock.map(|sock| {
            std::thread::spawn(move || {
                while !st.load(Ordering::Relaxed) {
                    let infos: Vec<_> = b
                        .lock()
                        .map(|b| b.iter().filter_map(|(_, s)| s.lock().ok().map(|s| s.info.clone())).filter(|i| i.port != 0).collect())
                        .unwrap_or_default();
                    discover::answer_all(&sock, &infos);
                    std::thread::sleep(Duration::from_millis(20));
                }
            })
        });
        Host { running: Vec::new(), board, stop, answering, next: 1, log, discoverable }
    }

    /// Start a server; port 0, or the usual port (what a file that names none gets), takes the first free one from there up. The id stops
    /// it again.
    pub fn start(&mut self, settings: Settings) -> Result<u64, String> {
        if self.running.len() >= MAX_SERVERS {
            return Err(format!("at most {MAX_SERVERS} servers"));
        }
        let settings = prepare(settings)?;
        let ports: Vec<u16> =
            if settings.port == 0 || settings.port == crate::GAME_PORT { (crate::GAME_PORT..crate::GAME_PORT + 64).collect() } else { vec![settings.port] };
        let mut last = String::from("no free port");
        for port in ports {
            match server::spawn(Settings { port, ..settings.clone() }, None, self.log) {
                Ok(handle) => {
                    let id = self.next;
                    self.next += 1;
                    if let Ok(mut b) = self.board.lock() {
                        b.push((id, handle.status.clone()));
                    }
                    self.running.push((id, handle));
                    return Ok(id);
                }
                Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => last = format!("port {port} is taken"),
                Err(e) => return Err(e.to_string()),
            }
        }
        Err(last)
    }

    pub fn stop(&mut self, id: u64) {
        if let Ok(mut b) = self.board.lock() {
            b.retain(|x| x.0 != id);
        }
        if let Some(i) = self.running.iter().position(|x| x.0 == id) {
            self.running.remove(i).1.stop();
        }
    }

    /// The port and state of a running server.
    pub fn status(&self, id: u64) -> Option<(u16, Status)> {
        self.running.iter().find(|x| x.0 == id).map(|x| (x.1.port, x.1.status()))
    }

    pub fn running(&self) -> usize {
        self.running.len()
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        let ids: Vec<u64> = self.running.iter().map(|x| x.0).collect();
        for id in ids {
            self.stop(id);
        }
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.answering.take() {
            let _ = t.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_host_runs_several_servers_and_each_is_its_own_row_in_the_browser() {
        // a free UDP port for the test's browser, and no clash with a game running here
        let probe = std::net::UdpSocket::bind(("0.0.0.0", 0)).unwrap().local_addr().unwrap().port();
        let mut host = Host::new(Some(probe), |_| {});
        assert!(host.discoverable);
        let one = host.start(Settings { name: "Brawl".into(), mode: "arena_brawl".into(), port: 0, ..Default::default() }).unwrap();
        let two = host.start(Settings { name: "Plain".into(), port: 0, ..Default::default() }).unwrap();
        assert_ne!(host.status(one).unwrap().0, host.status(two).unwrap().0);
        std::thread::sleep(Duration::from_millis(200));
        let names = |v: Vec<(std::net::SocketAddr, discover::ServerInfo)>| {
            let mut n: Vec<String> = v.into_iter().map(|x| x.1.name).collect();
            n.sort();
            n
        };
        assert_eq!(names(discover::discover_on(probe, Duration::from_millis(600))), ["Brawl", "Plain"]);
        host.stop(one);
        assert_eq!(names(discover::discover_on(probe, Duration::from_millis(400))), ["Plain"]);
        assert!(host.start(Settings { mode: "nope".into(), ..Default::default() }).is_err());
    }

    #[test]
    fn servers_in_a_file_that_names_no_ports_all_start() {
        let mut host = Host::new(None, |_| {});
        let f = parse(r#"{"servers":[{"name":"One"},{"name":"Two"}]}"#).unwrap();
        let ids: Vec<u64> = f.servers.into_iter().map(|s| host.start(s).unwrap()).collect();
        assert_ne!(host.status(ids[0]).unwrap().0, host.status(ids[1]).unwrap().0);
    }

    #[test]
    fn a_hosting_file_reads_back_and_extra_keys_are_refused() {
        let f = parse(r#"{"servers":[{"name":"A","mode":"coop_waves","rules":{"waves":3}},{"name":"B"}]}"#).unwrap();
        assert_eq!(parse(&write(&f)).unwrap(), f);
        assert!(parse(r#"{"servers":[],"run":"x"}"#).is_err());
        assert!(parse(&format!(r#"{{"servers":[{}]}}"#, ["{}"; 9].join(","))).is_err());
    }
}
