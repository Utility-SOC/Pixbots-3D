//! A mode a player made (`pixbots_build::custommode`): the built-in modes' parts (sides, rings, waves, lives, a clock) driven by the file's
//! "when this, do that" list. The file was checked as it was read, so nothing here trusts it further than its ranges.

use crate::runner::{ring_spawns, two_team_spawns};
use crate::{
    starter_build, BotSeat, BotSkill, MatchOutcome, ModeAction, ModeContext, ModeEvent, ModeHudState, ModeId, ModeMeta, ModeObjective, ModePlugin,
    SpawnBotSpec, WorldSetup,
};
use pixbots_build::custommode::{Action, Def, Machine, Place, Sides, Skill, TimeUp, When};
use pixbots_dmath::Det as _;
use pixbots_sim::vehicle::VehicleKind;
use pixbots_sim::TICK_HZ;

pub struct CustomPlugin {
    def: Def,
    /// How many times each trigger has fired.
    fired: Vec<u32>,
    /// Whether each "side cleared" trigger is waiting for that side to be seen standing again.
    armed: Vec<bool>,
    zone: usize,
    held: [u32; 2],
    kills: [u32; 2],
    comebacks: [u32; 2],
    respawns: Vec<(usize, u32)>,
    spawned: u32,
    outcome: Option<MatchOutcome>,
}

fn side_name(sides: Sides, side: u8) -> &'static str {
    match (sides, side) {
        (Sides::Coop, 0) => "THE PLAYERS",
        (Sides::Coop, _) => "THE TABLE",
        (Sides::Teams, 0) => "BLUE",
        (Sides::Teams, _) => "RED",
    }
}

/// Where the `k`th of `n` things arriving at `place` stands.
fn spot(place: Place, k: u32, n: u32, turn: u32, extents: [f32; 2]) -> [f32; 3] {
    let (x, z) = (extents[0] * 0.82, extents[1] * 0.82);
    let off = (k as f32 - (n as f32 - 1.0) * 0.5) * 18.0;
    match place {
        Place::Edges => {
            let a = k as f32 / n.max(1) as f32 * std::f32::consts::TAU + turn as f32 * 0.37;
            let r = x.min(z);
            [r * a.dsin(), 0.0, r * a.dcos()]
        }
        Place::North => [off, 0.0, -z],
        Place::South => [off, 0.0, z],
        Place::East => [x, 0.0, off],
        Place::West => [-x, 0.0, off],
        Place::Centre => [off, 0.0, 0.0],
    }
}

impl CustomPlugin {
    pub fn new(def: Def) -> Self {
        let n = def.triggers.len();
        Self {
            def,
            fired: vec![0; n],
            armed: vec![true; n],
            zone: 0,
            held: [0; 2],
            kills: [0; 2],
            comebacks: [0; 2],
            respawns: Vec::new(),
            spawned: 0,
            outcome: None,
        }
    }

    fn zone_at(&self, extents: [f32; 2]) -> Option<([f32; 3], f32)> {
        let z = self.def.zones.get(self.zone % self.def.zones.len().max(1))?;
        Some(([z.x as f32 / 100.0 * extents[0], 0.0, z.z as f32 / 100.0 * extents[1]], z.radius as f32))
    }

    fn standing(ctx: &ModeContext, side: u8) -> usize {
        ctx.mechs.iter().filter(|m| !m.dead && m.team == side).count()
    }

    fn coming_back(&self, ctx: &ModeContext, side: u8) -> bool {
        self.respawns.iter().any(|(slot, _)| ctx.seats.get(*slot).is_some_and(|s| s.team == side))
    }

    fn end(&mut self, winner: Option<u8>, reason: String, out: &mut Vec<ModeAction>) {
        if self.outcome.is_none() {
            let outcome = MatchOutcome { winner_team: winner, reason, team_scores: vec![(0, self.kills[0] as i32), (1, self.kills[1] as i32)] };
            self.outcome = Some(outcome.clone());
            out.push(ModeAction::EndMatch(outcome));
        }
    }

