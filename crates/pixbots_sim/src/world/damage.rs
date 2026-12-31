//! What a hit does: damage and its spread, blasts, lightning, vortexes, statuses and healing.

use super::*;

/// Elemental statuses and damage over time, by bot.
#[derive(Default)]
pub(super) struct Statuses {
    /// Elemental statuses per bot (empty and unused unless `set_status_enabled`), and damage over time waiting for the next 10 Hz pulse.
    pub(super) enabled: bool,
    pub(super) of: Vec<crate::status::Status>,
    /// What each bot's guard tiles cut (set from the build; index = bot).
    pub(super) resists: Vec<crate::status::Resists>,
    pub(super) dot: Vec<f32>,
    /// Whose burn or poison is on each bot, and which element (for the War Room's learning only, never hashed).
    pub(super) dot_by: Vec<Option<(usize, u8)>>,
}

impl World {
    /// Count damage at the moment it is dealt: what the player dealt by weapon (and credit for the last hit on each bot), what the player took and
    /// from whom. Plain additions, no random draws, never hashed.
    pub(super) fn note_damage(&mut self, owner: usize, target: usize, style: u8, amount: f32) {
        // Reactive Plating: a hit from close by is answered (queued; it lands after the tick)
        if target == 0 && amount > 0.0 {
            if let (Some(share), Some(a), Some(me)) = (self.tiles.reactive, self.mechs.get(owner).copied(), self.mechs.first().copied()) {
                if owner != 0 && !a.dead && a.team != me.team && (a.pos[0] - me.pos[0]).dhypot(a.pos[2] - me.pos[2]) <= REACTIVE_RANGE * me.s() + a.radius() {
                    self.tiles.reactive_queue.push((owner, amount * share));
                }
            }
        }
        if target == 0 && owner >= 1 {
            self.events.taken.push((owner.min(255) as u8, style, amount));
        }
        self.credit_damage(owner, target, style, amount);
    }

    /// Count damage for the wave's telemetry (what the War Room learns from).
    fn credit_damage(&mut self, owner: usize, target: usize, style: u8, amount: f32) {
        if owner == 0 && target >= 1 {
            let style = style.min(pixbots_director::STYLE_KEYS as u8 - 1);
            self.waves.tel.dmg_by_weapon[style as usize] += amount;
            if let Some(r) = self.waves.tel.enemies.get_mut(target - 1) {
                r.last_hit = style;
            }
        } else if target == 0 && owner >= 1 {
            self.waves.tel.taken += amount;
            if let Some(r) = self.waves.tel.enemies.get_mut(owner - 1) {
                r.dealt += amount;
            }
            if let Some(&(_, m)) = self.bosses.moves.iter().find(|b| b.0 == owner) {
                self.waves.tel.boss_moves[m as usize].0 += amount;
            } else if self.bosses.summoned.contains(&owner) {
                self.waves.tel.boss_moves[crate::boss::Move::Summon as usize].0 += amount;
            }
        }
    }

    /// Cap the player's damage at `DAMAGE_CAP` times what the enemies are scaled to soak (only bites once their scaling has topped out).
    /// Takes hold from the next wave.
    pub fn set_damage_cap(&mut self, on: bool) {
        self.scaling.damage_cap = on;
        if !on {
            self.scaling.cap_scale = 1.0;
        }
    }

    /// Damage that gets through: armour first, then the player's shield soaks what it can (and a hit holds its recharge off).
    pub(super) fn soak(&mut self, j: usize, amount: f32) -> f32 {
        let mut hit = amount * self.armor_for(j);
        if self.backfire.get(j).is_some_and(|b| b.0 > 0) {
            hit *= BACKFIRE_VULNERABLE; // caught mid-cough
        }
        if self.mechs.get(j).is_some_and(|m| m.smoked) && !self.soak_unsmoked {
            hit *= crate::smoke::SMOKE_DAMAGE; // smoke spoils the aim of what hits it
        }
        if j == 0 && amount > 0.0 {
            self.break_cloak();
        }
        if j < self.boosts.len() && amount > 0.0 {
            if self.boosts[j].bubble > 0 || (self.boosts[j].set.evasion > 0.0 && self.rng.stream("evasion").next_f32() < self.boosts[j].set.evasion) {
                return 0.0;
            }
            let b = &mut self.boosts[j];
            hit *= b.set.taken;
            b.quiet = 0;
            let taken = hit.min(b.shield_now);
            b.shield_now -= taken;
            hit -= taken;
        }
        if j > 0 && self.esys.get(j).is_some_and(|e| e.shield_max > 0.0) {
            let e = &mut self.esys[j];
            e.idle = 0;
            let taken = hit.min(e.shield);
            e.shield -= taken;
            hit -= taken;
        }
        if j == 0 && self.shield.max > 0.0 {
            self.shield.idle = 0;
            let taken = hit.min(self.shield.left);
            self.shield.left -= taken;
            hit -= taken;
        }
        hit
    }

