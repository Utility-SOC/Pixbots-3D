//! LAN play in the game (the network side is `pixbots_net`).
//!
//! - `pixbots --server [--port N] [--name TEXT] [--league common|uncommon|rare|legendary|mythic|0-4] [--budget N] [--tile-cap RARITY]
//!   [--min-players N] [--max-players N] [--time-limit SECONDS] [--lobby HOST:PORT] [--no-discovery]`: a headless game server.
//! - `pixbots --lobby-server [--port N]`: a lobby server (the server browser's list).
//! - `pixbots --lan-list [--lobby HOST:PORT]`: print the servers on the LAN (and on a lobby).
//! - `pixbots --connect HOST[:PORT]` (or `--connect lan`: the first server found on the LAN) `[--player-name NAME]`: play.
//!
//! In a match every client runs the same world (lockstep), so nothing on one side may change it on its own: the garage, debug grants
//! and pausing are off while connected. The world's bot 0 is not always you: the snapshot each client draws is remapped so its own bot
//! is first (what the renderer and the HUD treat as "the player"), which changes only what is drawn.

use pixbots_net::client::{Client, Event};
use pixbots_net::msg::{Control, Entrant, GameType, Seat, Settings};
use pixbots_sim::command::PlayerCommand;
use std::collections::VecDeque;
use std::time::Duration;

fn log(s: &str) {
    println!("{s}");
}

fn rarity_arg(v: &str) -> Option<u8> {
    match v.to_ascii_lowercase().as_str() {
        "common" => Some(0),
        "uncommon" => Some(1),
        "rare" => Some(2),
        "legendary" => Some(3),
        "mythic" => Some(4),
        n => n.parse::<u8>().ok().filter(|r| *r <= 4),
    }
}

/// The server's settings from the command line.
pub fn server_settings(argv: &[String]) -> Result<Settings, String> {
    let mut s = Settings::default();
    let mut it = argv.iter();
    while let Some(a) = it.next() {
        let mut val = |name: &str| it.next().cloned().ok_or(format!("{name} needs a value"));
        match a.as_str() {
            "--port" => s.port = val("--port")?.parse().map_err(|_| "--port: a number")?,
            "--name" => s.name = val("--name")?,
            "--league" => s.league = rarity_arg(&val("--league")?).ok_or("--league: common, uncommon, rare, legendary or mythic")?,
            "--budget" => s.budget = val("--budget")?.parse().map_err(|_| "--budget: a number (0: the league's)")?,
            "--tile-cap" => s.tile_cap = Some(rarity_arg(&val("--tile-cap")?).ok_or("--tile-cap: a rarity")?),
            "--min-players" => s.min_players = val("--min-players")?.parse().map_err(|_| "--min-players: a number")?,
            "--max-players" => s.max_players = val("--max-players")?.parse().map_err(|_| "--max-players: a number")?,
            "--time-limit" => s.time_limit = val("--time-limit")?.parse().map_err(|_| "--time-limit: seconds")?,
            "--lobby" => s.lobby = Some(val("--lobby")?),
            "--game-type" | "--mode" => {
                let raw = val(a.as_str())?;
                match GameType::parse(&raw) {
                    Some(t) => s.game_type = t,
                    None if pixbots_modes::ModeId::from_slug(&raw).is_some() => s.mode = raw,
                    None if raw.starts_with(pixbots_build::custommode::PREFIX) => {
                        s.custom = pixbots_build::custommode::load(&raw)?.1;
                        s.mode = raw;
                    }
                    None => return Err("--game-type: ffa, teams, coop, carrier, or a game mode's name".into()),
                }
            }
            "--map-type" | "--map" => s.map_type = val(a.as_str())?,
            "--plugin" | "--plugins" => {
                for p in val(a.as_str())?.split(',').map(str::trim).filter(|p| !p.is_empty()) {
                    s.plugins.push(p.to_string());
                }
            }
            "--boss-run" => s.boss_run = true,
            "--standard-run" => s.boss_run = false,
            "--major-tom" => s.major_tom = true,
            "--no-major-tom" => s.major_tom = false,
            "--friendly-fire" => s.friendly_fire = true,
            "--no-friendly-fire" => s.friendly_fire = false,
            "--allow-story-mods" => s.allow_story_mods = true,
            "--no-story-mods" => s.allow_story_mods = false,
            "--allow-visual-mods" => s.allow_visual_mods = true,
            "--no-visual-mods" => s.allow_visual_mods = false,
            _ => {}
        }
    }
    if s.plugins.is_empty() {
        s.plugins = active_plugins();
    }
    Ok(s)
}

