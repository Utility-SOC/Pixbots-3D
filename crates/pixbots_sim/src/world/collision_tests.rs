use super::*;

fn drive(w: &mut World, secs: u32, c: PlayerCommand) {
    for s in 1..=60 * secs {
        w.tick(&[PlayerCommand { seq: s, ..c }]);
    }
}

#[test]
fn a_bot_cannot_drive_through_a_pillar_and_slides_along_it() {
    // the pillar at (0, -80) is 10 m wide; a bot's radius is 5 m, so a bot driving straight at it stops 10 m short of its centre
    let mut w = World::new(1, 1);
    drive(&mut w, 8, PlayerCommand { player: 0, throttle: 127, ..Default::default() });
    let z = w.mechs()[0].pos[2];
    assert!((-70.0 - 1e-3..-60.0).contains(&z), "stopped at the pillar's face: {z}");
    // approaching at an angle slides along the face and carries on past it
    let mut w = World::new(1, 1);
    w.mechs[0].pos = [-3.0, 0.0, 0.0];
    drive(&mut w, 20, PlayerCommand { player: 0, throttle: 127, strafe: 60, ..Default::default() });
    assert!(w.mechs()[0].pos[0] > 10.0, "slid off the side: {:?}", w.mechs()[0].pos);
}

/// A pillar whose footprint (grown by a bot's radius) reaches past the table edge, and a bot put down inside it at the edge, as a throw can: pushed out
/// of the pillar it would be off the table, and put back on the table it would be inside the pillar again.
fn pocket_world() -> World {
    let mut w = World::new(1, 1);
    w.set_terrain(vec![crate::terrain::Piece::blocker(0, [0.0, TABLE_HALF_Z - 14.0], [40.0, 20.0, 12.0])]);
    w.mechs[0].pos = [0.0, 0.0, TABLE_HALF_Z - 0.5];
    w.mechs[0].vel = [0.0, 0.0];
    w
}

#[test]
fn a_bot_put_down_in_a_pocket_between_a_pillar_and_the_table_edge_is_never_left_pinned() {
    let mut w = pocket_world();
    for s in 1..=120 {
        w.tick(&[PlayerCommand { player: 0, seq: s, throttle: 127, ..Default::default() }]);
    }
    let m = w.mechs()[0];
    assert!(!World::inside_pillar(&w.table.solid, &m), "not stuck in the pillar: {:?}", m.pos);
    assert!(w.table.layout.contains(m.pos[0], m.pos[2]), "and still on the table: {:?}", m.pos);
    // and it is not held in place: it can be driven away
    let at = m.pos;
    for s in 121..=300 {
        w.tick(&[PlayerCommand { player: 0, seq: s, throttle: 127, strafe: 127, ..Default::default() }]);
    }
    let m = w.mechs()[0];
    assert!((m.pos[0] - at[0]).dhypot(m.pos[2] - at[2]) > 20.0, "free to go: {:?} -> {:?}", at, m.pos);
}

#[test]
fn a_player_held_in_place_while_trying_to_move_is_lifted_out_after_three_seconds_and_only_then() {
    // something pins the bot (here: the test pins it every tick, as a bug would)
    let mut w = World::new(1, 1);
    w.set_unstick_enabled(true);
    let pin = w.mechs[0].pos;
    let mut rescued = None;
    for s in 1..=60 * 6 {
        w.mechs[0].pos = pin;
        w.tick(&[PlayerCommand { player: 0, seq: s, throttle: 127, ..Default::default() }]);
        if let Some(r) = w.take_rescue() {
            rescued = Some((s, r));
            break;
        }
    }
    let (at, r) = rescued.expect("it was lifted out");
    assert!((60 * 3 - 2..=60 * 3 + 2).contains(&at), "after three seconds, not before: tick {at}");
    assert!((r.to[0] - r.from[0]).dhypot(r.to[2] - r.from[2]) >= 20.0, "to somewhere else: {:?}", r);
    assert!(w.table.layout.contains(w.mechs()[0].pos[0], w.mechs()[0].pos[2]) && !World::inside_pillar(&w.table.solid, &w.mechs()[0]));
}

