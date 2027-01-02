//! The player's gadgets and power: smoke, decoys, cloak, shield, boosts, heat and the heal beacon.

use super::*;

/// The player's Cloak Generator.
pub(super) struct PlayerCloak {
    /// The player's Cloak Generator: seconds a full charge lasts (None = none), the charge left (seconds), whether it is on, ticks since it last
    /// went off (it recharges after a pause), the ambush window left, and the last tick's key.
    pub(super) seconds: Option<f32>,
    pub(super) charge: f32,
    /// How fast the cloak refills (1 the standard) and how close a foe must come to see through it (metres): set from the power reaching it.
    pub(super) recharge: f32,
    pub(super) detect: f32,
    pub(super) on: bool,
    pub(super) idle: u32,
    pub(super) ambush: u32,
    pub(super) prev: bool,
    /// Shadow's own cloak: firing does not break it, it drains this many times as fast instead (None: an ordinary one, which firing breaks). And
    /// whether the bot has fired from under it since it went on.
    pub(super) firing: Option<f32>,
    pub(super) fired: bool,
}

impl Default for PlayerCloak {
    fn default() -> Self {
        Self { seconds: None, charge: 0.0, recharge: 1.0, detect: 0.0, on: false, idle: 0, ambush: 0, prev: false, firing: None, fired: false }
    }
}

/// The Smoke Grenade and the clouds on the table.
#[derive(Default)]
pub(super) struct SmokeState {
    /// The Smoke Grenade: what it gives, its charge (0..1), the button last tick, and the clouds on the table.
    pub(super) spec: Option<crate::smoke::SmokeSpec>,
    pub(super) charge: f32,
    pub(super) prev: bool,
    pub(super) clouds: Vec<crate::smoke::SmokeCloud>,
}

/// The player's shield.
#[derive(Default)]
pub(super) struct PlayerShield {
    /// The player's shield: the pool as a share of the body's hit points, its size and what is left (hit points), and ticks since a hit.
    pub(super) share: f32,
    pub(super) max: f32,
    pub(super) left: f32,
    pub(super) idle: u32,
}

/// The player's Heal Beacon.
#[derive(Default)]
pub(super) struct HealBeacon {
    /// The player's Heal Beacon: (share of the body one pulse mends, seconds between pulses), the ticks until the next pulse, and the last tick's key.
    pub(super) spec: Option<(f32, f32)>,
    pub(super) cd: u32,
    pub(super) prev: bool,
}

/// What the player's utility tiles give.
pub(super) struct UtilityTiles {
    /// The player's utility tiles (`pixbots_build::utility`): movement (acceleration, turning, top speed), the Anchor's hold, Reactive Plating's
    /// share, a working Phase Shifter and how far its use has drained the bot's power (0 none), and counter-hits waiting to land.
    pub(super) agility: (f32, f32, f32),
    pub(super) anchor: f32,
    pub(super) reactive: Option<f32>,
    pub(super) reactive_queue: Vec<(usize, f32)>,
    pub(super) phase: bool,
    pub(super) phase_drain: f32,
    /// Extra pickup reach (metres) from the player's magnets.
    pub(super) magnet: f32,
    /// The player's jammer field: radius and strength. Enemies inside it aim worse.
    pub(super) jam: Option<(f32, f32)>,
}

impl Default for UtilityTiles {
    fn default() -> Self {
        Self { agility: (1.0, 1.0, 1.0), anchor: 0.0, reactive: None, reactive_queue: Vec::new(), phase: false, phase_drain: 0.0, magnet: 0.0, jam: None }
    }
}