    fn act(&mut self, action: &Action, ctx: &ModeContext, out: &mut Vec<ModeAction>) {
        match action {
            Action::Spawn { side, count, skill, place } => {
                let skill = match skill {
                    Skill::Novice => BotSkill::Novice,
                    Skill::Normal => BotSkill::Normal,
                    Skill::Hard => BotSkill::Hard,
                    Skill::Ace => BotSkill::Ace,
                };
                let build = starter_build();
                for k in 0..*count {
                    let pos = spot(*place, k, *count, self.spawned, ctx.extents);
                    out.push(ModeAction::SpawnBot(SpawnBotSpec {
                        team: *side,
                        pos,
                        yaw: (-pos[0]).datan2(pos[2]),
                        build: build.clone(),
                        skill,
                        kind_id: 1,
                        scale: 1.0,
                    }));
                }
                self.spawned += *count;
            }
            Action::Vehicle { side, kind, place } => {
                let kind = match kind {
                    Machine::Tank => VehicleKind::Tank,
                    Machine::Helicopter => VehicleKind::Helicopter,
                    Machine::Bomber => VehicleKind::Bomber,
                };
                let p = spot(*place, 0, 1, self.spawned, ctx.extents);
                out.push(ModeAction::SpawnVehicle { kind, team: *side, at: [p[0], p[2]], yaw: (-p[0]).datan2(p[2]) });
            }
            Action::Say(text) => out.push(ModeAction::Announce(text.clone())),
            Action::NextZone => self.zone += 1,
            Action::Win(side) => {
                let reason = format!("{} WIN", side_name(self.def.sides, *side));
                self.end(Some(*side), reason, out);
            }
        }
    }

    /// Fire whatever has come true.
    fn triggers(&mut self, ctx: &ModeContext, start: bool, out: &mut Vec<ModeAction>) {
        for i in 0..self.def.triggers.len() {
            let t = &self.def.triggers[i];
            let (when, times) = (t.when, t.times);
            if (times != 0 && self.fired[i] >= times) || self.outcome.is_some() {
                continue;
            }
            let second = |s: u32| ctx.tick == (s * TICK_HZ).max(1);
            let due = match when {
                When::Start => start,
                When::AtSecond(s) => !start && second(s),
                When::EverySeconds(s) => !start && ctx.tick > 0 && ctx.tick.is_multiple_of(s * TICK_HZ),
                When::SideCleared(side) => {
                    // nothing spawns until the tick after it is asked for, so wait to see the side again before firing again
                    let empty = !start && ctx.tick > 2 && Self::standing(ctx, side) == 0 && !self.coming_back(ctx, side);
                    let due = empty && self.armed[i];
                    self.armed[i] = !empty;
                    due
                }
                When::Kills { side, count } => self.kills[side as usize & 1] >= count * (self.fired[i] + 1),
                When::ZoneHeld { side, seconds } => self.held[side as usize & 1] >= seconds * TICK_HZ * (self.fired[i] + 1),
            };
            if due {
                self.fired[i] += 1;
                for a in self.def.triggers[i].then.clone() {
                    self.act(&a, ctx, out);
                }
            }
        }
    }
}

impl ModePlugin for CustomPlugin {
    fn meta(&self) -> ModeMeta {
        let teams = self.def.sides == Sides::Teams;
        ModeMeta {
            id: ModeId::Custom,
            name: self.def.name.clone().into(),
            summary: self.def.summary.clone().into(),
            min_players: 1,
            max_players: self.def.seats,
            recommended_players: (1, self.def.seats),
            supports_coop: !teams,
            supports_pvp: teams,
            supports_cpu_bots: true,
            is_async: false,
        }
    }

    fn classes(&self) -> bool {
        self.def.classes
    }

    fn world_setup(&self) -> WorldSetup {
        WorldSetup {
            double_table: self.def.big_table,
            vehicles_enabled: true,
            powerups_enabled: true,
            cover_enabled: self.def.cover,
            table_family: pixbots_sim::recipes::Family::parse(&self.def.map),
            ..Default::default()
        }
    }

    fn seat_spawns(&self, seats: &[BotSeat], extents: [f32; 2]) -> Vec<([f32; 3], f32, u8)> {
        match self.def.sides {
            Sides::Coop => ring_spawns(seats, extents, 0.25),
            Sides::Teams => two_team_spawns(seats, extents),
        }
    }

    fn on_start(&mut self, ctx: &ModeContext) -> Vec<ModeAction> {
        let mut out = Vec::new();
        self.triggers(ctx, true, &mut out);
        out
    }

