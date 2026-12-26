//! The world a LAN match is played in. The server and every client build it from the same seed and entrants, so it must depend on
//! nothing else (no settings file, no paint, no chassis shape picked on one machine only): each bot is its build on the standard chassis.
//! Every player is on a side of their own (a free-for-all), standing round the table facing the middle.

use crate::msg::{Entrant, GameType, Settings};
use pixbots_build::Build;
use pixbots_dmath::Det as _;
use pixbots_sim::command::PlayerCommand;
use pixbots_sim::World;

pub fn parse_family(name: &str) -> Option<pixbots_sim::recipes::Family> {
    let key = name.trim().to_ascii_lowercase();
    if key.is_empty() || key == "bare" || key == "default" || key == "none" {
        return None;
    }
    pixbots_sim::recipes::Family::parse(&key)
}

fn load_custom_terrain(map_type: &str, extents: [f32; 2]) -> Option<Vec<pixbots_sim::terrain::Piece>> {
    let raw = map_type.trim();
    let name = raw.strip_prefix("file:").or_else(|| raw.strip_prefix("FILE:"))?;
    let name = name.trim().trim_end_matches(".json");
    if name.is_empty() {
        return None;
    }
    let rel = if name.contains('/') { format!("{name}.json") } else { format!("config/terrain/{name}.json") };
    let text = pixbots_build::modfs::read_to_string(&rel).or_else(|_| std::fs::read_to_string(&rel)).ok()?;
    let tf = pixbots_build::terrainfile::TerrainFile::parse(&text, extents).ok()?;
    Some(tf.build())
}

/// The world for these entrants (in slot order: bot `i` is `entrants[i]`). Entrants whose build does not read get the starter.
pub fn world(seed: u64, entrants: &[Entrant]) -> World {
    world_with_settings(seed, entrants, &Settings::default())
}

/// The world for these entrants under the given game type and map type.
pub fn world_with(seed: u64, entrants: &[Entrant], game_type: GameType, map_type: &str) -> World {
    let s = Settings { game_type, map_type: map_type.to_string(), ..Settings::default() };
    world_with_settings(seed, entrants, &s)
}

/// The world for these entrants under full server [`Settings`].
pub fn world_with_settings(seed: u64, entrants: &[Entrant], settings: &Settings) -> World {
    let builds: Vec<Build> = entrants.iter().map(|e| pixbots_build::load::parse_build(&e.build).unwrap_or_else(|_| starter())).collect();
    let teams: Vec<u8> = entrants
        .iter()
        .enumerate()
        .map(|(i, e)| match settings.game_type {
            GameType::Ffa | GameType::Carrier => i as u8,
            GameType::Teams => e.team,
            GameType::Coop => 0,
        })
        .collect();
    world_of_settings(seed, &builds, &teams, settings)
}

pub fn world_of(seed: u64, builds: &[Build]) -> World {
    world_of_with(seed, builds, GameType::Ffa, "")
}

pub fn world_of_with(seed: u64, builds: &[Build], game_type: GameType, map_type: &str) -> World {
    let s = Settings { game_type, map_type: map_type.to_string(), ..Settings::default() };
    let teams: Vec<u8> = (0..builds.len())
        .map(|i| match game_type {
            GameType::Ffa | GameType::Carrier => i as u8,
            GameType::Teams => (i % 2) as u8,
            GameType::Coop => 0,
        })
        .collect();
    world_of_settings(seed, builds, &teams, &s)
}

