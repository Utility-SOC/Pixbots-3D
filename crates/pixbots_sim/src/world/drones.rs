//! Drones: their bays, flight, shots and losses.

use super::*;

/// The player's companion drones and their order.
pub(super) struct DroneWing {
    /// The player's companion drones (empty = the layer is off: nothing runs, is hashed or is sent).
    pub(super) list: Vec<crate::drone::Drone>,
    /// The flock's standing order and the last tick's key.
    pub(super) order: crate::drone::Order,
    pub(super) orders_prev: bool,
}

impl Default for DroneWing {
    fn default() -> Self {
        Self { list: Vec::new(), order: crate::drone::Order::Follow, orders_prev: false }
    }
}

impl World {
    /// A blast: every living cube of every enemy bot within the radius takes damage, strongest at the centre.
    /// Put the player's companion drones on the field (replacing any): one of each kind named, flying beside the player. An empty list turns the layer off.
    pub fn set_drones(&mut self, kinds: &[crate::drone::DroneKind]) {
        let owner = self.mechs.first().map_or([0.0; 3], |m| m.pos);
        self.wing.list = kinds.iter().enumerate().map(|(n, k)| crate::drone::Drone::new(*k, owner, n)).collect();
    }

    /// Like `set_drones`, but each drone comes with its bay's power (see `Drone::with_power`).
    pub fn set_drone_bays(&mut self, bays: &[(crate::drone::DroneKind, f32, Option<crate::drone::DroneShot>)]) {
        let owner = self.mechs.first().map_or([0.0; 3], |m| m.pos);
        self.wing.list = bays.iter().enumerate().map(|(n, (k, p, sh))| crate::drone::Drone::new(*k, owner, n).with_power(*p).with_shot(*sh)).collect();
    }

    pub fn drones(&self) -> &[crate::drone::Drone] {
        &self.wing.list
    }

    /// Mutable access for tests and tools.
    pub fn drones_mut(&mut self) -> &mut Vec<crate::drone::Drone> {
        &mut self.wing.list
    }

    /// Fly every drone one tick: shooters fire at the nearest enemy, a Chinook mends the player's bot.
    pub(super) fn step_drones(&mut self) {
        if self.wing.list.is_empty() {
            return;
        }
        let owner = self.mechs.first().filter(|m| !m.dead).map(|m| m.pos);
        let mut enemies: Vec<[f32; 3]> = self.mechs.iter().filter(|m| m.team != 0 && !m.dead).map(|m| [m.pos[0], m.pos[1] + 8.0, m.pos[2]]).collect();
        // vehicles too (the owner, 2027-01-01: "drones don't track vehicles")
        enemies.extend(self.vehicles.iter().filter(|v| v.active() && v.team != 0).map(|v| v.pos));
        let mut drones = std::mem::take(&mut self.wing.list);
        let order = self.wing.order;
        for d in drones.iter_mut() {
            let act = d.step_ordered(owner, &enemies, order);
            if let Some((from, dir)) = act.fire {
                let st = d.kind.stats();
                if self.flying.shots.len() >= MAX_SHOTS {
                    self.flying.shots.remove(0);
                }
                let (kind, dmg, elem, mix) = match d.shot {
                    Some(s) => (s.kind as u8, s.damage, s.elem, s.mix),
                    None => (0, st.damage * d.power, 0, [0; crate::projectile::SYNERGIES]),
                };
                self.flying.shots.push(Shot {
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
                    stray: 0.0,
                    prey: None,
                    area: 0.0,
                    straight: false,
                    procs: 0,
                });
                self.events.flashes.push(from);
                self.events.fired.push(Fired { pos: from, owner: 0, elem, kind });
            }
            if act.heal > 0.0 {
                self.heal_body(0, act.heal);
            }
        }
        self.wing.list = drones;
    }

    /// The first living drone a shot segment crosses: (index, fraction).
    pub(super) fn drone_hit_by(&self, p0: [f32; 3], p1: [f32; 3]) -> Option<(usize, f32)> {
        let mut best: Option<(usize, f32)> = None;
        for (i, d) in self.wing.list.iter().enumerate().filter(|(_, d)| d.alive()) {
            if let Some(t) = crate::drone::segment_sphere(p0, p1, d.pos, d.kind.stats().radius) {
                if best.is_none_or(|b| t < b.1) {
                    best = Some((i, t));
                }
            }
        }
        best
    }

    pub(super) fn drone_struck(&mut self, i: usize, damage: f32, at: [f32; 3]) {
        self.events.impacts.push(at);
        if self.wing.list[i].hurt(damage) {
            let p = self.wing.list[i].pos;
            self.flying.blasts.push(Blast { pos: p, radius: 12.0, kind: WeaponKind::Explosive });
        }
    }
}
