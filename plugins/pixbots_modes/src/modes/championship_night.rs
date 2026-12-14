//! Championship Night: Triple-elimination bracket (reusing `pixbots_tournament::bracket`)
//! where humans and named AI rivals fight 1v1 elimination bouts while others spectate.

use crate::runner::ring_spawns;
use crate::{
    BotSeat, MatchOutcome, ModeAction, ModeContext, ModeEvent, ModeHudState, ModeId, ModeMeta,
    ModeObjective, ModePlugin, WorldSetup,
};
use pixbots_tournament::bracket::Entry;

#[derive(Default)]
pub struct ChampionshipNightPlugin {
    rules: pixbots_build::moderules::Rules,
    pub round: u32,
    pub active_pair: (usize, usize),
    pub entries: Vec<Entry>,
    pub outcome: Option<MatchOutcome>,
}

impl ChampionshipNightPlugin {
    fn ensure_init(&mut self, seats: &[BotSeat]) {
        if self.round == 0 {
            self.round = 1;
            self.entries = seats
                .iter()
                .enumerate()
                .map(|(i, s)| Entry {
                    id: format!("seat_{i}"),
                    name: s.kind.display_name().to_string(),
                    skill: 0.5,
                    player: !s.kind.is_cpu(),
                    seed: i,
                    losses: 0,
                    bracket: 0,
                    played: 0,
                    wins: 0,
                    wins_below: 0,
                    out_round: None,
                    out_order: None,
                })
                .collect();
            self.active_pair = (0, seats.len().saturating_sub(1).min(1));
        }
    }

    fn pick_next_pair(&self) -> Option<(usize, usize)> {
        let alive: Vec<usize> = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| e.alive())
            .map(|(i, _)| i)
            .collect();
        if alive.len() >= 2 {
            Some((alive[0], alive[1]))
        } else {
            None
        }
    }
}

impl ModePlugin for ChampionshipNightPlugin {
    fn apply_rules(&mut self, rules: &pixbots_build::moderules::Rules) {
        self.rules = rules.clone();
    }

    fn meta(&self) -> ModeMeta {
        ModeMeta {
            id: ModeId::ChampionshipNight,
            name: "Championship Night".into(),
            summary: "Triple-elimination 1v1 tournament bracket with named AI rivals filling empty seats.".into(),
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
            cover_enabled: true,
            powerups_enabled: false,
            ..Default::default()
        }
    }

    fn seat_spawns(&self, seats: &[BotSeat], extents: [f32; 2]) -> Vec<([f32; 3], f32, u8)> {
        ring_spawns(seats, extents, 0.55)
    }

    fn on_start(&mut self, ctx: &ModeContext) -> Vec<ModeAction> {
        self.ensure_init(ctx.seats);
        vec![ModeAction::Announce(format!(
            "CHAMPIONSHIP NIGHT — ROUND {} ({} ENTRANTS)",
            self.round,
            self.entries.len()
        ))]
    }

    fn on_tick(&mut self, ctx: &ModeContext) -> Vec<ModeAction> {
        if self.outcome.is_some() {
            return Vec::new();
        }
        let alive_seats: Vec<usize> = ctx
            .seats
            .iter()
            .filter(|s| ctx.mechs.get(s.slot).is_some_and(|m| !m.dead))
            .map(|s| s.slot)
            .collect();
        if alive_seats.len() <= 1 {
            // Advance bracket round: award win to survivor, eliminate or drop others.
            let survivor = alive_seats.first().copied();
            for (i, e) in self.entries.iter_mut().enumerate() {
                if !e.alive() {
                    continue;
                }
                e.played += 1;
                if Some(i) == survivor {
                    e.wins += 1;
                } else {
                    e.losses += 1;
                    if e.losses >= 3 {
                        e.out_round = Some(self.round);
                    } else {
                        e.bracket = e.losses;
                    }
                }
            }

            if let Some((a, b)) = self.pick_next_pair() {
                self.round += 1;
                self.active_pair = (a, b);
                let r = ctx.extents[0].min(ctx.extents[1]) * 0.55;
                return vec![
                    ModeAction::RespawnSeat {
                        slot: a,
                        pos: [0.0, 0.0, -r],
                        yaw: std::f32::consts::PI,
                    },
                    ModeAction::RespawnSeat {
                        slot: b,
                        pos: [0.0, 0.0, r],
                        yaw: 0.0,
                    },
                    ModeAction::Announce(format!(
                        "ROUND {}: {} vs {}",
                        self.round, self.entries[a].name, self.entries[b].name
                    )),
                ];
            } else {
                let champ = self
                    .entries
                    .iter()
                    .enumerate()
                    .find(|(_, e)| e.alive())
                    .map(|(i, _)| i as u8);
                let scores = self
                    .entries
                    .iter()
                    .enumerate()
                    .map(|(i, e)| (i as u8, e.wins as i32))
                    .collect();
                let outcome = MatchOutcome {
                    winner_team: champ,
                    reason: format!("Champion crowned after {} rounds!", self.round),
                    team_scores: scores,
                };
                self.outcome = Some(outcome.clone());
                return vec![ModeAction::EndMatch(outcome)];
            }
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
        let alive = self.entries.iter().filter(|e| e.alive()).count();
        ModeHudState {
            title: "CHAMPIONSHIP NIGHT".into(),
            phase: format!("ROUND {}", self.round),
            wave_or_round: self.round,
            timer_secs: None,
            team_scores: self
                .entries
                .iter()
                .enumerate()
                .map(|(i, e)| (i as u8, e.wins as i32))
                .collect(),
            objectives: Vec::new(),
            banner: Some(format!("ROUND {}   {} CONTENDERS LEFT", self.round, alive)),
        }
    }

    fn outcome(&self) -> Option<MatchOutcome> {
        self.outcome.clone()
    }
}
