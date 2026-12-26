//! Major Tom's visits to the table (`cat.rs` holds his rules): his steps, swats, slams and thrown props.

use super::*;

/// Major Tom's visit in progress, and what he has thrown about.
#[derive(Default)]
pub(super) struct CatState {
    /// Major Tom: whether visits are enabled, the visit in progress, and this tick's events.
    pub(super) enabled: bool,
    pub(super) visit: Option<crate::cat::Cat>,
    pub(super) events: Vec<crate::cat::CatEvent>,
    /// Bots in the air after a hostile cat's swat (by mech index; sized lazily): position and velocity of the flight.
    pub(super) thrown: Vec<Option<Thrown>>,
    /// Seconds before the hostile cat's tail can hit each bot again.
    pub(super) tail_cd: Vec<f32>,
}

impl World {
    /// Allow Major Tom's table visits (the story turns this on; multiplayer leaves it off unless the host enables it).
    pub fn set_cat_enabled(&mut self, on: bool) {
        self.cat.enabled = on;
        if !on {
            self.cat.visit = None;
        }
    }

    /// Debug aid: have Major Tom land at (x, z) now.
    pub fn debug_cat_visit(&mut self, at: [f32; 2], skip_seconds: f32) {
        let mut cat = crate::cat::Cat::arriving(at);
        let mut t = 0.0;
        while t < skip_seconds {
            cat.step(DT, None, &[], &mut crate::rng::Rng::new(1)); // skip ahead for screenshots (events are not applied)
            t += DT;
        }
        self.cat.visit = Some(cat);
    }

    /// Debug aid: he has just killed enemy `j` and has played with the wreck for `secs` seconds (for screenshots).
    pub fn debug_cat_play(&mut self, j: usize, secs: f32) {
        if j >= self.mechs.len() || self.cat.visit.is_none() {
            return;
        }
        let m = &mut self.mechs[j];
        m.dead = true;
        m.integrity = 0.0;
        m.toppled = true;
        let (p, yaw) = (m.pos, m.torso_yaw);
        let mut cat = self.cat.visit.unwrap();
        cat.phase = crate::cat::Phase::Hostile;
        cat.hostile_left = crate::cat::HOSTILE_SECONDS;
        // on the far side of the wreck from the player, so no live bot is within his reach
        let mut pp = self.mechs[0].pos;
        let away = self.table.layout.clamp(p[0] - (p[0] - pp[0]).signum() * 250.0, p[2] - (p[2] - pp[2]).signum() * 120.0);
        self.mechs[0].pos = [away[0], 0.0, away[1]]; // the player's bot well out of the way
        pp = self.mechs[0].pos;
        for k in 1..self.mechs.len() {
            if k != j && !self.mechs[k].dead {
                self.mechs[k].pos = [pp[0] + 10.0 * k as f32, 0.0, pp[2]]; // the others stay with the player, far from the wreck
            }
        }
        let (dx, dz) = (p[0] - pp[0], p[2] - pp[2]);
        let d = dx.dhypot(dz).max(1.0);
        cat.pos = [p[0] + dx / d * 40.0, p[2] + dz / d * 40.0];
        cat.begin_play(j, p, [0.0; 3], yaw);
        let mut r = crate::rng::Rng::new(1);
        let mut t = 0.0;
        while t < secs && cat.toy > 0 {
            cat.step(DT, None, &[], &mut r);
            let on = self.table.layout.clamp(cat.toy_p[0], cat.toy_p[2]);
            cat.toy_p = [on[0], cat.toy_p[1], on[1]];
            cat.pos = self.table.layout.clamp(cat.pos[0], cat.pos[1]);
            t += DT;
        }
        self.cat.visit = Some(cat);
    }

    /// Debug aid: make the cat hostile right now (for screenshots).
    pub fn debug_cat_hostile(&mut self) {
        if let Some(c) = self.cat.visit.as_mut() {
            c.phase = crate::cat::Phase::Hostile;
            c.hostile_left = crate::cat::HOSTILE_SECONDS;
            c.swat_t = crate::cat::SWAT_PERIOD - 0.3;
            c.petted = true;
        }
    }