    /// A looping bot's backfire, if one is due as it fires: it stands open for a moment, then cannot backfire again for a while: the worse
    /// the loop, the sooner (about 6 seconds apart at the mildest, 2 at the worst), so a bad one can be picked out by ear.
    pub(super) fn cough(&mut self, i: usize, pos: [f32; 3], elem: u8, loss: f32) {
        if self.backfire.len() <= i {
            self.backfire.resize(i + 1, (0, 0));
        }
        if self.backfire[i].1 > 0 {
            return;
        }
        let uneven = (self.tick.wrapping_mul(31).wrapping_add(i as u32 * 17) % (TICK_HZ * 3 / 4)) as u16;
        let apart = (BACKFIRE_PACE / loss).clamp(1.5, 6.0);
        self.backfire[i] = (BACKFIRE_OPEN, (apart * TICK_HZ as f32) as u16 + uneven);
        self.events.backfires.push(Fired { pos, owner: i as u8, elem, kind: 0 });
    }

    /// What the bot's guard tiles cut of each status (the app sets this from the build).
    pub fn set_resists(&mut self, player: usize, r: crate::status::Resists) {
        if self.statuses.resists.len() <= player {
            self.statuses.resists.resize(player + 1, crate::status::Resists::default());
        }
        self.statuses.resists[player] = r;
    }

    /// Turn elemental statuses on (the game does): fire burns, poison poisons, ice slows, lightning stuns, on a packet shot that lands.
    pub fn set_status_enabled(&mut self, on: bool) {
        self.statuses.enabled = on;
        if !on {
            self.statuses.of.clear();
            self.statuses.dot.clear();
            self.statuses.dot_by.clear();
        }
    }

    /// Start (or refresh) a status on bot `j`.
    pub(super) fn give_status(&mut self, j: usize, elem: u8, damage: f32, by: Option<usize>) {
        if self.statuses.of.len() <= j {
            self.statuses.of.resize(j + 1, crate::status::Status::default());
            self.statuses.dot.resize(j + 1, 0.0);
        }
        if self.statuses.dot_by.len() <= j {
            self.statuses.dot_by.resize(j + 1, None);
        }
        let r = self.statuses.resists.get(j).copied().unwrap_or_default();
        self.statuses.of[j].apply(elem, damage, &r);
        if matches!(elem, crate::status::FIRE | crate::status::POISON) {
            self.statuses.dot_by[j] = by.map(|o| (o, elem)); // who its burn or poison counts for
        }
    }

    /// Record what a hit did (event for the client, new structural state, death) for bot `j`.
    pub(super) fn after_damage(&mut self, j: usize, pos: [f32; 3], dmg: crate::body::Damage, show: bool) {
        if let Some(c) = self.ecloak.get_mut(j).filter(|c| c.has) {
            if c.on {
                c.on = false; // a hit reveals it
                c.armed_in = CLOAK_REVEAL_TICKS;
                self.mechs[j].stealth = 0.0;
            }
            c.quiet = 0;
        }
        if show || dmg.destroyed.is_some() {
            self.events.hits.push(BodyHit { mech: j as u8, pos, destroyed: dmg.destroyed });
        }
        if dmg.dealt > 0.0 {
            self.events.dealt.push((j as u8, dmg.dealt, pos));
        }
        if let Some(b) = &self.bodies[j] {
            let m = &mut self.mechs[j];
            m.integrity = b.integrity();
            m.regions = b.regions();
            m.toppled = b.is_toppled();
            m.drop = b.drop_height() * m.s();
            if b.is_dead() {
                m.dead = true;
            }
            // everything that lost its connection falls away: report it with a world position (for the mesh and debris)
            let mm = *m;
            for (g, c) in dmg.detached {
                let yaw = if g == GROUP_LEGS { mm.leg_yaw } else { mm.torso_yaw };
                let (st, ct) = yaw.dsin_cos();
                let l = cell_centre(c).map(|v| v * mm.s());
                self.events.detached.push(DetachedCube {
                    mech: j as u8,
                    group: g,
                    cell: c,
                    pos: [mm.pos[0] + l[0] * ct - l[2] * st, mm.pos[1] + l[1] - mm.drop, mm.pos[2] + l[0] * st + l[2] * ct],
                });
            }
        }
    }

    /// The wave's house rule as a damage multiplier for a shooter (by bot index).
    pub(super) fn rule_mult(&self, owner: usize) -> f32 {
        let mut buff = if owner == 0 { self.zone_state.weapons_mult() } else { 1.0 };
        if owner == 0 && self.powers.on && self.powers.running(crate::powerup::PowerKind::Overdrive) {
            buff *= crate::powerup::OVERDRIVE;
        }
        if owner == 0 && self.cloak.ambush > 0 {
            buff *= AMBUSH_MULT;
        }
        if owner == 0 {
            buff *= self.power_left();
        }
        let team = self.team_of(owner);
        if let Some(b) = self.boosts.get(owner) {
            buff *= b.set.damage * if b.overdrive > 0 { crate::powerup::OVERDRIVE } else { 1.0 };
        }
        self.director.rule.damage_mult(team) * buff * if team == 1 { self.scaling.enemy_dmg_mult * self.modifiers.enemy_damage } else { self.scaling.cap_scale }
    }

    /// What a bot takes of the damage that reaches it: the player with an armour buff takes less.
    pub(super) fn armor_for(&self, j: usize) -> f32 {
        if j == 0 && (self.lives.grace > 0 || (self.powers.on && self.powers.running(crate::powerup::PowerKind::Bubble))) {
            0.0 // the freshly rebooted core is shielded for a moment
        } else if j == 0 {
            self.zone_state.damage_taken_mult()
        } else if self.zones_enabled && self.zone_state.enemy_buff_at(self.mechs[j].pos) {
            crate::zones::ENEMY_ARMOR_MULT
        } else {
            1.0
        }
    }

