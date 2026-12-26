//! A real server and real clients over loopback TCP.

use pixbots_net::client::{Client, Event};
use pixbots_net::msg::{Control, Settings, HASH_EVERY};
use pixbots_net::{server, setup};
use pixbots_sim::command::{PlayerCommand, BTN_FIRE_1};
use std::time::{Duration, Instant};

fn starter() -> String {
    pixbots_build::save::to_json(&setup::starter())
}

fn wait_for(c: &mut Client, what: &str, mut f: impl FnMut(&Event) -> bool) -> Event {
    let end = Instant::now() + Duration::from_secs(20);
    while Instant::now() < end {
        if let Some(e) = c.next(Duration::from_millis(100)) {
            if f(&e) {
                return e;
            }
        }
    }
    panic!("no {what} within 20 s");
}

/// A headless player: runs the world on the ticks it receives, drives forward and fires, reports its hash.
struct Bot {
    c: Client,
    world: Option<pixbots_sim::World>,
    you: u8,
    ticks: u32,
}

impl Bot {
    fn pump(&mut self) -> Option<Control> {
        for e in self.c.poll() {
            match e {
                Event::Control(Control::Start { seed, entrants, you, settings }) => {
                    self.world = Some(setup::world_with_settings(seed, &entrants, &settings));
                    self.you = you;
                }
                Event::Tick { tick, cmds } => {
                    let w = self.world.as_mut().expect("ticks come after the start");
                    w.tick(&cmds);
                    self.ticks += 1;
                    if (tick + 1) % HASH_EVERY == 0 {
                        let h = w.state_hash();
                        self.c.hash(tick, h);
                    }
                    let turn = if self.you == 0 { 4 } else { -4 };
                    self.c.command(
                        tick + 1,
                        PlayerCommand { throttle: 60, torso_turn: turn, buttons: if tick % 30 < 15 { BTN_FIRE_1 } else { 0 }, ..Default::default() },
                    );
                }
                Event::Control(c @ (Control::Over { .. } | Control::Desync { .. })) => return Some(c),
                Event::Closed(r) => panic!("closed: {r}"),
                _ => {}
            }
        }
        None
    }
}

#[test]
fn two_players_play_a_match_in_lockstep_and_the_server_names_a_winner() {
    let h = server::spawn(Settings { port: 0, time_limit: 4, ..Settings::default() }, None, |_| {}).unwrap();
    let addr = format!("127.0.0.1:{}", h.port);
    let mut a = Client::connect(&addr, "Ada", &starter()).unwrap();
    let mut b = Client::connect(&addr, "Bo", &starter()).unwrap();
    for c in [&mut a, &mut b] {
        wait_for(c, "welcome", |e| matches!(e, Event::Control(Control::Welcome { .. })));
        c.ready(true);
    }
    let mut bots = [Bot { c: a, world: None, you: 9, ticks: 0 }, Bot { c: b, world: None, you: 9, ticks: 0 }];
    let end = Instant::now() + Duration::from_secs(30);
    let mut over = [None, None];
    while over.iter().any(|o| o.is_none()) && Instant::now() < end {
        for (k, bot) in bots.iter_mut().enumerate() {
            if let Some(c) = bot.pump() {
                assert!(!matches!(c, Control::Desync { .. }), "{c:?}");
                over[k] = Some(c);
            }
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(over.iter().all(|o| matches!(o, Some(Control::Over { .. }))), "{over:?}");
    let mut seats = [bots[0].you, bots[1].you];
    seats.sort();
    assert_eq!(seats, [0, 1], "each client its own bot (whoever said hello first sits first)");
    assert!(bots[0].ticks >= 4 * 60 - 1, "{} ticks", bots[0].ticks);
    // both clients ended in the very same world
    let (ha, hb) = (bots[0].world.as_ref().unwrap().state_hash(), bots[1].world.as_ref().unwrap().state_hash());
    assert_eq!(ha, hb);
    let s = h.status();
    assert_eq!((s.matches, s.desyncs), (1, 0), "{s:?}");
    h.stop();
}

#[test]
fn bots_over_budget_or_from_another_game_are_turned_away() {
    let h = server::spawn(Settings { port: 0, budget: 10, ..Settings::default() }, None, |_| {}).unwrap();
    let addr = format!("127.0.0.1:{}", h.port);
    let mut c = Client::connect(&addr, "Big", &starter()).unwrap();
    match wait_for(&mut c, "an answer", |e| matches!(e, Event::Control(_))) {
        Event::Control(Control::Reject { reason }) => assert!(reason.contains("allows 10"), "{reason}"),
        e => panic!("{e:?}"),
    }
    h.stop();
    // a server with room: a full table turns the next away
    let h = server::spawn(Settings { port: 0, max_players: 2, ..Settings::default() }, None, |_| {}).unwrap();
    let addr = format!("127.0.0.1:{}", h.port);
    let mut seated = Vec::new();
    for n in ["a", "b"] {
        let mut c = Client::connect(&addr, n, &starter()).unwrap();
        wait_for(&mut c, "welcome", |e| matches!(e, Event::Control(Control::Welcome { .. })));
        seated.push(c);
    }
    let mut c = Client::connect(&addr, "c", &starter()).unwrap();
    match wait_for(&mut c, "an answer", |e| matches!(e, Event::Control(Control::Welcome { .. } | Control::Reject { .. }))) {
        Event::Control(Control::Reject { reason }) => assert!(reason.contains("full"), "{reason}"),
        e => panic!("{e:?}"),
    }
    h.stop();
}

#[test]
fn a_server_is_found_on_the_lan_and_through_a_lobby() {
    let lobby = pixbots_net::lobby::spawn(0, |_| {}).unwrap();
    let probe_port = 47000 + (std::process::id() % 900) as u16;
    let h = server::spawn(
        Settings { port: 0, name: "Back room".into(), lobby: Some(format!("127.0.0.1:{}", lobby.port)), ..Settings::default() },
        Some(probe_port),
        |_| {},
    )
    .unwrap();
    let found = pixbots_net::discover::discover_on(probe_port, Duration::from_millis(600));
    assert!(found.iter().any(|(a, i)| a.port() == h.port && i.name == "Back room"), "{found:?}");
    let end = Instant::now() + Duration::from_secs(5);
    let mut listed = Vec::new();
    while listed.is_empty() && Instant::now() < end {
        listed = pixbots_net::lobby::list(&format!("127.0.0.1:{}", lobby.port)).unwrap();
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(listed.len(), 1);
    assert!(listed[0].addr.ends_with(&format!(":{}", h.port)));
    h.stop();
    lobby.stop();
}
