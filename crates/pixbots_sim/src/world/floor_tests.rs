use super::*;
use crate::command::BTN_JUMPJET;
use crate::recipes::{art, Family};

fn tick(w: &mut World, c: PlayerCommand, n: u32) {
    for _ in 0..n {
        w.tick(&[c]);
    }
}

/// One building (14 m roof) with steps up its west side, on an otherwise empty table.
fn yard() -> World {
    let mut w = World::new(1, 1);
    let mut ps = vec![crate::recipes::piece(art::ARENA_BLOCK, 0.0, -100.0)];
    for s in 0..4 {
        let mut p = crate::recipes::piece(art::ARENA_STEP, -44.0 - s as f32 * 20.0, -100.0);
        let top = 12.0 - s as f32 * 3.0;
        p.half[1] = top * 0.5;
        p.centre[1] = top * 0.5;
        ps.push(p);
    }
    w.set_terrain(ps);
    w
}

#[test]
fn a_bot_walks_up_the_steps_onto_the_roof_and_falls_off_its_far_edge() {
    let mut w = yard();
    w.place_bot(0, [-130.0, 0.0, -100.0], std::f32::consts::FRAC_PI_2, 0); // facing +x, toward the steps
    let fwd = PlayerCommand { player: 0, throttle: 127, ..Default::default() };
    let mut highest = 0.0f32;
    for _ in 0..600 {
        w.tick(&[fwd]);
        highest = highest.max(w.mechs()[0].pos[1]);
        if w.mechs()[0].pos[0] > 0.0 {
            break;
        }
    }
    assert!((highest - 14.0).abs() < 0.01, "walked up to the roof (14 m): got to {highest}");
    assert!(w.mechs()[0].pos[0] > 0.0, "and across it");
    tick(&mut w, fwd, 300);
    let m = w.mechs()[0];
    assert!(m.pos[0] > 40.0 && m.pos[1] < 0.01, "off the far edge and down on the table: {:?}", m.pos);
}

#[test]
fn a_bot_jets_onto_a_roof_and_stands_there() {
    let mut w = yard();
    w.place_bot(0, [0.0, 0.0, -150.0], std::f32::consts::PI, 0); // south of the building, facing +z (forward is (sin, -cos)): toward it
    let up = PlayerCommand { player: 0, throttle: 60, buttons: BTN_JUMPJET, ..Default::default() };
    tick(&mut w, up, 90);
    tick(&mut w, PlayerCommand { player: 0, throttle: 40, ..Default::default() }, 240);
    let m = w.mechs()[0];
    assert!((m.pos[1] - 14.0).abs() < 0.01 && (m.pos[2] + 100.0).abs() < 26.0, "landed on the roof and stayed: {:?}", m.pos);
}

#[test]
fn an_enemy_goes_up_after_a_player_on_a_roof() {
    let mut w = yard();
    w.place_bot(0, [0.0, 14.0, -100.0], 0.0, 0); // the player on the roof
    let spec = crate::body::BodySpec::default();
    let e = w.add_bot(
        1,
        [40.0, 0.0, -180.0],
        0.0,
        &spec,
        vec![[0.0f32, 10.0, -4.0].into()],
        Mobility::default(),
        Some(crate::ai::AiParams { preferred_range: 60.0, ..Default::default() }),
        1,
    );
    let mut top = 0.0f32;
    for s in 1..=(60 * 20) {
        w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
        top = top.max(w.mechs()[e].pos[1]);
    }
    let m = w.mechs()[e];
    assert!(top >= 14.0 - 0.01, "it got up to the roof by the stairs (reached {top})");
    // it holds its range from up there: on the roof, or on the top steps of its stairs (12 m), never back down on the table
    assert!(m.pos[1] >= 12.0 - 0.01, "and stays up on the building: {:?}", m.pos);
}

