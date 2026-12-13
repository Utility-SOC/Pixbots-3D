use pixbots_modes::cpu_bots::solo_seats_for;
use pixbots_modes::runner::ModeRunner;
use pixbots_modes::{all_metadata, build_plugin, BotSkill, ModeEvent, ModeId};
use pixbots_sim::TICK_HZ;

#[test]
fn all_the_modes_run_solo_with_cpu_bots_and_are_deterministic() {
    assert_eq!(all_metadata().len(), 11);
    for id in ModeId::ALL {
        let p1 = build_plugin(id);
        let seats1 = solo_seats_for(p1.as_ref(), None, BotSkill::Normal);
        let mut r1 = ModeRunner::new(p1, seats1, 42);

        let p2 = build_plugin(id);
        let seats2 = solo_seats_for(p2.as_ref(), None, BotSkill::Normal);
        let mut r2 = ModeRunner::new(p2, seats2, 42);

        for _ in 0..(TICK_HZ * 4) {
            r1.step_solo_autopilot();
            r2.step_solo_autopilot();
        }
        assert_eq!(
            r1.world.state_hash(),
            r2.world.state_hash(),
            "{} must be deterministic",
            id.slug()
        );
        let hud = r1.hud();
        assert!(!hud.title.is_empty(), "{} has HUD title", id.slug());
    }
}

#[test]
fn x_hero_siege_and_pvp_lane_defense_accept_player_spend_events() {
    let p = build_plugin(ModeId::XHeroSiege);
    let seats = solo_seats_for(p.as_ref(), None, BotSkill::Normal);
    let mut r = ModeRunner::new(p, seats, 99);
    let before = r.world.mechs().len();
    r.send_event(ModeEvent::PlayerSpend { slot: 0, option: 0 });
    assert_eq!(r.world.mechs().len(), before + 1, "bought a defense turret");

    let p = build_plugin(ModeId::PvpLaneDefense);
    let seats = solo_seats_for(p.as_ref(), None, BotSkill::Normal);
    let mut r = ModeRunner::new(p, seats, 99);
    let before = r.world.mechs().len();
    r.send_event(ModeEvent::PlayerSpend { slot: 0, option: 0 });
    assert_eq!(r.world.mechs().len(), before + 1, "sent a mercenary squad");
}

#[test]
fn the_class_modes_shop_from_command_bits_and_the_build_test_modes_stay_plain() {
    use pixbots_modes::cpu_bots::solo_seats_for;
    use pixbots_modes::runner::ModeRunner;
    use pixbots_modes::{build_plugin, BotSkill, ModeId};
    use pixbots_sim::command::{PlayerCommand, BTN_POWER, BTN_SHOP_1};
    for id in ModeId::ALL {
        let plugin = build_plugin(id);
        let seats = solo_seats_for(plugin.as_ref(), None, BotSkill::Normal);
        let mut r = ModeRunner::new(plugin, seats, 11);
        let plain = matches!(id, ModeId::GarageGhosts | ModeId::DailyTable | ModeId::ChampionshipNight);
        assert_eq!(r.heroes.is_empty(), plain, "{id:?}");
        if plain {
            continue;
        }
        let press = |r: &mut ModeRunner, buttons| r.step(&[PlayerCommand { player: 0, buttons, ..Default::default() }]);
        press(&mut r, BTN_SHOP_1);
        press(&mut r, 0);
        press(&mut r, BTN_SHOP_1);
        press(&mut r, BTN_POWER);
        assert_eq!((r.heroes[0].class, r.heroes[0].levels), (Some(0), [1, 0, 0]), "{id:?}");
        assert!(r.heroes[0].wait > 0, "{id:?}: the air strike went off");
        for _ in 0..1800 {
            press(&mut r, 0);
        }
        if r.seats.len() > 1 {
            assert!(r.heroes.iter().skip(1).all(|h| h.class.is_some()), "{id:?}: CPU seats picked");
        }
    }
}

#[test]
fn a_fallen_player_is_told_comes_back_alive_and_the_siege_allies_hold_the_core() {
    use pixbots_modes::cpu_bots::solo_seats_for;
    use pixbots_modes::runner::ModeRunner;
    use pixbots_modes::{build_plugin, BotSkill, ModeId};
    use pixbots_sim::command::PlayerCommand;
    let plugin = build_plugin(ModeId::XHeroSiege);
    let seats = solo_seats_for(plugin.as_ref(), None, BotSkill::Normal);
    let mut r = ModeRunner::new(plugin, seats, 7);
    let (mut fell, mut came_back, mut told, mut far) = (false, false, false, 0u32);
    let mut alive_ticks = 0u32;
    for t in 1..60 * 150 {
        r.step(&[PlayerCommand { player: 0, seq: t, ..Default::default() }]);
        let m = r.world.mechs();
        if m[0].dead {
            fell = true;
            told |= r.status(0).contains("BACK IN");
        } else if fell {
            came_back = true;
        }
        for ally in &m[1..3] {
            if !ally.dead {
                alive_ticks += 1;
                far += u32::from(ally.pos[0].hypot(ally.pos[2]) > 130.0);
            }
        }
        assert!(m.len() <= 64, "fallen wave bots give up their places");
        if r.outcome.is_some() {
            break;
        }
    }
    assert!(fell, "an idle player is overrun in time");
    assert!(told && came_back, "told {told}, back {came_back}");
    assert!(far * 10 < alive_ticks, "allies stray: {far} of {alive_ticks}");
}