pub fn world_of_settings(seed: u64, builds: &[Build], teams: &[u8], settings: &Settings) -> World {
    let n = builds.len().max(1);
    let mut w = World::new(seed, n);
    w.set_homing_lead(true);
    w.set_friendly_fire(settings.friendly_fire);
    let half = w.snapshot().extents;
    if let Some(pieces) = load_custom_terrain(&settings.map_type, half) {
        w.set_terrain(pieces);
    } else if let Some(fam) = parse_family(&settings.map_type) {
        let layout = if fam == pixbots_sim::recipes::Family::Arena {
            w.set_table_override(Some(fam));
            pixbots_sim::map::MapLayout::grid(2, 2)
        } else {
            pixbots_sim::map::MapLayout::single()
        };
        w.set_terrain(pixbots_sim::recipes::build(fam, &layout, seed, 0));
    }
    let half = w.snapshot().extents;
    let r = 0.6 * half[0].min(half[1]);
    let chassis = pixbots_build::Chassis::standard();
    for (i, b) in builds.iter().enumerate() {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        let pos = [r * a.dsin(), 0.0, r * a.dcos()];
        // face the middle: forward is (sin yaw, -cos yaw)
        let yaw = (-pos[0]).datan2(pos[2]);
        let team = teams.get(i).copied().unwrap_or(i as u8);
        w.place_bot(i, pos, yaw, team);
        let flow = pixbots_build::simulate_build(b);
        let mass = pixbots_build::bot_mass(b, &chassis) as f32;
        let torso = b.part(pixbots_build::BodySlot::Torso);
        let cap = pixbots3d_core::torso_capacity(torso.map(|t| t.hexes.len()).unwrap_or(1), torso.map(|t| t.rarity).unwrap_or(0));
        let m = pixbots3d_core::mobility(mass, cap);
        w.set_mobility(i, pixbots_sim::Mobility { speed: m.speed, accel: m.accel, turn: m.turn });
        let mz = pixbots_build::muzzles(b, &chassis);
        if !mz.is_empty() {
            w.set_muzzles(i, mz);
        }
        w.set_body(i, &pixbots_build::body_spec(b, &chassis));
        w.set_resists(i, pixbots_build::guards::resists(b, &flow));
        w.set_jumpjets(i, Some(pixbots_build::jumpjet::spec(b, &flow)));
        w.set_mounts(i, pixbots_build::shots::mount_specs(b, &chassis, &flow));
    }
    if settings.game_type == GameType::Carrier {
        w.set_vehicles_enabled(true);
        for i in 0..n {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            let pos = [r * a.dsin(), r * a.dcos()];
            let yaw = (-pos[0]).datan2(pos[1]);
            let team = teams.get(i).copied().unwrap_or(i as u8);
            w.spawn_vehicle(pixbots_sim::vehicle::VehicleKind::Carrier, team, pos, yaw);
            for d in [-24.0f32, 24.0] {
                w.spawn_vehicle(pixbots_sim::vehicle::VehicleKind::Helicopter, team, [pos[0] + d, pos[1]], yaw);
            }
        }
    }
    if settings.game_type == GameType::Coop {
        let st = starter();
        let flow = pixbots_build::simulate_build(&st);
        let mass = pixbots_build::bot_mass(&st, &chassis) as f32;
        let torso = st.part(pixbots_build::BodySlot::Torso);
        let cap = pixbots3d_core::torso_capacity(torso.map(|t| t.hexes.len()).unwrap_or(1), torso.map(|t| t.rarity).unwrap_or(0));
        let m = pixbots3d_core::mobility(mass, cap);
        let tpl = pixbots_sim::game::EnemyTemplate {
            spec: pixbots_build::body_spec(&st, &chassis),
            muzzles: pixbots_build::muzzles(&st, &chassis),
            mobility: pixbots_sim::Mobility { speed: m.speed, accel: m.accel, turn: m.turn },
            ai: pixbots_sim::AiParams::default(),
            kit: Vec::new(),
            mounts: pixbots_build::shots::mount_specs(&st, &chassis, &flow),
            boss: settings.boss_run,
            cloak: false,
            scale: if settings.boss_run { 2.0 } else { 1.0 },
            shield: 0.0,
            heal: None,
            jam: None,
            smoke: false,
        };
        w.set_templates(vec![tpl]);
        w.set_fixed_enemies(Some(if settings.boss_run { n.max(1) } else { n.max(1) * 2 }));
        w.set_continuous(true);
        w.set_wave_curve(true);
        w.set_cat_enabled(settings.major_tom);
        if settings.boss_run {
            w.set_vehicles_enabled(true);
        }
        w.start_match();
    } else if settings.cpu_bots > 0 {
        let st = starter();
        let flow = pixbots_build::simulate_build(&st);
        let mass = pixbots_build::bot_mass(&st, &chassis) as f32;
        let torso = st.part(pixbots_build::BodySlot::Torso);
        let cap = pixbots3d_core::torso_capacity(torso.map(|t| t.hexes.len()).unwrap_or(1), torso.map(|t| t.rarity).unwrap_or(0));
        let m = pixbots3d_core::mobility(mass, cap);
        let mob = pixbots_sim::Mobility { speed: m.speed, accel: m.accel, turn: m.turn };
        let spec = pixbots_build::body_spec(&st, &chassis);
        let muzzles = pixbots_build::muzzles(&st, &chassis);
        let resists = pixbots_build::guards::resists(&st, &flow);
        let jj = pixbots_build::jumpjet::spec(&st, &flow);
        let mounts = pixbots_build::shots::mount_specs(&st, &chassis, &flow);
        let total = n + settings.cpu_bots as usize;
        for k in 0..settings.cpu_bots as usize {
            let slot = n + k;
            let a = slot as f32 / total as f32 * std::f32::consts::TAU;
            let pos = [r * a.dsin(), 0.0, r * a.dcos()];
            let yaw = (-pos[0]).datan2(pos[2]);
            let team = match settings.game_type {
                GameType::Teams => (slot % 2) as u8,
                _ => slot as u8,
            };
            let idx = w.add_bot(team, pos, yaw, &spec, muzzles.clone(), mob, Some(pixbots_sim::AiParams::default()), 0);
            w.set_resists(idx, resists);
            w.set_jumpjets(idx, Some(jj));
            w.set_mounts(idx, mounts.clone());
        }
    }
    w
}

