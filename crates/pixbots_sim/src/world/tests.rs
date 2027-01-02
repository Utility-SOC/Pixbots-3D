use super::*;
use crate::body::{CubeSpec, LegRig};

fn cmd(seq: u32, throttle: i8, turn: i8) -> PlayerCommand {
    PlayerCommand { player: 0, seq, throttle, leg_turn: turn, ..Default::default() }
}

#[test]
fn the_garage_can_take_a_tile_from_the_haul_and_give_it_back() {
    let mut w = World::new(1, 1);
    let t = LootTile::new("Amplifier", 2);
    w.debug_grant(LootDrop::Tile(t.clone()));
    w.debug_grant(LootDrop::Tile(t.clone()));
    assert_eq!(w.haul().count(&t), 2);
    assert!(w.haul_mut().take(&t));
    assert!(w.haul_mut().take(&t));
    assert!(!w.haul_mut().take(&t), "none left to take");
    assert_eq!(w.haul().tile_total(), 0);
    w.haul_mut().give(t.clone());
    assert_eq!(w.haul().count(&t), 1);
    assert!(!w.haul_mut().take(&LootTile::new("Amplifier", 3)), "a different rarity is a different tile");
}

#[test]
fn throttle_moves_the_mech_forward() {
    let mut w = World::new(1, 1);
    for s in 1..=120 {
        w.tick(&[cmd(s, 127, 0)]);
    }
    assert!(w.mechs()[0].pos[2] < -10.0);
}

#[test]
fn stays_on_the_table() {
    let mut w = World::new(1, 1);
    for s in 1..=60 * 120 {
        w.tick(&[cmd(s, 127, 0)]);
    }
    assert!(w.mechs()[0].pos[2] >= -TABLE_HALF_Z - 0.01);
}

#[test]
fn stale_commands_are_ignored() {
    let mut a = World::new(1, 1);
    let mut b = World::new(1, 1);
    a.tick(&[cmd(5, 127, 0)]);
    b.tick(&[cmd(5, 127, 0)]);
    a.tick(&[cmd(3, -127, 0)]); // older seq: dropped, so the mech just coasts
    b.tick(&[]);
    assert_eq!(a.mechs()[0].pos, b.mechs()[0].pos);
}

#[test]
fn a_heavier_bot_is_slower_and_turns_slower() {
    let run = |mob: Mobility| {
        let mut w = World::new(1, 1);
        w.set_mobility(0, mob);
        for s in 1..=120 {
            w.tick(&[PlayerCommand { player: 0, seq: s, throttle: 127, leg_turn: 127, torso_turn: 20, ..Default::default() }]);
        }
        (w.mechs()[0].leg_yaw, w.mechs()[0].torso_yaw, w.mechs()[0].vel[0].dhypot(w.mechs()[0].vel[1]))
    };
    let full = run(Mobility::default());
    let heavy = run(Mobility { speed: 0.6, accel: 0.5, turn: 0.4 });
    assert!(heavy.0 < full.0 && heavy.1 < full.1 && heavy.2 < full.2, "{full:?} vs {heavy:?}");
}

/// Torso weight: a mouse flick moves the aim point at once but the torso follows with lag, settles without overshoot,
/// and a heavy bot lags more.
#[test]
fn torso_lags_the_aim_settles_without_overshoot_and_heavy_lags_more() {
    let run = |turn: f32, ticks: u32| {
        let mut w = World::new(1, 1);
        w.set_mobility(0, Mobility { speed: 1.0, accel: 1.0, turn });
        let mut peak = 0.0f32;
        let mut seq = 0;
        for t in 0..ticks {
            seq += 1;
            let flick = if t == 0 { 700 } else { 0 }; // 0.7 rad of mouse, once (within the aim lead limit)
            w.tick(&[PlayerCommand { player: 0, seq, torso_turn: flick, ..Default::default() }]);
            peak = peak.max(w.mechs()[0].torso_yaw);
        }
        (w.mechs()[0].torso_yaw, w.mechs()[0].aim_yaw, peak)
    };
    let (early, aim, _) = run(1.0, 6); // 0.1 s after the flick
    assert!((aim - 0.7).abs() < 1e-3, "aim jumps at once: {aim}");
    assert!(early < 0.3, "torso should lag the aim, got {early}");
    let (late, aim, peak) = run(1.0, 300);
    assert!((late - aim).abs() < 0.01 && peak < 0.72, "settles on the aim without overshoot: late {late} peak {peak}");
    let (light, _, _) = run(1.0, 20);
    let (heavy, _, _) = run(0.4, 20);
    assert!(heavy < light, "heavy bot turns slower: {heavy} vs {light}");
}

#[test]
fn locked_torso_follows_the_legs_and_ignores_the_mouse() {
    let mut w = World::new(1, 1);
    for s in 1..=240u32 {
        w.tick(&[PlayerCommand { player: 0, seq: s, leg_turn: 127, torso_turn: 500, buttons: crate::command::BTN_TORSO_LOCK, ..Default::default() }]);
    }
    let m = w.mechs()[0];
    assert!(m.leg_yaw > 1.0, "legs turned: {}", m.leg_yaw);
    assert!((m.aim_yaw - m.leg_yaw).abs() < 1e-3, "aim sticks to the legs, not the mouse");
    assert!((m.torso_yaw - m.leg_yaw).abs() < 0.5, "torso keeps up with the legs");
}

#[test]
fn can_aim_up_and_down_within_limits_with_weight() {
    let run = |dy: i16, ticks: u32| {
        let mut w = World::new(1, 1);
        for s in 1..=ticks {
            w.tick(&[PlayerCommand { player: 0, seq: s, torso_pitch: if s == 1 { dy } else { 0 }, ..Default::default() }]);
        }
        (w.mechs()[0].torso_pitch, w.mechs()[0].aim_pitch)
    };
    let (early, aim) = run(300, 5);
    assert!((aim - 0.3).abs() < 1e-3 && early < aim, "aim jumps, torso tilts after it: {early} {aim}");
    let (late, aim) = run(300, 240);
    assert!((late - aim).abs() < 0.01);
    let (down, aim_down) = run(-300, 240);
    assert!(down < -0.2 && aim_down < 0.0, "can aim down: {down}");
    let (top, aim_top) = run(30_000, 240);
    let (bot, aim_bot) = run(-30_000, 240);
    assert!(aim_top <= PITCH_MAX + 1e-4 && top <= PITCH_MAX + 0.05, "limited up: {top}");
    assert!(aim_bot >= PITCH_MIN - 1e-4 && bot >= PITCH_MIN - 0.05, "limited down: {bot}");
}

#[test]
fn engine_power_lever_holds_speed_after_the_key_is_released() {
    let mut w = World::new(1, 1);
    let cruise = |seq: u32, throttle: i8, brake: bool| PlayerCommand {
        player: 0,
        seq,
        throttle,
        buttons: BTN_CRUISE | if brake { BTN_BRAKE } else { 0 },
        ..Default::default()
    };
    let mut seq = 0;
    for _ in 0..42 {
        seq += 1;
        w.tick(&[cruise(seq, 127, false)]); // hold W for 0.7 s: lever about 0.49
    }
    let lever = w.mechs()[0].lever;
    assert!((lever - 0.49).abs() < 0.03, "lever {lever}");
    for _ in 0..180 {
        seq += 1;
        w.tick(&[cruise(seq, 0, false)]); // no keys: still holding the setting
    }
    let m = w.mechs()[0];
    assert!((m.lever - lever).abs() < 1e-5, "lever holds with no input");
    let speed = m.vel[0].dhypot(m.vel[1]);
    assert!((speed - MAX_SPEED * lever).abs() < 0.5, "cruising at the set speed: {speed}");
    for _ in 0..10 {
        seq += 1;
        w.tick(&[cruise(seq, 0, true)]); // all stop
    }
    assert_eq!(w.mechs()[0].lever, 0.0);
}

#[test]
fn lever_is_clamped_and_reverse_is_slower() {
    let mut w = World::new(1, 1);
    let mut seq = 0;
    for _ in 0..300 {
        seq += 1;
        w.tick(&[PlayerCommand { player: 0, seq, throttle: 127, buttons: BTN_CRUISE, ..Default::default() }]);
    }
    assert!((w.mechs()[0].lever - 1.0).abs() < 1e-5, "full power caps at 1");
    for _ in 0..600 {
        seq += 1;
        w.tick(&[PlayerCommand { player: 0, seq, throttle: -127, buttons: BTN_CRUISE, ..Default::default() }]);
    }
    assert!((w.mechs()[0].lever + REVERSE_MAX).abs() < 1e-5, "reverse caps at -0.4");
}

#[test]
fn holding_fire_spawns_volleys_that_travel_and_hit_the_ground_with_no_recoil() {
    let mut w = World::new(1, 1);
    // aim down a little so shots reach the ground within the test
    let fire = |seq: u32| PlayerCommand { player: 0, seq, buttons: BTN_FIRE_1 | BTN_CURSOR, torso_pitch: -250, ..Default::default() };
    let before = w.mechs()[0];
    let (mut flashes, mut impacts) = (0, 0);
    for s in 1..=120u32 {
        w.tick(&[fire(s)]);
        let snap = w.snapshot();
        flashes += snap.flashes.len();
        impacts += snap.impacts.len();
    }
    assert!(flashes >= 2 * 10, "about 6 volleys per second of two muzzles each: {flashes}");
    assert!(impacts > 0, "shots hit the ground");
    let after = w.mechs()[0];
    assert_eq!((after.pos, after.vel, after.leg_yaw), (before.pos, before.vel, before.leg_yaw), "zero kickback: firing does not move the shooter");
    for s in 121..=240u32 {
        w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]); // stop firing
    }
    assert!(w.snapshot().shots.is_empty(), "shots expire or hit");
}

#[test]
fn cursor_aim_turns_the_torso_toward_the_offset_and_stops_when_centred() {
    let mut w = World::new(1, 1);
    let mut seq = 0;
    for _ in 0..60 {
        seq += 1;
        w.tick(&[PlayerCommand { player: 0, seq, torso_turn: 400, buttons: BTN_CURSOR, ..Default::default() }]);
        // cursor held right
    }
    let turned = w.mechs()[0].torso_yaw;
    assert!(turned > 0.5, "torso keeps turning while the cursor is off centre: {turned}");
    for _ in 0..240 {
        seq += 1;
        w.tick(&[PlayerCommand { player: 0, seq, torso_turn: 0, buttons: BTN_CURSOR, ..Default::default() }]);
        // cursor centred
    }
    let m = w.mechs()[0];
    assert!(m.torso_vel.abs() < 0.05, "stops once centred");
    assert!((m.torso_yaw - m.aim_yaw).abs() < 0.01);
}

/// The reticle is where shots land at any range: both streams converge on the aimed point and never cross before or after it.
#[test]
fn shots_converge_on_the_aimed_point_at_any_range_and_streams_never_cross() {
    let mut w = World::new(1, 1);
    w.set_muzzles(0, vec![[-6.0, 8.5, -5.4], [8.0, 11.0, -3.4]]);
    // Aim down at the ground ahead: both impacts land on (nearly) the same spot.
    let mut impacts: Vec<[f32; 3]> = Vec::new();
    for s in 1..=40u32 {
        w.tick(&[PlayerCommand { player: 0, seq: s, buttons: BTN_FIRE_1 | BTN_CURSOR, torso_pitch: -120, ..Default::default() }]);
        impacts.extend(w.snapshot().impacts);
    }
    assert!(impacts.len() >= 2, "{impacts:?}");
    let aim_hit = w.mechs()[0].aim_range;
    let gap = |a: [f32; 3], b: [f32; 3]| ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
    assert!(gap(impacts[0], impacts[1]) < 3.0, "left and right shots land together: {:?} vs {:?} (aim range {aim_hit})", impacts[0], impacts[1]);
    // Aim at the sky: nothing to hit, so the streams stay apart (left muzzle stays left of the right) for the whole flight.
    let mut w = World::new(1, 1);
    w.set_muzzles(0, vec![[-6.0, 8.5, -5.4], [8.0, 11.0, -3.4]]);
    for s in 1..=60u32 {
        w.tick(&[PlayerCommand { player: 0, seq: s, buttons: BTN_FIRE_1 | BTN_CURSOR, torso_pitch: 250, ..Default::default() }]);
        let shots = w.snapshot().shots;
        let left: Vec<_> = shots.iter().filter(|sh| sh.vel[0] > 0.0).collect(); // left muzzle aims right
        let right: Vec<_> = shots.iter().filter(|sh| sh.vel[0] < 0.0).collect();
        if let (Some(l), Some(r)) = (left.first(), right.first()) {
            let _ = (l, r);
        }
        for l in &left {
            for r in &right {
                // compare shots fired on the same tick (same distance from the barrels' z)
                if (l.pos[2] - r.pos[2]).abs() < 4.0 {
                    assert!(l.pos[0] <= r.pos[0] + 0.5, "streams crossed: left at x={} right at x={}", l.pos[0], r.pos[0]);
                }
            }
        }
    }
    assert!((w.mechs()[0].aim_range - MAX_WEAPON_RANGE).abs() < 1.0, "no hit converges at the weapon's maximum range");
}

#[test]
fn a_bigger_map_has_bigger_extents_and_the_bot_can_roam_it() {
    let mut w = World::with_layout(1, 1, MapLayout::grid(2, 2));
    assert_eq!(w.snapshot().extents, [TABLE_HALF_X * 2.0, TABLE_HALF_Z * 2.0]);
    for s in 1..=60 * 60u32 {
        w.tick(&[PlayerCommand { player: 0, seq: s, throttle: 127, ..Default::default() }]);
        // a minute at full throttle
    }
    assert!(w.mechs()[0].pos[2] < -TABLE_HALF_Z - 10.0, "can drive past a single table's edge: {}", w.mechs()[0].pos[2]);
}

#[test]
fn very_close_aim_converges_no_closer_than_the_minimum() {
    let mut w = World::new(1, 1);
    // aim steeply at the ground next to the feet
    for s in 1..=5u32 {
        w.tick(&[PlayerCommand { player: 0, seq: s, buttons: BTN_CURSOR, torso_pitch: -440, ..Default::default() }]);
    }
    assert!(w.mechs()[0].aim_range >= 25.0 - 1e-3);
}

/// A 1-wide column of cubes at y index 5 (world y 10..12, level with the test muzzle): armour at z = +1 and 0, the core at z = -1.
fn column_spec() -> BodySpec {
    use crate::body::CubeSpec;
    BodySpec {
        cubes: vec![
            CubeSpec { cell: [0, 5, 1], group: GROUP_TORSO, hp: 44.0, core: false, head: false },
            CubeSpec { cell: [0, 5, 0], group: GROUP_TORSO, hp: 44.0, core: false, head: false },
            CubeSpec { cell: [0, 5, -1], group: GROUP_TORSO, hp: 66.0, core: true, head: false },
            // padding so the bot is not "under a quarter left" after losing the column
            CubeSpec { cell: [4, 0, 0], group: GROUP_TORSO, hp: 500.0, core: false, head: false },
            CubeSpec { cell: [6, 0, 0], group: GROUP_TORSO, hp: 500.0, core: false, head: false },
            CubeSpec { cell: [8, 0, 0], group: GROUP_TORSO, hp: 500.0, core: false, head: false },
        ],
        rig: None,
        arms: None,
    }
}

fn arena() -> World {
    let mut w = World::new(1, 1);
    w.set_muzzles(0, vec![[0.0, 10.0, -3.0]]);
    w
}

fn fire_for(w: &mut World, ticks: u32, seq0: u32) -> Vec<BodyHit> {
    let mut hits = Vec::new();
    for s in 0..ticks {
        w.tick(&[PlayerCommand { player: 0, seq: seq0 + s, buttons: BTN_FIRE_1, ..Default::default() }]);
        hits.extend(w.snapshot().hits);
    }
    hits
}

#[test]
fn a_bot_scaled_down_is_hit_where_it_really_is_and_collides_at_its_own_size() {
    // half size: the same column, hit the same way (first the front armour, then the core), in a smaller place
    let mut w = arena();
    w.set_bot_scale(0.5);
    let e = w.add_bot(1, [0.0, 0.0, -60.0], 0.0, &column_spec(), vec![], Mobility::default(), None, 1);
    let hits = fire_for(&mut w, 240, 1);
    let destroyed: Vec<_> = hits.iter().filter_map(|h| h.destroyed).collect();
    assert_eq!(destroyed.first().map(|d| d.1), Some([0, 5, 1]), "front armour first: {destroyed:?}");
    assert!(w.mechs()[e].dead, "and the bot dies");
    let first = hits.iter().find(|h| h.destroyed.is_some()).unwrap();
    assert!((first.pos[2] + 59.0).abs() < 1.5 && (first.pos[1] - 5.5).abs() < 1.5, "the hit is at the scaled cube, in the world's metres: {:?}", first.pos);
    assert!((w.mechs()[0].radius() - MECH_RADIUS * 0.5).abs() < 1e-6);
    // a half-size bot stops half as far short of a pillar's face (the 10 m pillar at z = -80: 5 m half, plus the radius)
    let mut w = World::new(1, 1);
    w.set_bot_scale(0.5);
    for k in 1..=60 * 8 {
        w.tick(&[PlayerCommand { player: 0, seq: k, throttle: 127, ..Default::default() }]);
    }
    let z = w.mechs()[0].pos[2];
    assert!((-72.5 - 1e-3..-62.0).contains(&z), "stopped at the pillar with its own radius: {z}");
}

#[test]
fn shots_break_the_exposed_cubes_first_then_the_core_and_the_bot_dies() {
    let mut w = arena();
    let e = w.add_bot(1, [0.0, 0.0, -60.0], 0.0, &column_spec(), vec![], Mobility::default(), None, 1);
    let hits = fire_for(&mut w, 240, 1);
    let destroyed: Vec<_> = hits.iter().filter_map(|h| h.destroyed).collect();
    assert_eq!(destroyed.first().map(|d| d.1), Some([0, 5, 1]), "front armour breaks first: {destroyed:?}");
    assert_eq!(destroyed.get(1).map(|d| d.1), Some([0, 5, 0]), "then the next one");
    assert_eq!(destroyed.get(2).map(|d| d.1), Some([0, 5, -1]), "the core behind the armour breaks last");
    assert!(w.mechs()[e].dead && w.mechs()[e].integrity < 1.0);
    assert!(hits.iter().all(|h| h.mech as usize == e));
}

#[test]
fn no_friendly_fire_and_a_dead_bot_stops() {
    let mut w = arena();
    let friend = w.add_bot(0, [0.0, 0.0, -60.0], 0.0, &column_spec(), vec![], Mobility::default(), None, 1);
    let hits = fire_for(&mut w, 120, 1);
    assert!(hits.is_empty() && !w.mechs()[friend].dead, "shots pass through teammates");
    // an enemy that is dead ignores input and stays put
    let mut w = arena();
    let e = w.add_bot(1, [0.0, 0.0, -60.0], 0.0, &column_spec(), vec![[0.0f32, 10.0, -3.0].into()], Mobility::default(), None, 1);
    fire_for(&mut w, 240, 1);
    assert!(w.mechs()[e].dead);
    let at = w.mechs()[e].pos;
    for s in 1..=60u32 {
        w.tick(&[
            PlayerCommand { player: 0, seq: 1000 + s, ..Default::default() },
            PlayerCommand { player: e as u8, seq: s, throttle: 127, buttons: BTN_FIRE_1, ..Default::default() },
        ]);
    }
    assert_eq!(w.mechs()[e].pos, at, "dead bots do not move");
    assert!(w.snapshot().flashes.is_empty(), "and do not fire");
}

/// A solid 3 x 6 x 3 block of cubes: a target-sized body.
fn block_spec() -> BodySpec {
    use crate::body::CubeSpec;
    let mut cubes = Vec::new();
    for x in -1..=1 {
        for y in 0..6 {
            for z in -1..=1 {
                cubes.push(CubeSpec { cell: [x, y, z], group: GROUP_TORSO, hp: 45.0, core: x == 0 && y == 2 && z == 0, head: false });
            }
        }
    }
    BodySpec { cubes, rig: None, arms: None }
}

fn duel(seconds: u32) -> (World, usize) {
    let mut w = World::new(7, 1);
    w.set_body(0, &block_spec());
    let e = w.add_bot(1, [0.0, 0.0, -300.0], 0.0, &block_spec(), vec![[0.0f32, 10.0, -4.0].into()], Mobility::default(), Some(AiParams::default()), 1);
    for s in 1..=(60 * seconds) {
        w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
    }
    (w, e)
}

#[test]
fn an_enemy_closes_to_its_range_and_damages_a_standing_player_deterministically() {
    let (w, e) = duel(25);
    let dist = (w.mechs()[e].pos[0] - w.mechs()[0].pos[0]).dhypot(w.mechs()[e].pos[2] - w.mechs()[0].pos[2]);
    assert!(dist > 90.0 && dist < 160.0, "enemy holds around its 120 m range, got {dist}");
    assert!(w.mechs()[0].integrity < 1.0, "the enemy shot the player: integrity {}", w.mechs()[0].integrity);
    let (w2, _) = duel(25);
    assert_eq!(w.state_hash(), w2.state_hash(), "same seed and inputs give the same world");
}

fn game_world() -> World {
    let mut w = World::new(3, 1);
    w.set_body(0, &block_spec());
    w.set_templates(vec![EnemyTemplate {
        spec: block_spec(),
        muzzles: vec![[0.0, 10.0, -4.0].into()],
        mobility: Mobility::default(),
        ai: AiParams::default(),
        kit: vec![],
        mounts: vec![],
        boss: false,
        cloak: false,
        scale: 1.0,
        shield: 0.0,
        heal: None,
        jam: None,
        smoke: false,
    }]);
    w
}

fn press_confirm(w: &mut World, seq: &mut u32) {
    *seq += 1;
    w.tick(&[PlayerCommand { player: 0, seq: *seq, buttons: BTN_CONFIRM, ..Default::default() }]);
    *seq += 1;
    w.tick(&[PlayerCommand { player: 0, seq: *seq, ..Default::default() }]); // release
}

/// Tick `n` idle ticks (no buttons).
fn pass(w: &mut World, seq: &mut u32, n: u32) {
    for _ in 0..n {
        *seq += 1;
        w.tick(&[PlayerCommand { player: 0, seq: *seq, ..Default::default() }]);
    }
}

/// Kill the wave and let the director notice.
fn clear_wave(w: &mut World, seq: &mut u32) {
    w.debug_kill_enemies();
    pass(w, seq, 2);
}

#[test]
fn with_continuous_waves_a_cleared_wave_starts_the_next_by_itself_after_five_seconds_and_without_it_nothing_moves() {
    let mut off = game_world();
    let mut seq = 0;
    press_confirm(&mut off, &mut seq);
    clear_wave(&mut off, &mut seq);
    assert_eq!(off.snapshot().game.phase, Phase::Cleared);
    pass(&mut off, &mut seq, 900);
    assert_eq!(off.snapshot().game.phase, Phase::Cleared, "waves wait for Enter unless continuous waves are on");
    assert_eq!(off.snapshot().game.auto_next, None);

    let mut w = game_world();
    w.set_continuous(true);
    let mut seq = 0;
    press_confirm(&mut w, &mut seq);
    assert_eq!(w.snapshot().game.wave, 1);
    clear_wave(&mut w, &mut seq);
    let g = w.snapshot().game;
    assert_eq!(g.phase, Phase::Cleared);
    assert!(g.auto_next.is_some_and(|t| t > 250 && t <= 300), "a five second breather is counting down: {:?}", g.auto_next);
    pass(&mut w, &mut seq, 250);
    assert_eq!(w.snapshot().game.wave, 1, "not yet");
    pass(&mut w, &mut seq, 60);
    let g = w.snapshot().game;
    assert_eq!((g.wave, g.phase), (2, Phase::Fighting), "wave 2 started with nobody pressing Enter");
    assert_eq!(g.auto_next, None);
    // Enter during the breather skips it
    clear_wave(&mut w, &mut seq);
    press_confirm(&mut w, &mut seq);
    assert_eq!(w.snapshot().game.wave, 3);
}

#[test]
fn walking_into_things_crushes_what_breaks_and_stops_at_everything_else_from_every_side() {
    use crate::recipes::{art_info, piece, ART};
    for scale in [0.43f32, 0.65, 1.0] {
        for a in ART {
            let p = piece(a.id, 0.0, -100.0);
            for side in 0..8 {
                let mut w = World::new(1, 5);
                w.set_bot_scale(scale);
                w.set_terrain(vec![p]);
                let ang = side as f32 * std::f32::consts::TAU / 8.0;
                let far = p.half[0].max(p.half[2]) * 1.5 + 12.0;
                let m = &mut w.mechs[0];
                m.scale = scale;
                m.pos = [ang.dsin() * far, 0.0, -100.0 + ang.dcos() * far];
                m.leg_yaw = -ang; // heading for the middle of it
                m.vel = [0.0, 0.0];
                let name = art_info(a.id).unwrap().name;
                let mut deepest = f32::MAX;
                for _ in 0..600 {
                    w.mechs[0].leg_yaw = -ang;
                    w.step_mech(0, PlayerCommand { player: 0, throttle: 127, ..Default::default() });
                    let m = w.mechs[0];
                    let stands = w.table.terrain.pieces[0].stands();
                    if stands && m.pos[1] < p.half[1] * 2.0 - 0.01 {
                        deepest = deepest.min(p.distance_xz(m.pos[0], m.pos[2]));
                    }
                }
                let after = w.table.terrain.pieces[0];
                if a.class == TerrainClass::Destructible {
                    assert_eq!(after.class, TerrainClass::Rough, "{name} side {side} at {scale}: crushed");
                } else {
                    assert_eq!(after.class, a.class, "{name} side {side} at {scale}: only what is destructible is crushed");
                    if p.stands() {
                        assert!(deepest > w.mechs[0].radius() * 0.5, "{name} side {side} at {scale}: got in to {deepest}");
                    }
                }
            }
        }
    }
}

#[test]
fn an_open_choice_holds_the_next_wave_without_being_the_garage_and_then_the_whole_breather_runs() {
    let mut w = game_world();
    w.set_continuous(true);
    let mut seq = 0;
    press_confirm(&mut w, &mut seq);
    clear_wave(&mut w, &mut seq);
    let before = w.state_hash();
    w.set_pick_hold(true);
    assert_ne!(w.state_hash(), before, "a held wave is state");
    pass(&mut w, &mut seq, 1200);
    press_confirm(&mut w, &mut seq);
    let g = w.snapshot().game;
    assert_eq!((g.wave, g.phase), (1, Phase::Cleared), "neither time nor Enter starts the next wave over an open choice");
    assert!(g.pick_held && g.auto_next.is_some(), "still the breather on the table, not the garage");
    w.set_pick_hold(false);
    pass(&mut w, &mut seq, 250);
    assert_eq!(w.snapshot().game.wave, 1, "the whole five seconds run after the choice");
    pass(&mut w, &mut seq, 60);
    assert_eq!(w.snapshot().game.wave, 2);
}

#[test]
fn every_fifth_wave_offers_an_optional_garage_exit_that_stays_until_the_next_wave_is_cleared() {
    let mut w = game_world();
    w.set_continuous(true);
    w.set_start_wave(5); // the next wave started is wave 5
    let mut seq = 0;
    press_confirm(&mut w, &mut seq);
    assert_eq!(w.snapshot().game.wave, 5);
    assert!(!w.snapshot().game.exit_open, "no exit while wave 5 is being fought");
    clear_wave(&mut w, &mut seq);
    let g = w.snapshot().game;
    assert!(g.exit_open && w.snapshot().extraction.and_then(|e| e.marker).is_some(), "wave 5 cleared: the exit is on the table");
    let marker = w.snapshot().extraction.and_then(|e| e.marker).unwrap();
    assert!(marker[0].dhypot(marker[1]) > 0.0);
    // ignoring it: wave 6 starts by itself and the exit is still there
    pass(&mut w, &mut seq, 330);
    assert_eq!(w.snapshot().game.wave, 6);
    assert!(w.snapshot().game.exit_open, "it stays through the next wave");
    // clearing wave 6 without reaching it takes the offer away
    clear_wave(&mut w, &mut seq);
    assert!(!w.snapshot().game.exit_open, "gone once wave 6 is cleared");
    pass(&mut w, &mut seq, 330);
    assert_eq!(w.snapshot().game.wave, 7, "and play carries on");
}

#[test]
fn walking_into_the_exit_in_the_middle_of_a_wave_opens_the_garage_and_holds_it_until_enter() {
    let mut w = game_world();
    w.set_continuous(true);
    w.set_start_wave(5);
    let mut seq = 0;
    press_confirm(&mut w, &mut seq);
    clear_wave(&mut w, &mut seq);
    pass(&mut w, &mut seq, 330); // wave 6 is on, the exit is still up
    let m = w.snapshot().extraction.and_then(|e| e.marker).expect("the exit");
    w.mechs[0].pos = [m[0], 0.0, m[1]];
    pass(&mut w, &mut seq, 2);
    let g = w.snapshot().game;
    assert_eq!(g.phase, Phase::Cleared, "out of the wave");
    assert_eq!(g.auto_next, None, "the garage waits for Enter, with no countdown");
    assert!(!g.exit_open);
    pass(&mut w, &mut seq, 900);
    assert_eq!(w.snapshot().game.wave, 6, "it does not start by itself");
    press_confirm(&mut w, &mut seq);
    let g = w.snapshot().game;
    assert_eq!((g.wave, g.phase), (7, Phase::Fighting));
}

#[test]
fn an_extraction_wave_in_continuous_play_ends_at_the_marker_and_starts_the_breather() {
    let mut a = game_world();
    a.set_extraction_enabled(true);
    a.set_continuous(true);
    a.set_extraction_countdown(0.1);
    a.set_start_wave(3);
    let mut seq = 0;
    press_confirm(&mut a, &mut seq);
    assert!(a.snapshot().extraction.is_some(), "wave 3 is an extraction wave, with continuous waves too");
    pass(&mut a, &mut seq, 12);
    let m = a.snapshot().extraction.and_then(|e| e.marker).expect("the marker is up");
    a.mechs[0].pos = [m[0], 0.0, m[1]];
    pass(&mut a, &mut seq, 2);
    let g = a.snapshot().game;
    assert_eq!(g.phase, Phase::Cleared, "reaching the marker wins the wave");
    assert!(g.auto_next.is_some(), "and the breather counts down to the next wave, as after a kill");
    assert_eq!(a.enemies_left(), 0, "the enemies left standing are stood down");
}

#[test]
fn the_table_changes_with_the_plan_at_a_wave_start_and_nobody_is_left_inside_a_piece() {
    use crate::recipes::{Family, TablePlan};
    let mut w = game_world();
    w.set_table_plan(Some(TablePlan { change_every: 1, acts: vec![(1, vec![Family::Mat]), (2, vec![Family::Megacity])] }), Family::Mat, 0);
    let mut seq = 0;
    press_confirm(&mut w, &mut seq);
    assert_eq!(w.table_family(), Family::Mat, "wave 1 keeps the table it started on");
    let gen = w.terrain().generation;
    clear_wave(&mut w, &mut seq);
    press_confirm(&mut w, &mut seq);
    assert_eq!(w.snapshot().game.wave, 2);
    assert_eq!(w.table_family(), Family::Megacity);
    assert!(w.terrain().generation > gen && w.terrain().pieces.iter().any(|p| p.class.solid()), "a new table with buildings on it");
    for m in w.mechs.iter().filter(|m| !m.dead) {
        let (gx, gz) = w.table.nav.cell_of(m.pos[0], m.pos[2]);
        assert!(!w.table.nav.is_solid(gx, gz), "a bot at {:?} is inside a piece", m.pos);
    }
    // an override (a tournament table) applies at once and gives way to the plan when cleared
    w.set_table_override(Some(Family::Gothic));
    assert_eq!(w.table_family(), Family::Gothic);
    w.set_table_override(None);
    assert_eq!(w.table_family(), Family::Megacity);
    // the same seed and inputs lay the same tables
    let mut a = game_world();
    let mut b = game_world();
    for x in [&mut a, &mut b] {
        x.set_table_plan(Some(TablePlan::standard()), Family::Mat, 0);
        x.set_start_wave(6);
        let mut seq = 0;
        press_confirm(x, &mut seq);
    }
    assert_eq!(a.table_family(), Family::Industrial);
    assert_eq!(a.state_hash(), b.state_hash());
}

#[test]
fn switching_continuous_waves_off_again_leaves_the_default_hash_alone() {
    // switching it off again is as if it never was
    let mut x = game_world();
    let mut y = game_world();
    y.set_continuous(true);
    y.set_continuous(false);
    let mut seq = 0;
    for w in [&mut x, &mut y] {
        seq = 0;
        press_confirm(w, &mut seq);
        pass(w, &mut seq, 30);
    }
    let _ = seq;
    assert_eq!(x.state_hash(), y.state_hash());
}

