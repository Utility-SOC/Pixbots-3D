//! Salvage War: the first slice of the RTS as a game mode. Two sides mine salvage from the deposits on the table, build mines on them and
//! factories by their own base, and win by standing undefended in the other side's base. Your bot is the builder: comma builds a mine on
//! the deposit you stand on, period a factory near home.

use crate::runner::two_team_spawns;
use crate::{
    starter_build, BotSeat, BotSkill, MatchOutcome, ModeAction, ModeContext, ModeEvent, ModeHudState, ModeId, ModeMeta, ModeObjective, ModePlugin,
    SpawnBotSpec, WorldSetup,
};
use pixbots_dmath::Det as _;
use pixbots_sim::TICK_HZ;

pub const MINE_COST: u32 = 100;
pub const FACTORY_COST: u32 = 220;
#[cfg(test)]
const START_SALVAGE: u32 = 150;
/// Salvage a second: what a side gets anyway, and what each mine adds.
const TRICKLE: u32 = 2;
const PER_MINE: u32 = 6;
const RADIUS: f32 = 14.0;
/// Seconds of standing undefended: to wreck a building, and to take a base.
const WRECK_SECONDS: u32 = 5;
const BASE_SECONDS: u32 = 20;
const FACTORY_EVERY: u32 = 20;
const FACTORY_ALIVE: usize = 4;
const FACTORY_MOST: u32 = 30;
const FACTORIES: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Mine,
    Factory,
}

#[derive(Clone, Copy, Debug)]
pub struct Building {
    pub kind: Kind,
    pub team: u8,
    pub pos: [f32; 2],
    raid: u32,
    next: u32,
}

#[derive(Default)]
pub struct SalvageWarPlugin {
    rules: pixbots_build::moderules::Rules,
    pub salvage: [u32; 2],
    pub buildings: Vec<Building>,
    pub deposits: Vec<[f32; 2]>,
    pub bases: [[f32; 2]; 2],
    /// Ticks of standing each side's base has taken.
    pub taken: [u32; 2],
    made: [u32; 2],
    respawn: Vec<(usize, u32)>,
    tick: u32,
    outcome: Option<MatchOutcome>,
}

fn near(a: [f32; 2], b: [f32; 3], r: f32) -> bool {
    (a[0] - b[0]).dhypot(a[1] - b[2]) <= r
}

impl SalvageWarPlugin {
    fn match_seconds(&self) -> u32 {
        self.rules.get("match_minutes") as u32 * 60
    }

    fn lay_out(&mut self, extents: [f32; 2]) {
        if !self.deposits.is_empty() {
            return;
        }
        let (w, d) = (extents[0] * 0.55, extents[1] * 0.45);
        self.deposits = vec![[-w, -d], [w, -d], [-w, d], [w, d], [-w * 0.4, 0.0], [w * 0.4, 0.0]];
        self.bases = [[0.0, -extents[1] * 0.8], [0.0, extents[1] * 0.8]];
        self.salvage = [self.rules.get("start_salvage") as u32; 2];
    }

    /// Who stands in a ring: (side 0 there, side 1 there).
    fn in_ring(&self, ctx: &ModeContext, at: [f32; 2], r: f32) -> [bool; 2] {
        let mut there = [false; 2];
        for m in ctx.mechs.iter().filter(|m| !m.dead && m.team < 2 && near(at, m.pos, r)) {
            there[m.team as usize] = true;
        }
        there
    }

    /// Seat `slot` asks to build (0 a mine, 1 a factory) where it stands.
    pub fn build(&mut self, ctx: &ModeContext, slot: usize, kind: Kind) -> bool {
        let Some(m) = ctx.mechs.get(slot).filter(|m| !m.dead && m.team < 2) else { return false };
        let team = m.team as usize;
        let at = [m.pos[0], m.pos[2]];
        let (cost, pos) = match kind {
            Kind::Mine => {
                let Some(dep) = self.deposits.iter().copied().find(|d| near(*d, m.pos, RADIUS) && !self.buildings.iter().any(|b| b.pos == *d)) else {
                    return false;
                };
                (self.rules.get("mine_cost") as u32, dep)
            }
            Kind::Factory => {
                let mine = self.buildings.iter().filter(|b| b.kind == Kind::Factory && b.team as usize == team).count();
                let crowded = self.buildings.iter().any(|b| near(b.pos, m.pos, RADIUS));
                if mine >= FACTORIES || crowded || !near(self.bases[team], m.pos, 45.0) {
                    return false;
                }
                (self.rules.get("factory_cost") as u32, at)
            }
        };
        if self.salvage[team] < cost {
            return false;
        }
        self.salvage[team] -= cost;
        self.buildings.push(Building { kind, team: team as u8, pos, raid: 0, next: self.tick + FACTORY_EVERY * TICK_HZ });
        true
    }

