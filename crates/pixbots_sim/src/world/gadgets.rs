//! The player's gadgets and power: smoke, decoys, cloak, shield, boosts, heat and the heal beacon.

use super::*;

impl World {
    /// Turn heat on for the player (or off with `None`, the default).
    pub fn set_heat(&mut self, h: Option<HeatSpec>) {
        let n = h.as_ref().map_or(0, |h| h.budgets.len());
        self.heat = h;
        self.heat_level = vec![0.0; n];
        self.heat_vent = vec![0; n];
    }

    /// The part mount `k` of the player sits on, if heat is on.
    pub(super) fn heat_part(&self, k: usize) -> Option<usize> {
        self.heat.as_ref().and_then(|h| h.part_of_mount.get(k)).map(|p| *p as usize).filter(|p| *p < self.heat_level.len())
    }

    /// A shot of `damage` from player mount `k` makes heat; a part that passes its threshold vents.
    pub(super) fn add_heat(&mut self, k: usize, damage: f32) {
        let (Some(part), Some(h)) = (self.heat_part(k), self.heat.as_ref()) else { return };
        let add = damage / (h.k * h.budgets[part].max(1.0));
        self.heat_level[part] += add;
        if self.heat_level[part] >= 1.0 {
            self.heat_vent[part] = VENT_TICKS;
            self.heat_level[part] = VENT_RESET;
        }
    }

    pub(super) fn step_heat(&mut self) {
        for l in self.heat_level.iter_mut() {
            *l = (*l - DT).max(0.0);
        }
        for v in self.heat_vent.iter_mut() {
            *v = v.saturating_sub(1);
        }
    }

    /// Turn enemy power scaling on (or off with `None`, the default): see `PowerScaling`.
    pub fn set_power_scaling(&mut self, p: Option<PowerScaling>) {
        self.power = p;
        self.power_dps = 0.0;
        self.power_ehp = 0.0;
        self.enemy_dmg_mult = 1.0;
        self.cap_scale = 1.0;
    }

    /// The player's power now: volley damage per second of the mounts, and the body's health plus its shield pool.
    fn player_power_now(&self) -> (f32, f32) {
        let dps: f32 = self.mounts.first().map_or(0.0, |m| m.iter().map(|m| m.damage / m.interval.max(0.01)).sum());
        let ehp = self.bodies.first().and_then(|b| b.as_ref()).map_or(0.0, |b| b.max_hp()) + self.shield_max;
        (dps, ehp)
    }

    /// At a wave's start: smooth the player's power and return (enemy hp multiplier, enemy damage multiplier); (1, 1) with scaling off.
    pub(super) fn power_multipliers(&mut self) -> (f32, f32) {
        let Some(p) = self.power else { return (1.0, 1.0) };
        let (dps, ehp) = self.player_power_now();
        // rising at once, falling at most 20% a wave
        self.power_dps = dps.max(self.power_dps * 0.8);
        self.power_ehp = ehp.max(self.power_ehp * 0.8);
        let hp = ((self.power_dps.max(1.0) / p.ref_dps.max(1.0)).sqrt() * p.factor).clamp(0.5, p.ceiling.max(1.0));
        let dmg = ((self.power_ehp.max(1.0) / p.ref_ehp.max(1.0)).sqrt() * p.factor).clamp(0.5, p.ceiling.max(1.0));
        self.enemy_dmg_mult = dmg;
        let top = DAMAGE_CAP * hp * p.ref_dps;
        self.cap_scale = if self.damage_cap && self.power_dps > top { top / self.power_dps } else { 1.0 };
        (hp, dmg)
    }

    /// The player's Cloak Generator: seconds of cloak in a full charge (None = no generator). The charge starts full.
    /// The cloak's power (2026-11-27, the user: more power in should mean a better cloak): its refill speed (1 the standard) and the range
    /// a foe must close to before it notices the cloaked bot (metres; 0 the standard).
    /// Fit (or take off) the Smoke Grenade; it starts full.
    pub fn set_smoke(&mut self, spec: Option<crate::smoke::SmokeSpec>) {
        self.smoke = spec.filter(|s| s.recharge.is_finite() && s.radius.is_finite() && s.duration.is_finite());
        self.smoke_charge = if self.smoke.is_some() { 1.0 } else { 0.0 };
    }

