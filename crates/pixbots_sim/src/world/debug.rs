//! Aids for tests, demos and pictures. Nothing here runs in a normal game.

use super::*;

impl World {
    /// The player's Jammer Module field: (radius in metres, strength 0..1). Enemy bots inside it have their aim error multiplied by up to 7.
    /// Stage one effect every tick, for screenshots (`--fx-demo`): 1 a vortex among the nearest enemies, 2 lightning arcing through the
    /// nearest enemy, 3 the player's jammer field and the nearest enemies' own, 4 the player cloaked. Never in a real game.
    pub fn set_fx_demo(&mut self, kind: u8) {
        self.fx_demo = kind;
    }

    pub(super) fn step_fx_demo(&mut self) {
        let p = self.mechs[0];
        let (s, c) = p.torso_yaw.dsin_cos();
        let living: Vec<usize> = (1..self.mechs.len()).filter(|&j| !self.mechs[j].dead && self.mechs[j].team != p.team).collect();
        // once they are on the table: the first three enemies stood in front of the player, about 45 m ahead, a little apart
        if self.fx_demo & 0x80 == 0 && !living.is_empty() {
            self.fx_demo |= 0x80;
            let ahead = [p.pos[0] + s * 45.0, p.pos[2] - c * 45.0];
            for (k, &j) in living.iter().enumerate().take(3) {
                let side = [-12.0f32, 0.0, 12.0][k];
                let back = [4.0f32, -6.0, 6.0][k];
                self.mechs[j].pos[0] = ahead[0] + c * side + s * back;
                self.mechs[j].pos[2] = ahead[1] + s * side - c * back;
            }
        }
        let e = living.first().copied().unwrap_or(0);
        let _m = self.mechs[e];
        match self.fx_demo & 0x7f {
            1 => {
                if self.flying.fields.is_empty() {
                    let at = [p.pos[0] + s * 42.0, 6.0 * p.s(), p.pos[2] - c * 42.0];
                    self.flying.fields.push(Field { pos: at, radius: WeaponKind::Vortex.stats().radius, ttl: 9.0, life: 9.0, owner: 0, dmg: 1.0 });
                }
                self.flying.fields[0].ttl = self.flying.fields[0].ttl.max(3.0);
            }
            2 => {
                if e != 0 && self.tick.is_multiple_of(5) {
                    if let Some(first) = self.bodies[e].as_ref().and_then(|b| b.living().first().copied()) {
                        let from = [p.pos[0], p.pos[1] + 10.0 * p.s(), p.pos[2]];
                        self.lightning_arcs(0, e, first, 0.5, 3, from);
                    }
                }
            }
            3 => {
                self.tiles.jam = Some((40.0, 0.6));
                for j in 1..self.mechs.len().min(4) {
                    if let Some(s) = self.esys.get_mut(j) {
                        s.jam = Some((30.0, 0.6));
                    }
                }
            }
            8 => {
                // the Lance's real beam at the nearest enemy, every 1.5 s
                if e != 0 && self.tick % 90 == 10 {
                    let from = [p.pos[0], p.pos[1] + 11.0 * p.s(), p.pos[2]];
                    let to = self.mechs[e].pos;
                    let d = [to[0] - from[0], to[1] + 8.0 * self.mechs[e].s() - from[1], to[2] - from[2]];
                    self.fire_lance(0, from, d, 400.0, 8);
                }
            }
            7 => {
                // a half-dead tank and a burning gunship ahead, holding still
                if self.vehicles.is_empty() {
                    let (s, c) = p.torso_yaw.dsin_cos();
                    for (kind, ahead, side, frac) in
                        [(crate::vehicle::VehicleKind::Tank, 70.0f32, -14.0f32, 0.5f32), (crate::vehicle::VehicleKind::Helicopter, 90.0, 18.0, 0.2)]
                    {
                        let at = [p.pos[0] + s * ahead + c * side, p.pos[2] - c * ahead + s * side];
                        let i = self.spawn_vehicle(kind, 1, at, p.torso_yaw + 2.6);
                        self.vehicles[i].wait = 0.0;
                        self.vehicles[i].hp = self.vehicles[i].max_hp * frac;
                    }
                }
                for v in &mut self.vehicles {
                    v.cool = 5.0; // they hold fire for the picture
                }
            }
            9 => {
                // the stealth builds: a gunship and a tank ahead, holding still, wearing the shimmer
                if self.vehicles.is_empty() {
                    let (s, c) = p.torso_yaw.dsin_cos();
                    for (kind, ahead, side) in [(crate::vehicle::VehicleKind::Tank, 60.0f32, -16.0f32), (crate::vehicle::VehicleKind::Helicopter, 80.0, 16.0)] {
                        let at = [p.pos[0] + s * ahead + c * side, p.pos[2] - c * ahead + s * side];
                        let i = self.spawn_vehicle(kind, 1, at, p.torso_yaw + 2.6);
                        self.vehicles[i].wait = 0.0;
                        self.vehicles[i].stealth = true;
                    }
                }
                for v in &mut self.vehicles {
                    v.cool = 5.0;
                }
            }
            6 => {
                if self.tick.is_multiple_of(6) {
                    self.add_dome_orb(0, 50.0, 7);
                }
            }
            5 => {
                if self.smoke.clouds.is_empty() {
                    let at = [p.pos[0] + s * 30.0, 0.0, p.pos[2] - c * 30.0];
                    self.smoke.clouds.push(crate::smoke::SmokeCloud { pos: at, radius: 36.0, ttl: 60.0, life: 60.0 });
                }
            }
            4 => {
                self.cloak.seconds = Some(99.0);
                self.cloak.charge = 99.0;
                self.cloak.on = true;
                self.mechs[0].stealth = 1.0;
            }
            _ => {}
        }
    }

