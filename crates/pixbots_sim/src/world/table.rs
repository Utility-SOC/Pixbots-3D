//! The table itself: terrain, hazards, ground, vents, and the damage they do.

use super::*;

impl World {
    /// Make the next wave's vents start their first warning after this many seconds (screenshots).
    pub fn set_vent_delay(&mut self, secs: f32) {
        self.vent_first = Some(secs);
    }

    /// Turn the oil slicks and unexploded ordnance on (the game does).
    pub fn set_ground_enabled(&mut self, on: bool) {
        self.ground_enabled = on;
        if !on {
            self.ground = crate::ground::Ground::default();
        }
    }

    /// Slicks and shells, one tick: a bot beside a shell lights it, a burning slick hurts and ignites whoever stands in it, and a shell that goes off
    /// hurts everything in its blast (less toward the edge) and lights its neighbours.
    pub(super) fn step_ground(&mut self) {
        if self.ground.is_empty() {
            return;
        }
        if self.director.phase != Phase::Fighting {
            self.ground = crate::ground::Ground::default();
            return;
        }
        if self.tick.is_multiple_of(15) && !self.ground.ordnance.is_empty() {
            for j in 0..self.mechs.len() {
                let m = self.mechs[j];
                if !m.dead && m.kind != SWARM_KIND {
                    self.ground.walked_on([m.pos[0], m.pos[2]]);
                }
            }
        }
        let (blasts, ticks) = self.ground.step(DT);
        for si in ticks {
            let at = self.ground.slicks[si].pos;
            for j in 0..self.mechs.len() {
                let m = self.mechs[j];
                if m.dead || m.kind == SWARM_KIND || (m.pos[0] - at[0]).dhypot(m.pos[2] - at[1]) > crate::ground::SLICK_RADIUS {
                    continue;
                }
                let hp = self.bodies[j].as_ref().map_or(0.0, |b| b.max_hp());
                let amount = hp * crate::ground::BURN_TICK_SHARE;
                self.bite(j, amount);
                if self.status_enabled {
                    self.give_status(j, crate::status::FIRE, 120.0, None);
                }
            }
        }
        for oi in blasts {
            let at = self.ground.ordnance[oi].pos;
            self.blasts.push(Blast { pos: [at[0], 0.0, at[1]], radius: crate::ground::BLAST_RADIUS, kind: WeaponKind::Explosive });
            for j in 0..self.mechs.len() {
                let m = self.mechs[j];
                let d = (m.pos[0] - at[0]).dhypot(m.pos[2] - at[1]);
                if m.dead || m.kind == SWARM_KIND || d > crate::ground::BLAST_RADIUS {
                    continue;
                }
                let hp = self.bodies[j].as_ref().map_or(0.0, |b| b.max_hp());
                let amount = hp * crate::ground::BLAST_SHARE * (1.0 - 0.6 * d / crate::ground::BLAST_RADIUS);
                self.bite(j, amount);
            }
            self.ground.explosion_near(at, crate::ground::BLAST_RADIUS);
        }
    }

    /// Turn the ground vents on (the game does).
    pub fn set_vents_enabled(&mut self, on: bool) {
        self.vents_enabled = on;
        if !on {
            self.vent_state = crate::vents::Vents::default();
        }
    }

    /// Vents, one tick: they count down, and an eruption hurts every living bot in its circle (a share of the body's hit points, with the vent's status).
    pub(super) fn step_vents(&mut self) {
        if self.vent_state.is_empty() {
            return;
        }
        if self.director.phase != Phase::Fighting {
            self.vent_state.list.clear();
            return;
        }
        let erupted = self.vent_state.step(DT, self.rng.stream("vent"));
        for vi in erupted {
            let v = self.vent_state.list[vi];
            for j in 0..self.mechs.len() {
                let m = self.mechs[j];
                if m.dead || m.kind == SWARM_KIND || (m.pos[0] - v.pos[0]).dhypot(m.pos[2] - v.pos[1]) > v.kind.radius() {
                    continue;
                }
                let hp = self.bodies[j].as_ref().map_or(0.0, |b| b.max_hp());
                let amount = hp * v.kind.damage_share();
                self.bite(j, amount);
                if self.status_enabled {
                    match v.kind {
                        crate::vents::VentKind::Lava => self.give_status(j, crate::status::FIRE, 120.0, None),
                        crate::vents::VentKind::Geyser => self.give_status(j, crate::status::SCALD, 0.0, None),
                    }
                }
            }
        }
    }

    /// Keep every bot's centre this far (metres at scale 1) inside the table edge. The game turns it on; benches and tests leave it at 0.
    pub fn set_edge_margin(&mut self, metres: f32) {
        self.edge_margin = metres.max(0.0);
    }

    pub fn set_terrain_budget(&mut self, b: crate::terrain::Budget) {
        self.terrain_budget = b;
    }