/// The player's gadget tiles at work.
#[derive(Default)]
pub(super) struct GadgetState {
    /// The new tiles (`Gadgets`): the Capacitor primed for the next wave's first volley, the decoy on the table (where, seconds left) and the
    /// next one's countdown, the point-defence and ram cooldowns, and the tractor beam's line this tick (cosmetic).
    pub(super) spec: crate::weapons::Gadgets,
    pub(super) cap_ready: bool,
    pub(super) decoy: Option<([f32; 3], f32)>,
    pub(super) decoys: Vec<([f32; 3], f32, f32)>, // (pos, yaw, ttl)
    pub(super) decoy_cds: Vec<f32>,
    pub(super) pd_cd: f32,
    pub(super) ram_cd: f32,
    pub(super) tractor_fx: Option<([f32; 3], [f32; 3])>,
}

/// Heat, per part of the player's bot.
#[derive(Default)]
pub(super) struct HeatState {
    /// Heat (P3.6): off unless set; each part's level (1.0 vents) and ticks left of its vent.
    pub(super) spec: Option<HeatSpec>,
    pub(super) level: Vec<f32>,
    pub(super) vent: Vec<u32>,
}

/// How enemy power follows the player's, and the damage cap.
pub(super) struct Scaling {
    /// Enemy power scaling (P2.3): off unless set; the smoothed player power it tracks, and the damage multiplier it gives this wave's enemy shots.
    pub(super) spec: Option<PowerScaling>,
    pub(super) dps: f32,
    pub(super) ehp: f32,
    pub(super) enemy_dmg_mult: f32,
    /// The damage cap switch, and what it scales the player's damage by this wave (1: not biting).
    pub(super) damage_cap: bool,
    pub(super) cap_scale: f32,
}

impl Default for Scaling {
    fn default() -> Self {
        Self { spec: None, dps: 0.0, ehp: 0.0, enemy_dmg_mult: 1.0, damage_cap: false, cap_scale: 1.0 }
    }
}

impl World {
    /// Turn heat on for the player (or off with `None`, the default).
    pub fn set_heat(&mut self, h: Option<HeatSpec>) {
        let n = h.as_ref().map_or(0, |h| h.budgets.len());
        self.heat.spec = h;
        self.heat.level = vec![0.0; n];
        self.heat.vent = vec![0; n];
    }

    /// The part mount `k` of the player sits on, if heat is on.
    pub(super) fn heat_part(&self, k: usize) -> Option<usize> {
        self.heat.spec.as_ref().and_then(|h| h.part_of_mount.get(k)).map(|p| *p as usize).filter(|p| *p < self.heat.level.len())
    }

    /// A shot of `damage` from player mount `k` makes heat; a part that passes its threshold vents.
    pub(super) fn add_heat(&mut self, k: usize, damage: f32) {
        let (Some(part), Some(h)) = (self.heat_part(k), self.heat.spec.as_ref()) else { return };
        let add = damage / (h.k * h.budgets[part].max(1.0));
        self.heat.level[part] += add;
        if self.heat.level[part] >= 1.0 {
            self.heat.vent[part] = VENT_TICKS;
            self.heat.level[part] = VENT_RESET;
        }
    }

    pub(super) fn step_heat(&mut self) {
        for l in self.heat.level.iter_mut() {
            *l = (*l - DT).max(0.0);
        }
        for v in self.heat.vent.iter_mut() {
            *v = v.saturating_sub(1);
        }
    }

    /// Turn enemy power scaling on (or off with `None`, the default): see `PowerScaling`.
    pub fn set_power_scaling(&mut self, p: Option<PowerScaling>) {
        self.scaling.spec = p;
        self.scaling.dps = 0.0;
        self.scaling.ehp = 0.0;
        self.scaling.enemy_dmg_mult = 1.0;
        self.scaling.cap_scale = 1.0;
    }

    /// The player's power now: volley damage per second of the mounts, and the body's health plus its shield pool.
    fn player_power_now(&self) -> (f32, f32) {
        let dps: f32 = self.mounts.first().map_or(0.0, |m| m.iter().map(|m| m.damage / m.interval.max(0.01)).sum());
        let ehp = self.bodies.first().and_then(|b| b.as_ref()).map_or(0.0, |b| b.max_hp()) + self.shield.max;
        (dps, ehp)
    }