    /// Advance a visit in progress: shoves from a thump or swipe (never damage), a reward for petting, Major Tom's meows, and, once he has been
    /// provoked, his chase and swats (which throw bots across the field and hurt them badly).
    pub(super) fn step_cat(&mut self) {
        use crate::cat::{knock, CatEvent};
        let Some(mut cat) = self.cat.visit else { return };
        let player = if self.mechs[0].dead { None } else { Some([self.mechs[0].pos[0], self.mechs[0].pos[2]]) };
        let bots: Vec<[f32; 2]> = self.mechs.iter().filter(|m| !m.dead).map(|m| [m.pos[0], m.pos[2]]).collect();
        // where the bot he holds a grudge against is now (None once it is destroyed)
        cat.grudge_at = if cat.grudge > 0 { self.mechs.get(cat.grudge as usize - 1).filter(|m| !m.dead).map(|m| [m.pos[0], m.pos[2]]) } else { None };
        let toy_before = cat.toy;
        let (events, over) = {
            let r = self.rng.stream("event");
            cat.step(DT, player, &bots, r)
        };
        cat.pos = self.table.layout.clamp(cat.pos[0], cat.pos[1]);
        if toy_before > 0 && cat.toy == 0 {
            // let go: it falls to the table where it is
            if let Some(m) = self.mechs.get_mut(toy_before as usize - 1) {
                m.pos[1] = 0.0;
            }
        }
        // the wreck he plays with: kept on the table (the edge stops its sideways travel), and shown by moving the dead mech
        if cat.toy > 0 {
            let j = cat.toy as usize - 1;
            if j < self.mechs.len() {
                let on = self.table.layout.clamp(cat.toy_p[0], cat.toy_p[2]);
                if (on[0] - cat.toy_p[0]).abs() > 1e-4 {
                    cat.toy_v[0] = 0.0;
                }
                if (on[1] - cat.toy_p[2]).abs() > 1e-4 {
                    cat.toy_v[2] = 0.0;
                }
                cat.toy_p = [on[0], cat.toy_p[1], on[1]];
                let m = &mut self.mechs[j];
                m.pos = cat.toy_p;
                m.vel = [0.0, 0.0];
                m.vel_y = 0.0;
                m.torso_yaw = cat.toy_spin;
                m.leg_yaw = cat.toy_spin;
            } else {
                cat.toy = 0;
            }
        }
        self.cat_tail(&cat);
        for e in &events {
            match *e {
                CatEvent::Thump { pos, radius } | CatEvent::Swipe { pos, radius } => {
                    for m in self.mechs.iter_mut().filter(|m| !m.dead) {
                        if let Some(k) = knock(pos, radius, [m.pos[0], m.pos[2]]) {
                            m.vel[0] += k[0];
                            m.vel[1] += k[1];
                        }
                    }
                }
                CatEvent::Petted => {
                    // a lucky find: one tile of Uncommon or better, dropped beside the player
                    let r = self.rng.stream("loot");
                    let kind = crate::loot::TILE_TYPES[r.below(crate::loot::TILE_TYPES.len() as u32) as usize];
                    let rarity = crate::loot::UNCOMMON + r.below(3) as u8;
                    let at = self.mechs[0].pos;
                    self.loot.pickups.push(Pickup { pos: [at[0] + 12.0, 0.0, at[2]], drop: LootDrop::Tile(LootTile::new(kind, rarity)), age: 0.0 });
                }
                CatEvent::Swat { pos, radius } => self.cat_swat(pos, radius),
                CatEvent::Slam { pos, radius } => {
                    if let Some((j, v)) = self.cat_slam(pos, radius) {
                        if cat.toy == 0 {
                            let m = self.mechs[j];
                            cat.begin_play(j, m.pos, v, m.torso_yaw);
                        }
                    }
                }
                CatEvent::TailHit { .. }
                | CatEvent::Meow { .. }
                | CatEvent::Hiss { .. }
                | CatEvent::Calmed { .. }
                | CatEvent::Pounce { .. }
                | CatEvent::Play { .. } => {}
            }
        }
        self.cat.events.extend(events);
        self.cat.visit = if over { None } else { Some(cat) };
    }

