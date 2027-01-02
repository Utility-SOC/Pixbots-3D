//! The world as others see it: the snapshot for drawing, and the hash that proves two computers agree.

use super::*;

/// What happened this tick, for the picture and the sound. Cleared every tick, never hashed.
#[derive(Default)]
pub(super) struct TickEvents {
    pub(super) hits: Vec<BodyHit>,
    pub(super) detached: Vec<DetachedCube>,
    pub(super) fired: Vec<Fired>,
    pub(super) flashes: Vec<[f32; 3]>,
    pub(super) impacts: Vec<[f32; 3]>,
    pub(super) arcs: Vec<([f32; 3], [f32; 3])>,
    /// The bots a lightning chain reached for the shot landing now (scratch for a Resonator's pull; not hashed).
    pub(super) chain_hit: Vec<usize>,
    /// Critical hits on vehicles' weak spots this tick (cosmetic).
    pub(super) crits: Vec<[f32; 3]>,
    /// Damage dealt this tick, and taken by the player (events for the snapshot).
    pub(super) dealt: Vec<(u8, f32, [f32; 3])>,
    pub(super) taken: Vec<(u8, u8, f32)>,
    /// Lance beams on screen (cosmetic) and Orbiting Array orbs circling their bots.
    pub(super) lance_fx: Vec<crate::weapons::LanceFx>,
    pub(super) backfires: Vec<Fired>,
}

