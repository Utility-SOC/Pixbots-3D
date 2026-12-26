//! The client: join a game server, say ready, send commands, and receive the ticks to run. A reader thread turns the stream into
//! [`Event`]s; the game polls them every frame.

use crate::msg::Control;
use crate::wire::{read_frame, write_frame, Frame};
use pixbots_sim::command::PlayerCommand;
use std::io;
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::mpsc::{channel, Receiver};
use std::sync::OnceLock;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Control(Control),
    Tick {
        tick: u32,
        cmds: Vec<PlayerCommand>,
    },
    /// The connection is gone (the reason in words).
    Closed(String),
}

pub struct Client {
    stream: TcpStream,
    rx: Receiver<Event>,
    pub addr: SocketAddr,
    closed: bool,
}

/// This sim's fingerprint, worked out once (it plays a short match).
pub fn fingerprint() -> u64 {
    static F: OnceLock<u64> = OnceLock::new();
    *F.get_or_init(crate::setup::fingerprint)
}

impl Client {
    /// Connect and ask for a seat with this name and bot (its JSON). The answer (Welcome or Reject) arrives as an event.
    pub fn connect(addr: &str, name: &str, build_json: &str) -> io::Result<Client> {
        Self::connect_with(addr, name, build_json, crate::msg::Look::default())
    }

    /// The same, with how the bot looks to the others.
    pub fn connect_with(addr: &str, name: &str, build_json: &str, look: crate::msg::Look) -> io::Result<Client> {
        Self::connect_with_plugins(addr, name, build_json, look, Vec::new())
    }

    /// The same, with how the bot looks and the client's active plugins/mods.
    pub fn connect_with_plugins(addr: &str, name: &str, build_json: &str, look: crate::msg::Look, plugins: Vec<String>) -> io::Result<Client> {
        Self::connect_with_mods(addr, name, build_json, look, plugins, false)
    }

    /// The same, with active plugins/mods and whether any visual mods are active.
    pub fn connect_with_mods(
        addr: &str,
        name: &str,
        build_json: &str,
        look: crate::msg::Look,
        plugins: Vec<String>,
        has_visual_mods: bool,
    ) -> io::Result<Client> {
        Self::open(addr, name, build_json, look, plugins, has_visual_mods, crate::NET_FEATURES)
    }

    /// Join saying it can do only `features`, as an older game does (for tests).
    pub fn connect_as(addr: &str, name: &str, build_json: &str, features: u32) -> io::Result<Client> {
        Self::open(addr, name, build_json, crate::msg::Look::default(), Vec::new(), false, features)
    }

    fn open(
        addr: &str,
        name: &str,
        build_json: &str,
        look: crate::msg::Look,
        plugins: Vec<String>,
        has_visual_mods: bool,
        features: u32,
    ) -> io::Result<Client> {
        let a = addr.to_socket_addrs()?.next().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, format!("no address for {addr}")))?;
        let stream = TcpStream::connect_timeout(&a, Duration::from_secs(4))?;
        stream.set_nodelay(true)?;
        stream.set_write_timeout(Some(Duration::from_secs(3)))?;
        let (tx, rx) = channel();
        let mut reader = stream.try_clone()?;
        std::thread::spawn(move || loop {
            match read_frame(&mut reader) {
                Ok(Frame::Control(c)) => {
                    if tx.send(Event::Control(c)).is_err() {
                        return;
                    }
                }
                Ok(Frame::Tick { tick, cmds }) => {
                    if tx.send(Event::Tick { tick, cmds }).is_err() {
                        return;
                    }
                }
                Ok(Frame::Cmd { .. }) => {}
                Err(e) => {
                    let _ = tx.send(Event::Closed(if e.kind() == io::ErrorKind::UnexpectedEof {
                        "the server closed the connection".into()
                    } else {
                        e.to_string()
                    }));
                    return;
                }
            }
        });
        let mut c = Client { stream, rx, addr: a, closed: false };
        c.send(&Frame::Control(Control::Hello {
            version: crate::NET_VERSION,
            fingerprint: fingerprint(),
            name: name.chars().take(24).collect(),
            build: build_json.to_string(),
            look,
            plugins,
            has_visual_mods,
            features,
        }));
        Ok(c)
    }

    fn send(&mut self, f: &Frame) {
        if !self.closed && write_frame(&mut self.stream, f).is_err() {
            self.closed = true;
        }
    }

    pub fn ready(&mut self, ready: bool) {
        self.send(&Frame::Control(Control::Ready { ready }));
    }

    pub fn set_team(&mut self, team: u8) {
        self.send(&Frame::Control(Control::SetTeam { team }));
    }

    pub fn vote(&mut self, keep_going: bool) {
        self.send(&Frame::Control(Control::Vote { keep_going }));
    }

    pub fn command(&mut self, tick: u32, cmd: PlayerCommand) {
        self.send(&Frame::Cmd { tick, cmd });
    }

    pub fn hash(&mut self, tick: u32, hash: u64) {
        self.send(&Frame::Control(Control::Hash { tick, hash }));
    }

    /// Everything that has arrived.
    pub fn poll(&mut self) -> Vec<Event> {
        let mut out = Vec::new();
        while let Ok(e) = self.rx.try_recv() {
            out.push(e);
        }
        out
    }

    /// Wait up to `wait` for the next event.
    pub fn next(&mut self, wait: Duration) -> Option<Event> {
        self.rx.recv_timeout(wait).ok()
    }

    pub fn is_closed(&self) -> bool {
        self.closed
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.stream.shutdown(std::net::Shutdown::Both);
    }
}
