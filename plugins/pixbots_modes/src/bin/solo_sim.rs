//! Solo CPU-bot simulator for all 10 Pixbots-3D mode plugins.
//!
//! Usage:
//!   cargo run --manifest-path plugins/pixbots_modes/Cargo.toml -- --list
//!   cargo run --manifest-path plugins/pixbots_modes/Cargo.toml -- --mode arena_brawl --seconds 20
//!   cargo run --manifest-path plugins/pixbots_modes/Cargo.toml -- --all --seconds 10

use pixbots_modes::cpu_bots::solo_seats_for;
use pixbots_modes::runner::ModeRunner;
use pixbots_modes::{all_metadata, build_plugin, BotSkill, ModeId};
use pixbots_sim::TICK_HZ;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--list") {
        println!("Available mode plugins:");
        for m in all_metadata() {
            println!(
                "  {:<20} {:<20} ({}–{} players, cpu_bots={}) — {}",
                m.id.slug(),
                m.name,
                m.min_players,
                m.max_players,
                m.supports_cpu_bots,
                m.summary
            );
        }
        return;
    }

    let seconds: u32 = args
        .windows(2)
        .find(|w| w[0] == "--seconds")
        .and_then(|w| w[1].parse().ok())
        .unwrap_or(10);
    let seed: u64 = args
        .windows(2)
        .find(|w| w[0] == "--seed")
        .and_then(|w| w[1].parse().ok())
        .unwrap_or(20261130);

    let run_all = args.iter().any(|a| a == "--all");
    let modes: Vec<ModeId> = if run_all {
        ModeId::ALL.to_vec()
    } else if let Some(slug) = args.windows(2).find(|w| w[0] == "--mode").map(|w| w[1].as_str()) {
        match ModeId::from_slug(slug) {
            Some(id) => vec![id],
            None => {
                eprintln!("Unknown mode '{slug}'. Run with --list to see available modes.");
                std::process::exit(2);
            }
        }
    } else {
        ModeId::ALL.to_vec()
    };

    for id in modes {
        let plugin = build_plugin(id);
        let seats = solo_seats_for(plugin.as_ref(), None, BotSkill::Normal);
        let seat_desc: Vec<String> = seats
            .iter()
            .map(|s| format!("{} (T{})", s.kind.display_name(), s.team))
            .collect();
        let mut runner = ModeRunner::new(plugin, seats, seed);
        for _ in 0..(seconds * TICK_HZ) {
            runner.step_solo_autopilot();
            if runner.outcome.is_some() {
                break;
            }
        }
        let hud = runner.hud();
        println!(
            "[{}] seats=[{}] -> phase='{}', scores={:?}, hash={:#018x}, outcome={:?}",
            id.slug(),
            seat_desc.join(", "),
            hud.phase,
            hud.team_scores,
            runner.world.state_hash(),
            runner.outcome.as_ref().map(|o| &o.reason),
        );
    }
}