    pub fn terrain_budget(&self) -> crate::terrain::Budget {
        self.terrain_budget
    }

    pub fn set_terrain(&mut self, pieces: Vec<Piece>) {
        self.terrain = Terrain { pieces: pieces.clone(), generation: self.terrain.generation + 1 };
        self.terrain_pristine = pieces;
        self.terrain_active = self.terrain.pieces.iter().any(|p| p.class != TerrainClass::Blocker);
        self.rebuild_terrain_boxes();
    }

    /// Let the table change with the waves (the game turns this on; benches and tests leave it off, so their hashes do not move). `current`
    /// is the family already on the table (from `--terrain` or the default), `nests` as for `--nests`. Takes effect at the next wave start.
    pub fn set_table_plan(&mut self, plan: Option<crate::recipes::TablePlan>, current: crate::recipes::Family, nests: usize) {
        self.table_plan = plan;
        self.table_family = current;
        self.table_nests = nests;
    }

    /// Play on `family` whatever the plan says (a tournament's specialist table), or go back to the plan with `None`; applied at once.
    pub fn set_table_override(&mut self, family: Option<crate::recipes::Family>) {
        self.table_override = family;
        self.apply_table();
    }

    /// The family on the table now.
    pub fn table_family(&self) -> crate::recipes::Family {
        self.table_family
    }

    /// Lay the table the override or the plan asks for, if it is not the one down already, and move anyone standing where a new piece is.
    pub(crate) fn apply_table(&mut self) {
        let want = match (self.table_override, &self.table_plan) {
            (Some(f), _) => f,
            (None, Some(p)) => p.family_at(self.director.wave),
            // no plan: nothing to lay, unless the arena's larger table is still down (then the run's own comes back, plain)
            (None, None) if self.layout != self.base_layout => crate::recipes::Family::Mat,
            (None, None) => return,
        };
        // the Mythic arena is a larger table (two pushed together, twice as long); every other table is the run's own
        let want_layout = if want == crate::recipes::Family::Arena {
            crate::map::MapLayout::grid(ARENA_TABLES.0, ARENA_TABLES.1)
        } else if self.carrier_mode {
            crate::map::MapLayout::grid(2, 3)
        } else {
            self.base_layout.clone()
        };
        if want == self.table_family && want_layout == self.layout {
            return;
        }
        if want_layout != self.layout {
            self.layout = want_layout;
            // anyone off the new table (it shrank back) is brought onto it before they are moved clear of the pieces
            for m in self.mechs.iter_mut() {
                let c = self.layout.clamp(m.pos[0], m.pos[2]);
                (m.pos[0], m.pos[2]) = (c[0], c[1]);
            }
            for d in self.drones.iter_mut() {
                let c = self.layout.clamp(d.pos[0], d.pos[2]);
                (d.pos[0], d.pos[2]) = (c[0], c[1]);
            }
            let c = self.layout.clamp(self.spawn[0], self.spawn[2]);
            (self.spawn[0], self.spawn[2]) = (c[0], c[1]);
        }
        let seed = self.rng.stream("table").next_u64();
        let pieces = crate::recipes::build_with(want, &self.layout, seed, self.table_nests, &self.terrain_budget);
        self.set_terrain(pieces);
        self.table_family = want;
        let nav = &self.nav;
        for m in self.mechs.iter_mut().filter(|m| !m.dead) {
            if let Some(o) = nav.nearest_open(m.pos[0], m.pos[2], 60) {
                (m.pos[0], m.pos[2]) = (o[0], o[1]);
            }
        }
        for d in self.drones.iter_mut() {
            if let Some(o) = nav.nearest_open(d.pos[0], d.pos[2], 60) {
                (d.pos[0], d.pos[2]) = (o[0], o[1]);
            }
        }
        if let Some(o) = nav.nearest_open(self.spawn[0], self.spawn[2], 60) {
            (self.spawn[0], self.spawn[2]) = (o[0], o[1]);
        }
    }

    pub fn terrain(&self) -> &Terrain {
        &self.terrain
    }

    pub(super) fn rebuild_terrain_boxes(&mut self) {
        self.pillars = self.terrain.shot_boxes();
        self.solid = self.terrain.solid_boxes();
        self.floors = self.terrain.floor_boxes();
        self.water = self.terrain.water_boxes();
        self.nav = NavGrid::build(&self.layout, &self.terrain);
        self.nav_field = NavField::default();
    }

