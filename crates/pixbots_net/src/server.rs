//! The game server. Players connect and ask for a seat with their bot; the server checks it against the league and the displacement
//! budget its runner set. When enough are seated and all are ready, the match starts: the server sends everyone the seed and the bots,
//! then keeps time at 60 ticks a second, sending each tick the commands of every player (each player's newest). It runs the same world
//! itself: it compares the hashes clients report, and it decides the winner (the last bot standing; at the time limit, the one with the
//! most of itself left). Then the seats wait for the next match. It answers LAN discovery probes and registers with a lobby if given one.

use crate::discover::{self, ServerInfo};
use crate::msg::{check_bot, Control, Entrant, GameType, Seat, Settings, HASH_EVERY};
use crate::wire::{read_frame, write_frame, Frame};
use pixbots_sim::command::{PlayerCommand, BTN_CONFIRM};
use std::collections::{HashMap, VecDeque};
use std::io;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Buttons a client may not press in a LAN match (they drive the single-player director: starting waves and the like).
const BLOCKED: u32 = BTN_CONFIRM;
/// Seconds between a match's end and the seats waiting for the next.
const OVER_SECONDS: f32 = 5.0;

struct Conn {
    stream: TcpStream,
    from: SocketAddr,
    seat: Option<u8>,
    name: String,
    build: String,
    look: crate::msg::Look,
    displacement: u32,
    ready: bool,
    team: u8,
    /// Commands waiting, one used per tick (a client sends one per tick it runs, so the rates match); the last one used is repeated,
    /// without its turn, when none is waiting.
    queue: VecDeque<PlayerCommand>,
    last_cmd: PlayerCommand,
}

/// The most commands kept waiting for a player; beyond it the oldest is merged into the next (its turn kept, so no aim is lost).
const QUEUE_MAX: usize = 6;

impl Conn {
    fn push(&mut self, c: PlayerCommand) {
        self.queue.push_back(c);
        while self.queue.len() > QUEUE_MAX {
            if let Some(old) = self.queue.pop_front() {
                if let Some(next) = self.queue.front_mut() {
                    next.torso_turn = next.torso_turn.saturating_add(old.torso_turn);
                    next.torso_pitch = next.torso_pitch.saturating_add(old.torso_pitch);
                    next.buttons |= old.buttons & (pixbots_sim::command::BTN_JUMPJET | pixbots_sim::command::BTN_FIRE_1);
                }
            }
        }
    }

    /// The command for the next tick.
    fn take(&mut self) -> PlayerCommand {
        match self.queue.pop_front() {
            Some(c) => {
                self.last_cmd = c;
                c
            }
            None => PlayerCommand { torso_turn: 0, torso_pitch: 0, ..self.last_cmd },
        }
    }
}

enum Phase {
    Waiting,
    Playing(Box<Match>),
    Over(Instant),
}

struct Match {
    world: crate::setup::MatchWorld,
    /// The connection of each bot (index = the bot's index in the world); None once they have left.
    conns: Vec<Option<u32>>,
    names: Vec<String>,
    tick: u32,
    start: Instant,
    hashes: VecDeque<(u32, u64)>,
    desynced: Vec<bool>,
    vote_wave: Option<u32>,
    voted_yes: std::collections::HashSet<u32>,
}

/// What the server is doing, for its log and the tests.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status {
    /// What the server tells a LAN browser about itself.
    pub info: ServerInfo,
    pub seated: u8,
    pub playing: bool,
    pub tick: u32,
    pub matches: u32,
    pub last_winner: Option<String>,
    pub desyncs: u32,
}

