//! Rooftop Hold (King of the Hill): 2–8 players fight over a single moving capture zone
//! on a Mythic-sized arena, with respawns enabled and hold-time scoring.

use pixbots_dmath::Det as _;
use crate::runner::two_team_spawns;
use crate::{
    BotSeat, MatchOutcome, ModeAction, ModeContext, ModeEvent, ModeHudState, ModeId, ModeMeta,
    ModeObjective, ModePlugin, WorldSetup,
};
use pixbots_sim::TICK_HZ;

#[derive(Default)]
pub struct RooftopHoldPlugin {
    rules: pixbots_build::moderules::Rules,
    pub zone_index: usize,
    pub team_hold_ticks: [i32; 2],
    pub target_hold_ticks: i32,
    pub respawn_timers: Vec<(usize, u32)>,
    pub outcome: Option<MatchOutcome>,
    next_move_tick: u32,
}

impl RooftopHoldPlugin {
    fn ensure_init(&mut self) {
        if self.target_hold_ticks == 0 {
            self.target_hold_ticks = TICK_HZ as i32 * self.rules.get("hold_seconds") as i32;
        }
    }

    fn current_zone(&self, extents: [f32; 2]) -> [f32; 3] {
        let (x, z) = (extents[0] * 0.42, extents[1] * 0.42);
        let spots = [[0.0, 0.0, 0.0], [x, 0.0, 0.0], [-x, 0.0, 0.0], [0.0, 0.0, z], [0.0, 0.0, -z]];
        spots[self.zone_index % spots.len()]
    }
}

impl ModePlugin for RooftopHoldPlugin {
    fn apply_rules(&mut self, rules: &pixbots_build::moderules::Rules) {
        self.rules = rules.clone();
    }

    fn meta(&self) -> ModeMeta {
        ModeMeta {
            id: ModeId::RooftopHold,
            name: "Rooftop Hold".into(),
            summary: "Single moving King-of-the-Hill zone on a double table; respawns on, score by hold time.".into(),
            min_players: 2,
            max_players: 8,
            recommended_players: (4, 8),
            supports_coop: false,
            supports_pvp: true,
            supports_cpu_bots: true,
            is_async: false,
        }
    }

    fn world_setup(&self) -> WorldSetup {
        WorldSetup {
            double_table: true,
            powerups_enabled: true,
            cover_enabled: true,
            table_family: Some(pixbots_sim::recipes::Family::Arena),
            ..Default::default()
        }
    }

    fn seat_spawns(&self, seats: &[BotSeat], extents: [f32; 2]) -> Vec<([f32; 3], f32, u8)> {
        two_team_spawns(seats, extents)
    }

    fn on_start(&mut self, _ctx: &ModeContext) -> Vec<ModeAction> {
        self.ensure_init();
        self.next_move_tick = TICK_HZ * self.rules.get("move_seconds") as u32;
        vec![ModeAction::Announce(
            "ROOFTOP HOLD — CAPTURE AND HOLD THE ZONE!".into(),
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
                let team = ctx.seats.get(slot).map_or(0, |s| s.team);
                let z = if team == 0 {
                    -ctx.extents[1] * 0.65
                } else {
                    ctx.extents[1] * 0.65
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

        let zone = self.current_zone(ctx.extents);
        let radius = 36.0;
        let t0 = ctx
            .mechs
            .iter()
            .filter(|m| !m.dead && m.team == 0 && (m.pos[0] - zone[0]).dhypot(m.pos[2] - zone[2]) <= radius)
            .count();
        let t1 = ctx
            .mechs
            .iter()
            .filter(|m| !m.dead && m.team == 1 && (m.pos[0] - zone[0]).dhypot(m.pos[2] - zone[2]) <= radius)
            .count();

        if t0 > 0 && t1 == 0 {
            self.team_hold_ticks[0] += 1;
        } else if t1 > 0 && t0 == 0 {
            self.team_hold_ticks[1] += 1;
        }

        if ctx.tick >= self.next_move_tick {
            self.zone_index += 1;
            self.next_move_tick = ctx.tick + TICK_HZ * self.rules.get("move_seconds") as u32;
            actions.push(ModeAction::Announce("CAPTURE ZONE MOVED!".into()));
        }

        if self.team_hold_ticks[0] >= self.target_hold_ticks
            || self.team_hold_ticks[1] >= self.target_hold_ticks
        {
            let winner = if self.team_hold_ticks[0] >= self.target_hold_ticks {
                Some(0)
            } else {
                Some(1)
            };
            let outcome = MatchOutcome {
                winner_team: winner,
                reason: "Capture hold goal reached".into(),
                team_scores: vec![
                    (0, self.team_hold_ticks[0] / TICK_HZ as i32),
                    (1, self.team_hold_ticks[1] / TICK_HZ as i32),
                ],
            };
            self.outcome = Some(outcome.clone());
            actions.push(ModeAction::EndMatch(outcome));
        }

        actions
    }

    fn on_event(&mut self, event: ModeEvent, _ctx: &ModeContext) -> Vec<ModeAction> {
        if let ModeEvent::BotKilled {
            victim, is_seat, ..
        } = event
        {
            if is_seat {
                self.respawn_timers.push((victim, self.rules.get("respawn_seconds") as u32 * TICK_HZ));
            }
        }
        Vec::new()
    }

    fn objectives(&self, ctx: &ModeContext) -> Vec<ModeObjective> {
        let pos = self.current_zone(ctx.extents);
        vec![ModeObjective {
            label: "HOLD ZONE".into(),
            pos,
            radius: 36.0,
            team: None,
            progress: (self.team_hold_ticks[0].max(self.team_hold_ticks[1]) as f32
                / self.target_hold_ticks.max(1) as f32)
                .clamp(0.0, 1.0),
        }]
    }

    fn hud(&self, ctx: &ModeContext) -> ModeHudState {
        let s0 = self.team_hold_ticks[0] / TICK_HZ as i32;
        let s1 = self.team_hold_ticks[1] / TICK_HZ as i32;
        let goal = self.target_hold_ticks / TICK_HZ as i32;
        ModeHudState {
            title: "ROOFTOP HOLD".into(),
            phase: format!("ZONE #{}", self.zone_index + 1),
            wave_or_round: self.zone_index as u32 + 1,
            timer_secs: None,
            team_scores: vec![(0, s0), (1, s1)],
            objectives: self.objectives(ctx),
            banner: Some(format!("HOLD TIME: {s0}s vs {s1}s (GOAL {goal}s)")),
        }
    }

    fn respawn_in(&self, slot: usize) -> Option<u32> {
        self.respawn_timers.iter().find(|t| t.0 == slot).map(|t| t.1)
    }

    fn outcome(&self) -> Option<MatchOutcome> {
        self.outcome.clone()
    }
}