    /// At a wave's start: smooth the player's power and return (enemy hp multiplier, enemy damage multiplier); (1, 1) with scaling off.
    pub(super) fn power_multipliers(&mut self) -> (f32, f32) {
        let Some(p) = self.scaling.spec else { return (1.0, 1.0) };
        let (dps, ehp) = self.player_power_now();
        // rising at once, falling at most 20% a wave
        self.scaling.dps = dps.max(self.scaling.dps * 0.8);
        self.scaling.ehp = ehp.max(self.scaling.ehp * 0.8);
        let hp = ((self.scaling.dps.max(1.0) / p.ref_dps.max(1.0)).sqrt() * p.factor).clamp(0.5, p.ceiling.max(1.0));
        let dmg = ((self.scaling.ehp.max(1.0) / p.ref_ehp.max(1.0)).sqrt() * p.factor).clamp(0.5, p.ceiling.max(1.0));
        self.scaling.enemy_dmg_mult = dmg;
        let top = DAMAGE_CAP * hp * p.ref_dps;
        self.scaling.cap_scale = if self.scaling.damage_cap && self.scaling.dps > top { top / self.scaling.dps } else { 1.0 };
        (hp, dmg)
    }

    /// The player's Cloak Generator: seconds of cloak in a full charge (None = no generator). The charge starts full.
    /// The cloak's power (2026-11-27, the user: more power in should mean a better cloak): its refill speed (1 the standard) and the range
    /// a foe must close to before it notices the cloaked bot (metres; 0 the standard).
    /// Fit (or take off) the Smoke Grenade; it starts full.
    pub fn set_smoke(&mut self, spec: Option<crate::smoke::SmokeSpec>) {
        self.smoke.spec = spec.filter(|s| s.recharge.is_finite() && s.radius.is_finite() && s.duration.is_finite());
        self.smoke.charge = if self.smoke.spec.is_some() { 1.0 } else { 0.0 };
    }

    /// The smoke clouds on the table now.
    pub fn clouds(&self) -> &[crate::smoke::SmokeCloud] {
        &self.smoke.clouds
    }

    /// Refill the grenade, drop one on the press when full, age the clouds, and mark who stands in smoke.
    pub(super) fn step_smoke(&mut self, pressed: bool) {
        if let Some(spec) = self.smoke.spec {
            self.smoke.charge = (self.smoke.charge + DT / spec.recharge.max(0.5)).min(1.0);
            if pressed && self.smoke.charge >= 1.0 && !self.mechs[0].dead {
                self.smoke.charge = 0.0;
                let p = self.mechs[0].pos;
                self.smoke.clouds.push(crate::smoke::SmokeCloud { pos: [p[0], 0.0, p[2]], radius: spec.radius, ttl: spec.duration, life: spec.duration });
            }
        }
        for c in &mut self.smoke.clouds {
            c.ttl -= DT;
        }
        self.smoke.clouds.retain(|c| c.ttl > 0.0);
        for k in 0..self.mechs.len() {
            let p = self.mechs[k].pos;
            self.mechs[k].smoked = !self.mechs[k].dead && self.smoke.clouds.iter().any(|c| c.covers(p));
        }
    }

    /// The player's utility tiles: movement multipliers (acceleration, turning, top speed), the Anchor's hold on an enemy vortex (0..1),
    /// Reactive Plating's counter-hit share, and whether a Phase Shifter works.
    pub fn set_utility(&mut self, agility: (f32, f32, f32), anchor: f32, reactive: Option<f32>, phase: bool) {
        let ok = |x: f32| if x.is_finite() { x.clamp(0.5, 3.0) } else { 1.0 };
        self.tiles.agility = (ok(agility.0), ok(agility.1), ok(agility.2));
        self.tiles.anchor = if anchor.is_finite() { anchor.clamp(0.0, 0.95) } else { 0.0 };
        self.tiles.reactive = reactive.filter(|r| r.is_finite()).map(|r| r.clamp(0.0, 2.0));
        self.tiles.phase = phase;
        if !phase {
            self.tiles.phase_drain = 0.0;
        }
    }