    /// The smoke clouds on the table now.
    pub fn clouds(&self) -> &[crate::smoke::SmokeCloud] {
        &self.clouds
    }

    /// Refill the grenade, drop one on the press when full, age the clouds, and mark who stands in smoke.
    pub(super) fn step_smoke(&mut self, pressed: bool) {
        if let Some(spec) = self.smoke {
            self.smoke_charge = (self.smoke_charge + DT / spec.recharge.max(0.5)).min(1.0);
            if pressed && self.smoke_charge >= 1.0 && !self.mechs[0].dead {
                self.smoke_charge = 0.0;
                let p = self.mechs[0].pos;
                self.clouds.push(crate::smoke::SmokeCloud { pos: [p[0], 0.0, p[2]], radius: spec.radius, ttl: spec.duration, life: spec.duration });
            }
        }
        for c in &mut self.clouds {
            c.ttl -= DT;
        }
        self.clouds.retain(|c| c.ttl > 0.0);
        for k in 0..self.mechs.len() {
            let p = self.mechs[k].pos;
            self.mechs[k].smoked = !self.mechs[k].dead && self.clouds.iter().any(|c| c.covers(p));
        }
    }

    /// The player's utility tiles: movement multipliers (acceleration, turning, top speed), the Anchor's hold on an enemy vortex (0..1),
    /// Reactive Plating's counter-hit share, and whether a Phase Shifter works.
    pub fn set_utility(&mut self, agility: (f32, f32, f32), anchor: f32, reactive: Option<f32>, phase: bool) {
        let ok = |x: f32| if x.is_finite() { x.clamp(0.5, 3.0) } else { 1.0 };
        self.agility = (ok(agility.0), ok(agility.1), ok(agility.2));
        self.anchor = if anchor.is_finite() { anchor.clamp(0.0, 0.95) } else { 0.0 };
        self.reactive = reactive.filter(|r| r.is_finite()).map(|r| r.clamp(0.0, 2.0));
        self.phase = phase;
        if !phase {
            self.phase_drain = 0.0;
        }
    }

    /// The share of its power the player's bot still has: a Phase Shifter used inside the table's pieces drains every system (2026-11-28,
    /// the user: weapons, cloak, jumpjets, shields, everything).
    pub fn power_left(&self) -> f32 {
        1.0 - self.phase_drain
    }

    /// The player's new tiles (`pixbots_build::gadgets`).
    pub fn set_gadgets(&mut self, g: crate::weapons::Gadgets) {
        self.gadgets = g;
        let gens: Vec<_> = g.decoy_gens.iter().flatten().copied().collect();
        if gens.is_empty() {
            if let Some((_, _)) = g.decoy {
                self.decoy_cds = vec![0.0];
            } else {
                self.decoy = None;
                self.decoys.clear();
                self.decoy_cds.clear();
            }
        } else {
            self.decoy_cds = gens.iter().map(|d| d.phase).collect();
        }
    }