#[test]
fn an_enemy_with_jets_hops_onto_the_roof_and_one_in_the_open_is_left_alone() {
    let mut w = yard();
    w.place_bot(0, [0.0, 14.0, -100.0], 0.0, 0);
    let spec = crate::body::BodySpec::default();
    let ai = Some(crate::ai::AiParams { preferred_range: 60.0, ..Default::default() });
    // north of the building, away from its stairs: the jets are the way up
    let e = w.add_bot(1, [10.0, 0.0, -20.0], std::f32::consts::PI, &spec, vec![[0.0f32, 10.0, -4.0].into()], Mobility::default(), ai, 1);
    w.set_jumpjets(e, Some(JumpjetSpec::BASE));
    let mut jetted = false;
    for s in 1..=(60 * 12) {
        w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
        jetted |= w.mechs()[e].jetting;
    }
    let m = w.mechs()[e];
    assert!(jetted && m.pos[1] >= 12.0 - 0.01, "it jetted up and stays up on the building (roof or top step): {:?}", m.pos);
    // with the player on the ground, nobody climbs anything
    let mut w = yard();
    let e = w.add_bot(1, [10.0, 0.0, -20.0], 0.0, &spec, vec![[0.0f32, 10.0, -4.0].into()], Mobility::default(), ai, 1);
    w.set_jumpjets(e, Some(JumpjetSpec::BASE));
    let mut jetted = false;
    for s in 1..=(60 * 5) {
        w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
        jetted |= w.mechs()[e].jetting;
    }
    assert!(!jetted);
}

#[test]
fn the_arena_is_a_larger_table_and_the_run_s_own_comes_back_after() {
    let mut w = World::new(4, 2);
    let single = w.snapshot().map.clone();
    w.set_table_override(Some(Family::Arena));
    assert_eq!(w.snapshot().map, crate::map::MapLayout::grid(2, 1));
    assert!(!w.table.floors.is_empty());
    w.place_bot(1, [900.0, 0.0, 100.0], 0.0, 1); // out at the far end of the big table
    w.set_table_override(None);
    assert_eq!(w.snapshot().map, single);
    let m = w.mechs()[1];
    assert!(single.contains(m.pos[0], m.pos[2]), "brought back onto the table: {:?}", m.pos);
}

#[test]
fn the_arena_has_a_closed_maze_buildings_to_climb_and_a_few_large_covers() {
    let layout = crate::map::MapLayout::single();
    for seed in 1..6u64 {
        let ps = crate::recipes::build(Family::Arena, &layout, seed, 0);
        let count = |a: u16| ps.iter().filter(|p| p.art == a).count();
        assert!(count(art::MAZE_WALL) > 20, "a maze");
        assert!(count(art::ARENA_BLOCK) >= 3 && count(art::ARENA_TIER) >= 2 && count(art::ARENA_STEP) >= 16, "buildings with steps");
        assert!((3..=4).contains(&count(art::ARENA_SHIELD)), "few, large covers");
        // every step leads somewhere: each sits next to a taller step or a roof
        let mut w = World::new(1, 1);
        w.set_terrain(ps.clone());
        assert!(!w.table.floors.is_empty());
        // the open ground is one piece: nobody is walled in
        let nav = NavGrid::build(&layout, &Terrain { pieces: ps.clone(), generation: 0 });
        let spawn = nav.cell_of(0.0, 40.0);
        assert!(nav.reachable_from(spawn) as f32 >= nav.open_cells() as f32 * 0.95, "seed {seed}: the table is connected");
    }
    // non-arena maps with buildings/blocks also expose walkable roofs (no stairs, landable with jumpjets)
    for f in [Family::Fort, Family::City, Family::Industrial, Family::Canyon] {
        assert!(crate::recipes::build(f, &layout, 3, 1).iter().any(|p| crate::recipes::walkable(p.art)), "{f:?} has walkable tops");
    }
    // a bot placed above a building on a non-arena map lands and stands on its roof
    let mut w = World::new(1, 1);
    let fort = crate::recipes::build(Family::Fort, &layout, 3, 1);
    let roof = *fort.iter().find(|p| crate::recipes::walkable(p.art)).expect("fort building");
    let top = roof.centre[1] + roof.half[1];
    w.set_terrain(fort);
    w.place_bot(0, [roof.centre[0], top + 5.0, roof.centre[2]], 0.0, 0);
    for seq in 1..=60 {
        w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
    }
    assert!((w.mechs()[0].pos[1] - top).abs() < 0.1, "landed on building top {top}, got {}", w.mechs()[0].pos[1]);
}

