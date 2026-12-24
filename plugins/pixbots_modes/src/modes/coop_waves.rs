//! Co-op Waves: 1–8 players fight escalating AI waves with sublinear enemy scaling
//! `1 + 0.4 * (N - 1)`, a shared team respawn pool, and short between-wave breathers.

use pixbots_dmath::Det as _;
use crate::runner::ring_spawns;
use crate::{
    starter_build, BotSeat, BotSkill, MatchOutcome, ModeAction, ModeContext, ModeEvent,
    ModeHudState, ModeId, ModeMeta, ModeObjective, ModePlugin, SpawnBotSpec, WorldSetup,
};
use pixbots_sim::TICK_HZ;

#[derive(Default)]
pub struct CoopWavesPlugin {
    rules: pixbots_build::moderules::Rules,
    pub wave: u32,
    pub max_waves: u32,
    pub team_lives: i32,
    pub breather_ticks: u32,
    pub respawn_timers: Vec<(usize, u32)>,
    pub score: i32,
    pub outcome: Option<MatchOutcome>,
    enemies_spawned_for_wave: u32,
}

impl CoopWavesPlugin {
    fn ensure_defaults(&mut self, seat_count: usize) {
        if self.max_waves == 0 {
            self.max_waves = self.rules.get("waves") as u32;
        }
        if self.team_lives == 0 && self.wave == 0 {
            self.team_lives = (seat_count as i32 * self.rules.get("lives_per_player") as i32).max(1);
        }
    }

    fn spawn_wave(&mut self, ctx: &ModeContext) -> Vec<ModeAction> {
        self.wave += 1;
        let n = ctx.seats.len().max(1) as f32;
        // Sublinear threat scaling: 1 + 0.4 * (N - 1)
        let scale = 1.0 + 0.4 * (n - 1.0);
        let count = ((self.rules.get("base_enemies") as f32 + self.wave as f32 * (self.rules.get("enemies_per_wave_tenths") as f32 / 10.0)) * scale).round() as u32;
        self.enemies_spawned_for_wave = count;
        let mut actions = vec![ModeAction::Announce(format!(
            "WAVE {} — {} ENEMIES INCOMING",
            self.wave, count
        ))];
        let r = ctx.extents[0].min(ctx.extents[1]) * 0.78;
        let build = starter_build();
        for k in 0..count {
            let a = (k as f32 / count as f32) * std::f32::consts::TAU + self.wave as f32 * 0.37;
            let pos = [r * a.dsin(), 0.0, r * a.dcos()];
            let yaw = (-pos[0]).datan2(pos[2]);
            let skill = if self.wave >= 6 {
                BotSkill::Hard
            } else if self.wave >= 3 {
                BotSkill::Normal
            } else {
                BotSkill::Novice
            };
            actions.push(ModeAction::SpawnBot(SpawnBotSpec {
                team: 1,
                pos,
                yaw,
                build: build.clone(),
                skill,
                kind_id: 1,
                scale: 1.0,
            }));
        }
        if self.wave >= self.rules.get("tank_from_wave") as u32 {
            actions.push(ModeAction::SpawnVehicle {
                kind: pixbots_sim::vehicle::VehicleKind::Tank,
                team: 1,
                at: [0.0, -r * 0.85],
                yaw: std::f32::consts::PI,
            });
        }
        actions
    }
}

impl ModePlugin for CoopWavesPlugin {
    fn apply_rules(&mut self, rules: &pixbots_build::moderules::Rules) {
        self.rules = rules.clone();
    }

    fn meta(&self) -> ModeMeta {
        ModeMeta {
            id: ModeId::CoopWaves,
            name: "Co-op Waves".into(),
            summary: "1–8 players vs escalating AI waves with sublinear scaling and shared team lives.".into(),
            min_players: 1,
            max_players: 8,
            recommended_players: (2, 4),
            supports_coop: true,
            supports_pvp: false,
            supports_cpu_bots: true,
            is_async: false,
        }
    }

    fn world_setup(&self) -> WorldSetup {
        WorldSetup {
            vehicles_enabled: true,
            powerups_enabled: true,
            cover_enabled: true,
            ..Default::default()
        }
    }

    fn seat_spawns(&self, seats: &[BotSeat], extents: [f32; 2]) -> Vec<([f32; 3], f32, u8)> {
        ring_spawns(seats, extents, 0.25)
            .into_iter()
            .map(|(p, y, _)| (p, y, 0))
            .collect()
    }

