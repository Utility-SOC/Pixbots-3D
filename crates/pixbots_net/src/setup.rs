//! The world a LAN match is played in. The server and every client build it from the same seed and entrants, so it must depend on
//! nothing else (no settings file, no paint, no chassis shape picked on one machine only): each bot is its build on the standard chassis.
//! Every player is on a side of their own (a free-for-all), standing round the table facing the middle.

use crate::msg::Entrant;
use pixbots_build::Build;
use pixbots_sim::command::PlayerCommand;
use pixbots_sim::World;

/// The world for these entrants (in slot order: bot `i` is `entrants[i]`). Entrants whose build does not read get the starter.
pub fn world(seed: u64, entrants: &[Entrant]) -> World {
    let builds: Vec<Build> = entrants.iter().map(|e| pixbots_build::load::parse_build(&e.build).unwrap_or_else(|_| starter())).collect();
    world_of(seed, &builds)
}

pub fn world_of(seed: u64, builds: &[Build]) -> World {
    let n = builds.len().max(1);
    let mut w = World::new(seed, n);
    w.set_homing_lead(true);
    let half = w.snapshot().extents;
    let r = 0.6 * half[0].min(half[1]);
    let chassis = pixbots_build::Chassis::standard();
    for (i, b) in builds.iter().enumerate() {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        let pos = [r * a.sin(), 0.0, r * a.cos()];
        // face the middle: forward is (sin yaw, -cos yaw)
        let yaw = (-pos[0]).atan2(pos[2]);
        w.place_bot(i, pos, yaw, i as u8);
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
            .map(|p| PlayerCommand { player: p, seq: t + 1, throttle: 100, leg_turn: if p == 0 { 30 } else { -30 }, torso_turn: 5, buttons: if t % 20 < 10 { pixbots_sim::command::BTN_FIRE_1 } else { 0 }, ..Default::default() })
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
        let e: Vec<Entrant> = (0..3u8).map(|i| Entrant { slot: i, name: format!("p{i}"), build: pixbots_build::save::to_json(&starter()), look: Default::default() }).collect();
        let (mut a, mut b) = (world(9, &e), world(9, &e));
        for t in 0..300u32 {
            let cmds: Vec<PlayerCommand> = (0..3u8).map(|p| PlayerCommand { player: p, seq: t, throttle: 80, torso_turn: (p as i16 - 1) * 7, buttons: pixbots_sim::command::BTN_FIRE_1, ..Default::default() }).collect();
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
        assert!((p[0].pos[0] - p[1].pos[0]).hypot(p[0].pos[2] - p[1].pos[2]) > 50.0);
    }
}
