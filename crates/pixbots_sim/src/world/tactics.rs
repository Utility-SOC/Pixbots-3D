//! How AI bots decide: what they see, where they walk, cover, flanking, squads and orders.

use super::*;

/// What the AI bots know and intend, by bot.
pub(super) struct Tactics {
    pub(super) params: Vec<Option<AiParams>>,
    pub(super) seq: Vec<u32>,
    pub(super) noise: Vec<(f32, f32)>,
    /// The smart enemy AI (sight, memory, search): off in benches and tests, on in the game.
    pub(super) smart: bool,
    pub(super) wary: Vec<bool>,
    pub(super) minds: Vec<crate::brain::Mind>,
    /// The tick each bot last fired (0 = never), for enemies that hear it.
    pub(super) last_fire: Vec<u32>,
    /// Flow fields toward where enemies are heading, shared between bots going to the same place: (cell goal, tick made, field).
    pub(super) goal_fields: Vec<((i32, i32), bool, u32, crate::terrain::NavField)>,
    /// Each bot's cover (`cover_command`): the spot it holds behind a piece, and the tick it next looks for one.
    pub(super) cover: Vec<(Option<[f32; 2]>, u32)>,
    /// Cover and peek is a game system (`--cover`, on in the game, off in the benches so their records hold).
    pub(super) cover_enabled: bool,
    /// Each enemy bot's squad and its place in it (from the wave plan), for squad tactics. Not hashed.
    pub(super) squad_of: Vec<Option<(u8, u8)>>,
    pub(super) squad_stance: Vec<Option<pixbots_director::plan::SquadTactic>>,
    pub(super) squad_anchor: Vec<[f32; 2]>,
    /// Bots stop backing away once their target is closer than this share of their preferred range (0: the old endless retreat; the game sets 0.5).
    pub(super) retreat_floor: f32,
    /// Ticks a bot still waits before it moves (a synchronized strike's late starters), by mech index.
    pub(super) hold: Vec<u32>,
}

impl Tactics {
    pub(super) fn new(players: usize) -> Self {
        Self {
            params: vec![None; players],
            seq: vec![0; players],
            noise: vec![(0.0, 0.0); players],
            smart: false,
            wary: vec![false; players],
            minds: vec![crate::brain::Mind::default(); players],
            last_fire: vec![0; players],
            goal_fields: Vec::new(),
            cover: Vec::new(),
            cover_enabled: false,
            squad_of: Vec::new(),
            squad_stance: Vec::new(),
            squad_anchor: Vec::new(),
            retreat_floor: 0.0,
            hold: Vec::new(),
        }
    }
}

impl World {
    /// The gentler start (on in the game): see `gentle_ai`.
    pub fn set_gentle_start(&mut self, on: bool) {
        self.waves.gentle_start = on;
    }

    /// An enemy's AI as spawned on `wave`: with the gentler start, it strafes at 30% on wave 1 rising to full by wave 11, and changes side
    /// at irregular moments (the user, 2026-11-29: the first waves' bots dodged too much, and predictably).
    pub fn gentle_ai(&self, mut ai: AiParams, wave: u32) -> AiParams {
        if self.waves.gentle_start {
            ai.strafe *= gentle_strafe(wave);
            ai.irregular = true;
        }
        ai
    }

    pub fn set_cover_enabled(&mut self, on: bool) {
        self.tactics.cover_enabled = on;
    }