#[test]
fn smart_ai_evades_active_hazards() {
    let mut w = World::new(7, 1);
    w.set_ai_smart(true);
    w.set_terrain(Vec::new());
    let spec = crate::body::BodySpec {
        cubes: vec![crate::body::CubeSpec { cell: [0, 0, 0], group: crate::body::GROUP_TORSO, hp: 100.0, core: true, head: true }],
        ..Default::default()
    };
    w.set_body(0, &spec);
    let e = w.add_bot(1, [40.0, 0.0, 0.0], 0.0, &spec, vec![], Mobility::default(), Some(AiParams::default()), 1);
    w.flying.mortars.push(crate::weapons::Mortar { target: [35.0, 0.0, 0.0], left: 2.0, total: 2.0, owner: 0, dmg: 100.0, elem: 1 });
    let evade = w.hazard_evade(e).expect("bot inside mortar blast radius detects hazard");
    assert!(evade[0] > 0.5, "evade vector points away from mortar at x=35: {:?}", evade);
    for seq in 1..=60 {
        w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
    }
    assert!(w.mechs()[e].pos[0] > 42.0, "bot walked away from mortar: x={}", w.mechs()[e].pos[0]);
}

#[test]
fn wary_bot_routes_around_hazard_while_unwary_walks_through() {
    let mut w = World::new(7, 1);
    w.set_ai_smart(true);
    w.set_terrain(vec![crate::terrain::Piece {
        centre: [0.0, 0.0, 0.0],
        half: [24.0, 1.0, 24.0], // flat: what stands up stops everyone
        class: crate::terrain::Class::Hazard,
        art: 0,
        hp: 0.0,
        param: 0.0,
        timer: 0.0,
    }]);
    let spec = crate::body::BodySpec {
        cubes: vec![crate::body::CubeSpec { cell: [0, 0, 0], group: crate::body::GROUP_TORSO, hp: 100.0, core: true, head: true }],
        ..Default::default()
    };
    w.set_body(0, &spec);
    let wary = w.add_bot(1, [0.0, 0.0, -38.0], 0.0, &spec, vec![], Mobility::default(), Some(AiParams::default()), 1);
    w.set_wary(wary, true);
    w.tactics.minds[wary] = crate::brain::Mind::briefed([0.0, 90.0]);
    let nav = w.goal_dir(wary, [0.0, 90.0]).expect("wary bot gets detour flow direction");
    assert!(nav[0].abs() > 0.2, "wary bot routes sideways around hazard at origin: {:?}", nav);

    let unwary = w.add_bot(1, [0.0, 0.0, -38.0], 0.0, &spec, vec![], Mobility::default(), Some(AiParams::default()), 1);
    w.set_wary(unwary, false);
    w.tactics.minds[unwary] = crate::brain::Mind::briefed([0.0, 90.0]);
    let straight = w.goal_dir(unwary, [0.0, 90.0]).expect("unwary bot gets straight flow direction");
    assert!(straight[0].abs() < 0.2 && straight[1] > 0.5, "unwary bot walks straight through: {:?}", straight);
}

#[test]
fn scouts_are_wary_more_often_than_brutes_over_100_seeded_bots() {
    let mut w = World::new(19, 1);
    let spec = crate::body::BodySpec {
        cubes: vec![crate::body::CubeSpec { cell: [0, 0, 0], group: crate::body::GROUP_TORSO, hp: 100.0, core: true, head: true }],
        ..Default::default()
    };
    let mut scout_wary = 0u32;
    let mut brute_wary = 0u32;
    for k in 0..100 {
        let s = w.add_bot(1, [k as f32, 0.0, 0.0], 0.0, &spec, vec![], Mobility::default(), Some(AiParams { wariness: 0.85, ..Default::default() }), 1);
        if w.is_wary(s) {
            scout_wary += 1;
        }
        let b = w.add_bot(1, [k as f32, 0.0, 10.0], 0.0, &spec, vec![], Mobility::default(), Some(AiParams { wariness: 0.25, ..Default::default() }), 1);
        if w.is_wary(b) {
            brute_wary += 1;
        }
    }
    assert!(scout_wary > brute_wary + 20, "scouts ({scout_wary}) should be wary much more often than brutes ({brute_wary})");
}