    /// Statuses, one tick: they run down, and every sixth tick (10 Hz) their damage over time lands on a living cube of the burning bot.
    /// Mend bot `j`'s body, and let everything that reads its condition (the HUD, the AI) see it at once.
    pub(super) fn heal_body(&mut self, j: usize, amount: f32) {
        if let Some(b) = self.bodies.get_mut(j).and_then(|b| b.as_mut()) {
            if b.heal(amount) > 0.0 {
                self.mechs[j].integrity = b.integrity();
                self.mechs[j].regions = b.regions();
            }
        }
    }

    pub(super) fn step_status(&mut self) {
        if self.statuses.of.is_empty() {
            return;
        }
        let pulse = self.tick.is_multiple_of(6);
        for j in 0..self.statuses.of.len().min(self.mechs.len()) {
            if !self.statuses.of[j].any() {
                self.statuses.dot[j] = 0.0;
                continue;
            }
            if self.mechs[j].dead {
                self.statuses.of[j] = crate::status::Status::default();
                continue;
            }
            self.statuses.dot[j] += self.statuses.of[j].dps() * DT;
            self.statuses.of[j].step(DT);
            if pulse && self.statuses.dot[j] > 0.0 {
                let amount = std::mem::take(&mut self.statuses.dot[j]) * self.armor_for(j);
                let pick = self.tick.wrapping_mul(2654435761) >> 8;
                let m = self.mechs[j];
                if let Some(dm) = self.bodies[j].as_mut().map(|b| b.damage_spread(amount, pick.wrapping_add(j as u32))) {
                    if let Some((by, elem)) = self.statuses.dot_by.get(j).copied().flatten() {
                        self.credit_damage(by, j, elem, dm.dealt);
                    }
                    self.after_damage(j, [m.pos[0], m.pos[1] + 8.0, m.pos[2]], dm, false);
                }
            }
        }
    }

    pub(super) fn explode(&mut self, owner: usize, kind: WeaponKind, pos: [f32; 3], dmg: f32, style: u8) {
        self.explode_sized(owner, kind, pos, dmg, style, 1.0);
    }

    /// `explode`, with the burst `size` times as wide (a battleship's shell, an AREA rack's missile).
    pub(super) fn explode_sized(&mut self, owner: usize, kind: WeaponKind, pos: [f32; 3], dmg: f32, style: u8, size: f32) {
        let mut st = kind.stats();
        let vehicle_shell = owner >= FRIENDLY_VEHICLE as usize;
        if dmg > 0.0 && vehicle_shell {
            // a vehicle's shell carries a share of a gun's damage (what one bot's gun puts into one cube): the burst keeps its base size and that
            // damage is its total, shared among the cubes it reaches (`blast_cubes`), instead of all of it to every cube in reach (2026-11-27: one
            // gunship's burst could deal ten times a starter bot's whole body)
            st.damage = dmg;
        } else if dmg > 0.0 {
            // a packet shell: its energy sets the damage, and the blast grows with the cube root of it (a bigger shell, a wider burst)
            st.radius *= (dmg / st.damage).dpowf(0.33).clamp(0.6, 2.5);
            st.damage = dmg;
        }
        if kind == WeaponKind::Nuclear {
            return self.explode_nuclear(owner, pos, st.damage, style, size);
        }
        // blasts were sized for full-size bots: with bots shrunk to a miniature (`bot_scale`), an unscaled 24 m burst covered a whole bot and hit
        // every cube of it at full strength (2026-11-27: one boss's gunship emptied three lives in 18 s). The burst shrinks with the bots.
        st.radius *= self.bot_scale.clamp(0.2, 1.0) * size;
        self.bank_nuke(owner, st.damage * self.rule_mult(owner), pos);
        self.flying.blasts.push(Blast { pos, radius: st.radius, kind });
        self.table.ground.explosion_near([pos[0], pos[2]], st.radius);
        if let Some(c) = self.cat.visit {
            if c.solid() && (c.pos[0] - pos[0]).dhypot(c.pos[1] - pos[2]) <= st.radius + crate::cat::HIT_RADIUS && pos[1] <= crate::cat::HIT_HEIGHT + st.radius
            {
                self.cat_struck(3.0, pos, owner);
            }
        }
        if self.table.active && self.table.terrain.blast(pos, st.radius, st.damage, st.edge) {
            self.rebuild_terrain_boxes();
        }
        self.blast_cubes(owner, pos, st.radius, st.damage, st.edge, style, true);
        self.blast_vehicles(owner, pos, st.radius, st.damage, st.edge);
    }