    fn end(&mut self, winner: u8, reason: &str) {
        let score = |t: usize| self.salvage[t] as i32 + 200 * self.buildings.iter().filter(|b| b.team as usize == t).count() as i32;
        self.outcome = Some(MatchOutcome { winner_team: Some(winner), reason: reason.to_string(), team_scores: vec![(0, score(0)), (1, score(1))] });
    }
}

impl ModePlugin for SalvageWarPlugin {
    fn apply_rules(&mut self, rules: &pixbots_build::moderules::Rules) {
        self.rules = rules.clone();
    }

    fn meta(&self) -> ModeMeta {
        ModeMeta {
            id: ModeId::SalvageWar,
            name: "Salvage War".into(),
            summary: "RTS: mine deposits (comma), build factories by your base (period), take the enemy base.".into(),
            min_players: 1,
            max_players: 8,
            recommended_players: (2, 4),
            supports_coop: true,
            supports_pvp: true,
            supports_cpu_bots: true,
            is_async: false,
        }
    }

    fn world_setup(&self) -> WorldSetup {
        WorldSetup { double_table: true, ..WorldSetup::default() }
    }

    fn seat_spawns(&self, seats: &[BotSeat], extents: [f32; 2]) -> Vec<([f32; 3], f32, u8)> {
        two_team_spawns(seats, extents)
    }

    fn on_start(&mut self, ctx: &ModeContext) -> Vec<ModeAction> {
        self.lay_out(ctx.extents);
        vec![ModeAction::Announce("SALVAGE WAR: COMMA MINES A DEPOSIT, PERIOD BUILDS A FACTORY BY YOUR BASE".into())]
    }

    fn on_tick(&mut self, ctx: &ModeContext) -> Vec<ModeAction> {
        self.lay_out(ctx.extents);
        self.tick = ctx.tick;
        let mut actions = Vec::new();
        if self.outcome.is_some() {
            return actions;
        }
        if ctx.tick.is_multiple_of(TICK_HZ) {
            for t in 0..2 {
                let mines = self.buildings.iter().filter(|b| b.kind == Kind::Mine && b.team as usize == t).count() as u32;
                self.salvage[t] += TRICKLE + PER_MINE * mines;
            }
            // CPU seats build where they happen to stand, when their side can pay
            for seat in ctx.seats.iter().filter(|s| s.kind.is_cpu()) {
                // beside a person, a CPU seat leaves the shared bank alone unless it is well stocked
                let shared = ctx.seats.iter().any(|o| o.team == seat.team && !o.kind.is_cpu());
                if shared && self.salvage[(seat.team as usize).min(1)] < 2 * self.rules.get("factory_cost") as u32 {
                    continue;
                }
                if !self.build(ctx, seat.slot, Kind::Factory) {
                    self.build(ctx, seat.slot, Kind::Mine);
                }
            }
        }
        // buildings: the enemy standing alone wrecks them; factories turn out bots
        let there: Vec<[bool; 2]> = self.buildings.iter().map(|b| self.in_ring(ctx, b.pos, RADIUS)).collect();
        let mut alive = [0usize; 2];
        for m in ctx.mechs.iter().skip(ctx.seats.len()).filter(|m| !m.dead && m.team < 2) {
            alive[m.team as usize] += 1;
        }
        for (k, b) in self.buildings.iter_mut().enumerate() {
            let (own, foe) = (there[k][b.team as usize], there[k][1 - b.team as usize]);
            b.raid = if foe && !own { b.raid + 1 } else { 0 };
            let t = b.team as usize;
            if b.kind == Kind::Factory && ctx.tick >= b.next && alive[t] < FACTORY_ALIVE && self.made[t] < FACTORY_MOST {
                b.next = ctx.tick + FACTORY_EVERY * TICK_HZ;
                alive[t] += 1;
                self.made[t] += 1;
                actions.push(ModeAction::SpawnBot(SpawnBotSpec {
                    team: b.team,
                    pos: [b.pos[0], 0.0, b.pos[1]],
                    yaw: if t == 0 { std::f32::consts::PI } else { 0.0 },
                    build: starter_build(),
                    skill: BotSkill::Normal,
                    kind_id: 1,
                    scale: 0.85,
                }));
            }
        }
        let wrecked = self.buildings.iter().filter(|b| b.raid >= WRECK_SECONDS * TICK_HZ).count();
        if wrecked > 0 {
            self.buildings.retain(|b| b.raid < WRECK_SECONDS * TICK_HZ);
            actions.push(ModeAction::Announce("A BUILDING IS WRECKED".into()));
        }
        for t in 0..2 {
            let there = self.in_ring(ctx, self.bases[t], RADIUS * 1.5);
            if there[1 - t] && !there[t] {
                if self.taken[t] == 0 {
                    actions.push(ModeAction::Announce(format!("{} BASE IS UNDER ATTACK", if t == 0 { "SOUTH" } else { "NORTH" })));
                }
                self.taken[t] += 1;
                if self.taken[t] >= BASE_SECONDS * TICK_HZ {
                    self.end(1 - t as u8, "THE BASE IS TAKEN");
                }
            }
        }
        if ctx.tick >= self.match_seconds() * TICK_HZ && self.outcome.is_none() {
            let worth = |t: usize| self.salvage[t] + 200 * self.buildings.iter().filter(|b| b.team as usize == t).count() as u32;
            self.end(u8::from(worth(1) > worth(0)), "TIME: THE RICHER SIDE WINS");
        }
        self.respawn.retain_mut(|(slot, at)| {
            if ctx.tick < *at {
                return true;
            }
            if let Some(seat) = ctx.seats.get(*slot) {
                let t = (seat.team as usize).min(1);
                let pos = [self.bases[t][0] + (*slot as f32 - 1.5) * 8.0, 0.0, self.bases[t][1]];
                actions.push(ModeAction::RespawnSeat { slot: *slot, pos, yaw: if t == 0 { std::f32::consts::PI } else { 0.0 } });
            }
            false
        });
        actions
    }