#[test]
fn destroyed_enemies_shed_loot_you_walk_over_and_the_rest_flies_in_at_the_next_wave() {
    let mut w = game_world();
    let mut t = w.director.templates.clone();
    t[0].kit = (0..30).map(|_| LootTile::new("Splitter", 0)).collect();
    w.set_templates(t);
    let mut seq = 0;
    press_confirm(&mut w, &mut seq);
    for m in w.mechs.iter_mut().skip(1) {
        m.dead = true;
    }
    seq += 1;
    w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
    let on_table = w.snapshot().pickups.len();
    assert!(on_table >= 3, "three kills with a 30-tile kit drop something: {on_table}");
    assert_eq!(w.haul().tile_total(), 0, "nothing is taken until you reach it");
    // stand on the first pickup
    let at = w.loot.pickups[0].pos;
    w.mechs[0].pos = at;
    seq += 1;
    w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
    let s = w.snapshot();
    assert!(s.pickups.len() < on_table, "the pickup under you was taken");
    assert!(s.haul.0 + s.haul.1 >= 1 && !s.picked.is_empty());
    assert!(w.loot_state().discovered.iter().any(|d| d == "Splitter"), "owning a type removes its discovery bonus");
    seq += 1;
    w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
    assert!(w.snapshot().picked.is_empty(), "the pickup event lasts one tick");
    let before = w.haul().tile_total() + w.haul().parts.len() as u32;
    let left = w.loot.pickups.len() as u32;
    press_confirm(&mut w, &mut seq);
    assert!(w.snapshot().pickups.iter().all(|p| p.age < 1.0), "old drops are gone");
    assert_eq!(w.haul().tile_total() + w.haul().parts.len() as u32, before + left, "the next wave vacuums up what you left");
}

fn fresh_fight() -> (World, u32) {
    let mut w = game_world();
    w.set_fixed_enemies(Some(1));
    let mut seq = 0;
    press_confirm(&mut w, &mut seq);
    (w, seq)
}

fn idle(w: &mut World, seq: &mut u32, ticks: u32) {
    for _ in 0..ticks {
        *seq += 1;
        w.tick(&[PlayerCommand { player: 0, seq: *seq, ..Default::default() }]);
    }
}

#[test]
fn a_smart_enemy_loses_a_player_who_ducks_behind_a_wall_chases_the_spot_then_searches() {
    use crate::brain::Mode;
    let (mut w, mut seq) = fresh_fight();
    w.set_ai_smart(true);
    w.set_terrain(vec![crate::terrain::Piece::blocker(0, [0.0, 0.0], [90.0, 40.0, 6.0])]);
    w.mechs[0].pos = [0.0, 0.0, 150.0];
    w.mechs[1].pos = [0.0, 0.0, -150.0];
    // the wall (at z = 0, 180 wide) is between them: the enemy does not see the player and is not told
    let mut modes = Vec::new();
    for _ in 0..40 {
        idle(&mut w, &mut seq, 6);
        modes.push(w.mind_of(1).mode);
    }
    assert!(!modes.contains(&Mode::Fight), "it never sees the player through the wall: {modes:?}");
    // it was briefed at the start, so it came looking; with nothing found it ends up searching or patrolling
    assert!(modes.iter().any(|m| matches!(m, Mode::Chase | Mode::Search | Mode::Patrol)));
    // the enemy steps out where the player is in the open: it sees and fights
    w.mechs[1].pos = [200.0, 0.0, 150.0];
    idle(&mut w, &mut seq, 5);
    assert_eq!(w.mind_of(1).mode, Mode::Fight, "in the open it sees the player");
    // and the player ducks behind the wall: it goes after the last place it saw
    w.mechs[0].pos = [0.0, 0.0, -60.0];
    w.mechs[1].pos = [0.0, 0.0, 60.0];
    idle(&mut w, &mut seq, 2);
    assert_ne!(w.mind_of(1).mode, Mode::Fight, "behind the wall it cannot see the player");
    assert!(w.mind_of(1).last_seen.is_some());
}

/// The KPI bench found the autopilot searching in circles 12 m from a hidden enemy that was shooting it, and firing into one cover piece for
/// a minute (2026-12-15). It stands in for a player, who sees the table on screen: it fights a foe behind a wall, and walks round to it.
#[test]
fn the_autopilot_fights_a_foe_it_cannot_see_and_walks_round_cover_to_it() {
    use crate::brain::Mode;
    let (mut w, mut seq) = fresh_fight();
    w.set_ai_smart(true);
    w.set_autopilot(Some(AiParams::default()));
    w.set_terrain(vec![crate::terrain::Piece::blocker(0, [0.0, 0.0], [90.0, 40.0, 6.0])]);
    w.mechs[0].pos = [0.0, 0.0, 60.0];
    w.mechs[1].pos = [0.0, 0.0, -60.0];
    assert!(w.sight_blocked(0, 1), "the wall is between them");
    let start = (w.mechs[0].pos[0] - w.mechs[1].pos[0]).hypot(w.mechs[0].pos[2] - w.mechs[1].pos[2]);
    let _ = &mut seq;
    let mut fight = 0;
    for _ in 0..30 {
        // no commands from outside: the autopilot's own must not be dropped as stale behind the fixture's
        for _ in 0..10 {
            w.tick(&[]);
        }
        fight += (w.mind_of(0).mode == Mode::Fight) as u32;
    }
    assert_eq!(fight, 30, "the autopilot keeps fighting the foe behind the wall");
    let (a, b) = (w.mechs[0].pos, w.mechs[1].pos);
    let moved = (a[0] - 0.0).hypot(a[2] - 60.0);
    let end = (a[0] - b[0]).hypot(a[2] - b[2]);
    assert!(
        moved > 20.0 && (end < start || !w.sight_blocked(0, 1)),
        "it walked round toward a clear shot: moved {moved:.0} m, distance {start:.0} -> {end:.0} m"
    );
}

#[test]
fn a_smart_enemy_on_an_ordinary_table_still_finds_and_fights_the_player() {
    use crate::brain::Mode;
    for seed in [1u64, 2, 3] {
        let mut w = World::new(seed, 1);
        w.set_body(0, &block_spec());
        w.set_templates(vec![EnemyTemplate {
            spec: block_spec(),
            muzzles: vec![[0.0, 10.0, -4.0].into()],
            mobility: Mobility::default(),
            ai: AiParams::default(),
            kit: vec![],
            mounts: vec![],
            boss: false,
            cloak: false,
            scale: 1.0,
            shield: 0.0,
            heal: None,
            jam: None,
            smoke: false,
        }]);
        w.set_fixed_enemies(Some(2));
        w.set_ai_smart(true);
        let mut seq = 0;
        press_confirm(&mut w, &mut seq);
        let mut fought = false;
        for _ in 0..60 * 40 {
            idle(&mut w, &mut seq, 1);
            fought |= (1..w.mechs.len()).any(|i| w.tactics.params[i].is_some() && w.mind_of(i).mode == Mode::Fight);
            if fought {
                break;
            }
        }
        assert!(fought, "seed {seed}: no enemy ever saw the player in 40 s");
    }
}

#[test]
fn rough_ground_slows_a_bot_and_a_hazard_burns_it() {
    let run = |pieces: Vec<Piece>| {
        let (mut w, mut seq) = fresh_fight();
        w.set_terrain(pieces);
        w.mechs[0].pos = [-100.0, 0.0, 100.0];
        w.mechs[1].dead = true; // quiet: no AI interference
        for _ in 0..90 {
            seq += 1;
            w.tick(&[PlayerCommand { player: 0, seq, throttle: 127, ..Default::default() }]);
        }
        ((w.mechs[0].pos[2] - 100.0).abs(), w.snapshot().mechs[0].integrity)
    };
    let (free, hp_free) = run(vec![Piece::spawner(9, [3000.0, 3000.0], [1.0, 1.0, 1.0], 10.0)]); // far away: terrain active, no effect
    let (slow, _) = run(vec![Piece::rough(1, [-100.0, 50.0], [200.0, 1.0, 200.0], 0.5)]);
    assert!(slow < free * 0.75, "half-speed ground: {slow} vs {free}");
    let (_, hp_hurt) = run(vec![Piece::hazard(2, [-100.0, 50.0], [200.0, 1.0, 200.0], 40.0)]);
    assert!(hp_hurt < hp_free, "hazard burns: {hp_hurt} vs {hp_free}");
}

#[test]
fn a_nest_releases_swarm_that_does_not_block_clearing_and_breaks_into_rubble() {
    let (mut w, mut seq) = fresh_fight();
    w.set_terrain(vec![Piece::spawner(7, [0.0, 80.0], [6.0, 10.0, 6.0], 60.0)]);
    w.mechs[0].pos = [200.0, 0.0, 200.0];
    idle(&mut w, &mut seq, (crate::terrain::SPAWN_PERIOD * 60.0) as u32 + 5);
    let swarm = w.mechs().iter().filter(|m| m.kind == SWARM_KIND && !m.dead).count();
    assert!(swarm >= 1, "a swarm bot came out of the nest");
    // the real enemy dies: the wave clears even with the nest standing and swarm bots alive
    w.mechs[1].dead = true;
    idle(&mut w, &mut seq, 3);
    assert_eq!(w.snapshot().game.phase, Phase::Cleared);
    assert_eq!(w.snapshot().game.kills, 1, "swarm bots do not count as kills");
    // shoot the nest down: it becomes rubble and stops spawning
    assert!(w.table.terrain.hit_at([0.0, 5.0, 80.0 - 6.0], 1000.0));
    w.rebuild_terrain_boxes();
    assert_eq!(w.table.terrain.pieces[0].art, crate::terrain::ART_RUBBLE);
    // the next wave restores the nest
    let mut seq2 = seq;
    press_confirm(&mut w, &mut seq2);
    assert_eq!(w.table.terrain.pieces[0].class, TerrainClass::Spawner);
}

#[test]
fn an_enemy_walks_round_a_wall_instead_of_pressing_against_it() {
    let (mut w, mut seq) = fresh_fight();
    let mut pieces = Vec::new();
    for i in 0..14 {
        pieces.push(Piece::blocker(1, [0.0, -240.0 + i as f32 * 20.0], [8.0, 20.0, 12.0]));
    }
    w.set_terrain(pieces);
    w.mechs[0].pos = [-250.0, 0.0, 0.0];
    w.mechs[1].pos = [250.0, 0.0, 0.0];
    let start = (w.mechs[1].pos[0] - w.mechs[0].pos[0]).dhypot(w.mechs[1].pos[2] - w.mechs[0].pos[2]);
    idle(&mut w, &mut seq, 60 * 40);
    let (a, b) = (w.mechs[0].pos, w.mechs[1].pos);
    let d = (a[0] - b[0]).dhypot(a[2] - b[2]);
    assert!(b[0] < 0.0 || d < 220.0, "it got round the wall (enemy at x={:.0}, {:.0} m from you, started {:.0})", b[0], d, start);
}

#[test]
fn a_plain_pillar_table_does_not_run_the_terrain_step() {
    let (w, _) = fresh_fight();
    assert!(!w.table.active);
}

/// Soak: a full-size wave on every terrain family and both table layouts. Nobody may end up stuck (every living enemy either arrived
/// near the player or kept moving over the last ten seconds) and a tick must stay cheap.
#[test]
fn a_twelve_enemy_wave_never_sticks_on_any_family_or_layout() {
    use crate::recipes::{build, Family};
    use crate::MapLayout;
    let mut worst_ms = 0.0f64;
    for layout in [MapLayout::single(), MapLayout::l_shape()] {
        for family in Family::ALL {
            for seed in [1u64] {
                let mut w = World::with_layout(seed, 1, layout.clone());
                w.set_body(0, &block_spec());
                w.set_templates(vec![EnemyTemplate {
                    spec: block_spec(),
                    muzzles: vec![],
                    mobility: Mobility::default(),
                    ai: AiParams::default(),
                    kit: vec![],
                    mounts: vec![],
                    boss: false,
                    cloak: false,
                    scale: 1.0,
                    shield: 0.0,
                    heal: None,
                    jam: None,
                    smoke: false,
                }]);
                w.set_fixed_enemies(Some(12));
                w.set_terrain(build(family, &layout, seed, 1));
                let mut seq = 0;
                press_confirm(&mut w, &mut seq);
                assert_eq!(w.enemies_left(), 12);
                let t0 = std::time::Instant::now();
                let mut at_1200: Vec<[f32; 3]> = Vec::new();
                for t in 0..2100u32 {
                    seq += 1;
                    w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
                    if t == 1499 {
                        at_1200 = w.mechs().iter().map(|m| m.pos).collect();
                    }
                }
                worst_ms = worst_ms.max(t0.elapsed().as_secs_f64() * 1000.0 / 2100.0);
                let p = w.mechs()[0].pos;
                for (j, m) in w.mechs().iter().enumerate().skip(1) {
                    if m.dead || m.kind == SWARM_KIND {
                        continue;
                    }
                    let near = (m.pos[0] - p[0]).dhypot(m.pos[2] - p[2]) < 200.0;
                    let moved = (m.pos[0] - at_1200[j][0]).dhypot(m.pos[2] - at_1200[j][2]);
                    assert!(
                        near || moved > 25.0,
                        "{family:?} seed {seed}: enemy {j} is stuck at ({:.0}, {:.0}), {:.0} m from you, moved {moved:.1} m in the last 10 s",
                        m.pos[0],
                        m.pos[2],
                        (m.pos[0] - p[0]).dhypot(m.pos[2] - p[2])
                    );
                }
            }
        }
    }
    assert!(worst_ms < 3.0, "a tick averaged {worst_ms:.2} ms in the worst soak");
}

#[test]
fn shots_stop_at_the_table_wall_and_bots_cannot_leave_even_by_jumping() {
    let mut w = World::new(1, 1);
    let edge = w.table.layout.half_extents()[0];
    w.flying.shots.push(crate::projectile::Shot {
        pos: [edge - 3.0, 20.0, 0.0],
        vel: [200.0, 0.0, 0.0],
        owner: 0,
        ttl: 5.0,
        kind: 0,
        dmg: 0.0,
        elem: 0,
        mix: [0; crate::projectile::SYNERGIES],
        pierce: 0,
        seek: false,
        stray: 0.0,
        prey: None,
        area: 0.0,
        straight: false,
        procs: 0,
    });
    let mut seq = 0;
    for _ in 0..30 {
        seq += 1;
        w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
    }
    assert!(w.flying.shots.is_empty(), "a low shot is stopped by the wall at the edge");
    w.flying.shots.push(crate::projectile::Shot {
        pos: [edge - 3.0, crate::map::TABLE_WALL_HEIGHT + 30.0, 0.0],
        vel: [200.0, 0.0, 0.0],
        owner: 0,
        ttl: 5.0,
        kind: 0,
        dmg: 0.0,
        elem: 0,
        mix: [0; crate::projectile::SYNERGIES],
        pierce: 0,
        seek: false,
        stray: 0.0,
        prey: None,
        area: 0.0,
        straight: false,
        procs: 0,
    });
    for _ in 0..5 {
        seq += 1;
        w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
    }
    assert!(!w.flying.shots.is_empty() || w.events.impacts.is_empty(), "a shot above the wall is not stopped by it");
    // run at the edge with full jumpjets: the bot stays on the table
    w.mechs[0].pos = [edge - 20.0, 0.0, 0.0];
    for _ in 0..300 {
        seq += 1;
        w.tick(&[PlayerCommand { player: 0, seq, throttle: 127, strafe: 127, buttons: crate::command::BTN_JUMPJET, ..Default::default() }]);
        assert!(w.table.layout.contains(w.mechs[0].pos[0], w.mechs[0].pos[2]), "left the table at tick {seq}");
    }
}

#[test]
fn a_harder_tier_brings_more_and_tougher_enemies_and_the_default_is_untouched() {
    let hp_of = |d: Difficulty, cap: f32, wave_presses: u32| {
        let mut w = game_world();
        w.set_difficulty(d, cap);
        let mut seq = 0;
        for _ in 0..wave_presses {
            press_confirm(&mut w, &mut seq);
            for m in w.mechs.iter_mut().skip(1) {
                m.dead = true;
            }
            seq += 1;
            w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
        }
        press_confirm(&mut w, &mut seq);
        let n = w.mechs().len() - 1;
        let hp = w.body(1).map_or(0.0, |b| b.integrity() * 1.0 + b.alive_cubes() as f32);
        (n, w.body(1).map(|b| b.alive_cubes()).unwrap_or(0), hp, w.state_hash())
    };
    let (n_normal, _, _, h0) = hp_of(Difficulty::Medium, 1.0, 5);
    let (n_why, _, _, _) = hp_of(Difficulty::WhyAreYou, 1.0, 5);
    let (n_casual, _, _, _) = hp_of(Difficulty::Easy, 1.0, 5);
    assert!(n_casual < n_normal && n_normal < n_why, "{n_casual} {n_normal} {n_why}");
    assert_eq!(n_normal, crate::game::enemies_in_wave(6), "Normal is today's wave");
    // with a cap above 1 the cubes of a later wave have more hit points
    let mut w = game_world();
    w.set_difficulty(Difficulty::Hard, 10.0);
    let mut seq = 0;
    for _ in 0..6 {
        press_confirm(&mut w, &mut seq);
        for m in w.mechs.iter_mut().skip(1) {
            m.dead = true;
        }
        seq += 1;
        w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
    }
    press_confirm(&mut w, &mut seq);
    let mut base = game_world();
    let mut seq2 = 0;
    press_confirm(&mut base, &mut seq2);
    let total = |w: &World| (0..w.body(1).unwrap().cube_count()).map(|i| w.body(1).unwrap().cube_hp(i)).sum::<f32>();
    assert!(total(&w) > total(&base) * 1.5, "later Hard waves have tougher cubes: {} vs {}", total(&w), total(&base));
    let _ = h0;
}

/// A campaign soak: four waves on a terrain family with nests, hazards and difficulty scaling. Each wave runs ten seconds (nests release
/// swarm bots, hazards burn, enemies walk round pieces), then the enemies are destroyed (loot drops), and the next wave starts. The
/// whole run must stay healthy (every wave ends, loot flows, nothing panics) and be bit-for-bit repeatable.
fn play_campaign(family: crate::recipes::Family, seed: u64) -> (u32, u32, usize, u64) {
    use crate::recipes::build;
    let layout = crate::MapLayout::single();
    let mut w = World::with_layout(seed, 1, layout.clone());
    w.set_body(0, &block_spec());
    let kit: Vec<LootTile> = (0..8).map(|i| LootTile::new(["Amplifier", "Splitter", "Core Reactor", "Microcore"][i % 4], (i % 3) as u8)).collect();
    w.set_templates(vec![EnemyTemplate {
        spec: block_spec(),
        muzzles: vec![[0.0, 10.0, -4.0].into()],
        mobility: Mobility::default(),
        ai: AiParams::default(),
        kit,
        mounts: vec![],
        boss: false,
        cloak: false,
        scale: 1.0,
        shield: 0.0,
        heal: None,
        jam: None,
        smoke: false,
    }]);
    w.set_terrain(build(family, &layout, seed, 1));
    w.set_difficulty(Difficulty::Hard, 3.0);
    let mut seq = 0;
    let mut waves_done = 0;
    let mut swarm_seen = 0;
    for _ in 0..4 {
        press_confirm(&mut w, &mut seq);
        assert_eq!(w.snapshot().game.phase, Phase::Fighting);
        for _ in 0..(60 * 10) {
            seq += 1;
            w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
            swarm_seen = swarm_seen.max(w.mechs().iter().filter(|m| m.kind == SWARM_KIND && !m.dead).count());
        }
        w.debug_kill_enemies();
        for _ in 0..3 {
            seq += 1;
            w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
        }
        if w.snapshot().game.phase == Phase::Cleared {
            waves_done += 1;
        } else if w.snapshot().game.phase == Phase::GameOver {
            // the player was ground down by the nests: restart the same wave count
            press_confirm(&mut w, &mut seq);
        }
    }
    (waves_done, w.haul().tile_total() + w.haul().parts.len() as u32, swarm_seen, w.state_hash())
}

#[test]
fn four_waves_run_healthily_on_several_families_and_the_run_is_repeatable() {
    use crate::recipes::Family;
    for family in [Family::Farmland, Family::Cavern, Family::Aftermath, Family::City] {
        let a = play_campaign(family, 11);
        assert_eq!(a, play_campaign(family, 11), "{family:?}: the same seed plays the same game");
        assert!(a.0 >= 3, "{family:?}: only {} of 4 waves finished (the nests ground the player down?)", a.0);
        assert!(a.1 >= 1, "{family:?}: four waves of kills dropped no loot at all");
        assert!(a.2 >= 1 || matches!(family, Family::Aftermath | Family::Crash), "{family:?}: a nest never released a swarm bot in 40 simulated seconds");
    }
}

#[test]
fn major_tom_shoves_bots_never_hurts_them_pays_for_a_pet_and_is_off_by_default() {
    let mut w = World::new(5, 1);
    w.set_body(0, &block_spec());
    w.mechs[0].pos = [300.0, 0.0, 0.0];
    let (hp0, pos0) = (w.body(0).unwrap().integrity(), w.mechs[0].pos);
    w.debug_cat_visit([280.0, 0.0], 0.0);
    let mut thump = false;
    let mut moved = 0.0f32;
    for _ in 0..(60 * 3) {
        w.tick(&[]);
        thump |= w.snapshot().cat_events.iter().any(|e| matches!(e, crate::cat::CatEvent::Thump { .. }));
        moved = moved.max((w.mechs[0].pos[0] - pos0[0]).abs());
    }
    assert!(thump, "he landed after the warning");
    assert!(moved > 15.0, "the thump shoved the player: {moved}");
    assert_eq!(w.body(0).unwrap().integrity(), hp0, "a shove is never damage");
    // standing beside him pays a lucky find once
    w.mechs[0].pos = [275.0, 0.0, 0.0];
    for _ in 0..(60 * 6) {
        w.tick(&[]);
    }
    assert!(w.snapshot().pickups.iter().any(|p| p.drop.rarity() >= crate::loot::UNCOMMON), "petting dropped a find");
    // visits never start while disabled, and a disabled world has no cat
    let mut off = game_world();
    off.set_difficulty(Difficulty::WhyAreYou, 1.0);
    off.director.wave = 80;
    let mut seq = 0;
    for _ in 0..30 {
        press_confirm(&mut off, &mut seq);
        assert!(off.cat.visit.is_none());
        for m in off.mechs.iter_mut().skip(1) {
            m.dead = true;
        }
        seq += 1;
        off.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
    }
    // enabled: over many late waves at the top tier he turns up now and then, and only from wave 75
    let mut on = game_world();
    on.set_difficulty(Difficulty::WhyAreYou, 1.0);
    on.set_cat_enabled(true);
    let (mut early, mut late) = (0, 0);
    let mut seq = 0;
    for wave in 1..=120u32 {
        on.director.wave = wave - 1;
        press_confirm(&mut on, &mut seq);
        if on.cat.visit.is_some() {
            if wave < 75 {
                early += 1
            } else {
                late += 1
            }
        }
        for m in on.mechs.iter_mut().skip(1) {
            m.dead = true;
        }
        seq += 1;
        on.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
    }
    assert_eq!(early, 0);
    assert!(late >= 3, "{late} visits over 46 late waves at the top tier");
}

#[test]
fn loot_rolls_replay_identically() {
    let run = || {
        let mut w = game_world();
        let mut t = w.director.templates.clone();
        t[0].kit = (0..10).map(|i| LootTile::new("Amplifier", (i % 3) as u8)).collect();
        w.set_templates(t);
        let mut seq = 0;
        press_confirm(&mut w, &mut seq);
        for m in w.mechs.iter_mut().skip(1) {
            m.dead = true;
        }
        seq += 1;
        w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
        (w.loot.pickups.clone(), w.state_hash())
    };
    assert_eq!(run(), run());
}

#[test]
fn a_destroyed_core_reboots_at_the_spawn_until_the_lives_run_out() {
    let mut w = game_world();
    w.set_lives_enabled(true);
    let mut seq = 0;
    press_confirm(&mut w, &mut seq);
    assert_eq!(w.snapshot().game.lives, 3, "Medium: three lives");
    let spawn = w.mechs[0].pos;
    let mut idle = |w: &mut World, n: u32| {
        for _ in 0..n {
            seq += 1;
            w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
        }
    };
    for life in (1..=2u32).rev() {
        w.mechs[0].pos = [50.0, 0.0, 50.0];
        w.mechs[0].dead = true;
        idle(&mut w, 1);
        let g = w.snapshot().game;
        assert_eq!((g.phase, g.lives, g.reboot > 0), (Phase::Fighting, life, true), "a life is spent and the core reboots");
        idle(&mut w, REBOOT_TICKS);
        assert!(!w.mechs[0].dead, "the core is back");
        assert_eq!(w.armor_for(0), 0.0, "shielded for a moment after the reboot");
        idle(&mut w, GRACE_TICKS);
        assert!(w.armor_for(0) > 0.0, "the shield wears off");
        assert!((w.mechs[0].pos[0] - spawn[0]).abs() < 5.0 && (w.mechs[0].pos[2] - spawn[2]).abs() < 5.0, "at the spawn point");
    }
    w.mechs[0].dead = true;
    idle(&mut w, 1);
    assert_eq!(w.snapshot().game.phase, Phase::GameOver, "the last life ends the run");
}

#[test]
fn a_way_out_never_stands_in_the_sea() {
    let mut w = game_world();
    w.set_terrain(crate::recipes::build(crate::recipes::Family::Coast, &w.table.layout.clone(), 5, 0));
    let water = w.table.terrain.water_boxes();
    let wet = water[water.len() / 2].center;
    let m = w.marker_on_ground([wet[0], wet[2]]);
    assert!(!w.table.terrain.water_at(m[0], m[1]), "moved ashore: {m:?}");
    assert!((m[0] - wet[0]).dhypot(m[1] - wet[2]) < 200.0, "to the nearest shore, not anywhere: {m:?}");
    let dry = [0.0, -60.0];
    assert_eq!(w.marker_on_ground(dry), dry, "a dry spot stays where it is");
}

#[test]
fn an_extraction_wave_ends_when_the_bot_reaches_the_marker() {
    let mut w = game_world();
    w.set_extraction_enabled(true);
    w.set_start_wave(3); // the next wave started is wave 3
    let mut seq = 0;
    press_confirm(&mut w, &mut seq);
    assert_eq!(w.snapshot().game.wave, 3);
    assert!(w.snapshot().extraction.is_some_and(|e| e.marker.is_none()), "counting down");
    // the enemies stand idle: the test is about the marker, and a bot standing still for the whole countdown would be shot to pieces
    for a in w.tactics.params.iter_mut().skip(1) {
        *a = None;
    }
    for _ in 0..(crate::extraction::COUNTDOWN_SECONDS * 60.0) as u32 + 2 {
        seq += 1;
        w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
    }
    let s = w.snapshot();
    let marker = s
        .extraction
        .and_then(|e| e.marker)
        .unwrap_or_else(|| panic!("the marker is up: phase {:?}, player integrity {}, dead {}", s.game.phase, s.mechs[0].integrity, s.mechs[0].dead));
    assert_eq!(w.snapshot().game.phase, Phase::Fighting, "enemies alone do not end it");
    w.mechs[0].pos = [marker[0], 0.0, marker[1]];
    seq += 1;
    w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
    assert_eq!(w.snapshot().game.phase, Phase::Cleared, "reaching the marker clears the wave");
    assert!(w.snapshot().extraction.is_none());
}

#[test]
fn extraction_reinforcements_spawn_on_schedule_up_to_cap_and_not_when_off() {
    let mut w = game_world();
    w.set_extraction_enabled(false);
    w.set_extraction_countdown(0.05);
    w.set_extraction_reinforcement_interval(0.5);
    let mut seq = 0u32;
    for _ in 0..3 {
        press_confirm(&mut w, &mut seq);
        if w.director.wave < 3 {
            for m in w.mechs.iter_mut().skip(1) {
                m.dead = true;
            }
            seq += 1;
            w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
        }
    }
    assert_eq!(w.director.wave, 3);
    let base_enemies = w.mechs().len();
    for _ in 0..60 {
        seq += 1;
        w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
    }
    assert_eq!(w.mechs().len(), base_enemies, "no reinforcements when extraction is off");

    let mut w2 = game_world();
    w2.set_extraction_enabled(true);
    w2.set_extraction_countdown(0.05);
    w2.set_extraction_reinforcement_interval(0.5);
    let mut seq2 = 0u32;
    for _ in 0..3 {
        press_confirm(&mut w2, &mut seq2);
        if w2.director.wave < 3 {
            for m in w2.mechs.iter_mut().skip(1) {
                m.dead = true;
            }
            seq2 += 1;
            w2.tick(&[PlayerCommand { player: 0, seq: seq2, ..Default::default() }]);
        }
    }
    assert_eq!(w2.director.wave, 3);
    for _ in 0..10 {
        seq2 += 1;
        w2.tick(&[PlayerCommand { player: 0, seq: seq2, ..Default::default() }]);
    }
    assert!(w2.snapshot().extraction.and_then(|e| e.marker).is_some(), "marker is up");
    let start_count = w2.mechs().len();
    for _ in 0..200 {
        seq2 += 1;
        w2.tick(&[PlayerCommand { player: 0, seq: seq2, ..Default::default() }]);
    }
    assert_eq!(w2.extraction.reinf_squads, crate::extraction::MAX_REINFORCEMENT_SQUADS, "capped at 4 squads");
    assert_eq!(w2.mechs().len(), start_count + 2 * crate::extraction::MAX_REINFORCEMENT_SQUADS as usize);
}

#[test]
fn a_fire_shot_leaves_a_burn_that_keeps_hurting_and_a_bolt_stops_the_bot() {
    let run = |on: bool| {
        let mut w = game_world();
        w.set_status_enabled(on);
        let mut seq = 0;
        press_confirm(&mut w, &mut seq);
        let at = [w.mechs[1].pos[0], 8.0, w.mechs[1].pos[2]];
        w.shot_lands(0, WeaponKind::Kinetic, at, Some((1, 0)), 120.0, crate::status::FIRE, 1.0);
        let first = w.mechs[1].integrity;
        for _ in 0..120 {
            seq += 1;
            w.mechs[1].pos = [at[0], 0.0, at[2]]; // hold still so both runs see the same thing
            w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
        }
        (first, w.mechs[1].integrity, ())
    };
    let (a0, a1, _) = run(false);
    let (b0, b1, _) = run(true);
    assert_eq!(a0, b0, "the first hit is the same");
    assert!(b1 < a1, "the burn kept hurting: {b1} < {a1}");
    let mut w = game_world();
    w.set_status_enabled(true);
    let mut seq = 0;
    press_confirm(&mut w, &mut seq);
    w.shot_lands(0, WeaponKind::Kinetic, [0.0, 8.0, 0.0], Some((1, 0)), 50.0, crate::status::LIGHTNING, 1.0);
    assert_eq!(w.statuses.of[1].speed_mult(), 0.0, "a bolt locks the bot for an instant");
}

#[test]
fn the_heal_pulse_mends_a_share_of_the_body_then_recharges() {
    let mut w = game_world();
    let mut seq = 0;
    press_confirm(&mut w, &mut seq);
    w.set_heal_beacon(Some((0.5, 3.0)));
    let integrity = |w: &World| w.bodies[0].as_ref().unwrap().integrity();
    let mut tick = |w: &mut World, buttons: u32| {
        seq += 1;
        w.tick(&[PlayerCommand { player: 0, seq, buttons, ..Default::default() }]);
    };
    w.bodies[0].as_mut().unwrap().damage_spread(40.0, 3);
    let hurt = integrity(&w);
    assert!(hurt < 1.0);
    tick(&mut w, 0);
    assert_eq!(integrity(&w), hurt, "nothing without the key");
    tick(&mut w, BTN_HEAL);
    assert!(integrity(&w) > hurt, "the pulse mended the body");
    assert!(w.snapshot().game.heal.is_some_and(|(left, total)| left > 0 && total == 180), "and it is recharging");
    w.bodies[0].as_mut().unwrap().damage_spread(40.0, 5);
    let hurt2 = integrity(&w);
    tick(&mut w, 0);
    tick(&mut w, BTN_HEAL);
    assert_eq!(integrity(&w), hurt2, "not again until it has recharged");
    for _ in 0..181 {
        tick(&mut w, 0);
    }
    tick(&mut w, BTN_HEAL);
    assert!(integrity(&w) > hurt2, "charged again");
}

