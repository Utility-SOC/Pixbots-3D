//! What bosses and special enemies do: boss moves and charges, enemy cloaks, shields, repair, jamming and smoke.

use super::*;

/// The wave's bosses.
#[derive(Default)]
pub(super) struct Bosses {
    /// The wave's bosses and where each is in its cycle of telegraphed moves (P3.2): (mech index, state).
    pub(super) active: Vec<(usize, crate::boss::BossState)>,
    /// The bosses' learned tuning this wave (from the plan), each boss's last move (for crediting its damage) and the scouts summoned. Not hashed.
    pub(super) tune: Option<[f32; 4]>,
    pub(super) moves: Vec<(usize, u8)>,
    pub(super) summoned: Vec<usize>,
    pub(super) air: u32,
    pub(super) lanes: Vec<BossLane>,
}

impl World {
    pub fn set_jammer(&mut self, field: Option<(f32, f32)>) {
        self.tiles.jam = field;
    }

    /// How much worse bot `i` aims: 1 outside the player's jammer field, up to 1 + 6 x strength at the player.
    pub(super) fn jam_blur(&self, i: usize) -> f32 {
        let Some((radius, strength)) = self.tiles.jam else { return 1.0 };
        let (p, m) = (self.mechs[0].pos, self.mechs[i].pos);
        let d = (p[0] - m[0]).dhypot(p[2] - m[2]);
        if i == 0 || d > radius {
            1.0
        } else {
            1.0 + 6.0 * strength * (1.0 - 0.5 * d / radius)
        }
    }

    /// Enemies with a Smoke Grenade pop it when hurt below half (once every `ENEMY_SMOKE_EVERY` seconds) and fight from inside the cloud.
    pub(super) fn step_enemy_smoke(&mut self) {
        for j in 1..self.mechs.len().min(self.esys.len()) {
            if !self.esys[j].smoke {
                continue;
            }
            self.esys[j].smoke_cd = (self.esys[j].smoke_cd - DT).max(0.0);
            let m = self.mechs[j];
            if !m.dead && m.integrity < 0.5 && self.esys[j].smoke_cd <= 0.0 && self.director.phase == Phase::Fighting {
                self.esys[j].smoke_cd = ENEMY_SMOKE_EVERY;
                self.smoke.clouds.push(crate::smoke::SmokeCloud { pos: [m.pos[0], 0.0, m.pos[2]], radius: 30.0 * m.s().max(0.3), ttl: 5.0, life: 5.0 });
            }
        }
    }