    fn on_event(&mut self, event: ModeEvent, ctx: &ModeContext) -> Vec<ModeAction> {
        match event {
            ModeEvent::BotKilled { victim, is_seat: true, .. } => self.respawn.push((victim, ctx.tick + 8 * TICK_HZ)),
            ModeEvent::PlayerSpend { slot, option } => {
                let kind = if option == 0 { Kind::Mine } else { Kind::Factory };
                if self.build(ctx, slot, kind) {
                    return vec![ModeAction::Announce(if option == 0 { "MINE BUILT".into() } else { "FACTORY BUILT".into() })];
                }
            }
            _ => {}
        }
        Vec::new()
    }

    fn objectives(&self, _ctx: &ModeContext) -> Vec<ModeObjective> {
        let mut out = Vec::new();
        for d in self.deposits.iter().filter(|d| !self.buildings.iter().any(|b| b.pos == **d)) {
            out.push(ModeObjective { label: "DEPOSIT".into(), pos: [d[0], 0.0, d[1]], radius: RADIUS, team: None, progress: 0.0 });
        }
        for b in &self.buildings {
            let label = if b.kind == Kind::Mine { "MINE" } else { "FACTORY" };
            out.push(ModeObjective {
                label: label.into(),
                pos: [b.pos[0], 0.0, b.pos[1]],
                radius: RADIUS,
                team: Some(b.team),
                progress: 1.0 - b.raid as f32 / (WRECK_SECONDS * TICK_HZ) as f32,
            });
        }
        for (t, p) in self.bases.iter().enumerate() {
            out.push(ModeObjective {
                label: "BASE".into(),
                pos: [p[0], 0.0, p[1]],
                radius: RADIUS * 1.5,
                team: Some(t as u8),
                progress: 1.0 - self.taken[t] as f32 / (BASE_SECONDS * TICK_HZ) as f32,
            });
        }
        out
    }

