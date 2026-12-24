//! Garage Ghosts (Async PvP): Fight uploaded/saved opponent builds piloted by CPU AI,
//! with Elo rating calculation (`K = 32`) on match completion.

use pixbots_dmath::Det as _;
use crate::runner::ring_spawns;
use crate::{
    BotSeat, MatchOutcome, ModeAction, ModeContext, ModeEvent, ModeHudState, ModeId, ModeMeta,
    ModeObjective, ModePlugin, WorldSetup,
};

#[derive(Default)]
pub struct GarageGhostsPlugin {
    rules: pixbots_build::moderules::Rules,
    pub player_elo: i32,
    pub ghost_elo: i32,
    pub outcome: Option<MatchOutcome>,
}

impl GarageGhostsPlugin {
    fn ensure_init(&mut self) {
        if self.player_elo == 0 {
            self.player_elo = 1200;
            self.ghost_elo = 1200;
        }
    }

    /// Standard Elo update (`K = 32`).
    pub fn updated_elo(rating: i32, opp: i32, won: bool) -> i32 {
        let expected = 1.0 / (1.0 + 10.0f32.dpowf((opp - rating) as f32 / 400.0));
        let actual = if won { 1.0 } else { 0.0 };
        (rating as f32 + 32.0 * (actual - expected)).round() as i32
    }
}

impl ModePlugin for GarageGhostsPlugin {
    fn apply_rules(&mut self, rules: &pixbots_build::moderules::Rules) {
        self.rules = rules.clone();
    }

    fn meta(&self) -> ModeMeta {
        ModeMeta {
            id: ModeId::GarageGhosts,
            name: "Garage Ghosts".into(),
            summary: "Async PvP: duel uploaded player builds piloted by CPU AI for Elo rating.".into(),
            min_players: 2,
            max_players: 2,
            recommended_players: (2, 2),
            supports_coop: false,
            supports_pvp: true,
            supports_cpu_bots: true,
            is_async: true,
        }
    }

    fn world_setup(&self) -> WorldSetup {
        WorldSetup {
            cover_enabled: true,
            powerups_enabled: false,
            ..Default::default()
        }
    }

    fn seat_spawns(&self, seats: &[BotSeat], extents: [f32; 2]) -> Vec<([f32; 3], f32, u8)> {
        ring_spawns(seats, extents, 0.55)
    }

    fn on_start(&mut self, _ctx: &ModeContext) -> Vec<ModeAction> {
        self.ensure_init();
        vec![ModeAction::Announce(format!(
            "GARAGE GHOST DUEL (ELO {} vs {})",
            self.player_elo, self.ghost_elo
        ))]
    }

    fn on_tick(&mut self, ctx: &ModeContext) -> Vec<ModeAction> {
        if self.outcome.is_some() {
            return Vec::new();
        }
        let p_alive = ctx.mechs.first().is_some_and(|m| !m.dead);
        let g_alive = ctx.mechs.get(1).is_some_and(|m| !m.dead);
        if !p_alive || !g_alive {
            let won = p_alive && !g_alive;
            self.player_elo = Self::updated_elo(self.player_elo, self.ghost_elo, won);
            let outcome = MatchOutcome {
                winner_team: if won { Some(0) } else { Some(1) },
                reason: format!(
                    "{} — New Elo: {}",
                    if won { "Ghost defeated!" } else { "Ghost won" },
                    self.player_elo
                ),
                team_scores: vec![(0, self.player_elo), (1, self.ghost_elo)],
            };
            self.outcome = Some(outcome.clone());
            return vec![ModeAction::EndMatch(outcome)];
        }
        Vec::new()
    }

    fn on_event(&mut self, _event: ModeEvent, _ctx: &ModeContext) -> Vec<ModeAction> {
        Vec::new()
    }

    fn objectives(&self, _ctx: &ModeContext) -> Vec<ModeObjective> {
        Vec::new()
    }

    fn hud(&self, _ctx: &ModeContext) -> ModeHudState {
        ModeHudState {
            title: "GARAGE GHOSTS".into(),
            phase: "DUEL".into(),
            wave_or_round: 1,
            timer_secs: None,
            team_scores: vec![(0, self.player_elo), (1, self.ghost_elo)],
            objectives: Vec::new(),
            banner: Some(format!("ELO {} vs GHOST {}", self.player_elo, self.ghost_elo)),
        }
    }

    fn outcome(&self) -> Option<MatchOutcome> {
        self.outcome.clone()
    }
}
