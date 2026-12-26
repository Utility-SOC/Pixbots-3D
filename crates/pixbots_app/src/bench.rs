//! The sim's speed and determinism bench (`--sim-bench`).

use crate::*;

pub(crate) fn sim_bench(players: usize, ticks: u32, wave: bool, game: bool) {
    let players = if wave || game { 1 } else { players };
    let mut world = World::new(7, players);
    if game {
        // the game's own configuration: every system it runs with, the real roster of enemies, wave 10 (P1.2)
        world.enable_game_systems(pixbots_sim::GameSystems::default());
        let roster = enemies::Roster::load(0, true, 10, true);
        world.set_templates(roster.templates.clone());
        world.set_wave_curve(true);
        world.set_start_wave(10);
    } else if wave {
        world.set_zones_enabled(true);
        world.set_lives_enabled(true);
        world.set_status_enabled(true);
        world.set_vents_enabled(true);
        world.set_ground_enabled(true);
        world.set_extraction_enabled(true);
        world.set_start_wave(10);
    }
    let mut cmds: Vec<PlayerCommand> = Vec::with_capacity(players);
    let mut tick_ms: Vec<f32> = Vec::with_capacity(ticks as usize);
    let start = Instant::now();
    for t in 0..ticks {
        cmds.clear();
        for p in 0..players {
            let confirm = if (wave || game) && t % 600 == 0 { pixbots_sim::command::BTN_CONFIRM } else { 0 };
            cmds.push(PlayerCommand {
                player: p as u8,
                seq: t + 1,
                buttons: confirm,
                throttle: 90,
                leg_turn: (((t / 30 + p as u32) % 3) as i8 - 1) * 60,
                strafe: 20,
                ..Default::default()
            });
        }
        let t0 = Instant::now();
        world.tick(&cmds);
        tick_ms.push(t0.elapsed().as_secs_f32() * 1000.0);
    }
    let total = start.elapsed().as_secs_f32();
    tick_ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mean = tick_ms.iter().sum::<f32>() / tick_ms.len().max(1) as f32;
    let p99 = tick_ms[((tick_ms.len().max(1) - 1) as f32 * 0.99) as usize];
    println!(
        "ROOM_SUMMARY {{\"mode\":\"{}\",\"players\":{},\"ticks\":{},\"wall_s\":{:.3},\"tick_mean_ms\":{:.5},\"tick_p99_ms\":{:.5},\"tick_max_ms\":{:.5},\"state_hash\":\"{:016x}\"}}",
        if game { "sim_bench_game" } else if wave { "sim_bench_wave" } else { "sim_bench" }, players, ticks, total, mean, p99, tick_ms.last().copied().unwrap_or(0.0), world.state_hash()
    );
}
