//! X-Hero Siege / Co-op Base Defense: 1–4 players defend a central Core (`core_hp`)
//! from multi-lane waves, spend Scrap on static defense turrets (`PlayerSpend { option: 0 }`),
//! and fight periodic lane bosses.

use pixbots_dmath::Det as _;
use crate::runner::ring_spawns;
use crate::{
    starter_build, BotSeat, BotSkill, MatchOutcome, ModeAction, ModeContext, ModeEvent,
    ModeHudState, ModeId, ModeMeta, ModeObjective, ModePlugin, SpawnBotSpec, WorldSetup,
};
use pixbots_sim::TICK_HZ;

#[derive(Default)]
pub struct XHeroSiegePlugin {
    rules: pixbots_build::moderules::Rules,
    pub wave: u32,
    pub max_waves: u32,
    pub core_hp: f32,
    pub max_core_hp: f32,
    pub scrap: u32,
    pub turrets_built: u32,
    pub score: i32,
    pub respawn_timers: Vec<(usize, u32)>,
    pub outcome: Option<MatchOutcome>,
    next_wave_tick: u32,
}

impl XHeroSiegePlugin {
    fn ensure_init(&mut self) {
        if self.max_waves == 0 {
            self.max_waves = self.rules.get("waves") as u32;
            self.max_core_hp = self.rules.get("core_hp") as f32;
            self.core_hp = self.max_core_hp;
            self.scrap = self.rules.get("start_scrap") as u32;
        }
    }

    fn spawn_lane_wave(&mut self, ctx: &ModeContext) -> Vec<ModeAction> {
        self.wave += 1;
        let lanes = [
            [0.0, 0.0, -ctx.extents[1] * 0.85],
            [ctx.extents[0] * 0.85, 0.0, 0.0],
            [0.0, 0.0, ctx.extents[1] * 0.85],
            [-ctx.extents[0] * 0.85, 0.0, 0.0],
        ];
        let build = starter_build();
        let per_lane = 1 + (self.wave / 2).min(3);
        let mut actions = vec![ModeAction::Announce(format!(
            "SIEGE WAVE {} — DEFEND THE CORE!",
            self.wave
        ))];
        for (li, lane) in lanes.iter().enumerate() {
            for k in 0..per_lane {
                let offset = (k as f32 - 0.5) * 18.0;
                let pos = if li % 2 == 0 {
                    [lane[0] + offset, 0.0, lane[2]]
                } else {
                    [lane[0], 0.0, lane[2] + offset]
                };
                let yaw = (-pos[0]).datan2(pos[2]);
                actions.push(ModeAction::SpawnBot(SpawnBotSpec {
                    team: 1,
                    pos,
                    yaw,
                    build: build.clone(),
                    skill: if self.wave >= 4 {
                        BotSkill::Hard
                    } else {
                        BotSkill::Normal
                    },
                    kind_id: 1,
                    scale: 1.0,
                }));
            }
        }
        if self.wave % 3 == 0 {
            actions.push(ModeAction::SpawnVehicle {
                kind: pixbots_sim::vehicle::VehicleKind::Tank,
                team: 1,
                at: [0.0, -ctx.extents[1] * 0.80],
                yaw: std::f32::consts::PI,
            });
        }
        self.next_wave_tick = ctx.tick + TICK_HZ * self.rules.get("wave_seconds") as u32;
        actions
    }
}

impl ModePlugin for XHeroSiegePlugin {
    fn apply_rules(&mut self, rules: &pixbots_build::moderules::Rules) {
        self.rules = rules.clone();
    }