    /// Debug aid: destroy every cube of one region of bot `j` (2 left arm, 3 right arm...), as a blast would: what falls off with it falls off.
    pub fn debug_break_region(&mut self, j: usize, region: usize) {
        let Some(cubes) = self.bodies.get(j).and_then(|b| b.as_ref()).map(|b| b.region_cubes(region)) else { return };
        let pos = [self.mechs[j].pos[0], self.mechs[j].pos[1] + 6.0, self.mechs[j].pos[2]];
        for i in cubes {
            let dmg = self.bodies[j].as_mut().map(|b| b.damage(i, 1.0e9)).unwrap_or_default();
            self.after_damage(j, pos, dmg, false);
        }
    }

    /// Debug aid: break the cubes bot `j`'s guns are anchored to (a hit on the shoulder rather than the arm).
    pub fn debug_break_mount_anchors(&mut self, j: usize) {
        let anchors: Vec<(u8, Cell)> = self.mounts.get(j).map_or(Vec::new(), |ms| ms.iter().filter_map(|m| m.muzzle.mount).collect());
        let pos = [self.mechs[j].pos[0], self.mechs[j].pos[1] + 6.0, self.mechs[j].pos[2]];
        for (g, c) in anchors {
            let idx = self.bodies.get(j).and_then(|b| b.as_ref()).and_then(|b| (0..b.cube_count()).find(|&i| b.cube_cell(i) == (g, c)));
            if let Some(i) = idx {
                let dmg = self.bodies[j].as_mut().map(|b| b.damage(i, 1.0e9)).unwrap_or_default();
                self.after_damage(j, pos, dmg, false);
            }
        }
    }

    /// Debug aid: how many of bot `j`'s weapon mounts still have their gun attached (their anchor cube alive).
    pub fn debug_mounts_attached(&self, j: usize) -> (usize, usize) {
        let Some(body) = self.bodies.get(j).and_then(|b| b.as_ref()) else { return (0, 0) };
        let ms = self.mounts.get(j).map_or(&[][..], |m| m.as_slice());
        (ms.iter().filter(|m| m.muzzle.mount.is_none_or(|(g, c)| body.is_attached(g, c))).count(), ms.len())
    }

    /// Debug aid: destroy a "spine" cube of bot `j` (a single cube whose loss topples it without killing it). Returns whether one was found.
    pub fn debug_cut_spine(&mut self, j: usize) -> bool {
        let Some(body) = self.bodies.get(j).and_then(|b| b.as_ref()) else { return false };
        let mut found = None;
        for i in 0..body.cube_count() {
            let mut test = body.clone();
            let d = test.damage(i, 1.0e6);
            if d.destroyed.is_some() && test.is_toppled() && !test.is_dead() {
                found = Some(i);
                break;
            }
        }
        let Some(i) = found else { return false };
        let pos = [self.mechs[j].pos[0], self.mechs[j].pos[1] + 6.0, self.mechs[j].pos[2]];
        let dmg = self.bodies[j].as_mut().map(|b| b.damage(i, 1.0e6)).unwrap_or_default();
        self.after_damage(j, pos, dmg, true);
        true
    }
}
