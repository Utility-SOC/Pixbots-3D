//! Arch-Enemy Hunt (1vMany asymmetric): 1 giant/boosted Boss (human or CPU-piloted by default)
//! vs up to 7 hunters, with boss phases and escort vehicles.

use pixbots_dmath::Det as _;
use crate::runner::ring_spawns;
use crate::{
    starter_build, BotSeat, BotSkill, MatchOutcome, ModeAction, ModeContext, ModeEvent,
    ModeHudState, ModeId, ModeMeta, ModeObjective, ModePlugin, SpawnBotSpec, WorldSetup,
};
use pixbots_sim::TICK_HZ;

#[derive(Default)]
pub struct ArchEnemyHuntPlugin {
    rules: pixbots_build::moderules::Rules,
    pub boss_slot: usize,
    pub phase: u8,
    pub hunter_lives: i32,
    pub respawn_timers: Vec<(usize, u32)>,
    pub outcome: Option<MatchOutcome>,
}

impl ArchEnemyHuntPlugin {
    fn ensure_init(&mut self, seats: &[BotSeat]) {
        if self.phase == 0 {
            self.phase = 1;
            self.boss_slot = seats
                .iter()
                .find(|s| s.team == 1)
                .map_or(seats.len().saturating_sub(1), |s| s.slot);
            self.hunter_lives = (seats.len() as i32 * self.rules.get("lives_per_hunter") as i32).max(1);
        }
    }
}

impl ModePlugin for ArchEnemyHuntPlugin {
    fn apply_rules(&mut self, rules: &pixbots_build::moderules::Rules) {
        self.rules = rules.clone();
    }

    fn meta(&self) -> ModeMeta {
        ModeMeta {
            id: ModeId::ArchEnemyHunt,
            name: "Arch-Enemy Hunt".into(),
            summary: "1-vs-Many asymmetric hunt: up to 7 players hunt a multi-phase Boss (human or AI).".into(),
            min_players: 2,
            max_players: 8,
            recommended_players: (3, 6),
            supports_coop: true,
            supports_pvp: true,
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
        let mut out = ring_spawns(seats, extents, 0.65);
        for (i, s) in seats.iter().enumerate() {
            if s.team == 1 {
                out[i] = ([0.0, 0.0, 0.0], 0.0, 1);
            } else {
                out[i].2 = 0;
            }
        }
        out
    }

    fn on_start(&mut self, ctx: &ModeContext) -> Vec<ModeAction> {
        self.ensure_init(ctx.seats);
        vec![ModeAction::Announce(
            "ARCH-ENEMY HUNT — BRING DOWN THE BOSS!".into(),
        )]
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
                let a = slot as f32 * 1.3;
                let r = ctx.extents[0].min(ctx.extents[1]) * 0.65;
                let pos = [r * a.dsin(), 0.0, r * a.dcos()];
                actions.push(ModeAction::RespawnSeat {
                    slot,
                    pos,
                    yaw: (-pos[0]).datan2(pos[2]),
                });
            } else {
                self.respawn_timers[i].1 -= 1;
                i += 1;
            }
        }

        if let Some(boss) = ctx.mechs.get(self.boss_slot) {
            if boss.dead {
                let outcome = MatchOutcome {
                    winner_team: Some(0),
                    reason: "The Arch-Enemy was defeated!".into(),
                    team_scores: vec![(0, 1000), (1, 0)],
                };
                self.outcome = Some(outcome.clone());
                actions.push(ModeAction::EndMatch(outcome));
                return actions;
            }
            // Escalate boss phases at 66% and 33% integrity.
            if self.phase == 1 && boss.integrity < 0.66 {
                self.phase = 2;
                actions.push(ModeAction::Announce(
                    "BOSS PHASE 2 — ESCORT DRONES DEPLOYED!".into(),
                ));
                actions.push(ModeAction::SpawnBot(SpawnBotSpec {
                    team: 1,
                    pos: [boss.pos[0] + 25.0, 0.0, boss.pos[2]],
                    yaw: 0.0,
                    build: starter_build(),
                    skill: BotSkill::Normal,
                    kind_id: 2,
                    scale: 0.85,
                }));
            } else if self.phase == 2 && boss.integrity < 0.33 {
                self.phase = 3;
                actions.push(ModeAction::Announce(
                    "BOSS PHASE 3 — GUNSHIP SUPPORT INBOUND!".into(),
                ));
                actions.push(ModeAction::SpawnVehicle {
                    kind: pixbots_sim::vehicle::VehicleKind::Helicopter,
                    team: 1,
                    at: [boss.pos[0], boss.pos[2] - 40.0],
                    yaw: 0.0,
                });
            }
        }

        if ctx.living_on_team(0) == 0 && self.respawn_timers.is_empty() && self.hunter_lives <= 0 {
            let outcome = MatchOutcome {
                winner_team: Some(1),
                reason: "The Arch-Enemy wiped out the hunters".into(),
                team_scores: vec![(0, 0), (1, 1000)],
            };
            self.outcome = Some(outcome.clone());
            actions.push(ModeAction::EndMatch(outcome));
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
            if is_seat && victim_team == 0 && self.hunter_lives > 0 {
                self.hunter_lives -= 1;
                self.respawn_timers.push((victim, self.rules.get("respawn_seconds") as u32 * TICK_HZ));
            }
        }
        Vec::new()
    }

    fn objectives(&self, ctx: &ModeContext) -> Vec<ModeObjective> {
        ctx.mechs
            .get(self.boss_slot)
            .filter(|b| !b.dead)
            .map(|b| {
                vec![ModeObjective {
                    label: "ARCH-ENEMY BOSS".into(),
                    pos: b.pos,
                    radius: 30.0,
                    team: Some(1),
                    progress: b.integrity,
                }]
            })
            .unwrap_or_default()
    }

    fn hud(&self, ctx: &ModeContext) -> ModeHudState {
        let hp = ctx
            .mechs
            .get(self.boss_slot)
            .map_or(0.0, |b| b.integrity * 100.0);
        ModeHudState {
            title: "ARCH-ENEMY HUNT".into(),
            phase: format!("PHASE {}", self.phase),
            wave_or_round: self.phase as u32,
            timer_secs: None,
            team_scores: vec![(0, self.hunter_lives), (1, hp.round() as i32)],
            objectives: self.objectives(ctx),
            banner: Some(format!(
                "BOSS HP: {:.0}%   HUNTER LIVES: {}",
                hp, self.hunter_lives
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