    /// The hostile cat's flailing tail: while he is angry and on the table, every living bot the tail sweeps takes a blow and is thrown along the sweep
    /// (a bot it just hit is spared for `TAIL_COOLDOWN`). Not while he leaps or plays with a wreck's grip (the toy is dead anyway).
    fn cat_tail(&mut self, cat: &crate::cat::Cat) {
        use crate::cat::*;
        self.cat.tail_cd.resize(self.mechs.len(), 0.0);
        for c in self.cat.tail_cd.iter_mut() {
            *c = (*c - DT).max(0.0);
        }
        if cat.phase != Phase::Hostile || cat.y > 0.5 || cat.leap_t > 0.0 {
            return;
        }
        let t = self.tick as f32 / TICK_HZ as f32;
        let (pts, sweep) = cat.tail_points(t);
        self.cat.thrown.resize(self.mechs.len(), None);
        for j in 0..self.mechs.len() {
            if self.mechs[j].dead || self.cat.tail_cd[j] > 0.0 || (cat.toy > 0 && cat.toy as usize - 1 == j) {
                continue;
            }
            let m = self.mechs[j];
            let near = pts.iter().any(|p| (m.pos[0] - p[0]).dhypot(m.pos[2] - p[1]) <= TAIL_HIT_RADIUS);
            if !near {
                continue;
            }
            // thrown along the sweep, with a little away from the cat
            let (dx, dz) = (m.pos[0] - cat.pos[0], m.pos[2] - cat.pos[1]);
            let d = dx.dhypot(dz).max(0.01);
            let (ox, oz) = (dx / d, dz / d);
            let (ux, uz) = (sweep[0] + 0.35 * ox, sweep[1] + 0.35 * oz);
            let l = ux.dhypot(uz).max(0.01);
            self.cat.thrown[j] = Some(Thrown { p: m.pos, v: [ux / l * TAIL_KNOCK_H, TAIL_KNOCK_V, uz / l * TAIL_KNOCK_H] });
            self.cat.tail_cd[j] = TAIL_COOLDOWN;
            self.cat.events.push(CatEvent::TailHit { pos: [m.pos[0], m.pos[2]] });
            self.cat_damage(j, TAIL_DAMAGE, 14.0, [-sweep[0] * 8.0, 6.0, -sweep[1] * 8.0], true);
        }
    }

    /// What the cat sent out this tick (read right after `tick`; it is cleared when the next tick starts), for sounds and subtitles.
    pub fn cat_events(&self) -> &[crate::cat::CatEvent] {
        &self.cat.events
    }

    /// Something hit the cat (`weight` 1 for a shot, 3 for a blast). He takes no damage; enough of it makes him hiss and turn hostile.
    pub(super) fn cat_struck(&mut self, weight: f32, at: [f32; 3], by: usize) {
        self.events.impacts.push(at);
        if let Some(c) = self.cat.visit.as_mut() {
            let ev = c.struck_by(weight, by);
            self.cat.events.extend(ev);
        }
    }

    /// A hostile swat: every living bot within the radius is thrown away from him and takes a heavy blow.
    fn cat_swat(&mut self, pos: [f32; 2], radius: f32) {
        self.cat.thrown.resize(self.mechs.len(), None);
        for j in 0..self.mechs.len() {
            if self.mechs[j].dead {
                continue;
            }
            let m = self.mechs[j];
            let (dx, dz) = (m.pos[0] - pos[0], m.pos[2] - pos[1]);
            let d = dx.dhypot(dz);
            if d > radius {
                continue;
            }
            let (ux, uz) = if d < 0.01 { (1.0, 0.0) } else { (dx / d, dz / d) };
            self.cat.thrown[j] = Some(Thrown { p: m.pos, v: [ux * crate::cat::THROW_H, crate::cat::THROW_V, uz * crate::cat::THROW_H] });
            // the blow lands on the flank that faced him
            self.cat_damage(j, crate::cat::SWAT_DAMAGE, 16.0, [-ux * 8.0, 8.0, -uz * 8.0], false);
        }
    }

    /// The pounce lands: **every living bot within the radius is killed outright** (its whole body is left lying where it was, greyed, for him to play with).
    /// Returns the one he takes as his toy (the nearest to the landing) and the velocity the blow gave it.
    fn cat_slam(&mut self, pos: [f32; 2], radius: f32) -> Option<(usize, [f32; 3])> {
        self.cat.thrown.resize(self.mechs.len(), None);
        let mut toy: Option<(usize, f32, [f32; 3])> = None;
        for j in 0..self.mechs.len() {
            if self.mechs[j].dead {
                continue;
            }
            let m = self.mechs[j];
            let (dx, dz) = (m.pos[0] - pos[0], m.pos[2] - pos[1]);
            let d = dx.dhypot(dz);
            if d > radius {
                continue;
            }
            let (ux, uz) = if d < 0.01 { (1.0, 0.0) } else { (dx / d, dz / d) };
            self.cat.thrown[j] = None;
            let mm = &mut self.mechs[j];
            mm.dead = true;
            mm.integrity = 0.0;
            mm.toppled = true;
            self.events.impacts.push([m.pos[0], 6.0, m.pos[2]]);
            if toy.is_none_or(|t| d < t.1) {
                toy = Some((j, d, [ux * 40.0, 30.0, uz * 40.0]));
            }
        }
        toy.map(|t| (t.0, t.2))
    }