pub fn starter() -> Build {
    pixbots_build::load::parse_build(include_str!("../../../config/builds/starter.json")).expect("the starter reads")
}

/// The sim's fingerprint: the hash of a short scripted match between two starters. Two games whose sims differ in any way that matters
/// (another version, another table of numbers) give different fingerprints, and the server seats only its own.
pub fn fingerprint() -> u64 {
    let mut w = world_of(42, &[starter(), starter()]);
    for t in 0..240u32 {
        let cmds: Vec<PlayerCommand> = (0..2u8)
            .map(|p| PlayerCommand {
                player: p,
                seq: t + 1,
                throttle: 100,
                leg_turn: if p == 0 { 30 } else { -30 },
                torso_turn: 5,
                buttons: if t % 20 < 10 { pixbots_sim::command::BTN_FIRE_1 } else { 0 },
                ..Default::default()
            })
            .collect();
        w.tick(&cmds);
    }
    w.state_hash()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_seats_make_the_same_world_and_it_stays_the_same() {
        let e: Vec<Entrant> = (0..3u8)
            .map(|i| Entrant { slot: i, name: format!("p{i}"), build: pixbots_build::save::to_json(&starter()), look: Default::default(), team: i % 2 })
            .collect();
        let (mut a, mut b) = (world(9, &e), world(9, &e));
        for t in 0..300u32 {
            let cmds: Vec<PlayerCommand> = (0..3u8)
                .map(|p| PlayerCommand {
                    player: p,
                    seq: t,
                    throttle: 80,
                    torso_turn: (p as i16 - 1) * 7,
                    buttons: pixbots_sim::command::BTN_FIRE_1,
                    ..Default::default()
                })
                .collect();
            a.tick(&cmds);
            b.tick(&cmds);
        }
        assert_eq!(a.state_hash(), b.state_hash());
        assert_eq!(fingerprint(), fingerprint());
        // every player on their own side, apart, facing in
        let m = a.mechs();
        assert_eq!((m[0].team, m[1].team, m[2].team), (0, 1, 2));
        let w = world(9, &e);
        let p = w.mechs();
        assert!((p[0].pos[0] - p[1].pos[0]).dhypot(p[0].pos[2] - p[1].pos[2]) > 50.0);
    }

    #[test]
    fn a_hosts_mode_rules_are_played_by_everyone_and_bad_ones_are_dropped_whole() {
        let e = [Entrant { slot: 0, name: "a".into(), build: pixbots_build::save::to_json(&starter()), look: Default::default(), team: 0 }];
        let gold = |rules: &[(&str, i64)]| {
            let s = Settings { mode: "arena_brawl".into(), rules: rules.iter().map(|(k, v)| (k.to_string(), *v)).collect(), ..Default::default() };
            match MatchWorld::new(5, &e, &s) {
                MatchWorld::Mode(m) => m.heroes[0].gold,
                MatchWorld::Plain(_) => panic!("a mode"),
            }
        };
        assert_eq!(gold(&[]), 150);
        assert_eq!(gold(&[("start_gold", 999)]), 999);
        assert_eq!(gold(&[("start_gold", 999), ("score_limit", -4)]), 150);
        assert_eq!(gold(&[("run_this", 1)]), 150);
    }
}