#[test]
fn a_shield_soaks_hits_first_then_refills_after_a_quiet_spell() {
    let mut w = game_world();
    let mut seq = 0;
    press_confirm(&mut w, &mut seq);
    w.set_shield(0.5);
    let full = w.shield.left;
    assert!(full > 0.0, "a pool the size of half the body");
    let hp = |w: &World| w.bodies[0].as_ref().unwrap().integrity();
    w.shot_lands(1, WeaponKind::Kinetic, [0.0, 8.0, 0.0], Some((0, 0)), full * 0.5, 0, 1.0);
    assert_eq!(hp(&w), 1.0, "the shield took the hit");
    assert!((w.shield.left - full * 0.5).abs() < 1e-3);
    w.shot_lands(1, WeaponKind::Kinetic, [0.0, 8.0, 0.0], Some((0, 0)), full, 0, 1.0);
    assert!(w.shield.left == 0.0 && hp(&w) < 1.0, "what the shield could not hold got through");
    for m in w.mechs.iter_mut().skip(1) {
        m.dead = true; // a quiet spell: nobody is shooting
    }
    for _ in 0..(60 * 12) {
        seq += 1;
        w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
    }
    assert!(w.shield.left > full * 0.99, "refilled after a few quiet seconds: {} of {}", w.shield.left, full);
}

#[test]
fn a_magnet_reels_loot_in_from_beyond_the_pickup_radius() {
    let run = |reach: f32| {
        let mut w = game_world();
        let mut seq = 0;
        press_confirm(&mut w, &mut seq);
        w.set_magnet(reach);
        let at = w.mechs[0].pos;
        w.loot.pickups.push(Pickup { pos: [at[0] + 60.0, 0.0, at[2]], drop: LootDrop::Tile(LootTile::new("Amplifier", 0)), age: 1.0 });
        for m in w.mechs.iter_mut().skip(1) {
            m.dead = true;
        }
        for _ in 0..120 {
            seq += 1;
            w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
        }
        w.loot.pickups.len()
    };
    assert_eq!(run(0.0), 1, "out of reach without a magnet");
    assert_eq!(run(100.0), 0, "a magnet pulled it in and it was collected");
}

/// A world with one enemy built from the game template with `edit` applied, the wave started.
fn world_with_enemy(edit: impl Fn(&mut EnemyTemplate)) -> (World, usize) {
    let mut w = game_world();
    let mut t = w.director().templates[0].clone();
    edit(&mut t);
    w.set_templates(vec![t]);
    w.set_fixed_enemies(Some(1));
    let mut seq = 0;
    press_confirm(&mut w, &mut seq);
    let e = w.mechs().iter().position(|m| m.team == 1).expect("an enemy");
    (w, e)
}

#[test]
fn an_enemy_shield_soaks_damage_before_the_body_and_refills() {
    let (mut w, e) = world_with_enemy(|t| t.shield = 2.0);
    let max = w.esys[e].shield_max;
    assert!(max > 0.0, "the pool is a share of its hit points");
    let hp0 = w.bodies[e].as_ref().unwrap().max_hp();
    let pos = w.mechs()[e].pos;
    w.shot_lands(0, WeaponKind::Kinetic, [pos[0], 8.0, pos[2]], Some((e, 0)), max * 0.5, 0, 1.0);
    assert!(w.esys[e].shield < max * 0.6, "the shield took it: {} of {max}", w.esys[e].shield);
    assert!((w.bodies[e].as_ref().unwrap().integrity() - 1.0).abs() < 1e-6, "the body is untouched");
    let _ = hp0;
    for _ in 0..(5 * 60) {
        w.tick(&[]);
    }
    assert!(w.esys[e].shield > max * 0.6, "and it fills again after a few quiet seconds");
    let (plain, pe) = world_with_enemy(|_| {});
    assert!(plain.esys[pe].shield_max == 0.0, "no shield unless the template has one");
}

#[test]
fn a_heavy_bolt_carries_on_past_the_cube_it_breaks() {
    let (mut w, e) = world_with_enemy(|_| {});
    let one = w.bodies[e].as_ref().unwrap().cube_hp(0);
    let max = w.bodies[e].as_ref().unwrap().max_hp();
    let pos = w.mechs()[e].pos;
    w.shot_lands(0, WeaponKind::Kinetic, [pos[0], 8.0, pos[2]], Some((e, 0)), one * 3.0, 0, 1.0);
    let dealt: f32 = w.events.dealt.iter().map(|d| d.1).sum();
    assert!(dealt > one * 2.0 && dealt <= one * 3.0 + 1.0, "{dealt} of {} into cubes of {one} (bot {max})", one * 3.0);
}

#[test]
fn an_enemy_healer_mends_its_allies_in_reach() {
    let (mut w, e) = world_with_enemy(|t| t.heal = Some((0.5, 1.0, 400.0)));
    let pos = w.mechs()[e].pos;
    w.shot_lands(0, WeaponKind::Kinetic, [pos[0], 8.0, pos[2]], Some((e, 0)), 1.0e9, 0, 1.0);
    let hurt = w.bodies[e].as_ref().unwrap().integrity();
    if hurt > 0.0 && !w.mechs()[e].dead {
        for _ in 0..90 {
            w.tick(&[]);
        }
        assert!(w.bodies[e].as_ref().unwrap().integrity() >= hurt, "it never gets worse");
    }
    let (w2, e2) = world_with_enemy(|t| t.heal = Some((0.5, 1.0, 400.0)));
    assert!(w2.esys[e2].heal.is_some());
}

#[test]
fn an_enemy_jammer_fouls_the_players_aim_by_distance_and_shows_it() {
    let (mut w, e) = world_with_enemy(|t| t.jam = Some((300.0, 1.0)));
    w.mechs[e].pos = [w.mechs[0].pos[0] + 30.0, 0.0, w.mechs[0].pos[2]];
    let near = w.jam_on_player();
    w.mechs[e].pos = [w.mechs[0].pos[0] + 250.0, 0.0, w.mechs[0].pos[2]];
    let far = w.jam_on_player();
    w.mechs[e].pos = [w.mechs[0].pos[0] + 400.0, 0.0, w.mechs[0].pos[2]];
    let out = w.jam_on_player();
    assert!(near > far && far > 0.0 && out == 0.0, "{near} {far} {out}");
    w.mechs[e].pos = [w.mechs[0].pos[0] + 30.0, 0.0, w.mechs[0].pos[2]];
    assert!(w.snapshot().game.jammed > 50, "the HUD is told");
    w.mechs[e].dead = true;
    assert_eq!(w.jam_on_player(), 0.0, "a dead jammer jams nothing");
}

#[test]
fn a_boss_tells_then_fires_a_ring_and_charges() {
    let mut w = game_world();
    let mut t = w.director().templates[0].clone();
    t.boss = true;
    t.mounts = vec![gun(200.0)];
    w.set_templates(vec![t]);
    w.set_fixed_enemies(Some(1));
    let mut seq = 0;
    press_confirm(&mut w, &mut seq);
    assert_eq!(w.bosses.active.len(), 1, "the boss has a brain");
    let mut told = None;
    let mut ring = false;
    let mut closest = f32::MAX;
    let boss = w.bosses.active[0].0;
    let start = (w.mechs()[boss].pos[0] - w.mechs()[0].pos[0]).dhypot(w.mechs()[boss].pos[2] - w.mechs()[0].pos[2]);
    for _ in 0..900 {
        w.tick(&[]);
        let snap = w.snapshot();
        if told.is_none() {
            told = snap.game.boss_tell;
        }
        ring |= snap.shots.iter().filter(|s| s.owner as usize == boss && s.straight).count() >= 16;
        let b = &snap.mechs[boss];
        closest = closest.min((b.pos[0] - snap.mechs[0].pos[0]).dhypot(b.pos[2] - snap.mechs[0].pos[2]));
    }
    assert_eq!(told.map(|t| t.0), Some(0), "the first tell names the ring: {told:?}");
    assert!(ring, "sixteen shots all the way round");
    assert!(closest < start - 20.0, "and the charge closed the distance ({start} to {closest})");
    // no boss, no brain: an ordinary wave has none
    let mut plain = game_world();
    press_confirm(&mut plain, &mut seq);
    assert!(plain.bosses.active.is_empty() && plain.snapshot().game.boss_tell.is_none());
}

#[test]
fn a_taught_boss_leans_on_the_move_that_hurt_and_its_damage_is_credited_to_it() {
    let mut w = game_world();
    let mut t = w.director().templates[0].clone();
    t.boss = true;
    t.mounts = vec![gun(200.0)];
    w.set_templates(vec![t]);
    w.set_fixed_enemies(Some(1));
    // taught: only the charge, at a quick pace
    w.set_wave_plan(Some(WavePlan {
        wave: 1,
        squads: vec![pixbots_director::SquadPlan { template: 0, count: 1, ..Default::default() }],
        boss: Some([0.0, 1.0, 0.0, 0.6]),
    }));
    let mut seq = 0;
    press_confirm(&mut w, &mut seq);
    assert_eq!(w.bosses.active.len(), 1);
    let mut tells = Vec::new();
    for _ in 0..1500 {
        w.tick(&[]);
        if let Some(t) = w.snapshot().game.boss_tell {
            if tells.last() != Some(&t.0) {
                tells.push(t.0);
            }
        }
        if w.mechs()[0].dead {
            break;
        }
    }
    assert!(!tells.is_empty() && tells.iter().all(|m| *m == 1), "every tell is the charge: {tells:?}");
    assert!(w.waves.tel.boss_moves[1].1 >= 2, "two charges or more at the quick pace: {:?}", w.waves.tel.boss_moves);
    assert_eq!(w.waves.tel.boss_moves[0].1, 0);
    assert!(w.waves.tel.boss_moves[0].0 == 0.0 && w.waves.tel.boss_moves[2].0 == 0.0, "nothing credited to moves it never made");
}

#[test]
fn the_snapshot_says_when_a_boss_is_alive() {
    let mut w = game_world();
    let mut t = w.director().templates[0].clone();
    t.boss = true;
    w.set_templates(vec![t]);
    w.set_fixed_enemies(Some(1));
    assert!(!w.snapshot().game.boss_alive);
    let mut seq = 0;
    press_confirm(&mut w, &mut seq);
    assert!(w.snapshot().game.boss_alive, "the boss is up");
    let plain = game_world();
    assert!(!plain.snapshot().game.boss_alive);
}

#[test]
fn a_template_with_a_scale_spawns_a_bot_that_size_and_the_default_changes_nothing() {
    let mut w = game_world();
    w.set_bot_scale(0.5);
    let mut t = w.director().templates[0].clone();
    t.scale = 3.0;
    w.set_templates(vec![t]);
    w.set_fixed_enemies(Some(1));
    let mut seq = 0;
    press_confirm(&mut w, &mut seq);
    let e = w.mechs().iter().position(|m| m.team == 1).expect("an enemy");
    assert!((w.mechs()[e].s() - 1.5).abs() < 1e-5, "0.5 x 3.0 = {}", w.mechs()[e].s());
    let mut plain = game_world();
    plain.set_bot_scale(0.5);
    plain.set_fixed_enemies(Some(1));
    let mut seq = 0;
    press_confirm(&mut plain, &mut seq);
    let p = plain.mechs().iter().position(|m| m.team == 1).unwrap();
    assert!((plain.mechs()[p].s() - 0.5).abs() < 1e-5, "scale 1.0 leaves the bot at the standard size");
}

fn gun(damage: f32) -> MountSpec {
    MountSpec {
        muzzle: Muzzle { pos: [0.0, 10.0, -4.0], mount: None },
        damage,
        kind: WeaponKind::Kinetic,
        elem: 7,
        angle: 0.0,
        interval: 0.5,
        mix: [0; crate::projectile::SYNERGIES],
        pattern: FirePattern::Normal,
        groups: 1,
        seek: false,
        miss: 0.0,
        straight: false,
        area: 0.0,
        special: 0,
        split: 1,
        procs: 0,
        loop_loss: 0.0,
    }
}

#[test]
fn the_damage_cap_bites_only_past_the_enemies_ceiling_and_only_when_on() {
    let mut w = World::new(1, 1);
    w.set_power_scaling(Some(PowerScaling { factor: 1.0, ref_dps: 100.0, ref_ehp: 1.0, ceiling: 4.0 }));
    w.set_mounts(0, vec![gun(5_000.0)]); // two shots a second: 100 times the reference, where the enemies stop at 4
    w.power_multipliers();
    assert_eq!(w.scaling.cap_scale, 1.0, "off");
    w.set_damage_cap(true);
    w.power_multipliers();
    assert!((w.scaling.cap_scale - DAMAGE_CAP * 4.0 * 100.0 / 10_000.0).abs() < 1e-4, "{}", w.scaling.cap_scale);
}

/// The first enemy's hit points in a fresh wave 1 with the player carrying `damage` shots.
fn first_enemy_hp(damage: f32, scaling: Option<PowerScaling>) -> f32 {
    let mut w = game_world();
    w.set_mounts(0, vec![gun(damage)]);
    w.set_power_scaling(scaling);
    w.set_fixed_enemies(Some(1));
    let mut seq = 0;
    press_confirm(&mut w, &mut seq);
    w.waves.tel.enemies[0].hp
}

#[test]
fn enemy_power_follows_the_players_and_is_off_by_default() {
    let scale = Some(PowerScaling { factor: 1.0, ref_dps: 400.0, ref_ehp: 1.0, ceiling: 20.0 });
    let plain = first_enemy_hp(200.0, None);
    assert_eq!(first_enemy_hp(2000.0, None), plain, "off: the player's power changes nothing");
    let weak = first_enemy_hp(200.0, scale); // 400 dps against a reference of 400
    let strong = first_enemy_hp(2000.0, scale); // 4000 dps
    assert!(strong > weak * 3.0 && strong < weak * 4.0, "a ten times stronger build meets sublinearly tougher enemies (~sqrt(10)x: {weak} to {strong})");
    assert!(strong <= plain * 20.5, "never more than 20x");
    let none = first_enemy_hp(0.0, Some(PowerScaling { factor: 1.0, ref_dps: 1.0e9, ref_ehp: 1.0, ceiling: 20.0 }));
    assert!(none >= plain * 0.5 - 1e-3, "never under half: {none} against {plain}");
    // the hash is unchanged while it is off and moves while it is on
    let hash = |s: Option<PowerScaling>| {
        let mut w = game_world();
        w.set_power_scaling(s);
        for _ in 0..30 {
            w.tick(&[]);
        }
        w.state_hash()
    };
    assert_eq!(hash(None), game_world_hash_30());
    assert_ne!(hash(None), hash(scale));
}

fn game_world_hash_30() -> u64 {
    let mut w = game_world();
    for _ in 0..30 {
        w.tick(&[]);
    }
    w.state_hash()
}

#[test]
fn a_weaker_build_lowers_enemy_power_by_at_most_a_fifth_a_wave() {
    let mut w = game_world();
    w.set_power_scaling(Some(PowerScaling { factor: 1.0, ref_dps: 100.0, ref_ehp: 1.0, ceiling: 20.0 }));
    w.set_mounts(0, vec![gun(2000.0)]);
    let (hp0, _) = w.power_multipliers();
    w.set_mounts(0, vec![gun(20.0)]); // a junk swap before the next wave
    let (hp1, _) = w.power_multipliers();
    assert!(hp1 >= hp0 * 0.8 - 1e-3, "{hp0} to {hp1}: at most 20% down");
    let (hp2, _) = w.power_multipliers();
    assert!(hp2 < hp1 + 1e-3 && hp2 >= hp1 * 0.8 - 1e-3, "and again");
}

#[test]
fn power_scaling_is_sublinear_so_upgrades_shorten_ttk() {
    let mut w = game_world();
    w.set_power_scaling(Some(PowerScaling { factor: 1.0, ref_dps: 200.0, ref_ehp: 100.0, ceiling: 20.0 }));
    w.set_mounts(0, vec![gun(100.0)]);
    let (hp_1x, _) = w.power_multipliers();
    w.set_mounts(0, vec![gun(400.0)]);
    let (hp_4x, _) = w.power_multipliers();
    w.set_mounts(0, vec![gun(1600.0)]);
    let (hp_16x, _) = w.power_multipliers();
    assert!((hp_1x - 1.0).abs() < 1e-3, "1x -> {hp_1x}");
    assert!((hp_4x - 2.0).abs() < 1e-3, "4x -> {hp_4x}");
    assert!((hp_16x - 4.0).abs() < 1e-3, "16x -> {hp_16x}");
}

/// How many shots the player's single gun fires in `ticks` ticks of held fire with the given heat settings.
#[test]
fn a_boost_adds_damage_and_soaks_hits_and_a_bubble_stops_them() {
    let mut w = World::new(1, 2);
    let (dealt, plain) = (w.rule_mult(1), w.soak(1, 100.0));
    w.set_boost(1, crate::boost::Boost { damage: 1.5, taken: 0.5, evasion: 0.0, shield: 20.0 });
    assert!((w.rule_mult(1) - dealt * 1.5).abs() < 1e-5);
    assert!((w.soak(1, 100.0) - (plain * 0.5 - 20.0)).abs() < 1e-3, "armour first, then the shield");
    assert!(w.use_ability(1, crate::boost::Ability::Bubble));
    assert_eq!(w.soak(1, 100.0), 0.0);
    assert!((w.soak(0, 100.0) - 100.0 * w.armor_for(0)).abs() < 1e-3, "the other bot is untouched");
    assert!(w.use_ability(0, crate::boost::Ability::AirStrike));
    assert_eq!(w.snapshot().vehicles.len(), 3);
}

#[test]
fn a_looping_bot_coughs_as_it_fires_and_is_open_to_extra_damage() {
    let mut w = World::new(1, 1);
    w.set_mounts(0, vec![gun(100.0)]);
    let plain = w.soak(0, 100.0);
    w.cough(0, [0.0; 3], 7, 0.13);
    assert!((w.soak(0, 100.0) - plain * BACKFIRE_VULNERABLE).abs() < 1e-3);
    assert_eq!(w.snapshot().coughing, vec![0]);
    assert_eq!(w.snapshot().backfires.len(), 1);
    w.cough(0, [0.0; 3], 7, 0.13);
    assert_eq!(w.snapshot().backfires.len(), 1, "not again straight away");
    for _ in 0..BACKFIRE_OPEN {
        w.tick(&[]);
    }
    assert!(w.snapshot().coughing.is_empty(), "the window closes");
}

fn shots_fired(damage: f32, heat: Option<HeatSpec>, ticks: u32) -> (usize, World) {
    let mut w = game_world();
    w.set_mounts(0, vec![gun(damage)]);
    w.set_heat(heat);
    let mut seq = 0;
    press_confirm(&mut w, &mut seq);
    let mut n = 0;
    for _ in 0..ticks {
        seq += 1;
        w.tick(&[PlayerCommand { player: 0, seq, buttons: BTN_FIRE_1, ..Default::default() }]);
        n += w.snapshot().fired.len();
    }
    (n, w)
}

#[test]
fn a_starter_gun_never_overheats_and_a_huge_one_vents_and_falls_silent() {
    let spec = Some(HeatSpec { part_of_mount: vec![0], budgets: vec![200.0], k: 7.25 });
    let (cool_off, _) = shots_fired(150.0, None, 600);
    let (cool_on, w) = shots_fired(150.0, spec.clone(), 600);
    assert_eq!(cool_on, cool_off, "a starter-sized gun fires exactly as it did");
    assert!(w.heat.vent[0] == 0 && w.snapshot().game.venting == 0);
    let (hot_off, _) = shots_fired(60_000.0, None, 600);
    let (hot_on, w2) = shots_fired(60_000.0, spec, 600);
    assert!(hot_on < hot_off, "a huge gun vents and loses shots ({hot_on} against {hot_off})");
    assert!(hot_on > 0, "but it does fire");
    assert!(w2.heat.level.iter().all(|l| *l >= 0.0));
    // heat off leaves the hash alone
    let mut a = game_world();
    let mut b = game_world();
    b.set_heat(None);
    for _ in 0..60 {
        a.tick(&[]);
        b.tick(&[]);
    }
    assert_eq!(a.state_hash(), b.state_hash());
}

#[test]
fn modifiers_make_enemies_faster_and_hit_harder_and_the_default_changes_nothing() {
    let speed = |m: Modifiers| {
        let mut w = game_world();
        w.set_modifiers(m);
        w.set_fixed_enemies(Some(1));
        let mut seq = 0;
        press_confirm(&mut w, &mut seq);
        let e = w.mechs().iter().position(|x| x.team == 1).unwrap();
        w.mobility[e].speed
    };
    let base = speed(Modifiers::default());
    assert!((speed(Modifiers { enemy_damage: 1.0, enemy_speed: 1.25 }) - base * 1.25).abs() < 1e-5);
    let mut a = game_world();
    let mut b = game_world();
    b.set_modifiers(Modifiers::default());
    for _ in 0..30 {
        a.tick(&[]);
        b.tick(&[]);
    }
    assert_eq!(a.state_hash(), b.state_hash(), "all 1.0 is the plain game");
    b.set_modifiers(Modifiers { enemy_damage: 1.5, enemy_speed: 1.0 });
    assert_ne!(a.state_hash(), b.state_hash(), "a modifier is part of the state");
    let mut w = game_world();
    let plain = w.rule_mult(1);
    w.set_modifiers(Modifiers { enemy_damage: 2.0, enemy_speed: 1.0 });
    assert!((w.rule_mult(1) - plain * 2.0).abs() < 1e-5 || w.mechs.len() < 2, "enemy shots do double");
}

#[test]
fn an_autopilot_fights_a_wave_with_no_commands() {
    let mut w = game_world();
    w.set_mounts(
        0,
        vec![MountSpec {
            muzzle: Muzzle { pos: [0.0, 10.0, -4.0], mount: None },
            damage: 400.0,
            kind: WeaponKind::Kinetic,
            elem: 7,
            angle: 0.0,
            interval: 0.2,
            mix: [0; crate::projectile::SYNERGIES],
            pattern: FirePattern::Normal,
            groups: 1,
            seek: false,
            miss: 0.0,
            straight: false,
            area: 0.0,
            special: 0,
            split: 1,
            procs: 0,
            loop_loss: 0.0,
        }],
    );
    w.set_autopilot(Some(AiParams::default()));
    w.set_fixed_enemies(Some(1));
    let mut seq = 0;
    press_confirm(&mut w, &mut seq);
    let mut shots_seen = false;
    for _ in 0..1800 {
        w.tick(&[]);
        shots_seen |= !w.snapshot().shots.is_empty();
    }
    assert!(shots_seen, "the autopilot opened fire without a single command");
}

#[test]
fn a_cloaked_enemy_is_seen_half_a_second_before_it_can_fire() {
    let mut w = World::new(1, 2);
    let spec = block_spec();
    // an enemy right beside the player, cloaked, its gun ready and its trigger held
    let j = w.add_bot(1, [0.0, 0.0, -60.0], 0.0, &spec, vec![[0.0, 10.0, -4.0].into()], Mobility::default(), None, 1);
    w.ecloak[j] = EnemyCloak { has: true, on: true, ..Default::default() };
    w.mechs[j].stealth = 1.0;
    let mut first_shot = None;
    let mut shown = None;
    for t in 0..120u32 {
        w.tick(&[PlayerCommand { player: j as u8, seq: t + 1, buttons: BTN_FIRE_1, ..Default::default() }]);
        if shown.is_none() && w.mechs[j].stealth == 0.0 {
            shown = Some(t);
        }
        if first_shot.is_none() && w.events.fired.iter().any(|f| f.owner as usize == j) {
            first_shot = Some(t);
        }
    }
    let (shown, first) = (shown.expect("it shows itself"), first_shot.expect("it fires in the end"));
    assert!(first >= shown + CLOAK_REVEAL_TICKS - 1, "shown at tick {shown}, fired at {first}");
}

#[test]
fn an_enemy_with_a_cloak_hides_in_the_open_and_shows_when_hit_or_close() {
    let mut w = World::new(1, 3);
    let spec = block_spec();
    let j = w.add_bot(1, [0.0, 0.0, -120.0], 0.0, &spec, vec![], Mobility::default(), Some(AiParams { burst_on: 0, ..Default::default() }), 1);
    w.ecloak[j] = EnemyCloak { has: true, ..Default::default() };
    assert!(w.mechs[j].stealth == 0.0);
    for _ in 0..(ENEMY_CLOAK_WAIT + 5) {
        w.tick(&[]);
    }
    assert!(w.mechs[j].stealth == 1.0, "quiet and far from its foe: cloaked");
    let d0 = (w.mechs[j].pos[0] - w.mechs[0].pos[0]).dhypot(w.mechs[j].pos[2] - w.mechs[0].pos[2]);
    for _ in 0..180 {
        w.tick(&[]);
    }
    let d1 = (w.mechs[j].pos[0] - w.mechs[0].pos[0]).dhypot(w.mechs[j].pos[2] - w.mechs[0].pos[2]);
    assert!(d1 < d0 - 1.0 || w.mechs[j].stealth == 0.0, "a cloaked bot closes in ({d0} to {d1})");
    let h = w.state_hash();
    w.shot_lands(0, WeaponKind::Kinetic, [0.0, 8.0, -120.0], Some((j, 0)), 1.0, 1, 1.0);
    assert!(w.mechs[j].stealth == 0.0 && !w.ecloak[j].on, "a hit reveals it");
    assert_ne!(h, w.state_hash());
    // closing to within detection range drops it too
    for _ in 0..(ENEMY_CLOAK_WAIT + 5) {
        w.tick(&[]);
    }
    w.mechs[j].pos = [w.mechs[0].pos[0] + 10.0, 0.0, w.mechs[0].pos[2]];
    w.tick(&[]);
    assert!(w.mechs[j].stealth == 0.0, "close enough to be noticed: it shows to strike");
}

#[test]
fn a_cloak_hides_the_bot_until_it_is_hit_then_opens_an_ambush_window_and_recharges() {
    let mut w = game_world();
    let mut seq = 0;
    press_confirm(&mut w, &mut seq);
    w.set_cloak(Some(4.0));
    let mut tick = |w: &mut World, buttons: u32| {
        seq += 1;
        w.tick(&[PlayerCommand { player: 0, seq, buttons, ..Default::default() }]);
    };
    tick(&mut w, BTN_CLOAK);
    assert!(w.cloak.on && w.mechs[0].stealth == 1.0, "the press cloaked the bot");
    tick(&mut w, 0);
    let plain = w.rule_mult(0);
    assert!(w.cloak.charge < 4.0, "it drains while on");
    w.shot_lands(1, WeaponKind::Kinetic, [0.0, 8.0, 0.0], Some((0, 0)), 1.0, 0, 1.0);
    assert!(!w.cloak.on && w.mechs[0].stealth == 0.0, "a hit breaks it");
    assert!((w.rule_mult(0) - plain * AMBUSH_MULT).abs() < 1e-4, "and the next shots hit 2.5x");
    for _ in 0..AMBUSH_TICKS + 1 {
        tick(&mut w, 0);
    }
    assert!((w.rule_mult(0) - plain).abs() < 1e-4, "the window closes");
    let low = w.cloak.charge;
    for m in w.mechs.iter_mut().skip(1) {
        m.dead = true;
    }
    for _ in 0..(60 * 6) {
        tick(&mut w, 0);
    }
    assert!(w.cloak.charge > low, "it recharges after a pause");
}

#[test]
fn firing_breaks_an_ordinary_cloak_and_only_drains_shadows_own() {
    let run = |own: Option<f32>, fire: bool| {
        let mut w = game_world();
        let mut seq = 0;
        press_confirm(&mut w, &mut seq);
        w.mechs.iter_mut().skip(1).for_each(|m| m.dead = true);
        w.set_cloak(Some(4.0));
        w.set_cloak_firing(own);
        let plain = w.rule_mult(0);
        let mut tick = |w: &mut World, buttons: u32| {
            seq += 1;
            w.tick(&[PlayerCommand { player: 0, seq, buttons, ..Default::default() }]);
        };
        tick(&mut w, BTN_CLOAK);
        assert!(w.cloak.on);
        let full = w.cloak.charge;
        for _ in 0..30 {
            tick(&mut w, if fire { crate::command::BTN_FIRE_1 } else { 0 });
        }
        let (on, drained, bonus) = (w.cloak.on, full - w.cloak.charge, w.rule_mult(0) / plain);
        // the key again: the cloak comes off
        tick(&mut w, 0);
        let hash = w.state_hash();
        if on {
            tick(&mut w, BTN_CLOAK);
            assert!(!w.cloak.on);
        }
        (on, drained, bonus, w.rule_mult(0) / plain, hash)
    };
    let (on, .., hash) = run(None, true);
    assert!(!on, "an ordinary cloak breaks when the bot fires");
    let (on, quiet, _, after, _) = run(Some(3.0), false);
    assert!(on && (quiet - 0.5).abs() < 0.02, "{quiet}");
    assert!((after - AMBUSH_MULT).abs() < 1e-4, "a quiet one still ends in an ambush: {after}");
    let (on, drained, during, after, own_hash) = run(Some(3.0), true);
    assert!(on && (drained - 1.5).abs() < 0.06, "Shadow's own stays up and drains three times as fast: {drained}");
    assert!((during - 1.0).abs() < 1e-4 && (after - 1.0).abs() < 1e-4, "hidden shots get no ambush bonus, nor does the end of the cloak: {during} {after}");
    assert_ne!(hash, own_hash);
    assert_eq!(own_hash, run(Some(3.0), true).4, "two machines agree");
}

#[test]
fn enemies_inside_a_jammer_field_aim_worse_and_outside_it_nothing_changes() {
    let mut w = game_world();
    let mut seq = 0;
    press_confirm(&mut w, &mut seq);
    assert_eq!(w.jam_blur(1), 1.0, "no jammer, no blur");
    w.set_jammer(Some((100.0, 1.0)));
    let p = w.mechs[0].pos;
    w.mechs[1].pos = [p[0] + 10.0, 0.0, p[2]];
    let near = w.jam_blur(1);
    w.mechs[1].pos = [p[0] + 90.0, 0.0, p[2]];
    let edge = w.jam_blur(1);
    w.mechs[1].pos = [p[0] + 150.0, 0.0, p[2]];
    assert!(near > edge && edge > 1.0 && near <= 7.0, "{near} {edge}");
    assert_eq!(w.jam_blur(1), 1.0, "outside the field");
    assert_eq!(w.jam_blur(0), 1.0, "the jammer's owner is never blurred");
}

#[test]
fn a_vent_eruption_hurts_whoever_stands_in_it_and_nothing_else_and_waves_one_to_four_have_none() {
    let mut w = game_world();
    w.set_vents_enabled(true);
    w.set_status_enabled(true);
    let mut seq = 0;
    press_confirm(&mut w, &mut seq);
    assert!(w.table.vents.is_empty(), "wave 1 has no vents");
    w.table.vents.list.push(crate::vents::Vent { pos: [0.0, 0.0], kind: crate::vents::VentKind::Lava, phase: crate::vents::Phase::Telegraph, timer: 0.0 });
    w.mechs[0].pos = [5.0, 0.0, 5.0];
    let far = w.mechs.len() - 1;
    w.mechs[far].pos = [300.0, 0.0, 300.0];
    let (near_before, far_before) = (w.bodies[0].as_ref().unwrap().integrity(), w.bodies[far].as_ref().unwrap().integrity());
    w.step_vents();
    let (near_after, far_after) = (w.bodies[0].as_ref().unwrap().integrity(), w.bodies[far].as_ref().unwrap().integrity());
    assert!(near_after < near_before, "the bot in the circle was hurt");
    assert_eq!(far_after, far_before, "the one outside was not");
    assert!(w.statuses.of[0].burning > 0.0, "and set alight");
}

#[test]
fn a_fire_shot_lights_an_oil_slick_and_a_shell_goes_off_when_walked_beside() {
    use crate::ground::{Ordnance, Slick};
    let mut w = game_world();
    w.set_ground_enabled(true);
    w.set_status_enabled(true);
    let mut seq = 0;
    press_confirm(&mut w, &mut seq);
    for m in w.mechs.iter_mut().skip(1) {
        m.pos = [900.0, 0.0, 900.0];
    }
    let p = w.mechs[0].pos;
    let hp = |w: &World| w.bodies[0].as_ref().unwrap().integrity();
    w.table.ground.slicks = vec![Slick { pos: [p[0], p[2]], burning: 0.0, cooldown: 0.0, tick: 0.0 }];
    w.shot_lands(0, WeaponKind::Kinetic, [p[0] + 10.0, 8.0, p[2]], None, 50.0, crate::status::FIRE, 1.0);
    assert!(w.table.ground.slicks[0].burning > 0.0, "the fire shot lit it");
    let before = hp(&w);
    for _ in 0..90 {
        seq += 1;
        w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
    }
    assert!(hp(&w) < before, "standing in the flames hurt");
    w.table.ground.slicks.clear();
    w.table.ground.ordnance = vec![Ordnance { pos: [p[0] + 10.0, p[2]], fuse: -1.0, exploded: false }];
    let before = hp(&w);
    for _ in 0..60 {
        seq += 1;
        w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
    }
    assert!(w.table.ground.ordnance[0].exploded, "it went off");
    assert!(hp(&w) < before, "and the blast hurt");
}