    /// The nuclear blast (the nuclear synergy's splash): the same energy as an explosion of that damage, but laid out in three shells of the explosion's range `R`.
    /// **25 percent** of the damage within a quarter of `R`, **25 percent** within three quarters, and **50 percent within twice `R`** that goes through
    /// structures (cover does not stop it) and through enemies (every cube in the shell is hit). The two inner shells are blocked by structures and break
    /// terrain like any explosion; the long shell does not touch terrain on its way. A bot at the centre takes it all; one at the edge of the long shell takes half.
    pub(super) fn explode_nuclear(&mut self, owner: usize, pos: [f32; 3], damage: f32, style: u8, size: f32) {
        let ex = WeaponKind::Explosive.stats();
        let r = ex.radius * (damage / ex.damage).dpowf(0.33).clamp(0.6, 2.5) * size;
        self.flying.blasts.push(Blast { pos, radius: r * NUKE_OUTER, kind: WeaponKind::Nuclear });

        self.table.ground.explosion_near([pos[0], pos[2]], r * NUKE_OUTER);
        if let Some(c) = self.cat.visit {
            if c.solid()
                && (c.pos[0] - pos[0]).dhypot(c.pos[1] - pos[2]) <= r * NUKE_OUTER + crate::cat::HIT_RADIUS
                && pos[1] <= crate::cat::HIT_HEIGHT + r * NUKE_OUTER
            {
                self.cat_struck(3.0, pos, owner);
            }
        }
        if self.table.active && self.table.terrain.blast(pos, r * NUKE_MID, damage * (NUKE_INNER_SHARE + NUKE_MID_SHARE), 1.0) {
            self.rebuild_terrain_boxes();
        }
        // a nuclear warhead: every cube turned toward it takes its shells in full, one or two layers deeper when it is a big one
        self.blast_full = 1 + [50_000.0, 200_000.0].iter().filter(|t| damage >= **t).count() as u8;
        self.blast_cubes(owner, pos, r * NUKE_INNER, damage * NUKE_INNER_SHARE, 1.0, style, true);
        self.blast_cubes(owner, pos, r * NUKE_MID, damage * NUKE_MID_SHARE, 1.0, style, true);
        self.blast_cubes(owner, pos, r * NUKE_OUTER, damage * NUKE_OUTER_SHARE, 1.0, style, false);
        self.blast_full = 0;
        self.blast_vehicles(owner, pos, r * NUKE_OUTER, damage, 0.5);
    }

    /// Damage every cube of every enemy bot within `radius` of `pos` (`edge`: the share left at the radius). `blocked_by_structures`: a cube a pillar stands
    /// between it and the blast is spared.
    #[allow(clippy::too_many_arguments)]
    /// Lightning that has struck a cube of the player's or an enemy's runs down through the bot from it (`Body::strike_cubes`; the user,
    /// 2026-12-12).
    pub(super) fn lightning_arcs(&mut self, owner: usize, j: usize, first: usize, damage: f32, style: u8, from_pos: [f32; 3]) {
        let m = self.mechs[j];
        // how far it spreads goes with the size of the strike
        let spread = [2_000.0, 20_000.0, 100_000.0].iter().filter(|t| damage >= **t).count() as i32;
        let Some(body) = self.bodies[j].as_ref() else { return };
        let path = body.strike_cubes(first, spread);
        if path.is_empty() {
            return;
        }
        // the player's bolt hits every cube of the path for half the strike; what comes at the player keeps the old total, shared
        let each = if owner == 0 { damage * ARC_SHARE } else { damage * ARC_TOTAL / path.len() as f32 };
        let mut prev_world = from_pos;
        for (n, next) in path.into_iter().enumerate() {
            let Some(body) = self.bodies[j].as_ref() else { return };
            if self.mechs[j].dead {
                return;
            }
            let (group, cell) = body.cube_cell(next);
            let (s, cs) = (if group == GROUP_LEGS { m.leg_yaw } else { m.torso_yaw }).dsin_cos();
            let l = cell_centre(cell).map(|v| v * m.s());
            let world = [m.pos[0] + l[0] * cs - l[2] * s, m.pos[1] + l[1] - m.drop, m.pos[2] + l[0] * s + l[2] * cs];
            if n < ARC_DRAWN {
                self.events.arcs.push((prev_world, world));
            }
            self.note_damage(owner, j, style, each);
            let through = self.soak(j, each);
            let dm = self.bodies[j].as_mut().map(|b| b.damage(next, through)).unwrap_or_default();
            self.after_damage(j, world, dm, false);
            prev_world = world;
        }
    }

