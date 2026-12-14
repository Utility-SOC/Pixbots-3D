//! PvP Lane Defense / Tug-of-War (Legion TD / Line Tower Wars style):
//! 1v1 or 2v2 teams defend their side against AI waves while spending Scrap (`PlayerSpend`)
//! to send mercenary squads or tanks onto the opponent's side.

use crate::runner::two_team_spawns;
use crate::{
    starter_build, BotSeat, BotSkill, MatchOutcome, ModeAction, ModeContext, ModeEvent,
    ModeHudState, ModeId, ModeMeta, ModeObjective, ModePlugin, SpawnBotSpec, WorldSetup,
};
use pixbots_sim::TICK_HZ;

#[derive(Default)]
pub struct PvpLaneDefensePlugin {
    rules: pixbots_build::moderules::Rules,
    pub wave: u32,
    pub team_scrap: [u32; 2],
    pub team_lives: [i32; 2],
    pub team_scores: [i32; 2],
    pub respawn_timers: Vec<(usize, u32)>,
    pub outcome: Option<MatchOutcome>,
    next_wave_tick: u32,
}

impl PvpLaneDefensePlugin {
    fn ensure_init(&mut self) {
        if self.wave == 0 && self.team_lives == [0, 0] {
            self.team_lives = [self.rules.get("lives") as i32; 2];
            self.team_scrap = [self.rules.get("start_scrap") as u32; 2];
        }
    }

    fn spawn_both_lanes(&mut self, ctx: &ModeContext) -> Vec<ModeAction> {
        self.wave += 1;
        let build = starter_build();
        let mut actions = vec![ModeAction::Announce(format!(
            "LANE WAVE {} — DEFEND YOUR SIDE OR SEND MERCENARIES!",
            self.wave
        ))];
        let count = 1 + (self.wave / 2).min(3);
        for k in 0..count {
            let x = (k as f32 - 0.5) * 20.0;
            // Team 2 attacks Team 0 (spawned on -z side); Team 3 attacks Team 1 (spawned on +z side).
            actions.push(ModeAction::SpawnBot(SpawnBotSpec {
                team: 2,
                pos: [x, 0.0, -ctx.extents[1] * 0.85],
                yaw: std::f32::consts::PI,
                build: build.clone(),
                skill: BotSkill::Normal,
                kind_id: 1,
                scale: 1.0,
            }));
            actions.push(ModeAction::SpawnBot(SpawnBotSpec {
                team: 3,
                pos: [x, 0.0, ctx.extents[1] * 0.85],
                yaw: 0.0,
                build: build.clone(),
                skill: BotSkill::Normal,
                kind_id: 1,
                scale: 1.0,
            }));
        }
        self.next_wave_tick = ctx.tick + TICK_HZ * self.rules.get("wave_seconds") as u32;
        actions
    }
}

impl ModePlugin for PvpLaneDefensePlugin {
    fn apply_rules(&mut self, rules: &pixbots_build::moderules::Rules) {
        self.rules = rules.clone();
    }

    fn meta(&self) -> ModeMeta {
        ModeMeta {
            id: ModeId::PvpLaneDefense,
            name: "PvP Lane Defense".into(),
            summary: "1v1 or 2v2 tug-of-war: survive AI waves while spending Scrap to send squads at the enemy.".into(),
            min_players: 2,
            max_players: 4,
            recommended_players: (2, 4),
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
            ..Default::default()
        }
    }

    fn seat_spawns(&self, seats: &[BotSeat], extents: [f32; 2]) -> Vec<([f32; 3], f32, u8)> {
        two_team_spawns(seats, extents)
    }