    /// One tick of the new tiles: the Capacitor primes between waves, the decoy comes and goes, the point-defence turret shoots down a shot
    /// that comes close, and the tractor beam pulls the enemy in the aim.
    pub(super) fn step_gadgets(&mut self) {
        let g = self.gadgets;
        self.tractor_fx = None;
        if self.director.phase != Phase::Fighting {
            self.cap_ready = g.capacitor.is_some();
        }
        let Some(me) = self.mechs.first().copied() else { return };
        let enemies = self.mechs.iter().any(|e| !e.dead && e.team != me.team);
        // decoys: walk opposite to the player (180 deg, or evenly fanned around 180 deg if multiple spawn together)
        let decoy_speed = MAX_SPEED * self.mobility.first().map_or(1.0, |m| m.speed) * 0.85 * me.s().max(0.3);
        for d in &mut self.decoys {
            d.2 -= DT;
            let nxt = self.layout.clamp_inset(d.0[0] + d.1.dsin() * decoy_speed * DT, d.0[2] - d.1.dcos() * decoy_speed * DT, 8.0);
            d.0[0] = nxt[0];
            d.0[2] = nxt[1];
        }
        self.decoys.retain(|d| d.2 > 0.0);
        let gens: Vec<crate::weapons::DecoyGenSpec> = {
            let v: Vec<_> = g.decoy_gens.iter().flatten().copied().collect();
            if !v.is_empty() {
                v
            } else if let Some((every, lasts)) = g.decoy {
                vec![crate::weapons::DecoyGenSpec { interval: every, duration: lasts, phase: 0.0, group: 0 }]
            } else {
                Vec::new()
            }
        };
        if !gens.is_empty() {
            if self.decoy_cds.len() != gens.len() {
                self.decoy_cds = gens.iter().map(|d| d.phase).collect();
            }
            let mut firing = Vec::new();
            for (gi, spec) in gens.iter().enumerate() {
                self.decoy_cds[gi] -= DT;
                if !enemies || me.dead {
                    self.decoy_cds[gi] = self.decoy_cds[gi].max(0.0); // nobody to fool: ready, not saving up a burst of them
                }
                if self.decoy_cds[gi] <= 0.0 && enemies && !me.dead {
                    self.decoy_cds[gi] += spec.interval.max(0.1);
                    firing.push(spec.duration);
                }
            }
            if !firing.is_empty() {
                let base_yaw = me.leg_yaw + std::f32::consts::PI;
                let n = firing.len();
                for (k, dur) in firing.into_iter().enumerate() {
                    let yaw = if n == 1 { base_yaw } else { base_yaw + (k as f32 - (n as f32 - 1.0) * 0.5) * 0.45 };
                    self.decoys.push((me.pos, yaw, dur));
                }
                let rng = self.rng.stream("decoy");
                for v in &mut self.vehicles {
                    v.decoy_fooled = v.team != 0 && rng.next_f32() < 0.75;
                }
            }
        }
        self.decoy = self.decoys.first().map(|d| (d.0, d.2));
        // point defence: the nearest enemy shot inside its reach is shot down
        if let Some((reach, every)) = g.point_defence {
            self.pd_cd -= DT;
            if self.pd_cd <= 0.0 && !me.dead {
                let r = reach * me.s().max(0.3);
                let chest = [me.pos[0], me.pos[1] + 10.0 * me.s() - me.drop, me.pos[2]];
                let best = self
                    .shots
                    .iter()
                    .enumerate()
                    .filter(|(_, sh)| self.team_of(sh.owner as usize) != me.team)
                    .map(|(k, sh)| (k, ((sh.pos[0] - chest[0]).powi(2) + (sh.pos[1] - chest[1]).powi(2) + (sh.pos[2] - chest[2]).powi(2)).sqrt()))
                    .filter(|(_, d)| *d <= r)
                    .min_by(|a, b| a.1.total_cmp(&b.1));
                if let Some((k, _)) = best {
                    let sh = self.shots.swap_remove(k);
                    self.arcs.push((chest, sh.pos));
                    self.impacts.push(sh.pos);
                    self.pd_cd = every;
                }
            }
        }
        // the tractor beam: the enemy bot nearest the aim line, within reach, is drawn in (never closer than arm's length)
        if let Some((reach, pull)) = g.tractor {
            if !me.dead {
                let (sy, cy) = me.aim_yaw.dsin_cos();
                let fwd = [sy, -cy];
                let best = (1..self.mechs.len())
                    .filter(|&j| !self.mechs[j].dead && self.mechs[j].team != me.team)
                    .filter_map(|j| {
                        let e = self.mechs[j];
                        let (dx, dz) = (e.pos[0] - me.pos[0], e.pos[2] - me.pos[2]);
                        let d = dx.dhypot(dz);
                        let cos = (dx * fwd[0] + dz * fwd[1]) / d.max(1e-3);
                        (d <= reach * me.s() && cos > 0.985).then_some((j, d))
                    })
                    .min_by(|a, b| a.1.total_cmp(&b.1));
                if let Some((j, d)) = best {
                    let e = self.mechs[j];
                    let keep = (me.radius() + e.radius()) * 1.5;
                    if d > keep {
                        let step = (pull * me.s() * DT).min(d - keep);
                        let (ux, uz) = ((me.pos[0] - e.pos[0]) / d, (me.pos[2] - e.pos[2]) / d);
                        let p = self.layout.clamp(e.pos[0] + ux * step, e.pos[2] + uz * step);
                        self.mechs[j].pos[0] = p[0];
                        self.mechs[j].pos[2] = p[1];
                    }
                    self.tractor_fx = Some(([me.pos[0], me.pos[1] + 10.0 * me.s(), me.pos[2]], [e.pos[0], e.pos[1] + 8.0 * e.s(), e.pos[2]]));
                }
            }
        }
        self.ram_cd = (self.ram_cd - DT).max(0.0);
    }