    /// Branching lightning from a struck bot `first_bot` to nearby opposing bots (up to `CHAIN_BRANCHES` per node,
    /// unbounded hops across the map while unvisited enemies remain within range and `dmg >= CHAIN_MIN_DAMAGE`).
    pub(super) fn lightning_chain(&mut self, owner: usize, first_bot: usize, damage: f32, style: u8, from_pos: [f32; 3]) {
        let owner_team = self.team_of(owner);
        let reach = CHAIN_BASE_RANGE * (damage / 20.0).max(0.1).dpowf(0.25).clamp(0.85, 2.0);
        let reach2 = reach * reach;
        let mut visited = vec![false; self.mechs.len()];
        if first_bot < visited.len() {
            visited[first_bot] = true;
        }
        let mut queue = std::collections::VecDeque::new();
        queue.push_back((from_pos, damage));
        while let Some((src_pos, src_dmg)) = queue.pop_front() {
            let next_dmg = src_dmg * CHAIN_FALLOFF;
            if next_dmg < CHAIN_MIN_DAMAGE {
                continue;
            }
            let mut candidates: Vec<(f32, usize)> = self
                .mechs
                .iter()
                .enumerate()
                .filter(|(k, m)| !visited[*k] && !m.dead && m.team != owner_team)
                .filter_map(|(k, m)| {
                    let dx = m.pos[0] - src_pos[0];
                    let dz = m.pos[2] - src_pos[2];
                    let d2 = dx * dx + dz * dz;
                    (d2 <= reach2).then_some((d2, k))
                })
                .collect();
            candidates.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            for (_, k) in candidates.into_iter().take(CHAIN_BRANCHES) {
                visited[k] = true;
                self.events.chain_hit.push(k);
                let m = self.mechs[k];
                let Some((ci, (group, cell))) = self.bodies[k].as_ref().and_then(|b| {
                    b.cubes_within(GROUP_TORSO, [0.0, 0.0, 0.0], f32::MAX)
                        .into_iter()
                        .min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)))
                        .map(|(idx, _)| (idx, b.cube_cell(idx)))
                }) else {
                    continue;
                };
                let (s, cs) = (if group == GROUP_LEGS { m.leg_yaw } else { m.torso_yaw }).dsin_cos();
                let l = cell_centre(cell).map(|v| v * m.s());
                let hit_pos = [m.pos[0] + l[0] * cs - l[2] * s, m.pos[1] + l[1] - m.drop, m.pos[2] + l[0] * s + l[2] * cs];
                if self.events.arcs.len() < CHAIN_MAX_ARCS_DRAWN {
                    self.events.arcs.push((src_pos, hit_pos));
                }
                if self.statuses.enabled {
                    self.give_status(k, crate::status::LIGHTNING, next_dmg, Some(owner));
                }
                self.note_damage(owner, k, style, next_dmg);
                let through = self.soak(k, next_dmg);
                let dm = self.bodies[k].as_mut().map(|b| b.damage(ci, through)).unwrap_or_default();
                self.after_damage(k, hit_pos, dm, false);
                self.lightning_arcs(owner, k, ci, next_dmg, style, hit_pos);
                queue.push_back((hit_pos, next_dmg));
            }
        }
    }

    pub(super) fn blast_cubes(&mut self, owner: usize, pos: [f32; 3], radius: f32, damage: f32, edge: f32, style: u8, blocked_by_structures: bool) {
        // a blast's shrapnel goes through smoke (G: smoke stops line-of-sight weapons, not explosions)
        let was = std::mem::replace(&mut self.soak_unsmoked, true);
        self.blast_cubes_inner(owner, pos, radius, damage, edge, style, blocked_by_structures);
        self.soak_unsmoked = was;
    }

    #[allow(clippy::too_many_arguments)]
    fn blast_cubes_inner(&mut self, owner: usize, pos: [f32; 3], radius: f32, damage: f32, edge: f32, style: u8, blocked_by_structures: bool) {
        let team = self.team_of(owner);
        let mut hits: Vec<(usize, u8, usize, f32)> = Vec::new(); // (bot, group, cube, distance)
        for j in 0..self.mechs.len() {
            let m = self.mechs[j];
            if m.dead || (j == owner) || (!self.friendly_fire && m.team == team) {
                continue;
            }
            let Some(body) = &self.bodies[j] else { continue };
            let centre = [m.pos[0], m.pos[1] + 8.0 * m.s() - m.drop, m.pos[2]];
            if (centre[0] - pos[0]).powi(2) + (centre[1] - pos[1]).powi(2) + (centre[2] - pos[2]).powi(2) > (radius + 24.0 * m.s()).powi(2) {
                continue;
            }
            for (group, yaw) in [(GROUP_TORSO, m.torso_yaw), (GROUP_LEGS, m.leg_yaw)] {
                let local = Self::world_to_local(&m, yaw, pos);
                let mut near = body.cubes_within(group, local, radius / m.s());
                if self.blast_full > 0 {
                    // the side the warhead is on, as seen from the middle of the bot
                    let off = [local[0], local[1] - 8.0, local[2]];
                    let axis = (0..3).max_by(|a, b| off[*a].abs().total_cmp(&off[*b].abs())).unwrap_or(0);
                    let facing: std::collections::HashSet<usize> =
                        body.facing_cubes(group, axis, if off[axis] < 0.0 { -1 } else { 1 }, self.blast_full as usize).into_iter().collect();
                    near.retain(|(idx, _)| facing.contains(idx));
                }
                for (idx, d) in near {
                    hits.push((j, group, idx, d * m.s()));
                }
            }
        }
        // every blast shares its damage among the cubes it reaches on each bot (more to those nearer the impact; 2026-11-28, the KPI bench:
        // a blast used to deal its full damage to EVERY cube in reach, so one enemy shell of a few hundred took thousands off the player, wave
        // 7 killed the autopilot in two seconds with no hit landing, and the Siege's area shells shredded everything). A vehicle's shell deals
        // `damage` in all to each bot; any other blast `BLAST_TOTAL` times it (splash is still worth more than one direct hit)
        let total = if owner >= FRIENDLY_VEHICLE as usize { 1.0 } else { BLAST_TOTAL };
        let full = self.blast_full > 0;
        let weight = |d: f32| 1.0 - (1.0 - edge) * (d / radius).clamp(0.0, 1.0);
        let mut totals: Vec<f32> = vec![0.0; self.mechs.len()];
        for (j, _, _, d) in &hits {
            totals[*j] += weight(*d);
        }
        for (j, group, idx, d) in hits {
            let share = if full { 1.0 } else { total / totals[j].max(1.0) };
            let dmg = damage * weight(d) * share * self.rule_mult(owner);
            let cell = self.bodies[j].as_ref().map(|b| b.cube_cell(idx).1).unwrap_or([0, 0, 0]);
            let m = self.mechs[j];
            let (s, c) = (if group == GROUP_LEGS { m.leg_yaw } else { m.torso_yaw }).dsin_cos();
            let l = cell_centre(cell).map(|v| v * m.s());
            let at = [m.pos[0] + l[0] * c - l[2] * s, m.pos[1] + l[1] - m.drop, m.pos[2] + l[0] * s + l[2] * c];
            if blocked_by_structures && pos[1] > 0.0 && env_hit(pos, at, &self.table.pillars).is_some() {
                continue;
            }
            self.note_damage(owner, j, style, dmg);
            let through = self.soak(j, dmg);
            let dm = self.bodies[j].as_mut().map(|b| b.damage(idx, through)).unwrap_or_default();
            self.after_damage(j, at, dm, false);
        }
    }

    /// Vortices: drag enemy bots toward the centre and chew at the first cube between them and it a few times a second.
    /// Drag the bots and drones of the other side than `owner`'s toward `centre`: each moves `pull` metres a second at the centre, less with distance, never past
    /// the centre, and never off the table.
    /// A vortex proc (a Resonator's gift to a shot): the bots the shot reached are dragged to the impact point, once, over half a second. They land on each other
    /// and each takes `damage` of collision damage; nothing stays behind.
    pub(super) fn pull_together(&mut self, owner: usize, bots: &[usize], at: [f32; 3], damage: f32) {
        let bots: Vec<usize> = bots.iter().copied().filter(|&j| j != owner && !self.mechs[j].dead).collect();
        if !bots.is_empty() {
            self.flying.pulls.push(Pull { owner, bots, at: [at[0], at[2]], left: PULL_TICKS, damage });
        }
        self.events.impacts.push(at);
    }

    /// The pulls under way, one tick: each bot covers an even share of what is left of its way, and bots that met are hurt as they arrive.
    pub(super) fn step_pulls(&mut self) {
        for mut p in std::mem::take(&mut self.flying.pulls) {
            p.bots.retain(|&j| self.mechs.get(j).is_some_and(|m| !m.dead));
            for &j in &p.bots {
                let m = self.mechs[j];
                let k = 1.0 / p.left as f32;
                let to =
                    self.table.layout.clamp_inset(m.pos[0] + (p.at[0] - m.pos[0]) * k, m.pos[2] + (p.at[1] - m.pos[2]) * k, self.table.edge_margin * m.s());
                self.mechs[j].pos[0] = to[0];
                self.mechs[j].pos[2] = to[1];
            }
            p.left -= 1;
            if p.left > 0 && !p.bots.is_empty() {
                self.flying.pulls.push(p);
            } else if p.bots.len() > 1 {
                for &j in &p.bots {
                    self.note_damage(p.owner, j, PROC_VORTEX, p.damage);
                    self.strike(j, p.damage);
                }
            }
        }
    }

    pub(super) fn vortex_pull(&mut self, owner: usize, centre: [f32; 3], radius: f32, pull: f32) {
        let team = self.team_of(owner);
        for j in 0..self.mechs.len() {
            let m = self.mechs[j];
            if m.dead || (!self.friendly_fire && m.team == team) || j == owner {
                continue;
            }
            let c = [m.pos[0], m.pos[1] + 8.0 * m.s() - m.drop, m.pos[2]];
            let d = ((c[0] - centre[0]).powi(2) + (c[1] - centre[1]).powi(2) + (c[2] - centre[2]).powi(2)).sqrt();
            if d >= radius {
                continue;
            }
            let (dx, dz) = (centre[0] - m.pos[0], centre[2] - m.pos[2]);
            let len = dx.dhypot(dz).max(1e-3);
            let step = (pull * (1.0 - d / radius) * DT).min(len);
            let on_map = self.table.layout.clamp_inset(m.pos[0] + dx / len * step, m.pos[2] + dz / len * step, self.table.edge_margin * m.s());
            self.mechs[j].pos[0] = on_map[0];
            self.mechs[j].pos[2] = on_map[1];
        }
        // the player's drones are on team 0: another side's vortex drags them too
        if team != 0 {
            for dr in self.wing.list.iter_mut().filter(|d| d.down <= 0.0) {
                let d = ((dr.pos[0] - centre[0]).powi(2) + (dr.pos[1] - centre[1]).powi(2) + (dr.pos[2] - centre[2]).powi(2)).sqrt();
                if d < radius {
                    let (dx, dy, dz) = (centre[0] - dr.pos[0], centre[1] - dr.pos[1], centre[2] - dr.pos[2]);
                    let step = (pull * (1.0 - d / radius) * DT).min(d);
                    dr.pos[0] += dx / d.max(1e-3) * step;
                    dr.pos[1] += dy / d.max(1e-3) * step;
                    dr.pos[2] += dz / d.max(1e-3) * step;
                }
            }
        }
    }

    /// What one of the player's bolts has left after breaking the cube it struck goes on into the nearest living cubes, one after another,
    /// until it is spent or the bot is dead (2026-12-12: a heavy shot was worth no more than the one cube it hit).
    pub(super) fn spill_damage(&mut self, j: usize, struck: usize, left: f32, at: [f32; 3]) {
        self.spill_from(j, struck, left, at, false);
    }

    /// `spill_damage`; with `vital_last` a cube whose loss would kill the bot is reached only when nothing else is left.
    pub(super) fn spill_from(&mut self, j: usize, struck: usize, mut left: f32, at: [f32; 3], vital_last: bool) {
        let Some(body) = self.bodies[j].as_ref() else { return };
        let from = cell_centre(body.cube_cell(struck).1);
        let mut near: Vec<(usize, f32)> = body.cubes_within(GROUP_TORSO, from, f32::MAX);
        near.extend(body.cubes_within(GROUP_LEGS, from, f32::MAX));
        near.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        let mut order: std::collections::VecDeque<(usize, bool)> = near.into_iter().map(|(i, _)| (i, vital_last)).collect();
        while let Some((idx, spare)) = order.pop_front() {
            if left <= 0.5 || self.mechs[j].dead {
                break;
            }
            if spare && self.bodies[j].as_ref().is_some_and(|b| b.would_die(idx, left)) {
                order.push_back((idx, false)); // after everything else
                continue;
            }
            let dm = self.bodies[j].as_mut().map(|b| b.damage(idx, left)).unwrap_or_default();
            left -= dm.dealt;
            self.after_damage(j, at, dm, false);
        }
    }

    /// `total` damage shared by every living cube of bot `j` (systemic: a vortex's wringing). One damage number and hit for it all.
    fn systemic_damage(&mut self, owner: usize, j: usize, total: f32, style: u8, at: [f32; 3]) {
        let Some(cubes) = self.bodies[j].as_ref().map(|b| b.living()) else { return };
        if cubes.is_empty() || total <= 0.0 {
            return;
        }
        self.note_damage(owner, j, style, total);
        let was = std::mem::replace(&mut self.soak_unsmoked, true); // a vortex wrings what hides in smoke all the same
        let through = self.soak(j, total);
        self.soak_unsmoked = was;
        let each = through / cubes.len() as f32;
        let mut all = crate::body::Damage::default();
        if let Some(b) = self.bodies[j].as_mut() {
            for ci in cubes {
                let d = b.damage(ci, each);
                all.dealt += d.dealt;
                all.destroyed = d.destroyed.or(all.destroyed);
                all.detached.extend(d.detached);
            }
        }
        self.after_damage(j, at, all, true);
    }

    /// Damage to the cubes of bot `j` on the side struck at world point `at` (a collision: never systemic).
    pub(super) fn contact_damage(&mut self, owner: usize, j: usize, at: [f32; 3], total: f32, style: u8) {
        let m = self.mechs[j];
        let Some(body) = self.bodies[j].as_ref() else { return };
        let mut hit: Vec<usize> = Vec::new();
        for (group, yaw) in [(GROUP_TORSO, m.torso_yaw), (GROUP_LEGS, m.leg_yaw)] {
            hit.extend(body.cubes_within(group, Self::world_to_local(&m, yaw, at), CONTACT_REACH).into_iter().map(|(i, _)| i));
        }
        if hit.is_empty() {
            return;
        }
        self.note_damage(owner, j, style, total);
        let through = self.soak(j, total);
        let each = through / hit.len() as f32;
        let mut all = crate::body::Damage::default();
        if let Some(b) = self.bodies[j].as_mut() {
            for ci in hit {
                let d = b.damage(ci, each);
                all.dealt += d.dealt;
                all.destroyed = d.destroyed.or(all.destroyed);
                all.detached.extend(d.detached);
            }
        }
        self.after_damage(j, at, all, true);
    }

    /// Inside a vortex, what is dragged together smashes together (2026-11-27, the user): on each pulse every pair of enemy bots and
    /// vehicles in it that touch hurt each other where they meet. Bots take it on the struck cubes only; vehicles on their hull.
    pub(super) fn vortex_collisions(&mut self, f: &Field, team: u8) {
        let base = if f.dmg > 0.0 { f.dmg } else { WeaponKind::Vortex.stats().damage };
        let hurt = base * VORTEX_COLLIDE * self.rule_mult(f.owner as usize);
        let style = classic_style(WeaponKind::Vortex);
        let inside = |p: [f32; 3]| ((p[0] - f.pos[0]).powi(2) + (p[2] - f.pos[2]).powi(2)).sqrt() < f.radius;
        // (position at torso height, touch radius, Ok(bot) or Err(vehicle))
        let mut things: Vec<([f32; 3], f32, Result<usize, usize>)> = Vec::new();
        for (j, m) in self.mechs.iter().enumerate() {
            if !m.dead && m.team != team && self.bodies[j].is_some() && inside(m.pos) {
                things.push(([m.pos[0], m.pos[1] + 8.0 * m.s() - m.drop, m.pos[2]], m.radius(), Ok(j)));
            }
        }
        for (i, v) in self.vehicles.iter().enumerate() {
            if v.alive && v.team != team && !v.kind.naval() && inside(v.pos) {
                things.push((v.pos, v.kind.stats().radius, Err(i)));
            }
        }
        let mut blows: Vec<(Result<usize, usize>, [f32; 3])> = Vec::new();
        for a in 0..things.len() {
            for b in (a + 1)..things.len() {
                let (pa, ra, ka) = things[a];
                let (pb, rb, kb) = things[b];
                let d = ((pa[0] - pb[0]).powi(2) + (pa[1] - pb[1]).powi(2) + (pa[2] - pb[2]).powi(2)).sqrt();
                if d > (ra + rb) * 1.15 {
                    continue;
                }
                // where they meet: on each one's surface, toward the other
                let toward = |p: [f32; 3], q: [f32; 3], r: f32| {
                    let l = d.max(1e-3);
                    [p[0] + (q[0] - p[0]) / l * r, p[1] + (q[1] - p[1]) / l * r, p[2] + (q[2] - p[2]) / l * r]
                };
                blows.push((ka, toward(pa, pb, ra)));
                blows.push((kb, toward(pb, pa, rb)));
            }
        }
        for (k, at) in blows {
            match k {
                Ok(j) => self.contact_damage(f.owner as usize, j, at, hurt, style),
                Err(i) => self.vehicle_struck(i, hurt, at),
            }
        }
    }

    pub(super) fn step_fields(&mut self) {
        let mut k = 0;
        while k < self.flying.fields.len() {
            let f = self.flying.fields[k];
            let (prev, now) = (((f.life - f.ttl) / tune().vortex_pulse).floor(), ((f.life - f.ttl + DT) / tune().vortex_pulse).floor());
            let pulse = now > prev;
            let team = self.mechs.get(f.owner as usize).map(|m| m.team).unwrap_or(0);
            for j in 0..self.mechs.len() {
                let m = self.mechs[j];
                if m.dead || (j == f.owner as usize) || (!self.friendly_fire && m.team == team) || self.bodies[j].is_none() {
                    continue;
                }
                let centre = [m.pos[0], m.pos[1] + 8.0 * m.s() - m.drop, m.pos[2]];
                let d = ((centre[0] - f.pos[0]).powi(2) + (centre[1] - f.pos[1]).powi(2) + (centre[2] - f.pos[2]).powi(2)).sqrt();
                if d >= f.radius {
                    continue;
                }
                let fall = 1.0 - d / f.radius;
                let (dx, dz) = (f.pos[0] - m.pos[0], f.pos[2] - m.pos[2]);
                let len = dx.dhypot(dz).max(1e-3);
                // an Anchor holds the player against an enemy vortex
                let hold = if j == 0 { 1.0 - self.tiles.anchor } else { 1.0 };
                let step = (tune().vortex_pull * fall * hold * DT).min(len); // never past the centre
                let on_map = self.table.layout.clamp_inset(m.pos[0] + dx / len * step, m.pos[2] + dz / len * step, self.table.edge_margin * m.s());
                self.mechs[j].pos[0] = on_map[0];
                self.mechs[j].pos[2] = on_map[1];
                if pulse {
                    // systemic (2026-11-27, the user): the pull wrings the whole bot, every living cube takes its share
                    let base = if f.dmg > 0.0 { f.dmg } else { WeaponKind::Vortex.stats().damage };
                    let dmg = base
                        * (0.5 + 0.5 * fall)
                        * self.rule_mult(f.owner as usize)
                        * VORTEX_SYSTEMIC
                        * if j == 0 { 1.0 - self.tiles.anchor * 0.5 } else { 1.0 };
                    self.systemic_damage(f.owner as usize, j, dmg, classic_style(WeaponKind::Vortex), centre);
                }
            }
            // enemy vehicles are dragged in too (ships are too heavy)
            for v in self.vehicles.iter_mut().filter(|v| v.alive && v.team != team && !v.kind.naval()) {
                let d = ((v.pos[0] - f.pos[0]).powi(2) + (v.pos[1] - f.pos[1]).powi(2) + (v.pos[2] - f.pos[2]).powi(2)).sqrt();
                if d < f.radius {
                    let (dx, dz) = (f.pos[0] - v.pos[0], f.pos[2] - v.pos[2]);
                    let len = dx.dhypot(dz).max(1e-3);
                    let step = (tune().vortex_pull * VORTEX_VEHICLE_PULL * (1.0 - d / f.radius) * DT).min(len);
                    v.pos[0] += dx / len * step;
                    v.pos[2] += dz / len * step;
                }
            }
            if pulse {
                // vehicles in it are wrung too (2026-11-27, the user: the vortex did not hurt vehicles), ships included (they are only too heavy
                // to drag): the same pulse a bot takes in all, on the hull
                let base = if f.dmg > 0.0 { f.dmg } else { WeaponKind::Vortex.stats().damage };
                let mult = self.rule_mult(f.owner as usize);
                for i in 0..self.vehicles.len() {
                    let v = self.vehicles[i];
                    if !v.active() || v.team == team {
                        continue;
                    }
                    let d = (((v.pos[0] - f.pos[0]).powi(2) + (v.pos[1] - f.pos[1]).powi(2) + (v.pos[2] - f.pos[2]).powi(2)).sqrt() - v.kind.stats().radius)
                        .max(0.0);
                    if d < f.radius {
                        let fall = 1.0 - d / f.radius;
                        self.vehicle_struck(i, base * (0.5 + 0.5 * fall) * mult * VORTEX_SYSTEMIC, v.pos);
                    }
                }
                self.vortex_collisions(&f, team);
            }
            self.flying.fields[k].ttl -= DT;
            if self.flying.fields[k].ttl <= 0.0 {
                self.flying.fields.swap_remove(k);
            } else {
                k += 1;
            }
        }
    }
}
