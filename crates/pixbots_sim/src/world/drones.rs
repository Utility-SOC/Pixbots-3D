//! Drones: their bays, flight, shots and losses.

use super::*;

impl World {
    /// A blast: every living cube of every enemy bot within the radius takes damage, strongest at the centre.
    /// Put the player's companion drones on the field (replacing any): one of each kind named, flying beside the player. An empty list turns the layer off.
    pub fn set_drones(&mut self, kinds: &[crate::drone::DroneKind]) {
        let owner = self.mechs.first().map_or([0.0; 3], |m| m.pos);
        self.drones = kinds.iter().enumerate().map(|(n, k)| crate::drone::Drone::new(*k, owner, n)).collect();
    }

    /// Like `set_drones`, but each drone comes with its bay's power (see `Drone::with_power`).
    pub fn set_drone_bays(&mut self, bays: &[(crate::drone::DroneKind, f32, Option<crate::drone::DroneShot>)]) {
        let owner = self.mechs.first().map_or([0.0; 3], |m| m.pos);
        self.drones = bays.iter().enumerate().map(|(n, (k, p, sh))| crate::drone::Drone::new(*k, owner, n).with_power(*p).with_shot(*sh)).collect();
    }

    pub fn drones(&self) -> &[crate::drone::Drone] {
        &self.drones
    }

    /// Mutable access for tests and tools.
    pub fn drones_mut(&mut self) -> &mut Vec<crate::drone::Drone> {
        &mut self.drones
    }

    /// Fly every drone one tick: shooters fire at the nearest enemy, a Chinook mends the player's bot.
    pub(super) fn step_drones(&mut self) {
        if self.drones.is_empty() {
            return;
        }
        let owner = self.mechs.first().filter(|m| !m.dead).map(|m| m.pos);
        let enemies: Vec<[f32; 3]> = self.mechs.iter().filter(|m| m.team != 0 && !m.dead).map(|m| m.pos).collect();
        let mut drones = std::mem::take(&mut self.drones);
        let order = self.drone_order;
        for d in drones.iter_mut() {
            let act = d.step_ordered(owner, &enemies, order);
            if let Some((from, dir)) = act.fire {
                let st = d.kind.stats();
                if self.shots.len() >= MAX_SHOTS {
                    self.shots.remove(0);
                }
                let (kind, dmg, elem, mix) = match d.shot {
                    Some(s) => (s.kind as u8, s.damage, s.elem, s.mix),
                    None => (0, st.damage * d.power, 0, [0; crate::projectile::SYNERGIES]),
                };
                self.shots.push(Shot {
                    pos: from,
                    vel: [dir[0] * st.shot_speed, dir[1] * st.shot_speed, dir[2] * st.shot_speed],
                    ttl: SHOT_TTL,
                    owner: 0,
                    kind,
                    dmg,
                    elem,
                    mix,
                    pierce: 0,
                    seek: false,
                    straight: false,
                    procs: 0,
                });
                self.flashes.push(from);
                self.fired.push(Fired { pos: from, owner: 0, elem, kind });
            }
            if act.heal > 0.0 {
                self.heal_body(0, act.heal);
            }
        }
        self.drones = drones;
    }

    /// The first living drone a shot segment crosses: (index, fraction).
    pub(super) fn drone_hit_by(&self, p0: [f32; 3], p1: [f32; 3]) -> Option<(usize, f32)> {
        let mut best: Option<(usize, f32)> = None;
        for (i, d) in self.drones.iter().enumerate().filter(|(_, d)| d.alive()) {
            if let Some(t) = crate::drone::segment_sphere(p0, p1, d.pos, d.kind.stats().radius) {
                if best.map_or(true, |b| t < b.1) {
                    best = Some((i, t));
                }
            }
        }
        best
    }

    pub(super) fn drone_struck(&mut self, i: usize, damage: f32, at: [f32; 3]) {
        self.impacts.push(at);
        if self.drones[i].hurt(damage) {
            let p = self.drones[i].pos;
            self.blasts.push(Blast { pos: p, radius: 12.0, kind: WeaponKind::Explosive });
        }
    }
}
