//! Daily Table: Deterministic daily seed (`YYYYMMDD`), fixed house rule, single attempt,
//! and leaderboard score calculation.

use crate::runner::ring_spawns;
use crate::{
    starter_build, BotSeat, BotSkill, MatchOutcome, ModeAction, ModeContext, ModeEvent, ModeHudState, ModeId, ModeMeta, ModeObjective, ModePlugin,
    SpawnBotSpec, WorldSetup,
};
use pixbots_dmath::Det as _;

#[derive(Default)]
pub struct DailyTablePlugin {
    rules: pixbots_build::moderules::Rules,
    pub day_code: u32,
    pub wave: u32,
    pub score: i32,
    pub outcome: Option<MatchOutcome>,
}

impl DailyTablePlugin {
    /// Ticks until the first wave: time to look round and find the controls. The same for every attempt, so scores compare.
    fn first_wave_in(&self, ctx: &ModeContext) -> u32 {
        (self.rules.get("first_wave_seconds").max(0) as u32 * pixbots_sim::TICK_HZ).saturating_sub(ctx.tick)
    }

    fn ensure_init(&mut self, seed: u64) {
        if self.day_code == 0 {
            self.day_code = (seed % 100_000_000) as u32;
        }
    }

    fn spawn_daily_wave(&mut self, ctx: &ModeContext) -> Vec<ModeAction> {
        self.wave += 1;
        let count = self.rules.get("base_enemies") as u32 + self.wave.min(6);
        let r = ctx.extents[0].min(ctx.extents[1]) * 0.72;
        let build = starter_build();
        let mut actions = vec![ModeAction::Announce(format!("DAILY TABLE #{} — WAVE {}", self.day_code, self.wave))];
        for k in 0..count {
            let a = (k as f32 / count as f32) * std::f32::consts::TAU + self.wave as f32 * 0.5;
            let pos = [r * a.dsin(), 0.0, r * a.dcos()];
            actions.push(ModeAction::SpawnBot(SpawnBotSpec {
                team: 1,
                pos,
                yaw: (-pos[0]).datan2(pos[2]),
                build: build.clone(),
                skill: BotSkill::Normal,
                kind_id: 1,
                scale: 1.0,
            }));
        }
        actions
    }
}

impl ModePlugin for DailyTablePlugin {
    fn apply_rules(&mut self, rules: &pixbots_build::moderules::Rules) {
        self.rules = rules.clone();
    }

    fn meta(&self) -> ModeMeta {
        ModeMeta {
            id: ModeId::DailyTable,
            name: "Daily Table".into(),
            summary: "Shared daily seed and house rule; one attempt, scored for the daily leaderboard.".into(),
            min_players: 1,
            max_players: 1,
            recommended_players: (1, 1),
            supports_coop: false,
            supports_pvp: false,
            supports_cpu_bots: false,
            is_async: true,
        }
    }

    fn world_setup(&self) -> WorldSetup {
        WorldSetup { vehicles_enabled: true, powerups_enabled: true, cover_enabled: true, ..Default::default() }
    }

    fn seat_spawns(&self, seats: &[BotSeat], extents: [f32; 2]) -> Vec<([f32; 3], f32, u8)> {
        ring_spawns(seats, extents, 0.15).into_iter().map(|(p, y, _)| (p, y, 0)).collect()
    }

    fn on_start(&mut self, ctx: &ModeContext) -> Vec<ModeAction> {
        self.ensure_init(ctx.seed);
        if self.first_wave_in(ctx) > 0 {
            return vec![ModeAction::Announce(format!("DAILY TABLE #{} — GET READY", self.day_code))];
        }
        self.spawn_daily_wave(ctx)
    }

    fn on_tick(&mut self, ctx: &ModeContext) -> Vec<ModeAction> {
        if self.outcome.is_some() {
            return Vec::new();
        }
        if ctx.living_on_team(0) == 0 {
            let outcome = MatchOutcome {
                winner_team: Some(1),
                reason: format!("Daily Table ended on wave {} (score {})", self.wave, self.score),
                team_scores: vec![(0, self.score)],
            };
            self.outcome = Some(outcome.clone());
            return vec![ModeAction::EndMatch(outcome)];
        }
        if self.wave == 0 && self.first_wave_in(ctx) > 0 {
            return Vec::new();
        }
        if ctx.living_on_team(1) == 0 {
            if self.wave >= 5 {
                let outcome = MatchOutcome {
                    winner_team: Some(0),
                    reason: format!("Daily Table cleared! Final score: {}", self.score),
                    team_scores: vec![(0, self.score)],
                };
                self.outcome = Some(outcome.clone());
                return vec![ModeAction::EndMatch(outcome)];
            }
            return self.spawn_daily_wave(ctx);
        }
        Vec::new()
    }

    fn on_event(&mut self, event: ModeEvent, _ctx: &ModeContext) -> Vec<ModeAction> {
        if let ModeEvent::BotKilled { victim_team: 1, .. } = event {
            self.score += 120 * self.wave.max(1) as i32;
        }
        Vec::new()
    }

    fn objectives(&self, ctx: &ModeContext) -> Vec<ModeObjective> {
        ctx.mechs
            .iter()
            .filter(|m| !m.dead && m.team == 1)
            .take(2)
            .map(|m| ModeObjective { label: "DAILY TARGET".into(), pos: m.pos, radius: 25.0, team: Some(1), progress: 1.0 })
            .collect()
    }

    fn hud(&self, ctx: &ModeContext) -> ModeHudState {
        let state = match self.first_wave_in(ctx) {
            t if self.wave == 0 && t > 0 => format!("FIRST WAVE IN {}", t.div_ceil(pixbots_sim::TICK_HZ)),
            _ => format!("WAVE {}", self.wave),
        };
        ModeHudState {
            title: "DAILY TABLE".into(),
            phase: format!("DAY {}", self.day_code),
            wave_or_round: self.wave,
            timer_secs: None,
            team_scores: vec![(0, self.score)],
            objectives: Vec::new(),
            banner: Some(format!("DAILY #{}   {state}   SCORE {}", self.day_code, self.score)),
        }
    }

    fn outcome(&self) -> Option<MatchOutcome> {
        self.outcome.clone()
    }
}