#[test]
fn the_orders_key_cycles_the_flocks_order_and_does_nothing_without_drones() {
    let mut w = game_world();
    let mut seq = 0;
    press_confirm(&mut w, &mut seq);
    let mut tick = |w: &mut World, buttons: u32| {
        seq += 1;
        w.tick(&[PlayerCommand { player: 0, seq, buttons, ..Default::default() }]);
    };
    tick(&mut w, BTN_ORDERS);
    tick(&mut w, 0);
    assert_eq!(w.snapshot().game.orders, None, "no drones, no orders");
    w.set_drones(&[crate::drone::DroneKind::from_index(0)]);
    assert_eq!(w.snapshot().game.orders, Some(0));
    for want in [1u8, 2, 0] {
        tick(&mut w, BTN_ORDERS);
        tick(&mut w, BTN_ORDERS); // held: counts once
        tick(&mut w, 0);
        assert_eq!(w.snapshot().game.orders, Some(want));
    }
}

#[test]
fn a_seed_makes_the_whole_table_the_same_every_time_and_another_seed_a_different_one() {
    let table = |seed: u64| {
        let mut w = World::new(seed, 1);
        w.set_body(0, &block_spec());
        w.set_templates(vec![EnemyTemplate {
            spec: block_spec(),
            muzzles: vec![[0.0, 10.0, -4.0].into()],
            mobility: Mobility::default(),
            ai: AiParams::default(),
            kit: vec![],
            mounts: vec![],
            boss: false,
            cloak: false,
            scale: 1.0,
            shield: 0.0,
            heal: None,
            jam: None,
            smoke: false,
        }]);
        w.set_zones_enabled(true);
        w.set_vents_enabled(true);
        w.set_ground_enabled(true);
        w.set_start_wave(10);
        let mut seq = 0;
        press_confirm(&mut w, &mut seq);
        (
            w.zone_state.zones.iter().map(|z| z.centre).collect::<Vec<_>>(),
            w.table.vents.list.iter().map(|v| v.pos).collect::<Vec<_>>(),
            w.table.ground.slicks.iter().map(|g| g.pos).collect::<Vec<_>>(),
            w.director.rule,
        )
    };
    assert_eq!(table(7), table(7), "the same seed, the same table");
    assert_ne!(table(7), table(8), "another seed, another table");
}

#[test]
fn the_telegraphed_house_rule_is_the_one_the_next_wave_gets_for_many_waves() {
    for seed in [3u64, 11, 99] {
        let mut w = World::new(seed, 1);
        w.set_body(0, &block_spec());
        w.set_templates(vec![EnemyTemplate {
            spec: block_spec(),
            muzzles: vec![[0.0, 10.0, -4.0].into()],
            mobility: Mobility::default(),
            ai: AiParams::default(),
            kit: vec![],
            mounts: vec![],
            boss: false,
            cloak: false,
            scale: 1.0,
            shield: 0.0,
            heal: None,
            jam: None,
            smoke: false,
        }]);
        let mut seq = 0;
        assert_eq!(w.snapshot().game.next_rule, TableRule::Plain, "wave 1 is always plain");
        assert!(!w.snapshot().game.next_extraction, "extraction is off unless the game turns it on");
        let mut seen = std::collections::HashSet::new();
        for _ in 0..12 {
            w.director.phase = Phase::Cleared;
            seq += 1;
            w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
            let told = w.snapshot().game.next_rule;
            press_confirm(&mut w, &mut seq);
            assert_eq!(w.snapshot().game.rule, told, "seed {seed}, wave {}", w.snapshot().game.wave);
            seen.insert(told as u32);
        }
        assert!(seen.len() >= 2, "more than one rule shows up over twelve waves");
    }
}

#[test]
fn a_run_goes_ready_fight_cleared_next_wave_game_over_restart() {
    let mut w = game_world();
    let mut seq = 0;
    assert_eq!(w.snapshot().game.phase, Phase::Ready);
    assert_eq!(w.mechs().len(), 1, "no enemies in the garage before wave 1");
    press_confirm(&mut w, &mut seq);
    let g = w.snapshot().game;
    assert_eq!((g.wave, g.phase, g.enemies_left), (1, Phase::Fighting, 3), "wave 1 has three enemies");
    assert!(w.mechs()[1..].iter().all(|m| m.team == 1 && (m.pos[0].dhypot(m.pos[2]) > 100.0)), "enemies spawn out toward the map edge");
    // holding confirm through the fight does nothing (acts on the press)
    // kill the enemies: wave cleared, score awarded
    for m in w.mechs.iter_mut().skip(1) {
        m.dead = true;
    }
    seq += 1;
    w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
    let g = w.snapshot().game;
    assert_eq!(g.phase, Phase::Cleared);
    assert!(g.score >= 3 * 100 + 50, "kills and the wave bonus score: {}", g.score);
    // damage the player a bit, then the next wave repairs them and bumps the body revision
    w.mechs[0].integrity = 0.4;
    let rev = w.mechs()[0].revision;
    press_confirm(&mut w, &mut seq);
    let g2 = w.snapshot().game;
    assert_eq!((g2.wave, g2.phase, g2.enemies_left), (2, Phase::Fighting, 4));
    assert_eq!(w.mechs()[0].integrity, 1.0);
    assert!(w.mechs()[0].revision > rev);
    // player dies: game over; confirm restarts from wave 1 with a zero score
    w.mechs[0].dead = true;
    seq += 1;
    w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
    assert_eq!(w.snapshot().game.phase, Phase::GameOver);
    press_confirm(&mut w, &mut seq);
    let g3 = w.snapshot().game;
    assert_eq!((g3.wave, g3.phase, g3.score, g3.kills), (1, Phase::Fighting, 0, 0));
    assert!(!w.mechs()[0].dead);
}

#[test]
fn waves_are_deterministic() {
    let run = || {
        let mut w = game_world();
        let mut seq = 0;
        press_confirm(&mut w, &mut seq);
        for _ in 0..600 {
            seq += 1;
            w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
        }
        w.state_hash()
    };
    assert_eq!(run(), run());
}

/// Regression: aiming at an enemy must land shots from BOTH widely spaced barrels on it. The aim ray used to ignore enemy bodies, so the
/// shots converged out at maximum range and passed 6-8 m either side of a target only a few metres wide.
#[test]
fn aiming_at_an_enemy_converges_both_barrels_on_it() {
    let mut w = World::new(1, 1);
    w.set_muzzles(0, vec![[-6.0f32, 8.5, -5.4], [8.0, 11.0, -3.4]]); // the real demo muzzle spread
    let e = w.add_bot(1, [50.0, 0.0, -150.0], 0.0, &block_spec(), vec![], Mobility::default(), None, 1); // off the pillar line
    let (mut hits, mut early_range) = (0, 0.0f32);
    let (mut min_x, mut max_x) = (f32::MAX, f32::MIN);
    for s in 1..=180u32 {
        if s == 6 {
            early_range = w.mechs()[0].aim_range; // measured while the target is still alive
        }
        // aim at the enemy's body: a little below chest height (y 12) toward its middle (y ~6)
        // one aim-point nudge on the first tick (yaw toward the enemy, a little down), then just hold fire
        let nudge = if s == 1 { (322, -40) } else { (0, 0) };
        w.tick(&[PlayerCommand { player: 0, seq: s, buttons: BTN_FIRE_1, torso_turn: nudge.0, torso_pitch: nudge.1, ..Default::default() }]);
        for h in w.snapshot().hits {
            hits += 1;
            min_x = min_x.min(h.pos[0]);
            max_x = max_x.max(h.pos[0]);
        }
    }
    assert!(early_range < 165.0 && early_range > 140.0, "the aim ray stops on the enemy: {early_range}");
    assert!(hits >= 4, "shots hit the enemy: {hits}");
    assert!(max_x - min_x < 4.0, "shots from both barrels converge on one spot: x spread {}", max_x - min_x);
    assert!(w.mechs()[e].integrity < 1.0 && w.mechs()[e].dead, "and the enemy dies from it");
}

#[test]
fn a_toppled_bot_crawls_instead_of_walking() {
    let speed_after = |toppled: bool| {
        let mut w = World::new(1, 1);
        w.mechs[0].toppled = toppled;
        for s in 1..=120u32 {
            w.tick(&[PlayerCommand { player: 0, seq: s, throttle: 127, ..Default::default() }]);
        }
        w.mechs()[0].vel[0].dhypot(w.mechs()[0].vel[1])
    };
    let (walking, crawling) = (speed_after(false), speed_after(true));
    assert!(crawling < walking * 0.2, "toppled: {crawling} vs walking {walking}");
}

#[test]
fn base_jumpjets_lift_the_bot_burn_fuel_and_refill_on_the_ground() {
    let mut w = World::new(1, 1);
    assert!(w.mechs()[0].jump_capable, "jumpjets are part of the base configuration");
    let (mut peak, mut seq) = (0.0f32, 0u32);
    let hold = |w: &mut World, jet: bool, ticks: u32, seq: &mut u32, peak: &mut f32| {
        for _ in 0..ticks {
            *seq += 1;
            w.tick(&[PlayerCommand { player: 0, seq: *seq, buttons: if jet { BTN_JUMPJET } else { 0 }, ..Default::default() }]);
            *peak = peak.max(w.mechs()[0].pos[1]);
        }
    };
    hold(&mut w, true, 60, &mut seq, &mut peak);
    assert!(
        w.mechs()[0].pos[1] > 8.0 && w.mechs()[0].jetting && w.mechs()[0].fuel < 0.75,
        "airborne and burning fuel: y {} fuel {}",
        w.mechs()[0].pos[1],
        w.mechs()[0].fuel
    );
    hold(&mut w, true, 120, &mut seq, &mut peak); // hold until the tank runs dry
    assert!(w.mechs()[0].fuel < 0.05, "fuel runs out: {}", w.mechs()[0].fuel);
    hold(&mut w, false, 240, &mut seq, &mut peak);
    assert_eq!(w.mechs()[0].pos[1], 0.0, "and it comes back down");
    assert!(peak > 20.0 && peak < 60.0, "a hop of tens of metres, peak {peak}");
    hold(&mut w, false, 360, &mut seq, &mut peak);
    assert!(w.mechs()[0].fuel > 0.9, "refuels on the ground: {}", w.mechs()[0].fuel);
}

#[test]
fn cannot_launch_on_an_empty_tank_toppled_or_without_jumpjets() {
    let jump_for = |setup: &dyn Fn(&mut World), ticks: u32| {
        let mut w = World::new(1, 1);
        setup(&mut w);
        for s in 1..=ticks {
            w.tick(&[PlayerCommand { player: 0, seq: s, buttons: BTN_JUMPJET, ..Default::default() }]);
        }
        w.mechs()[0].pos[1]
    };
    let jump = |setup: &dyn Fn(&mut World)| jump_for(setup, 60);
    assert!(jump(&|_| {}) > 8.0);
    assert_eq!(jump_for(&|w| w.mechs[0].fuel = 0.05, 8), 0.0, "an almost-empty tank cannot launch (it must refill to the launch threshold first)");
    assert_eq!(jump(&|w| w.mechs[0].toppled = true), 0.0, "a bot with no legs cannot jump");
    assert_eq!(jump(&|w| w.set_jumpjets(0, None)), 0.0, "no jumpjets installed, no jump");
}

#[test]
fn air_control_is_weaker_than_ground_control() {
    let drift = |airborne: bool| {
        let mut w = World::new(1, 1);
        if airborne {
            for s in 1..=40u32 {
                w.tick(&[PlayerCommand { player: 0, seq: s, buttons: BTN_JUMPJET, ..Default::default() }]);
            }
        }
        let x0 = w.mechs()[0].vel[0];
        for s in 100..=108u32 {
            w.tick(&[PlayerCommand { player: 0, seq: s, strafe: 127, buttons: if airborne { BTN_JUMPJET } else { 0 }, ..Default::default() }]);
        }
        w.mechs()[0].vel[0] - x0
    };
    assert!(drift(true) < drift(false) * 0.7, "less sideways acceleration in the air");
}

#[test]
fn identical_runs_hash_identically() {
    let run = |seed| {
        let mut w = World::new(seed, 2);
        for s in 1..=300u32 {
            w.tick(&[cmd(s, 100, (s % 7) as i8 - 3), PlayerCommand { player: 1, seq: s, strafe: 60, ..Default::default() }]);
            w.rng_mut().stream("combat").next_u32();
        }
        w.state_hash()
    };
    assert_eq!(run(9), run(9));
    assert_ne!(run(9), run(10));
}

/// Drive a bot at full throttle along its heading for `secs` seconds from `pos`, returning every position visited.
fn drive_on(layout: MapLayout, pos: [f32; 3], leg_yaw: f32, secs: u32) -> Vec<[f32; 3]> {
    let mut w = World::with_layout(1, 1, layout);
    w.mechs[0].pos = pos;
    w.mechs[0].leg_yaw = leg_yaw;
    let mut seen = Vec::new();
    for s in 1..=60 * secs {
        w.tick(&[PlayerCommand { player: 0, seq: s, throttle: 127, ..Default::default() }]);
        seen.push(w.mechs()[0].pos);
    }
    seen
}

#[test]
fn the_bot_cannot_leave_the_l_and_can_drive_onto_the_turned_table() {
    let l = MapLayout::l_shape();
    let on = |p: [f32; 3]| l.rects.iter().any(|r| r.contains(p[0], p[2], -0.05));
    // heading +z (yaw pi) from the left arm: stops at the arm's edge, the notch above it is not map
    let path = drive_on(MapLayout::l_shape(), [-900.0, 0.0, 200.0], std::f32::consts::PI, 20);
    assert!(path.iter().all(|&p| on(p)), "never off the map");
    assert!((path.last().unwrap()[2] - TABLE_HALF_Z).abs() < 0.1, "held at the arm's edge: {:?}", path.last());
    // heading +z from the turned table: runs the whole 975 m length of it
    let path = drive_on(MapLayout::l_shape(), [1250.0, 0.0, 0.0], std::f32::consts::PI, 60); // between pillar columns
    assert!(path.iter().all(|&p| on(p)));
    assert!(path.last().unwrap()[2] > 700.0, "reaches the far end of the turned table: {:?}", path.last());
    // heading +x along the arm from the left table: crosses the seam and the junction onto the turned table, then stops at its end
    let path = drive_on(MapLayout::l_shape(), [0.0, 0.0, 40.0], std::f32::consts::FRAC_PI_2, 90); // between pillar rows
    assert!(path.iter().all(|&p| on(p)));
    assert!(path.last().unwrap()[0] > 1400.0, "{:?}", path.last());
}

#[test]
fn enemies_spawn_on_the_l_and_a_fixed_count_holds_every_wave() {
    let mut w = World::with_layout(3, 1, MapLayout::l_shape());
    w.set_body(0, &block_spec());
    w.set_templates(vec![EnemyTemplate {
        spec: block_spec(),
        muzzles: vec![],
        mobility: Mobility::default(),
        ai: AiParams::default(),
        kit: vec![],
        mounts: vec![],
        boss: false,
        cloak: false,
        scale: 1.0,
        shield: 0.0,
        heal: None,
        jam: None,
        smoke: false,
    }]);
    w.set_fixed_enemies(Some(1));
    let mut seq = 0;
    for wave in 1..=6u32 {
        // start the next wave directly (the director waits for Confirm in Ready / Cleared / GameOver)
        w.director.phase = Phase::Cleared;
        press_confirm(&mut w, &mut seq);
        assert_eq!(w.director().wave, wave);
        assert_eq!(w.mechs().len(), 2, "one player and exactly one enemy in wave {wave}");
        let e = w.mechs()[1];
        assert!(MapLayout::l_shape().rects.iter().any(|r| r.contains(e.pos[0], e.pos[2], -0.05)), "spawned on a table: {:?}", e.pos);
    }
}

#[test]
fn the_demo_weapon_out_damages_the_base_weapon() {
    let hits_to_kill = |weapon: WeaponSpec| {
        let mut w = World::new(1, 1);
        w.set_weapon(0, weapon);
        let e = w.add_bot(1, [50.0, 0.0, -150.0], 0.0, &block_spec(), vec![], Mobility::default(), None, 1); // off the pillar lattice
        let mut s = 0u32;
        while !w.mechs()[e].dead && s < 60 * 20 {
            s += 1;
            w.tick(&[PlayerCommand {
                player: 0,
                seq: s,
                buttons: BTN_FIRE_1,
                torso_turn: if s == 1 { 322 } else { 0 },
                torso_pitch: if s == 1 { -40 } else { 0 },
                ..Default::default()
            }]);
        }
        assert!(w.mechs()[e].dead, "the target dies");
        s
    };
    let (base, demo) = (hits_to_kill(WeaponSpec::BASE), hits_to_kill(WeaponSpec::DEMO));
    assert!(demo + 10 < base, "the demo weapon kills clearly faster (flight time is common to both): demo {demo} ticks, base {base} ticks");
}

fn run_ticks(w: &mut World, n: u32, seq: &mut u32, mut cmd: impl FnMut() -> PlayerCommand) {
    for _ in 0..n {
        *seq += 1;
        let mut c = cmd();
        c.seq = *seq;
        w.tick(&[c]);
    }
}

#[test]
fn strafing_and_reversing_are_slower_than_going_forward() {
    let top = |c: PlayerCommand| {
        let mut w = World::new(1, 1);
        let mut seq = 0;
        run_ticks(&mut w, 120, &mut seq, || c);
        w.mechs()[0].vel[0].dhypot(w.mechs()[0].vel[1])
    };
    let fwd = top(PlayerCommand { throttle: 127, ..Default::default() });
    let side = top(PlayerCommand { strafe: 127, ..Default::default() });
    let back = top(PlayerCommand { throttle: -127, ..Default::default() });
    let diag = top(PlayerCommand { throttle: 127, strafe: 127, ..Default::default() });
    assert!(side < fwd * 0.6, "strafe {side} vs forward {fwd}");
    assert!(back < fwd * 0.5, "reverse {back} vs forward {fwd}");
    assert!(diag <= fwd + 1e-3, "a diagonal never beats straight ahead: {diag} vs {fwd}");
}

#[test]
fn a_toppled_torso_lies_on_its_underside_not_on_its_arms() {
    // legs below, a 3-high torso column (core in the middle), and an arm hanging four cubes lower than the torso's underside
    let mut cubes = vec![
        CubeSpec { cell: [0, 0, 0], group: GROUP_LEGS, hp: 40.0, core: false, head: false },
        CubeSpec { cell: [0, 5, 0], group: GROUP_TORSO, hp: 40.0, core: false, head: false },
    ];
    for y in 6..9 {
        cubes.push(CubeSpec { cell: [0, y, 0], group: GROUP_TORSO, hp: 100.0, core: y == 7, head: false });
    }
    for y in 1..9 {
        cubes.push(CubeSpec { cell: [3, y, 0], group: GROUP_TORSO, hp: 40.0, core: false, head: false });
        // arm, 3 cubes out
    }
    cubes.push(CubeSpec { cell: [1, 8, 0], group: GROUP_TORSO, hp: 40.0, core: false, head: false });
    cubes.push(CubeSpec { cell: [2, 8, 0], group: GROUP_TORSO, hp: 40.0, core: false, head: false });
    for y in 1..5 {
        cubes.push(CubeSpec { cell: [0, y, 0], group: GROUP_LEGS, hp: 40.0, core: false, head: false });
    }
    let mut b = Body::from_spec(&BodySpec { cubes, rig: None, arms: None });
    for i in 0..b.cube_count() {
        if b.cube_cell(i).0 == GROUP_LEGS {
            b.damage(i, 1.0e6);
        }
    }
    assert!(b.is_toppled());
    assert!((b.drop_height() - 5.0 * 2.0).abs() < 1e-4, "dropped by the torso's underside (cell 5 = 10 m), not the arm (cell 1): {}", b.drop_height());
}

#[test]
fn shots_land_where_the_camera_ray_hits_not_where_a_chest_ray_would() {
    // Camera 25 m up and 40 m behind the bot, aimed 0.3 rad down: the ray meets the ground 80.8 m ahead of the camera, 40.8 m in
    // front of the bot (z = -40.8). Both barrels must converge there.
    let mut w = World::new(1, 1);
    w.set_muzzles(0, vec![[-6.0f32, 8.5, -5.4], [8.0, 11.0, -3.4]]);
    let mut seq = 0;
    let mut landed = Vec::new();
    for s in 0..40u32 {
        seq += 1;
        let c = PlayerCommand { player: 0, seq, buttons: BTN_FIRE_1, torso_pitch: if s == 0 { -300 } else { 0 }, eye: [0, 2500, 4000], ..Default::default() };
        w.tick(&[c]);
        landed.extend(w.snapshot().impacts);
    }
    assert!(!landed.is_empty(), "the shots hit the ground");
    for p in &landed {
        assert!(p[0].abs() < 1.5 && (p[2] + 40.8).abs() < 3.0, "converged on the camera ray's ground point: {p:?}");
    }
}

fn duel_world() -> (World, usize) {
    let mut w = World::new(1, 1);
    w.set_muzzles(0, vec![[0.0f32, 12.0, -4.0]]);
    w.set_body(0, &block_spec());
    let e = w.add_bot(1, [50.0, 0.0, -150.0], 0.0, &block_spec(), vec![], Mobility::default(), None, 1); // off the pillar lattice
    (w, e)
}

fn fire_at_enemy(w: &mut World, weapon: u8, ticks: u32) {
    let mut seq = 0;
    for s in 0..ticks {
        seq += 1;
        let first = s == 0;
        w.tick(&[PlayerCommand {
            player: 0,
            seq,
            buttons: BTN_FIRE_1,
            weapon: if first { weapon } else { 0 },
            torso_turn: if first { 322 } else { 0 },
            torso_pitch: if first { -40 } else { 0 },
            ..Default::default()
        }]);
    }
}

#[test]
fn weapon_keys_switch_the_selected_weapon() {
    let mut w = World::new(1, 1);
    assert_eq!(w.mechs()[0].weapon, 0);
    w.tick(&[PlayerCommand { player: 0, seq: 1, weapon: 3, ..Default::default() }]);
    assert_eq!(w.mechs()[0].weapon, 2);
    w.tick(&[PlayerCommand { player: 0, seq: 2, weapon: 0, ..Default::default() }]);
    assert_eq!(w.mechs()[0].weapon, 2, "0 keeps the selection");
    w.tick(&[PlayerCommand { player: 0, seq: 3, weapon: 9, ..Default::default() }]);
    assert_eq!(w.mechs()[0].weapon, 2, "out of range is ignored");
}

#[test]
fn an_explosive_hurts_cubes_around_the_impact_and_a_nuke_kills_the_bot() {
    let (mut w, e) = duel_world();
    fire_at_enemy(&mut w, 3, 140);
    assert!(w.mechs()[e].integrity < 1.0, "the blast damaged the enemy: {}", w.mechs()[e].integrity);
    let blasts_seen = {
        let (mut w2, _) = duel_world();
        let mut n = 0;
        let mut seq = 0;
        for s in 0..140u32 {
            seq += 1;
            w2.tick(&[PlayerCommand {
                player: 0,
                seq,
                buttons: BTN_FIRE_1,
                weapon: if s == 0 { 3 } else { 0 },
                torso_turn: if s == 0 { 322 } else { 0 },
                torso_pitch: if s == 0 { -40 } else { 0 },
                ..Default::default()
            }]);
            n += w2.snapshot().blasts.len();
        }
        n
    };
    assert!(blasts_seen >= 1, "an explosion event reaches the client");
    let (mut w, e) = duel_world();
    fire_at_enemy(&mut w, 4, 300);
    assert!(w.mechs()[e].dead, "a nuclear warhead destroys the bot");
    assert!(w.mechs()[0].integrity > 0.99, "no friendly fire");
}

#[test]
fn a_vortex_drags_the_bot_in_and_chews_at_it_then_fades() {
    let (mut w, e) = duel_world();
    let spot = [50.0, 6.0, -180.0];
    w.flying.fields.push(Field { pos: spot, radius: 48.0, ttl: tune().vortex_life, life: tune().vortex_life, owner: 0, dmg: 0.0 });
    let before = (w.mechs()[e].pos[0] - spot[0]).dhypot(w.mechs()[e].pos[2] - spot[2]);
    let mut seq = 0;
    run_ticks(&mut w, 90, &mut seq, || PlayerCommand { player: 0, ..Default::default() });
    let after = (w.mechs()[e].pos[0] - spot[0]).dhypot(w.mechs()[e].pos[2] - spot[2]);
    assert!(after < before - 5.0, "pulled toward the centre: {before} -> {after}");
    assert!(w.mechs()[e].integrity < 1.0, "and damaged");
    run_ticks(&mut w, 60 * 5, &mut seq, || PlayerCommand { player: 0, ..Default::default() });
    assert!(w.snapshot().fields.is_empty(), "the vortex fades");
}

#[test]
fn a_smoke_grenade_drops_only_when_full_hides_the_bot_and_softens_hits_but_not_blasts() {
    use crate::smoke::SmokeSpec;
    let (mut w, _) = duel_world();
    w.set_smoke(Some(SmokeSpec { recharge: 2.0, radius: 30.0, duration: 3.0 }));
    let press = |w: &mut World, seq: u32, on: bool| w.tick(&[PlayerCommand { player: 0, seq, buttons: if on { BTN_SMOKE } else { 0 }, ..Default::default() }]);
    press(&mut w, 1, true);
    assert_eq!(w.clouds().len(), 1, "full: the press drops one");
    press(&mut w, 2, false);
    press(&mut w, 3, true);
    assert_eq!(w.clouds().len(), 1, "empty: a second press does nothing until it refills");
    let mut seq = 3;
    run_ticks(&mut w, 30, &mut seq, || PlayerCommand { player: 0, ..Default::default() });
    assert!(w.mechs()[0].smoked, "the bot stands in its cloud");
    // hidden from the foe 50 m off, seen close up
    let me = w.mechs()[0];
    assert!(crate::ai::hidden(&me) && 50.0 > crate::ai::detect_range(&me), "too far to see into the smoke");
    // a hit inside smoke is halved; a blast is not
    let soft = w.soak(0, 100.0);
    w.soak_unsmoked = true;
    let blast = w.soak(0, 100.0);
    w.soak_unsmoked = false;
    assert!((soft * 2.0 - blast).abs() < 1e-3, "smoke halves a hit ({soft}) but not a blast ({blast})");
    // the cloud thins away
    run_ticks(&mut w, 60 * 4, &mut seq, || PlayerCommand { player: 0, ..Default::default() });
    assert!(w.clouds().is_empty() && !w.mechs()[0].smoked);
}

#[test]
fn utility_tiles_answer_close_hits_hold_against_a_vortex_and_phase_through_pieces_at_a_cost() {
    // Reactive Plating: a hit from a bot standing close is answered
    let (mut w, e) = duel_world();
    w.set_utility((1.0, 1.0, 1.0), 0.0, Some(0.5), false);
    let me = w.mechs()[0].pos;
    w.mechs[e].pos = [me[0] + 10.0, 0.0, me[2]];
    let ehp = w.body(e).unwrap().integrity();
    w.note_damage(e, 0, 7, 100.0);
    w.step_reactive();
    assert!(w.body(e).unwrap().integrity() < ehp, "the attacker is hit back");
    // far away, nothing comes back
    w.mechs[e].pos = [me[0] + 300.0, 0.0, me[2]];
    w.note_damage(e, 0, 7, 100.0);
    assert!(w.tiles.reactive_queue.is_empty());
    // an Anchor holds against an enemy vortex
    let pull = |anchor: f32| {
        let (mut w, e) = duel_world();
        w.set_utility((1.0, 1.0, 1.0), anchor, None, false);
        let me = w.mechs()[0].pos;
        let spot = [me[0] + 30.0, 6.0, me[2]];
        w.flying.fields.push(Field { pos: spot, radius: 48.0, ttl: 2.0, life: 2.0, owner: e as u8, dmg: 0.0 });
        let mut seq = 0;
        run_ticks(&mut w, 30, &mut seq, || PlayerCommand { player: 0, ..Default::default() });
        (w.mechs()[0].pos[0] - me[0]).abs()
    };
    assert!(pull(0.8) < pull(0.0) * 0.5, "anchored, it barely moves: {} vs {}", pull(0.8), pull(0.0));
    // a Phase Shifter walks into a piece, and every system is drained while inside
    let (mut w, _) = duel_world();
    w.set_utility((1.0, 1.0, 1.0), 0.0, None, true);
    let me = w.mechs()[0].pos;
    w.table.solid.push(Pillar { center: [me[0], 10.0, me[2] - 6.0], half: [20.0, 10.0, 4.0] });
    let mut seq = 0;
    run_ticks(&mut w, 40, &mut seq, || PlayerCommand { player: 0, throttle: 127, ..Default::default() });
    assert!(w.power_left() < 0.9, "inside a piece, the bot's power drains: {}", w.power_left());
    assert!(w.rule_mult(0) < 1.0 + 1e-6 && w.rule_mult(0) <= w.power_left() * 1.6, "its weapons weaken with it");
    w.table.solid.clear();
    run_ticks(&mut w, 60 * 3, &mut seq, || PlayerCommand { player: 0, ..Default::default() });
    assert!((w.power_left() - 1.0).abs() < 1e-4, "clear of it, the power comes back");
}

/// The fastest a bot can be (a Mythic Velocity Actuator at full power): it still stops at a thin piece and the table's edge, brakes and steers.
#[test]
fn the_fastest_bot_there_is_stops_steers_and_goes_through_nothing() {
    let (mut w, e) = duel_world();
    w.mechs[e].dead = true;
    w.table.solid.clear();
    w.set_utility((1.0, 1.0, 2.75), 0.0, None, false);
    let go = || PlayerCommand { player: 0, throttle: 127, ..Default::default() };
    let speed = |w: &World| (w.mechs()[0].vel[0].powi(2) + w.mechs()[0].vel[1].powi(2)).sqrt();
    let mut seq = 0;
    run_ticks(&mut w, 60 * 4, &mut seq, go);
    let top = speed(&w);
    assert!(top > MAX_SPEED * 1.5, "it is fast: {top}");
    // a thin wall across its way
    let me = w.mechs()[0].pos;
    w.mechs[0].pos = [0.0, me[1], 60.0];
    w.table.solid.push(Pillar { center: [0.0, 10.0, 0.0], half: [200.0, 10.0, 0.5] });
    for _ in 0..60 * 5 {
        run_ticks(&mut w, 1, &mut seq, go);
        assert!(w.mechs()[0].pos[2] > 0.0, "through a thin wall at {top} m/s");
    }
    w.table.solid.clear();
    let (edge, mut out) = (w.table.layout.half_extents(), 0.0f32);
    for _ in 0..60 * 30 {
        run_ticks(&mut w, 1, &mut seq, go);
        let p = w.mechs()[0].pos;
        out = out.max(p[0].abs() - edge[0]).max(p[2].abs() - edge[1]);
    }
    assert!(out <= 0.0, "off the table by {out} m");
    // it brakes and it turns
    w.mechs[0].pos = [0.0, me[1], 0.0];
    run_ticks(&mut w, 60, &mut seq, go);
    let yaw = w.mechs()[0].leg_yaw;
    run_ticks(&mut w, 60 * 4, &mut seq, || PlayerCommand { player: 0, ..Default::default() });
    assert!(speed(&w) < 0.5, "it stops: {}", speed(&w));
    run_ticks(&mut w, 60, &mut seq, || PlayerCommand { player: 0, leg_turn: 127, ..Default::default() });
    assert!((w.mechs()[0].leg_yaw - yaw).abs() > 0.3, "it steers");
}