    /// The bosses' moves (P3.2): each cycles idle, a one-second tell, then a ring of shots, a charge at the player, or (from wave 50) a summons of two scouts.
    pub(super) fn step_bosses(&mut self) {
        if self.bosses.active.is_empty() {
            return;
        }
        let wave = self.director.wave;
        let mut events: Vec<(usize, crate::boss::Event)> = Vec::new();
        for (idx, st) in self.bosses.active.iter_mut() {
            if self.mechs.get(*idx).is_none_or(|m| m.dead) {
                continue;
            }
            let e = match self.bosses.tune {
                Some(t) => st.step_tuned(wave, self.rng.stream("boss").next_f32(), Some(t)),
                None => st.step(wave),
            };
            if let Some(e) = e {
                events.push((*idx, e));
            }
        }
        self.step_boss_charges();
        for (idx, e) in events {
            let crate::boss::Event::Fire(mv) = e else { continue };
            let pos = self.mechs[idx].pos;
            // what the move does to the player is credited to it until the boss's next move (the War Room's bosses learn from it)
            self.waves.tel.boss_moves[mv as usize].1 += 1;
            self.bosses.moves.retain(|b| b.0 != idx);
            self.bosses.moves.push((idx, mv as u8));
            // on some of its moves a boss calls in a squadron (vehicles on)
            self.bosses.air += 1;
            if self.vehicles_enabled && self.boss_calls_on(self.bosses.air) {
                self.boss_squadron(pos);
            }
            match mv {
                crate::boss::Move::Ring => {
                    let per = self.mounts.get(idx).filter(|m| !m.is_empty()).map_or(100.0, |m| m.iter().map(|x| x.damage).sum::<f32>() / m.len() as f32);
                    let n = 16 + (wave / 25) as usize;
                    let y = pos[1] + 12.0 * self.mechs[idx].s();
                    for k in 0..n {
                        let a = k as f32 / n as f32 * std::f32::consts::TAU;
                        let speed = crate::projectile::SHOT_SPEED * 0.7;
                        self.flying.shots.push(Shot {
                            pos: [pos[0], y, pos[2]],
                            vel: [a.dsin() * speed, 0.0, -a.dcos() * speed],
                            ttl: SHOT_TTL,
                            owner: idx as u8,
                            kind: 0,
                            dmg: per * 0.5,
                            elem: 1,
                            mix: [0; crate::projectile::SYNERGIES],
                            pierce: 0,
                            seek: false,
                            stray: 0.0,
                            prey: None,
                            area: 0.0,
                            straight: true,
                            procs: 0,
                        });
                    }
                }
                crate::boss::Move::Summon => {
                    // two of the wave's ordinary designs, as tough as the wave's own (never a second boss)
                    let pool: Vec<usize> = (0..self.director.templates.len()).filter(|&k| !self.director.templates[k].boss).collect();
                    if pool.is_empty() {
                        continue;
                    }
                    let hp_mult = self.difficulty.wave_hp_multiplier(wave).min(self.hp_cap) * self.power_multipliers().0;
                    for side in [-1.0f32, 1.0] {
                        let k = pool[self.rng.stream("boss_summon").below(pool.len() as u32) as usize];
                        let t = self.director.templates[k].clone();
                        let at = self.table.layout.clamp_inset(pos[0] + side * 30.0 * self.mechs[idx].s().min(3.0), pos[2], self.table.edge_margin);
                        let (j, _) = self.spawn_design(k, &t, at, self.mechs[idx].leg_yaw, hp_mult, 1.0);
                        self.bosses.summoned.push(j);
                    }
                }
                crate::boss::Move::Charge => {}
            }
        }
        self.bosses.active.retain(|(i, _)| self.mechs.get(*i).is_some_and(|m| !m.dead));
    }