    fn on_start(&mut self, ctx: &ModeContext) -> Vec<ModeAction> {
        self.ensure_init();
        self.spawn_both_lanes(ctx)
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
                    -ctx.extents[1] * 0.5
                } else {
                    ctx.extents[1] * 0.5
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

        // Automatic CPU/income mercenary send when scrap reaches 120.
        for team in 0..2usize {
            if self.team_scrap[team] >= 120 {
                self.team_scrap[team] -= 120;
                let enemy_wave_team = if team == 0 { 3 } else { 2 };
                let z = if team == 0 {
                    ctx.extents[1] * 0.80
                } else {
                    -ctx.extents[1] * 0.80
                };
                actions.push(ModeAction::SpawnBot(SpawnBotSpec {
                    team: enemy_wave_team,
                    pos: [0.0, 0.0, z],
                    yaw: 0.0,
                    build: starter_build(),
                    skill: BotSkill::Hard,
                    kind_id: 2,
                    scale: 1.0,
                }));
            }
        }

        if self.team_lives[0] <= 0 || self.team_lives[1] <= 0 {
            let winner = if self.team_lives[0] <= 0 {
                Some(1)
            } else {
                Some(0)
            };
            let outcome = MatchOutcome {
                winner_team: winner,
                reason: "Opponent ran out of lane lives".into(),
                team_scores: vec![(0, self.team_scores[0]), (1, self.team_scores[1])],
            };
            self.outcome = Some(outcome.clone());
            actions.push(ModeAction::EndMatch(outcome));
            return actions;
        }

        if ctx.tick >= self.next_wave_tick {
            actions.extend(self.spawn_both_lanes(ctx));
        }

        actions
    }

    fn on_event(&mut self, event: ModeEvent, ctx: &ModeContext) -> Vec<ModeAction> {
        match event {
            ModeEvent::BotKilled {
                victim,
                victim_team,
                is_seat,
            } => {
                if is_seat && (victim_team == 0 || victim_team == 1) {
                    let t = victim_team as usize;
                    self.team_lives[t] -= 1;
                    self.team_scores[1 - t] += 150;
                    if self.team_lives[t] > 0 {
                        self.respawn_timers.push((victim, self.rules.get("respawn_seconds") as u32 * TICK_HZ));
                    }
                } else if victim_team == 2 {
                    self.team_scrap[0] += 40;
                    self.team_scores[0] += 50;
                } else if victim_team == 3 {
                    self.team_scrap[1] += 40;
                    self.team_scores[1] += 50;
                }
                Vec::new()
            }
            ModeEvent::PlayerSpend { slot, option } => {
                let team = ctx.seats.get(slot).map_or(0, |s| s.team as usize).min(1);
                let cost = if option == 0 { 80 } else { 150 };
                if self.team_scrap[team] >= cost {
                    self.team_scrap[team] -= cost;
                    let target_wave_team = if team == 0 { 3 } else { 2 };
                    let z = if team == 0 {
                        ctx.extents[1] * 0.80
                    } else {
                        -ctx.extents[1] * 0.80
                    };
                    return vec![ModeAction::SpawnBot(SpawnBotSpec {
                        team: target_wave_team,
                        pos: [0.0, 0.0, z],
                        yaw: 0.0,
                        build: starter_build(),
                        skill: if option == 0 {
                            BotSkill::Normal
                        } else {
                            BotSkill::Ace
                        },
                        kind_id: 2,
                        scale: 1.0,
                    })];
                }
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    fn objectives(&self, ctx: &ModeContext) -> Vec<ModeObjective> {
        vec![
            ModeObjective {
                label: "TEAM 1 LANE".into(),
                pos: [0.0, 0.0, -ctx.extents[1] * 0.45],
                radius: 40.0,
                team: Some(0),
                progress: (self.team_lives[0].max(0) as f32 / self.rules.get("lives").max(1) as f32).clamp(0.0, 1.0),
            },
            ModeObjective {
                label: "TEAM 2 LANE".into(),
                pos: [0.0, 0.0, ctx.extents[1] * 0.45],
                radius: 40.0,
                team: Some(1),
                progress: (self.team_lives[1].max(0) as f32 / self.rules.get("lives").max(1) as f32).clamp(0.0, 1.0),
            },
        ]
    }

    fn hud(&self, ctx: &ModeContext) -> ModeHudState {
        ModeHudState {
            title: "PVP LANE DEFENSE".into(),
            phase: format!("WAVE {}", self.wave),
            wave_or_round: self.wave,
            timer_secs: None,
            team_scores: vec![(0, self.team_scores[0]), (1, self.team_scores[1])],
            objectives: self.objectives(ctx),
            banner: Some(format!(
                "LIVES: {} vs {}   SCRAP: {} vs {}",
                self.team_lives[0], self.team_lives[1], self.team_scrap[0], self.team_scrap[1]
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