pub struct Handle {
    pub port: u16,
    pub status: Arc<Mutex<Status>>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Handle {
    pub fn stop(mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
    pub fn wait(mut self) {
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
    pub fn status(&self) -> Status {
        self.status.lock().map(|s| s.clone()).unwrap_or_default()
    }
}

/// Start a server (port 0 in the settings: any free port; the handle says which). `discovery`: the UDP port to answer LAN probes on.
pub fn spawn(settings: Settings, discovery: Option<u16>, log: fn(&str)) -> io::Result<Handle> {
    let listener = TcpListener::bind(("0.0.0.0", settings.port))?;
    let port = listener.local_addr()?.port();
    listener.set_nonblocking(true)?;
    let stop = Arc::new(AtomicBool::new(false));
    let status = Arc::new(Mutex::new(Status::default()));
    let (s2, st2) = (stop.clone(), status.clone());
    let mut settings = settings;
    settings.port = port;
    settings.max_players = settings.max_players.clamp(2, 16);
    settings.min_players = settings.min_players.clamp(1, settings.max_players);
    if let Some(id) = pixbots_modes::ModeId::from_slug(&settings.mode) {
        // a mode seats only so many people; CPU bots take the rest, so one person can start it
        let most = pixbots_modes::build_plugin(id).meta().max_players.max(1);
        settings.max_players = settings.max_players.min(most as u8);
        settings.min_players = 1;
        // rules given with the settings (a host file's) come before the mode's own file, and must be good ones
        if settings.rules.is_empty() {
            let (rules, problem) = pixbots_build::moderules::load(id.slug());
            if let Some(p) = problem {
                log(&p);
            }
            settings.rules = rules.changes(id.slug());
        } else {
            pixbots_build::moderules::Rules::with(id.slug(), &settings.rules).map_err(std::io::Error::other)?;
        }
    }
    if !settings.custom.is_empty() {
        let def = pixbots_build::custommode::parse(&settings.custom).map_err(std::io::Error::other)?;
        settings.max_players = settings.max_players.min(def.seats.max(1));
        settings.min_players = 1;
    }
    let udp = discovery.and_then(discover::listen);
    log(&format!(
        "[server] \"{}\" on port {port}: league {}, displacement budget {}, {} to {} players{}",
        settings.name,
        settings.league,
        settings.budget_in_force(),
        settings.min_players,
        settings.max_players,
        if udp.is_some() { ", answering LAN probes" } else { "" }
    ));
    let thread = std::thread::spawn(move || Server::new(settings, listener, udp, s2, st2, log).run());
    Ok(Handle { port, status, stop, thread: Some(thread) })
}

struct Server {
    settings: Settings,
    listener: TcpListener,
    udp: Option<std::net::UdpSocket>,
    stop: Arc<AtomicBool>,
    status: Arc<Mutex<Status>>,
    log: fn(&str),
    conns: HashMap<u32, Conn>,
    next_id: u32,
    tx: Sender<(u32, Option<Frame>)>,
    rx: Receiver<(u32, Option<Frame>)>,
    phase: Phase,
    last_lobby: Option<Instant>,
}

impl Server {
    fn new(
        settings: Settings,
        listener: TcpListener,
        udp: Option<std::net::UdpSocket>,
        stop: Arc<AtomicBool>,
        status: Arc<Mutex<Status>>,
        log: fn(&str),
    ) -> Server {
        let (tx, rx) = channel();
        Server { settings, listener, udp, stop, status, log, conns: HashMap::new(), next_id: 1, tx, rx, phase: Phase::Waiting, last_lobby: None }
    }

    fn run(mut self) {
        while !self.stop.load(Ordering::Relaxed) {
            self.accept();
            while let Ok((id, f)) = self.rx.try_recv() {
                self.on_frame(id, f);
            }
            self.step();
            let info = self.info();
            if let Ok(mut s) = self.status.lock() {
                if s.info != info {
                    s.info = info.clone();
                }
            }
            if let Some(u) = &self.udp {
                discover::answer(u, &info);
            }
            self.lobby();
            std::thread::sleep(Duration::from_millis(if matches!(self.phase, Phase::Playing(_)) { 1 } else { 10 }));
        }
    }

    /// A log line, under this server's name (a host runs several).
    fn say(&self, line: String) {
        (self.log)(&line.replacen("[server]", &format!("[{}]", self.settings.name), 1));
    }

    fn info(&self) -> ServerInfo {
        let mode = if self.settings.mode.is_empty() {
            match self.settings.game_type {
                GameType::Ffa => "ffa".to_string(),
                GameType::Teams => "teams".to_string(),
                GameType::Coop => "coop".to_string(),
                GameType::Carrier => "carrier".to_string(),
            }
        } else {
            self.settings.mode.clone()
        };
        let map = if self.settings.map_type.is_empty() { "bare".to_string() } else { self.settings.map_type.clone() };
        ServerInfo {
            name: self.settings.name.clone(),
            port: self.settings.port,
            players: self.seated().len() as u8,
            max_players: self.settings.max_players,
            league: self.settings.league,
            budget: self.settings.budget_in_force(),
            playing: matches!(self.phase, Phase::Playing(_)),
            mode,
            map,
            cpu_bots: self.settings.cpu_bots,
        }
    }

    fn lobby(&mut self) {
        let Some(lobby) = self.settings.lobby.clone() else { return };
        if self.last_lobby.is_some_and(|t| t.elapsed().as_secs() < crate::lobby::REGISTER_EVERY) {
            return;
        }
        self.last_lobby = Some(Instant::now());
        let (info, log) = (self.info(), self.log);
        std::thread::spawn(move || {
            if let Err(e) = crate::lobby::register(&lobby, &info) {
                log(&format!("[server] could not reach the lobby {lobby}: {e}"));
            }
        });
    }

    fn accept(&mut self) {
        while let Ok((stream, from)) = self.listener.accept() {
            let _ = stream.set_nonblocking(false);
            let _ = stream.set_nodelay(true);
            let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
            let id = self.next_id;
            self.next_id += 1;
            let (tx, mut reader) = (
                self.tx.clone(),
                match stream.try_clone() {
                    Ok(r) => r,
                    Err(_) => continue,
                },
            );
            std::thread::spawn(move || loop {
                match read_frame(&mut reader) {
                    Ok(f) => {
                        if tx.send((id, Some(f))).is_err() {
                            return;
                        }
                    }
                    Err(_) => {
                        let _ = tx.send((id, None));
                        return;
                    }
                }
            });
            self.conns.insert(
                id,
                Conn {
                    stream,
                    from,
                    seat: None,
                    name: String::new(),
                    build: String::new(),
                    look: Default::default(),
                    displacement: 0,
                    ready: false,
                    team: 0,
                    queue: VecDeque::new(),
                    last_cmd: PlayerCommand::default(),
                },
            );
        }
    }

    fn send(&mut self, id: u32, f: &Frame) {
        let failed = self.conns.get_mut(&id).is_some_and(|c| write_frame(&mut c.stream, f).is_err());
        if failed {
            self.drop_conn(id);
        }
    }

    fn broadcast(&mut self, f: &Frame) {
        let bytes = crate::wire::encode(f);
        let mut failed = Vec::new();
        for (id, c) in self.conns.iter_mut().filter(|(_, c)| c.seat.is_some()) {
            if io::Write::write_all(&mut c.stream, &bytes).is_err() {
                failed.push(*id);
            }
        }
        for id in failed {
            self.drop_conn(id);
        }
    }

    fn seated(&self) -> Vec<Seat> {
        let mut v: Vec<Seat> = self
            .conns
            .values()
            .filter_map(|c| c.seat.map(|s| Seat { slot: s, name: c.name.clone(), ready: c.ready, displacement: c.displacement, team: c.team }))
            .collect();
        v.sort_by_key(|s| s.slot);
        v
    }

    fn seats_changed(&mut self) {
        let seats = self.seated();
        if let Ok(mut s) = self.status.lock() {
            s.seated = seats.len() as u8;
        }
        self.broadcast(&Frame::Control(Control::Seats { seats }));
    }

    fn drop_conn(&mut self, id: u32) {
        let Some(c) = self.conns.remove(&id) else { return };
        let _ = c.stream.shutdown(std::net::Shutdown::Both);
        if c.seat.is_some() {
            self.say(format!("[server] {} left", c.name));
            if let Phase::Playing(m) = &mut self.phase {
                for k in m.conns.iter_mut() {
                    if *k == Some(id) {
                        *k = None; // their bot stands where it is
                    }
                }
            }
            self.broadcast(&Frame::Control(Control::Note { text: format!("{} left", c.name) }));
            self.seats_changed();
        }
    }

    fn on_frame(&mut self, id: u32, f: Option<Frame>) {
        let Some(f) = f else {
            self.drop_conn(id);
            return;
        };
        match f {
            Frame::Control(Control::Hello { version, fingerprint, name, build, look, plugins, has_visual_mods, features }) => {
                self.hello(id, version, features, fingerprint, name, build, look, plugins, has_visual_mods)
            }
            Frame::Control(Control::Ready { ready }) => {
                if let Some(c) = self.conns.get_mut(&id).filter(|c| c.seat.is_some()) {
                    c.ready = ready;
                    self.seats_changed();
                }
            }
            Frame::Control(Control::SetTeam { team }) => {
                if let Some(c) = self.conns.get_mut(&id).filter(|c| c.seat.is_some()) {
                    c.team = team % 2;
                    self.seats_changed();
                }
            }
            Frame::Control(Control::Vote { keep_going }) => self.on_vote(id, keep_going),
            Frame::Control(Control::Hash { tick, hash }) => self.check_hash(id, tick, hash),
            Frame::Cmd { cmd, .. } => {
                if let Some(c) = self.conns.get_mut(&id) {
                    c.push(cmd);
                }
            }
            _ => {} // a client sends nothing else; ignore what it should not send
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn hello(
        &mut self,
        id: u32,
        version: u32,
        features: u32,
        fingerprint: u64,
        name: String,
        build: String,
        look: crate::msg::Look,
        plugins: Vec<String>,
        has_visual_mods: bool,
    ) {
        if self.conns.get(&id).is_some_and(|c| c.seat.is_some()) {
            return;
        }
        let reject = |s: &mut Self, reason: String| {
            s.say(format!("[server] turned away {}: {reason}", s.conns.get(&id).map_or(String::new(), |c| c.from.to_string())));
            s.send(id, &Frame::Control(Control::Reject { reason }));
            s.drop_conn(id);
        };
        if version != crate::NET_VERSION {
            return reject(self, format!("this server speaks version {} of the protocol, you {version}: update the game", crate::NET_VERSION));
        }
        // an older game ignores what it does not know, so it may join a match that needs nothing new
        if features < 1 && (!self.settings.rules.is_empty() || !self.settings.custom.is_empty()) {
            return reject(self, "this host plays its own mode rules: update the game to join".into());
        }
        if !self.settings.plugins.is_empty() && plugins != self.settings.plugins {
            return reject(self, format!("plugins differ: server requires [{}]", self.settings.plugins.join(", ")));
        }
        if self.settings.plugins.is_empty() {
            if has_visual_mods && !self.settings.allow_visual_mods {
                return reject(self, "this server disallows visual mods".into());
            }
            if !plugins.is_empty() && !has_visual_mods && !self.settings.allow_story_mods {
                return reject(self, "this server disallows story mods".into());
            }
        }
        if fingerprint != crate::client::fingerprint() {
            self.say(format!("[server] fingerprints: theirs {fingerprint:016x}, ours {:016x}", crate::client::fingerprint()));
            return reject(self, "this server runs a different version of the game: both sides need the same one".into());
        }
        if matches!(self.phase, Phase::Playing(_)) {
            return reject(self, "a match is being played: try again in a minute".into());
        }
        let taken: Vec<u8> = self.seated().iter().map(|s| s.slot).collect();
        if taken.len() >= self.settings.max_players as usize {
            return reject(self, format!("the server is full ({} players)", self.settings.max_players));
        }
        let (_, d) = match check_bot(&build, &self.settings) {
            Ok(x) => x,
            Err(e) => return reject(self, e),
        };
        let slot = (0..=255u8).find(|s| !taken.contains(s)).unwrap_or(0);
        let mut name: String = name.chars().filter(|c| !c.is_control()).take(24).collect();
        if name.trim().is_empty() {
            name = format!("Player {}", slot + 1);
        }
        if let Some(c) = self.conns.get_mut(&id) {
            c.seat = Some(slot);
            c.name = name.clone();
            c.build = build;
            c.look = crate::msg::Look {
                kit: look.kit.chars().take(200).collect(),
                paint: look.paint.map(|p| p.map(|c| c.map(|x| if x.is_finite() { x.clamp(0.0, 1.0) } else { 0.5 }))),
            };
            c.displacement = d;
            c.ready = false;
            c.team = slot % 2;
        }
        self.say(format!("[server] {name} sat down (seat {}, displacement {d})", slot + 1));
        let settings = self.settings.clone();
        self.send(id, &Frame::Control(Control::Welcome { slot, settings }));
        self.broadcast(&Frame::Control(Control::Note { text: format!("{name} sat down") }));
        self.seats_changed();
    }

    fn check_hash(&mut self, id: u32, tick: u32, hash: u64) {
        let Phase::Playing(m) = &mut self.phase else { return };
        let Some(k) = m.conns.iter().position(|c| *c == Some(id)) else { return };
        let Some(&(_, mine)) = m.hashes.iter().find(|(t, _)| *t == tick) else { return };
        if mine != hash && !m.desynced[k] {
            m.desynced[k] = true;
            let name = m.names[k].clone();
            self.say(format!("[server] DESYNC: {name}'s world differs from the server's at tick {tick}"));
            if let Ok(mut s) = self.status.lock() {
                s.desyncs += 1;
            }
            self.broadcast(&Frame::Control(Control::Desync { tick, slot: k as u8 }));
        }
    }

    fn step(&mut self) {
        match &self.phase {
            Phase::Waiting => {
                let seats = self.seated();
                if seats.len() >= self.settings.min_players as usize && seats.iter().all(|s| s.ready) {
                    self.start();
                }
            }
            Phase::Over(t) => {
                if t.elapsed().as_secs_f32() >= OVER_SECONDS {
                    self.phase = Phase::Waiting;
                    self.seats_changed();
                }
            }
            Phase::Playing(_) => self.play(),
        }
    }

    fn start(&mut self) {
        let mut seated: Vec<(u8, u32)> = self.conns.iter().filter_map(|(id, c)| c.seat.map(|s| (s, *id))).collect();
        seated.sort();
        let entrants: Vec<Entrant> = seated
            .iter()
            .enumerate()
            .map(|(i, (_, id))| Entrant {
                slot: i as u8,
                name: self.conns[id].name.clone(),
                build: self.conns[id].build.clone(),
                look: self.conns[id].look.clone(),
                team: self.conns[id].team,
            })
            .collect();
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64) | 1;
        for (i, (_, id)) in seated.iter().enumerate() {
            if let Some(c) = self.conns.get_mut(id) {
                c.last_cmd = PlayerCommand::default();
                c.queue.clear();
            }
            self.send(*id, &Frame::Control(Control::Start { seed, entrants: entrants.clone(), you: i as u8, settings: self.settings.clone() }));
        }
        let names: Vec<String> = entrants.iter().map(|e| e.name.clone()).collect();
        self.say(format!(
            "[server] the match begins ({}, map: {}): {}",
            self.settings.game_type.label(),
            if self.settings.map_type.is_empty() { "bare" } else { self.settings.map_type.as_str() },
            names.join(", ")
        ));
        let n = entrants.len();
        self.phase = Phase::Playing(Box::new(Match {
            world: crate::setup::MatchWorld::new(seed, &entrants, &self.settings),
            conns: seated.iter().map(|(_, id)| Some(*id)).collect(),
            names,
            tick: 0,
            start: Instant::now(),
            hashes: VecDeque::new(),
            desynced: vec![false; n],
            vote_wave: None,
            voted_yes: std::collections::HashSet::new(),
        }));
        if let Ok(mut s) = self.status.lock() {
            s.playing = true;
        }
    }

    fn play(&mut self) {
        let Phase::Playing(m) = &mut self.phase else { return };
        let due = (m.start.elapsed().as_secs_f64() * pixbots_sim::world::TICK_HZ as f64) as u32;
        let mut frames = Vec::new();
        let mut over: Option<Option<usize>> = None;
        while m.tick < due && over.is_none() {
            let mut cmds: Vec<PlayerCommand> = Vec::with_capacity(m.conns.len());
            for (i, id) in m.conns.iter().enumerate() {
                let mut c = id.and_then(|id| self.conns.get_mut(&id)).map_or(PlayerCommand::default(), |c| c.take());
                c.player = i as u8;
                c.seq = m.tick + 1;
                c.buttons &= !BLOCKED;
                cmds.push(c);
            }
            m.world.tick(&cmds);
            frames.push(Frame::Tick { tick: m.tick, cmds });
            if (m.tick + 1) % HASH_EVERY == 0 {
                m.hashes.push_back((m.tick, m.world.world().state_hash()));
                if m.hashes.len() > 64 {
                    m.hashes.pop_front();
                }
            }
            m.tick += 1;
            over = match &m.world {
                // a mode says when it is over; the winner is the first person on the winning team, if there is one
                crate::setup::MatchWorld::Mode(r) => {
                    r.outcome.as_ref().map(|o| o.winner_team.and_then(|t| (0..m.names.len()).find(|&i| r.world.mechs().get(i).is_some_and(|b| b.team == t))))
                }
                crate::setup::MatchWorld::Plain(w) => decide(w, m.tick, self.settings.time_limit, self.settings.game_type),
            };
        }
        let (tick, names) = (m.tick, m.names.clone());
        let mut vote_prompt: Option<u32> = None;
        if self.settings.game_type == GameType::Coop && self.settings.mode.is_empty() {
            let g = m.world.world().snapshot().game;
            if g.phase == pixbots_sim::Phase::Cleared && g.wave > 0 && g.wave % 10 == 0 && m.vote_wave != Some(g.wave) {
                m.vote_wave = Some(g.wave);
                m.voted_yes.clear();
                m.world.set_wave_hold(true);
                vote_prompt = Some(g.wave);
            }
        }
        for f in &frames {
            self.broadcast(f);
        }
        if let Some(wave) = vote_prompt {
            self.say(format!("[server] co-op wave {wave} cleared: voting to continue"));
            self.broadcast(&Frame::Control(Control::VoteContinue { wave }));
        }
        if let Ok(mut s) = self.status.lock() {
            s.tick = tick;
        }
        if let Some(w) = over {
            let name = w.map_or("nobody (a draw)".to_string(), |k| names[k].clone());
            self.say(format!("[server] the match is over at tick {tick}: {name} wins"));
            self.broadcast(&Frame::Control(Control::Over { winner: w.map(|k| k as u8), name: name.clone() }));
            for c in self.conns.values_mut() {
                c.ready = false;
            }
            if let Ok(mut s) = self.status.lock() {
                s.playing = false;
                s.matches += 1;
                s.last_winner = Some(name);
            }
            self.phase = Phase::Over(Instant::now());
        }
    }

    fn on_vote(&mut self, id: u32, keep_going: bool) {
        if !keep_going {
            self.drop_conn(id);
        }
        let Phase::Playing(m) = &mut self.phase else { return };
        if m.vote_wave.is_none() {
            return;
        }
        if keep_going {
            m.voted_yes.insert(id);
        }
        let active: Vec<u32> = m.conns.iter().filter_map(|c| *c).collect();
        if !active.is_empty() && active.iter().all(|cid| m.voted_yes.contains(cid)) {
            m.world.set_wave_hold(false);
        }
    }
}

/// Whether the match is over after `tick` for the given [`GameType`].
pub fn decide(w: &pixbots_sim::World, tick: u32, time_limit: u32, game_type: GameType) -> Option<Option<usize>> {
    let m = w.mechs();
    let alive: Vec<usize> = (0..m.len()).filter(|&i| !m[i].dead).collect();
    match game_type {
        GameType::Ffa | GameType::Carrier => {
            if m.len() >= 2 && alive.len() <= 1 {
                return Some(alive.first().copied());
            }
        }
        GameType::Teams => {
            if m.len() >= 2 {
                let first_team = alive.first().map(|&i| m[i].team);
                if alive.is_empty() {
                    return Some(None);
                }
                if let Some(t) = first_team {
                    if alive.iter().all(|&i| m[i].team == t) {
                        return Some(alive.first().copied());
                    }
                }
            }
        }
        GameType::Coop => {
            let players_alive = m.iter().any(|x| x.team == 0 && !x.dead);
            if !players_alive {
                return Some(None);
            }
        }
    }
    if time_limit > 0 && tick >= time_limit * pixbots_sim::world::TICK_HZ {
        // the most of itself left wins; a tie for the most is a draw
        let best = alive.iter().map(|&i| m[i].integrity).fold(f32::MIN, f32::max);
        let top: Vec<usize> = alive.iter().copied().filter(|&i| m[i].integrity >= best - 1e-4).collect();
        return Some(if top.len() == 1 { Some(top[0]) } else { None });
    }
    None
}

#[cfg(test)]
mod decide_tests {
    use super::*;

    #[test]
    fn untouched_bots_at_the_time_limit_draw() {
        let w = crate::setup::world_of(3, &[crate::setup::starter(), crate::setup::starter()]);
        assert_eq!(decide(&w, 10, 1, GameType::Ffa), None, "not yet");
        assert_eq!(decide(&w, 60, 1, GameType::Ffa), Some(None), "a draw");
    }

    #[test]
    fn teams_and_coop_and_map_types_build_cleanly() {
        let starters = [crate::setup::starter(), crate::setup::starter()];
        let teams = crate::setup::world_of_with(7, &starters, GameType::Teams, "city");
        assert_eq!(teams.mechs()[0].team, 0);
        assert_eq!(teams.mechs()[1].team, 1);
        assert!(!teams.snapshot().terrain.is_empty(), "city map should populate terrain");
        assert_eq!(decide(&teams, 10, 0, GameType::Teams), None);

        let coop = crate::setup::world_of_with(7, &starters, GameType::Coop, "forest");
        assert_eq!(coop.mechs()[0].team, 0);
        assert_eq!(coop.mechs()[1].team, 0);
        assert!(coop.snapshot().game.enemies_left > 0, "coop should spawn enemies");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_player_s_commands_are_used_one_a_tick_and_no_turn_is_lost() {
        let (a, _b) = {
            let l = TcpListener::bind("127.0.0.1:0").unwrap();
            let a = TcpStream::connect(l.local_addr().unwrap()).unwrap();
            (a, l.accept().unwrap())
        };
        let from = a.local_addr().unwrap();
        let mut c = Conn {
            stream: a,
            from,
            seat: Some(0),
            name: String::new(),
            build: String::new(),
            look: Default::default(),
            displacement: 0,
            ready: true,
            team: 0,
            queue: VecDeque::new(),
            last_cmd: PlayerCommand::default(),
        };
        for k in 0..10 {
            c.push(PlayerCommand { torso_turn: 10, throttle: k, ..Default::default() });
        }
        assert_eq!(c.queue.len(), QUEUE_MAX);
        let mut turned = 0;
        let mut last = PlayerCommand::default();
        for _ in 0..QUEUE_MAX {
            last = c.take();
            turned += last.torso_turn as i32;
        }
        assert_eq!(turned, 100, "every turn arrives");
        assert_eq!(last.throttle, 9);
        // none waiting: the last is held, without turning again
        let held = c.take();
        assert_eq!((held.throttle, held.torso_turn), (9, 0));
    }
}

#[cfg(test)]
mod mode_tests {
    use super::*;
    use crate::client::{Client, Event};
    use crate::msg::Control;
    use std::time::{Duration, Instant};

    /// One person hosts a mode: the match starts, CPU bots fill the table, and the client's copy of the world stays the server's.
    #[test]
    fn a_hosted_game_mode_runs_the_same_on_the_server_and_the_client() {
        for mode in ["arena_brawl", "coop_waves", "daily_table"] {
            let mut settings = Settings { port: 0, mode: mode.to_string(), ..Settings::default() };
            if mode == "daily_table" {
                settings.rules.insert("first_wave_seconds".to_string(), 0); // no quiet opening: the fight itself has to match
            }
            let server = spawn(settings, None, |_| {}).unwrap();
            let build = pixbots_build::save::to_json(&crate::setup::starter());
            let mut c = Client::connect(&format!("127.0.0.1:{}", server.port), "Ada", &build).unwrap();
            // the server picks its seed from the clock, and on some the lone player is knocked out within five seconds: that match is over, not stuck
            let (mut world, mut ticks, mut over) = (None, 0u32, false);
            let until = Instant::now() + Duration::from_secs(20);
            while ticks < 300 && !over && Instant::now() < until {
                for e in c.poll() {
                    match e {
                        Event::Control(Control::Welcome { .. }) => c.ready(true),
                        Event::Control(Control::Start { seed, entrants, settings, .. }) => {
                            world = Some(crate::setup::MatchWorld::new(seed, &entrants, &settings))
                        }
                        Event::Control(Control::Desync { tick, .. }) => panic!("{mode}: out of step at tick {tick}"),
                        Event::Control(Control::Over { .. }) => over = true,
                        Event::Tick { tick, cmds } => {
                            let w: &mut crate::setup::MatchWorld = world.as_mut().expect("start before ticks");
                            w.tick(&cmds);
                            ticks += 1;
                            c.command(tick + 1, PlayerCommand { player: 0, throttle: 50, ..Default::default() });
                            if (tick + 1) % HASH_EVERY == 0 {
                                c.hash(tick, w.world().state_hash());
                            }
                        }
                        _ => {}
                    }
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            assert!(ticks >= 300 || (over && ticks > 0), "{mode}: only {ticks} ticks");
        }
    }
}

#[cfg(test)]
mod join_tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn answer(settings: Settings, features: u32) -> String {
        let h = spawn(Settings { port: 0, ..settings }, None, |_| {}).unwrap();
        let mut c = crate::client::Client::connect_as(&format!("127.0.0.1:{}", h.port), "t", &pixbots_build::save::to_json(&crate::setup::starter()), features)
            .unwrap();
        let end = Instant::now() + Duration::from_secs(10);
        while Instant::now() < end {
            for e in c.poll() {
                match e {
                    crate::client::Event::Control(crate::msg::Control::Welcome { .. }) => return "welcome".into(),
                    crate::client::Event::Control(crate::msg::Control::Reject { reason }) => return reason,
                    _ => {}
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        "nothing".into()
    }

    /// A game that does not know the new things may still join a plain match, and is turned away with the reason from one that needs them.
    #[test]
    fn an_older_game_joins_unless_the_match_needs_what_it_does_not_have() {
        let league = Settings { league: 4, ..Default::default() };
        assert_eq!(answer(league.clone(), 0), "welcome");
        let custom = pixbots_build::custommode::write(&pixbots_build::custommode::templates()[0].1);
        let own = Settings { mode: "custom:mine".into(), custom, ..league.clone() };
        assert!(answer(own.clone(), 0).contains("update the game"));
        assert_eq!(answer(own, crate::NET_FEATURES), "welcome");
    }
}