#[test]
fn the_safety_net_stays_quiet_for_a_bot_that_is_moving_idle_or_has_it_switched_off() {
    // driving normally across the table: never rescued
    let mut w = World::new(1, 1);
    w.set_unstick_enabled(true);
    w.mechs[0].pos = [0.0, 0.0, 200.0];
    for s in 1..=60 * 6 {
        w.tick(&[PlayerCommand { player: 0, seq: s, strafe: 127, ..Default::default() }]);
        assert!(w.take_rescue().is_none());
    }
    // standing still with no input is not "stuck"
    let mut idle = World::new(1, 1);
    idle.set_unstick_enabled(true);
    for s in 1..=60 * 6 {
        idle.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
        assert!(idle.take_rescue().is_none());
    }
    // and with the net off (the default) a pinned bot is left alone and the hash has nothing extra in it
    let mut off = World::new(1, 1);
    let pin = off.mechs[0].pos;
    for s in 1..=60 * 6 {
        off.mechs[0].pos = pin;
        off.tick(&[PlayerCommand { player: 0, seq: s, throttle: 127, ..Default::default() }]);
        assert!(off.take_rescue().is_none());
    }
    let mut twin = World::new(1, 1);
    for s in 1..=60 * 6 {
        twin.mechs[0].pos = pin;
        twin.tick(&[PlayerCommand { player: 0, seq: s, throttle: 127, ..Default::default() }]);
    }
    assert_eq!(off.state_hash(), twin.state_hash());
}

#[test]
fn a_bot_over_a_pillar_is_not_blocked() {
    let mut w = World::new(1, 1);
    w.mechs[0].pos = [0.0, 80.0, -70.0]; // above the 46 m tallest pillar
    w.mechs[0].vel = [0.0, -10.0];
    w.tick(&[PlayerCommand { player: 0, seq: 1, ..Default::default() }]);
    assert!(w.mechs()[0].pos[2] < -65.0, "not pushed out while above the top: {:?}", w.mechs()[0].pos);
}

#[test]
fn bots_do_not_overlap() {
    let mut w = World::new(1, 1);
    w.mechs[0].pos = [50.0, 0.0, 0.0]; // between pillar columns
    let e = w.add_bot(
        1,
        [50.0, 0.0, -40.0],
        0.0,
        &BodySpec { cubes: vec![crate::body::CubeSpec { cell: [0, 0, 0], group: GROUP_TORSO, hp: 100.0, core: true, head: false }], rig: None, arms: None },
        vec![],
        Mobility::default(),
        None,
        1,
    );
    w.mechs[e].leg_yaw = std::f32::consts::PI; // faces +z: toward the player
    for s in 1..=60 * 6 {
        // the player drives at the enemy; the enemy drives at the player
        w.tick(&[
            PlayerCommand { player: 0, seq: s, throttle: 127, ..Default::default() },
            PlayerCommand { player: e as u8, seq: s, throttle: 127, ..Default::default() },
        ]);
    }
    let d = (w.mechs()[0].pos[0] - w.mechs()[e].pos[0]).dhypot(w.mechs()[0].pos[2] - w.mechs()[e].pos[2]);
    assert!(d >= 2.0 * MECH_RADIUS - 0.05, "kept apart: {d}");
}

#[test]
fn capture_rings_come_with_wave_two_grant_buffs_that_act_and_leave_the_default_hash_alone() {
    use crate::zones::{ActiveBuff, BuffKind};
    let mut off = World::new(1, 7);
    let mut on = World::new(1, 7);
    on.set_zones_enabled(true);
    for _ in 0..30 {
        off.tick(&[]);
        on.tick(&[]);
    }
    assert_eq!(off.state_hash(), on.state_hash(), "enabled but empty: the hash is the same");
    // wave 1 has no ring, wave 2 has one
    let confirm = [PlayerCommand { player: 0, seq: 1, buttons: BTN_CONFIRM, ..Default::default() }];
    on.tick(&confirm);
    assert!(on.zones().zones.is_empty());
    on.director.phase = Phase::Cleared;
    on.tick(&[]);
    on.tick(&confirm);
    assert_eq!(on.director.wave, 2);
    assert_eq!(on.zones().zones.len(), 1, "one ring at wave 2");
    assert!(on.snapshot().zones.len() == 1);
    assert_ne!(off.state_hash(), on.state_hash());
    // the buffs act
    on.zone_state.zones.clear();
    on.zone_state.buffs = vec![ActiveBuff { kind: BuffKind::Armor, left: 30.0 }, ActiveBuff { kind: BuffKind::Weapons, left: 30.0 }];
    assert!((on.armor_for(0) - 0.9).abs() < 1e-6 && on.armor_for(1) == 1.0);
    assert!(on.rule_mult(0) > on.rule_mult(1) * 1.1);
    // a ring does not outlive its wave; a buff does, until it runs out
    on.director.phase = Phase::Cleared;
    on.zone_state.zones.push(crate::zones::Zone {
        centre: [0.0, 0.0],
        radius: 10.0,
        buff: BuffKind::Speed,
        progress: 0.0,
        owner: crate::zones::ZoneOwner::Neutral,
        enemy_progress: 0.0,
    });
    on.tick(&[]);
    assert!(on.zones().zones.is_empty() && !on.zones().buffs.is_empty());
    // enemy-held ring gives enemies within 60 m armor (0.9) and regen (1%/s)
    on.director.phase = Phase::Fighting;
    let spec =
        BodySpec { cubes: vec![crate::body::CubeSpec { cell: [0, 0, 0], group: GROUP_TORSO, hp: 100.0, core: true, head: false }], rig: None, arms: None };
    let e = on.add_bot(1, [200.0, 0.0, 0.0], 0.0, &spec, vec![], Mobility::default(), Some(AiParams::default()), 1);
    on.zone_state.zones.push(crate::zones::Zone {
        centre: [200.0, 0.0],
        radius: 32.0,
        buff: BuffKind::Armor,
        progress: 0.0,
        owner: crate::zones::ZoneOwner::Enemy,
        enemy_progress: 1.0,
    });
    assert!((on.armor_for(e) - 0.9).abs() < 1e-6);
    on.bodies[e].as_mut().unwrap().damage(0, 50.0);
    let hp_before = on.bodies[e].as_ref().unwrap().integrity();
    on.tick(&[]);
    assert!(on.bodies[e].as_ref().unwrap().integrity() > hp_before, "enemy heals near enemy-held ring");
}