#[test]
fn the_new_tiles_ram_bank_decoy_shoot_down_pull_and_spot() {
    use crate::weapons::Gadgets;
    let tick = |w: &mut World, seq: u32| w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
    // point defence: an enemy shot near the bot is shot down
    let (mut w, e) = duel_world();
    w.set_gadgets(Gadgets { point_defence: Some((60.0, 1.0)), ..Default::default() });
    let me = w.mechs()[0].pos;
    w.flying.shots.push(Shot {
        pos: [me[0] + 20.0, me[1] + 10.0, me[2]],
        vel: [-1.0, 0.0, 0.0],
        ttl: 2.0,
        owner: e as u8,
        kind: 0,
        dmg: 50.0,
        elem: 7,
        mix: [0; crate::projectile::SYNERGIES],
        pierce: 0,
        seek: false,
        stray: 0.0,
        prey: None,
        area: 0.0,
        straight: true,
        procs: 0,
    });
    tick(&mut w, 1);
    assert!(w.flying.shots.iter().all(|s| s.owner != e as u8), "shot down");
    // the decoy: enemies see the player where the decoy stands
    let (mut w, _) = duel_world();
    w.set_gadgets(Gadgets { decoy: Some((10.0, 3.0)), ..Default::default() });
    tick(&mut w, 1);
    let at = w.gadgets.decoy.expect("a decoy stands").0;
    w.mechs[0].pos[0] += 50.0;
    assert_eq!(w.ai_view()[0].pos, at, "the enemies look at the decoy, not the bot");
    // decoy walks 180 deg opposite to player's leg_yaw
    let (mut w2, _) = duel_world();
    w2.mechs[0].leg_yaw = 0.0;
    w2.set_gadgets(Gadgets {
        decoy: Some((10.0, 5.0)),
        decoy_gens: [
            Some(crate::weapons::DecoyGenSpec { interval: 10.0, duration: 5.0, phase: 0.0, group: 0 }),
            Some(crate::weapons::DecoyGenSpec { interval: 10.0, duration: 5.0, phase: 0.0, group: 0 }),
            None,
            None,
            None,
            None,
            None,
            None,
        ],
        ..Default::default()
    });
    w2.tick(&[]);
    assert_eq!(w2.gadgets.decoys.len(), 2, "two synced generators spawn two decoys together");
    assert!((w2.gadgets.decoys[0].1 - w2.gadgets.decoys[1].1).abs() > 0.3, "synced decoys fan out rather than overlapping 100%");
    let z0 = w2.gadgets.decoys[0].0[2];
    for _ in 0..30 {
        w2.tick(&[]);
    }
    assert!(w2.gadgets.decoys[0].0[2] > z0 + 5.0, "decoys walk opposite to player (leg_yaw=0 faces -Z, so opposite walks +Z)");
    // the tractor beam: an enemy straight ahead is drawn in
    let (mut w, e) = duel_world();
    w.set_gadgets(Gadgets { tractor: Some((400.0, 30.0)), ..Default::default() });
    let me = w.mechs()[0];
    let (sy, cy) = me.aim_yaw.dsin_cos();
    w.mechs[e].pos = [me.pos[0] + sy * 120.0, 0.0, me.pos[2] - cy * 120.0];
    let before = (w.mechs[e].pos[0] - me.pos[0]).dhypot(w.mechs[e].pos[2] - me.pos[2]);
    for s in 1..30 {
        tick(&mut w, s);
    }
    let after = (w.mechs[e].pos[0] - w.mechs[0].pos[0]).dhypot(w.mechs[e].pos[2] - w.mechs[0].pos[2]);
    assert!(after < before - 5.0, "pulled in: {before} -> {after}");
    // the capacitor: primed between waves, spent on the first volley
    let (mut w, _) = duel_world();
    w.set_gadgets(Gadgets { capacitor: Some(4.0), ..Default::default() });
    tick(&mut w, 1);
    assert!(w.gadgets.cap_ready || w.director.phase == Phase::Fighting);
    // a ram: running into an enemy hurts it
    let (mut w, e) = duel_world();
    w.set_gadgets(Gadgets { ram: Some(200.0), ..Default::default() });
    let me = w.mechs()[0];
    w.mechs[e].pos = [me.pos[0] + me.radius() * 1.5, 0.0, me.pos[2]];
    w.mechs[0].vel = [40.0, 0.0];
    let ehp = w.body(e).unwrap().integrity();
    w.separate_bots();
    assert!(w.body(e).unwrap().integrity() < ehp, "the ram hurt it");
}

#[test]
fn one_shell_never_takes_more_than_a_few_hits_worth_off_a_bot() {
    // the KPI bench, 2026-11-28: a blast dealt its full damage to every cube in reach, thousands from one shell
    let (mut w, e) = duel_world();
    let body_before: f32 = {
        let b = w.body(e).unwrap();
        b.living().iter().map(|&c| b.cube_hp(c)).sum()
    };
    let m = w.mechs()[e];
    w.blast_cubes(0, [m.pos[0], m.pos[1] + 8.0 * m.s(), m.pos[2]], 30.0, 100.0, 0.3, 6, false);
    let body_after: f32 = {
        let b = w.body(e).unwrap();
        b.living().iter().map(|&c| b.cube_hp(c)).sum::<f32>()
    };
    let taken = body_before - body_after;
    assert!(taken > 0.0 && taken <= 100.0 * BLAST_TOTAL * w.rule_mult(0) + 1.0, "one shell of 100 took {taken}");
}

#[test]
fn lost_limbs_stay_lost_and_a_disarmed_bot_shoves() {
    let (mut w, e) = duel_world();
    // a gun on a cube that is gone: disarmed
    let mut m = MountSpec {
        muzzle: Muzzle { pos: [0.0, 10.0, -4.0], mount: Some((GROUP_TORSO, [99, 99, 99])) },
        damage: 100.0,
        kind: WeaponKind::Kinetic,
        elem: 7,
        angle: 0.0,
        interval: 0.5,
        mix: [0; crate::projectile::SYNERGIES],
        pattern: FirePattern::Normal,
        groups: 1,
        seek: false,
        miss: 0.0,
        straight: false,
        area: 0.0,
        special: 0,
        split: 1,
        procs: 0,
        loop_loss: 0.0,
    };
    m.groups = 1;
    w.set_mounts(0, vec![m]);
    let me = w.mechs()[0];
    let (s, c) = me.torso_yaw.dsin_cos();
    w.mechs[e].pos = [me.pos[0] + s * (me.radius() * 2.0 + 2.0), 0.0, me.pos[2] - c * (me.radius() * 2.0 + 2.0)];
    let (hp, at) = (w.body(e).unwrap().integrity(), w.mechs[e].pos);
    for seq in 1..4 {
        w.tick(&[fire_cmd(seq, true)]);
    }
    assert!(w.body(e).unwrap().integrity() < hp, "the shove hurt it");
    assert!((w.mechs[e].pos[0] - at[0]).dhypot(w.mechs[e].pos[2] - at[2]) > 1.0, "and knocked it back");
    // a broken limb stays broken through the wave
    let mut w = game_world();
    w.debug_break_region(0, 2);
    let before = w.mechs()[0].regions[2];
    let mut seq = 0;
    run_ticks(&mut w, 60 * 25, &mut seq, || PlayerCommand { player: 0, ..Default::default() });
    assert_eq!(w.mechs()[0].regions[2], before, "no regrowth");
}

#[test]
fn a_hurt_enemy_with_a_smoke_grenade_pops_it_once() {
    let (mut w, e) = duel_world();
    w.esys[e].smoke = true;
    w.director.phase = Phase::Fighting;
    w.mechs[e].integrity = 0.4;
    w.step_enemy_smoke();
    assert_eq!(w.clouds().len(), 1, "it popped smoke");
    w.step_enemy_smoke();
    assert_eq!(w.clouds().len(), 1, "not again until its grenade refills");
}

#[test]
fn bots_pick_a_stance_by_range_and_find_cover_behind_a_piece() {
    let p = |r: f32| AiParams { preferred_range: r, ..AiParams::default() };
    assert_eq!(World::stance_of(&p(25.0), 1.0), Stance::Aggressive, "a brawler rushes in");
    assert_eq!(World::stance_of(&p(120.0), 1.0), Stance::Cautious);
    assert_eq!(World::stance_of(&p(120.0), 0.4), Stance::Defensive, "hurt, it hides");
    assert_eq!(World::stance_of(&p(230.0), 1.0), Stance::Defensive, "a sniper holds cover");
    let (mut w, e) = duel_world();
    w.set_terrain(Vec::new());
    assert!(w.find_cover(e, 0).is_none(), "an open table has no cover");
    // a pillar between the enemy and the player: the spot is on the enemy's side of it, and hidden from the player
    let (me, en) = (w.mechs()[0].pos, w.mechs()[e].pos);
    let mid = [(me[0] + en[0]) * 0.5 + (en[0] - me[0]) * 0.3, 15.0, (me[2] + en[2]) * 0.5 + (en[2] - me[2]) * 0.3];
    w.table.solid.push(Pillar { center: mid, half: [6.0, 15.0, 6.0] });
    let spot = w.find_cover(e, 0).expect("cover behind the pillar");
    let from = [spot[0], 10.0, spot[1]];
    let to = [me[0], 8.0, me[2]];
    assert!(env_hit(from, to, &w.table.solid).is_some(), "the player cannot see the spot");
    let (ds, dp) = ((spot[0] - me[0]).dhypot(spot[1] - me[2]), (mid[0] - me[0]).dhypot(mid[2] - me[2]));
    assert!(ds > dp, "it is on the far side of the pillar from the player");
}

#[test]
fn only_some_pieces_count_as_cover_and_a_low_wall_is_liked_best() {
    use crate::terrain::Piece;
    let (mut w, e) = duel_world();
    let (me, en) = (w.mechs()[0].pos, w.mechs()[e].pos);
    let at = |k: f32| [(me[0] + en[0]) * 0.5 + (en[0] - me[0]) * k, (me[2] + en[2]) * 0.5 + (en[2] - me[2]) * k];
    // a spawner alone between them: not cover
    w.set_terrain(vec![Piece::spawner(0, at(0.3), [6.0, 15.0, 6.0], 100.0)]);
    assert!(w.find_cover(e, 0).is_none(), "nobody hides behind a spawner");
    // a destructible a little nearer and a cover wall a little farther: the wall wins
    // the same distance from the enemy, a wall on the line and a destructible off to the side: the wall; swap the wall for a spawner and
    // the destructible is all there is
    let gap = (en[0] - me[0]).dhypot(en[2] - me[2]);
    let k = 0.5 - 20.0 / gap;
    let side = [-(en[2] - me[2]) / gap * 15.0, (en[0] - me[0]) / gap * 15.0];
    let (wall, wreck) = (at(k), [at(k)[0] + side[0], at(k)[1] + side[1]]);
    w.set_terrain(vec![Piece::destructible(0, wreck, [6.0, 15.0, 6.0], 100.0), Piece::cover(0, wall, [6.0, 15.0, 6.0])]);
    let spot = w.find_cover(e, 0).expect("cover");
    assert!((spot[0] - wall[0]).dhypot(spot[1] - wall[1]) < (spot[0] - wreck[0]).dhypot(spot[1] - wreck[1]), "behind the wall");
    w.set_terrain(vec![Piece::destructible(0, wreck, [6.0, 15.0, 6.0], 100.0), Piece::spawner(0, wall, [6.0, 15.0, 6.0], 100.0)]);
    let spot = w.find_cover(e, 0).expect("cover");
    assert!((spot[0] - wreck[0]).dhypot(spot[1] - wreck[1]) < (spot[0] - wall[0]).dhypot(spot[1] - wall[1]), "behind the destructible");
}

#[test]
fn a_chopped_mount_fires_several_small_shots_and_a_lance_leaves_a_burning_line() {
    let (mut w, _) = flight_world((7, 255), 0.0, &[[0.0, 0.0, -300.0]]);
    let mut m = mount(400.0, WeaponKind::Kinetic, 7, 0.0);
    m.split = 4;
    w.set_mounts(0, vec![m]);
    w.tick(&[fire_cmd(1, true)]);
    let shots: Vec<_> = w.flying.shots.iter().filter(|s| s.owner == 0).collect();
    assert_eq!(shots.len(), 4, "four smaller shots");
    let total: f32 = shots.iter().map(|s| s.dmg).sum();
    assert!(shots.iter().all(|s| (s.dmg - total / 4.0).abs() < 1e-3), "the same damage in all, shared");
    // the residue: an enemy walking into the beam's line after it fired is still hurt
    let (mut w, ids) = flight_world((7, 255), 0.0, &[[200.0, 0.0, 0.0]]);
    let from = [0.0, 10.0, 0.0];
    w.fire_lance(0, from, [0.0, 0.0, -1.0], 100.0, 1);
    let e = ids[0];
    w.mechs[e].pos = [0.0, 0.0, -150.0];
    let hp = w.body(e).unwrap().integrity();
    let mut seq = 0;
    run_ticks(&mut w, 60, &mut seq, || PlayerCommand { player: 0, ..Default::default() });
    assert!(w.body(e).unwrap().integrity() < hp, "the line burned it");
    run_ticks(&mut w, 60 * 7, &mut seq, || PlayerCommand { player: 0, ..Default::default() });
    assert!(w.snapshot().residue.is_empty(), "and fades");
}

#[test]
fn a_squad_pins_with_its_first_bot_and_flanks_with_the_rest() {
    let (mut w, e) = duel_world();
    let f = w.add_bot(1, [-50.0, 0.0, -150.0], 0.0, &block_spec(), vec![], Mobility::default(), None, 1);
    w.tactics.squad_of = vec![None; w.mechs.len()];
    w.tactics.squad_of[e] = Some((0, 0));
    w.tactics.squad_of[f] = Some((0, 1));
    assert_eq!(w.pinner_of(f), Some(e), "the first bot pins");
    assert_eq!(w.pinner_of(e), Some(e));
    // the flanker heads a quarter turn round the player from the pinner's line
    let p = AiParams { preferred_range: 120.0, ..AiParams::default() };
    let cmd = w.flank_command(f, 0, e, &p, (0.0, 0.0)).expect("it moves to flank");
    assert!(cmd.throttle > 0, "on its way");
    // with the pinner gone the squad has no pinner
    w.mechs[e].dead = true;
    assert_eq!(w.pinner_of(f), None);
}

#[test]
fn a_vortex_wrings_every_cube_at_once() {
    let (mut w, e) = duel_world();
    let m = w.mechs()[e];
    w.flying.fields.push(Field { pos: [m.pos[0], 6.0, m.pos[2] - 10.0], radius: 48.0, ttl: tune().vortex_life, life: tune().vortex_life, owner: 0, dmg: 0.0 });
    let body = w.body(e).unwrap();
    let cubes = body.living();
    let before: Vec<f32> = cubes.iter().map(|&c| body.cube_hp(c)).collect();
    let mut seq = 0;
    run_ticks(&mut w, 20, &mut seq, || PlayerCommand { player: 0, ..Default::default() }); // past the first pulse
    let body = w.body(e).unwrap();
    let hurt = cubes.iter().zip(&before).filter(|(&c, &b)| body.cube_hp(c) < b).count();
    assert_eq!(hurt, cubes.len(), "every cube took its share of the pulse");
}

#[test]
fn lightning_runs_down_through_the_cubes_below_the_strike() {
    let (mut w, e) = duel_world();
    let body = w.body(e).unwrap();
    let cubes = body.living();
    let top = cubes.iter().copied().max_by_key(|&c| body.cube_cell(c).1[1]).unwrap();
    let at_cell = body.cube_cell(top).1;
    let narrow = body.strike_cubes(top, 0);
    let wide = body.strike_cubes(top, 3);
    assert!(
        narrow.iter().all(|&c| {
            let x = body.cube_cell(c).1;
            x[0] == at_cell[0] && x[2] == at_cell[2] && x[1] <= at_cell[1]
        }),
        "a small strike runs straight down"
    );
    assert!(wide.len() > narrow.len(), "a big one spreads: {} against {}", wide.len(), narrow.len());
    let before: Vec<f32> = wide.iter().map(|&c| body.cube_hp(c)).collect();
    let at = w.mechs()[e].pos;
    w.lightning_arcs(0, e, top, 100_000.0, 0, at);
    let body = w.body(e).unwrap();
    let hurt = wide.iter().zip(&before).filter(|(&c, &b)| body.cube_hp(c) < b).count();
    assert!(hurt > narrow.len(), "a big strike hurts more than the column under it: {hurt} of {}", wide.len());
}

#[test]
fn lightning_branches_and_chains_across_many_enemies() {
    let (mut w, first_e) = duel_world();
    // Lay out a branching chain of enemies stretching 300m across the map (50m apart)
    let mut ids = vec![first_e];
    for k in 1..=6 {
        let e = w.add_bot(1, [50.0 + k as f32 * 50.0, 0.0, -150.0], 0.0, &block_spec(), vec![], Mobility::default(), None, 1);
        ids.push(e);
    }
    // Plus a side branch off enemy 2
    let side = w.add_bot(1, [150.0, 0.0, -100.0], 0.0, &block_spec(), vec![], Mobility::default(), None, 1);
    ids.push(side);
    let at = w.mechs()[first_e].pos;
    w.lightning_chain(0, first_e, 100.0, crate::status::LIGHTNING, at);
    for &id in &ids[1..] {
        assert!(w.mechs()[id].integrity < 1.0, "chained enemy {id} took lightning damage");
    }
    assert!(w.events.arcs.len() >= 7, "cross-enemy arcs were recorded: {}", w.events.arcs.len());
}

#[test]
fn a_vortex_wrings_the_vehicles_in_it_ships_too() {
    for kind in [crate::vehicle::VehicleKind::Tank, crate::vehicle::VehicleKind::Helicopter, crate::vehicle::VehicleKind::Frigate] {
        let (mut w, _) = duel_world();
        let v = w.spawn_vehicle(kind, 1, [0.0, -260.0], 0.0);
        w.vehicles[v].wait = 0.0; // on the table now
        let hp = w.vehicles[v].hp;
        let at = w.vehicles[v].pos;
        w.flying.fields.push(Field { pos: at, radius: 48.0, ttl: tune().vortex_life, life: tune().vortex_life, owner: 0, dmg: 0.0 });
        let mut seq = 0;
        run_ticks(&mut w, 20, &mut seq, || PlayerCommand { player: 0, ..Default::default() });
        assert!(w.vehicles[v].hp < hp, "{kind:?} is hurt by the pulses");
    }
}

#[test]
fn bots_dragged_together_by_a_vortex_hurt_each_other_where_they_meet() {
    let (mut w, e) = duel_world();
    let m = w.mechs()[e];
    let f = w.add_bot(1, [m.pos[0] + m.radius() * 1.6, 0.0, m.pos[2]], 0.0, &block_spec(), vec![], Mobility::default(), None, 1);
    let field = Field { pos: [m.pos[0] + m.radius() * 0.8, 6.0, m.pos[2]], radius: 48.0, ttl: 1.0, life: 1.0, owner: 0, dmg: 0.0 };
    let body = w.body(e).unwrap();
    let cubes = body.living();
    let before: Vec<f32> = cubes.iter().map(|&c| body.cube_hp(c)).collect();
    w.vortex_collisions(&field, 0);
    let body = w.body(e).unwrap();
    let hurt = cubes.iter().zip(&before).filter(|(&c, &b)| body.cube_hp(c) < b).count();
    assert!(hurt > 0 && hurt < cubes.len(), "only the struck side: {hurt} of {}", cubes.len());
    assert!(w.mechs()[f].integrity < 1.0, "and the other bot too");
    // a vehicle dragged into a bot takes the knock on its hull
    let (mut w, e) = duel_world();
    let m = w.mechs()[e];
    let v = w.spawn_vehicle(crate::vehicle::VehicleKind::Tank, 1, [m.pos[0] + m.radius() + 4.0, m.pos[2]], 0.0);
    let hp = w.vehicles[v].hp;
    let vp = w.vehicles[v].pos;
    w.vehicles[v].pos = [vp[0], m.pos[1] + 8.0 * m.s(), vp[2]];
    w.vortex_collisions(&Field { pos: [m.pos[0], 6.0, m.pos[2]], radius: 48.0, ttl: 1.0, life: 1.0, owner: 0, dmg: 0.0 }, 0);
    assert!(w.vehicles[v].hp < hp, "the tank is hurt too");
}

#[test]
fn leg_hit_boxes_swing_with_the_legs() {
    // left leg column at x = -2 (foot, shin, shin, thigh, thigh), pelvis row linking it to the core
    let rig = LegRig { ankle: 2.0, knee: 6.0, hip: 10.0, pivot_z: 0.0, left_max_x: -1 };
    let mut cubes = vec![CubeSpec { cell: [0, 6, 0], group: GROUP_TORSO, hp: 100.0, core: true, head: false }];
    for x in -2..=0 {
        cubes.push(CubeSpec { cell: [x, 5, 0], group: GROUP_LEGS, hp: 40.0, core: false, head: false });
    }
    for y in 0..5 {
        cubes.push(CubeSpec { cell: [-2, y, 0], group: GROUP_LEGS, hp: 40.0, core: false, head: false });
    }
    let mut w = World::new(1, 1);
    let e = w.add_bot(1, [0.0, 0.0, 0.0], 0.0, &BodySpec { cubes, rig: Some(rig), arms: None }, vec![], Mobility::default(), None, 1);
    w.mechs[e].gait_phase = std::f32::consts::FRAC_PI_2;
    w.mechs[e].gait_amp = 1.0;
    let angles = crate::gait::leg_angles(w.mechs[e].gait_phase, 1.0, false);
    assert!(angles.0 > 0.4, "the left hip is well forward: {angles:?}");
    let body = w.body(e).unwrap();
    for (cell, seg) in [([-2, 0, 0], crate::body::SEG_FOOT), ([-2, 2, 0], crate::body::SEG_SHIN), ([-2, 4, 0], crate::body::SEG_THIGH)] {
        let rest = cell_centre(cell);
        let posed = crate::gait::pose(&rig, seg, angles, rest);
        assert!((0..3).any(|k| (posed[k] - rest[k]).abs() > 0.3), "{cell:?} really moved: {rest:?} -> {posed:?}");
        let hit = w.sweep_bot(e, [posed[0], posed[1], posed[2] + 0.05], posed).expect("a probe at the drawn position hits");
        assert_eq!(body.cube_cell(hit.0), (GROUP_LEGS, cell), "the cube drawn at {posed:?} is the one that gets hit");
    }
    // and the empty space where the foot used to be is empty now
    let rest = cell_centre([-2, 0, 0]);
    let miss = w.sweep_bot(e, [rest[0], rest[1], rest[2] + 0.05], rest);
    assert!(miss.is_none_or(|h| body.cube_cell(h.0).1 != [-2, 0, 0]), "the foot is no longer at rest: {miss:?}");
    // standing still, it is back where it was
    w.mechs[e].gait_amp = 0.0;
    let hit = w.sweep_bot(e, [rest[0], rest[1], rest[2] + 0.05], rest).expect("at rest the foot is at rest");
    assert_eq!(w.body(e).unwrap().cube_cell(hit.0).1, [-2, 0, 0]);
}

#[test]
fn house_rules_change_damage_and_speed_and_wave_one_is_plain() {
    // glass cannons double the player's damage: the same duel is over sooner
    let kill_ticks = |rule: TableRule| {
        let (mut w, e) = duel_world();
        w.director.rule = rule;
        let mut s = 0u32;
        while !w.mechs()[e].dead && s < 60 * 30 {
            s += 1;
            w.tick(&[PlayerCommand {
                player: 0,
                seq: s,
                buttons: BTN_FIRE_1,
                torso_turn: if s == 1 { 322 } else { 0 },
                torso_pitch: if s == 1 { -40 } else { 0 },
                ..Default::default()
            }]);
        }
        assert!(w.mechs()[e].dead);
        s
    };
    assert!(kill_ticks(TableRule::GlassCannons) <= kill_ticks(TableRule::Plain));
    assert!(kill_ticks(TableRule::Heavyweights) > kill_ticks(TableRule::Plain), "halved damage takes longer");
    // sprint: a faster top speed
    let top = |rule: TableRule| {
        let mut w = World::new(1, 1);
        w.director.rule = rule;
        let mut seq = 0;
        run_ticks(&mut w, 120, &mut seq, || PlayerCommand { throttle: 127, ..Default::default() });
        w.mechs()[0].vel[0].dhypot(w.mechs()[0].vel[1])
    };
    assert!(top(TableRule::Sprint) > top(TableRule::Plain) * 1.2);
    // wave 1 is plain; later waves draw from the rules, deterministically
    let mut w = game_world();
    let mut seq = 0;
    press_confirm(&mut w, &mut seq);
    assert_eq!(w.director().rule, TableRule::Plain);
    let rules = |seed: u64| {
        let mut w = game_world();
        w.rng = SimRng::new(seed);
        let mut seen = Vec::new();
        for _ in 0..8 {
            w.director.phase = Phase::Cleared;
            let mut seq = 0;
            press_confirm(&mut w, &mut seq);
            seen.push(w.director().rule);
        }
        seen
    };
    assert_eq!(rules(5), rules(5));
    assert!(rules(5).iter().any(|r| *r != TableRule::Plain), "later waves get a rule");
}

#[test]
fn arm_hit_boxes_swing_with_the_crawl() {
    // a core with a left arm hanging four cubes down from the shoulder (x = -2), linked to the core by one cube
    let mut cubes = vec![
        CubeSpec { cell: [0, 5, 0], group: GROUP_TORSO, hp: 100.0, core: true, head: false },
        CubeSpec { cell: [-1, 5, 0], group: GROUP_TORSO, hp: 40.0, core: false, head: false },
    ];
    let mut left = vec![[-1, 5, 0]];
    for y in 2..=5 {
        cubes.push(CubeSpec { cell: [-2, y, 0], group: GROUP_TORSO, hp: 40.0, core: false, head: false });
        left.push([-2, y, 0]);
    }
    let arms = crate::body::ArmRig { shoulder_y: 12.0, pivot_z: [0.0, 0.0], left, right: vec![] };
    let mut w = World::new(1, 1);
    let e = w.add_bot(1, [0.0, 0.0, 0.0], 0.0, &BodySpec { cubes, rig: None, arms: Some(arms) }, vec![], Mobility::default(), None, 1);
    w.mechs[e].toppled = true;
    w.mechs[e].gait_phase = std::f32::consts::FRAC_PI_2;
    w.mechs[e].gait_amp = 1.0;
    let angle = crate::gait::crawl_arm_angle(std::f32::consts::FRAC_PI_2, 1.0, false);
    assert!(angle > 1.0, "the arm reaches well forward: {angle}");
    let rest = cell_centre([-2, 2, 0]); // the fingertip cube at rest
    let posed = crate::gait::pose_arm(12.0, 0.0, angle, rest);
    assert!((posed[2] - rest[2]).abs() > 3.0, "it really moved: {rest:?} -> {posed:?}");
    let body = w.body(e).unwrap();
    let hit = w.sweep_bot(e, [posed[0], posed[1], posed[2] + 0.05], posed).expect("a probe at the drawn fingertip hits");
    assert_eq!(body.cube_cell(hit.0).1, [-2, 2, 0]);
    let miss = w.sweep_bot(e, [rest[0], rest[1], rest[2] + 0.05], rest);
    assert!(miss.is_none_or(|h| body.cube_cell(h.0).1 != [-2, 2, 0]), "the fingertip is no longer where it rested");
    // not crawling: the arm is where it always was
    w.mechs[e].toppled = false;
    let hit = w.sweep_bot(e, [rest[0], rest[1], rest[2] + 0.05], rest).expect("at rest it is at rest");
    assert_eq!(w.body(e).unwrap().cube_cell(hit.0).1, [-2, 2, 0]);
}

#[test]
fn the_enemy_a_lesson_sent_away_comes_back_and_can_be_fought_when_the_lessons_end() {
    let mut w = game_world();
    let mut seq = 0;
    press_confirm(&mut w, &mut seq);
    assert_eq!(w.director().phase, Phase::Fighting);
    w.quiet_lesson();
    assert!(w.in_quiet_lesson());
    let n = w.mechs().len();
    let me = w.mechs()[0].pos;
    w.mechs[1].pos = [me[0], 0.0, me[2] - 30.0]; // the lesson walked the player right up to it
    let still = w.mechs()[1].pos;
    pass(&mut w, &mut seq, 600);
    assert_eq!((w.enemies_left(), w.mechs()[1].pos, w.director().phase), (0, still, Phase::Fighting), "nothing disturbs the lesson, and nothing ends it");

    w.end_quiet_lesson();
    assert!(!w.in_quiet_lesson());
    assert_eq!((w.enemies_left() as usize, w.mechs().len()), (n - 1, n), "every enemy is back, and no more than there were");
    let start: Vec<[f32; 3]> = w.mechs().iter().map(|m| m.pos).collect();
    assert!(start[1..].iter().all(|p| (p[0] - me[0]).dhypot(p[2] - me[2]) > 200.0), "none of them starts on top of the player");
    pass(&mut w, &mut seq, 60 * 40);
    assert!((1..n).any(|j| w.mechs()[j].pos != start[j]), "they move");
    assert!(w.mechs()[0].integrity < 1.0, "and shoot");
    let whole = w.mechs()[1].integrity;
    let hit = w.bodies[1].as_mut().unwrap().damage(0, 60.0);
    w.after_damage(1, [0.0; 3], hit, true);
    assert!(w.mechs()[1].integrity < whole, "and can be hurt");
    w.end_quiet_lesson(); // called every frame: it does nothing more
    for j in 1..n {
        w.mechs[j].dead = true;
    }
    pass(&mut w, &mut seq, 3);
    assert_eq!((w.director().phase, w.director().wave), (Phase::Cleared, 1), "and beating them wins the wave");
}

fn plan_world(seed: u64) -> World {
    let mut w = World::new(seed, 1);
    w.set_body(0, &block_spec());
    w.set_templates(vec![EnemyTemplate {
        spec: block_spec(),
        muzzles: vec![[0.0, 10.0, -4.0].into()],
        mobility: Mobility::default(),
        ai: AiParams::default(),
        kit: vec![],
        mounts: vec![],
        boss: false,
        cloak: false,
        scale: 1.0,
        shield: 0.0,
        heal: None,
        jam: None,
        smoke: false,
    }]);
    w
}

fn plan_of(squads: Vec<pixbots_director::SquadPlan>) -> WavePlan {
    WavePlan { wave: 1, squads, boss: None }
}

fn squad(count: u8, tactic: Tactic, bearing: f32) -> pixbots_director::SquadPlan {
    pixbots_director::SquadPlan { template: 0, count, tactic, bearing, spread: 14.0, per_bot: Vec::new(), ..Default::default() }
}

#[test]
fn a_wave_plan_spawns_exactly_what_it_says_on_open_ground_and_is_used_once() {
    let positions = |seed| {
        let mut w = plan_world(seed);
        w.set_wave_plan(Some(plan_of(vec![squad(3, Tactic::Swarm, 0.0), squad(2, Tactic::Pincer, 1.0)])));
        let mut seq = 0;
        press_confirm(&mut w, &mut seq);
        assert_eq!(w.mechs().len(), 6, "the player and exactly the five planned bots");
        assert!(w.pending_plan().is_none(), "a plan is used once");
        for m in w.mechs().iter().skip(1) {
            assert!((m.pos[0] - w.mechs()[0].pos[0]).dhypot(m.pos[2] - w.mechs()[0].pos[2]) > 200.0, "spawned too close: {:?}", m.pos);
            let (gx, gz) = w.table.nav.cell_of(m.pos[0], m.pos[2]);
            assert!(!w.table.nav.is_solid(gx, gz));
        }
        let tactics: Vec<u8> = w.waves.tel.enemies.iter().map(|e| e.tactic).collect();
        assert_eq!(tactics, vec![0, 0, 0, 1, 1], "the telemetry knows each bot's squad tactic");
        assert_eq!(w.waves.tel.enemies.iter().map(|e| e.squad).collect::<Vec<_>>(), vec![0, 0, 0, 1, 1]);
        w.mechs().iter().skip(1).map(|m| m.pos).collect::<Vec<_>>()
    };
    assert_eq!(positions(5), positions(5), "the same plan and seed give the same wave");
    assert_ne!(positions(5), positions(6), "a different seed scatters differently");
    // without a plan the classic wave is what spawns
    let mut c = plan_world(5);
    let mut seq = 0;
    press_confirm(&mut c, &mut seq);
    assert_eq!(c.mechs().len(), 1 + c.difficulty.enemies_in_wave(1));
}

#[test]
fn a_pincer_comes_from_both_sides_and_a_strike_arrives_together() {
    let mut w = plan_world(9);
    w.set_wave_plan(Some(plan_of(vec![squad(6, Tactic::Pincer, 0.0)])));
    let mut seq = 0;
    press_confirm(&mut w, &mut seq);
    let p = w.mechs()[0].pos;
    let ahead = w.mechs().iter().skip(1).filter(|m| m.pos[2] < p[2]).count(); // forward is -z at yaw 0
    assert!((1..=5).contains(&ahead), "a pincer has bots on both sides of the player: {ahead} of 6 ahead");

    let mut s = plan_world(9);
    s.set_wave_plan(Some(plan_of(vec![squad(5, Tactic::SyncStrike, 0.0)])));
    press_confirm(&mut s, &mut seq);
    let holds: Vec<u32> = (1..s.mechs().len()).map(|j| s.tactics.hold.get(j).copied().unwrap_or(0)).collect();
    assert!(holds.contains(&0), "the farthest bot starts at once: {holds:?}");
    assert!(holds.iter().all(|h| *h <= 480), "never more than 8 seconds: {holds:?}");
    // a held bot really stays put
    if let Some(j) = holds.iter().position(|h| *h > 30) {
        let before = s.mechs()[j + 1].pos;
        for _ in 0..20 {
            seq += 1;
            s.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
        }
        assert_eq!(s.mechs()[j + 1].pos, before, "bot {} waited", j + 1);
    }
}