/// Active mod/plugin names currently loaded via `modfs`.
pub fn active_plugins() -> Vec<String> {
    pixbots_build::modfs::loaded().into_iter().map(|m| m.name).collect()
}

/// True if any loaded mod overrides files outside `story/` and `cutscenes/`.
pub fn has_visual_mods() -> bool {
    pixbots_build::modfs::loaded().into_iter().any(|m| {
        std::fs::read_dir(m.dir.join("config")).into_iter().flatten().flatten().any(|e| {
            let name = e.file_name();
            let n = name.to_string_lossy();
            n != "story" && n != "cutscenes"
        })
    })
}

/// Run a headless LAN command if the command line asks for one (true: it ran; the game does not start).
pub fn headless(argv: &[String]) -> bool {
    let has = |f: &str| argv.iter().any(|a| a == f);
    if has("--server") {
        match server_settings(argv) {
            Ok(s) => match pixbots_net::server::spawn(s, (!has("--no-discovery")).then_some(pixbots_net::DISCOVERY_PORT), log) {
                Ok(h) => h.wait(),
                Err(e) => eprintln!("[server] could not start: {e}"),
            },
            Err(e) => eprintln!("[server] {e}"),
        }
        return true;
    }
    if has("--lobby-server") {
        let port = argv.iter().skip_while(|a| *a != "--port").nth(1).and_then(|p| p.parse().ok()).unwrap_or(pixbots_net::LOBBY_PORT);
        match pixbots_net::lobby::spawn(port, log) {
            Ok(h) => h.wait(),
            Err(e) => eprintln!("[lobby] could not start: {e}"),
        }
        return true;
    }
    if has("--lan-fingerprint") {
        println!("{:016x}", pixbots_net::client::fingerprint());
        return true;
    }
    if has("--lan-list") {
        for (a, i) in pixbots_net::discover::discover(Duration::from_millis(800)) {
            println!(
                "{a}  {}  {}/{} players  league {}  budget {}{}",
                i.name,
                i.players,
                i.max_players,
                i.league,
                i.budget,
                if i.playing { "  (playing)" } else { "" }
            );
        }
        if let Some(l) = argv.iter().skip_while(|a| *a != "--lobby").nth(1) {
            match pixbots_net::lobby::list(l) {
                Ok(v) => {
                    for s in v {
                        println!(
                            "{}  {}  {}/{} players  league {}  budget {}  (lobby {l})",
                            s.addr, s.info.name, s.info.players, s.info.max_players, s.info.league, s.info.budget
                        );
                    }
                }
                Err(e) => eprintln!("[lobby] {l}: {e}"),
            }
        }
        return true;
    }
    false
}

/// Where to connect: "lan" finds the first server on the LAN; an address without a port gets the game's.
pub fn resolve(target: &str) -> Result<String, String> {
    if target.eq_ignore_ascii_case("lan") {
        return pixbots_net::discover::discover(Duration::from_millis(800))
            .into_iter()
            .find(|(_, i)| !i.playing || i.players < i.max_players)
            .map(|(a, _)| a.to_string())
            .ok_or("no LAN game found".into());
    }
    Ok(if target.contains(':') { target.to_string() } else { format!("{target}:{}", pixbots_net::GAME_PORT) })
}

/// What the game should do after a poll.
#[derive(Debug)]
pub enum Happening {
    /// A line for the toasts.
    Say(String),
    /// The match begins: build the world (`pixbots_net::setup::world_with_settings`), this client's bot is `you`.
    Start { seed: u64, entrants: Vec<Entrant>, you: u8, settings: Settings },
    /// Co-op wave-10 milestone: vote `true` to stay, `false` to leave.
    VoteContinue(u32),
    /// The match is over.
    Over(String),
    /// The connection is gone.
    Closed(String),
}

pub struct Lan {
    client: Client,
    pub addr: String,
    pub settings: Option<Settings>,
    pub seats: Vec<Seat>,
    pub team: u8,
    pub vote_pending: Option<u32>,
    /// In a match: this client's bot.
    pub you: Option<u8>,
    pub names: Vec<String>,
    ticks: VecDeque<(u32, Vec<PlayerCommand>)>,
    pub last_tick: Option<u32>,
    /// The match's world. It lives here, apart from the game's own, so nothing else in the game can touch it: every side must run exactly
    /// the same world, and the game's single-player code changes its world all the time (pauses, the garage, debug grants).
    world: Option<pixbots_net::setup::MatchWorld>,
}

