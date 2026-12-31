use super::*;
use crate::body::CubeSpec;
use crate::terrain::Piece;
use crate::weapons::*;

fn spec() -> BodySpec {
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

fn gun(damage: f32, interval: f32, elem: u8) -> MountSpec {
    MountSpec {
        muzzle: Muzzle { pos: [0.0, 10.0, -4.0], mount: None },
        damage,
        kind: WeaponKind::Kinetic,
        elem,
        angle: 0.0,
        interval,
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

fn lost(w: &World, j: usize) -> f32 {
    let b = w.bodies[j].as_ref().unwrap();
    b.max_hp() * (1.0 - b.integrity())
}

fn foe(w: &mut World, at: [f32; 3]) -> usize {
    w.add_bot(1, at, 0.0, &spec(), vec![], Mobility::default(), None, 1)
}

fn fire(seq: u32, on: bool) -> PlayerCommand {
    PlayerCommand { player: 0, seq, buttons: if on { BTN_FIRE_1 } else { 0 }, ..Default::default() }
}

/// `spec`, with its cockpit on a neck one cube wide.
fn necked() -> crate::body::BodySpec {
    let mut b = spec();
    let top = b.cubes.iter().filter(|c| c.group == GROUP_TORSO).map(|c| c.cell[1]).max().unwrap();
    let stem = b.cubes.iter().find(|c| c.group == GROUP_TORSO && c.cell[1] == top).unwrap().clone();
    for c in b.cubes.iter_mut() {
        c.head = false;
    }
    for (n, head) in [(1, false), (2, false), (3, true)] {
        b.cubes.push(crate::body::CubeSpec { cell: [stem.cell[0], top + n, stem.cell[2]], group: GROUP_TORSO, hp: 45.0, core: false, head });
    }
    b
}

#[test]
fn the_tables_damage_strips_a_bot_from_the_outside_and_still_kills_in_the_end() {
    for tick in 0..60 {
        let mut w = boss_world(0.0, vec![]);
        w.set_body(0, &necked());
        w.tick = tick; // which cube it starts at goes by the tick
        let hp = w.bodies[0].as_ref().unwrap().max_hp();
        w.bite(0, hp * 0.3);
        assert!(!w.mechs[0].dead, "tick {tick}: dead with {:.2} of the body left", w.mechs[0].integrity);
        w.bite(0, hp * 2.0);
        assert!(w.mechs[0].dead, "tick {tick}");
    }
}

#[test]
fn a_guns_damage_never_depends_on_the_gun_beside_it() {
    for other in [None, Some(0.14f32), Some(0.5)] {
        let mut w = World::new(1, 1);
        let mut m = vec![gun(1000.0, 1.2, 1)];
        if let Some(i) = other {
            m.push(gun(10.0, i, 7));
        }
        w.set_mounts(0, m);
        let mut seen = 0;
        for s in 1..=1200 {
            w.tick(&[fire(s, true)]);
            if w.events.fired.iter().any(|f| f.elem == 1) {
                let d = w.flying.shots.iter().rfind(|s| s.elem == 1).unwrap().dmg;
                assert!((d - 1000.0 * tune().player_shot).abs() < 0.01, "beside {other:?}: {d}");
                seen += 1;
            }
        }
        assert!(seen > 10);
    }
}

#[test]
fn hazard_ground_hurts_enemies_as_it_hurts_the_player() {
    let mut w = World::new(3, 1);
    w.set_body(0, &spec());
    w.set_terrain(vec![Piece::hazard(2, [0.0, 0.0], [300.0, 1.0, 300.0], 40.0)]);
    let e = foe(&mut w, [80.0, 0.0, 0.0]);
    w.mechs[0].pos = [-80.0, 0.0, 0.0];
    for _ in 0..240 {
        w.tick(&[]);
    }
    let (a, b) = (lost(&w, 0), lost(&w, e));
    assert!(a > 100.0 && (a - b).abs() < 25.0, "player {a}, enemy {b}");
    assert!(w.waves.tel.taken_env > 100.0 && w.waves.tel.taken == 0.0, "the table's damage is kept apart from the enemies'");
}

#[test]
fn a_big_hazard_hit_lands_whole_and_the_shield_takes_it_first() {
    let mut w = World::new(3, 1);
    w.set_body(0, &spec());
    w.bite(0, 300.0);
    assert!((lost(&w, 0) - 300.0).abs() < 1.0, "not one cube's worth: {}", lost(&w, 0));
    w.bodies[0].as_mut().unwrap().repair();
    w.set_shield(1.0);
    let full = w.shield.left;
    w.bite(0, 100.0);
    assert!((full - w.shield.left - 100.0).abs() < 0.01 && lost(&w, 0) == 0.0);
}

#[test]
fn friendly_fire_is_on_for_bolts_when_it_is_on() {
    for on in [false, true] {
        let mut w = World::new(3, 2);
        w.set_friendly_fire(on);
        w.set_body(0, &spec());
        w.set_body(1, &spec());
        w.place_bot(0, [0.0; 3], 0.0, 0);
        w.place_bot(1, [0.0, 0.0, -60.0], 0.0, 0);
        w.set_mounts(0, vec![gun(200.0, 0.3, 7)]);
        for s in 1..=300 {
            w.tick(&[fire(s, true)]);
        }
        assert_eq!(lost(&w, 1) > 100.0, on, "friendly fire {on}: lost {}", lost(&w, 1));
        assert_eq!(lost(&w, 0), 0.0, "never its own shots");
    }
}

#[test]
fn decoys_do_not_pile_up_while_there_is_nobody_to_fool() {
    let mut w = World::new(3, 1);
    w.set_body(0, &spec());
    w.set_gadgets(Gadgets { decoy: Some((8.0, 4.0)), ..Default::default() });
    for _ in 0..3600 {
        w.tick(&[]);
    }
    foe(&mut w, [200.0, 0.0, 0.0]);
    let mut most = 0;
    for _ in 0..60 {
        w.tick(&[]);
        most = most.max(w.gadgets.decoys.len());
    }
    assert_eq!(most, 1);
}

#[test]
fn mending_shows_at_once() {
    let mut w = World::new(3, 1);
    w.set_body(0, &spec());
    for c in 0..30 {
        let d = w.bodies[0].as_mut().unwrap().damage(c, 30.0);
        w.after_damage(0, [0.0; 3], d, false);
    }
    let before = w.mechs[0].integrity;
    w.zone_state.buffs.push(crate::zones::ActiveBuff { kind: crate::zones::BuffKind::Regen, left: 45.0 });
    w.director.phase = Phase::Fighting;
    w.waves.hold_open = true;
    for _ in 0..600 {
        w.tick(&[]);
    }
    assert!(w.mechs[0].integrity > before + 0.05);
    assert_eq!(w.mechs[0].integrity, w.bodies[0].as_ref().unwrap().integrity());
}

#[test]
fn a_squad_follows_its_orders_with_either_ai() {
    for smart in [false, true] {
        let mut w = World::new(5, 1);
        w.set_body(0, &spec());
        if smart {
            w.enable_game_systems(GameSystems { zones: false, continuous: false });
        }
        w.set_carrier_mode(true);
        w.director.phase = Phase::Fighting;
        w.waves.hold_open = true;
        let j = w.add_bot(0, [0.0; 3], 0.0, &spec(), vec![], Mobility::default(), Some(AiParams::default()), 0);
        foe(&mut w, [0.0, 0.0, -200.0]);
        w.order_squad(j, Some([150.0, 120.0]), false);
        for _ in 0..1200 {
            w.tick(&[]);
        }
        let p = w.mechs[j].pos;
        let off = (p[0] - 150.0).dhypot(p[2] - 120.0);
        assert!(off < 25.0, "smart {smart}: {off} m from where it was sent");
    }
}

#[test]
fn a_resonator_shot_that_kills_still_chains() {
    for dmg in [60.0f32, 200000.0] {
        let mut w = World::new(5, 1);
        w.set_body(0, &spec());
        w.set_status_enabled(true);
        for x in [0.0, 25.0, -25.0] {
            foe(&mut w, [x, 0.0, -80.0]);
        }
        let mut g = gun(dmg, 5.0, 1);
        g.procs = 1 << crate::status::LIGHTNING;
        w.set_mounts(0, vec![g]);
        for s in 1..=90 {
            w.tick(&[fire(s, s < 3)]);
        }
        assert_eq!(w.mechs[1].dead, dmg > 1000.0);
        assert!(lost(&w, 2) > 0.0 && lost(&w, 3) > 0.0, "{dmg}: {} {}", lost(&w, 2), lost(&w, 3));
    }
}

#[test]
fn burning_counts_for_whoever_lit_it_and_does_not_set_off_reactive_plating() {
    let mut w = World::new(5, 1);
    w.set_body(0, &spec());
    w.set_status_enabled(true);
    let e = foe(&mut w, [0.0, 0.0, -30.0]);
    w.waves.tel.enemies.push(Default::default());
    w.tiles.reactive = Some(1.0);
    w.give_status(e, crate::status::FIRE, 200.0, Some(0));
    w.give_status(0, crate::status::FIRE, 200.0, Some(e));
    for _ in 0..60 {
        w.tick(&[]);
    }
    assert!(w.waves.tel.dmg_by_weapon[crate::status::FIRE as usize] > 0.0, "the player's burn");
    assert!(w.waves.tel.enemies[0].dealt > 0.0, "the enemy's burn");
    assert!(w.tiles.reactive_queue.is_empty(), "a burn is no hit from close by");
    assert!((w.waves.tel.dmg_by_weapon[crate::status::FIRE as usize] - lost(&w, e)).abs() < 0.5, "only the burn hurt it");
}

#[test]
fn an_enemy_leads_by_its_own_guns_speed() {
    let mut w = World::new(5, 1);
    w.set_body(0, &spec());
    let e = foe(&mut w, [0.0, 0.0, -200.0]);
    let mut slow = gun(10.0, 1.0, 6);
    slow.kind = WeaponKind::Explosive;
    w.set_mounts(e, vec![slow]);
    assert!(w.lead_scale(e) > 1.05, "a shell is slower than a bolt: {}", w.lead_scale(e));
    slow.special = SPECIAL_LANCE;
    w.set_mounts(e, vec![slow]);
    assert_eq!(w.lead_scale(e), 0.0, "a Lance needs no lead");
}

fn boss_world(x: f32, pieces: Vec<Piece>) -> World {
    let mut w = World::new(5, 1);
    w.set_terrain(pieces);
    w.set_body(0, &spec());
    let e = foe(&mut w, [0.0, 0.0, -100.0]);
    w.bosses.active.push((e, crate::boss::BossState { phase: crate::boss::Phase::Tell(crate::boss::Move::Charge, crate::boss::TELL_TICKS), round: 1 }));
    w.director.phase = Phase::Fighting;
    w.waves.hold_open = true;
    w.mechs[0].pos = [0.0; 3];
    // the player stands still until the lane is locked, then steps `x` aside
    while w.bosses.active[0].1.tell().is_some() {
        w.tick(&[]);
        if w.bosses.active[0].1.tell().is_some_and(|t| t.1 > 0.7) {
            w.mechs[0].pos = [x, 0.0, 0.0];
        }
    }
    w
}

#[test]
fn a_boss_charge_hits_once_whoever_stays_in_its_lane_and_misses_whoever_leaves_it() {
    for (x, hits) in [(0.0f32, true), (45.0, false)] {
        let mut w = boss_world(x, vec![]);
        let lane = w.bosses.lanes[0];
        assert!(lane.dir[1] > 0.99 && lane.len > 100.0, "straight at where the player stood: {lane:?}");
        let start = w.mechs[1].pos;
        for _ in 0..90 {
            w.tick(&[]);
            assert!(w.mechs[1].pos[0].abs() < 6.0, "the boss keeps to its lane: {:?}", w.mechs[1].pos);
        }
        assert!(w.mechs[1].pos[2] - start[2] > 80.0, "and runs it");
        let took = lost(&w, 0) / 2430.0;
        if hits {
            assert!(took > 0.05 && took < 0.16, "one heavy hit: {took}");
            assert!(w.mechs[0].pos[0].dhypot(w.mechs[0].pos[2]) > 5.0, "and a shove");
        } else {
            assert_eq!(took, 0.0);
        }
        assert!(w.bosses.lanes.is_empty());
    }
}

#[test]
fn cover_stops_a_boss_charge_and_the_lane_shown_ends_there() {
    let mut w = boss_world(0.0, vec![Piece::cover(0, [0.0, -50.0], [12.0, 30.0, 4.0])]);
    let l = w.bosses.lanes[0];
    assert!(l.from[1] + l.len < -45.0, "{l:?}");
    for _ in 0..90 {
        w.tick(&[]);
    }
    assert!(w.mechs[1].pos[2] < -45.0 && lost(&w, 0) == 0.0, "{:?}", w.mechs[1].pos);
}

#[test]
fn a_boss_never_summons_a_boss_and_its_reinforcements_are_the_waves_own() {
    let plain = EnemyTemplate {
        spec: spec(),
        muzzles: vec![[0.0, 10.0, -4.0].into()],
        mobility: Mobility::default(),
        ai: AiParams::default(),
        kit: vec![],
        mounts: vec![gun(1.0, 1.0, 7)],
        boss: false,
        cloak: true,
        scale: 1.0,
        shield: 0.0,
        heal: None,
        jam: None,
        smoke: false,
    };
    let mut boss = plain.clone();
    boss.boss = true;
    boss.cloak = false;
    let mut w = World::new(5, 1);
    w.set_body(0, &spec());
    w.set_templates(vec![boss, plain]);
    w.director.wave = 60;
    w.director.phase = Phase::Fighting;
    w.waves.hold_open = true;
    let e = foe(&mut w, [0.0, 0.0, -200.0]);
    w.bosses.active.push((e, crate::boss::BossState { phase: crate::boss::Phase::Tell(crate::boss::Move::Summon, 0), round: 3 }));
    w.tick(&[]);
    assert_eq!(w.bosses.summoned.len(), 2);
    for &j in &w.bosses.summoned {
        assert_eq!(w.mechs[j].kind, 2, "the ordinary design");
        assert!(w.ecloak[j].has, "with its own systems");
        let want = 2430.0 * w.difficulty.wave_hp_multiplier(60).min(w.hp_cap).max(1.0);
        assert!((w.bodies[j].as_ref().unwrap().max_hp() / want - 1.0).abs() < 0.01, "as tough as the wave");
    }
}

#[test]
fn guided_shots_do_not_see_through_a_cloak() {
    let mut w = World::new(5, 1);
    w.set_body(0, &spec());
    let e = foe(&mut w, [0.0, 0.0, -200.0]);
    let sh = Shot {
        pos: [20.0, 12.0, -60.0],
        vel: [0.0, 0.0, 100.0],
        ttl: 5.0,
        owner: e as u8,
        kind: 0,
        dmg: 10.0,
        elem: 9,
        mix: [0; crate::projectile::SYNERGIES],
        pierce: 0,
        seek: true,
        stray: 0.0,
        prey: None,
        area: 0.0,
        straight: false,
        procs: 0,
    };
    let sees =
        |w: &World| (w.homing_vector(&sh, &crate::flight::shares(&sh.mix)).is_some(), w.lightning_lock(e, [0.0, 10.0, -60.0], [0.0, 0.0, 1.0]).is_some());
    w.mechs[0].pos = [0.0; 3];
    assert_eq!(sees(&w), (true, true));
    w.mechs[0].stealth = 1.0;
    assert_eq!(sees(&w), (false, false));
    w.mechs[e].pos = [0.0, 0.0, -20.0]; // close enough to notice it
    assert_eq!(sees(&w), (true, true));
}

#[test]
fn the_number_keys_pick_a_fire_group_that_has_a_gun_and_never_the_classic_nuke() {
    let mut w = World::new(5, 1);
    w.set_body(0, &spec());
    let mut second = gun(10.0, 1.0, 7);
    second.groups = 0b100;
    w.set_mounts(0, vec![gun(10.0, 1.0, 7), second]);
    for (seq, (key, group)) in [(3u8, 2u8), (2, 2), (4, 2), (1, 0)].into_iter().enumerate() {
        w.tick(&[PlayerCommand { player: 0, seq: seq as u32 + 1, weapon: key, ..Default::default() }]);
        assert_eq!((w.fire_state(0).0, w.mechs[0].weapon), (group, 0), "key {key}");
    }
}

#[test]
fn an_early_boss_calls_a_gunship_every_half_minute_and_never_has_more_than_two() {
    use crate::vehicle::VehicleKind;
    let mut w = World::new(5, 1);
    w.set_vehicles_enabled(true);
    w.set_body(0, &spec());
    let e = foe(&mut w, [0.0, 0.0, -150.0]);
    w.bosses.active.push((e, crate::boss::BossState::new()));
    w.director.wave = 5;
    w.director.phase = Phase::Fighting;
    w.waves.hold_open = true;
    let up = |w: &World| w.vehicles.iter().filter(|v| v.alive && v.kind == VehicleKind::Helicopter).count();
    let (mut last, mut calls) = (0, Vec::new());
    for t in 0..180 * TICK_HZ {
        w.mechs[0].dead = false; // the boss always has someone to fight
        w.tick(&[]);
        let n = up(&w);
        assert!(n <= 2, "{n} in the air after {} s", t / TICK_HZ);
        if n > last {
            calls.push(t / TICK_HZ);
        }
        last = n;
        if t == 100 * TICK_HZ {
            assert_eq!(n, 2, "two, and no more though it would have called again");
            w.vehicles.iter_mut().find(|v| v.alive).unwrap().alive = false;
            last = 1;
        }
    }
    assert_eq!(calls.len(), 3, "two, then one for the one shot down: {calls:?}");
    assert!(calls.windows(2).all(|c| c[1] - c[0] >= 25), "well apart: {calls:?}");
    // the later bosses call as they did
    w.director.wave = 50;
    assert_eq!([1, 2, 3, 4].map(|n| w.boss_calls_on(n)), [true, false, true, false]);
}