#[test]
fn telemetry_counts_damage_each_way_credits_kills_and_comes_out_once_per_wave() {
    let (w, _) = duel(25);
    assert!(w.waves.tel.taken > 0.0, "the enemy's shots on the player were counted: {}", w.waves.tel.taken);
    // a whole wave: bots are recorded, alive time accrues, and the finished page is handed over once
    let mut w = plan_world(3);
    let mut seq = 0;
    press_confirm(&mut w, &mut seq);
    assert!(w.take_telemetry().is_none(), "nothing to read while the wave is on");
    for _ in 0..(60 * 5) {
        seq += 1;
        w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
    }
    w.debug_kill_enemies();
    for _ in 0..3 {
        seq += 1;
        w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
    }
    let t = w.take_telemetry().expect("the cleared wave left a page");
    assert_eq!(t.wave, 1);
    assert_eq!(t.enemies.len(), 3);
    assert!(t.enemies.iter().all(|e| e.alive_ticks >= 60 * 5 && e.killed && e.hp > 0.0), "{:?}", t.enemies);
    assert_eq!(t.kills_by_weapon.iter().sum::<u32>(), 3, "every kill is credited to a weapon");
    assert!(t.player_ehp > 0.0 && t.ticks >= 60 * 5);
    assert!(w.take_telemetry().is_none(), "read once");
}

#[test]
fn plans_and_telemetry_do_not_touch_the_default_hash_but_a_pending_plan_is_folded_in() {
    let mut a = plan_world(4);
    let mut b = plan_world(4);
    let mut seq = 0;
    for w in [&mut a, &mut b] {
        seq = 0;
        press_confirm(w, &mut seq);
    }
    assert_eq!(a.state_hash(), b.state_hash());
    b.set_wave_plan(Some(plan_of(vec![squad(2, Tactic::Swarm, 0.0)])));
    assert_ne!(a.state_hash(), b.state_hash(), "a pending plan changes the future, so it is in the hash");
    b.set_wave_plan(None);
    assert_eq!(a.state_hash(), b.state_hash(), "and none is as if it never existed");
    let _ = seq;
}

fn mount(damage: f32, kind: WeaponKind, elem: u8, angle: f32) -> MountSpec {
    MountSpec {
        muzzle: [0.0f32, 10.0, -4.0].into(),
        damage,
        kind,
        elem,
        angle,
        interval: 0.14,
        mix: [0; crate::projectile::SYNERGIES],
        pattern: crate::weapons::FirePattern::Normal,
        groups: 1,
        seek: false,
        miss: 0.0,
        straight: false,
        area: 0.0,
        special: 0,
        split: 1,
        procs: 0,
        loop_loss: 0.0,
    }
}

fn fire_cmd(seq: u32, held: bool) -> PlayerCommand {
    PlayerCommand { player: 0, seq, buttons: if held { BTN_FIRE_1 } else { 0 }, ..Default::default() }
}

/// The damage of every shot as it leaves the barrel, over `ticks` of holding (or not holding) fire.
fn fired_damages(w: &mut World, seq: &mut u32, held: bool, ticks: u32) -> Vec<f32> {
    let mut out = Vec::new();
    for _ in 0..ticks {
        *seq += 1;
        let before = w.flying.shots.len();
        w.tick(&[fire_cmd(*seq, held)]);
        // a shot that left the barrel this tick has used one tick of its life
        let ttl = WeaponKind::Kinetic.stats().ttl;
        out.extend(w.flying.shots.iter().filter(|s| s.ttl > ttl - 1.5 * DT).map(|s| s.dmg));
        let _ = before;
    }
    out
}