    /// The bots as the enemies see them: while a decoy stands, the player seems to be where it is (they chase and shoot the decoy).
    pub(super) fn ai_view(&self) -> std::borrow::Cow<'_, [MechState]> {
        match self.gadgets.decoy {
            Some((at, _)) if !self.mechs.is_empty() => {
                let mut v = self.mechs.clone();
                v[0].pos = at;
                v[0].vel = [0.0, 0.0];
                std::borrow::Cow::Owned(v)
            }
            _ => std::borrow::Cow::Borrowed(&self.mechs),
        }
    }

    /// Whether walking straight from `a` to `b` (x, z) runs into a piece: something solid at shin height (a low wall counts), or deep water underfoot (it is
    /// flat, so a sight line crosses it, but no walker can).
    fn walk_blocked(&self, a: [f32; 2], b: [f32; 2]) -> bool {
        env_hit([a[0], 2.0, a[1]], [b[0], 2.0, b[1]], &self.table.solid).is_some()
            || (!self.table.water.is_empty() && env_hit([a[0], 0.2, a[1]], [b[0], 0.2, b[1]], &self.table.water).is_some())
    }

    /// Where a bot should walk when the straight line to its target is blocked by a piece: the flow field's step, else None.
    pub(super) fn nav_dir_for(&mut self, i: usize) -> Option<[f32; 2]> {
        if !self.table.active && self.table.solid.len() < 2 {
            return None;
        }
        let ti = crate::ai::nearest_enemy(&self.mechs, i)?;
        let (m, t) = (self.mechs[i], self.mechs[ti]);
        if !self.table.floors.is_empty() && m.pos[1] > 0.5 {
            // up on a roof (the arena): the route map is for the table, and the building under it is no wall: it fights from up here
            return None;
        }
        let blocked = self.walk_blocked([m.pos[0], m.pos[2]], [t.pos[0], t.pos[2]]);
        if !blocked {
            return None;
        }
        self.table.nav_field.dir_at(m.pos[0], m.pos[2]).or_else(|| self.table.nav.way_out(m.pos[0], m.pos[2]))
    }

    /// Whether a piece of the table blocks the chest-high line between two bots (for benches and debugging).
    pub fn sight_blocked(&self, a: usize, b: usize) -> bool {
        let (m, t) = (self.mechs[a], self.mechs[b]);
        env_hit([m.pos[0], 8.0, m.pos[2]], [t.pos[0], 8.0, t.pos[2]], &self.table.solid).is_some()
    }

    /// Turn the smart enemy AI on (sight lines, memory, search): the game does; benches and tests leave it off.
    pub fn set_ai_smart(&mut self, on: bool) {
        self.tactics.smart = on;
    }

    /// What an enemy bot is doing in its head (for tests and the debug view).
    pub fn mind_of(&self, i: usize) -> crate::brain::Mind {
        self.tactics.minds.get(i).copied().unwrap_or_default()
    }

    /// Every enemy bot looks and listens, updates what it knows, and tells its squad.
    pub(super) fn update_minds(&mut self) {
        let n = self.mechs.len();
        let he = self.table.layout.half_extents();
        let (xmax, zmax) = (he[0] * 0.8, he[1] * 0.8);
        for i in 0..n {
            if self.tactics.params[i].is_none() || self.mechs[i].dead {
                continue;
            }
            let at = [self.mechs[i].pos[0], self.mechs[i].pos[2]];
            if self.tactics.minds[i].last_seen.is_none()
                && self.tactics.minds[i].age == 0
                && self.tactics.minds[i].mode == crate::brain::Mode::Patrol
                && self.tick <= self.waves.tel_start + 2
            {
                // a fresh wave knows roughly where the player is
                if let Some(t) = crate::ai::nearest_enemy_any(&self.mechs, i) {
                    self.tactics.minds[i] = crate::brain::Mind::briefed([self.mechs[t].pos[0], self.mechs[t].pos[2]]);
                }
            }
            let noticed = if i == 0 {
                // the benches' autopilot stands in for a player, who sees the whole table on screen: it notices the nearest foe a player could see
                // (a cloak still hides beyond its range), with no sight lines, memory or search. With enemy sight rules it searched in circles
                // 12 m from a smoked enemy that was shooting it, and two waves in three timed out (2026-12-15).
                crate::ai::nearest_enemy(&self.mechs, i).map(|j| (j, true, [self.mechs[j].pos[0], self.mechs[j].pos[2]]))
            } else {
                crate::brain::notice(&self.mechs, i, &self.table.solid, &self.tactics.last_fire, self.tick)
                    .map(|(j, seen)| (j, seen, [self.mechs[j].pos[0], self.mechs[j].pos[2]]))
            };
            let r = self.rng.stream("patrol");
            let (a, b) = (r.next_f32(), r.next_f32());
            self.tactics.minds[i].update(at, noticed, || [(a - 0.5) * 2.0 * xmax, (b - 0.5) * 2.0 * zmax]);
        }
        // the radio: whoever sees the enemy tells the rest of its team, a moment late
        for i in 0..n {
            if self.tactics.params[i].is_none() || self.mechs[i].dead || self.tactics.minds[i].mode != crate::brain::Mode::Fight {
                continue;
            }
            let Some(ls) = self.tactics.minds[i].last_seen else { continue };
            for j in 0..n {
                if j != i
                    && self.tactics.params[j].is_some()
                    && !self.mechs[j].dead
                    && self.mechs[j].team == self.mechs[i].team
                    && self.tactics.minds[j].mode != crate::brain::Mode::Fight
                    && self.tactics.minds[j].age > crate::brain::RADIO_DELAY
                {
                    self.tactics.minds[j].last_seen = Some(ls);
                    self.tactics.minds[j].age = crate::brain::RADIO_DELAY;
                    self.tactics.minds[j].searched = 0;
                    self.tactics.minds[j].waypoint = None;
                    self.tactics.minds[j].mode = crate::brain::Mode::Chase;
                }
            }
        }
    }

    /// A bot's stance (docs/AI_DISCUSSION.md, the user: every role with three tactics, aggressive, cautious and defensive; enemies use cover and
    /// peek): a close-range fighter rushes in and never looks for cover; a long-range one holds cover; the rest are cautious, and turn
    /// defensive once hurt below half.
    pub fn stance_of(p: &AiParams, integrity: f32) -> Stance {
        if p.preferred_range <= AGGRESSIVE_RANGE {
            Stance::Aggressive
        } else if p.preferred_range >= DEFENSIVE_RANGE || integrity < 0.5 {
            Stance::Defensive
        } else {
            Stance::Cautious
        }
    }

    /// The bot of `i`'s squad that pins (its first living member), when the squad still has two or more standing.
    pub(super) fn pinner_of(&self, i: usize) -> Option<usize> {
        let (sq, _) = (*self.tactics.squad_of.get(i)?)?;
        let mut alive: Vec<(u8, usize)> = (1..self.mechs.len())
            .filter(|&j| !self.mechs[j].dead)
            .filter_map(|j| self.tactics.squad_of.get(j).copied().flatten().filter(|(s, _)| *s == sq).map(|(_, place)| (place, j)))
            .collect();
        if alive.len() < 2 {
            return None;
        }
        alive.sort();
        Some(alive[0].1)
    }

    /// A flanker: to a point a quarter turn round the target from its pinner's line (left or right by its place in the squad), at its own
    /// range; once there it fights in the open (None).
    pub(super) fn flank_command(&mut self, i: usize, t: usize, pin: usize, p: &AiParams, noise: (f32, f32)) -> Option<PlayerCommand> {
        let (m, e, k) = (self.mechs[i], self.mechs[t], self.mechs[pin]);
        let (vx, vz) = (k.pos[0] - e.pos[0], k.pos[2] - e.pos[2]);
        let l = vx.dhypot(vz).max(1e-3);
        let side = if self.tactics.squad_of.get(i).copied().flatten().map_or(0, |(_, n)| n) % 2 == 0 { 1.0 } else { -1.0 };
        let r = p.preferred_range.clamp(40.0, 160.0);
        let goal = self.table.layout.clamp(e.pos[0] - vz / l * side * r, e.pos[2] + vx / l * side * r);
        let (dx, dz) = (goal[0] - m.pos[0], goal[1] - m.pos[2]);
        let d = dx.dhypot(dz);
        if d < m.radius() * 3.0 {
            return None;
        }
        let view = self.ai_view();
        Some(crate::ai::command_vs_floor(&view, i, t, p, self.tick, noise, self.tactics.seq[i], Some([dx / d, dz / d]), self.tactics.retreat_floor))
    }

    /// The nearest spot behind a piece that hides bot `i` from bot `t`: a solid piece (not water) at least chest-high, within `COVER_REACH`,
    /// with the spot on its far side from `t` and the line from there to `t` blocked. None on an open table.
    pub fn find_cover(&self, i: usize, t: usize) -> Option<[f32; 2]> {
        let (m, e) = (self.mechs[i], self.mechs[t]);
        let chest = 10.0 * m.s();
        let mut best: Option<(f32, [f32; 2])> = None;
        // only some pieces count (terrain tables): Cover first, then blockers, destructibles last; never spawners or the sea
        let list: Vec<(Pillar, f32)> = if self.table.active {
            self.table.terrain.cover_boxes()
        } else {
            self.table.solid.iter().filter(|b| !self.table.water.contains(b)).map(|b| (*b, 1.0)).collect()
        };
        for (b, like) in list.iter().filter(|(b, _)| b.center[1] + b.half[1] >= chest) {
            let (dx, dz) = (b.center[0] - e.pos[0], b.center[2] - e.pos[2]);
            let l = dx.dhypot(dz).max(1e-3);
            let off = b.half[0].max(b.half[2]) + m.radius() * 1.3 + 1.0;
            let spot = [b.center[0] + dx / l * off, b.center[2] + dz / l * off];
            let d = (spot[0] - m.pos[0]).dhypot(spot[1] - m.pos[2]);
            if d > COVER_REACH || !self.table.layout.contains(spot[0], spot[1]) {
                continue;
            }
            let from = [spot[0], m.pos[1] + chest, spot[1]];
            let to = [e.pos[0], e.pos[1] + 8.0 * e.s(), e.pos[2]];
            if env_hit(from, to, std::slice::from_ref(b)).is_none() {
                continue;
            }
            let score = d * like;
            if best.is_none_or(|(bd, _)| score < bd) {
                best = Some((score, spot));
            }
        }
        best.map(|b| b.1)
    }

    /// A cautious or defensive bot in a fight with a piece to hide behind: it goes there, then hides (aiming, not firing) and peeks out to the
    /// side to fire, in turn. It looks for cover about once a second (staggered), never while rushing in. None: fight in the open.
    fn cover_command(&mut self, i: usize, t: usize, p: &AiParams, noise: (f32, f32)) -> Option<PlayerCommand> {
        let stance = Self::stance_of(p, self.mechs[i].integrity);
        if !self.tactics.cover_enabled || stance == Stance::Aggressive || (!self.table.active && self.table.solid.len() < 2) {
            return None;
        }
        // squad tactics (docs/AI_DISCUSSION.md): in a squad of two or more, its first living bot pins the target from cover while the rest
        // swing round to its flank
        let pinner = self.pinner_of(i);
        if let Some(pin) = pinner.filter(|&k| k != i) {
            if let Some(cmd) = self.flank_command(i, t, pin, p, noise) {
                return Some(cmd);
            }
        }
        if self.tactics.cover.len() <= i {
            self.tactics.cover.resize(i + 1, (None, 0));
        }
        if self.tick >= self.tactics.cover[i].1 {
            self.tactics.cover[i] = (self.find_cover(i, t), self.tick + COVER_EVERY + (i as u32 * 7) % 30);
        }
        let spot = self.tactics.cover[i].0?;
        let m = self.mechs[i];
        let (dx, dz) = (spot[0] - m.pos[0], spot[1] - m.pos[2]);
        let d = dx.dhypot(dz);
        let view = self.ai_view();
        if d > m.radius() * 1.5 {
            // on the way to cover: walk there, still aiming and firing when the shot lines up
            return Some(crate::ai::command_vs_floor(
                &view,
                i,
                t,
                p,
                self.tick,
                noise,
                self.tactics.seq[i],
                Some([dx / d, dz / d]),
                self.tactics.retreat_floor,
            ));
        }
        // a pinner peeks often (it keeps the target busy); a defensive bot hides longer
        let (hide, peek) = if pinner == Some(i) {
            (COVER_HIDE / 2, COVER_PEEK * 3 / 2)
        } else if stance == Stance::Defensive {
            (COVER_HIDE * 3 / 2, COVER_PEEK)
        } else {
            (COVER_HIDE, COVER_PEEK)
        };
        let phase = (self.tick + i as u32 * 37) % (hide + peek);
        if phase < hide {
            // hiding: still, aiming at where the target is, not firing
            let mut cmd = crate::ai::command_vs_floor(&view, i, t, p, self.tick, noise, self.tactics.seq[i], None, self.tactics.retreat_floor);
            cmd.throttle = 0;
            cmd.strafe = 0;
            cmd.buttons &= !(BTN_FIRE_1 | BTN_FIRE_2);
            return Some(cmd);
        }
        // peeking: a step out to the side (alternating), firing
        let e = view[t];
        let (ex, ez) = (e.pos[0] - m.pos[0], e.pos[2] - m.pos[2]);
        let el = ex.dhypot(ez).max(1e-3);
        let side = if (self.tick / (hide + peek) + i as u32).is_multiple_of(2) { 1.0 } else { -1.0 };
        let out = [-ez / el * side, ex / el * side];
        Some(crate::ai::command_vs_floor(&view, i, t, p, self.tick, noise, self.tactics.seq[i], Some(out), self.tactics.retreat_floor))
    }

    /// Unit vector pointing away from the nearest active hazard (mortar telegraph, vortex field, burning slick, lit ordnance), if bot `i` is inside its danger radius.
    pub(super) fn hazard_evade(&self, i: usize) -> Option<[f32; 2]> {
        let m = self.mechs.get(i)?;
        let (x, z) = (m.pos[0], m.pos[2]);
        let mut nearest: Option<(f32, [f32; 2])> = None;
        let mut consider = |cx: f32, cz: f32, r: f32| {
            let (dx, dz) = (x - cx, z - cz);
            let d = dx.dhypot(dz);
            if d < r && nearest.is_none_or(|(best, _)| d < best) {
                let dir = if d > 1e-3 { [dx / d, dz / d] } else { [1.0, 0.0] };
                nearest = Some((d, dir));
            }
        };
        for mt in &self.flying.mortars {
            if mt.owner as usize != i {
                consider(mt.target[0], mt.target[2], 36.0);
            }
        }
        for f in &self.flying.fields {
            if f.owner as usize != i {
                consider(f.pos[0], f.pos[2], f.radius + 6.0);
            }
        }
        for s in &self.table.ground.slicks {
            if s.burning > 0.0 {
                consider(s.pos[0], s.pos[1], 22.0);
            }
        }
        for o in &self.table.ground.ordnance {
            if o.fuse >= 0.0 && !o.exploded {
                consider(o.pos[0], o.pos[1], 34.0);
            }
        }
        nearest.map(|(_, dir)| dir)
    }

    /// One tick of a smart enemy's controller: evade active hazards, fight what it sees, contest capture rings, else walk to where it is heading.
    pub(super) fn smart_command(&mut self, i: usize, p: &AiParams) -> PlayerCommand {
        let mind = self.tactics.minds[i];
        let k = self.jam_blur(i);
        let noise = (self.tactics.noise[i].0 * k, self.tactics.noise[i].1 * k);
        if let Some(evade) = self.hazard_evade(i) {
            if let Some(t) = mind.target.filter(|&t| !self.mechs[t].dead) {
                return crate::ai::command_vs_floor(&self.ai_view(), i, t, p, self.tick, noise, self.tactics.seq[i], Some(evade), self.tactics.retreat_floor);
            }
            let m = self.mechs[i];
            return crate::ai::command_walk(&self.mechs, i, [m.pos[0] + evade[0] * 30.0, m.pos[2] + evade[1] * 30.0], 127, self.tactics.seq[i], Some(evade));
        }
        if let (crate::brain::Mode::Fight, Some(t)) = (mind.mode, mind.target) {
            if !self.mechs[t].dead {
                if i == 0 && self.sight_blocked(i, t) {
                    // the benches' autopilot plays like a player: a target behind cover is walked round to a clear shot, not shot through. Holding
                    // its range, it fired into one cover piece for a minute and the wave timed out (2026-12-15).
                    let tm = self.mechs[t];
                    let nav = self.goal_dir(i, [tm.pos[0], tm.pos[2]]).or_else(|| {
                        let (dx, dz) = (tm.pos[0] - self.mechs[i].pos[0], tm.pos[2] - self.mechs[i].pos[2]);
                        let d = dx.dhypot(dz).max(1e-3);
                        Some([dx / d, dz / d])
                    });
                    let close = AiParams { preferred_range: 6.0, ..*p };
                    return crate::ai::command_vs_floor(&self.ai_view(), i, t, &close, self.tick, noise, self.tactics.seq[i], nav, 0.0);
                }
                use pixbots_director::plan::SquadTactic;
                let stance = self.tactics.squad_stance.get(i).copied().flatten();
                let mut p_eff = *p;
                let mut floor = self.tactics.retreat_floor;
                if !self.armed(i) {
                    // nothing left to shoot with: it walks up to its target (the player's fire shoves then) instead of standing off for ever
                    let close = AiParams { preferred_range: 6.0, ..*p };
                    let tm = self.mechs[t];
                    let nav = self.sight_blocked(i, t).then(|| self.goal_dir(i, [tm.pos[0], tm.pos[2]])).flatten();
                    return crate::ai::command_vs_floor(&self.ai_view(), i, t, &close, self.tick, noise, self.tactics.seq[i], nav, 0.0);
                }
                match stance {
                    Some(SquadTactic::Aggressive) => {
                        p_eff.preferred_range *= 0.6;
                    }
                    Some(SquadTactic::Cautious) => {
                        p_eff.preferred_range *= 1.2;
                        if self.mechs[i].integrity < 0.40 {
                            if let Some(cmd) = self.cover_command(i, t, &p_eff, noise) {
                                return self.adjust_aim_off_hole(i, t, cmd);
                            }
                            floor = 0.0;
                            p_eff.preferred_range = p_eff.preferred_range.max(240.0);
                        } else if let Some(cmd) = self.cover_command(i, t, &p_eff, noise) {
                            return self.adjust_aim_off_hole(i, t, cmd);
                        }
                    }
                    Some(SquadTactic::Defensive) => {
                        let anchor = self
                            .extraction
                            .active
                            .and_then(|e| e.marker)
                            .or_else(|| if self.zones_enabled { self.zone_state.zones.first().map(|z| z.centre) } else { None })
                            .unwrap_or_else(|| self.tactics.squad_anchor.get(i).copied().unwrap_or([self.mechs[i].pos[0], self.mechs[i].pos[2]]));
                        let tm = self.mechs[t];
                        let dist_anchor = (tm.pos[0] - anchor[0]).dhypot(tm.pos[2] - anchor[1]);
                        if dist_anchor > p.preferred_range + 50.0 {
                            let nav = self.goal_dir(i, anchor);
                            return crate::ai::command_walk(&self.mechs, i, anchor, 100, self.tactics.seq[i], nav);
                        }
                        if let Some(cmd) = self.cover_command(i, t, &p_eff, noise) {
                            return self.adjust_aim_off_hole(i, t, cmd);
                        }
                    }
                    None => {
                        if let Some(cmd) = self.cover_command(i, t, p, noise) {
                            return self.adjust_aim_off_hole(i, t, cmd);
                        }
                    }
                }
                let (m, tm) = (self.mechs[i], self.mechs[t]);
                let blocked = (self.table.active || self.table.solid.len() >= 2) && self.walk_blocked([m.pos[0], m.pos[2]], [tm.pos[0], tm.pos[2]]);
                let nav = if blocked { self.goal_dir(i, [tm.pos[0], tm.pos[2]]) } else { None };
                let cmd = crate::ai::command_vs_floor(&self.ai_view(), i, t, &p_eff, self.tick, noise, self.tactics.seq[i], nav, floor);
                return self.adjust_aim_off_hole(i, t, cmd);
            }
        }
        let goal = if self.zones_enabled {
            self.zone_state
                .zones
                .iter()
                .find(|z| z.progress > 0.05)
                .or_else(|| self.zone_state.zones.iter().find(|z| z.owner == crate::zones::ZoneOwner::Neutral))
                .map(|z| z.centre)
                .or_else(|| mind.goal())
        } else {
            mind.goal()
        };
        let Some(goal) = goal else { return PlayerCommand { player: i as u8, seq: self.tactics.seq[i], ..Default::default() } };
        let m = self.mechs[i];
        let wary = self.is_wary(i);
        let hazard_blocked = wary && Self::line_hits_hazard([m.pos[0], m.pos[2]], goal, &self.active_hazard_circles());
        let blocked = hazard_blocked || ((self.table.active || self.table.solid.len() >= 2) && self.walk_blocked([m.pos[0], m.pos[2]], goal));
        let nav = if blocked { self.goal_dir(i, goal) } else { None };
        let hurry = if mind.mode == crate::brain::Mode::Chase { 127 } else { 80 };
        crate::ai::command_walk(&self.mechs, i, goal, hurry, self.tactics.seq[i], nav)
    }

    /// When the bench autopilot (`i == 0`) has shot a hole through a target's centre, steer pitch onto a surviving cube instead of firing through the gap.
    fn adjust_aim_off_hole(&self, i: usize, t: usize, mut cmd: PlayerCommand) -> PlayerCommand {
        if i != 0 || (cmd.buttons & BTN_FIRE_1) == 0 || self.mechs[t].dead {
            return cmd;
        }
        let (m, tm) = (self.mechs[i], self.mechs[t]);
        let bearing = (tm.pos[0] - m.pos[0]).datan2(-(tm.pos[2] - m.pos[2]));
        if crate::vehicle::wrap(bearing - m.aim_yaw).abs() >= 0.15 {
            return cmd;
        }
        let (sy, cy) = m.aim_yaw.dsin_cos();
        let (sp, cp) = m.aim_pitch.dsin_cos();
        if self.ray_body_distance(i, m.eye, [sy * cp, sp, -cy * cp], MAX_CONVERGE).is_some() {
            return cmd;
        }
        for delta in [0.02, -0.02, 0.04, -0.04, 0.06, -0.06, 0.09, -0.09, 0.12, -0.12, 0.16, -0.16] {
            let p = (m.aim_pitch + delta).clamp(-0.45, 0.70);
            let (sp, cp) = p.dsin_cos();
            if self.ray_body_distance(i, m.eye, [sy * cp, sp, -cy * cp], MAX_CONVERGE).is_some() {
                cmd.torso_pitch = ((p - m.aim_pitch) * 1000.0).clamp(-40.0, 40.0) as i16;
                break;
            }
        }
        cmd
    }

    pub fn is_wary(&self, i: usize) -> bool {
        self.tactics.wary.get(i).copied().unwrap_or(false)
    }

    pub fn set_wary(&mut self, i: usize, wary: bool) {
        if let Some(w) = self.tactics.wary.get_mut(i) {
            *w = wary;
        }
    }

    /// Assign a P2.6 squad stance (Aggressive, Cautious, Defensive) and anchor `[x, z]` to bot `i`.
    pub fn set_squad_tactic(&mut self, i: usize, tactic: pixbots_director::plan::SquadTactic, anchor: [f32; 2]) {
        if self.tactics.squad_stance.len() <= i {
            self.tactics.squad_stance.resize(i + 1, None);
        }
        if self.tactics.squad_anchor.len() <= i {
            self.tactics.squad_anchor.resize(i + 1, anchor);
        }
        self.tactics.squad_stance[i] = Some(tactic);
        self.tactics.squad_anchor[i] = anchor;
    }

    /// Active hazard circles `(x, z, radius)` for wary flow-field routing (P2.5): vents warning/bursting, burning slicks, lit ordnance, mortars, and Hazard terrain.
    fn active_hazard_circles(&self) -> Vec<(f32, f32, f32)> {
        let mut out = Vec::new();
        for v in &self.table.vents.list {
            if v.phase != crate::vents::Phase::Idle {
                out.push((v.pos[0], v.pos[1], v.kind.radius() + 6.0));
            }
        }
        for s in &self.table.ground.slicks {
            if s.burning > 0.0 {
                out.push((s.pos[0], s.pos[1], 24.0));
            }
        }
        for o in &self.table.ground.ordnance {
            if o.fuse >= 0.0 && !o.exploded {
                out.push((o.pos[0], o.pos[1], 36.0));
            }
        }
        for mt in &self.flying.mortars {
            out.push((mt.target[0], mt.target[2], 36.0));
        }
        for p in &self.table.terrain.pieces {
            if p.class == crate::terrain::Class::Hazard {
                out.push((p.centre[0], p.centre[2], p.half[0].max(p.half[2]) + 6.0));
            }
        }
        out
    }

    fn line_hits_hazard(a: [f32; 2], b: [f32; 2], hazards: &[(f32, f32, f32)]) -> bool {
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let l2 = dx * dx + dz * dz;
        if l2 < 1e-4 {
            return false;
        }
        hazards.iter().any(|&(hx, hz, r)| {
            let t = (((hx - a[0]) * dx + (hz - a[1]) * dz) / l2).clamp(0.0, 1.0);
            (a[0] + dx * t - hx).dhypot(a[1] + dz * t - hz) <= r
        })
    }

    /// The flow field's step for bot `i` toward `goal`, with fields shared between bots heading for the same cell and renewed every couple of seconds.
    pub(super) fn goal_dir(&mut self, i: usize, goal: [f32; 2]) -> Option<[f32; 2]> {
        let wary = self.is_wary(i);
        let cell = ((goal[0] / 30.0).floor() as i32, (goal[1] / 30.0).floor() as i32);
        let tick = self.tick;
        let ttl = if wary { 30 } else { 120 };
        self.tactics.goal_fields.retain(|g| tick.saturating_sub(g.2) < 120);
        let at = match self.tactics.goal_fields.iter().position(|g| g.0 == cell && g.1 == wary && tick.saturating_sub(g.2) < ttl) {
            Some(k) => k,
            None => {
                if self.tactics.goal_fields.len() >= 8 {
                    self.tactics.goal_fields.remove(0);
                }
                let hazards = if wary { self.active_hazard_circles() } else { Vec::new() };
                let f = self.table.nav.field_to_avoiding(goal[0], goal[1], &hazards);
                self.tactics.goal_fields.push((cell, wary, tick, f));
                self.tactics.goal_fields.len() - 1
            }
        };
        let p = self.mechs[i].pos;
        self.tactics.goal_fields[at].3.dir_at(p[0], p[2]).or_else(|| self.table.nav.way_out(p[0], p[2]))
    }

    /// Refresh the flow field toward the player a few times a second.
    pub(super) fn refresh_nav(&mut self) {
        if self.tick.is_multiple_of(15) && !self.mechs[0].dead && self.director.phase == Phase::Fighting {
            let p = self.mechs[0].pos;
            self.table.nav_field = self.table.nav.field_to(p[0], p[2]);
        }
    }

    /// Carrier mode: a squad bot goes where it was ordered, or to the nearest capture circle on its own. Laid over what its AI wanted, smart or plain
    /// (the smart AI used to skip this, so in the real game orders did nothing; 2026-12-24).
    pub(super) fn squad_steer(&mut self, i: usize, cmd: &mut PlayerCommand) {
        if !self.rts.mode || i == 0 || self.rts.pilot == Some(RtsPilot::Mech(i)) {
            return;
        }
        let mpos = self.mechs[i].pos;
        let order_idx = self.rts.squad_orders.iter().position(|o| o.mech == i);
        let mut order = order_idx.map(|oi| self.rts.squad_orders[oi]);
        let circle = self
            .rts
            .circles
            .iter()
            .filter(|c| !c.water)
            .min_by(|a, b| {
                let da = (a.pos[0] - mpos[0]).dhypot(a.pos[1] - mpos[2]);
                let db = (b.pos[0] - mpos[0]).dhypot(b.pos[1] - mpos[2]);
                da.total_cmp(&db)
            })
            .map(|c| (c.pos, world_vehicles::RTS_CIRCLE_RADIUS * 0.4));
        // resolve target order if present
        let mut target_goal: Option<([f32; 2], f32)> = None;
        if let (Some(oi), Some(o)) = (order_idx, order) {
            if let Some(t) = o.target {
                let resolved = match t {
                    crate::vehicle::RtsTarget::Vehicle(vid) => self.vehicles.iter().find(|v| v.id == vid && v.alive).map(|v| [v.pos[0], v.pos[2]]),
                    crate::vehicle::RtsTarget::Mech(mi) => self.mechs.get(mi).filter(|m| !m.dead).map(|m| [m.pos[0], m.pos[2]]),
                };
                if let Some(tp) = resolved {
                    target_goal = Some((tp, 45.0));
                    let dx = tp[0] - mpos[0];
                    let dz = tp[1] - mpos[2];
                    let want = dx.datan2(-dz);
                    let diff = (want - self.mechs[i].aim_yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                    cmd.torso_turn = (diff * 1000.0).clamp(i16::MIN as f32, i16::MAX as f32) as i16;
                    cmd.buttons |= crate::command::BTN_FIRE_1;
                } else {
                    self.rts.squad_orders.remove(oi);
                    order = None;
                }
            }
        }
        // the player's order comes before the circles; on an attack-move the bot's own head takes over while a foe is near
        let fighting =
            order.is_some_and(|o| o.attack) && self.mechs.iter().any(|m| m.team != 0 && !m.dead && (m.pos[0] - mpos[0]).dhypot(m.pos[2] - mpos[2]) < 150.0);
        let goal = if target_goal.is_some() {
            target_goal
        } else {
            match order {
                Some(o) if self.mechs[i].team == 0 => (!fighting).then_some((o.pos, 15.0)),
                _ => circle,
            }
        };
        if let Some((at, near)) = goal {
            if order.is_some() {
                cmd.strafe = 0; // the order is the way to go: no weaving off it
            }
            let (dx, dz) = (at[0] - mpos[0], at[1] - mpos[2]);
            let dist = dx.dhypot(dz);
            if order.is_some() && dist <= near {
                if let (Some(oi), Some(o)) = (order_idx, order) {
                    if let Some((a, b)) = o.patrol {
                        self.rts.squad_orders[oi].patrol = Some((b, a));
                        self.rts.squad_orders[oi].pos = a;
                    }
                }
                cmd.throttle = 0;
            }
            if dist > near {
                // round what stands in the way, not into it
                let dir = self.goal_dir(i, at).unwrap_or([dx / dist.max(1e-3), dz / dist.max(1e-3)]);
                let want = dir[0].datan2(-dir[1]);
                let diff = (want - self.mechs[i].leg_yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                cmd.leg_turn = (diff.clamp(-1.0, 1.0) * 127.0) as i8;
                cmd.throttle = if diff.abs() < 0.8 { 127 } else { 40 };
            }
        }
    }
}