impl World {
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            tick: self.tick,
            mechs: self.mechs.clone(),
            shots: self.flying.shots.clone(),
            flashes: self.events.flashes.clone(),
            fired: self.events.fired.clone(),
            backfires: self.events.backfires.clone(),
            coughing: self.backfire.iter().enumerate().filter(|(i, b)| b.0 > 0 && self.mechs.get(*i).is_some_and(|m| !m.dead)).map(|(i, _)| i as u8).collect(),
            impacts: self.events.impacts.clone(),
            arcs: self.events.arcs.clone(),
            hits: self.events.hits.clone(),
            detached: self.events.detached.clone(),
            game: GameView {
                wave: self.director.wave,
                phase: self.director.phase,
                score: self.director.score,
                enemies_left: self.enemies_left(),
                kills: self.director.kills,
                rule: self.director.rule,
                next_rule: self.waves.next_rule,
                next_extraction: self.extraction.enabled && !self.waves.match_mode && crate::extraction::is_extraction_wave(self.director.wave + 1),
                lives: self.lives.left,
                reboot: self.lives.reboot,
                orders: (!self.wing.list.is_empty()).then(|| self.wing.order.index()),
                auto_next: (self.waves.continuous && self.director.phase == Phase::Cleared && !self.waves.garage_hold).then_some(self.waves.gap_ticks),
                pick_held: self.waves.pick_hold,
                exit_open: self.waves.exit_marker.is_some(),
                in_match: self.waves.match_mode && self.waves.match_result.is_none(),
                match_won: self.waves.match_result,
                jammed: (self.jam_on_player() * 100.0) as u8,
                heat: {
                    let mut a = [0u8; 8];
                    for (k, l) in self.heat.level.iter().take(8).enumerate() {
                        a[k] = (l * 100.0).min(255.0) as u8;
                    }
                    a
                },
                venting: self.heat.vent.iter().enumerate().fold(0u8, |m, (i, v)| if *v > 0 && i < 8 { m | (1 << i) } else { m }),
                boss_tell: self.bosses.active.iter().find_map(|(_, st)| st.tell()).map(|(m, p)| (m as u8, (p * 100.0) as u8)),
                boss_lane: self
                    .bosses
                    .lanes
                    .first()
                    .map(|l| [l.from[0], l.from[1], l.from[0] + l.dir[0] * l.len, l.from[1] + l.dir[1] * l.len].map(|v| (v * 100.0) as i32)),
                boss_alive: self
                    .mechs
                    .iter()
                    .any(|m| m.team == 1 && !m.dead && self.director.templates.get((m.kind as usize).wrapping_sub(1)).is_some_and(|t| t.boss)),
                cloak: self.cloak.seconds.map(|s| (self.cloak.on, (self.cloak.charge * 1000.0) as u32, (s * 1000.0) as u32)),
                smoke: self.smoke.spec.map(|_| (self.smoke.charge * 1000.0) as u16),
                shield: (self.shield.max > 0.0).then(|| (self.shield.left.round() as u32, self.shield.max.round() as u32)),
                heal: self.beacon.spec.map(|(_, i)| (self.beacon.cd, (i * TICK_HZ as f32).round() as u32)),
            },
            extents: self.table.layout.half_extents(),
            map: self.table.layout.clone(),
            fields: self.flying.fields.clone(),
            blasts: self.flying.blasts.clone(),
            terrain: self.table.terrain.pieces.clone(),
            terrain_gen: self.table.terrain.generation,
            cat: self.cat.visit,
            cat_events: self.cat.events.clone(),
            pickups: self.loot.pickups.clone(),
            picked: self.loot.picked.clone(),
            haul: (self.loot.haul.tile_total(), self.loot.haul.parts.len() as u32),
            drones: self.wing.list.clone(),
            dealt: self.events.dealt.clone(),
            taken: self.events.taken.clone(),
            vehicles: self.vehicles.clone(),
            powers: self.powers.clone(),
            mortars: self.flying.mortars.iter().map(|m| (m.target, 1.0 - m.left / m.total)).collect(),
            shells: self
                .flying
                .naval_shells
                .iter()
                .map(|s| (s.from, s.target, s.total - s.left, s.total, u8::from(s.owner as usize != FRIENDLY_VEHICLE as usize)))
                .collect(),
            gun_mark: self.gun_mark(),
            zones: self.zone_state.zones.clone(),
            buffs: self.zone_state.buffs.clone(),
            vents: self.table.vents.list.clone(),
            ground: self.table.ground.clone(),
            extraction: self.extraction.active.or(self.waves.exit_marker.map(|m| crate::extraction::Extraction { left: 0.0, marker: Some(m) })),
            statuses: self.statuses.of.clone(),
            jammers: self.jammers_now(),
            clouds: self.smoke.clouds.clone(),
            lances: self.events.lance_fx.clone(),
            residue: self.flying.residue.iter().map(|r| (r.0, r.1, r.2)).collect(),
            crits: self.events.crits.clone(),
            decoy: self.gadgets.decoy.map(|d| d.0),
            decoys: self.gadgets.decoys.iter().map(|d| (d.0, d.1)).collect(),
            tractor: self.gadgets.tractor_fx,
            orbs: self.flying.orbs.clone(),
        }
    }

    /// Hash of every piece of sim state (stable order).
    pub fn state_hash(&self) -> u64 {
        let mut h = StateHasher::new();
        h.u32(self.tick);
        for m in &self.mechs {
            for p in m.pos {
                h.f32(p);
            }
            h.f32(m.vel[0]);
            h.f32(m.vel[1]);
            h.f32(m.leg_yaw);
            h.f32(m.torso_yaw);
            h.f32(m.aim_yaw);
            h.f32(m.torso_vel);
            h.f32(m.aim_pitch);
            h.f32(m.torso_pitch);
            h.f32(m.lever);
            h.f32(m.aim_range);
            h.u32(m.dead as u32);
            h.u32(m.toppled as u32);
            h.f32(m.pos[1]);
            h.f32(m.fuel);
            h.f32(m.drop);
            h.f32(m.integrity);
            h.u32(m.weapon as u32);
            h.f32(m.gait_phase);
        }
        h.u32(self.flying.fields.len() as u32);
        for m in &self.mobility {
            h.f32(m.speed);
            h.f32(m.accel);
            h.f32(m.turn);
        }
        h.u32(self.director.wave);
        h.u32(self.director.score);
        h.u32(self.director.phase as u32);
        h.u32(self.director.rule as u32);
        self.table.terrain.hash_into(&mut h);
        self.zone_state.hash_into(&mut h);
        if self.wing.order != crate::drone::Order::Follow {
            h.u32(self.wing.order.index() as u32);
        }
        self.table.vents.hash_into(&mut h);
        self.table.ground.hash_into(&mut h);
        if self.beacon.cd > 0 {
            h.u32(self.beacon.cd);
        }
        if self.shield.max > 0.0 {
            h.f32(self.shield.left);
        }
        if self.heat.spec.is_some() {
            for (l, v) in self.heat.level.iter().zip(&self.heat.vent) {
                h.f32(*l);
                h.u32(*v);
            }
        }
        for (j, e) in self.esys.iter().enumerate().filter(|(_, e)| e.active()) {
            h.u32(j as u32);
            h.f32(e.shield);
            h.u32(e.heal_cd);
        }
        for (i, st) in &self.bosses.active {
            h.u32(*i as u32);
            h.u32(match st.phase {
                crate::boss::Phase::Idle(n) => n,
                crate::boss::Phase::Tell(m, n) => 0x1_0000 + (m as u32) * 0x100 + n,
                crate::boss::Phase::Charging(n) => 0x2_0000 + n,
            });
            h.u32(st.round);
        }
        for l in &self.bosses.lanes {
            h.u32(l.boss as u32);
            for v in [l.from[0], l.from[1], l.dir[0], l.dir[1], l.len, l.step] {
                h.f32(v);
            }
            h.u32(l.hit as u32);
            h.u32((l.hit >> 32) as u32);
        }
        for p in &self.flying.pulls {
            h.u32(p.left);
            h.f32(p.at[0]);
            h.f32(p.at[1]);
            h.f32(p.damage);
        }
        if self.modifiers != Modifiers::default() {
            h.f32(self.modifiers.enemy_damage);
            h.f32(self.modifiers.enemy_speed);
        }
        if self.scaling.spec.is_some() {
            h.f32(self.scaling.dps);
            h.f32(self.scaling.ehp);
            h.f32(self.scaling.enemy_dmg_mult);
        }
        for (j, c) in self.ecloak.iter().enumerate().filter(|(_, c)| c.has) {
            h.u32(j as u32 + c.on as u32 * 4096);
            h.u32(c.quiet);
            h.u32(c.armed_in);
        }
        if self.cloak.seconds.is_some() {
            h.f32(self.cloak.charge);
            h.u32(self.cloak.on as u32 + self.cloak.ambush * 2);
            if let Some(drain) = self.cloak.firing {
                h.f32(drain);
                h.u32(self.cloak.fired as u32);
            }
        }
        for (j, s) in self.statuses.of.iter().enumerate() {
            if s.any() {
                h.u32(j as u32);
                s.hash_into(&mut h);
            }
        }
        if self.lives.grace > 0 || self.lives.limb_gone != [0; 4] {
            h.u32(self.lives.grace);
            for t in self.lives.limb_gone {
                h.u32(t);
            }
        }
        if let Some(e) = &self.extraction.active {
            e.hash_into(&mut h);
        }
        if self.waves.match_mode {
            h.u32(1 + self.waves.match_result.map_or(0, |r| 1 + r as u32)); // a match is state only while one is on
        }
        if self.waves.continuous {
            // only while continuous waves are on, so the default hashes do not move
            h.u32(self.waves.gap_ticks);
            h.u32(self.waves.garage_hold as u32);
            if self.waves.pick_hold {
                h.u32(0x9C1C); // only while a choice is open
            }
            if let Some(m) = self.waves.exit_marker {
                h.f32(m[0]);
                h.f32(m[1]);
            }
        }
        if self.table.budget != crate::terrain::Budget::default() {
            h.f32(self.table.budget.scale); // only when set: the default hash is unchanged
        }
        if let Some(c) = &self.cat.visit {
            h.f32(c.pos[0]);
            h.f32(c.pos[1]);
            h.f32(c.t);
            h.u32(c.phase as u32);
            if c.phase == crate::cat::Phase::Hostile {
                h.f32(c.hostile_left);
                h.f32(c.swat_t);
                h.f32(c.y);
                h.f32(c.crouch_t);
                h.f32(c.leap_t);
                h.f32(c.recover);
                h.u32(c.grudge as u32);
                for (j, cd) in self.cat.tail_cd.iter().enumerate() {
                    if *cd > 0.0 {
                        h.u32(j as u32);
                        h.f32(*cd);
                    }
                }
                if c.toy > 0 {
                    h.u32(c.toy as u32);
                    h.u32(c.play_n as u32 * 8 + c.play_stage as u32);
                    h.f32(c.play_t);
                    for k in 0..3 {
                        h.f32(c.toy_p[k]);
                    }
                }
            }
        }
        if let Some(p) = &self.waves.plan {
            h.u32(p.squads.len() as u32);
            for q in &p.squads {
                h.u32(q.template as u32);
                h.u32(q.count as u32);
                h.u32(q.tactic as u32);
                h.f32(q.bearing);
                for k in &q.per_bot {
                    h.u32(*k as u32); // only a plan with variants has any
                }
            }
        }
        if self.difficulty != Difficulty::Medium || self.hp_cap != 1.0 {
            h.u32(self.difficulty as u32);
            h.f32(self.hp_cap);
        }
        self.hash_vehicles_and_powers(&mut h);
        if !self.wing.list.is_empty() {
            // the drone layer is state only when it is on (nothing is folded in without drones, so the plain game's hash is unchanged)
            h.u32(self.wing.list.len() as u32);
            for d in &self.wing.list {
                for c in d.pos {
                    h.f32(c);
                }
                h.f32(d.hp);
                h.f32(d.down);
                h.f32(d.cd);
                if d.power != 1.0 {
                    h.f32(d.power);
                }
                if let Some(s) = d.shot {
                    h.f32(s.damage);
                    h.f32(s.interval);
                    h.u32(s.kind as u32);
                    h.u32(s.elem as u32);
                }
            }
        }
        h.u32(self.loot.pickups.len() as u32);
        h.u32(self.loot.haul.tile_total());
        h.u32(self.loot.haul.parts.len() as u32);
        if self.loot.haul.scrap > 0 {
            h.u32(self.loot.haul.scrap);
        }
        h.u32(self.loot.state.drought);
        if self.unstick.enabled && self.unstick.ticks > 0 {
            h.u32(self.unstick.ticks); // the net's count is state while it is running (nothing is folded in when it is off or idle)
        }
        if let Some(p) = self.targeting.lock {
            hash_prey(&mut h, p); // a lock steers the player's homing shots
        }
        if let Some(p) = self.targeting.last {
            hash_prey(&mut h, p); // and the one before it can be taken again
        }
        h.u32(self.flying.shots.len() as u32);
        for sh in &self.flying.shots {
            for c in sh.pos {
                h.f32(c);
            }
            if sh.dmg > 0.0 {
                h.f32(sh.dmg);
            }
            if sh.pierce > 0 {
                h.u32(sh.pierce as u32);
            }
            if sh.seek {
                h.u32(0x5EE6); // a seeking missile's flight is steered: state only while it seeks
            }
            if sh.straight {
                h.u32(0x57A1);
            }
            if sh.stray != 0.0 {
                h.f32(sh.stray);
            }
            if sh.area != 0.0 {
                h.f32(sh.area);
            }
            if let Some(p) = sh.prey {
                hash_prey(&mut h, p);
            }
            if crate::flight::shares(&sh.mix).any() {
                // the mix steers the shot now, so it is state (a classic or plain shot folds in nothing extra)
                for k in [1, 2, 4, 5, 7, 8, 9] {
                    h.u32(sh.mix[k] as u32);
                }
            }
        }
        if !self.flying.mortars.is_empty() {
            // shells in the air are state (nothing is folded in without a mortar, so the plain game's hash is unchanged)
            for m in &self.flying.mortars {
                for c in m.target {
                    h.f32(c);
                }
                h.f32(m.left);
                h.f32(m.dmg);
            }
        }
        if self.mounts.iter().any(|m| !m.is_empty()) {
            // fire groups are state once a mount leaves group 1 alone or the active group or mode moves off its default (a default bot's hash is unchanged)
            for ms in &self.mounts {
                for m in ms.iter().filter(|m| m.groups != 1) {
                    h.u32(m.groups as u32);
                }
            }
            if self.tactics.smart {
                // what the enemies know is state while the smart AI is on
                for (_, mind) in self.tactics.minds.iter().enumerate().filter(|(i, _)| self.tactics.params[*i].is_some()) {
                    h.u32(mind.mode as u32);
                    h.u32(mind.age);
                    h.u32(mind.searched);
                    for v in mind.last_seen.unwrap_or([0.0; 2]) {
                        h.f32(v);
                    }
                }
            }
            for f in self.fire.iter().filter(|f| f.active != 0 || f.modes.iter().any(|m| *m != FireMode::All)) {
                h.u32(f.active as u32);
                h.u32(f.mode() as u32);
                // the other groups' modes are state too, but only once one is changed (so a single changed mode hashes as it always did)
                for (g, m) in f.modes.iter().enumerate().filter(|(g, m)| **m != FireMode::All && *g != f.active as usize % GROUP_COUNT) {
                    h.u32(g as u32);
                    h.u32(*m as u32);
                }
            }
        }
        for s in &self.last_seq {
            h.u32(*s);
        }
        for (name, st) in self.rng.states() {
            h.str(name);
            h.u64(st);
        }
        h.finish()
    }
}

fn hash_prey(h: &mut StateHasher, p: crate::projectile::Prey) {
    match p {
        crate::projectile::Prey::Bot(j) => h.u32(0x10_0000 + j as u32),
        crate::projectile::Prey::Vehicle(id) => h.u32(0x20_0000 + id),
    }
}