    fn on_tick(&mut self, ctx: &ModeContext) -> Vec<ModeAction> {
        let mut out = Vec::new();
        if self.outcome.is_some() {
            return out;
        }
        let mut i = 0;
        while i < self.respawns.len() {
            if self.respawns[i].1 == 0 {
                let (slot, _) = self.respawns.remove(i);
                let team = ctx.seats.get(slot).map_or(0, |s| s.team);
                let (pos, yaw) = match self.def.sides {
                    Sides::Coop => {
                        let a = slot as f32 * 1.1;
                        ([22.0 * a.dsin(), 0.0, 22.0 * a.dcos()], 0.0)
                    }
                    Sides::Teams => (
                        [slot as f32 * 9.0 - 30.0, 0.0, if team == 0 { -0.65 } else { 0.65 } * ctx.extents[1]],
                        if team == 0 { std::f32::consts::PI } else { 0.0 },
                    ),
                };
                out.push(ModeAction::RespawnSeat { slot, pos, yaw });
            } else {
                self.respawns[i].1 -= 1;
                i += 1;
            }
        }
        if let Some((zone, radius)) = self.zone_at(ctx.extents) {
            let inside = |side: u8| ctx.mechs.iter().any(|m| !m.dead && m.team == side && (m.pos[0] - zone[0]).dhypot(m.pos[2] - zone[2]) <= radius);
            match (inside(0), inside(1)) {
                (true, false) => self.held[0] += 1,
                (false, true) => self.held[1] += 1,
                _ => {}
            }
        }
        self.triggers(ctx, false, &mut out);
        if ctx.tick >= self.def.time_limit_seconds * TICK_HZ {
            let winner = match self.def.on_time_up {
                TimeUp::Draw => None,
                TimeUp::Players => Some(0),
                TimeUp::Others => Some(1),
                TimeUp::MostKills => (self.kills[0] != self.kills[1]).then(|| u8::from(self.kills[1] > self.kills[0])),
            };
            let reason = winner.map_or("TIME - A DRAW".to_string(), |w| format!("TIME - {} WIN", side_name(self.def.sides, w)));
            self.end(winner, reason, &mut out);
        }
        // a side of players with nobody left and no way back has lost
        for side in 0..2u8 {
            let seated = ctx.seats.iter().any(|s| s.team == side);
            if seated && ctx.tick > 2 && Self::standing(ctx, side) == 0 && !self.coming_back(ctx, side) {
                let other = 1 - side;
                let reason = format!("{} ARE OUT", side_name(self.def.sides, side));
                self.end(Some(other), reason, &mut out);
            }
        }
        out
    }

    fn on_event(&mut self, event: ModeEvent, ctx: &ModeContext) -> Vec<ModeAction> {
        if let ModeEvent::BotKilled { victim, victim_team, is_seat } = event {
            self.kills[usize::from(victim_team == 0)] += 1;
            let side = victim_team as usize & 1;
            if is_seat && self.def.respawn_seconds > 0 && (self.def.lives == 0 || self.comebacks[side] < self.def.lives) && ctx.seats.get(victim).is_some() {
                self.comebacks[side] += 1;
                self.respawns.push((victim, self.def.respawn_seconds * TICK_HZ));
            }
        }
        Vec::new()
    }

    fn objectives(&self, ctx: &ModeContext) -> Vec<ModeObjective> {
        if let Some((pos, radius)) = self.zone_at(ctx.extents) {
            return vec![ModeObjective { label: "HOLD ZONE".into(), pos, radius, team: None, progress: 0.0 }];
        }
        // no ring: bots go for each other's side, which the runner's brains find for themselves
        Vec::new()
    }

    fn hud(&self, ctx: &ModeContext) -> ModeHudState {
        let left = (self.def.time_limit_seconds * TICK_HZ).saturating_sub(ctx.tick) / TICK_HZ;
        let mut banner = format!("{}   {}:{:02}", self.def.name, left / 60, left % 60);
        match self.def.sides {
            Sides::Teams => banner += &format!("   DOWNED {} - {}", self.kills[0], self.kills[1]),
            Sides::Coop => banner += &format!("   ENEMIES {}", Self::standing(ctx, 1)),
        }
        if !self.def.zones.is_empty() {
            banner += &format!("   HELD {}s - {}s", self.held[0] / TICK_HZ, self.held[1] / TICK_HZ);
        }
        if self.def.lives > 0 {
            banner += &format!("   LIVES {}", self.def.lives.saturating_sub(self.comebacks[0]));
        }
        ModeHudState {
            title: self.def.name.clone(),
            phase: "FIGHTING".into(),
            wave_or_round: 1,
            timer_secs: Some(left as f32),
            team_scores: vec![(0, self.kills[0] as i32), (1, self.kills[1] as i32)],
            objectives: self.objectives(ctx),
            banner: Some(banner),
        }
    }