    fn meta(&self) -> ModeMeta {
        ModeMeta {
            id: ModeId::XHeroSiege,
            name: "X-Hero Siege".into(),
            summary: "1–4 players defend the central Core from 4-lane waves and build defense turrets with Scrap.".into(),
            min_players: 1,
            max_players: 4,
            recommended_players: (2, 4),
            supports_coop: true,
            supports_pvp: false,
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
        ring_spawns(seats, extents, 0.20)
            .into_iter()
            .map(|(p, y, _)| (p, y, 0))
            .collect()
    }

    fn on_start(&mut self, ctx: &ModeContext) -> Vec<ModeAction> {
        self.ensure_init();
        let mut actions = self.spawn_lane_wave(ctx);
        // Place one starter automated defense turret near the Core.
        actions.push(ModeAction::SpawnBot(SpawnBotSpec {
            team: 0,
            pos: [24.0, 0.0, 0.0],
            yaw: 0.0,
            build: starter_build(),
            skill: BotSkill::Normal,
            kind_id: 2,
            scale: 0.25,
        }));
        self.turrets_built = 1;
        actions
    }

    fn on_tick(&mut self, ctx: &ModeContext) -> Vec<ModeAction> {
        if self.outcome.is_some() {
            return Vec::new();
        }
        let mut actions = Vec::new();

        // Respawn fallen defenders after 3 seconds.
        let mut i = 0;
        while i < self.respawn_timers.len() {
            if self.respawn_timers[i].1 == 0 {
                let (slot, _) = self.respawn_timers.remove(i);
                let a = slot as f32 * 1.4;
                actions.push(ModeAction::RespawnSeat {
                    slot,
                    pos: [18.0 * a.dsin(), 0.0, 18.0 * a.dcos()],
                    yaw: 0.0,
                });
            } else {
                self.respawn_timers[i].1 -= 1;
                i += 1;
            }
        }

        // Any enemy within 28m of the central Core damages it each tick.
        let attackers_near_core = ctx
            .mechs
            .iter()
            .filter(|m| !m.dead && m.team == 1 && m.pos[0].dhypot(m.pos[2]) < 28.0)
            .count();
        if attackers_near_core > 0 {
            self.core_hp = (self.core_hp - attackers_near_core as f32 * 0.45).max(0.0);
        }

        if self.core_hp <= 0.0 {
            let outcome = MatchOutcome {
                winner_team: Some(1),
                reason: format!("The Core fell on siege wave {}", self.wave),
                team_scores: vec![(0, self.score)],
            };
            self.outcome = Some(outcome.clone());
            actions.push(ModeAction::EndMatch(outcome));
            return actions;
        }

        let enemies_left = ctx.living_on_team(1);
        if enemies_left == 0 && self.wave >= self.max_waves {
            let outcome = MatchOutcome {
                winner_team: Some(0),
                reason: "Base defended through all siege waves!".into(),
                team_scores: vec![(0, self.score)],
            };
            self.outcome = Some(outcome.clone());
            actions.push(ModeAction::EndMatch(outcome));
            return actions;
        }

        if ctx.tick >= self.next_wave_tick && self.wave < self.max_waves {
            actions.extend(self.spawn_lane_wave(ctx));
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
                if victim_team == 1 {
                    self.scrap += 25;
                    self.score += 100;
                } else if is_seat {
                    self.respawn_timers.push((victim, self.rules.get("respawn_seconds") as u32 * TICK_HZ));
                }
                Vec::new()
            }
            ModeEvent::PlayerSpend { option: 0, .. } if self.scrap >= self.rules.get("turret_cost") as u32 => {
                self.scrap -= self.rules.get("turret_cost") as u32;
                self.turrets_built += 1;
                let a = self.turrets_built as f32 * 1.57;
                vec![
                    ModeAction::SpawnBot(SpawnBotSpec {
                        team: 0,
                        pos: [28.0 * a.dsin(), 0.0, 28.0 * a.dcos()],
                        yaw: a,
                        build: starter_build(),
                        skill: BotSkill::Hard,
                        kind_id: 2,
                        scale: 0.25,
                    }),
                    ModeAction::Announce(format!(
                        "DEFENSE TURRET #{} DEPLOYED ({} SCRAP LEFT)",
                        self.turrets_built, self.scrap
                    )),
                ]
            }
            ModeEvent::PlayerSpend { option: 1, .. } if self.scrap >= self.rules.get("repair_cost") as u32 => {
                self.scrap -= self.rules.get("repair_cost") as u32;
                self.core_hp = (self.core_hp + 200.0).min(self.max_core_hp);
                vec![ModeAction::Announce(format!(
                    "CORE REPAIRED ({:.0}/{:.0})",
                    self.core_hp, self.max_core_hp
                ))]
            }
            _ => {
                let _ = ctx;
                Vec::new()
            }
        }
    }

    fn objectives(&self, _ctx: &ModeContext) -> Vec<ModeObjective> {
        vec![ModeObjective {
            label: "CENTRAL CORE".into(),
            pos: [0.0, 0.0, 0.0],
            radius: 32.0,
            team: Some(0),
            progress: (self.core_hp / self.max_core_hp.max(1.0)).clamp(0.0, 1.0),
        }]
    }

    fn hud(&self, _ctx: &ModeContext) -> ModeHudState {
        ModeHudState {
            title: "X-HERO SIEGE".into(),
            phase: format!("WAVE {}/{}", self.wave, self.max_waves),
            wave_or_round: self.wave,
            timer_secs: None,
            team_scores: vec![(0, self.score)],
            objectives: vec![ModeObjective {
                label: "CENTRAL CORE".into(),
                pos: [0.0, 0.0, 0.0],
                radius: 32.0,
                team: Some(0),
                progress: (self.core_hp / self.max_core_hp.max(1.0)).clamp(0.0, 1.0),
            }],
            banner: Some(format!(
                "CORE: {:.0}/{:.0}   SCRAP: {}   TURRETS: {}",
                self.core_hp, self.max_core_hp, self.scrap, self.turrets_built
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