impl Lan {
    pub fn connect(target: &str, name: &str, build_json: &str, look: pixbots_net::msg::Look) -> Result<Lan, String> {
        let addr = resolve(target)?;
        let client = Client::connect_with_mods(&addr, name, build_json, look, active_plugins(), has_visual_mods()).map_err(|e| format!("{addr}: {e}"))?;
        Ok(Lan {
            client,
            addr,
            settings: None,
            seats: Vec::new(),
            team: 0,
            vote_pending: None,
            you: None,
            names: Vec::new(),
            ticks: VecDeque::new(),
            last_tick: None,
            world: None,
        })
    }

    pub fn set_team(&mut self, team: u8) {
        self.team = team % 2;
        self.client.set_team(self.team);
    }

    pub fn vote(&mut self, keep_going: bool) {
        self.vote_pending = None;
        self.client.vote(keep_going);
    }

    pub fn poll(&mut self) -> Vec<Happening> {
        let mut out = Vec::new();
        for e in self.client.poll() {
            match e {
                Event::Tick { tick, cmds } => self.ticks.push_back((tick, cmds)),
                Event::Control(c) => match c {
                    Control::Welcome { slot, settings } => {
                        let names = ["COMMON", "UNCOMMON", "RARE", "LEGENDARY", "MYTHIC"];
                        let map = if settings.map_type.is_empty() { "BARE" } else { settings.map_type.as_str() };
                        let extra = if settings.game_type == GameType::Teams { " PRESS T TO SWITCH TEAM." } else { "" };
                        out.push(Happening::Say(format!(
                            "LAN: SEAT {} AT \"{}\" ({}, MAP {}, LEAGUE {}, BUDGET {}). READY AT {}.{}",
                            slot + 1,
                            settings.name.to_uppercase(),
                            settings.game_type.label().to_uppercase(),
                            map.to_uppercase(),
                            names[settings.league.min(4) as usize],
                            settings.budget_in_force(),
                            settings.min_players,
                            extra
                        )));
                        self.team = slot % 2;
                        self.settings = Some(settings);
                        self.client.ready(true);
                    }
                    Control::Reject { reason } => out.push(Happening::Closed(format!("TURNED AWAY: {}", reason.to_uppercase()))),
                    Control::Seats { seats } => self.seats = seats,
                    Control::Start { seed, entrants, you, settings } => {
                        if !settings.custom.is_empty() {
                            if let Err(e) = pixbots_build::custommode::parse(&settings.custom) {
                                out.push(Happening::Closed(format!("THE HOST'S MODE IS NOT ONE THIS GAME WILL PLAY: {}", e.to_uppercase())));
                                continue;
                            }
                        }
                        self.you = Some(you);
                        self.vote_pending = None;
                        self.names = entrants.iter().map(|e| e.name.clone()).collect();
                        self.ticks.clear();
                        self.last_tick = None;
                        self.world = Some(pixbots_net::setup::MatchWorld::new(seed, &entrants, &settings));
                        out.push(Happening::Start { seed, entrants, you, settings });
                    }
                    Control::VoteContinue { wave } => {
                        self.vote_pending = Some(wave);
                        out.push(Happening::VoteContinue(wave));
                    }
                    Control::Desync { tick, slot } => out.push(Happening::Say(format!(
                        "LAN: {}'S GAME WENT ITS OWN WAY AT TICK {tick}",
                        self.names.get(slot as usize).cloned().unwrap_or_default().to_uppercase()
                    ))),
                    Control::Over { name, .. } => {
                        self.vote_pending = None;
                        // `you` stays: the last frame of the match stays up (no ticks come) until the next one starts
                        self.client.ready(true); // straight into the next match
                        out.push(Happening::Over(name));
                    }
                    Control::Note { text } => out.push(Happening::Say(format!("LAN: {}", text.to_uppercase()))),
                    _ => {}
                },
                Event::Closed(r) => out.push(Happening::Closed(r.to_uppercase())),
            }
        }
        out
    }

    /// A game mode's status line, "" in a plain match.
    pub fn banner(&self) -> String {
        self.world.as_ref().map_or_else(String::new, |w| w.banner(self.you.unwrap_or(0) as usize).to_uppercase())
    }

    pub fn playing(&self) -> bool {
        self.you.is_some()
    }

    pub fn waiting_ticks(&self) -> usize {
        self.ticks.len()
    }