    /// Counter-hits from Reactive Plating land after the tick's damage (so they never chain).
    pub(super) fn step_reactive(&mut self) {
        for (j, dmg) in std::mem::take(&mut self.reactive_queue) {
            let (Some(e), Some(me)) = (self.mechs.get(j).copied(), self.mechs.first().copied()) else { continue };
            if e.dead || self.bodies[j].is_none() {
                continue;
            }
            let c = [e.pos[0], e.pos[1] + 8.0 * e.s() - e.drop, e.pos[2]];
            let to = [me.pos[0] - c[0], 0.0, me.pos[2] - c[2]];
            let l = to[0].dhypot(to[2]).max(1e-3);
            let at = [c[0] + to[0] / l * e.radius() * 0.6, c[1], c[2] + to[2] / l * e.radius() * 0.6];
            self.blasts.push(Blast { pos: at, radius: 4.0 * e.s().max(0.5), kind: WeaponKind::Explosive });
            self.contact_damage(0, j, at, dmg, 6);
        }
    }

    pub fn set_cloak_power(&mut self, recharge: f32, detect: f32) {
        self.cloak_recharge = if recharge.is_finite() { recharge.clamp(0.1, 10.0) } else { 1.0 };
        self.cloak_detect = if detect.is_finite() { detect.clamp(0.0, crate::ai::CLOAK_DETECT) } else { 0.0 };
    }

    pub fn set_cloak(&mut self, seconds: Option<f32>) {
        self.cloak = seconds;
        self.cloak_charge = seconds.unwrap_or(0.0);
        self.cloaked = false;
        self.mechs[0].stealth = 0.0;
    }

    pub(super) fn break_cloak(&mut self) {
        if self.cloaked {
            self.cloaked = false;
            self.ambush = AMBUSH_TICKS;
            self.cloak_idle = 0;
            self.mechs[0].stealth = 0.0;
        }
    }

    /// The cloak: a press toggles it, it drains while on and recharges after a pause, firing breaks it, and the moment it breaks opens a short
    /// window of heavy damage.
    pub(super) fn step_cloak(&mut self, toggled: bool) {
        self.ambush = self.ambush.saturating_sub(1);
        let Some(secs) = self.cloak else { return };
        if self.mechs[0].dead {
            self.break_cloak();
            return;
        }
        if toggled {
            if self.cloaked {
                self.break_cloak();
            } else if self.cloak_charge >= 1.0 {
                self.cloaked = true;
                self.mechs[0].stealth = 1.0;
                self.mechs[0].detect = self.cloak_detect;
            }
        }
        if self.cloaked {
            self.cloak_charge = (self.cloak_charge - DT).max(0.0);
            if self.cloak_charge <= 0.0 || self.fire[0].trigger || self.fire[0].alpha {
                self.break_cloak();
            }
        } else {
            self.cloak_idle = self.cloak_idle.saturating_add(1);
            if self.cloak_idle >= 2 * TICK_HZ {
                self.cloak_charge = (self.cloak_charge + secs / 10.0 * self.cloak_recharge * self.power_left() * DT).min(secs);
            }
        }
    }

    /// The player's shield pool as a share of the body's hit points (0 = no shield); it fills whole at the next wave start or reboot.
    pub fn set_shield(&mut self, share: f32) {
        self.shield_share = share.max(0.0);
        self.refill_shield();
    }

    pub(super) fn refill_shield(&mut self) {
        let hp = self.bodies.first().and_then(|b| b.as_ref()).map_or(0.0, |b| b.max_hp());
        self.shield_max = hp * self.shield_share;
        self.shield = self.shield_max;
        self.shield_idle = 0;
    }