    fn hud(&self, ctx: &ModeContext) -> ModeHudState {
        let count = |t: u8, k: Kind| self.buildings.iter().filter(|b| b.team == t && b.kind == k).count();
        let left = (self.match_seconds() * TICK_HZ).saturating_sub(ctx.tick) / TICK_HZ;
        let team = ctx.seats.first().map_or(0, |s| (s.team as usize).min(1));
        ModeHudState {
            banner: Some(format!(
                "SALVAGE {}   MINES {} (, {})   FACTORIES {} (. {})   {}:{:02}",
                self.salvage[team],
                count(team as u8, Kind::Mine),
                self.rules.get("mine_cost"),
                count(team as u8, Kind::Factory),
                self.rules.get("factory_cost"),
                left / 60,
                left % 60
            )),
            title: "SALVAGE WAR".into(),
            timer_secs: Some(left as f32),
            ..Default::default()
        }
    }

    fn respawn_in(&self, slot: usize) -> Option<u32> {
        self.respawn.iter().find(|t| t.0 == slot).map(|t| t.1.saturating_sub(self.tick))
    }

    fn outcome(&self) -> Option<MatchOutcome> {
        self.outcome.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cpu_bots::solo_seats_for;
    use crate::runner::ModeRunner;
    use crate::{build_plugin, ModeId};

    #[test]
    fn mines_cost_salvage_need_a_deposit_and_pay_and_a_factory_turns_out_bots() {
        let mut p = {
            let mut p = SalvageWarPlugin::default();
            p.apply_rules(&pixbots_build::moderules::Rules::defaults("salvage_war"));
            p
        };
        let plugin = build_plugin(ModeId::SalvageWar);
        let seats = solo_seats_for(plugin.as_ref(), None, BotSkill::Normal);
        let r = ModeRunner::new(plugin, seats, 3);
        let mut mechs = r.world.mechs().to_vec();
        let extents = r.world.snapshot().extents;
        p.lay_out(extents);
        fn ctx<'a>(r: &'a ModeRunner, mechs: &'a [pixbots_sim::MechState], extents: [f32; 2], tick: u32) -> ModeContext<'a> {
            ModeContext {
                tick,
                seed: 3,
                seats: &r.seats,
                mechs,
                extents,
                seat_kills: &r.seat_kills,
                seat_deaths: &r.seat_deaths,
                rule: pixbots_sim::TableRule::Plain,
            }
        }
        assert!(!p.build(&ctx(&r, &mechs, extents, 1), 0, Kind::Mine), "not on a deposit");
        let d = p.deposits[0];
        mechs[0].pos = [d[0], 0.0, d[1]];
        assert!(p.build(&ctx(&r, &mechs, extents, 1), 0, Kind::Mine));
        assert_eq!(p.salvage[0], START_SALVAGE - MINE_COST);
        assert!(!p.build(&ctx(&r, &mechs, extents, 1), 0, Kind::Mine), "one to a deposit");
        mechs[0].pos = [p.bases[0][0], 0.0, p.bases[0][1]];
        p.salvage[0] = FACTORY_COST;
        assert!(p.build(&ctx(&r, &mechs, extents, 1), 0, Kind::Factory));
        let spawned = p.on_tick(&ctx(&r, &mechs, extents, FACTORY_EVERY * TICK_HZ + 1));
        assert!(spawned.iter().any(|a| matches!(a, ModeAction::SpawnBot(s) if s.team == 0)));
    }

    #[test]
    fn standing_alone_in_the_other_base_wins() {
        let mut p = {
            let mut p = SalvageWarPlugin::default();
            p.apply_rules(&pixbots_build::moderules::Rules::defaults("salvage_war"));
            p
        };
        let plugin = build_plugin(ModeId::SalvageWar);
        let seats = solo_seats_for(plugin.as_ref(), None, BotSkill::Normal);
        let r = ModeRunner::new(plugin, seats, 3);
        let mut mechs = r.world.mechs().to_vec();
        let extents = r.world.snapshot().extents;
        p.lay_out(extents);
        let at = p.bases[1];
        for m in mechs.iter_mut() {
            m.pos = if m.team == 0 { [at[0], 0.0, at[1]] } else { [0.0, 0.0, 0.0] };
        }
        for tick in 1..=BASE_SECONDS * TICK_HZ {
            p.on_tick(&ModeContext {
                tick,
                seed: 3,
                seats: &r.seats,
                mechs: &mechs,
                extents,
                seat_kills: &r.seat_kills,
                seat_deaths: &r.seat_deaths,
                rule: pixbots_sim::TableRule::Plain,
            });
        }
        assert_eq!(p.outcome().and_then(|o| o.winner_team), Some(0));
    }
}
