//! Micro-MOBA / Attrition Lane Push: 2v2 or 3v3 with automated AI grunt squads,
//! periodic vehicle pushes, respawns, and destructible team Cores at each end.

use pixbots_dmath::Det as _;
use crate::runner::two_team_spawns;
use crate::{
    starter_build, BotSeat, BotSkill, MatchOutcome, ModeAction, ModeContext, ModeEvent,
    ModeHudState, ModeId, ModeMeta, ModeObjective, ModePlugin, SpawnBotSpec, WorldSetup,
};
use pixbots_sim::TICK_HZ;

#[derive(Default)]
pub struct MicroMobaPlugin {
    rules: pixbots_build::moderules::Rules,
    pub wave: u32,
    pub core_hp: [f32; 2],
    pub team_scores: [i32; 2],
    pub respawn_timers: Vec<(usize, u32)>,
    pub outcome: Option<MatchOutcome>,
    next_creep_tick: u32,
}

impl MicroMobaPlugin {
    fn ensure_init(&mut self) {
        if self.core_hp == [0.0, 0.0] && self.wave == 0 {
            self.core_hp = [self.rules.get("core_hp") as f32; 2];
        }
    }

    fn spawn_creep_wave(&mut self, ctx: &ModeContext) -> Vec<ModeAction> {
        self.wave += 1;
        let build = starter_build();
        let z0 = -ctx.extents[1] * 0.72;
        let z1 = ctx.extents[1] * 0.72;
        let mut actions = Vec::new();
        for k in 0..2 {
            let x = (k as f32 - 0.5) * 18.0;
            actions.push(ModeAction::SpawnBot(SpawnBotSpec {
                team: 0,
                pos: [x, 0.0, z0],
                yaw: std::f32::consts::PI,
                build: build.clone(),
                skill: BotSkill::Novice,
                kind_id: 1,
                scale: 0.9,
            }));
            actions.push(ModeAction::SpawnBot(SpawnBotSpec {
                team: 1,
                pos: [x, 0.0, z1],
                yaw: 0.0,
                build: build.clone(),
                skill: BotSkill::Novice,
                kind_id: 1,
                scale: 0.9,
            }));
        }
        if self.wave % 3 == 0 {
            actions.push(ModeAction::SpawnVehicle {
                kind: pixbots_sim::vehicle::VehicleKind::Tank,
                team: 0,
                at: [0.0, z0],
                yaw: std::f32::consts::PI,
            });
            actions.push(ModeAction::SpawnVehicle {
                kind: pixbots_sim::vehicle::VehicleKind::Tank,
                team: 1,
                at: [0.0, z1],
                yaw: 0.0,
            });
        }
        self.next_creep_tick = ctx.tick + TICK_HZ * self.rules.get("creep_seconds") as u32;
        actions
    }
}

impl ModePlugin for MicroMobaPlugin {
    fn apply_rules(&mut self, rules: &pixbots_build::moderules::Rules) {
        self.rules = rules.clone();
    }

    fn meta(&self) -> ModeMeta {
        ModeMeta {
            id: ModeId::MicroMoba,
            name: "Micro-MOBA".into(),
            summary: "2v2 or 3v3 lane push with AI grunt waves, tank pushes, respawns, and destructible Cores.".into(),
            min_players: 2,
            max_players: 6,
            recommended_players: (4, 6),
            supports_coop: false,
            supports_pvp: true,
            supports_cpu_bots: true,
            is_async: false,
        }
    }

    fn world_setup(&self) -> WorldSetup {
        WorldSetup {
            double_table: true,
            vehicles_enabled: true,
            powerups_enabled: true,
            cover_enabled: true,
            ..Default::default()
        }
    }

    fn seat_spawns(&self, seats: &[BotSeat], extents: [f32; 2]) -> Vec<([f32; 3], f32, u8)> {
        two_team_spawns(seats, extents)
    }

    fn on_start(&mut self, ctx: &ModeContext) -> Vec<ModeAction> {
        self.ensure_init();
        let mut actions = vec![ModeAction::Announce(
            "MICRO-MOBA: ESCORT GRUNTS AND DESTROY THE ENEMY CORE!".into(),
        )];
        actions.extend(self.spawn_creep_wave(ctx));
        actions
    }