    /// Give bot `i` what its upgrades add; a bigger shield arrives full.
    pub fn set_boost(&mut self, i: usize, boost: crate::boost::Boost) {
        if i >= self.mechs.len() {
            return;
        }
        let b = self.boosted(i);
        b.shield_now = (b.shield_now + (boost.shield - b.set.shield)).clamp(0.0, boost.shield);
        b.set = boost;
    }

    fn boosted(&mut self, i: usize) -> &mut crate::boost::Boosted {
        if self.boosts.len() <= i {
            self.boosts.resize(i + 1, crate::boost::Boosted::default());
        }
        &mut self.boosts[i]
    }

    pub(super) fn step_boosts(&mut self) {
        for b in self.boosts.iter_mut() {
            b.overdrive = b.overdrive.saturating_sub(1);
            b.bubble = b.bubble.saturating_sub(1);
            b.quiet = b.quiet.saturating_add(1);
            if b.quiet > 3 * TICK_HZ && b.shield_now < b.set.shield {
                b.shield_now = (b.shield_now + b.set.shield * 0.25 * DT).min(b.set.shield);
            }
        }
    }

    /// The whole of bot `i`'s body, in hit points (0 without one): what shields are sized from.
    pub fn body_max_hp(&self, i: usize) -> f32 {
        self.bodies.get(i).and_then(|b| b.as_ref()).map_or(0.0, |b| b.max_hp())
    }

    /// Bot `i` uses an ability; false if it is down.
    pub fn use_ability(&mut self, i: usize, ability: crate::boost::Ability) -> bool {
        use crate::boost::{Ability, BUBBLE_TICKS, OVERDRIVE_TICKS, REPAIR_REACH};
        if self.mechs.get(i).map_or(true, |m| m.dead) {
            return false;
        }
        match ability {
            Ability::Overdrive => self.boosted(i).overdrive = OVERDRIVE_TICKS,
            Ability::Bubble => self.boosted(i).bubble = BUBBLE_TICKS,
            Ability::AirStrike => self.air_strike(i),
            Ability::Repair => {
                let (team, at) = (self.mechs[i].team, self.mechs[i].pos);
                for j in 0..self.mechs.len() {
                    let m = self.mechs[j];
                    if m.dead || m.team != team || (m.pos[0] - at[0]).dhypot(m.pos[2] - at[2]) > REPAIR_REACH {
                        continue;
                    }
                    if let Some(b) = self.bodies[j].as_mut() {
                        let amount = b.max_hp() * 0.5;
                        self.heal_body(j, amount);
                        self.flashes.push([m.pos[0], m.pos[1] + 10.0, m.pos[2]]);
                    }
                }
            }
        }
        true
    }

    /// The shield refills after a few quiet seconds.
    pub(super) fn step_shield(&mut self) {
        if self.shield_max <= 0.0 {
            return;
        }
        self.shield_idle = self.shield_idle.saturating_add(1);
        if self.shield_idle as f32 / TICK_HZ as f32 >= 3.0 && self.shield < self.shield_max {
            self.shield = (self.shield + self.shield_max / (8.0 * TICK_HZ as f32) * self.power_left()).min(self.shield_max);
        }
    }

    /// The player's Heal Beacon (None = no beacon): the share of the body one pulse mends and the seconds between pulses.
    pub fn set_heal_beacon(&mut self, b: Option<(f32, f32)>) {
        self.beacon = b;
        self.heal_cd = 0;
    }

    /// The Heal Beacon: it recharges, and a press (when charged and the core is up) mends a share of the player's body.
    pub(super) fn step_heal(&mut self, pressed: bool) {
        self.heal_cd = self.heal_cd.saturating_sub(1);
        let Some((share, interval)) = self.beacon else { return };
        if !pressed || self.heal_cd > 0 || self.mechs[0].dead || self.director.phase != Phase::Fighting {
            return;
        }
        let at = self.mechs[0].pos;
        let power = self.power_left();
        if let Some(b) = self.bodies[0].as_mut() {
            let amount = b.max_hp() * share * power;
            self.heal_body(0, amount);
        }
        self.heal_cd = (interval * TICK_HZ as f32).round() as u32;
        self.after_damage(0, [at[0], at[1] + 8.0, at[2]], crate::body::Damage::default(), false);
        self.flashes.push([at[0], at[1] + 10.0, at[2]]);
    }
}