    /// Run the next tick that has arrived on the match's world, then send `cmd` (this client's command, one a tick run) and the hash when
    /// it is due. The snapshot to draw (remapped: see [`view`]) comes back; None when no tick is waiting.
    pub fn run_tick(&mut self, cmd: PlayerCommand, kinds: &mut Vec<u16>, roster: &mut Vec<pixbots_build::Build>) -> Option<pixbots_sim::Snapshot> {
        let you = self.you?;
        let (tick, cmds) = self.ticks.pop_front()?;
        self.last_tick = Some(tick);
        let w = self.world.as_mut()?;
        w.tick(&cmds);
        // the CPU bots a mode brings need models too: their builds join the roster as they appear
        if let pixbots_net::setup::MatchWorld::Mode(m) = w {
            while kinds.len() < m.builds.len() {
                roster.push(m.builds[kinds.len()].clone());
                kinds.push(roster.len() as u16);
            }
        }
        let mut snap = w.world().snapshot();
        let hash = ((tick + 1) % pixbots_net::msg::HASH_EVERY == 0).then(|| w.world().state_hash());
        self.client.command(tick + 1, PlayerCommand { player: you, ..cmd });
        if let Some(h) = hash {
            self.client.hash(tick, h);
        }
        view(&mut snap, you as usize, kinds);
        Some(snap)
    }
}

/// The snapshot as this client draws it: its own bot first (the renderer's and the HUD's "player"), the others after, each given `kinds[i]`
/// (the view's model; 0 is the player's own build). Indices that name bots are swapped to match. Only what is drawn changes.
pub fn view(snap: &mut pixbots_sim::Snapshot, you: usize, kinds: &[u16]) {
    let n = snap.mechs.len();
    if you >= n {
        return;
    }
    let swap = |i: u8| -> u8 {
        let i = i as usize;
        (if i == you {
            0
        } else if i == 0 {
            you
        } else {
            i
        }) as u8
    };
    // a match is a fight: the fight's HUD (integrity, the others left standing), not the single-player garage banner
    snap.game.phase = pixbots_sim::Phase::Fighting;
    snap.game.wave = 0;
    snap.game.enemies_left = snap.mechs.iter().enumerate().filter(|(i, m)| *i != you && !m.dead).count() as u32;
    snap.mechs.swap(0, you);
    for (i, m) in snap.mechs.iter_mut().enumerate() {
        let world_index = if i == 0 {
            you
        } else if i == you {
            0
        } else {
            i
        };
        m.kind = if i == 0 { 0 } else { kinds.get(world_index).copied().unwrap_or(0) };
    }
    if you != 0 {
        for s in snap.shots.iter_mut() {
            s.owner = swap(s.owner);
        }
        for f in snap.fired.iter_mut() {
            f.owner = swap(f.owner);
        }
        for h in snap.hits.iter_mut() {
            h.mech = swap(h.mech);
        }
        for d in snap.detached.iter_mut() {
            d.mech = swap(d.mech);
        }
        for d in snap.dealt.iter_mut() {
            d.0 = swap(d.0);
        }
        snap.taken.clear(); // the sim reports what bot 0 took
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_settings_read_from_the_command_line() {
        let a: Vec<String> = "--server --league rare --budget 400 --tile-cap uncommon --name Back_room --max-players 4 --lobby 10.0.0.2:47800"
            .split(' ')
            .map(String::from)
            .collect();
        let s = server_settings(&a).unwrap();
        assert_eq!(
            (s.league, s.budget, s.tile_cap, s.name.as_str(), s.max_players, s.lobby.as_deref()),
            (2, 400, Some(1), "Back_room", 4, Some("10.0.0.2:47800"))
        );
        assert!(server_settings(&["--league".into(), "shiny".into()]).is_err());
        assert_eq!(resolve("10.0.0.7").unwrap(), "10.0.0.7:47810");
    }

    #[test]
    fn each_client_draws_its_own_bot_first() {
        let e: Vec<Entrant> = (0..3u8)
            .map(|i| Entrant {
                slot: i,
                name: format!("p{i}"),
                build: pixbots_build::save::to_json(&pixbots_net::setup::starter()),
                look: Default::default(),
                team: i % 2,
            })
            .collect();
        let w = pixbots_net::setup::world(5, &e);
        let mut s = w.snapshot();
        let p2 = s.mechs[2].pos;
        s.hits.push(pixbots_sim::world::BodyHit { mech: 2, pos: [0.0; 3], destroyed: None });
        view(&mut s, 2, &[11, 12, 13]);
        assert_eq!(s.mechs[0].pos, p2, "you are first");
        assert_eq!((s.mechs[0].kind, s.mechs[1].kind, s.mechs[2].kind), (0, 12, 11), "the others keep their own looks");
        assert_eq!(s.hits[0].mech, 0, "a hit on you is a hit on the player");
    }
}
