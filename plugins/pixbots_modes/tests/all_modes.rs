use pixbots_modes::cpu_bots::solo_seats_for;
use pixbots_modes::runner::ModeRunner;
use pixbots_modes::{all_metadata, build_plugin, BotSkill, ModeEvent, ModeId};
use pixbots_sim::TICK_HZ;

#[test]
fn all_ten_modes_run_solo_with_cpu_bots_and_are_deterministic() {
    assert_eq!(all_metadata().len(), 10);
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