    fn respawn_in(&self, slot: usize) -> Option<u32> {
        self.respawns.iter().find(|t| t.0 == slot).map(|t| t.1)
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

    /// Every starting point plays to a result with bots only, spawns what it says it will, and plays the same twice.
    #[test]
    fn the_templates_play_to_a_result() {
        for (label, def) in pixbots_build::custommode::templates() {
            let text = pixbots_build::custommode::write(&def);
            let run = || {
                let (plugin, rules) = crate::plugin_for("custom:t", &text, &Default::default()).unwrap();
                let seats = solo_seats_for(plugin.as_ref(), None, BotSkill::Normal);
                assert_eq!(seats.len(), def.seats as usize);
                let mut r = ModeRunner::with_rules(plugin, seats, 11, rules);
                let limit = (def.time_limit_seconds + 2) * TICK_HZ;
                let mut ticks = 0;
                while r.outcome.is_none() && ticks < limit {
                    r.step_solo_autopilot();
                    ticks += 1;
                }
                (ticks, r.outcome.clone(), r.world.state_hash(), r.world.mechs().len(), r.announcements.len())
            };
            let a = run();
            println!("{label}: {}s, {:?}, {} bots, {} lines", a.0 / TICK_HZ, a.1.as_ref().map(|o| &o.reason), a.3, a.4);
            assert!(a.1.is_some(), "{label} never ended");
            assert_eq!(a, run(), "{label} is not repeatable");
        }
    }

    #[test]
    fn a_mode_that_floods_the_table_stops_at_its_limits() {
        let tank = Action::Vehicle { side: 1, kind: Machine::Tank, place: Place::Edges };
        let bots = Action::Spawn { side: 1, count: 16, skill: Skill::Novice, place: Place::Edges };
        let mut def = pixbots_build::custommode::templates().swap_remove(0).1;
        let flood = |then: Vec<Action>| pixbots_build::custommode::Trigger { when: When::EverySeconds(5), times: 0, then };
        def.triggers = (0..40).map(|_| flood(vec![tank.clone(); 8])).chain([flood(vec![bots; 8])]).collect();
        let (plugin, rules) = crate::plugin_for("custom:t", &serde_json::to_string(&def).unwrap(), &Default::default()).unwrap();
        let seats = solo_seats_for(plugin.as_ref(), None, BotSkill::Normal);
        let mut r = ModeRunner::with_rules(plugin, seats, 11, rules);
        for _ in 0..11 * TICK_HZ {
            r.step_solo_autopilot();
        }
        let (vehicles, bots) = (r.world.vehicles().len(), r.world.mechs().len());
        assert!((1..=crate::runner::MOST_VEHICLES).contains(&vehicles) && bots <= 64, "{vehicles} vehicles, {bots} bots");
        assert!(r.world.vehicles().iter().filter(|v| v.alive).count() <= crate::runner::MOST_STANDING_VEHICLES);
    }

    /// A damaged mode file is refused, or it plays.
    #[test]
    fn a_damaged_mode_is_refused_or_plays() {
        use crate::mangle::mangled;
        let whole: Vec<serde_json::Value> =
            pixbots_build::custommode::templates().iter().map(|(_, d)| serde_json::from_str(&pixbots_build::custommode::write(d)).unwrap()).collect();
        let words = ["", "x", "city", "teams", "coop", "players", "next_zone", "start", "centre", "../../x"];
        let (mut seed, mut played) = (29u64, 0);
        for n in 0..400 {
            let text = mangled(&whole[n % whole.len()], &words, &mut seed).to_string();
            let Ok((plugin, rules)) = crate::plugin_for("custom:t", &text, &Default::default()) else { continue };
            played += 1;
            let seats = solo_seats_for(plugin.as_ref(), None, BotSkill::Normal);
            let mut r = ModeRunner::with_rules(plugin, seats, n as u64, rules);
            for _ in 0..6 * TICK_HZ {
                r.step_solo_autopilot();
            }
        }
        assert!(played > 40, "only {played} damaged modes were still played");
    }
}
