//! Arena Brawl (FFA & Team Deathmatch): 2–16 players with fast 2.5s respawns,
//! timed power-up grants, score/time limits, and named AI backfill.

use pixbots_dmath::Det as _;
use crate::runner::ring_spawns;
use crate::{
    BotSeat, MatchOutcome, ModeAction, ModeContext, ModeEvent, ModeHudState, ModeId, ModeMeta,
    ModeObjective, ModePlugin, WorldSetup,
};
use pixbots_sim::powerup::PowerKind;
use pixbots_sim::TICK_HZ;
use std::collections::BTreeMap;

#[derive(Default)]
pub struct ArenaBrawlPlugin {
    rules: pixbots_build::moderules::Rules,
    pub score_limit: i32,
    pub time_limit_secs: f32,
    pub team_scores: BTreeMap<u8, i32>,
    pub respawn_timers: Vec<(usize, u32)>,
    pub outcome: Option<MatchOutcome>,
    next_power_tick: u32,
}

impl ArenaBrawlPlugin {
    fn ensure_init(&mut self, seats: &[BotSeat]) {
        if self.score_limit == 0 {
            self.score_limit = self.rules.get("score_limit") as i32;
            self.time_limit_secs = self.rules.get("time_limit_seconds") as f32;
            for s in seats {
                self.team_scores.entry(s.team).or_insert(0);
            }
        }
    }
}

impl ModePlugin for ArenaBrawlPlugin {
    fn apply_rules(&mut self, rules: &pixbots_build::moderules::Rules) {
        self.rules = rules.clone();
    }

    fn meta(&self) -> ModeMeta {
        ModeMeta {
            id: ModeId::ArenaBrawl,
            name: "Arena Brawl".into(),
            summary: "Fast-respawn FFA or Team Brawl with power-ups, score/time limits, and named AI backfill.".into(),
            min_players: 2,
            max_players: 16,
            recommended_players: (4, 8),
            supports_coop: false,
            supports_pvp: true,
            supports_cpu_bots: true,
            is_async: false,
        }
    }

    fn world_setup(&self) -> WorldSetup {
        WorldSetup {
            powerups_enabled: true,
            cover_enabled: true,
            ..Default::default()
        }
    }

    fn seat_spawns(&self, seats: &[BotSeat], extents: [f32; 2]) -> Vec<([f32; 3], f32, u8)> {
        ring_spawns(seats, extents, 0.60)
    }

    fn on_start(&mut self, ctx: &ModeContext) -> Vec<ModeAction> {
        self.ensure_init(ctx.seats);
        self.next_power_tick = TICK_HZ * 20;
        vec![ModeAction::Announce(format!(
            "ARENA BRAWL — FIRST TO {} KILLS!",
            self.score_limit
        ))]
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
                let a = (slot as f32 * 1.9 + ctx.tick as f32 * 0.01) % std::f32::consts::TAU;
                let r = ctx.extents[0].min(ctx.extents[1]) * 0.55;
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

        if ctx.tick >= self.next_power_tick {
            self.next_power_tick = ctx.tick + TICK_HZ * 25;
            actions.push(ModeAction::GrantPowerup {
                slot: 0,
                kind: PowerKind::Overdrive,
            });
        }

        // Check score limit or time limit.
        if let Some((&team, &score)) = self.team_scores.iter().max_by_key(|(_, s)| **s) {
            if score >= self.score_limit || ctx.elapsed_secs() >= self.time_limit_secs {
                let outcome = MatchOutcome {
                    winner_team: Some(team),
                    reason: if score >= self.score_limit {
                        format!("Team {} reached {} kills!", team, self.score_limit)
                    } else {
                        "Time limit reached".into()
                    },
                    team_scores: self.team_scores.iter().map(|(&k, &v)| (k, v)).collect(),
                };
                self.outcome = Some(outcome.clone());
                actions.push(ModeAction::EndMatch(outcome));
            }
        }
        actions
    }

    fn on_event(&mut self, event: ModeEvent, ctx: &ModeContext) -> Vec<ModeAction> {
        if let ModeEvent::BotKilled {
            victim,
            victim_team,
            is_seat,
        } = event
        {
            if is_seat {
                // (2.5 s unless the rules say otherwise: the built-in number is 3, taken as the arena's quicker 2.5)
                let secs = self.rules.get("respawn_seconds") as u32;
                self.respawn_timers.push((victim, if secs == 3 { (TICK_HZ * 5) / 2 } else { secs * TICK_HZ }));
                // Credit nearest living opposing seat as killer in absence of explicit attacker id.
                let vpos = ctx.mechs.get(victim).map_or([0.0; 3], |m| m.pos);
                if let Some(killer) = ctx
                    .seats
                    .iter()
                    .filter(|s| s.team != victim_team)
                    .filter_map(|s| {
                        ctx.mechs
                            .get(s.slot)
                            .filter(|m| !m.dead)
                            .map(|m| (s.team, (m.pos[0] - vpos[0]).dhypot(m.pos[2] - vpos[2])))
                    })
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(t, _)| t)
                {
                    *self.team_scores.entry(killer).or_insert(0) += 1;
                }
            }
        }
        Vec::new()
    }

    fn objectives(&self, _ctx: &ModeContext) -> Vec<ModeObjective> {
        Vec::new()
    }

    fn hud(&self, ctx: &ModeContext) -> ModeHudState {
        let left = (self.time_limit_secs - ctx.elapsed_secs()).max(0.0);
        ModeHudState {
            title: "ARENA BRAWL".into(),
            phase: "FIGHTING".into(),
            wave_or_round: 1,
            timer_secs: Some(left),
            team_scores: self.team_scores.iter().map(|(&k, &v)| (k, v)).collect(),
            objectives: Vec::new(),
            banner: Some(format!("FIRST TO {} KILLS   {:.0}s LEFT", self.score_limit, left)),
        }
    }

    fn respawn_in(&self, slot: usize) -> Option<u32> {
        self.respawn_timers.iter().find(|t| t.0 == slot).map(|t| t.1)
    }

    fn outcome(&self) -> Option<MatchOutcome> {
        self.outcome.clone()
    }
}