    /// Hazard burns, swarm contact bites and nest spawns (only on tables that have non-plain terrain).
    pub(super) fn step_terrain(&mut self) {
        // hazards: damage over time to one cube every quarter second
        for j in 0..self.mechs.len() {
            if self.mechs[j].dead || self.mechs[j].kind == SWARM_KIND || j >= self.hazard_acc.len() {
                continue;
            }
            let dps = self.terrain.hazard_dps_at(self.mechs[j].pos[0], self.mechs[j].pos[2]);
            if dps <= 0.0 {
                self.hazard_acc[j] = 0.0;
                continue;
            }
            self.hazard_acc[j] += dps * DT;
            if self.tick % 15 == (j as u32) % 15 {
                let amount = std::mem::take(&mut self.hazard_acc[j]);
                self.bite(j, amount);
            }
        }
        if self.director.phase != Phase::Fighting {
            return;
        }
        // swarm bots bite what they touch
        let n = self.mechs.len();
        for s in 0..n {
            if self.mechs[s].kind != SWARM_KIND || self.mechs[s].dead || self.tick % 20 != (s as u32) % 20 {
                continue;
            }
            for t in 0..n {
                let (a, b) = (self.mechs[s], self.mechs[t]);
                if t == s || b.dead || b.team == a.team {
                    continue;
                }
                if (a.pos[0] - b.pos[0]).dhypot(a.pos[2] - b.pos[2]) < a.radius() + b.radius() + 3.0 * a.s() {
                    self.bite(t, SWARM_BITE);
                }
            }
        }
        // nests release swarm bots
        let swarm_alive = self.mechs.iter().filter(|m| m.kind == SWARM_KIND && !m.dead).count();
        let mechs = &self.mechs;
        let near = |c: [f32; 2]| mechs.iter().filter(|m| m.kind == SWARM_KIND && !m.dead && (m.pos[0] - c[0]).dhypot(m.pos[2] - c[1]) < 60.0).count();
        let spawns = self.terrain.step_spawners_with(DT, swarm_alive, &near, self.rng.stream("nest"), &self.terrain_budget);
        for at in spawns {
            let spec = swarm_spec();
            let p = self.mechs[0].pos;
            let yaw = (p[0] - at[0]).datan2(at[2] - p[2]);
            self.add_bot(1, at, yaw, &spec, vec![], SWARM_MOBILITY, Some(SWARM_AI), SWARM_KIND);
            self.last_seq.push(0);
        }
    }

    /// Damage from the table itself (a hazard, a vent, a shell on the ground) or a swarm bite: armour and shield first, then one living cube
    /// (chosen from the tick and the bot, deterministic). What one cube cannot hold goes on into its neighbours instead of being lost: a shell
    /// that should take a fifth of a bot used to take a single cube (2026-12-24).
    pub(super) fn bite(&mut self, j: usize, amount: f32) {
        let through = self.strike(j, amount);
        if j == 0 {
            self.tel.taken_env += through; // the table's doing, not an enemy's: the War Room must not learn from it
        }
    }

    /// `amount` of damage to one living cube of bot `j` and on into its neighbours, after armour and shield. Returns what got through.
    pub(super) fn strike(&mut self, j: usize, amount: f32) -> f32 {
        let Some(living) = self.bodies[j].as_ref().map(|b| b.living()) else { return 0.0 };
        if living.is_empty() || amount <= 0.0 {
            return 0.0;
        }
        let was = std::mem::replace(&mut self.soak_unsmoked, true); // smoke spoils a gunner's aim, not a lava pool's
        let through = self.soak(j, amount);
        self.soak_unsmoked = was;
        if through <= 0.0 {
            return 0.0;
        }
        // a cube whose loss would kill (the core, the neck the cockpit hangs from) is the last to go, so a small bite never kills a bot that
        // is nearly whole
        let first = (self.tick as usize * 7 + j * 13) % living.len();
        let spared = |&i: &usize| self.bodies[j].as_ref().is_some_and(|b| !b.would_die(i, through));
        let pick = living[first..].iter().chain(&living[..first]).copied().find(spared).unwrap_or(living[first]);
        let pos = self.mechs[j].pos;
        let dm = self.bodies[j].as_mut().map(|b| b.damage(pick, through)).unwrap_or_default();
        let over = through - dm.dealt;
        self.after_damage(j, pos, dm, false);
        self.spill_from(j, pick, over, pos, true);
        through
    }

    /// Where (as a fraction of the segment) a shot first crosses the table edge below the wall's height, if it does.
    pub(super) fn table_wall_hit(&self, p0: [f32; 3], p1: [f32; 3]) -> Option<f32> {
        if self.layout.contains(p1[0], p1[2]) || p0[1].min(p1[1]) > crate::map::TABLE_WALL_HEIGHT {
            return None;
        }
        let (mut lo, mut hi) = (0.0f32, 1.0f32);
        for _ in 0..8 {
            let mid = (lo + hi) * 0.5;
            if self.layout.contains(p0[0] + (p1[0] - p0[0]) * mid, p0[2] + (p1[2] - p0[2]) * mid) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        Some(hi)
    }
}