    /// The share of its power the player's bot still has: a Phase Shifter used inside the table's pieces drains every system (2026-11-28,
    /// the user: weapons, cloak, jumpjets, shields, everything).
    pub fn power_left(&self) -> f32 {
        1.0 - self.tiles.phase_drain
    }

    /// The player's new tiles (`pixbots_build::gadgets`).
    pub fn set_gadgets(&mut self, g: crate::weapons::Gadgets) {
        self.gadgets.spec = g;
        let gens: Vec<_> = g.decoy_gens.iter().flatten().copied().collect();
        if gens.is_empty() {
            if let Some((_, _)) = g.decoy {
                self.gadgets.decoy_cds = vec![0.0];
            } else {
                self.gadgets.decoy = None;
                self.gadgets.decoys.clear();
                self.gadgets.decoy_cds.clear();
            }
        } else {
            self.gadgets.decoy_cds = gens.iter().map(|d| d.phase).collect();
        }
    }

    /// One tick of the new tiles: the Capacitor primes between waves, the decoy comes and goes, the point-defence turret shoots down a shot
    /// that comes close, and the tractor beam pulls the enemy in the aim.
    pub(super) fn step_gadgets(&mut self) {
        let g = self.gadgets.spec;
        self.gadgets.tractor_fx = None;
        if self.director.phase != Phase::Fighting {
            self.gadgets.cap_ready = g.capacitor.is_some();
        }
        let Some(me) = self.mechs.first().copied() else { return };
        let enemies = self.mechs.iter().any(|e| !e.dead && e.team != me.team);
        // decoys: walk opposite to the player (180 deg, or evenly fanned around 180 deg if multiple spawn together)
        let decoy_speed = MAX_SPEED * self.mobility.first().map_or(1.0, |m| m.speed) * 0.85 * me.s().max(0.3);
        for d in &mut self.gadgets.decoys {
            d.2 -= DT;
            let nxt = self.table.layout.clamp_inset(d.0[0] + d.1.dsin() * decoy_speed * DT, d.0[2] - d.1.dcos() * decoy_speed * DT, 8.0);
            d.0[0] = nxt[0];
            d.0[2] = nxt[1];
        }
        self.gadgets.decoys.retain(|d| d.2 > 0.0);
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
            if self.gadgets.decoy_cds.len() != gens.len() {
                self.gadgets.decoy_cds = gens.iter().map(|d| d.phase).collect();
            }
            let mut firing = Vec::new();
            for (gi, spec) in gens.iter().enumerate() {
                self.gadgets.decoy_cds[gi] -= DT;
                if !enemies || me.dead {
                    self.gadgets.decoy_cds[gi] = self.gadgets.decoy_cds[gi].max(0.0);
                    // nobody to fool: ready, not saving up a burst of them
                }
                if self.gadgets.decoy_cds[gi] <= 0.0 && enemies && !me.dead {
                    self.gadgets.decoy_cds[gi] += spec.interval.max(0.1);
                    firing.push(spec.duration);
                }
            }
            if !firing.is_empty() {
                let base_yaw = me.leg_yaw + std::f32::consts::PI;
                let n = firing.len();
                for (k, dur) in firing.into_iter().enumerate() {
                    let yaw = if n == 1 { base_yaw } else { base_yaw + (k as f32 - (n as f32 - 1.0) * 0.5) * 0.45 };
                    self.gadgets.decoys.push((me.pos, yaw, dur));
                }
                let rng = self.rng.stream("decoy");
                for v in &mut self.vehicles {
                    v.decoy_fooled = v.team != 0 && rng.next_f32() < 0.75;
                }
            }
        }
        self.gadgets.decoy = self.gadgets.decoys.first().map(|d| (d.0, d.2));
        // point defence: the nearest enemy shot inside its reach is shot down
        if let Some((reach, every)) = g.point_defence {
            self.gadgets.pd_cd -= DT;
            if self.gadgets.pd_cd <= 0.0 && !me.dead {
                let r = reach * me.s().max(0.3);
                let chest = [me.pos[0], me.pos[1] + 10.0 * me.s() - me.drop, me.pos[2]];
                let best = self
                    .flying
                    .shots
                    .iter()
                    .enumerate()
                    .filter(|(_, sh)| self.team_of(sh.owner as usize) != me.team)
                    .map(|(k, sh)| (k, ((sh.pos[0] - chest[0]).powi(2) + (sh.pos[1] - chest[1]).powi(2) + (sh.pos[2] - chest[2]).powi(2)).sqrt()))
                    .filter(|(_, d)| *d <= r)
                    .min_by(|a, b| a.1.total_cmp(&b.1));
                if let Some((k, _)) = best {
                    let sh = self.flying.shots.swap_remove(k);
                    self.events.arcs.push((chest, sh.pos));
                    self.events.impacts.push(sh.pos);
                    self.gadgets.pd_cd = every;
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
                        let p = self.table.layout.clamp(e.pos[0] + ux * step, e.pos[2] + uz * step);
                        self.mechs[j].pos[0] = p[0];
                        self.mechs[j].pos[2] = p[1];
                    }
                    self.gadgets.tractor_fx = Some(([me.pos[0], me.pos[1] + 10.0 * me.s(), me.pos[2]], [e.pos[0], e.pos[1] + 8.0 * e.s(), e.pos[2]]));
                }
            }
        }
        self.gadgets.ram_cd = (self.gadgets.ram_cd - DT).max(0.0);
    }

    /// Counter-hits from Reactive Plating land after the tick's damage (so they never chain).
    pub(super) fn step_reactive(&mut self) {
        for (j, dmg) in std::mem::take(&mut self.tiles.reactive_queue) {
            let (Some(e), Some(me)) = (self.mechs.get(j).copied(), self.mechs.first().copied()) else { continue };
            if e.dead || self.bodies[j].is_none() {
                continue;
            }
            let c = [e.pos[0], e.pos[1] + 8.0 * e.s() - e.drop, e.pos[2]];
            let to = [me.pos[0] - c[0], 0.0, me.pos[2] - c[2]];
            let l = to[0].dhypot(to[2]).max(1e-3);
            let at = [c[0] + to[0] / l * e.radius() * 0.6, c[1], c[2] + to[2] / l * e.radius() * 0.6];
            self.flying.blasts.push(Blast { pos: at, radius: 4.0 * e.s().max(0.5), kind: WeaponKind::Explosive });
            self.contact_damage(0, j, at, dmg, 6);
        }
    }

    pub fn set_cloak_power(&mut self, recharge: f32, detect: f32) {
        self.cloak.recharge = if recharge.is_finite() { recharge.clamp(0.1, 10.0) } else { 1.0 };
        self.cloak.detect = if detect.is_finite() { detect.clamp(0.0, crate::ai::CLOAK_DETECT) } else { 0.0 };
    }

    pub fn set_cloak(&mut self, seconds: Option<f32>) {
        self.cloak.seconds = seconds;
        self.cloak.charge = seconds.unwrap_or(0.0);
        self.cloak.on = false;
        self.mechs[0].stealth = 0.0;
    }

    /// Whether the bot may fire from under its cloak, and how many times as fast the charge then drains (None: firing breaks it).
    pub fn set_cloak_firing(&mut self, drain: Option<f32>) {
        self.cloak.firing = drain.map(|d| if d.is_finite() { d.clamp(1.0, 20.0) } else { 1.0 });
        self.cloak.fired = false;
    }

    pub(super) fn break_cloak(&mut self) {
        if self.cloak.on {
            self.cloak.on = false;
            if !self.cloak.fired {
                self.cloak.ambush = AMBUSH_TICKS; // (shots from under Shadow's cloak have given the bot away: no surprise is left)
            }
            self.cloak.idle = 0;
            self.mechs[0].stealth = 0.0;
        }
    }

    /// The cloak: a press toggles it, it drains while on and recharges after a pause, firing breaks it (Shadow's own only drains faster), and the moment it breaks opens a short
    /// window of heavy damage.
    pub(super) fn step_cloak(&mut self, toggled: bool) {
        self.cloak.ambush = self.cloak.ambush.saturating_sub(1);
        let Some(secs) = self.cloak.seconds else { return };
        if self.mechs[0].dead {
            self.break_cloak();
            return;
        }
        if toggled {
            if self.cloak.on {
                self.break_cloak();
            } else if self.cloak.charge >= 1.0 {
                self.cloak.on = true;
                self.cloak.fired = false;
                self.mechs[0].stealth = 1.0;
                self.mechs[0].detect = self.cloak.detect;
            }
        }
        if self.cloak.on {
            let shooting = self.fire[0].trigger || self.fire[0].alpha;
            let drain = self.cloak.firing.filter(|_| shooting);
            self.cloak.fired |= drain.is_some();
            self.cloak.charge = (self.cloak.charge - DT * drain.unwrap_or(1.0)).max(0.0);
            if self.cloak.charge <= 0.0 || (shooting && drain.is_none()) {
                self.break_cloak();
            }
        } else {
            self.cloak.idle = self.cloak.idle.saturating_add(1);
            if self.cloak.idle >= 2 * TICK_HZ {
                self.cloak.charge = (self.cloak.charge + secs / 10.0 * self.cloak.recharge * self.power_left() * DT).min(secs);
            }
        }
    }

    /// The player's shield pool as a share of the body's hit points (0 = no shield); it fills whole at the next wave start or reboot.
    pub fn set_shield(&mut self, share: f32) {
        self.shield.share = share.max(0.0);
        self.refill_shield();
    }

    pub(super) fn refill_shield(&mut self) {
        let hp = self.bodies.first().and_then(|b| b.as_ref()).map_or(0.0, |b| b.max_hp());
        self.shield.max = hp * self.shield.share;
        self.shield.left = self.shield.max;
        self.shield.idle = 0;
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
        if self.mechs.get(i).is_none_or(|m| m.dead) {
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
                        self.events.flashes.push([m.pos[0], m.pos[1] + 10.0, m.pos[2]]);
                    }
                }
            }
        }
        true
    }

    /// The shield refills after a few quiet seconds.
    pub(super) fn step_shield(&mut self) {
        if self.shield.max <= 0.0 {
            return;
        }
        self.shield.idle = self.shield.idle.saturating_add(1);
        if self.shield.idle as f32 / TICK_HZ as f32 >= 3.0 && self.shield.left < self.shield.max {
            self.shield.left = (self.shield.left + self.shield.max / (8.0 * TICK_HZ as f32) * self.power_left()).min(self.shield.max);
        }
    }

    /// The player's Heal Beacon (None = no beacon): the share of the body one pulse mends and the seconds between pulses.
    pub fn set_heal_beacon(&mut self, b: Option<(f32, f32)>) {
        self.beacon.spec = b;
        self.beacon.cd = 0;
    }

    /// The Heal Beacon: it recharges, and a press (when charged and the core is up) mends a share of the player's body.
    pub(super) fn step_heal(&mut self, pressed: bool) {
        self.beacon.cd = self.beacon.cd.saturating_sub(1);
        let Some((share, interval)) = self.beacon.spec else { return };
        if !pressed || self.beacon.cd > 0 || self.mechs[0].dead || self.director.phase != Phase::Fighting {
            return;
        }
        let at = self.mechs[0].pos;
        let power = self.power_left();
        if let Some(b) = self.bodies[0].as_mut() {
            let amount = b.max_hp() * share * power;
            self.heal_body(0, amount);
        }
        self.beacon.cd = (interval * TICK_HZ as f32).round() as u32;
        self.after_damage(0, [at[0], at[1] + 8.0, at[2]], crate::body::Damage::default(), false);
        self.events.flashes.push([at[0], at[1] + 10.0, at[2]]);
    }
}