    /// A boss's charge runs down a lane. While it winds up the lane follows the player, for the last `BOSS_LANE_LOCK` of the warning it stands still, and then
    /// the boss runs that lane and nothing else: step out of it and it misses. The first time it meets each foe it hits hard, once, and shoves it.
    fn step_boss_charges(&mut self) {
        use crate::boss::{Move, CHARGE_TICKS};
        for k in 0..self.bosses.active.len() {
            let (idx, st) = self.bosses.active[k];
            let b = self.mechs[idx];
            if b.dead {
                continue;
            }
            if let Some((Move::Charge, share)) = st.tell() {
                let locked = self.bosses.lanes.iter().any(|l| l.boss == idx);
                if share < 1.0 - BOSS_LANE_LOCK || !locked {
                    let t = self.mechs[0].pos;
                    let (dx, dz) = (t[0] - b.pos[0], t[2] - b.pos[2]);
                    let d = dx.dhypot(dz).max(0.01);
                    // it runs on a little past where the player stood
                    let whole = (d + BOSS_LANE_PAST).clamp(BOSS_LANE_MIN, BOSS_LANE_MAX);
                    // cover stops a charge, so the lane that is shown ends there
                    let clear = (1..=(whole / 2.0) as u32).map(|n| n as f32 * 2.0).take_while(|f| {
                        let (gx, gz) = self.table.nav.cell_of(b.pos[0] + dx / d * f, b.pos[2] + dz / d * f);
                        !self.table.nav.is_solid(gx, gz)
                    });
                    let len = clear.last().unwrap_or(0.0);
                    self.bosses.lanes.retain(|l| l.boss != idx);
                    self.bosses.lanes.push(BossLane {
                        boss: idx,
                        from: [b.pos[0], b.pos[2]],
                        dir: [dx / d, dz / d],
                        len,
                        step: whole / (CHARGE_TICKS + 1) as f32,
                        hit: 0,
                    });
                }
                continue;
            }
            if !st.charging() {
                self.bosses.lanes.retain(|l| l.boss != idx);
                continue;
            }
            let Some(n) = self.bosses.lanes.iter().position(|l| l.boss == idx) else { continue };
            let lane = self.bosses.lanes[n];
            let step = lane.step;
            let to = self.table.layout.clamp_inset(b.pos[0] + lane.dir[0] * step, b.pos[2] + lane.dir[1] * step, self.table.edge_margin);
            let (gx, gz) = self.table.nav.cell_of(to[0], to[1]);
            if !self.table.nav.is_solid(gx, gz) {
                self.mechs[idx].pos = [to[0], b.pos[1], to[1]];
            }
            self.mechs[idx].vel = [0.0; 2]; // the charge carries it: its own legs do not turn it off the lane
            let b = self.mechs[idx];
            for j in 0..self.mechs.len().min(64) {
                let e = self.mechs[j];
                if e.dead || e.team == b.team || lane.hit >> j & 1 != 0 || self.bodies[j].is_none() {
                    continue;
                }
                let (dx, dz) = (e.pos[0] - b.pos[0], e.pos[2] - b.pos[2]);
                if dx.dhypot(dz) > b.radius() + e.radius() + 2.0 * b.s() || (e.pos[1] - b.pos[1]).abs() > 14.0 * b.s() {
                    continue;
                }
                self.bosses.lanes[n].hit |= 1 << j;
                let d = dx.dhypot(dz).max(0.01);
                let at = [e.pos[0] - dx / d * e.radius() * 0.6, e.pos[1] + 8.0 * e.s() - e.drop, e.pos[2] - dz / d * e.radius() * 0.6];
                self.flying.blasts.push(Blast { pos: at, radius: 4.0 * b.s(), kind: WeaponKind::Kinetic });
                let dmg = self.bodies[j].as_ref().map_or(0.0, |x| x.max_hp()) * BOSS_RAM_SHARE;
                self.contact_damage(idx, j, at, dmg * self.rule_mult(idx), 7);
                // shoved aside, off the lane, on the side it already stood
                let side = if dx * lane.dir[1] - dz * lane.dir[0] >= 0.0 { 1.0 } else { -1.0 };
                let (sx, sz) = (lane.dir[1] * side + lane.dir[0] * 0.5, -lane.dir[0] * side + lane.dir[1] * 0.5);
                let p = self.table.layout.clamp_inset(
                    e.pos[0] + sx * BOSS_RAM_SHOVE * b.s(),
                    e.pos[2] + sz * BOSS_RAM_SHOVE * b.s(),
                    self.table.edge_margin * e.s(),
                );
                let (gx, gz) = self.table.nav.cell_of(p[0], p[1]);
                if !self.table.nav.is_solid(gx, gz) {
                    self.mechs[j].pos[0] = p[0];
                    self.mechs[j].pos[2] = p[1];
                }
            }
        }
        let bosses = &self.bosses.active;
        self.bosses.lanes.retain(|l| bosses.iter().any(|b| b.0 == l.boss));
    }

    /// Enemy Cloak Generators: a cloaked enemy is only noticed within `CLOAK_DETECT` of a foe (the rest of the sim already honours `stealth`). It cloaks when it has
    /// been unhurt and quiet for `ENEMY_CLOAK_WAIT` and its target is out in the open beyond `ENEMY_CLOAK_FAR`, and drops the cloak to fight: when a foe is within
    /// `CLOAK_DETECT` or it fires, so it closes in unseen and shows itself to strike.
    pub(super) fn step_enemy_cloaks(&mut self) {
        if !self.ecloak.iter().any(|c| c.has) {
            return;
        }
        for i in 0..self.mechs.len().min(self.ecloak.len()) {
            if !self.ecloak[i].has || self.mechs[i].dead {
                continue;
            }
            let me = self.mechs[i].pos;
            let near = self
                .mechs
                .iter()
                .enumerate()
                .filter(|(j, o)| *j != i && !o.dead && o.team != self.mechs[i].team)
                .map(|(_, o)| (o.pos[0] - me[0]).dhypot(o.pos[2] - me[2]))
                .fold(f32::MAX, f32::min);
            let firing = self.fire[i].trigger || self.fire[i].alpha;
            let c = &mut self.ecloak[i];
            c.armed_in = c.armed_in.saturating_sub(1);
            if c.on {
                if near <= crate::ai::CLOAK_DETECT || firing {
                    c.on = false;
                    c.quiet = 0;
                    c.armed_in = CLOAK_REVEAL_TICKS;
                }
            } else {
                c.quiet = if firing { 0 } else { c.quiet.saturating_add(1) };
                if c.quiet >= ENEMY_CLOAK_WAIT && near > ENEMY_CLOAK_FAR && near < f32::MAX {
                    c.on = true;
                }
            }
            self.mechs[i].stealth = self.ecloak[i].on as u32 as f32;
        }
    }