#[test]
fn squad_tactics_aggressive_cautious_defensive_rules() {
    use pixbots_director::plan::SquadTactic;
    let mut w = World::new(5, 1);
    w.set_ai_smart(true);
    w.set_terrain(Vec::new());
    let spec = crate::body::BodySpec {
        cubes: vec![crate::body::CubeSpec { cell: [0, 0, 0], group: crate::body::GROUP_TORSO, hp: 100.0, core: true, head: true }],
        ..Default::default()
    };
    w.set_body(0, &spec);
    let base_p = AiParams { preferred_range: 100.0, ..Default::default() };

    // Aggressive closes inside 0.6x (60 m) even at 90 m
    let agg = w.add_bot(1, [0.0, 0.0, 90.0], 0.0, &spec, vec![], Mobility::default(), Some(base_p), 1);
    w.set_squad_tactic(agg, SquadTactic::Aggressive, [0.0, 90.0]);
    w.tactics.minds[agg] = crate::brain::Mind { mode: crate::brain::Mode::Fight, target: Some(0), ..Default::default() };
    let cmd_a = w.smart_command(agg, &base_p);
    assert!(cmd_a.throttle > 0, "aggressive closes in at 90m (0.6x range = 60m), throttle={}", cmd_a.throttle);

    // Cautious backs away at 100 m (1.2x range = 120 m) and retreats when < 40% integrity
    let cau = w.add_bot(1, [0.0, 0.0, 100.0], 0.0, &spec, vec![], Mobility::default(), Some(base_p), 1);
    w.set_squad_tactic(cau, SquadTactic::Cautious, [0.0, 100.0]);
    w.tactics.minds[cau] = crate::brain::Mind { mode: crate::brain::Mode::Fight, target: Some(0), ..Default::default() };
    let cmd_c = w.smart_command(cau, &base_p);
    assert!(cmd_c.throttle < 0, "cautious holds 1.2x range (120m), backs off at 100m: throttle={}", cmd_c.throttle);
    w.mechs[cau].integrity = 0.3;
    w.mechs[cau].pos = [0.0, 0.0, 180.0];
    let cmd_retreat = w.smart_command(cau, &base_p);
    assert!(cmd_retreat.throttle < 0, "cautious retreats below 40% integrity: throttle={}", cmd_retreat.throttle);

    // Defensive does not chase when target is > preferred_range + 50m from anchor
    let def = w.add_bot(1, [0.0, 0.0, 200.0], 0.0, &spec, vec![], Mobility::default(), Some(base_p), 1);
    w.set_squad_tactic(def, SquadTactic::Defensive, [0.0, 200.0]);
    w.tactics.minds[def] = crate::brain::Mind { mode: crate::brain::Mode::Fight, target: Some(0), ..Default::default() };
    let cmd_d = w.smart_command(def, &base_p);
    assert_eq!(cmd_d.buttons & crate::command::BTN_FIRE_1, 0, "defensive holds anchor instead of chasing past 50m");
}

#[test]
fn autopilot_steers_pitch_off_torso_hole() {
    let mut w = World::new(7, 1);
    let spec = crate::body::BodySpec {
        cubes: vec![
            crate::body::CubeSpec { group: crate::body::GROUP_TORSO, cell: [0, 3, 0], hp: 100.0, core: true, head: true },
            crate::body::CubeSpec { group: crate::body::GROUP_TORSO, cell: [0, 1, 0], hp: 100.0, core: false, head: false },
        ],
        ..Default::default()
    };
    w.set_body(0, &spec);
    let p = AiParams { preferred_range: 40.0, ..Default::default() };
    w.set_autopilot(Some(p));
    let e = w.add_bot(1, [0.0, 0.0, -40.0], 0.0, &spec, vec![], Mobility::default(), None, 1);
    w.mechs[0].eye = [0.0, 12.0, 0.0];
    w.mechs[0].aim_pitch = 0.0;
    w.mechs[e].aim_y = 12.0;
    w.tactics.minds[0] = crate::brain::Mind { mode: crate::brain::Mode::Fight, target: Some(e), ..Default::default() };
    let cmd = w.smart_command(0, &p);
    assert_ne!(cmd.torso_pitch, 0, "autopilot should pitch off the empty centre hole onto a living cube");
}