    /// Heavy damage to the cubes of bot `j` around a point `at` (metres from its base): the strongest in the middle, half at the radius.
    fn cat_damage(&mut self, j: usize, damage: f32, radius: f32, at: [f32; 3], legs: bool) {
        let m = self.mechs[j];
        let Some(body) = &self.bodies[j] else { return };
        let centre = [m.pos[0] + at[0], m.pos[1] + at[1] - m.drop, m.pos[2] + at[2]];
        let mut hits: Vec<(u8, usize, f32)> = Vec::new();
        for (group, yaw) in [(GROUP_TORSO, m.torso_yaw), (GROUP_LEGS, m.leg_yaw)] {
            if group == GROUP_LEGS && !legs {
                continue; // a throw hurts, but never leaves the bot legless in a corner
            }
            for (idx, d) in body.cubes_within(group, Self::world_to_local(&m, yaw, centre), radius / m.s()) {
                hits.push((group, idx, d * m.s()));
            }
        }
        for (group, idx, d) in hits {
            let dmg = damage * (1.0 - 0.5 * (d / radius).clamp(0.0, 1.0));
            let cell = self.bodies[j].as_ref().map(|b| b.cube_cell(idx).1).unwrap_or([0, 0, 0]);
            let mm = self.mechs[j];
            let (sn, cs) = (if group == GROUP_LEGS { mm.leg_yaw } else { mm.torso_yaw }).dsin_cos();
            let l = cell_centre(cell).map(|v| v * mm.s());
            let at = [mm.pos[0] + l[0] * cs - l[2] * sn, mm.pos[1] + l[1] - mm.drop, mm.pos[2] + l[0] * sn + l[2] * cs];
            let dm = self.bodies[j].as_mut().map(|b| b.damage(idx, dmg)).unwrap_or_default();
            self.after_damage(j, at, dm, false);
        }
    }

    /// Bots in flight: ballistic motion (the walking the bot tried this tick is overridden), a bounce off the table edge, and a heavy landing.
    pub(super) fn step_thrown(&mut self) {
        if self.cat.thrown.iter().all(|t| t.is_none()) {
            return;
        }
        self.cat.thrown.resize(self.mechs.len(), None);
        for j in 0..self.mechs.len() {
            let Some(mut t) = self.cat.thrown[j] else { continue };
            if self.mechs[j].dead {
                self.cat.thrown[j] = None;
                continue;
            }
            t.v[1] -= GRAVITY * DT;
            let want = [t.p[0] + t.v[0] * DT, t.p[2] + t.v[2] * DT];
            let on_map = self.table.layout.clamp(want[0], want[1]);
            if (on_map[0] - want[0]).abs() > 1e-4 {
                t.v[0] = 0.0; // hit the edge: the sideways speed is lost, the fall is not
            }
            if (on_map[1] - want[1]).abs() > 1e-4 {
                t.v[2] = 0.0;
            }
            t.p = [on_map[0], t.p[1] + t.v[1] * DT, on_map[1]];
            let landed = t.p[1] <= 0.0 && t.v[1] < 0.0;
            if landed {
                t.p[1] = 0.0;
            }
            let m = &mut self.mechs[j];
            m.pos = t.p;
            m.vel = [0.0, 0.0];
            m.vel_y = 0.0;
            if landed {
                self.cat.thrown[j] = None;
                Self::settle(&self.table.solid, &self.table.layout, &mut self.mechs[j]); // never land inside a pillar or pinned against the edge
                self.cat_damage(j, crate::cat::LAND_DAMAGE, 14.0, [0.0, 3.0, 0.0], false);
                self.events.impacts.push([t.p[0], 0.5, t.p[2]]);
            } else {
                self.cat.thrown[j] = Some(t);
            }
        }
    }
}