    /// An enemy's support systems from its template: the shield pool is a share of its (scaled) hit points.
    pub(super) fn enemy_sys(t: &EnemyTemplate, hp: f32) -> EnemySys {
        let shield_max = hp * t.shield.max(0.0);
        EnemySys {
            shield: shield_max,
            shield_max,
            idle: 0,
            heal: t.heal.map(|(s, i, r)| (s, (i * TICK_HZ as f32).round().max(1.0) as u32, r)),
            heal_cd: 0,
            jam: t.jam,
            smoke: t.smoke,
            smoke_cd: 0.0,
        }
    }

    /// How far the nearest living enemy jammer has the player's aim fouled, 0 to 1 (strength, fading to nothing at the edge of its radius).
    pub(super) fn jammers_now(&self) -> Vec<(u16, f32)> {
        let mut out = Vec::new();
        if let (Some((r, _)), Some(p)) = (self.tiles.jam, self.mechs.first()) {
            if !p.dead {
                out.push((0, r));
            }
        }
        for (i, e) in self.esys.iter().enumerate() {
            if let (Some((r, _)), Some(m)) = (e.jam, self.mechs.get(i)) {
                if !m.dead && i != 0 {
                    out.push((i as u16, r));
                }
            }
        }
        out
    }

    pub fn jam_on_player(&self) -> f32 {
        let me = self.mechs[0].pos;
        let mut best = 0.0f32;
        for (j, e) in self.esys.iter().enumerate().skip(1) {
            let Some((radius, strength)) = e.jam else { continue };
            if self.mechs.get(j).is_none_or(|m| m.dead || m.team == 0) {
                continue;
            }
            let d = (self.mechs[j].pos[0] - me[0]).dhypot(self.mechs[j].pos[2] - me[2]);
            if d < radius {
                best = best.max(strength * (1.0 - d / radius));
            }
        }
        best
    }

    /// Enemy shields refill after a few quiet seconds; healers pulse and mend every living ally in reach (themselves too).
    /// An enemy whose guns were all shot off does neither: a last one that could not fight but kept mending itself held the wave open for ever.
    pub(super) fn step_enemy_support(&mut self) {
        if !self.esys.iter().any(|e| e.active()) {
            return;
        }
        for j in 1..self.esys.len().min(self.mechs.len()) {
            if self.mechs[j].dead || !self.esys[j].active() || !self.armed(j) {
                continue;
            }
            let e = &mut self.esys[j];
            if e.shield_max > 0.0 {
                e.idle = e.idle.saturating_add(1);
                if e.idle as f32 / TICK_HZ as f32 >= 3.0 && e.shield < e.shield_max {
                    e.shield = (e.shield + e.shield_max / (8.0 * TICK_HZ as f32)).min(e.shield_max);
                }
            }
            let Some((share, interval, radius)) = e.heal else { continue };
            e.heal_cd = e.heal_cd.saturating_sub(1);
            if e.heal_cd > 0 || self.director.phase != Phase::Fighting {
                continue;
            }
            e.heal_cd = interval;
            let (at, team) = (self.mechs[j].pos, self.mechs[j].team);
            for k in 1..self.mechs.len() {
                if self.mechs[k].dead || self.mechs[k].team != team {
                    continue;
                }
                let d = (self.mechs[k].pos[0] - at[0]).dhypot(self.mechs[k].pos[2] - at[2]);
                if d <= radius {
                    if let Some(b) = self.bodies[k].as_mut() {
                        let amount = b.max_hp() * share;
                        self.heal_body(k, amount);
                    }
                }
            }
            self.events.flashes.push([at[0], at[1] + 10.0, at[2]]);
        }
    }
}