    fn on_tick(&mut self, ctx: &ModeContext) -> Vec<ModeAction> {
        if self.outcome.is_some() {
            return Vec::new();
        }
        let mut actions = Vec::new();

        let mut i = 0;
        while i < self.respawn_timers.len() {
            if self.respawn_timers[i].1 == 0 {
                let (slot, _) = self.respawn_timers.remove(i);
                let team = ctx.seats.get(slot).map_or(0, |s| s.team);
                let z = if team == 0 {
                    -ctx.extents[1] * 0.72
                } else {
                    ctx.extents[1] * 0.72
                };
                actions.push(ModeAction::RespawnSeat {
                    slot,
                    pos: [0.0, 0.0, z],
                    yaw: if team == 0 { std::f32::consts::PI } else { 0.0 },
                });
            } else {
                self.respawn_timers[i].1 -= 1;
                i += 1;
            }
        }

        // Core positions at each end of the arena.
        let z0 = -ctx.extents[1] * 0.82;
        let z1 = ctx.extents[1] * 0.82;
        for m in ctx.mechs.iter().filter(|m| !m.dead) {
            if m.team == 1 && m.pos[0].dhypot(m.pos[2] - z0) < 35.0 {
                self.core_hp[0] = (self.core_hp[0] - 0.6).max(0.0);
                self.team_scores[1] += 1;
            } else if m.team == 0 && m.pos[0].dhypot(m.pos[2] - z1) < 35.0 {
                self.core_hp[1] = (self.core_hp[1] - 0.6).max(0.0);
                self.team_scores[0] += 1;
            }
        }

        if self.core_hp[0] <= 0.0 || self.core_hp[1] <= 0.0 {
            let winner = if self.core_hp[0] <= 0.0 {
                Some(1)
            } else {
                Some(0)
            };
            let outcome = MatchOutcome {
                winner_team: winner,
                reason: "Enemy Core destroyed!".into(),
                team_scores: vec![(0, self.team_scores[0]), (1, self.team_scores[1])],
            };
            self.outcome = Some(outcome.clone());
            actions.push(ModeAction::EndMatch(outcome));
            return actions;
        }

        if ctx.tick >= self.next_creep_tick {
            actions.extend(self.spawn_creep_wave(ctx));
        }
        actions
    }

    fn on_event(&mut self, event: ModeEvent, _ctx: &ModeContext) -> Vec<ModeAction> {
        if let ModeEvent::BotKilled {
            victim,
            victim_team,
            is_seat,
        } = event
        {
            if victim_team < 2 {
                let killer_team = 1 - victim_team as usize;
                self.team_scores[killer_team] += if is_seat { 100 } else { 15 };
                if is_seat {
                    self.respawn_timers.push((victim, self.rules.get("respawn_seconds") as u32 * TICK_HZ));
                }
            }
        }
        Vec::new()
    }

    fn objectives(&self, ctx: &ModeContext) -> Vec<ModeObjective> {
        vec![
            ModeObjective {
                label: "TEAM 1 CORE".into(),
                pos: [0.0, 0.0, -ctx.extents[1] * 0.82],
                radius: 35.0,
                team: Some(0),
                progress: (self.core_hp[0] / 800.0).clamp(0.0, 1.0),
            },
            ModeObjective {
                label: "TEAM 2 CORE".into(),
                pos: [0.0, 0.0, ctx.extents[1] * 0.82],
                radius: 35.0,
                team: Some(1),
                progress: (self.core_hp[1] / 800.0).clamp(0.0, 1.0),
            },
        ]
    }

    fn hud(&self, ctx: &ModeContext) -> ModeHudState {
        ModeHudState {
            title: "MICRO-MOBA".into(),
            phase: format!("CREEP WAVE {}", self.wave),
            wave_or_round: self.wave,
            timer_secs: None,
            team_scores: vec![(0, self.team_scores[0]), (1, self.team_scores[1])],
            objectives: self.objectives(ctx),
            banner: Some(format!(
                "CORES: {:.0} vs {:.0}   POINTS: {} vs {}",
                self.core_hp[0], self.core_hp[1], self.team_scores[0], self.team_scores[1]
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