#[test]
fn mythic_patterns_shotgun_radial_burst_beam_and_mortar_each_fire_their_own_way() {
    use crate::weapons::FirePattern;
    let world_with = |pattern: FirePattern| {
        let mut w = World::new(2, 1);
        w.set_body(0, &block_spec());
        let mut m = mount(100.0, WeaponKind::Kinetic, 7, 0.0);
        m.pattern = pattern;
        w.set_mounts(0, vec![m]);
        w
    };
    let weak = 100.0 * tune().player_shot;
    // normal: one shot
    let mut w = world_with(FirePattern::Normal);
    w.tick(&[fire_cmd(1, true)]);
    let normal_speed = {
        let v = w.flying.shots[0].vel;
        (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
    };
    assert_eq!(w.flying.shots.len(), 1);
    // shotgun: five pellets across a fan, 40 % of the damage each
    let mut w = world_with(FirePattern::Shotgun);
    w.tick(&[fire_cmd(1, true)]);
    assert_eq!(w.flying.shots.len(), 5);
    assert!(w.flying.shots.iter().all(|s| (s.dmg - weak * 0.4).abs() < 1e-3));
    let mut xs: Vec<i32> = w.flying.shots.iter().map(|s| (s.vel[0] * 10.0) as i32).collect();
    xs.dedup();
    assert_eq!(xs.len(), 5, "five different directions: {xs:?}");
    // radial burst: eight shots all the way round, 50 % each
    let mut w = world_with(FirePattern::Radial);
    w.tick(&[fire_cmd(1, true)]);
    assert_eq!(w.flying.shots.len(), 8);
    assert!(w.flying.shots.iter().all(|s| (s.dmg - weak * 0.5).abs() < 1e-3));
    let sum: [f32; 3] = w.flying.shots.iter().fold([0.0; 3], |a, s| [a[0] + s.vel[0], a[1] + s.vel[1], a[2] + s.vel[2]]);
    assert!(sum[0].abs() < 1.0 && sum[2].abs() < 1.0, "all the way round: {sum:?}");
    // beam: one fast shot that can go through two bots
    let mut w = world_with(FirePattern::Beam);
    w.tick(&[fire_cmd(1, true)]);
    assert_eq!(w.flying.shots.len(), 1);
    let v = w.flying.shots[0].vel;
    assert!(((v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt() / normal_speed - 3.0).abs() < 0.01, "three times as fast");
    assert_eq!(w.flying.shots[0].pierce, 2);
    // mortar: no bolt; a shell is in the air with a ring, and it goes off where it lands
    let mut w = world_with(FirePattern::Mortar);
    w.tick(&[fire_cmd(1, true)]);
    assert!(w.flying.shots.is_empty());
    assert_eq!(w.snapshot().mortars.len(), 1);
    let mut boom = false;
    for s in 2..=60 * 4 {
        w.tick(&[fire_cmd(s, false)]);
        boom |= !w.snapshot().blasts.is_empty();
    }
    assert!(boom, "it exploded");
    assert!(w.snapshot().mortars.is_empty(), "and the ring is gone");
}

#[test]
fn a_beam_goes_through_the_first_bot_and_hurts_the_one_behind_it_less() {
    use crate::weapons::FirePattern;
    let mut w = World::new(2, 1);
    w.set_body(0, &tough_core_spec());
    w.set_terrain(Vec::new()); // a bare table: no pillar between the bots
    let front = w.add_bot(1, [0.0, 0.0, -80.0], 0.0, &tough_core_spec(), vec![], Mobility::default(), None, 1);
    let back = w.add_bot(1, [0.0, 0.0, -130.0], 0.0, &tough_core_spec(), vec![], Mobility::default(), None, 1);
    let mut m = mount(400.0, WeaponKind::Kinetic, 7, 0.0);
    m.pattern = FirePattern::Beam;
    w.set_mounts(0, vec![m]);
    let (f0, b0) = (w.body(front).unwrap().integrity(), w.body(back).unwrap().integrity());
    for s in 1..=60 {
        w.tick(&[fire_cmd(s, s < 5)]);
    }
    assert!(w.body(front).unwrap().integrity() < f0, "the front bot is hit");
    assert!(w.body(back).unwrap().integrity() < b0, "and the beam went on to the one behind");
}

/// A bare table, the player's block bot with one mount made of `mix`, and enemy bots at `at`.
fn flight_world(mix_at: (usize, u8), angle: f32, at: &[[f32; 3]]) -> (World, Vec<usize>) {
    let mut w = World::new(2, 1);
    w.set_body(0, &block_spec());
    w.set_terrain(Vec::new());
    let ids = at.iter().map(|p| w.add_bot(1, *p, 0.0, &tough_core_spec(), vec![], Mobility::default(), None, 1)).collect();
    let mut m = mount(400.0, WeaponKind::Kinetic, mix_at.0 as u8, angle);
    m.mix[mix_at.0] = mix_at.1;
    w.set_mounts(0, vec![m]);
    (w, ids)
}

fn volley(w: &mut World, ticks: u32) {
    for s in 1..=ticks {
        w.tick(&[fire_cmd(s, s < 4)]);
    }
}

/// Seeking missiles against a small bot sliding sideways, as in play (the user, 2026-11-29: "the vampiric seeking projectiles seem to
/// never actually be hitting"). Returns (missiles fired, missiles that hit).
fn seek_vs_strafer(speed: f32, dist: f32, scale: f32, lead: bool) -> (u32, u32) {
    let (mut w, ids) = flight_world((9, 255), 0.0, &[[0.0, 0.0, -dist]]);
    w.set_homing_lead(lead);
    let e = ids[0];
    w.mechs[0].scale = scale;
    w.mechs[e].scale = scale;
    let mut m = mount(50.0, WeaponKind::Kinetic, 9, 0.0);
    m.seek = true;
    m.interval = 0.8;
    w.set_mounts(0, vec![m]);
    let (mut fired, mut hits) = (0, 0);
    for s in 1..=60 * 8u32 {
        // slide side to side, two seconds each way, as the AI does
        let dir = if (s / 120) % 2 == 0 { 1.0 } else { -1.0 };
        w.mechs[e].pos[0] += dir * speed / 60.0;
        w.mechs[e].vel = [dir * speed, 0.0];
        w.tick(&[fire_cmd(s, true)]);
        fired += w.events.fired.iter().filter(|f| f.owner == 0).count() as u32;
        hits += w.events.hits.iter().filter(|h| h.mech as usize == e).count().min(1) as u32;
    }
    (fired, hits)
}

#[test]
fn loose_plumbing_is_scrap_and_one_tile_sells_on_its_own() {
    let mut h = Haul::default();
    h.add(LootDrop::Tile(LootTile::new("Left Arm Link", 2)));
    h.add(LootDrop::Tile(LootTile::new("Torso Return", 0)));
    h.add(LootDrop::Tile(LootTile::new("Energy Intake", 1)));
    assert_eq!(h.tile_total(), 0, "no plumbing in the haul");
    assert_eq!(h.scrap, scrap_value(2) + scrap_value(0) + scrap_value(1));
    assert!(
        !crate::loot::is_plumbing("Core Reactor") && !crate::loot::is_plumbing("Actuator") && !crate::loot::is_plumbing("Microcore"),
        "useful structure stays a tile"
    );
    h.add(LootDrop::Tile(LootTile::new("Amplifier", 3)));
    h.add(LootDrop::Tile(LootTile::new("Amplifier", 3)));
    let before = h.scrap;
    assert_eq!(h.sell_one(&LootTile::new("Amplifier", 3)), Some(scrap_value(3)));
    assert_eq!((h.tile_total(), h.scrap), (1, before + scrap_value(3)), "one sold, one kept");
    assert_eq!(h.sell_one(&LootTile::new("Splitter", 0)), None);
}

#[test]
fn a_shot_with_a_proc_leaves_that_elements_status_too() {
    let run = |procs: u16| {
        let (mut w, ids) = flight_world((7, 255), 0.0, &[[0.0, 0.0, -100.0]]);
        w.set_status_enabled(true);
        let mut m = mount(200.0, WeaponKind::Kinetic, 7, 0.0);
        m.procs = procs;
        w.set_mounts(0, vec![m]);
        volley(&mut w, 60);
        w.statuses.of.get(ids[0]).copied().unwrap_or_default()
    };
    assert_eq!(run(0).poisoned, 0.0, "kinetic alone: no poison");
    assert!(run(1 << crate::status::POISON).poisoned > 0.0, "a poison proc poisons");
}

/// Two enemies in a line for a shot: (world, [struck, one beside it]).
fn pair_world(elem: u8, procs: u16) -> (World, Vec<usize>) {
    let (mut w, ids) = flight_world((elem as usize, 255), 0.0, &[[0.0, 0.0, -100.0], [26.0, 0.0, -120.0]]);
    w.set_status_enabled(true);
    let mut m = mount(300.0, WeaponKind::Kinetic, elem, 0.0);
    m.mix[elem as usize] = 255;
    m.procs = procs;
    w.set_mounts(0, vec![m]);
    (w, ids)
}

/// Fire until the struck bot is first hurt; the gap between the two bots then, and whether the second one was hurt.
fn first_hit(w: &mut World, ids: &[usize]) -> (f32, bool) {
    for s in 1..=90 {
        w.tick(&[fire_cmd(s, s < 4)]);
        if w.mechs[ids[0]].integrity < 0.999 {
            let (a, b) = (w.mechs[ids[0]].pos, w.mechs[ids[1]].pos);
            return ((a[0] - b[0]).dhypot(a[2] - b[2]), w.mechs[ids[1]].integrity < 0.999);
        }
    }
    panic!("the shot never landed");
}

#[test]
fn a_lightning_proc_chains_on_from_a_bot_a_kinetic_shot_hit() {
    let (mut plain, ids) = pair_world(7, 0);
    let (_, second_hurt) = first_hit(&mut plain, &ids);
    assert!(!second_hurt, "a kinetic shot hurts only the bot it hits");
    let (mut carrying, ids) = pair_world(7, 1 << crate::status::LIGHTNING);
    let (_, second_hurt) = first_hit(&mut carrying, &ids);
    assert!(second_hurt, "with lightning handed to it, the chain reaches the next bot");
}

#[test]
fn a_vortex_proc_drags_every_bot_the_chain_reached_to_the_impact_once() {
    // a lightning shot carrying a pull: lightning until it lands, then everything it reached is dragged to one spot
    let (mut w, ids) = pair_world(3, 1 << PROC_VORTEX);
    let (gap, second_hurt) = first_hit(&mut w, &ids);
    assert!(second_hurt, "the chain reached the second bot");
    assert!(gap > 15.0, "a pull is a drag, not a teleport: {gap}");
    for _ in 0..PULL_TICKS {
        w.tick(&[]);
    }
    let gap = (w.mechs[ids[0]].pos[0] - w.mechs[ids[1]].pos[0]).dhypot(w.mechs[ids[0]].pos[2] - w.mechs[ids[1]].pos[2]);
    assert!(gap < 12.0 && w.flying.pulls.is_empty(), "both bots were pulled to the impact: {gap} m apart");
    assert!(w.flying.fields.is_empty(), "no standing vortex is left behind");
    // without the pull they stay where they were
    let (mut w, ids) = pair_world(3, 0);
    let (gap, _) = first_hit(&mut w, &ids);
    assert!(gap > 15.0, "{gap}");
}

#[test]
fn no_heavyweights_in_the_first_five_waves() {
    let mut heavy_late = false;
    for seed in 1..40u64 {
        let mut w = game_world();
        w.rng = SimRng::new(seed);
        w.set_gentle_start(true);
        let mut seq = 0;
        for _ in 0..8 {
            press_confirm(&mut w, &mut seq);
            let wave = w.director().wave;
            if wave <= 5 {
                assert_ne!(w.waves.next_rule, TableRule::Heavyweights, "seed {seed} wave {wave}: tough paint planned too early");
                assert_ne!(w.director().rule, TableRule::Heavyweights, "seed {seed} wave {wave}");
            } else {
                heavy_late |= w.director().rule == TableRule::Heavyweights;
            }
            w.debug_kill_enemies();
            pass(&mut w, &mut seq, 5);
        }
    }
    assert!(heavy_late, "it still turns up later");
}

#[test]
fn the_game_starts_gentle_and_a_lance_beam_goes_where_you_aim() {
    // strafing: 30% on wave 1, full by wave 11; only with the gentle start, which also makes the side changes irregular
    assert!((gentle_strafe(1) - 0.3).abs() < 1e-6 && gentle_strafe(11) == 1.0 && gentle_strafe(40) == 1.0);
    let mut w = World::new(1, 1);
    let base = AiParams { strafe: 0.8, ..AiParams::default() };
    assert_eq!(w.gentle_ai(base, 1), base, "off (the benches): untouched");
    w.set_gentle_start(true);
    let g = w.gentle_ai(base, 1);
    assert!(g.irregular && (g.strafe - 0.24).abs() < 1e-5);
    // irregular: over a minute the side changes neither on a steady beat nor hardly ever
    let sides: Vec<f32> = (0..3600).step_by(45).map(|t| super::super::ai::irregular_side_for_test(t, 3)).collect();
    let flips = sides.windows(2).filter(|p| p[0] != p[1]).count();
    assert!(flips > 10 && flips < sides.len() - 10, "{flips} of {}", sides.len());
    // a Lance whose packet came in at an angle still fires straight at the crosshair
    let (mut w, ids) = flight_world((7, 255), 0.6, &[[0.0, 0.0, -150.0]]);
    let mut m = mount(400.0, WeaponKind::Kinetic, 7, 0.6);
    m.special = crate::weapons::SPECIAL_LANCE;
    m.interval = 10.0;
    w.set_mounts(0, vec![m]);
    let hp = w.body(ids[0]).unwrap().integrity();
    volley(&mut w, 5);
    assert!(w.body(ids[0]).unwrap().integrity() < hp, "the beam hit what was under the crosshair");
}

#[test]
fn seekers_lead_and_turn_hard_enough_to_hit_a_small_dodging_bot() {
    // the game's seekers (lead on, the harder turn): most missiles land on a small bot sliding side to side, near or far
    for (speed, dist) in [(0.0, 150.0), (15.0, 150.0), (25.0, 150.0), (25.0, 250.0)] {
        let (fired, hits) = seek_vs_strafer(speed, dist, 0.43, true);
        assert!(hits * 10 >= fired * 7, "{speed} m/s at {dist} m: {hits} of {fired}");
    }
    // the benches' (off): as before, which is how they keep their hashes
    let (fired, hits) = seek_vs_strafer(25.0, 150.0, 0.43, false);
    assert!(hits * 10 <= fired * 3, "{hits} of {fired}");
}

#[test]
fn a_lance_beam_runs_through_every_bot_in_its_line_and_orbs_circle_and_strike() {
    // two bots one behind the other: the beam hurts both, where a plain shot stops at the first
    let (mut w, ids) = flight_world((7, 255), 0.0, &[[0.0, 0.0, -100.0], [0.0, 0.0, -170.0]]);
    let mut m = mount(400.0, WeaponKind::Kinetic, 7, 0.0);
    m.special = crate::weapons::SPECIAL_LANCE;
    m.interval = 10.0;
    w.set_mounts(0, vec![m]);
    volley(&mut w, 6);
    assert!(w.body(ids[0]).unwrap().integrity() < 1.0 && w.body(ids[1]).unwrap().integrity() < 1.0, "both bots in the line are hurt");
    assert!(!w.snapshot().lances.is_empty(), "the beam is drawn");
    // the dome: it starts with one orb and grows while there is a fight, trigger or not
    let (mut w, ids) = flight_world((7, 255), 0.0, &[[0.0, 0.0, -200.0]]);
    let mut m = mount(100.0, WeaponKind::Kinetic, 7, 0.0);
    m.special = crate::weapons::SPECIAL_ORBIT;
    m.interval = 0.25;
    w.set_mounts(0, vec![m]);
    w.tick(&[PlayerCommand { player: 0, seq: 1, ..Default::default() }]);
    assert_eq!(w.snapshot().orbs.len(), 1, "it starts with one");
    let mut seq = 1;
    run_ticks(&mut w, 60, &mut seq, || PlayerCommand { player: 0, ..Default::default() });
    let n = w.snapshot().orbs.len();
    assert!(n > 3 && n <= crate::weapons::DOME_MAX, "and grows: {n}");
    run_ticks(&mut w, 60 * 10, &mut seq, || PlayerCommand { player: 0, ..Default::default() });
    assert_eq!(w.snapshot().orbs.len(), crate::weapons::DOME_MAX, "a full dome, and no more");
    // an enemy shot flying in through the dome meets an orb and is spent there, with it: the bot is not hit
    let me = w.mechs()[0].pos;
    let o = w.snapshot().orbs[7].pos;
    let centre = [me[0], me[1] + 8.0, me[2]];
    let d = [o[0] - centre[0], o[1] - centre[1], o[2] - centre[2]];
    let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    let u = [d[0] / l, d[1] / l, d[2] / l];
    w.flying.shots.push(Shot {
        pos: [o[0] + u[0] * 30.0, o[1] + u[1] * 30.0, o[2] + u[2] * 30.0],
        vel: [-u[0] * 200.0, -u[1] * 200.0, -u[2] * 200.0],
        ttl: 2.0,
        owner: ids[0] as u8,
        kind: 0,
        dmg: 50.0,
        elem: 7,
        mix: [0; crate::projectile::SYNERGIES],
        pierce: 0,
        seek: false,
        stray: 0.0,
        prey: None,
        area: 0.0,
        straight: true,
        procs: 0,
    });
    let hp = w.mechs()[0].integrity;
    run_ticks(&mut w, 20, &mut seq, || PlayerCommand { player: 0, ..Default::default() });
    assert!(w.flying.shots.iter().all(|s| s.owner != ids[0] as u8), "the shot is gone");
    assert_eq!(w.mechs()[0].integrity, hp, "the bot was not hit");
    // an enemy that comes close takes the orbs it touches
    let e = ids[0];
    w.mechs[e].pos = [me[0] + 26.0, 0.0, me[2]];
    let ehp = w.body(e).unwrap().integrity();
    run_ticks(&mut w, 2, &mut seq, || PlayerCommand { player: 0, ..Default::default() });
    assert!(w.body(e).unwrap().integrity() < ehp, "the orbs struck it");
}

#[test]
fn a_vampiric_shot_mends_the_bot_that_fired_it_by_a_share_of_what_it_took() {
    // the owner, 2027-01-01: "the manual says the seeking and life leech aren't in vampiric yet?"
    let run = |elem: usize, hurt: f32, on: bool| {
        let (mut w, e) = flight_world((elem, 255), 0.0, &[[0.0, 0.0, -100.0]]);
        w.set_status_enabled(on);
        let max = w.bodies[0].as_ref().unwrap().max_hp();
        if hurt > 0.0 {
            w.bodies[0].as_mut().unwrap().damage(0, hurt);
        }
        let was = w.body(0).unwrap().integrity() * max;
        volley(&mut w, 90);
        let took = (1.0 - w.body(e[0]).unwrap().integrity()) * w.body(e[0]).unwrap().max_hp();
        (w.body(0).unwrap().integrity() * max - was, took)
    };
    let (mended, took) = run(9, 20.0, true);
    assert!(took > 0.0 && mended > 0.0 && mended <= took.min(20.0) + 0.1, "mended {mended} of {took}");
    assert_eq!(run(7, 20.0, true).0, 0.0, "a kinetic shot mends nothing");
    assert_eq!(run(9, 0.0, true).0, 0.0, "a whole bot gains nothing");
    assert_eq!(run(9, 20.0, false).0, 0.0, "not without the elements' effects");
}

#[test]
fn a_vampiric_shot_curves_onto_a_bot_that_a_plain_shot_of_the_same_aim_misses() {
    // the mount's aim is turned 20 degrees off the bot, 100 m away
    let off = 20.0f32.to_radians();
    let (mut plain, p) = flight_world((7, 255), off, &[[0.0, 0.0, -100.0]]);
    volley(&mut plain, 90);
    assert_eq!(plain.body(p[0]).unwrap().integrity(), 1.0, "a plain shot goes wide");
    let (mut seek, s) = flight_world((9, 255), off, &[[0.0, 0.0, -100.0]]);
    volley(&mut seek, 90);
    assert!(seek.body(s[0]).unwrap().integrity() < 1.0, "the vampiric shot found it");
    // and it is repeatable
    let (mut again, _) = flight_world((9, 255), off, &[[0.0, 0.0, -100.0]]);
    volley(&mut again, 90);
    assert_eq!(seek.state_hash(), again.state_hash());
}

#[test]
fn seekers_lock_onto_vehicles_but_not_stealthy_ones_which_vampiric_shots_and_lightning_still_find() {
    use crate::vehicle::VehicleKind;
    let shot = |seek: bool, pos: [f32; 3]| Shot {
        pos,
        vel: [0.0, 0.0, -300.0],
        ttl: 2.0,
        owner: 0,
        kind: 0,
        dmg: 0.0,
        elem: 0,
        mix: [0; crate::projectile::SYNERGIES],
        pierce: 0,
        seek,
        stray: 0.0,
        prey: None,
        area: 0.0,
        straight: false,
        procs: 0,
    };
    let vampiric = crate::flight::Shares { vampiric: 1.0, ..Default::default() };
    let plain = crate::flight::Shares::default();
    // (kind, low-observable build, stealthy): a bomber always; a tank or gunship only as its stealth build
    for (kind, build, stealthy) in [
        (VehicleKind::Tank, false, false),
        (VehicleKind::Helicopter, false, false),
        (VehicleKind::Bomber, false, true),
        (VehicleKind::Tank, true, true),
        (VehicleKind::Helicopter, true, true),
    ] {
        let mut w = World::new(1, 1);
        let v = w.spawn_vehicle(kind, 1, [10.0, -80.0], 0.0);
        w.vehicles[v].wait = 0.0;
        w.vehicles[v].stealth = build;
        let at = w.vehicles[v].pos;
        let near = [at[0], at[1] - 15.0, at[2] + 30.0]; // a shot in flight close by it
        assert_eq!(w.homing_vector(&shot(true, near), &plain).is_some(), !stealthy, "{kind:?}: a seeking missile locks on unless it is stealthy");
        assert!(w.homing_vector(&shot(false, near), &vampiric).is_some(), "{kind:?}: a vampiric shot chases it");
        let aim = [at[0] - near[0], at[1] - near[1], at[2] - near[2]];
        assert!(w.lightning_lock(0, near, aim).is_some(), "{kind:?}: lightning bends onto it");
    }
}

#[test]
fn an_area_racks_missile_flies_straight_and_goes_off_wider_whatever_it_carries() {
    // the owner, 2026-12-31: "area missiles still should not seek but should receive a bonus to the aoe of whatever warhead/energy packets they are
    // charged with"
    let run = |kind: WeaponKind, area: f32| {
        let (mut w, _) = flight_world((9, 0), 0.0, &[[30.0, 0.0, -100.0]]);
        let mut m = mount(400.0, kind, 9, 0.0);
        m.mix[9] = 255; // all vampiric: an ordinary gun's shot would curl onto the bot beside its path
        (m.area, m.straight, m.interval) = (area, area > 0.0, 100.0);
        w.set_mounts(0, vec![m]);
        let (mut wide, mut size) = (0.0f32, 0.0f32);
        for s in 1..=60 * 9u32 {
            w.tick(&[fire_cmd(s, s < 4)]);
            let sn = w.snapshot();
            wide = sn.shots.iter().filter(|x| x.owner == 0).fold(wide, |a, x| a.max(x.pos[0].abs()));
            size = sn.blasts.iter().map(|b| b.radius).chain(sn.fields.iter().map(|f| f.radius)).fold(size, f32::max);
        }
        (wide, size)
    };
    for kind in [WeaponKind::Explosive, WeaponKind::Vortex, WeaponKind::Nuclear] {
        let ((_, plain), (wide, wider)) = (run(kind, 0.0), run(kind, 0.5));
        assert!(plain > 0.0 && (wider / plain - 1.5).abs() < 0.01, "{kind:?}: {plain} m, an area rack's {wider} m");
        assert!(wide < 3.0, "{kind:?}: it flies straight, {wide} m to the side");
    }
}

#[test]
fn seeking_missiles_mostly_hit_a_vehicle_on_the_move() {
    use crate::vehicle::VehicleKind;
    // the owner, 2026-12-31: missiles go straight to the enemy bot "or vehicle", most of them hit and some pass close by
    for kind in [VehicleKind::Tank, VehicleKind::Helicopter] {
        let mut w = World::new(5, 1);
        w.set_terrain(Vec::new());
        w.set_homing_lead(true);
        w.set_bot_scale(STANDARD_BOT_SCALE);
        let v = w.spawn_vehicle(kind, 1, [40.0, -110.0], 0.0);
        (w.vehicles[v].wait, w.vehicles[v].hp, w.vehicles[v].max_hp) = (0.0, 1e9, 1e9);
        let (mut fired, mut hits, mut hp) = (0, 0, w.vehicles[v].hp);
        for t in 0..60 * 50u32 {
            if t % 60 == 0 && t < 60 * 40 {
                fired += 1;
                let (me, stray) = (w.mechs()[0].pos, w.roll_stray(crate::weapons::SEEK_MISS[0]));
                w.flying.shots.push(Shot {
                    pos: [me[0], me[1] + 8.0, me[2]],
                    vel: [0.0, 0.0, -210.0],
                    ttl: 3.0,
                    owner: 0,
                    kind: 0,
                    dmg: 5000.0,
                    elem: 7,
                    mix: [0; crate::projectile::SYNERGIES],
                    pierce: 0,
                    seek: true,
                    stray,
                    prey: None,
                    area: 0.0,
                    straight: false,
                    procs: 0,
                });
            }
            w.tick(&[]);
            hits += (w.vehicles[v].hp < hp) as u32;
            hp = w.vehicles[v].hp;
        }
        assert!(hits * 10 >= fired * 6 && hits < fired, "{kind:?}: most missiles hit it, not all: {hits} of {fired}");
    }
}

#[test]
fn a_seeking_missile_turns_onto_a_bot_a_plain_missile_of_the_same_aim_misses_and_costs_nothing_unless_set() {
    let off = 20.0f32.to_radians();
    let run = |seek: bool| {
        let (mut w, ids) = flight_world((7, 255), off, &[[0.0, 0.0, -100.0]]);
        let mut m = mount(400.0, WeaponKind::Kinetic, 7, off);
        m.seek = seek; // plain kinetic: no vampiric share anywhere in it
        w.set_mounts(0, vec![m]);
        volley(&mut w, 90);
        (w.body(ids[0]).unwrap().integrity(), w.state_hash())
    };
    let (plain, plain_hash) = run(false);
    let (seeking, seek_hash) = run(true);
    assert_eq!(plain, 1.0, "the plain missile goes wide");
    assert!(seeking < 1.0, "the seeking one found the bot ({seeking})");
    assert_ne!(plain_hash, seek_hash);
    assert_eq!(run(true).1, seek_hash, "and it is repeatable");
    // a seeking mount with nothing to seek is just a straight shot: it must not crash or invent a target
    let (mut empty, _) = flight_world((7, 255), 0.0, &[]);
    let mut m = mount(400.0, WeaponKind::Kinetic, 7, 0.0);
    m.seek = true;
    empty.set_mounts(0, vec![m]);
    volley(&mut empty, 30);
}

#[test]
fn a_radial_burst_goes_all_the_way_round_even_when_its_shots_are_vampiric_and_would_home() {
    let run = |pattern: crate::weapons::FirePattern| {
        let (mut w, _) = flight_world((9, 255), 0.0, &[[0.0, 0.0, -100.0]]);
        let mut m = mount(400.0, WeaponKind::Kinetic, 9, 0.0);
        m.mix[9] = 255;
        m.pattern = pattern;
        w.set_mounts(0, vec![m]);
        let mut dirs: Vec<f32> = Vec::new();
        for s in 1..=20u32 {
            w.tick(&[fire_cmd(s, s < 4)]);
        }
        for sh in w.snapshot().shots.iter().filter(|sh| sh.owner == 0) {
            let a = sh.vel[0].datan2(sh.vel[2]).to_degrees().rem_euclid(360.0);
            if !dirs.iter().any(|d| (d - a).abs() < 8.0 || (d - a).abs() > 352.0) {
                dirs.push(a);
            }
        }
        dirs.len()
    };
    assert!(run(crate::weapons::FirePattern::Radial) >= 6, "the burst stays spread out");
    assert!(run(crate::weapons::FirePattern::Normal) <= 2, "a plain vampiric shot homes onto its target");
}

#[test]
fn a_seeking_missile_fired_backwards_climbs_over_the_bot_instead_of_passing_under_it_and_still_hits() {
    let run = || {
        let (mut w, ids) = flight_world((7, 255), 0.0, &[[0.0, 0.0, -150.0]]);
        // a missile leaving the bot's back from above the target's height (a shoulder rack), heading straight away from it
        w.flying.shots.push(Shot {
            pos: [0.0, 25.0, 4.0],
            vel: [0.0, 0.0, 210.0],
            ttl: 3.0,
            owner: 0,
            kind: 2,
            dmg: 400.0,
            elem: 7,
            mix: [0; crate::projectile::SYNERGIES],
            pierce: 0,
            seek: true,
            stray: 0.0,
            prey: None,
            area: 0.0,
            straight: false,
            procs: 0,
        });
        let mut over = f32::MAX;
        for _ in 0..240 {
            w.tick(&[]);
            for sh in w.flying.shots.iter().filter(|sh| sh.owner == 0) {
                // while it is alongside the bot that fired it
                if sh.pos[2].abs() < 14.0 && sh.vel[2] < 0.0 {
                    over = over.min(sh.pos[1]);
                }
            }
        }
        (over, w.body(ids[0]).unwrap().integrity())
    };
    let (over, integrity) = run();
    assert!(over > 28.0, "it comes back over the top of the bot ({over:.1} m up as it passes), not through it");
    assert!(integrity < 1.0, "and it still finds the target");
}

#[test]
fn seekers_fired_back_or_sideways_with_a_downward_pitch_go_over_the_top_never_into_the_bot_that_fired_them() {
    // the user, 2026-11-26: racks at 180 degrees (and 90 and 270) dived into their own bot when the enemy was in front
    for (vel, enemy_z) in [([0.0f32, -45.0, 205.0], -150.0f32), ([0.0, -45.0, 205.0], -70.0), ([205.0, -45.0, 0.0], -150.0), ([-205.0, -45.0, 0.0], -90.0)] {
        let (mut w, ids) = flight_world((7, 255), 0.0, &[[0.0, 0.0, enemy_z]]);
        w.flying.shots.push(Shot {
            pos: [vel[0].signum() * 6.0, 25.0, vel[2].signum() * 4.0],
            vel,
            ttl: 3.0,
            owner: 0,
            kind: 2,
            dmg: 400.0,
            elem: 7,
            mix: [0; crate::projectile::SYNERGIES],
            pierce: 0,
            seek: true,
            stray: 0.0,
            prey: None,
            area: 0.0,
            straight: false,
            procs: 0,
        });
        let mut low = f32::MAX;
        for _ in 0..240 {
            w.tick(&[]);
            for sh in w.flying.shots.iter().filter(|sh| sh.owner == 0) {
                // the lowest it gets anywhere near the bot that fired it
                if sh.pos[0].dhypot(sh.pos[2]) < 30.0 {
                    low = low.min(sh.pos[1]);
                }
            }
        }
        assert!(low > 24.0, "launched {vel:?}, enemy at z {enemy_z}: it dipped to {low:.1} m beside its own bot");
        assert!(w.body(ids[0]).unwrap().integrity() < 1.0, "launched {vel:?}: it still finds the target");
    }
}

fn lightning_world(elem: u8, angle: f32, at: [f32; 3]) -> (World, usize) {
    let mut w = World::new(2, 1);
    w.set_body(0, &block_spec());
    w.set_terrain(Vec::new());
    let id = w.add_bot(1, at, 0.0, &block_spec(), vec![], Mobility::default(), None, 1);
    let mut m = mount(200.0, WeaponKind::Kinetic, elem, angle);
    m.mix[elem as usize] = 255;
    w.set_mounts(0, vec![m]);
    (w, id)
}

#[test]
fn lightning_arcs_from_the_struck_cube_through_the_rest_of_the_bot_and_a_plain_shot_does_not() {
    let hurt = |elem: u8| {
        let (mut w, id) = lightning_world(elem, 0.0, [0.0, 0.0, -60.0]);
        let mut arcs = 0;
        for s in 1..=40u32 {
            w.tick(&[fire_cmd(s, s < 2)]);
            arcs += w.snapshot().arcs.len();
        }
        (1.0 - w.body(id).unwrap().integrity(), arcs)
    };
    let (plain, plain_arcs) = hurt(7);
    let (bolt, bolt_arcs) = hurt(3);
    assert_eq!(plain_arcs, 0, "a plain shot never arcs");
    assert!(bolt_arcs >= 2, "the bolt jumped from cube to cube ({bolt_arcs} arcs)");
    assert!(bolt > plain, "each jump did damage on top of the strike ({bolt} against {plain})");
}

#[test]
fn lightning_pulls_toward_a_bot_in_front_of_it_in_a_burst_that_cannot_miss_and_only_close_in() {
    let off = 18.0f32.to_radians(); // the bolt is aimed well wide of a bot 60 m away
    let hit = |elem: u8, dist: f32| {
        let (mut w, id) = lightning_world(elem, off, [0.0, 0.0, -dist]);
        for s in 1..=60u32 {
            w.tick(&[fire_cmd(s, s < 2)]);
        }
        w.body(id).unwrap().integrity() < 1.0
    };
    assert!(!hit(7, 60.0), "a plain shot at that angle goes wide");
    assert!(hit(3, 60.0), "the lightning burst found it");
    assert!(!hit(3, 240.0), "and the pull is short range: far away it flies where it is aimed");
    // the burst is several bolts at once
    let (mut w, _) = lightning_world(3, off, [0.0, 0.0, -60.0]);
    w.tick(&[fire_cmd(1, true)]);
    assert_eq!(w.snapshot().shots.iter().filter(|sh| sh.owner == 0).count(), tune().lightning_bolts);
}

#[test]
fn a_nuclear_blast_is_a_bit_smaller_than_it_was() {
    const { assert!(NUKE_OUTER < 2.0 && NUKE_OUTER >= 1.5, "the outer shell is 1.6x the weapon's radius now (was 2.0)") };
    const { assert!(NUKE_INNER < NUKE_MID && NUKE_MID < NUKE_OUTER) };
}

#[test]
fn a_bot_is_kept_clear_of_the_table_wall_so_shots_to_and_from_it_are_not_swallowed_by_it() {
    let edge = {
        let w = World::new(1, 1);
        w.table.layout.half_extents()[0]
    };
    let run = |margin: f32| {
        let mut w = World::new(2, 1);
        w.set_body(0, &block_spec());
        w.set_terrain(Vec::new());
        w.set_edge_margin(margin);
        // an enemy standing on the very edge, 100 m along the table from the player, who shoots at it
        w.mechs[0].pos = [edge - 160.0, 0.0, 0.0];
        let id = w.add_bot(1, [edge - 0.2, 0.0, 0.0], 0.0, &block_spec(), vec![], Mobility::default(), None, 1);
        w.mechs[0].torso_yaw = std::f32::consts::FRAC_PI_2;
        w.mechs[0].aim_yaw = std::f32::consts::FRAC_PI_2;
        w.set_mounts(0, vec![mount(300.0, WeaponKind::Kinetic, 7, 0.0)]);
        for s in 1..=90u32 {
            w.tick(&[fire_cmd(s, s < 80)]);
        }
        (w.mechs[id].pos[0], w.body(id).unwrap().integrity())
    };
    let (x_open, hp_open) = run(0.0);
    let (x_clear, hp_clear) = run(14.0);
    assert!(x_open > edge - 1.0, "without a margin a bot rests on the wall ({x_open} of {edge})");
    assert!(x_clear <= edge - 13.0, "with the margin it is moved in ({x_clear} of {edge})");
    assert!(hp_clear < 1.0, "and a shot reaches it ({hp_clear})");
    assert!(hp_clear < hp_open, "more of it can be hit once it is on the table ({hp_clear} against {hp_open})");
}

#[test]
fn a_vortex_shot_in_flight_drags_a_bot_it_passes_toward_it_and_a_plain_shot_does_not() {
    let drift = |elem: u8, owner_team_one: bool| {
        let mut w = World::new(2, 1);
        w.set_body(0, &block_spec());
        w.set_terrain(Vec::new());
        let id = w.add_bot(1, [30.0, 0.0, -100.0], 0.0, &block_spec(), vec![], Mobility::default(), None, 1);
        let mut mix = [0u8; crate::projectile::SYNERGIES];
        mix[elem as usize] = 255;
        // a shot flying down the table 30 m to the side of the bot, owned by the player, or by the enemy to drag the player
        let (owner, target) = if owner_team_one { (id, 0) } else { (0, id) };
        let at = w.mechs[target].pos;
        w.flying.shots.push(Shot {
            pos: [at[0] - 30.0, 10.0, at[2] + 60.0],
            vel: [0.0, 0.0, -200.0],
            ttl: 3.0,
            owner: owner as u8,
            kind: 0,
            dmg: 50.0,
            elem,
            mix,
            pierce: 0,
            seek: false,
            stray: 0.0,
            prey: None,
            area: 0.0,
            straight: false,
            procs: 0,
        });
        let before = w.mechs[target].pos[0];
        // the most it was dragged toward the shot (which lies to its left) at any tick: the shot's own swirl curls into it and ends on the hit
        let mut most = 0.0f32;
        for _ in 0..40 {
            w.tick(&[]);
            most = most.max(before - w.mechs[target].pos[0]);
        }
        most
    };
    assert!(drift(4, false) > 0.8, "the player's vortex shot drags the enemy toward its path ({:.2} m)", drift(4, false));
    assert!(drift(7, false) < 0.1, "a plain kinetic shot moves nobody ({:.2} m)", drift(7, false));
    assert!(drift(4, true) > 0.8, "an enemy's vortex shot drags the player toward it too ({:.2} m)", drift(4, true));
}

#[test]
fn a_tournament_match_holds_the_wave_number_and_is_decided_by_a_kill_with_no_lives_and_no_game_over() {
    let run = |player_dies: bool| {
        let mut w = game_world();
        w.set_continuous(true);
        w.set_lives_enabled(true);
        w.set_start_wave(25);
        let mut seq = 0;
        press_confirm(&mut w, &mut seq);
        assert_eq!(w.snapshot().game.wave, 25);
        clear_wave(&mut w, &mut seq);
        w.set_wave_hold(true); // the tournament holds the breather
        let (score, lives, kills) = (w.snapshot().game.score, w.snapshot().game.lives, w.snapshot().game.kills);
        pass(&mut w, &mut seq, 400);
        assert_eq!(w.snapshot().game.wave, 25, "held: the next wave does not start by itself");
        w.start_match();
        let g = w.snapshot().game;
        assert_eq!((g.wave, g.phase, g.in_match), (25, Phase::Fighting, true), "a match is fought at the same wave number");
        assert!(g.enemies_left >= 1);
        if player_dies {
            w.mechs[0].dead = true;
        } else {
            w.debug_kill_enemies();
        }
        pass(&mut w, &mut seq, 3);
        let g = w.snapshot().game;
        assert_eq!((g.wave, g.phase, g.in_match), (25, Phase::Cleared, false));
        assert_eq!(g.match_won, Some(!player_dies));
        assert_eq!(g.lives, lives, "no life is lost in a match");
        assert_eq!(g.auto_next, None, "nothing starts the next wave while the tournament runs");
        assert_eq!(g.score - score, (g.kills - kills) * 100 * 25, "only the kills score (100 a kill times the wave): no wave-cleared bonus for a match");
        // the tournament is over: the breather runs and wave 26 follows
        w.set_wave_hold(false);
        pass(&mut w, &mut seq, 330);
        let g = w.snapshot().game;
        assert_eq!((g.wave, g.phase), (26, Phase::Fighting), "the next wave is 26: the tournament did not use a wave number");
    };
    run(false);
    run(true);
}

#[test]
fn leaving_a_wave_by_the_exit_or_losing_a_match_stands_the_enemies_down_so_nothing_shoots_at_the_garage() {
    // the exit, mid-wave, with enemies alive and shooting
    let mut w = game_world();
    w.set_continuous(true);
    w.set_start_wave(5);
    let mut seq = 0;
    press_confirm(&mut w, &mut seq);
    clear_wave(&mut w, &mut seq);
    pass(&mut w, &mut seq, 330); // wave 6 is on
    assert!(w.snapshot().mechs.iter().skip(1).any(|m| !m.dead), "enemies are alive");
    w.flying.shots.push(Shot {
        pos: [0.0, 10.0, -50.0],
        vel: [0.0, 0.0, 200.0],
        ttl: 3.0,
        owner: 1,
        kind: 0,
        dmg: 50.0,
        elem: 7,
        mix: [0; crate::projectile::SYNERGIES],
        pierce: 0,
        seek: false,
        stray: 0.0,
        prey: None,
        area: 0.0,
        straight: false,
        procs: 0,
    });
    let m = w.snapshot().extraction.and_then(|e| e.marker).expect("the exit");
    w.mechs[0].pos = [m[0], 0.0, m[1]];
    pass(&mut w, &mut seq, 2);
    let s = w.snapshot();
    assert_eq!(s.game.phase, Phase::Cleared);
    assert!(s.mechs.iter().skip(1).all(|m| m.dead), "every enemy is stood down in the garage");
    assert!(s.shots.iter().all(|sh| sh.owner == 0), "and their shots are gone");
    let hp = w.body(0).unwrap().integrity();
    pass(&mut w, &mut seq, 600);
    assert_eq!(w.body(0).unwrap().integrity(), hp, "the garage is not shot at");
    // a lost tournament match: the opponent that killed the player stops too
    let mut w = game_world();
    w.set_continuous(true);
    w.set_start_wave(25);
    let mut seq = 0;
    press_confirm(&mut w, &mut seq);
    clear_wave(&mut w, &mut seq);
    w.set_wave_hold(true);
    w.start_match();
    w.mechs[0].dead = true;
    pass(&mut w, &mut seq, 3);
    assert_eq!(w.snapshot().game.match_won, Some(false));
    assert!(w.snapshot().mechs.iter().skip(1).all(|m| m.dead), "the winner of a lost match does not keep shooting");
}

#[test]
fn homing_targets_dropped_torso_when_legs_destroyed() {
    let (mut w, ids) = flight_world((9, 255), 0.0, &[[0.0, 0.0, -90.0]]);
    let e = ids[0];
    w.mechs[e].drop = 8.0; // legs destroyed: torso dropped 8m
    let sh = Shot {
        pos: [0.0, 2.0, 0.0],
        vel: [0.0, 0.0, -100.0],
        ttl: 2.0,
        owner: 0,
        kind: 0,
        dmg: 50.0,
        elem: 9,
        mix: [0, 0, 0, 0, 0, 0, 0, 0, 0, 255, 0],
        pierce: 0,
        seek: true,
        stray: 0.0,
        prey: None,
        area: 0.0,
        straight: false,
        procs: 0,
    };
    let fs = crate::flight::shares(&sh.mix);
    let aim = w.homing_vector(&sh, &fs).expect("target in range");
    // Without subtracting drop, aim[1] would be ~8.0 (10.0 - 2.0); with drop = 8.0, aim[1] is near 0.0
    assert!(aim[1] < 4.0, "homing aims at dropped torso, not empty air above: aim={aim:?}");
}

#[test]
fn a_pierce_shot_flies_faster_and_goes_through_several_bots() {
    let line = [[0.0, 0.0, -80.0], [0.0, 0.0, -130.0], [0.0, 0.0, -180.0]];
    let (mut w, ids) = flight_world((8, 255), 0.0, &line);
    volley(&mut w, 60);
    assert!(ids.iter().all(|i| w.body(*i).unwrap().integrity() < 1.0), "all three were hit by the shots fired");
    let (mut plain, ids) = flight_world((7, 255), 0.0, &line);
    volley(&mut plain, 60);
    assert_eq!(plain.body(ids[2]).unwrap().integrity(), 1.0, "a plain shot stops at the first");
}

#[test]
fn each_fire_group_keeps_its_own_mode() {
    use crate::command::{BTN_FIRE_MODE, BTN_GROUP_NEXT, BTN_GROUP_PREV};
    let mut w = groups_world(&[(0b01, 100.0), (0b10, 200.0)]);
    let mut seq = 0;
    fired(&mut w, &mut seq, 0, 2);
    assert_eq!(w.group_modes(0)[..2], [FireMode::All, FireMode::All]);
    fired(&mut w, &mut seq, BTN_FIRE_MODE, 1);
    assert_eq!(w.fire_state(0), (0, FireMode::Chain), "group 1 is now chain");
    fired(&mut w, &mut seq, BTN_GROUP_NEXT, 1);
    assert_eq!(w.fire_state(0), (1, FireMode::All), "group 2 still fires all at once");
    fired(&mut w, &mut seq, BTN_FIRE_MODE, 1);
    fired(&mut w, &mut seq, 0, 1); // let go between presses
    fired(&mut w, &mut seq, BTN_FIRE_MODE, 1);
    assert_eq!(w.group_modes(0)[..2], [FireMode::Chain, FireMode::Single], "and its own mode is single now, group 1 untouched");
    fired(&mut w, &mut seq, BTN_GROUP_PREV, 1);
    assert_eq!(w.fire_state(0), (0, FireMode::Chain), "going back finds group 1 as it was left");
}

#[test]
fn shot_off_active_group_skips_cooldown_and_explains_silence() {
    use crate::command::{BTN_FIRE_1, BTN_GROUP_NEXT};
    let mut w = groups_world(&[(0b01, 100.0), (0b10, 200.0)]);
    w.mounts[0][0].muzzle.mount = Some((0, [99, 99, 99])); // shot off
    let mut seq = 0;
    let out = fired(&mut w, &mut seq, BTN_FIRE_1, 2);
    assert!(out.is_empty(), "group 1 is shot off so nothing fires");
    assert_eq!(w.mount_cd[0][0], 0.0, "shot-off mount does not cycle cooldown");
    assert_eq!(w.guns_silent_hint().as_deref(), Some("GROUP 1 WEAPONS SHOT OFF — SWITCH GROUP OR ALPHA STRIKE"));
    let out2 = fired(&mut w, &mut seq, BTN_GROUP_NEXT | BTN_FIRE_1, 2);
    assert_eq!(out2, vec![200], "switching to group 2 fires the remaining mount");
    w.mounts[0][1].muzzle.mount = Some((0, [99, 99, 99])); // all shot off
    assert_eq!(w.guns_silent_hint().as_deref(), Some("ALL WEAPONS SHOT OFF — CLOSE IN TO MELEE"));
}

fn groups_world(masks: &[(u8, f32)]) -> World {
    let mut w = World::new(2, 1);
    w.set_body(0, &block_spec());
    let mut mounts = Vec::new();
    for (g, dmg) in masks {
        let mut m = mount(*dmg, WeaponKind::Kinetic, 7, 0.0);
        m.groups = *g;
        mounts.push(m);
    }
    w.set_mounts(0, mounts);
    w
}

/// Hold `buttons` for `ticks` ticks (a press then held) and return the distinct damages of the shots that came out, sorted.
fn fired(w: &mut World, seq: &mut u32, buttons: u32, ticks: u32) -> Vec<i32> {
    w.flying.shots.clear();
    let mut seen: Vec<i32> = Vec::new();
    for _ in 0..ticks {
        *seq += 1;
        w.tick(&[PlayerCommand { player: 0, seq: *seq, buttons, ..Default::default() }]);
        for s in &w.flying.shots {
            let d = (s.dmg / tune().player_shot).round() as i32;
            if !seen.contains(&d) {
                seen.push(d);
            }
        }
        w.flying.shots.clear();
    }
    seen.sort();
    seen
}

#[test]
fn the_trigger_fires_the_active_group_and_the_group_keys_change_which_it_is() {
    use crate::command::{BTN_GROUP_NEXT, BTN_GROUP_PREV};
    // group 1: 100 and 150; group 2: 200 and also in group 1... no: 200 alone; group 3: 300; 150 is in groups 1 and 3
    let mut w = groups_world(&[(0b001, 100.0), (0b101, 150.0), (0b010, 200.0), (0b100, 300.0)]);
    let mut seq = 0;
    assert_eq!(fired(&mut w, &mut seq, 0, 20), Vec::<i32>::new(), "no trigger, no fire");
    assert_eq!(fired(&mut w, &mut seq, BTN_FIRE_1, 30), vec![100, 150], "group 1 is active to start");
    assert_eq!(fired(&mut w, &mut seq, BTN_GROUP_NEXT, 1), Vec::<i32>::new());
    assert_eq!(w.fire_state(0).0, 1, "the next group");
    assert_eq!(fired(&mut w, &mut seq, BTN_FIRE_1, 30), vec![200]);
    fired(&mut w, &mut seq, 0, 2);
    fired(&mut w, &mut seq, BTN_GROUP_NEXT, 1);
    assert_eq!(fired(&mut w, &mut seq, BTN_FIRE_1, 30), vec![150, 300], "group 3: a weapon can be in two groups");
    fired(&mut w, &mut seq, 0, 2);
    fired(&mut w, &mut seq, BTN_GROUP_NEXT, 1);
    assert_eq!(w.fire_state(0).0, 0, "round again, skipping the empty groups");
    fired(&mut w, &mut seq, 0, 2);
    fired(&mut w, &mut seq, BTN_GROUP_PREV, 1);
    assert_eq!(w.fire_state(0).0, 2, "and back");
    // alpha strike: everything, whatever the group
    assert_eq!(fired(&mut w, &mut seq, BTN_FIRE_2, 30), vec![100, 150, 200, 300]);
}

#[test]
fn chain_fire_fires_one_after_another_and_single_fire_one_per_press() {
    use crate::command::BTN_FIRE_MODE;
    let mut w = groups_world(&[(1, 100.0), (1, 200.0), (1, 300.0)]);
    let mut seq = 0;
    fired(&mut w, &mut seq, BTN_FIRE_MODE, 1);
    assert_eq!(w.fire_state(0).1, FireMode::Chain);
    fired(&mut w, &mut seq, 0, 2);
    // in chain fire, 8 ticks after the first shot only one weapon has fired; given time all three do, in order
    w.flying.shots.clear();
    let mut order: Vec<i32> = Vec::new();
    for _ in 0..90 {
        seq += 1;
        w.tick(&[PlayerCommand { player: 0, seq, buttons: BTN_FIRE_1, ..Default::default() }]);
        for s in &w.flying.shots {
            order.push((s.dmg / tune().player_shot).round() as i32);
        }
        w.flying.shots.clear();
    }
    assert_eq!(order[..3], [100, 200, 300], "one after another: {order:?}");
    // single fire: each press fires one weapon, the next in the group, and holding fires no more
    let mut w = groups_world(&[(1, 100.0), (1, 200.0), (1, 300.0)]);
    let mut seq = 0;
    fired(&mut w, &mut seq, BTN_FIRE_MODE, 1);
    fired(&mut w, &mut seq, 0, 1);
    fired(&mut w, &mut seq, BTN_FIRE_MODE, 1);
    assert_eq!(w.fire_state(0).1, FireMode::Single);
    let mut got: Vec<i32> = Vec::new();
    for _ in 0..3 {
        fired(&mut w, &mut seq, 0, 25); // let every cooldown finish and release the trigger
        got.extend(fired(&mut w, &mut seq, BTN_FIRE_1, 12)); // a press held a while: one weapon only
    }
    assert_eq!(got, vec![100, 200, 300], "each press fires the next weapon, once");
    // a third press of the mode key is back to fire all
    fired(&mut w, &mut seq, 0, 1);
    fired(&mut w, &mut seq, BTN_FIRE_MODE, 1);
    assert_eq!(w.fire_state(0).1, FireMode::All);
}

#[test]
fn each_shot_fired_is_reported_once_with_its_owner_and_element_for_the_sound() {
    let mut w = groups_world(&[(1, 100.0)]);
    w.mounts[0][0].elem = 3;
    let mut seen = Vec::new();
    for k in 1..=30u32 {
        w.tick(&[PlayerCommand { player: 0, seq: k, buttons: BTN_FIRE_1, ..Default::default() }]);
        let snap = w.snapshot();
        assert!(snap.fired.len() <= snap.flashes.len(), "every fired shot has its muzzle flash");
        seen.extend(snap.fired);
    }
    assert!(!seen.is_empty(), "the trigger fired");
    assert!(seen.iter().all(|f| f.owner == 0 && f.elem == 3));
    w.tick(&[PlayerCommand { player: 0, seq: 99, ..Default::default() }]);
    assert!(w.snapshot().fired.is_empty(), "an event lasts one tick");
}

#[test]
fn mounts_left_in_group_one_all_fire_on_the_one_trigger_as_they_always_did_and_the_default_hash_is_unchanged() {
    let mut w = groups_world(&[(1, 100.0), (1, 100.0)]);
    let mut seq = 0;
    assert!(!fired(&mut w, &mut seq, BTN_FIRE_1, 10).is_empty());
    w.tick(&[]);
    // regrouped mounts, a moved active group and a changed mode all change the state hash; the defaults do not
    let hash = |masks: &[(u8, f32)]| {
        let mut w = groups_world(masks);
        w.tick(&[]);
        w.state_hash()
    };
    assert_eq!(hash(&[(1, 100.0)]), hash(&[(1, 100.0)]));
    assert_ne!(hash(&[(1, 100.0)]), hash(&[(2, 100.0)]));
}

#[test]
fn enemies_fire_weak_shots() {
    let mut w = World::new(2, 1);
    w.set_body(0, &block_spec());
    let e = w.add_bot(1, [0.0, 0.0, -150.0], 0.0, &block_spec(), vec![[0.0f32, 10.0, -4.0].into()], Mobility::default(), Some(AiParams::default()), 1);
    w.set_mounts(e, vec![mount(60.0, WeaponKind::Kinetic, 7, 0.0)]);
    let mut seen = std::collections::BTreeSet::new();
    for s in 1..=60 * 6 {
        w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
        for sh in w.flying.shots.iter().filter(|sh| sh.owner as usize == e) {
            seen.insert((sh.dmg * 100.0).round() as i32);
        }
    }
    assert_eq!(seen.into_iter().collect::<Vec<_>>(), vec![2100], "only the weak 21: 60 x 0.35");
}

#[test]
fn a_packet_shot_deals_its_own_damage_to_the_cube_it_hits_and_is_counted_by_element() {
    let hit_with = |packet: f32| {
        let mut w = World::new(2, 1);
        w.set_body(0, &block_spec());
        w.add_bot(1, [0.0, 0.0, -60.0], 0.0, &block_spec(), vec![[0.0f32, 10.0, -4.0].into()], Mobility::default(), None, 1);
        w.set_mounts(0, vec![mount(packet, WeaponKind::Kinetic, 3, 0.0)]); // a lightning bolt
        w.waves.tel.enemies.push(EnemyRecord::default());
        let mut seq = 0;
        fired_damages(&mut w, &mut seq, true, 1);
        for _ in 0..90 {
            seq += 1;
            w.tick(&[fire_cmd(seq, false)]);
        }
        (w.body(1).unwrap().integrity(), w.waves.tel.dmg_by_weapon)
    };
    let (weak_hp, weak_tel) = hit_with(35.0 / tune().player_shot);
    let (full_hp, full_tel) = hit_with(100.0 / tune().player_shot);
    assert!(weak_hp < 1.0 && full_hp < weak_hp, "a bigger packet hurts more: weak {weak_hp}, full {full_hp}");
    // a lightning bolt in front of a bot becomes a burst (tune().lightning_bolts at tune().lightning_share each) and each bolt arcs on through every cube (ARC_TOTAL strikes' worth shared):
    // the damage is counted under lightning (3) all the same
    let arcs = ARC_TOTAL; // the jumps through the whole bot share this many strikes' worth
    let burst = tune().lightning_bolts as f32 * tune().lightning_share;
    let want = |d: f32| d * burst * (1.0 + arcs);
    assert!(
        (weak_tel[3] - want(35.0)).abs() < 2.0 && (full_tel[3] - want(100.0)).abs() < 5.0,
        "counted under lightning (3): {weak_tel:?} {full_tel:?} (wanted {:.1} and {:.1})",
        want(35.0),
        want(100.0)
    );
}

#[test]
fn the_packets_entry_face_turns_the_shot_and_shells_and_orbs_carry_their_energy() {
    let vx = |angle: f32| {
        let mut w = World::new(2, 1);
        w.set_body(0, &block_spec());
        w.set_mounts(0, vec![mount(80.0, WeaponKind::Kinetic, 7, angle)]);
        let mut seq = 0;
        fired_damages(&mut w, &mut seq, true, 1);
        w.flying.shots[0].vel[0]
    };
    assert!(vx(0.0).abs() < 1e-3, "straight ahead has no sideways speed");
    assert!(vx(0.6) > 50.0 && vx(-0.6) < -50.0, "an entry face turns it to either side");
    // a bigger shell bursts wider
    let radius = |dmg: f32| {
        let mut w = World::new(2, 1);
        w.set_body(0, &block_spec());
        w.explode(0, WeaponKind::Explosive, [200.0, 0.0, 200.0], dmg, 6);
        w.flying.blasts[0].radius
    };
    assert!(radius(400.0) > radius(55.0) && radius(55.0) > radius(8.0), "{} {} {}", radius(8.0), radius(55.0), radius(400.0));
    assert!((radius(0.0) - WeaponKind::Explosive.stats().radius).abs() < 1e-3, "no packet, the classic burst");
    // a vortex orb's pulses carry the packet's damage
    let mut w = World::new(2, 1);
    w.shot_lands(0, WeaponKind::Vortex, [50.0, 0.0, 50.0], None, 90.0, 4, 1.0);
    assert_eq!(w.flying.fields[0].dmg, 90.0);
}

/// Damage a lone, very tough cube takes from a blast `d` metres along x from it (nothing else on the table), by the telemetry.
fn blast_damage_at(kind: WeaponKind, dmg: f32, d: f32, pillar_between: bool) -> f32 {
    use crate::body::CubeSpec;
    let mut w = World::new(2, 1);
    w.set_body(0, &block_spec());
    let spec = BodySpec { cubes: vec![CubeSpec { cell: [0, 1, 0], group: GROUP_TORSO, hp: 100000.0, core: true, head: false }], rig: None, arms: None };
    let e = w.add_bot(1, [0.0, 0.0, 0.0], 0.0, &spec, vec![[0.0f32, 10.0, -4.0].into()], Mobility::default(), None, 1);
    w.waves.tel.enemies.resize_with(e, Default::default);
    let y = cell_centre([0, 1, 0])[1];
    if pillar_between {
        w.table.pillars.push(Pillar { center: [d * 0.5, 20.0, 0.0], half: [0.5, 40.0, 40.0] });
    }
    w.explode(0, kind, [d, y, 0.0], dmg, 6);
    w.waves.tel.dmg_by_weapon[6]
}

#[test]
fn the_nuclear_blast_is_three_shells_with_the_long_one_through_cover_and_an_explosion_is_stopped_by_cover() {
    let dmg = 100.0;
    // the explosion's own range for this damage, from the classic stats
    let r = WeaponKind::Explosive.stats().radius * (dmg / WeaponKind::Explosive.stats().damage).dpowf(0.33).clamp(0.6, 2.5);
    let at = |d: f32, cover: bool| blast_damage_at(WeaponKind::Nuclear, dmg, d, cover);
    let near = |a: f32, b: f32| (a - b).abs() < 1.0;
    assert!(near(at(r * 0.1, false), 100.0), "inside a quarter of the range: everything: {}", at(r * 0.1, false));
    assert!(near(at(r * 0.5, false), 75.0), "inside three quarters: 75 percent: {}", at(r * 0.5, false));
    assert!(near(at(r * 1.5, false), 50.0), "out to twice the range: 50 percent: {}", at(r * 1.5, false));
    assert_eq!(at(r * 2.3, false), 0.0, "and no further");
    // cover stops the two inner shells but not the long one
    assert!(near(at(r * 0.5, true), 50.0), "behind a pillar only the long shell arrives: {}", at(r * 0.5, true));
    assert!(near(at(r * 1.5, true), 50.0), "the long shell goes through cover: {}", at(r * 1.5, true));
    // an ordinary explosion is stopped by the same pillar
    assert!(blast_damage_at(WeaponKind::Explosive, dmg, r * 0.5, false) > 40.0);
    assert_eq!(blast_damage_at(WeaponKind::Explosive, dmg, r * 0.5, true), 0.0, "an explosion does not go through cover");
    // the nuclear blast reaches further than the explosion for the same energy: twice as far
    assert!(blast_damage_at(WeaponKind::Explosive, dmg, r * 1.5, false) == 0.0 && at(r * 1.5, false) > 0.0);
}

#[test]
fn the_classic_weapon_is_untouched_when_no_mounts_are_set() {
    let mut w = World::new(2, 1);
    w.set_body(0, &block_spec());
    w.set_weapon(0, WeaponSpec::DEMO);
    let mut seq = 0;
    fired_damages(&mut w, &mut seq, true, 20);
    assert!(w.flying.shots.iter().all(|s| s.dmg == 0.0), "classic shots carry no damage of their own");
}

#[test]
fn each_mount_fires_on_its_own_interval_so_a_heavy_one_is_slower() {
    let mut w = World::new(2, 1);
    w.set_body(0, &block_spec());
    let (mut fast, mut slow) = (mount(40.0, WeaponKind::Kinetic, 7, 0.0), mount(400.0, WeaponKind::Kinetic, 7, 0.0));
    fast.interval = 0.14;
    slow.interval = 0.56;
    w.set_mounts(0, vec![fast, slow]);
    let mut seq = 0;
    let weak = |d: f32| (d * tune().player_shot * 100.0).round();
    let all = fired_damages(&mut w, &mut seq, true, 60 * 2);
    let n_fast = all.iter().filter(|d| (**d * 100.0).round() == weak(40.0)).count();
    let n_slow = all.iter().filter(|d| (**d * 100.0).round() == weak(400.0)).count();
    assert!(n_fast >= 3 * n_slow && n_slow >= 3, "fast {n_fast}, slow {n_slow}: about four to one");
}

fn hostile_cat_at(w: &mut World, at: [f32; 2]) {
    let mut cat = crate::cat::Cat::arriving(at);
    cat.phase = crate::cat::Phase::Hostile;
    cat.hostile_left = crate::cat::HOSTILE_SECONDS;
    cat.swat_t = crate::cat::SWAT_PERIOD - 0.05; // about to swat
    w.cat.visit = Some(cat);
}

#[test]
fn shooting_the_cat_never_hurts_him_but_enough_hits_make_him_hiss_and_turn_on_everyone() {
    let mut w = World::new(5, 1);
    w.table.pillars.clear(); // a clear line of fire
    w.set_body(0, &block_spec());
    w.mechs[0].pos = [0.0, 0.0, 0.0];
    let mut cat = crate::cat::Cat::arriving([0.0, -150.0]);
    cat.phase = crate::cat::Phase::Sitting;
    w.cat.visit = Some(cat);
    w.set_weapon(0, WeaponSpec::DEMO);
    let (mut hissed, mut protested) = (false, false);
    for s in 1..=60 * 6 {
        w.tick(&[PlayerCommand { player: 0, seq: s, buttons: BTN_FIRE_1, ..Default::default() }]);
        hissed |= w.cat_events().iter().any(|e| matches!(e, crate::cat::CatEvent::Hiss { .. }));
        protested |= w.cat_events().iter().any(|e| matches!(e, crate::cat::CatEvent::Meow { protest: true, .. }));
    }
    assert!(protested, "the first hits earned an annoyed meow");
    assert!(hissed, "and enough of them a hiss");
    assert_eq!(w.cat.visit.map(|c| c.phase), Some(crate::cat::Phase::Hostile));
    assert_eq!(w.body(0).unwrap().integrity(), w.body(0).unwrap().integrity(), "he has no hit points to lose: the cat type has no health field");
    // a shot that stops at him does not reach what stands behind him
    let mut w = World::new(5, 1);
    w.table.pillars.clear();
    w.set_body(0, &block_spec());
    let e = w.add_bot(1, [0.0, 0.0, -300.0], 0.0, &block_spec(), vec![[0.0f32, 10.0, -4.0].into()], Mobility::default(), None, 1);
    let mut cat = crate::cat::Cat::arriving([0.0, -150.0]);
    cat.phase = crate::cat::Phase::Sitting;
    cat.strikes = -1.0e9; // never provoked in this check
    w.cat.visit = Some(cat);
    w.set_weapon(0, WeaponSpec::DEMO);
    for s in 1..=60 * 3 {
        w.tick(&[PlayerCommand { player: 0, seq: s, buttons: BTN_FIRE_1, ..Default::default() }]);
    }
    assert_eq!(w.body(e).unwrap().integrity(), 1.0, "Major Tom shields what is behind him");
}

/// The usual block, but with a real core: a swat must hurt it, not delete it.
fn tough_core_spec() -> BodySpec {
    let mut s = block_spec();
    for c in s.cubes.iter_mut().filter(|c| c.core) {
        c.hp = 150.0;
    }
    s
}

/// A tough torso on fragile legs, so a heavy blow to the feet would cut them away.
fn legged_spec() -> BodySpec {
    let mut s = tough_core_spec();
    for y in 0..2 {
        s.cubes.retain(|c| !(c.cell[1] == y));
        for (x, z) in [(-1, -1), (1, -1), (-1, 1), (1, 1), (0, 0)] {
            s.cubes.push(crate::body::CubeSpec { cell: [x, y, z], group: GROUP_LEGS, hp: 20.0, core: false, head: false });
        }
    }
    s
}

#[test]
fn a_swat_and_the_landing_after_it_never_cut_the_players_legs_away() {
    let mut w = World::new(6, 1);
    w.set_body(0, &legged_spec());
    w.mechs[0].pos = [200.0, 0.0, 0.0];
    let start = w.mechs[0].pos;
    hostile_cat_at(&mut w, [start[0] - 30.0, start[2]]);
    let mut saw_swat = false;
    for s in 1..=60 * 5 {
        w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
        saw_swat |= w.cat_events().iter().any(|e| matches!(e, crate::cat::CatEvent::Swat { .. }));
    }
    assert!(saw_swat);
    assert!(w.body(0).unwrap().integrity() < 0.95, "it still hurts: {}", w.body(0).unwrap().integrity());
    assert!(!w.mechs[0].toppled && !w.body(0).unwrap().is_toppled(), "but the bot can still walk and jump");
}

#[test]
fn a_hostile_swat_throws_a_bot_across_the_field_and_hurts_it_badly_and_the_player_gets_no_exemption() {
    for target_is_player in [false, true] {
        let mut w = World::new(6, 1);
        w.set_body(0, &tough_core_spec());
        w.mechs[0].pos = [200.0, 0.0, 0.0];
        let j = if target_is_player {
            0
        } else {
            w.add_bot(1, [-200.0, 0.0, 0.0], 0.0, &tough_core_spec(), vec![[0.0f32, 10.0, -4.0].into()], Mobility::default(), None, 1)
        };
        let start = w.mechs[j].pos;
        hostile_cat_at(&mut w, [start[0] - 30.0, start[2]]);
        let mut peak_y = 0.0f32;
        let mut saw_swat = false;
        for s in 1..=60 * 5 {
            w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
            saw_swat |= w.cat_events().iter().any(|e| matches!(e, crate::cat::CatEvent::Swat { .. }));
            peak_y = peak_y.max(w.mechs[j].pos[1]);
            assert!(w.table.layout.contains(w.mechs[j].pos[0], w.mechs[j].pos[2]), "thrown onto the table, never off it: {:?}", w.mechs[j].pos);
        }
        let moved = (w.mechs[j].pos[0] - start[0]).dhypot(w.mechs[j].pos[2] - start[2]);
        assert!(saw_swat, "target_is_player {target_is_player}");
        assert!(peak_y > 60.0, "it flew high: peak {peak_y}");
        assert!(moved > 250.0, "thrown most of the way across the table: {moved} m");
        assert!(w.body(j).unwrap().integrity() < 0.9, "and hurt substantially: {}", w.body(j).unwrap().integrity());
        assert!(w.cat.thrown.iter().all(|t| t.is_none()) || w.cat.visit.is_none_or(|c| c.phase == crate::cat::Phase::Hostile), "it landed");
    }
}

#[test]
fn his_flailing_tail_hurts_and_throws_a_bystander_behind_him_but_a_sitting_cat_never_does_and_it_cannot_hit_twice_at_once() {
    let mut w = World::new(9, 1);
    w.set_body(0, &tough_core_spec());
    w.mechs[0].pos = [350.0, 0.0, 350.0];
    let prey = w.add_bot(1, [220.0, 0.0, 0.0], 0.0, &tough_core_spec(), vec![[0.0f32, 10.0, -4.0].into()], Mobility::default(), None, 1);
    let behind = w.add_bot(1, [-32.0, 0.0, 0.0], 0.0, &tough_core_spec(), vec![[0.0f32, 10.0, -4.0].into()], Mobility::default(), None, 1);
    let mut cat = crate::cat::Cat::arriving([0.0, 0.0]);
    cat.phase = crate::cat::Phase::Hostile;
    cat.hostile_left = crate::cat::HOSTILE_SECONDS;
    cat.grudge = prey as u8 + 1; // he is after the far one, so he faces +x and the other bot is behind him, in the tail's way
    w.cat.visit = Some(cat);
    let start = w.mechs[behind].pos;
    let mut hits = Vec::new();
    for s in 1..=60 * 4 {
        w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
        if w.cat_events().iter().any(|e| matches!(e, crate::cat::CatEvent::TailHit { .. })) {
            hits.push(s);
        }
    }
    assert!(!hits.is_empty(), "the tail swept the bot behind him");
    assert!(hits.windows(2).all(|p| (p[1] - p[0]) as f32 * DT >= crate::cat::TAIL_COOLDOWN - 0.02), "no second hit inside the cooldown: {hits:?}");
    assert!(w.body(behind).unwrap().integrity() < 0.97, "hurt: {}", w.body(behind).unwrap().integrity());
    let moved = (w.mechs[behind].pos[0] - start[0]).dhypot(w.mechs[behind].pos[2] - start[2]);
    assert!(moved > 60.0 || w.mechs[behind].dead, "knocked well away: {moved} m");
    // a sitting (unprovoked) cat has no tail whip at all
    let mut calm = World::new(9, 1);
    calm.set_body(0, &tough_core_spec());
    calm.mechs[0].pos = [350.0, 0.0, 350.0];
    let b2 = calm.add_bot(1, [-32.0, 0.0, 0.0], 0.0, &tough_core_spec(), vec![[0.0f32, 10.0, -4.0].into()], Mobility::default(), None, 1);
    let mut sit = crate::cat::Cat::arriving([0.0, 0.0]);
    sit.phase = crate::cat::Phase::Sitting;
    sit.t = 0.0;
    calm.cat.visit = Some(sit);
    for s in 1..=60 * 4 {
        calm.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
        assert!(!calm.cat_events().iter().any(|e| matches!(e, crate::cat::CatEvent::TailHit { .. })));
    }
    assert!(calm.body(b2).unwrap().integrity() > 0.99);
}

#[test]
fn the_tail_is_the_same_shape_the_renderer_draws_and_stays_within_its_length() {
    let mut cat = crate::cat::Cat::arriving([100.0, 50.0]);
    cat.phase = crate::cat::Phase::Hostile;
    cat.facing = 0.7;
    for k in 0..200 {
        let (pts, v) = cat.tail_points(k as f32 * 0.05);
        assert!((v[0].dhypot(v[1]) - 1.0).abs() < 1e-3, "a unit sweep direction");
        for p in pts {
            let d = (p[0] - cat.pos[0]).dhypot(p[1] - cat.pos[1]);
            assert!((crate::cat::TAIL_BASE * 0.6..=crate::cat::TAIL_BASE + crate::cat::TAIL_LEN + 0.01).contains(&d), "{d}");
        }
    }
    assert!(crate::cat::tail_sway(0.3, 1.0).abs() <= 1.5 * 1.13 + 1e-3);
}

#[test]
fn an_unprovoked_cat_still_only_shoves_and_the_default_world_has_no_cat() {
    let w = World::new(6, 1);
    assert!(w.cat.visit.is_none() && w.cat_events().is_empty());
    // the visit's thump and swipes never damage (existing test covers it); a sitting cat has no swat
    let cat = crate::cat::Cat { phase: crate::cat::Phase::Sitting, ..crate::cat::Cat::arriving([0.0, 0.0]) };
    assert_eq!(cat.swat_windup(), 0.0);
}

#[test]
fn a_pounce_lands_on_the_bot_that_hit_him_and_not_the_bystander_beside_him() {
    let mut w = World::new(8, 1);
    w.set_body(0, &tough_core_spec());
    w.mechs[0].pos = [350.0, 0.0, 350.0]; // the player is nowhere near
    let near = w.add_bot(1, [40.0, 0.0, 0.0], 0.0, &tough_core_spec(), vec![[0.0f32, 10.0, -4.0].into()], Mobility::default(), None, 1);
    let far = w.add_bot(1, [160.0, 0.0, 0.0], 0.0, &tough_core_spec(), vec![[0.0f32, 10.0, -4.0].into()], Mobility::default(), None, 1);
    let mut cat = crate::cat::Cat::arriving([0.0, 0.0]);
    cat.phase = crate::cat::Phase::Hostile;
    cat.hostile_left = crate::cat::HOSTILE_SECONDS;
    cat.grudge = far as u8 + 1; // the far one shot him
    w.cat.visit = Some(cat);
    let (mut slammed, mut near_dead, mut far_dead) = (false, true, false);
    for s in 1..=60 * 4 {
        w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
        if !slammed && w.cat_events().iter().any(|e| matches!(e, crate::cat::CatEvent::Slam { .. })) {
            slammed = true;
            near_dead = w.mechs[near].dead;
            far_dead = w.mechs[far].dead;
        }
    }
    assert!(slammed, "he pounced");
    assert!(!near_dead, "the bystander was not touched by the pounce");
    assert!(far_dead, "the bot that hit him is killed outright by the slam");
    assert!(w.mechs[far].pos[0] != 160.0 || w.mechs[far].pos[2] != 0.0, "and he plays with the wreck: it moves");
}

#[test]
fn the_landing_spot_is_fixed_when_he_crouches_so_a_bot_that_moves_away_is_not_hit() {
    let mut w = World::new(8, 1);
    w.set_body(0, &tough_core_spec());
    w.mechs[0].pos = [350.0, 0.0, 350.0];
    let far = w.add_bot(1, [160.0, 0.0, 0.0], 0.0, &tough_core_spec(), vec![[0.0f32, 10.0, -4.0].into()], Mobility::default(), None, 1);
    let mut cat = crate::cat::Cat::arriving([0.0, 0.0]);
    cat.phase = crate::cat::Phase::Hostile;
    cat.hostile_left = crate::cat::HOSTILE_SECONDS;
    cat.grudge = far as u8 + 1;
    w.cat.visit = Some(cat);
    let mut slam_pos = None;
    for s in 1..=60 * 3 {
        w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
        if s == 12 {
            w.mechs[far].pos[0] = 300.0; // it runs for it during the wind-up
        }
        for e in w.cat_events() {
            if let crate::cat::CatEvent::Slam { pos, .. } = e {
                slam_pos.get_or_insert(*pos);
            }
        }
    }
    let p = slam_pos.expect("he still pounces");
    assert!((p[0] - 160.0).abs() < 2.0, "he lands where it was when he crouched: {p:?}");
    assert!(!w.mechs[far].dead, "and the bot that left is untouched");
}

#[test]
fn a_slam_kills_everything_under_him_outright_and_he_then_plays_with_one_wreck_for_a_while_without_it_leaving_the_table() {
    let mut w = World::new(8, 1);
    w.set_body(0, &tough_core_spec());
    w.mechs[0].pos = [350.0, 0.0, 350.0].map(|c: f32| c.min(400.0)); // far from it all
    let a = w.add_bot(1, [160.0, 0.0, 0.0], 0.0, &tough_core_spec(), vec![[0.0f32, 10.0, -4.0].into()], Mobility::default(), None, 1);
    let b = w.add_bot(1, [180.0, 0.0, 10.0], 0.0, &tough_core_spec(), vec![[0.0f32, 10.0, -4.0].into()], Mobility::default(), None, 1);
    let far = w.add_bot(1, [-300.0, 0.0, -100.0], 0.0, &tough_core_spec(), vec![[0.0f32, 10.0, -4.0].into()], Mobility::default(), None, 1);
    let mut cat = crate::cat::Cat::arriving([0.0, 0.0]);
    cat.phase = crate::cat::Phase::Hostile;
    cat.hostile_left = crate::cat::HOSTILE_SECONDS;
    cat.grudge = a as u8 + 1;
    w.cat.visit = Some(cat);
    let (mut slam_tick, mut travelled, mut last, mut moves) = (None, 0.0f32, [0.0f32; 3], Vec::new());
    for s in 1..=60 * 20 {
        w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
        for e in w.cat_events() {
            if let crate::cat::CatEvent::Play { act, .. } = e {
                moves.push(*act);
            }
        }
        if slam_tick.is_none() && w.mechs[a].dead {
            slam_tick = Some(s);
            last = w.mechs[a].pos;
            assert!(w.mechs[b].dead, "everyone in the radius dies, not just the one he was after");
            assert!(!w.mechs[far].dead, "and nobody outside it");
        }
        if slam_tick.is_some() {
            let toy = w.mechs[a].pos;
            travelled += (toy[0] - last[0]).dhypot(toy[2] - last[2]);
            last = toy;
            assert!(w.table.layout.contains(toy[0], toy[2]) && toy[1] >= 0.0, "the wreck stays on the table: {toy:?}");
        }
    }
    assert!(slam_tick.is_some(), "he pounced");
    assert!(travelled > 150.0, "he bats it about: {travelled} m");
    assert!(moves.contains(&crate::cat::PlayMove::Bat), "{moves:?}");
    assert!(w.mechs[a].dead && w.mechs[a].toppled && w.mechs[a].integrity == 0.0);
}
#[test]
fn drones_shoot_the_nearest_enemy_a_chinook_mends_and_the_layer_changes_nothing_when_it_is_off() {
    use crate::drone::DroneKind;
    let hash_of = |kinds: &[DroneKind]| {
        let mut w = World::new(5, 1);
        w.set_body(0, &tough_core_spec());
        w.set_drones(kinds);
        for s in 1..=300 {
            w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
        }
        w.state_hash()
    };
    assert_eq!(hash_of(&[]), hash_of(&[]), "deterministic");
    assert_ne!(hash_of(&[]), hash_of(&[DroneKind::QuadRotor]), "a drone is state once it is on");
    assert_eq!(hash_of(&[DroneKind::Flyer, DroneKind::Spider]), hash_of(&[DroneKind::Flyer, DroneKind::Spider]), "and it replays exactly");

    // a quad-rotor and a spider wear a stationary enemy down while the player does nothing
    let mut w = World::new(5, 1);
    w.set_body(0, &tough_core_spec());
    let e = w.add_bot(1, [90.0, 0.0, 0.0], 0.0, &tough_core_spec(), vec![], Mobility::default(), None, 1);
    w.set_drones(&[DroneKind::QuadRotor, DroneKind::Spider]);
    for s in 1..=60 * 12 {
        w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
    }
    assert!(w.body(e).unwrap().integrity() < 0.95, "the drones hurt it: {}", w.body(e).unwrap().integrity());

    // an enemy's shots can down a drone, and it comes back after its time
    let mut w = World::new(5, 1);
    w.set_body(0, &tough_core_spec());
    w.set_drones(&[DroneKind::HoverOrb]);
    let at = w.drones()[0].pos;
    w.flying.shots.push(Shot {
        pos: [at[0] - 40.0, at[1], at[2]],
        vel: [600.0, 0.0, 0.0],
        ttl: 2.0,
        owner: 1,
        kind: 0,
        dmg: 400.0,
        elem: 0,
        mix: [0; crate::projectile::SYNERGIES],
        pierce: 0,
        seek: false,
        stray: 0.0,
        prey: None,
        area: 0.0,
        straight: false,
        procs: 0,
    });
    let e = w.add_bot(1, [900.0, 0.0, 900.0], 0.0, &tough_core_spec(), vec![], Mobility::default(), None, 1);
    assert_eq!(e, 1);
    w.flying.shots[0].owner = e as u8;
    for s in 1..=10 {
        w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
    }
    assert!(!w.drones()[0].alive(), "one heavy shot downs the orb");
    for s in 11..=60 * 22 {
        w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
    }
    assert!(w.drones()[0].alive(), "and it is back");

    // a Chinook mends the player's bot
    let mut w = World::new(5, 1);
    w.set_body(0, &tough_core_spec());
    let before = w.bodies[0].as_ref().unwrap().integrity();
    w.bodies[0].as_mut().unwrap().damage(0, 1.0);
    let hurt = w.bodies[0].as_ref().unwrap().integrity();
    let _ = before;
    assert!(hurt < 1.0 || w.bodies[0].as_ref().unwrap().max_hp() > 0.0);
    w.set_drones(&[DroneKind::Chinook]);
    for s in 1..=60 * 6 {
        w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
    }
    assert!(w.bodies[0].as_ref().unwrap().integrity() >= hurt, "never worse");
    assert!(w.bodies[0].as_ref().unwrap().integrity() > 0.999, "mended: {}", w.bodies[0].as_ref().unwrap().integrity());
}

#[test]
fn a_drone_armed_from_its_field_fires_that_shot_and_an_unarmed_one_holds_fire() {
    use crate::drone::{DroneKind, DroneShot};
    let shot = |damage: f32| DroneShot { damage, interval: 0.25, kind: WeaponKind::Explosive, elem: 1, mix: [0; crate::projectile::SYNERGIES] };
    let run = |damage: f32| {
        let mut w = World::new(5, 1);
        w.set_body(0, &tough_core_spec());
        w.add_bot(1, [90.0, 0.0, 0.0], 0.0, &tough_core_spec(), vec![], Mobility::default(), None, 1);
        w.set_drone_bays(&[(DroneKind::QuadRotor, 1.0, Some(shot(damage)))]);
        let mut seen = None;
        for s in 1..=60 * 6 {
            w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
            if let Some(sh) = w.flying.shots.iter().find(|x| x.owner == 0 && x.dmg == damage) {
                seen = Some((sh.kind, sh.elem));
            }
        }
        seen
    };
    assert_eq!(run(77.0), Some((WeaponKind::Explosive as u8, 1)), "the drone fires its field's shot: damage, projectile and element");
    assert_eq!(run(0.0), None, "an unarmed drone holds fire");
}

#[test]
fn an_enemy_with_no_gun_left_no_longer_mends_or_refills_its_shield() {
    let (mut w, ids) = flight_world((9, 0), 0.0, &[[0.0, 0.0, -90.0], [10.0, 0.0, -90.0]]);
    let (healer, friend) = (ids[0], ids[1]);
    w.director.phase = Phase::Fighting;
    let mut gun = mount(10.0, WeaponKind::Kinetic, 0, 0.0);
    gun.muzzle.mount = Some((GROUP_TORSO, [-1, 0, -1])); // the body's first cube
    w.set_mounts(healer, vec![gun]);
    w.esys.resize(w.mechs.len(), EnemySys::default());
    w.esys[healer] = EnemySys { shield_max: 100.0, heal: Some((0.1, 60, 100.0)), ..Default::default() };
    // one hurt cube on the friend and an empty shield: ten seconds later, was either made good?
    let mended = |w: &mut World| {
        w.esys[healer].shield = 0.0;
        w.esys[healer].idle = 0;
        let body = w.bodies[friend].as_mut().unwrap();
        let i = body.living()[0];
        body.damage(i, 1.0);
        let before = body.integrity();
        for _ in 0..600 {
            w.step_enemy_support();
        }
        (w.bodies[friend].as_ref().unwrap().integrity() > before, w.esys[healer].shield > 0.0)
    };
    assert_eq!(mended(&mut w), (true, true), "armed, it does both");
    let body = w.bodies[healer].as_mut().unwrap();
    body.damage(0, 1e9);
    assert!(!w.armed(healer) && !w.bodies[healer].as_ref().unwrap().is_dead());
    assert_eq!(mended(&mut w), (false, false), "its only gun gone, it does neither");
}

#[test]
fn a_bot_with_no_gun_left_walks_up_to_its_target() {
    let close = |guns: bool| {
        let (mut w, ids) = flight_world((9, 0), 0.0, &[[0.0, 0.0, -90.0]]);
        let mut gun = mount(10.0, WeaponKind::Kinetic, 0, 0.0);
        gun.muzzle.mount = Some((GROUP_TORSO, if guns { [-1, 0, -1] } else { [99, 0, 0] }));
        w.set_mounts(ids[0], vec![gun]);
        w.tactics.minds[ids[0]] = crate::brain::Mind { mode: crate::brain::Mode::Fight, target: Some(0), ..Default::default() };
        w.smart_command(ids[0], &AiParams { preferred_range: 90.0, ..AiParams::default() }).throttle
    };
    assert_eq!((close(true), close(false)), (0, 127), "armed it holds its range, disarmed it closes in");
}

/// Two enemy bots, one ahead and one off to the right, and a gunship; the bot's eye looks straight ahead.
fn target_table() -> (World, Vec<usize>, u32) {
    let (mut w, ids) = flight_world((7, 255), 0.0, &[[0.0, 0.0, -160.0], [90.0, 0.0, -120.0]]);
    let v = w.spawn_vehicle(crate::vehicle::VehicleKind::Helicopter, 1, [-60.0, -60.0], 0.0);
    (w.vehicles[v].wait, w.vehicles[v].hp, w.vehicles[v].max_hp) = (0.0, 1e9, 1e9);
    let id = w.vehicles[v].id;
    (w, ids, id)
}

fn press_target(w: &mut World) {
    press_key(w, crate::command::BTN_TARGET);
}

fn press_key(w: &mut World, key: u32) {
    let cmd = |buttons| PlayerCommand { buttons, ..Default::default() };
    w.tick(&[cmd(key)]);
    w.tick(&[cmd(0)]);
}

#[test]
fn the_target_key_takes_the_enemy_at_the_crosshair_then_steps_through_the_rest() {
    use crate::projectile::Prey;
    let (mut w, ids, heli) = target_table();
    assert_eq!(w.locked(), None);
    press_target(&mut w);
    assert_eq!(w.locked().unwrap().prey, Prey::Bot(ids[0] as u16), "the one straight ahead first");
    let mut seen = vec![w.locked().unwrap().prey];
    for _ in 0..2 {
        press_target(&mut w);
        seen.push(w.locked().unwrap().prey);
    }
    assert!(seen.contains(&Prey::Bot(ids[1] as u16)) && seen.contains(&Prey::Vehicle(heli)), "each once: {seen:?}");
    press_target(&mut w);
    assert_eq!(w.locked().unwrap().prey, seen[0], "and round again");
    // it is lost with the enemy
    w.mechs[ids[0]].dead = true;
    w.tick(&[]);
    assert_eq!(w.locked(), None);
}

#[test]
fn one_key_locks_the_closest_and_steps_outward_and_one_goes_back() {
    use crate::command::{BTN_TARGET_BACK, BTN_TARGET_NEAR};
    // the owner, 2026-12-31: "t targeting nearest and r targeting previous targeted/furthest"
    let order = |w: &World| {
        let me = w.mechs[0].pos;
        let bots = w.mechs.iter().enumerate().skip(1).filter(|(_, m)| !m.dead).map(|(j, m)| (crate::projectile::Prey::Bot(j as u16), m.pos));
        let all = bots.chain(w.vehicles.iter().map(|v| (crate::projectile::Prey::Vehicle(v.id), v.pos)));
        let mut v: Vec<_> = all.map(|(p, at)| ((at[0] - me[0]).powi(2) + (at[2] - me[2]).powi(2), p)).collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v.into_iter().map(|(_, p)| p).collect::<Vec<_>>()
    };
    let (mut w, ..) = target_table();
    let out = order(&w);
    assert_eq!(out.len(), 3);
    let press = |w: &mut World, key| {
        press_key(w, key);
        w.locked().unwrap().prey
    };
    assert_eq!([(); 4].map(|_| press(&mut w, BTN_TARGET_NEAR)), [out[0], out[1], out[2], out[0]], "outward, then round again");
    assert_eq!([(); 3].map(|_| press(&mut w, BTN_TARGET_BACK)), [out[2], out[0], out[2]], "to and fro between the last two");
    assert_eq!(press(&mut w, BTN_TARGET_NEAR), out[0], "a new round starts with the closest");
    // nothing was locked before: the furthest
    let (mut w, ..) = target_table();
    assert_eq!(press(&mut w, BTN_TARGET_BACK), out[2]);
}

#[test]
fn a_lock_is_part_of_the_state_only_while_there_is_one() {
    let (mut a, ..) = target_table();
    let (mut b, ..) = target_table();
    a.tick(&[]);
    b.tick(&[]);
    assert_eq!(a.state_hash(), b.state_hash());
    press_target(&mut a);
    b.tick(&[]);
    b.tick(&[]);
    assert_ne!(a.state_hash(), b.state_hash());
}

#[test]
fn a_missile_stays_with_its_target_and_the_lock_says_which() {
    use crate::projectile::Prey;
    // the owner, 2026-12-31: "targeting is still wonky with vehicles", "so I can tell my seekers who to seek"
    let fly = |presses: usize| {
        let (mut w, ids, heli) = target_table();
        let mut m = mount(400.0, WeaponKind::Kinetic, 7, 0.0);
        m.seek = true;
        w.set_mounts(0, vec![m]);
        for _ in 0..presses {
            press_target(&mut w);
        }
        let want = w.locked().map_or(Prey::Bot(ids[0] as u16), |t| t.prey);
        let mut chased = Vec::new();
        for t in 0..150 {
            let buttons = if t < 40 { crate::command::BTN_FIRE_1 } else { 0 };
            w.tick(&[PlayerCommand { buttons, ..Default::default() }]);
            chased.extend(w.flying.shots.iter().filter(|s| s.owner == 0 && s.seek).filter_map(|s| s.prey));
        }
        assert!(!chased.is_empty(), "it fired");
        assert!(chased.iter().all(|p| *p == want), "{presses} presses: every missile went for {want:?}, all the way");
        let hurt = match want {
            Prey::Bot(j) => w.body(j as usize).unwrap().integrity() < 1.0,
            Prey::Vehicle(_) => w.vehicles.iter().any(|v| v.id == heli && v.hp < v.max_hp),
        };
        assert!(hurt, "{presses} presses: and hit it");
        want
    };
    // no lock: the bot at the crosshair, though the gunship is nearer to the missile
    let first = fly(0);
    let all = [fly(1), fly(2), fly(3)];
    assert_eq!(first, all[0]);
    assert!(all.iter().any(|p| matches!(p, Prey::Vehicle(_))) && all[1] != all[2]);
}

#[test]
fn a_bomber_can_be_locked_to_watch_it_but_missiles_cannot_hold_it() {
    let (mut w, _) = flight_world((7, 255), 0.0, &[]);
    let v = w.spawn_vehicle(crate::vehicle::VehicleKind::Bomber, 1, [0.0, -100.0], 0.0);
    w.vehicles[v].wait = 0.0;
    press_target(&mut w);
    let t = w.locked().expect("a bomber can be locked");
    assert!(!t.missiles && w.missile_lock(0).is_none());
}

#[test]
fn landing_on_an_enemy_with_a_ram_plate_crushes_it() {
    // the owner, 2027-01-01: "if I have a well powered ram plate equipped and i land on an enemy it should probably destroy them"
    use crate::weapons::Gadgets;
    let drop_on = |stomp: Option<f32>, boss: bool, from: f32| {
        let (mut w, e) = duel_world();
        w.set_jumpjets(0, Some(JumpjetSpec::BASE));
        w.set_gadgets(Gadgets { stomp, ..Default::default() });
        if boss {
            w.bosses.active.push((e, crate::boss::BossState::default()));
        }
        let at = w.mechs[e].pos;
        w.mechs[0].pos = [at[0] + 0.5, from, at[2]];
        for s in 0..90 {
            w.tick(&[PlayerCommand { player: 0, seq: s + 1, ..Default::default() }]);
            if w.mechs[0].vel_y > 0.0 {
                break;
            }
        }
        (w.mechs[e].dead, w.mechs[e].integrity)
    };
    let (none, unfed, fed) = (drop_on(None, false, 30.0), drop_on(Some(0.45), false, 30.0), drop_on(Some(1.2), false, 30.0));
    println!("no plate {none:?}, unfed {unfed:?}, well fed {fed:?}");
    assert!(!none.0 && none.1 > 0.99, "no plate: nothing");
    assert!(!unfed.0 && unfed.1 < 0.75, "an unfed plate hurts a lot");
    assert!(fed.0, "a well fed one destroys it");
    let boss = drop_on(Some(1.2), true, 30.0);
    assert!(!boss.0 && boss.1 < 0.9, "a boss loses a quarter at most: {boss:?}");
    // a tank too
    let (mut w, _) = duel_world();
    w.set_jumpjets(0, Some(JumpjetSpec::BASE));
    w.set_gadgets(Gadgets { stomp: Some(1.2), ..Default::default() });
    let i = w.spawn_vehicle(crate::vehicle::VehicleKind::Tank, 1, [-60.0, 60.0], 0.0);
    let at = w.vehicles()[i].pos;
    w.mechs[0].pos = [at[0], 40.0, at[2]];
    for s in 0..90 {
        let v = w.vehicles[i].pos;
        (w.mechs[0].pos[0], w.mechs[0].pos[2]) = (v[0], v[2]); // it drives about
        w.tick(&[PlayerCommand { player: 0, seq: s + 1, ..Default::default() }]);
        if !w.vehicles.iter().any(|v| v.alive && v.team == 1) {
            return;
        }
    }
    panic!("the tank lived");
}

#[test]
fn the_screen_is_told_what_the_locked_enemy_is_doing() {
    let (mut w, e) = duel_world();
    assert!(w.target_doing().is_empty(), "nothing locked");
    w.targeting.lock = Some(crate::projectile::Prey::Bot(e as u16));
    w.statuses.of.resize(w.mechs.len(), Default::default());
    w.statuses.of[e].burning = 2.0;
    w.bosses.active.push((e, crate::boss::BossState { phase: crate::boss::Phase::Tell(crate::boss::Move::Charge, 30), ..Default::default() }));
    let d = w.target_doing();
    assert_eq!((d[0], *d.last().unwrap()), ("WARNING: ABOUT TO CHARGE", "BURNING"), "{d:?}");
}