#[test]
fn an_enemy_still_reaches_you_with_a_pillar_in_the_way() {
    // the enemy walks straight at a standing player with a pillar dead between them (x = 0, pillar at z = -80)
    let mut w = World::new(1, 1);
    let spec =
        BodySpec { cubes: vec![crate::body::CubeSpec { cell: [0, 0, 0], group: GROUP_TORSO, hp: 100.0, core: true, head: false }], rig: None, arms: None };
    let e = w.add_bot(1, [0.0, 0.0, -230.0], 0.0, &spec, vec![], Mobility::default(), Some(AiParams { burst_on: 0, ..Default::default() }), 1);
    w.mechs[e].leg_yaw = std::f32::consts::PI;
    w.mechs[e].aim_yaw = std::f32::consts::PI;
    w.mechs[e].torso_yaw = std::f32::consts::PI;
    for s in 1..=60 * 40 {
        w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
    }
    let d = (w.mechs()[0].pos[0] - w.mechs()[e].pos[0]).dhypot(w.mechs()[0].pos[2] - w.mechs()[e].pos[2]);
    assert!(d < 170.0, "the enemy got round the pillar and closed to its range: {d}");
}

#[test]
fn a_world_with_the_games_systems_on_runs_and_replays_exactly() {
    let run = || {
        let mut w = World::new(7, 1);
        w.enable_game_systems(GameSystems::default());
        w.set_start_wave(3);
        for t in 0..2000u32 {
            let b = if t % 600 == 0 { BTN_CONFIRM } else { 0 };
            w.tick(&[PlayerCommand { player: 0, seq: t + 1, buttons: b, throttle: 90, ..Default::default() }]);
        }
        w.state_hash()
    };
    assert_eq!(run(), run(), "stable across two runs");
    let mut plain = World::new(7, 1);
    for t in 0..2000u32 {
        plain.tick(&[PlayerCommand { player: 0, seq: t + 1, throttle: 90, ..Default::default() }]);
    }
    assert_ne!(plain.state_hash(), run(), "the game's systems are on");
}

#[test]
fn on_every_table_enemies_from_all_sides_get_round_what_stands_and_reach_you() {
    use crate::recipes::{build, Family};
    let spec = BodySpec { cubes: vec![crate::body::CubeSpec { cell: [0, 0, 0], group: GROUP_TORSO, hp: 1e6, core: true, head: false }], rig: None, arms: None };
    let mut late = Vec::new();
    for f in Family::ALL.into_iter().filter(|f| *f != Family::Mat) {
        for seed in 1..=3 {
            let mut w = World::new(seed, 1);
            w.set_ai_smart(true);
            w.set_bot_scale(crate::STANDARD_BOT_SCALE);
            w.set_terrain(build(f, &w.table.layout.clone(), seed, 0));
            let mut bots = Vec::new();
            for k in 0..6 {
                let a = k as f32 * std::f32::consts::TAU / 6.0 + 0.3;
                let p = w.table.nav.nearest_open(a.dsin() * 330.0, a.dcos() * 200.0, 60).unwrap();
                bots.push((w.add_bot(1, [p[0], 0.0, p[1]], 0.0, &spec, vec![], Mobility::default(), Some(AiParams::default()), 1), f32::MAX));
            }
            for s in 1..=60 * 60 {
                w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
                for (e, near) in &mut bots {
                    let (me, you) = (w.mechs()[*e].pos, w.mechs()[0].pos);
                    *near = near.min((me[0] - you[0]).dhypot(me[2] - you[2]));
                }
            }
            late.extend(
                bots.iter()
                    .filter(|b| b.1 > 140.0) /* (they stop at their fighting range, about 130 m) */
                    .map(|b| format!("{f:?} {seed}: bot {} got only to {:.0} m", b.0, b.1)),
            );
        }
    }
    assert!(late.is_empty(), "{late:#?}");
}