/// The match's world: a plain one, or a game mode's (which drives CPU seats and its own rules on top of one). Server and clients build
/// the same from the same seed, entrants and settings.
pub enum MatchWorld {
    Plain(Box<World>),
    Mode(Box<pixbots_modes::runner::ModeRunner>),
}

impl MatchWorld {
    pub fn new(seed: u64, entrants: &[Entrant], settings: &Settings) -> Self {
        if settings.mode.is_empty() {
            return MatchWorld::Plain(Box::new(world_with_settings(seed, entrants, settings)));
        }
        // the host's rules and custom mode go through the same guard as a file: anything out of bounds and the built-in ones are played.
        // A custom mode is read from what the host sent, never from this machine's disk.
        let custom = settings.custom.as_str();
        let found = if custom.is_empty() && settings.mode.starts_with(pixbots_build::custommode::PREFIX) {
            Err("the host sent no mode file".to_string())
        } else {
            pixbots_modes::plugin_for(&settings.mode, custom, &settings.rules)
                .or_else(|_| pixbots_modes::plugin_for(&settings.mode, custom, &Default::default()))
        };
        let Ok((plugin, rules)) = found else {
            return MatchWorld::Plain(Box::new(world_with_settings(seed, entrants, settings)));
        };
        let humans = entrants.iter().map(|e| (e.name.clone(), pixbots_build::load::parse_build(&e.build).unwrap_or_else(|_| starter()))).collect();
        let seats = pixbots_modes::cpu_bots::seats_for(plugin.as_ref(), humans, pixbots_modes::BotSkill::Normal);
        MatchWorld::Mode(Box::new(pixbots_modes::runner::ModeRunner::with_rules(plugin, seats, seed, rules)))
    }

    pub fn tick(&mut self, cmds: &[pixbots_sim::command::PlayerCommand]) {
        match self {
            MatchWorld::Plain(w) => w.tick(cmds),
            MatchWorld::Mode(m) => m.step(cmds),
        }
    }

    pub fn world(&self) -> &World {
        match self {
            MatchWorld::Plain(w) => w,
            MatchWorld::Mode(m) => &m.world,
        }
    }

    pub fn set_wave_hold(&mut self, hold: bool) {
        match self {
            MatchWorld::Plain(w) => w.set_wave_hold(hold),
            MatchWorld::Mode(m) => m.world.set_wave_hold(hold),
        }
    }

    /// A mode's status lines for seat `you` ("" for a plain match): the mode's own, then that seat's shop.
    pub fn banner(&self, you: usize) -> String {
        match self {
            MatchWorld::Plain(_) => String::new(),
            MatchWorld::Mode(m) => m.status(you),
        }
    }
}

#[cfg(test)]
mod cpu_tests {
    use super::*;

    #[test]
    fn plain_mode_cpu_bots_are_deterministic_and_placed_with_teams() {
        let e = [Entrant { slot: 0, name: "host".into(), build: pixbots_build::save::to_json(&starter()), look: Default::default(), team: 0 }];
        let s = Settings { game_type: GameType::Teams, cpu_bots: 3, ..Default::default() };
        let (mut a, mut b) = (world_with_settings(77, &e, &s), world_with_settings(77, &e, &s));
        assert_eq!(a.mechs().len(), 4);
        for t in 0..120u32 {
            a.tick(&[PlayerCommand { player: 0, seq: t + 1, throttle: 50, ..Default::default() }]);
            b.tick(&[PlayerCommand { player: 0, seq: t + 1, throttle: 50, ..Default::default() }]);
        }
        assert_eq!(a.state_hash(), b.state_hash());
    }
}