    fn on_start(&mut self, ctx: &ModeContext) -> Vec<ModeAction> {
        self.ensure_defaults(ctx.seats.len());
        self.spawn_wave(ctx)
    }

    fn on_tick(&mut self, ctx: &ModeContext) -> Vec<ModeAction> {
        if self.outcome.is_some() {
            return Vec::new();
        }
        let mut actions = Vec::new();

        // Process pending team-pool respawns.
        let mut i = 0;
        while i < self.respawn_timers.len() {
            if self.respawn_timers[i].1 == 0 {
                let (slot, _) = self.respawn_timers.remove(i);
                let angle = slot as f32 * 1.1;
                actions.push(ModeAction::RespawnSeat {
                    slot,
                    pos: [22.0 * angle.dsin(), 0.0, 22.0 * angle.dcos()],
                    yaw: 0.0,
                });
            } else {
                self.respawn_timers[i].1 -= 1;
                i += 1;
            }
        }

        // Check team wipe.
        if ctx.living_on_team(0) == 0 && self.respawn_timers.is_empty() && self.team_lives <= 0 {
            let outcome = MatchOutcome {
                winner_team: Some(1),
                reason: format!("Squad wiped on wave {}", self.wave),
                team_scores: vec![(0, self.score)],
            };
            self.outcome = Some(outcome.clone());
            actions.push(ModeAction::EndMatch(outcome));
            return actions;
        }

        // Check wave clear.
        let enemies_left = ctx.living_on_team(1);
        if enemies_left == 0 {
            if self.wave >= self.max_waves {
                let outcome = MatchOutcome {
                    winner_team: Some(0),
                    reason: format!("Cleared all {} co-op waves!", self.max_waves),
                    team_scores: vec![(0, self.score)],
                };
                self.outcome = Some(outcome.clone());
                actions.push(ModeAction::EndMatch(outcome));
                return actions;
            }
            if self.breather_ticks == 0 {
                self.breather_ticks = TICK_HZ * 3;
                actions.push(ModeAction::Announce(format!(
                    "WAVE {} CLEARED — NEXT WAVE IN 3s",
                    self.wave
                )));
            } else {
                self.breather_ticks -= 1;
                if self.breather_ticks == 0 {
                    actions.extend(self.spawn_wave(ctx));
                }
            }
        }

        actions
    }

    fn on_event(&mut self, event: ModeEvent, _ctx: &ModeContext) -> Vec<ModeAction> {
        match event {
            ModeEvent::BotKilled {
                victim,
                victim_team,
                is_seat,
            } => {
                if victim_team == 1 {
                    self.score += 100;
                } else if is_seat && self.team_lives > 0 {
                    self.team_lives -= 1;
                    self.respawn_timers.push((victim, self.rules.get("respawn_seconds") as u32 * TICK_HZ));
                    return vec![ModeAction::Announce(format!(
                        "ALLY DOWN — RESPAWNING ({} LIVES LEFT)",
                        self.team_lives
                    ))];
                }
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    fn objectives(&self, ctx: &ModeContext) -> Vec<ModeObjective> {
        ctx.mechs
            .iter()
            .filter(|m| !m.dead && m.team == 1)
            .take(3)
            .map(|m| ModeObjective {
                label: "WAVE ENEMY".into(),
                pos: m.pos,
                radius: 25.0,
                team: Some(1),
                progress: 1.0,
            })
            .collect()
    }

    fn hud(&self, ctx: &ModeContext) -> ModeHudState {
        ModeHudState {
            title: "CO-OP WAVES".into(),
            phase: if self.breather_ticks > 0 {
                "BREATHER".into()
            } else {
                "FIGHTING".into()
            },
            wave_or_round: self.wave,
            timer_secs: None,
            team_scores: vec![(0, self.score)],
            objectives: self.objectives(ctx),
            banner: Some(format!(
                "WAVE {}/{}   LIVES: {}   ENEMIES: {}",
                self.wave,
                self.max_waves,
                self.team_lives,
                ctx.living_on_team(1)
            )),
        }
    }

    fn respawn_in(&self, slot: usize) -> Option<u32> {
        self.respawn_timers.iter().find(|t| t.0 == slot).map(|t| t.1)
    }

    fn outcome(&self) -> Option<MatchOutcome> {
        self.outcome.clone()
    }
}
