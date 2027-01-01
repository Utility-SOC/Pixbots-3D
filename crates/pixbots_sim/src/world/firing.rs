//! Aiming and firing: mounts, homing, special weapons, and shots in flight.

use super::*;

/// Everything in the air or burning on the table.
pub(super) struct Flying {
    pub(super) shots: Vec<Shot>,
    pub(super) fields: Vec<Field>,
    pub(super) blasts: Vec<Blast>,
    /// Mortar shells in the air (empty unless a Mythic mount fires them).
    pub(super) mortars: Vec<crate::weapons::Mortar>,
    /// Battleship shells in the air.
    pub(super) naval_shells: Vec<crate::weapons::NavalShell>,
    /// A Lance beam's lingering residue (G's): (from, to, seconds left, damage per pulse, owner, element).
    pub(super) residue: Vec<([f32; 3], [f32; 3], f32, f32, u8, u8)>,
    pub(super) orbs: Vec<crate::weapons::Orb>,
    /// Resonator pulls under way, and the lanes of charging bosses.
    pub(super) pulls: Vec<Pull>,
}

impl Default for Flying {
    fn default() -> Self {
        Self {
            shots: Vec::with_capacity(MAX_SHOTS),
            fields: Vec::new(),
            blasts: Vec::new(),
            mortars: Vec::new(),
            naval_shells: Vec::new(),
            residue: Vec::new(),
            orbs: Vec::new(),
            pulls: Vec::new(),
        }
    }
}

/// The height a homing shot steers for: the middle of the body as it stands (it differs from maker to maker, and sinks when the legs go). A bot
/// with no cubes to measure uses `HOMING_HEIGHT`.
pub(super) fn aim_height(m: &MechState) -> f32 {
    let mid = if m.aim_y > 0.0 { m.aim_y } else { HOMING_HEIGHT };
    m.pos[1] + (mid * m.s() - m.drop).max(1.0)
}

/// Share of a fully vampiric shot's damage that mends the shooter, and the vampiric share a shot needs for it (G's numbers).
const LEECH: f32 = 0.3;
const LEECH_MIN: f32 = 0.1;

impl World {
    /// Enemies take cover and peek (`cover_command`).
    /// Homing shots lead their target (on in the game).
    pub fn set_homing_lead(&mut self, on: bool) {
        self.homing_lead = on;
    }

    /// Why the player's guns are not firing, as far as the sim can tell (for the "guns silent" log; the user, 2026-11-27 and 2026-11-29:
    /// guns stopped firing and looked intact, not reproduced).
    pub fn guns_report(&self) -> String {
        let fc = self.fire[0];
        let n = self.mounts[0].len();
        let is_attached = |m: &MountSpec| match (m.muzzle.mount, self.bodies[0].as_ref()) {
            (Some((g, c)), Some(b)) => b.is_attached(g, c),
            _ => true,
        };
        let attached = self.mounts[0].iter().filter(|m| is_attached(m)).count();
        let bit = 1u8 << fc.active.min(GROUP_COUNT as u8 - 1);
        let in_group = self.mounts[0].iter().filter(|m| m.groups & bit != 0).count();
        let in_group_attached = self.mounts[0].iter().filter(|m| m.groups & bit != 0 && is_attached(m)).count();
        let cds: Vec<String> = self.mount_cd[0].iter().map(|c| format!("{c:.1}")).collect();
        format!(
            "mounts {n}, attached {attached}, active group {} ({in_group} in it, {in_group_attached} attached), mode {:?}, trigger {}, alpha {}, cooldowns [{}], venting {:?}, dead {}, reboot {}, grace {}, cloaked {}, phase {:?}, melee cd {:.1}",
            fc.active + 1, fc.mode(), fc.trigger, fc.alpha, cds.join(" "), self.heat.vent, self.mechs[0].dead, self.lives.reboot, self.lives.grace, self.cloak.on, self.director.phase, self.melee_cd
        )
    }

    /// Plain-language reason why player 0's guns are silent while the trigger is held, if known.
    pub fn guns_silent_hint(&self) -> Option<String> {
        let fc = self.fire[0];
        let is_attached = |m: &MountSpec| match (m.muzzle.mount, self.bodies[0].as_ref()) {
            (Some((g, c)), Some(b)) => b.is_attached(g, c),
            _ => true,
        };
        let non_orbit_attached = self.mounts[0].iter().filter(|m| m.special != crate::weapons::SPECIAL_ORBIT && is_attached(m)).count();
        if !self.mounts[0].is_empty() && non_orbit_attached == 0 {
            return Some("ALL WEAPONS SHOT OFF — CLOSE IN TO MELEE".to_string());
        }
        let bit = 1u8 << fc.active.min(GROUP_COUNT as u8 - 1);
        let active_attached: Vec<usize> = (0..self.mounts[0].len())
            .filter(|&k| {
                let m = &self.mounts[0][k];
                m.special != crate::weapons::SPECIAL_ORBIT && (fc.alpha || m.groups & bit != 0) && is_attached(m)
            })
            .collect();
        if !fc.alpha && active_attached.is_empty() {
            return Some(format!("GROUP {} WEAPONS SHOT OFF — SWITCH GROUP OR ALPHA STRIKE", fc.active + 1));
        }
        if !active_attached.is_empty() && active_attached.iter().all(|&k| self.heat_part(k).is_some_and(|p| self.heat.vent[p] > 0)) {
            return Some("WEAPONS VENTING HEAT — WAIT FOR COOL DOWN".to_string());
        }
        if self.mounts[0].is_empty() || active_attached.iter().all(|&k| self.mounts[0][k].damage <= 0.0) {
            return Some("NO ENERGY REACHES YOUR GUNS — PRESS TAB, THEN FIX ROUTING".to_string());
        }
        None
    }

    /// A quiet Training lesson: the enemy bots stand down (no score, no loot) and the wave stays open.
    pub fn quiet_lesson(&mut self) {
        self.waves.hold_open = true;
        self.stand_down_enemies();
    }

    /// Whether a quiet lesson holds the wave open: its enemies are out of the fight, not shot down, and are not drawn.
    pub fn in_quiet_lesson(&self) -> bool {
        self.waves.hold_open
    }

    /// The lessons are over (finished or skipped): the wave they held open is fought after all. Its enemies come back whole, none of them nearer
    /// than a wave's enemies start, and the wave is timed from now. Nothing happens when no lesson held the wave.
    pub fn end_quiet_lesson(&mut self) {
        if !std::mem::take(&mut self.waves.hold_open) || self.director.phase != Phase::Fighting {
            return;
        }
        let me = self.mechs[0].pos;
        for j in 1..self.mechs.len() {
            if !self.mechs[j].dead || self.bodies[j].as_ref().is_some_and(|b| b.is_dead()) {
                continue;
            }
            let mut spot = [self.mechs[j].pos[0], self.mechs[j].pos[2]];
            let r = self.rng.stream("lesson_end");
            for _ in 0..24 {
                let (gx, gz) = self.table.nav.cell_of(spot[0], spot[1]);
                if (spot[0] - me[0]).dhypot(spot[1] - me[2]) > 200.0 && !self.table.nav.is_solid(gx, gz) {
                    break;
                }
                spot = self.table.layout.random_spot(r);
            }
            let m = &mut self.mechs[j];
            m.dead = false;
            m.pos = [spot[0], m.pos[1], spot[1]];
            m.vel = [0.0, 0.0];
            self.scored[j] = false;
        }
        self.waves.tel_start = self.tick;
    }

    /// Bot-local point for a world point, for one of a bot's two rotating groups (legs / torso).
    pub(super) fn world_to_local(m: &MechState, yaw: f32, p: [f32; 3]) -> [f32; 3] {
        let (st, ct) = yaw.dsin_cos();
        let (dx, dz) = (p[0] - m.pos[0], p[2] - m.pos[2]);
        let k = 1.0 / m.s(); // the body is in its own units: a scaled bot is a smaller thing in the world
        [(dx * ct + dz * st) * k, (p[1] - m.pos[1] + m.drop) * k, (-dx * st + dz * ct) * k]
    }

    /// Distance along a unit-direction ray to the first living enemy cube (so the reticle and the shots' convergence sit on the target).
    pub(super) fn ray_body_distance(&self, shooter: usize, origin: [f32; 3], dir: [f32; 3], max: f32) -> Option<f32> {
        let team = self.mechs[shooter].team;
        let dxz2 = dir[0] * dir[0] + dir[2] * dir[2];
        if dxz2 < 1e-6 {
            return None;
        }
        let mut best: Option<f32> = None;
        for j in 0..self.mechs.len() {
            let m = self.mechs[j];
            if j == shooter || m.dead || (!self.friendly_fire && m.team == team) {
                continue;
            }
            let Some(body) = &self.bodies[j] else { continue };
            // closest horizontal approach of the ray to this bot; skip bots well off the line
            let (ox, oz) = (origin[0] - m.pos[0], origin[2] - m.pos[2]);
            let t0 = -(ox * dir[0] + oz * dir[2]) / dxz2;
            let (px, pz) = (ox + dir[0] * t0, oz + dir[2] * t0);
            if px * px + pz * pz > (24.0 * m.s()).powi(2) || t0 < -30.0 || t0 > max + 30.0 {
                continue;
            }
            let (ta, tb) = ((t0 - 32.0 * m.s()).max(0.0), (t0 + 32.0 * m.s()).min(max));
            if tb <= ta {
                continue;
            }
            let at = |t: f32| [origin[0] + dir[0] * t, origin[1] + dir[1] * t, origin[2] + dir[2] * t];
            for (group, yaw) in [(GROUP_TORSO, m.torso_yaw), (GROUP_LEGS, m.leg_yaw)] {
                if let Some((_, f)) = body.sweep(group, Self::world_to_local(&m, yaw, at(ta)), Self::world_to_local(&m, yaw, at(tb))) {
                    let d = ta + f * (tb - ta);
                    best = Some(best.map_or(d, |b| b.min(d)));
                }
            }
        }
        best
    }

    /// Debug aid: what bot `i`'s aim ray hits (the table's pieces, a bot's body), metres.
    pub fn aim_debug(&self, i: usize) -> (Option<f32>, Option<f32>, [f32; 3]) {
        let m = self.mechs[i];
        let (sy, cy) = m.aim_yaw.dsin_cos();
        let (sp, cp) = m.aim_pitch.dsin_cos();
        let dir = [sy * cp, sp, -cy * cp];
        (ray_distance(m.eye, dir, MAX_CONVERGE, &self.table.pillars), self.ray_body_distance(i, m.eye, dir, MAX_CONVERGE), m.eye)
    }

    /// Debug aid: the pitches (radians, 0.01 steps) at which bot `i`'s aim ray, at its current yaw, meets an enemy body.
    pub fn aim_scan(&self, i: usize) -> Vec<f32> {
        let m = self.mechs[i];
        let (sy, cy) = m.aim_yaw.dsin_cos();
        (-30..=30)
            .map(|k| k as f32 * 0.01)
            .filter(|p| {
                let (sp, cp) = p.dsin_cos();
                self.ray_body_distance(i, m.eye, [sy * cp, sp, -cy * cp], MAX_CONVERGE).is_some()
            })
            .collect()
    }

    /// Whether bot `i` still has a gun (a bot with no packet mounts at all fires the classic way and always counts; an Orbiting Array is no gun).
    pub(super) fn armed(&self, i: usize) -> bool {
        self.mounts[i].is_empty()
            || self.mounts[i].iter().any(|m| {
                m.special != crate::weapons::SPECIAL_ORBIT
                    && match (m.muzzle.mount, self.bodies[i].as_ref()) {
                        (Some((g, c)), Some(b)) => b.is_attached(g, c),
                        _ => true,
                    }
            })
    }

    pub(super) fn update_aim_ranges(&mut self) {
        for i in 0..self.mechs.len() {
            let m = self.mechs[i];
            // aim rays start at the camera (the eye), so what the reticle covers on screen is exactly where the shots converge
            let eye = m.eye;
            let chest = [m.pos[0], m.pos[1] + 12.0 * m.s(), m.pos[2]];
            let back = ((eye[0] - chest[0]).powi(2) + (eye[1] - chest[1]).powi(2) + (eye[2] - chest[2]).powi(2)).sqrt();
            let (sy, cy) = m.aim_yaw.dsin_cos();
            let (sp, cp) = m.aim_pitch.dsin_cos();
            let dir = [sy * cp, sp, -cy * cp];
            let env = ray_distance(eye, dir, MAX_CONVERGE, &self.table.pillars);
            let body = self.ray_body_distance(i, eye, dir, MAX_CONVERGE);
            let hit = match (env, body) {
                (Some(a), Some(b)) => a.min(b),
                (Some(a), None) | (None, Some(a)) => a,
                (None, None) => MAX_CONVERGE,
            };
            // never converge closer than the barrels can cross, measured from the bot (the camera may be well behind it)
            self.mechs[i].aim_range = hit.clamp(MIN_CONVERGE + back, MAX_CONVERGE + back);
        }
    }

    /// Volleys while fire is held (no recoil on the shooter), then advance every shot with swept hit tests.
    pub(super) fn fire_and_step_shots(&mut self) {
        for i in 0..self.mechs.len() {
            if i == 0 && (self.rts.mode || self.rts.pilot.is_some()) {
                continue; // Carrier RTS command/piloting does not fire the parked carrier mech
            }
            self.fire_cd[i] = (self.fire_cd[i] - DT).max(0.0);
            if self.ecloak.get(i).is_some_and(|c| c.has && (c.on || c.armed_in > 0)) {
                continue; // cloaked, or just shown: it may not fire yet
            }
            if !self.mounts[i].is_empty() {
                self.fire_packet_mounts(i);
                continue;
            }
            if self.fire_held[i] && !self.mechs[i].dead && self.fire_cd[i] <= 0.0 {
                let m = self.mechs[i];
                let kind = WeaponKind::from_index(m.weapon as usize);
                let st = kind.stats();
                // kinetic fires every muzzle on the bot's own rate; the heavy weapons fire one projectile from the first working muzzle
                let (interval, one) = if kind == WeaponKind::Kinetic { (self.weapons[i].interval, false) } else { (st.interval, true) };
                self.fire_cd[i] = interval;
                let (sy, cy) = m.aim_yaw.dsin_cos();
                let (sp, cp) = m.aim_pitch.dsin_cos();
                let aim = [sy * cp, sp, -cy * cp];
                let r = m.aim_range;
                let target = [m.eye[0] + aim[0] * r, m.eye[1] + aim[1] * r, m.eye[2] + aim[2] * r];
                let (st_y, ct_y) = m.torso_yaw.dsin_cos();
                let drop = m.drop;
                for mz in self.muzzles[i].clone() {
                    if let (Some((g, c)), Some(body)) = (mz.mount, self.bodies[i].as_ref()) {
                        if !body.is_attached(g, c) {
                            continue; // the gun was shot off (or fell off with its arm)
                        }
                    }
                    let local = mz.pos.map(|v| v * m.s());
                    // arms ride with the torso: rotate the bot-local muzzle by the torso yaw
                    let pos = [m.pos[0] + local[0] * ct_y - local[2] * st_y, m.pos[1] + local[1] - drop, m.pos[2] + local[0] * st_y + local[2] * ct_y];
                    let d = [target[0] - pos[0], target[1] - pos[1], target[2] - pos[2]];
                    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-3);
                    if self.flying.shots.len() >= MAX_SHOTS {
                        self.flying.shots.remove(0);
                    }
                    self.flying.shots.push(Shot {
                        pos,
                        vel: [d[0] / len * st.speed, d[1] / len * st.speed, d[2] / len * st.speed],
                        ttl: st.ttl,
                        owner: i as u8,
                        kind: kind as u8,
                        dmg: 0.0,
                        elem: 0,
                        mix: [0; crate::projectile::SYNERGIES],
                        pierce: 0,
                        seek: false,
                        stray: 0.0,
                        prey: None,
                        area: 0.0,
                        straight: false,
                        procs: 0,
                    });
                    self.events.flashes.push(pos);
                    self.events.fired.push(Fired { pos, owner: i as u8, elem: 7, kind: kind as u8 });
                    if one {
                        break;
                    }
                }
            }
        }
        self.step_drones();
        self.step_vehicles();
        self.step_mortars();
        self.step_naval_shells();
        if !self.flying.orbs.is_empty() || !self.events.lance_fx.is_empty() {
            self.step_specials();
        }
        self.step_residue();
        if !self.tiles.reactive_queue.is_empty() {
            self.step_reactive();
        }
        self.step_gadgets();
        self.step_enemy_smoke();
        let mut k = 0;
        while k < self.flying.shots.len() {
            let mut sh = self.flying.shots[k];
            let p0 = sh.pos;
            // elements bend the flight (vampiric homes, fire drags, poison lobs, vortex swirls): only a packet shot with such a share pays for it
            let mut push = [0.0f32; 3];
            if sh.mix != [0; crate::projectile::SYNERGIES] || sh.seek {
                let mut fs = crate::flight::shares(&sh.mix);
                if sh.straight {
                    fs.vampiric = 0.0; // no homing for this shot (the fire drag, ice and swirl still apply)
                }
                if sh.seek {
                    // a rack's seeking missile steers like a vampiric shot, whatever it is made of (and never hunts the furthest bot)
                    fs.vampiric = fs.vampiric.max(tune().seek_turn_share * if self.homing_lead { SEEK_TURN_GAME } else { 1.0 });
                }
                if fs.any() {
                    let kind_speed = WeaponKind::from_index(sh.kind as usize).stats().speed;
                    let flown = (WeaponKind::from_index(sh.kind as usize).stats().ttl / (1.0 + crate::flight::PIERCE_SPEED * fs.pierce) - sh.ttl).max(0.0);
                    let clear = fs.kinetic <= 0.2 || flown >= 0.08;
                    if sh.seek && !sh.prey.is_some_and(|p| self.prey_stands(sh.owner as usize, p)) {
                        // it has no target yet, or that one is gone: the next one ahead of it
                        sh.prey = self.pick_prey(sh.owner as usize, sh.pos, sh.vel);
                        self.flying.shots[k].prey = sh.prey;
                    }
                    let prey = if fs.homes() && clear { self.homing_prey(&sh, &fs) } else { None };
                    if prey.is_some_and(|p| p.1) {
                        // a close miss: from here it flies straight on, and does not come round again
                        (sh.seek, sh.straight) = (false, true);
                        (self.flying.shots[k].seek, self.flying.shots[k].straight) = (false, true);
                    }
                    let to_target = prey.map(|p| p.0);
                    sh.vel = crate::flight::steer(sh.vel, to_target, &fs, kind_speed, DT);
                    self.flying.shots[k].vel = sh.vel;
                    push = crate::flight::push(sh.vel, &fs, flown);
                }
            }
            let p1 = [p0[0] + (sh.vel[0] + push[0]) * DT, p0[1] + (sh.vel[1] + push[1]) * DT, p0[2] + (sh.vel[2] + push[2]) * DT];
            self.flying.shots[k].ttl -= DT;
            // a vortex shot drags every bot (and drone) of the other side toward it as it flies, hard: it offsets the spiral it flies in and throws whoever it
            // passes or hits around (the user, 2026-11-25). The pull and reach scale with the vortex share of the shot (a classic vortex orb is all vortex).
            let vshare = if sh.kind == WeaponKind::Vortex as u8 {
                1.0
            } else if sh.mix != [0; crate::projectile::SYNERGIES] {
                crate::flight::shares(&sh.mix).vortex
            } else {
                0.0
            };
            if vshare >= tune().vortex_flight_min {
                let energy_scale = if sh.dmg > 200.0 { (sh.dmg / 200.0).dpowf(0.25).clamp(1.0, 6.0) } else { 1.0 };
                let radius = (WeaponKind::Vortex.stats().radius * (0.5 + 0.5 * vshare) * energy_scale * (1.0 + sh.area))
                    .min(self.table.layout.half_extents()[0].max(self.table.layout.half_extents()[1]));
                self.vortex_pull(sh.owner as usize, p1, radius, tune().vortex_flight_pull * vshare * energy_scale);
            }
            let env_t = match (env_hit(p0, p1, &self.table.pillars), self.table_wall_hit(p0, p1)) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            };
            // earliest hit on a living enemy bot's cubes
            let mut body_hit: Option<(usize, usize, f32)> = None; // (mech, cube, t)
            let team = self.team_of(sh.owner as usize);
            for j in 0..self.mechs.len() {
                if j == sh.owner as usize || self.mechs[j].dead || (self.mechs[j].team == team && !self.friendly_fire) {
                    continue;
                }
                let m = self.mechs[j];
                // reject shots whose segment stays well away from this bot
                if seg_distance_xz(p0, p1, m.pos) > 24.0 * m.s() || p0[1].min(p1[1]) > 40.0 * m.s() {
                    continue;
                }
                if let Some((ci, t)) = self.sweep_bot(j, p0, p1) {
                    if body_hit.is_none_or(|b| t < b.2) {
                        body_hit = Some((j, ci, t));
                    }
                }
            }
            let lerp = |t: f32| [p0[0] + (p1[0] - p0[0]) * t, p0[1] + (p1[1] - p0[1]) * t, p0[2] + (p1[2] - p0[2]) * t];
            // Major Tom has a body too: a shot that reaches him first stops there (he takes no damage, but he notices)
            let cat_t = self.cat.visit.and_then(|c| c.hit_by_segment(p0, p1));
            let env_t = match (env_t, cat_t) {
                (Some(e), Some(c)) if c < e && body_hit.is_none_or(|b| c < b.2) => {
                    self.cat_struck(1.0, lerp(c), sh.owner as usize);
                    Some(c)
                }
                (None, Some(c)) if body_hit.is_none_or(|b| c < b.2) => {
                    self.cat_struck(1.0, lerp(c), sh.owner as usize);
                    Some(c)
                }
                (e, _) => e,
            };
            let kind = WeaponKind::from_index(sh.kind as usize);
            let mut consumed = true;
            // an enemy shot that reaches a drone before anything else strikes it
            let blocker = match (body_hit, env_t) {
                (Some((_, _, t)), Some(e)) => Some(t.min(e)),
                (Some((_, _, t)), None) => Some(t),
                (None, e) => e,
            };
            let drone_hit =
                if self.wing.list.is_empty() || team == 0 { None } else { self.drone_hit_by(p0, p1).filter(|(_, t)| blocker.is_none_or(|b| *t <= b)) };
            if let Some((di, t)) = drone_hit {
                let base = if sh.dmg > 0.0 { sh.dmg } else { self.weapons.get(sh.owner as usize).map_or(SHOT_DAMAGE, |w| w.damage) };
                self.drone_struck(di, base * self.rule_mult(sh.owner as usize), lerp(t));
                if kind != WeaponKind::Kinetic {
                    self.shot_lands(sh.owner as usize, kind, lerp(t), None, sh.dmg, sh.elem, 1.0 + sh.area);
                }
                self.flying.shots.swap_remove(k);
                continue;
            }
            // a vehicle of the other side in the way takes the shot first (a shell or rocket bursts on it)
            let vehicle_hit = if self.vehicles.is_empty() { None } else { self.vehicle_hit_by(p0, p1, team).filter(|(_, t)| blocker.is_none_or(|b| *t <= b)) };
            if let Some((vi, t)) = vehicle_hit {
                // a shot through a weak spot lands on it (a critical hit)
                let at = self.vehicle_weak_hit(vi, p0, p1).unwrap_or(lerp(t));
                let had = self.vehicles[vi].hp.max(0.0);
                if kind == WeaponKind::Kinetic {
                    let base = if sh.dmg > 0.0 { sh.dmg } else { self.weapons.get(sh.owner as usize).map_or(SHOT_DAMAGE, |w| w.damage) };
                    let dmg = base * self.rule_mult(sh.owner as usize);
                    self.bank_nuke(sh.owner as usize, dmg, at);
                    self.vehicle_struck(vi, dmg, at);
                } else {
                    self.shot_lands(sh.owner as usize, kind, at, None, sh.dmg, sh.elem, 1.0 + sh.area);
                }
                self.leech(&sh, had - self.vehicles.get(vi).map_or(0.0, |v| v.hp.max(0.0)));
                self.flying.shots.swap_remove(k);
                continue;
            }
            let hit_a_body = matches!((body_hit, env_t), (Some((_, _, t)), e) if e.is_none_or(|et| t <= et));
            match (body_hit, env_t) {
                (Some((j, ci, t)), e) if e.is_none_or(|et| t <= et) => {
                    self.events.chain_hit.clear();
                    let had = self.hit_points(j);
                    self.shot_lands(sh.owner as usize, kind, lerp(t), Some((j, ci)), sh.dmg, sh.elem, 1.0 + sh.area);
                    self.leech(&sh, had - self.hit_points(j));
                    // what a Resonator handed this shot (2026-12-17): each element leaves its status too, at half strength (G's 0.5 proc), a
                    // lightning one also chains on from the bot it hit, and a vortex one drags every bot the shot reached, once, to the impact
                    if sh.procs != 0 && self.statuses.enabled && sh.dmg > 0.0 {
                        // (a killing shot passes its effects on too; only the statuses need a living bot)
                        for e in 0..16u8 {
                            if sh.procs & (1 << e) != 0 && e != sh.elem && !self.mechs[j].dead {
                                self.give_status(j, e, sh.dmg * PROC_STRENGTH, Some(sh.owner as usize));
                            }
                        }
                        let at = lerp(t);
                        if sh.procs & (1 << crate::status::LIGHTNING) != 0 && sh.elem != crate::status::LIGHTNING {
                            self.lightning_chain(sh.owner as usize, j, sh.dmg * PROC_STRENGTH, sh.elem, at);
                        }
                        if sh.procs & (1 << PROC_VORTEX) != 0 && sh.elem != PROC_VORTEX {
                            let mut caught = vec![j];
                            caught.extend(self.events.chain_hit.iter().copied());
                            self.pull_together(sh.owner as usize, &caught, at, sh.dmg * PROC_STRENGTH);
                        }
                    }
                }
                (_, Some(et)) => self.shot_lands(sh.owner as usize, kind, lerp(et), None, sh.dmg, sh.elem, 1.0 + sh.area),
                _ if self.flying.shots[k].ttl <= 0.0 && kind != WeaponKind::Kinetic => {
                    self.shot_lands(sh.owner as usize, kind, p1, None, sh.dmg, sh.elem, 1.0 + sh.area)
                } // spent in the air: still goes off
                _ => consumed = false,
            }
            if consumed && hit_a_body && sh.pierce > 0 && self.flying.shots[k].ttl > 0.0 {
                // a beam goes on through the bot it hit, a little weaker
                // (it is carried clear of the bot's body at once, so passing through one bot costs one of its passes, not one per cube)
                self.flying.shots[k].pierce -= 1;
                self.flying.shots[k].dmg *= 0.7;
                let v = sh.vel;
                let speed = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-3);
                let at = lerp(body_hit.map_or(1.0, |b| b.2));
                let ahead = [at[0] + v[0] / speed * 24.0, at[1] + v[1] / speed * 24.0, at[2] + v[2] / speed * 24.0];
                let far = |a: [f32; 3], b: [f32; 3]| (a[0] - p0[0]).powi(2) + (a[2] - p0[2]).powi(2) > (b[0] - p0[0]).powi(2) + (b[2] - p0[2]).powi(2);
                self.flying.shots[k].pos = if far(ahead, p1) { ahead } else { p1 };
                k += 1;
            } else if consumed || self.flying.shots[k].ttl <= 0.0 {
                self.flying.shots.swap_remove(k);
            } else {
                self.flying.shots[k].pos = p1;
                k += 1;
            }
        }
    }

    /// The hit points bot `j` has left.
    fn hit_points(&self, j: usize) -> f32 {
        self.bodies.get(j).and_then(|b| b.as_ref()).map_or(0.0, |b| b.integrity() * b.max_hp())
    }

    /// A vampiric shot mends the bot that fired it (G: 0.3 of the shot's damage times its vampiric share, never more than it really took). Only cubes
    /// that still stand are mended. A boss gains nothing: it is long enough in the felling.
    fn leech(&mut self, sh: &Shot, took: f32) {
        let (owner, share) = (sh.owner as usize, crate::flight::shares(&sh.mix).vampiric);
        if !self.statuses.enabled || sh.dmg <= 0.0 || share <= LEECH_MIN || took <= 0.0 {
            return;
        }
        if self.mechs.get(owner).is_some_and(|m| !m.dead) && !self.bosses.active.iter().any(|b| b.0 == owner) {
            self.heal_body(owner, (sh.dmg * self.rule_mult(owner) * LEECH * share).min(took));
        }
    }

    /// How much further (or less far) bot `i` must lead than with a kinetic bolt: its first working gun's own shot speed decides (nothing for a Lance).
    pub(super) fn lead_scale(&self, i: usize) -> f32 {
        let bit = 1u8 << self.fire[i].active.min(GROUP_COUNT as u8 - 1);
        let Some(m) = self.mounts[i].iter().find(|m| m.groups & bit != 0 && m.special != crate::weapons::SPECIAL_ORBIT) else { return 1.0 };
        if m.special == crate::weapons::SPECIAL_LANCE {
            return 0.0;
        }
        let fs = crate::flight::shares(&m.mix);
        let speed =
            m.kind.stats().speed * if m.pattern == FirePattern::Beam { 3.0 } else { 1.0 } * if fs.any() { crate::flight::launch_speed(&fs) } else { 1.0 };
        crate::projectile::SHOT_SPEED / speed.max(1.0)
    }

    /// The direction from `pos` to the nearest living enemy bot within `tune().lightning_range` that is also within `tune().lightning_cone` of the aim direction `aim`.
    pub(super) fn lightning_lock(&self, owner: usize, pos: [f32; 3], aim: [f32; 3]) -> Option<[f32; 3]> {
        let me = *self.mechs.get(owner)?;
        let team = me.team;
        let alen = (aim[0] * aim[0] + aim[1] * aim[1] + aim[2] * aim[2]).sqrt().max(1e-3);
        let mut best: Option<(f32, [f32; 3])> = None;
        for m in &self.mechs {
            if m.dead || m.team == team || crate::ai::unseen_by(m, &me) {
                continue;
            }
            let d = [m.pos[0] - pos[0], m.pos[1] + HOMING_HEIGHT * m.s() - m.drop - pos[1], m.pos[2] - pos[2]];
            let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-3);
            if dist > tune().lightning_range || (d[0] * aim[0] + d[1] * aim[1] + d[2] * aim[2]) / (dist * alen) < tune().lightning_cone.dcos() {
                continue;
            }
            if best.is_none_or(|(b, _)| dist < b) {
                best = Some((dist, d));
            }
        }
        // lightning bends onto vehicles too, stealthy or not
        for v in self.vehicles.iter().filter(|v| v.active() && v.team != team) {
            let d = [v.pos[0] - pos[0], v.pos[1] - pos[1], v.pos[2] - pos[2]];
            let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-3);
            if dist > tune().lightning_range || (d[0] * aim[0] + d[1] * aim[1] + d[2] * aim[2]) / (dist * alen) < tune().lightning_cone.dcos() {
                continue;
            }
            if best.is_none_or(|(b, _)| dist < b) {
                best = Some((dist, d));
            }
        }
        best.map(|b| b.1)
    }

    /// Where a homing shot is steering: the vector from it to the nearest living enemy bot within reach (the furthest, for a kinetic and vampiric mix).
    #[cfg(test)]
    pub(super) fn homing_vector(&self, sh: &Shot, fs: &crate::flight::Shares) -> Option<[f32; 3]> {
        self.homing_prey(sh, fs).map(|p| p.0)
    }

    /// `homing_vector`, and whether a missile that is to miss is so close to its target now that it stops steering and flies past.
    fn homing_prey(&self, sh: &Shot, fs: &crate::flight::Shares) -> Option<([f32; 3], bool)> {
        if sh.seek {
            return self.homing_onto(sh, fs, sh.prey);
        }
        // a homing shot that is no missile goes for the player's lock if that is in its reach, else for whatever is nearest to it
        self.missile_lock(sh.owner as usize).and_then(|p| self.homing_onto(sh, fs, Some(p))).or_else(|| self.homing_onto(sh, fs, None))
    }

    /// `homing_prey`, for one enemy alone or (`only` is None) the nearest.
    fn homing_onto(&self, sh: &Shot, fs: &crate::flight::Shares, only: Option<crate::projectile::Prey>) -> Option<([f32; 3], bool)> {
        use crate::projectile::Prey;
        let me = *self.mechs.get(sh.owner as usize)?;
        let team = me.team;
        let reach = if sh.seek { tune().seek_range.max(crate::flight::homing_range(fs)) } else { crate::flight::homing_range(fs) };
        // a missile sent after a locked enemy goes however far that is
        let reach = if sh.seek && only.is_some() && only == self.missile_lock(sh.owner as usize) { f32::MAX } else { reach };
        let far = fs.hunts_far();
        let mut best: Option<(f32, [f32; 3], f32)> = None; // (how far, the way there, the target's radius)
        let shot_speed = (sh.vel[0] * sh.vel[0] + sh.vel[1] * sh.vel[1] + sh.vel[2] * sh.vel[2]).sqrt().max(1.0);
        for (j, m) in self.mechs.iter().enumerate() {
            if only.is_some_and(|p| p != Prey::Bot(j as u16)) {
                continue;
            }
            if m.dead || m.team == team || crate::ai::unseen_by(m, &me) {
                continue; // a guided shot sees no more than the bot that fired it
            }
            let mut d = [m.pos[0] - sh.pos[0], aim_height(m) - sh.pos[1], m.pos[2] - sh.pos[2]];
            let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            if dist > reach {
                continue;
            }
            // lead it: aim where it will be when the shot gets there (a dodging bot is never where it was; the user, 2026-11-29)
            if self.homing_lead {
                let t = (dist / shot_speed).min(HOMING_LEAD_MAX);
                d[0] += m.vel[0] * t;
                d[2] += m.vel[1] * t;
            }
            if best.is_none_or(|(b, ..)| if far { dist > b } else { dist < b }) {
                best = Some((dist, d, m.radius()));
            }
        }
        // vehicles are prey too (2026-11-27, the user): a seeking missile never locks onto a stealthy one, a vampiric shot chases them all
        let spot = sh.owner == 0 && self.gadgets.spec.uplink;
        for v in self.vehicles.iter().filter(|v| v.active() && v.team != team && !(sh.seek && v.stealthy())) {
            if only.is_some_and(|p| p != Prey::Vehicle(v.id)) {
                continue;
            }
            // a Spotter Uplink steers the player's homing shots onto the nearest weak spot
            let aim_at = if spot {
                v.weak_points()
                    .into_iter()
                    .map(|(c, _)| c)
                    .min_by(|a, b| {
                        let da = (a[0] - sh.pos[0]).powi(2) + (a[2] - sh.pos[2]).powi(2);
                        let db = (b[0] - sh.pos[0]).powi(2) + (b[2] - sh.pos[2]).powi(2);
                        da.total_cmp(&db)
                    })
                    .unwrap_or(v.pos)
            } else {
                v.pos
            };
            let d = [aim_at[0] - sh.pos[0], aim_at[1] - sh.pos[1], aim_at[2] - sh.pos[2]];
            let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            if dist > reach {
                continue;
            }
            if best.is_none_or(|(b, ..)| if far { dist > b } else { dist < b }) {
                best = Some((dist, d, v.kind.stats().radius));
            }
        }
        let (_, mut aim, size) = best?;
        let mut past = false;
        if sh.stray != 0.0 {
            // a missile's own error: it steers beside the middle of its target, not above it
            let flat = aim[0].dhypot(aim[2]);
            past = sh.stray.abs() >= crate::weapons::STRAY_MISS && flat < size * (sh.stray.abs() + 2.0);
            if flat > 1e-3 {
                let off = sh.stray * size / flat;
                (aim[0], aim[2]) = (aim[0] - aim[2] * off, aim[2] + aim[0] * off);
            }
        }
        if sh.seek {
            // a target behind or beside the missile: climb first, leaning a little toward it, and only turn once pointing mostly up, so the turn
            // always goes over the top. Blending straight from the launch heading to the target cancels the sideways parts and leaves whatever
            // vertical part the launch had: a launch pitched down at 90, 180 or 270 degrees dived into the bot that fired it (the user, 2026-11-26).
            let (vl, al) =
                ((sh.vel[0] * sh.vel[0] + sh.vel[1] * sh.vel[1] + sh.vel[2] * sh.vel[2]).sqrt(), (aim[0] * aim[0] + aim[1] * aim[1] + aim[2] * aim[2]).sqrt());
            if vl > 1e-3 && al > 1e-3 {
                let cos3 = (sh.vel[0] * aim[0] + sh.vel[1] * aim[1] + sh.vel[2] * aim[2]) / (vl * al);
                let up = sh.vel[1] / vl;
                // only near the bot that fired it: further out a missile homes as usual (above its target it would otherwise keep climbing)
                let home = self.mechs.get(sh.owner as usize).map_or(f32::MAX, |m| (m.pos[0] - sh.pos[0]).dhypot(m.pos[2] - sh.pos[2]));
                if home < SEEK_CLEAR && cos3 < SEEK_OVER_COS && up < SEEK_OVER_UP {
                    return Some(([aim[0] * 0.6, al, aim[2] * 0.6], past));
                }
            }
            // a missile that has to turn round climbs while it does (the further round, the higher), so it comes back over the top of the bot
            // that fired it instead of through it, then dives onto the target once it faces it. Anywhere else it goes straight for the target.
            let near_home = self.mechs.get(sh.owner as usize).is_some_and(|m| (m.pos[0] - sh.pos[0]).dhypot(m.pos[2] - sh.pos[2]) < SEEK_CLEAR);
            let (vh, dh) = ((sh.vel[0] * sh.vel[0] + sh.vel[2] * sh.vel[2]).sqrt(), (aim[0] * aim[0] + aim[2] * aim[2]).sqrt());
            if near_home && vh > 1e-3 && dh > 1e-3 {
                let cos = (sh.vel[0] * aim[0] + sh.vel[2] * aim[2]) / (vh * dh);
                aim[1] += tune().seek_loft * (1.0 - cos) * 0.5 * (dh / 120.0).min(1.0);
            }
        }
        Some((aim, past))
    }

    /// A seeking missile's own error (`Shot::stray`): a share `miss` of them pass close by, the rest land somewhere on the body.
    pub(super) fn roll_stray(&mut self, miss: f32) -> f32 {
        use crate::weapons::{STRAY_HIT, STRAY_MISS};
        let r = self.rng.stream("seek_stray");
        let (goes_wide, side, k) = (r.next_f32() < miss, if r.next_f32() < 0.5 { -1.0 } else { 1.0 }, r.next_f32());
        side * if goes_wide { STRAY_MISS + 0.8 * k } else { STRAY_HIT * k }
    }

    /// A packet-driven bot's volley: every weapon mount throws the shot its packet makes, each on its own interval. Every shot a person fires carries the same
    /// share of its packet (`tune().player_shot`); bots flown by the AI fire at `tune().weak_shot`. There is no charge
    /// meter (removed 2026-12-24, the user: one shared meter was spent by whichever gun fired first).
    fn fire_packet_mounts(&mut self, i: usize) {
        let fc = self.fire[i];
        let held = (fc.trigger || fc.alpha) && !self.mechs[i].dead;
        let edge = fc.trigger && !fc.trigger_prev; // a fresh press of the trigger (single fire)
        self.fire[i].trigger_prev = fc.trigger;
        self.fire[i].chain_cd = (fc.chain_cd - DT).max(0.0);
        let human = self.tactics.params[i].is_none() || (i == 0 && self.pilot_is_player);
        for c in self.mount_cd[i].iter_mut() {
            *c = (*c - DT).max(0.0);
        }
        if i == 0 {
            self.melee_cd = (self.melee_cd - DT).max(0.0);
            // every gun shot off: the trigger shoves instead (a bot with no packet mounts at all fires the classic way, never shoves)
            if held && !self.armed(0) {
                self.melee(0);
                return;
            }
        }
        // an Orbiting Array builds its dome by itself while there is anyone to fight, trigger or not
        if !self.mechs[i].dead && self.mounts[i].iter().any(|m| m.special == crate::weapons::SPECIAL_ORBIT) {
            let team = self.mechs[i].team;
            if self.mechs.iter().any(|e| !e.dead && e.team != team) {
                for k in 0..self.mounts[i].len() {
                    let mount = self.mounts[i][k];
                    if mount.special != crate::weapons::SPECIAL_ORBIT || self.mount_cd[i][k] > 0.0 {
                        continue;
                    }
                    if let (Some((g, c)), Some(body)) = (mount.muzzle.mount, self.bodies[i].as_ref()) {
                        if !body.is_attached(g, c) {
                            continue; // shot off
                        }
                    }
                    self.mount_cd[i][k] = mount.interval;
                    self.add_dome_orb(i, mount.damage, mount.elem);
                }
            }
        }
        if !held {
            return;
        }
        // the weapons that may fire: the active group's (every weapon, for an alpha strike) that are ready
        let bit = 1u8 << fc.active.min(GROUP_COUNT as u8 - 1);
        let n = self.mounts[i].len();
        let is_attached = |k: usize| match (self.mounts[i][k].muzzle.mount, self.bodies[i].as_ref()) {
            (Some((g, c)), Some(b)) => b.is_attached(g, c),
            _ => true,
        };
        let ready_all: Vec<usize> = (0..n)
            .filter(|&k| {
                self.mount_cd[i][k] <= 0.0
                    && self.mounts[i][k].special != crate::weapons::SPECIAL_ORBIT
                    && (fc.alpha || self.mounts[i][k].groups & bit != 0)
                    && is_attached(k)
            })
            .collect();
        let ready: Vec<usize> = if fc.alpha || fc.mode() == FireMode::All {
            ready_all
        } else {
            // chain and single fire pick the next ready weapon after the one that fired last
            if (fc.mode() == FireMode::Chain && fc.chain_cd > 0.0) || (fc.mode() == FireMode::Single && !edge) {
                return;
            }
            let pick = (0..n).map(|d| (fc.cursor as usize + d) % n.max(1)).find(|k| ready_all.contains(k));
            if let Some(k) = pick {
                self.fire[i].cursor = ((k + 1) % n.max(1)) as u8;
                self.fire[i].chain_cd = tune().chain_interval;
            }
            pick.into_iter().collect()
        };
        if ready.is_empty() {
            return;
        }
        let mut surge = 1.0;
        // a primed Capacitor dumps into the wave's first volley
        if i == 0 && self.gadgets.cap_ready {
            self.gadgets.cap_ready = false;
            surge = self.gadgets.spec.capacitor.unwrap_or(1.0);
        }
        let m = self.mechs[i];
        let (sy, cy) = m.aim_yaw.dsin_cos();
        let (sp, cp) = m.aim_pitch.dsin_cos();
        let aim = [sy * cp, sp, -cy * cp];
        let r = m.aim_range;
        let target = [m.eye[0] + aim[0] * r, m.eye[1] + aim[1] * r, m.eye[2] + aim[2] * r];
        let (st_y, ct_y) = m.torso_yaw.dsin_cos();
        for k in ready {
            let mount = self.mounts[i][k];
            if i == 0 && self.heat_part(k).is_some_and(|p| self.heat.vent[p] > 0) {
                continue; // venting: this part's guns are silent
            }
            self.mount_cd[i][k] = mount.interval.max(DT);
            if let (Some((g, c)), Some(body)) = (mount.muzzle.mount, self.bodies[i].as_ref()) {
                if !body.is_attached(g, c) {
                    continue; // the gun was shot off (or fell off with its arm)
                }
            }
            if i == 0 {
                self.add_heat(k, mount.damage * self.gadgets.spec.overclock_heat);
            }
            let local = mount.muzzle.pos.map(|v| v * m.s());
            let pos = [m.pos[0] + local[0] * ct_y - local[2] * st_y, m.pos[1] + local[1] - m.drop, m.pos[2] + local[0] * st_y + local[2] * ct_y];
            let mut d = [target[0] - pos[0], target[1] - pos[1], target[2] - pos[2]];
            if mount.angle != 0.0 && mount.special != crate::weapons::SPECIAL_LANCE {
                // turn the shot about the vertical axis: the way the packet entered the mount bends its aim (not a Lance: its beam goes
                // exactly where you aim, the user, 2026-11-29: "lance should be hitscan")
                let (sa, ca) = mount.angle.dsin_cos();
                d = [d[0] * ca - d[2] * sa, d[1], d[0] * sa + d[2] * ca];
            }
            let st = mount.kind.stats();
            let dmg = mount.damage * if human { tune().player_shot } else { tune().weak_shot } * surge;
            let rot_y = |v: [f32; 3], a: f32| {
                let (sa, ca) = a.dsin_cos();
                [v[0] * ca - v[2] * sa, v[1], v[0] * sa + v[2] * ca]
            };
            self.events.flashes.push(pos);
            self.events.fired.push(Fired { pos, owner: i as u8, elem: mount.elem, kind: mount.kind as u8 });
            if mount.loop_loss > 0.0 {
                self.cough(i, pos, mount.elem, mount.loop_loss);
            }
            match mount.special {
                crate::weapons::SPECIAL_LANCE => {
                    self.fire_lance(i, pos, d, dmg, mount.elem);
                    continue;
                }
                crate::weapons::SPECIAL_ORBIT => continue, // the dome builds by itself (below, before the trigger)
                _ => {}
            }
            if mount.pattern == FirePattern::Mortar {
                // a lobbed shell: it comes down on the ground where the aim ray meets it, after a flight time that grows with the range
                let mut t = target;
                if aim[1] < -0.02 && m.eye[1] > 0.0 {
                    let s = -m.eye[1] / aim[1];
                    t = [m.eye[0] + aim[0] * s, 0.0, m.eye[2] + aim[2] * s];
                } else {
                    t[1] = 0.0;
                }
                if mount.angle != 0.0 {
                    let off = rot_y([t[0] - pos[0], 0.0, t[2] - pos[2]], mount.angle);
                    t = [pos[0] + off[0], 0.0, pos[2] + off[2]];
                }
                let dist = ((t[0] - pos[0]).powi(2) + (t[2] - pos[2]).powi(2)).sqrt();
                let flight = (dist / MORTAR_SPEED).clamp(0.8, 3.0);
                self.flying.mortars.push(Mortar { target: t, left: flight, total: flight, owner: i as u8, dmg, elem: mount.elem });
                continue;
            }
            let (mut count, mut share) = mount.pattern.shots();
            // a Mythic Chopper beside the mount chops each shot into smaller ones, the same in all, in a tight spread
            let split = mount.split.max(1) as usize;
            if split > 1 {
                count *= split;
                share /= split as f32;
            }
            // lightning pulls toward a bot in front of it: close in, a plain bolt becomes a burst of bolts that all go for that bot (nothing misses)
            let lock = if mount.elem == crate::status::LIGHTNING && mount.pattern == FirePattern::Normal { self.lightning_lock(i, pos, d) } else { None };
            if let Some(dir) = lock {
                d = dir;
                (count, share) = (tune().lightning_bolts, tune().lightning_share);
            }
            // an enemy jammer fouls the player's aim: every shot gets a sideways error that grows as the jammer nears
            let jam = if i == 0 { self.jam_on_player() } else { 0.0 };
            let jitter = if jam > 0.0 { (self.rng.stream("jam").next_f32() - 0.5) * 2.0 * JAM_SCATTER * jam } else { 0.0 };
            for n in 0..count {
                let a = jitter
                    + if lock.is_some() {
                        (n as f32 - (count as f32 - 1.0) * 0.5) * 0.03
                    } else if split > 1 {
                        mount.pattern.offset(n / split) + ((n % split) as f32 - (split as f32 - 1.0) * 0.5) * 0.02
                    } else {
                        mount.pattern.offset(n)
                    };
                let dd = if a != 0.0 { rot_y(d, a) } else { d };
                let len = (dd[0] * dd[0] + dd[1] * dd[1] + dd[2] * dd[2]).sqrt().max(1e-3);
                let beam = mount.pattern == FirePattern::Beam;
                let mut speed = if beam { st.speed * 3.0 } else { st.speed };
                if self.flying.shots.len() >= MAX_SHOTS {
                    self.flying.shots.remove(0);
                }
                // a beam is a fast kinetic bolt that passes through
                let kind = if beam { WeaponKind::Kinetic as u8 } else { mount.kind as u8 };
                // the packet's elements set the launch: pierce is fast and passes through bots, ice is slow
                let fs = crate::flight::shares(&mount.mix);
                let (mut ttl, mut pierce) = (st.ttl, if beam { 2 } else { 0 });
                if fs.any() {
                    speed *= crate::flight::launch_speed(&fs);
                    ttl = crate::flight::launch_ttl(st.ttl, &fs);
                    pierce = pierce.max(crate::flight::pierce_passes(&fs));
                }
                let seek = mount.seek && mount.pattern != FirePattern::Radial;
                let stray = if seek && mount.miss > 0.0 { self.roll_stray(mount.miss) } else { 0.0 };
                self.flying.shots.push(Shot {
                    pos,
                    vel: [dd[0] / len * speed, dd[1] / len * speed, dd[2] / len * speed],
                    ttl,
                    owner: i as u8,
                    kind,
                    dmg: dmg * share,
                    elem: mount.elem,
                    mix: mount.mix,
                    pierce,
                    seek,
                    stray,
                    prey: if seek { self.pick_prey(i, m.eye, aim) } else { None },
                    area: mount.area,
                    straight: mount.straight || mount.pattern == FirePattern::Radial,
                    procs: mount.procs,
                });
            }
        }
    }

    /// A Lance Mount's beam (G's `LanceBeam`): one instant line from the barrel along the aim, through everything, that hurts every enemy bot it
    /// crosses (the cubes where it passes) and every enemy vehicle it touches.
    pub(super) fn fire_lance(&mut self, owner: usize, from: [f32; 3], dir: [f32; 3], dmg: f32, elem: u8) {
        let len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt().max(1e-3);
        let u = [dir[0] / len, dir[1] / len, dir[2] / len];
        let r = crate::weapons::LANCE_RANGE;
        let to = [from[0] + u[0] * r, from[1] + u[1] * r, from[2] + u[2] * r];
        let team = self.team_of(owner);
        for j in 0..self.mechs.len() {
            let m = self.mechs[j];
            if m.dead || (j == owner) || (!self.friendly_fire && m.team == team) || self.bodies[j].is_none() {
                continue;
            }
            if let Some((_, t)) = self.sweep_bot(j, from, to) {
                let at = [from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * t, from[2] + (to[2] - from[2]) * t];
                self.contact_damage(owner, j, at, dmg, elem);
            }
        }
        for vi in 0..self.vehicles.len() {
            let v = self.vehicles[vi];
            if !v.active() || v.team == team {
                continue;
            }
            // through any part of it (a ship's whole hull); through a weak spot, the hit is critical
            let crossed = v.hit_spheres().into_iter().chain(v.weak_points()).find_map(|(c, rad)| crate::vehicle::segment_sphere(from, to, c, rad + 1.0));
            if let Some(t) = crossed {
                let at = self.vehicle_weak_hit(vi, from, to).unwrap_or([
                    from[0] + (to[0] - from[0]) * t,
                    from[1] + (to[1] - from[1]) * t,
                    from[2] + (to[2] - from[2]) * t,
                ]);
                self.vehicle_struck(vi, dmg, at);
            }
        }
        self.events.lance_fx.push(crate::weapons::LanceFx { from, to, ttl: crate::weapons::LANCE_FX });
        // the beam's line lingers and keeps burning whatever stands in it (G's residue chain)
        let per_pulse = dmg * crate::weapons::RESIDUE_SHARE / (crate::weapons::RESIDUE_SECONDS / crate::weapons::RESIDUE_PULSE);
        self.flying.residue.push((from, to, crate::weapons::RESIDUE_SECONDS, per_pulse, owner as u8, elem));
    }

    /// Lance residue: every `RESIDUE_PULSE` seconds it hurts the enemy bots standing within reach of its line.
    fn step_residue(&mut self) {
        if self.flying.residue.is_empty() {
            return;
        }
        let pulse = self.tick.is_multiple_of(((crate::weapons::RESIDUE_PULSE * TICK_HZ as f32) as u32).max(1));
        let list = self.flying.residue.clone();
        for (from, to, _, dmg, owner, elem) in &list {
            if !pulse {
                break;
            }
            let team = self.team_of(*owner as usize);
            let (dx, dy, dz) = (to[0] - from[0], to[1] - from[1], to[2] - from[2]);
            let len2 = (dx * dx + dy * dy + dz * dz).max(1e-3);
            for j in 0..self.mechs.len() {
                let m = self.mechs[j];
                if m.dead || (j == *owner as usize) || (!self.friendly_fire && m.team == team) || self.bodies[j].is_none() {
                    continue;
                }
                let c = [m.pos[0], m.pos[1] + 8.0 * m.s() - m.drop, m.pos[2]];
                let t = (((c[0] - from[0]) * dx + (c[1] - from[1]) * dy + (c[2] - from[2]) * dz) / len2).clamp(0.0, 1.0);
                let near = [from[0] + dx * t, from[1] + dy * t, from[2] + dz * t];
                if ((near[0] - c[0]).powi(2) + (near[2] - c[2]).powi(2)).sqrt() <= m.radius() + crate::weapons::RESIDUE_REACH * m.s() {
                    let at = [c[0] + (near[0] - c[0]) * 0.5, c[1], c[2] + (near[2] - c[2]) * 0.5];
                    self.contact_damage(*owner as usize, j, at, *dmg, *elem);
                }
            }
        }
        for r in &mut self.flying.residue {
            r.2 -= DT;
        }
        self.flying.residue.retain(|r| r.2 > 0.0);
    }

    /// An Orbiting Array adds one orb to its bot's dome, in the first free spot (none past `DOME_MAX`).
    pub(super) fn add_dome_orb(&mut self, owner: usize, dmg: f32, elem: u8) {
        let taken: Vec<u16> = self.flying.orbs.iter().filter(|o| o.owner as usize == owner).map(|o| o.slot).collect();
        let Some(slot) = (0..crate::weapons::DOME_MAX as u16).find(|s| !taken.contains(s)) else { return };
        let p = self.mechs[owner].pos;
        self.flying.orbs.push(crate::weapons::Orb { owner: owner as u8, slot, age: 0.0, dmg, elem, pos: p });
    }

    /// The domes ride with their bots and are spent on what they meet; Lance beams fade.
    fn step_specials(&mut self) {
        use crate::weapons::{dome_spot, DOME_RADIUS, DOME_TURN, ORB_CATCH, ORB_REACH};
        for f in &mut self.events.lance_fx {
            f.ttl -= DT;
        }
        self.events.lance_fx.retain(|f| f.ttl > 0.0);
        let turn = self.tick as f32 * DT * DOME_TURN;
        let mut k = 0;
        while k < self.flying.orbs.len() {
            let mut o = self.flying.orbs[k];
            let Some(m) = self.mechs.get(o.owner as usize).copied() else {
                self.flying.orbs.swap_remove(k);
                continue;
            };
            if m.dead {
                self.flying.orbs.swap_remove(k);
                continue;
            }
            o.age += DT;
            let centre = [m.pos[0], m.pos[1] + 8.0 * m.s() - m.drop, m.pos[2]];
            o.pos = dome_spot(centre, DOME_RADIUS * m.s(), o.slot, turn);
            let team = m.team;
            let mut spent = false;
            // an enemy it touches (the bot ramming or passing close)
            for j in 0..self.mechs.len() {
                let e = self.mechs[j];
                if e.dead || j == o.owner as usize || (e.team == team && !self.friendly_fire) || self.bodies[j].is_none() {
                    continue;
                }
                if (e.pos[0] - o.pos[0]).dhypot(e.pos[2] - o.pos[2]) <= ORB_REACH * m.s() + e.radius()
                    && (e.pos[1] + 8.0 * e.s() - o.pos[1]).abs() < 12.0 * e.s()
                {
                    let c = [e.pos[0], e.pos[1] + 8.0 * e.s() - e.drop, e.pos[2]];
                    let at = [c[0] + (o.pos[0] - c[0]) * 0.3, c[1] + (o.pos[1] - c[1]) * 0.3, c[2] + (o.pos[2] - c[2]) * 0.3];
                    self.contact_damage(o.owner as usize, j, at, o.dmg, o.elem);
                    spent = true;
                    break;
                }
            }
            if !spent {
                for vi in 0..self.vehicles.len() {
                    let v = self.vehicles[vi];
                    if v.active()
                        && v.team != team
                        && ((v.pos[0] - o.pos[0]).powi(2) + (v.pos[1] - o.pos[1]).powi(2) + (v.pos[2] - o.pos[2]).powi(2)).sqrt()
                            <= ORB_REACH * m.s() + v.kind.stats().radius
                    {
                        self.vehicle_struck(vi, o.dmg, o.pos);
                        spent = true;
                        break;
                    }
                }
            }
            // an enemy projectile it meets: both are gone, and a shell bursts out here instead of on the bot
            if !spent {
                let catch = ORB_CATCH * m.s().max(0.5);
                if let Some(si) = self.flying.shots.iter().position(|sh| {
                    self.team_of(sh.owner as usize) != team
                        && ((sh.pos[0] - o.pos[0]).powi(2) + (sh.pos[1] - o.pos[1]).powi(2) + (sh.pos[2] - o.pos[2]).powi(2)).sqrt() <= catch
                }) {
                    let sh = self.flying.shots.swap_remove(si);
                    let kind = WeaponKind::from_index(sh.kind as usize);
                    if matches!(kind, WeaponKind::Explosive | WeaponKind::Nuclear) {
                        let dmg = if sh.dmg > 0.0 { sh.dmg } else { kind.stats().damage };
                        self.explode(sh.owner as usize, kind, o.pos, dmg, sh.elem);
                    } else {
                        self.events.impacts.push(o.pos);
                    }
                    spent = true;
                }
            }
            // a structure it brushes
            if !spent && self.table.solid.iter().any(|b| (0..3).all(|a| (o.pos[a] - b.center[a]).abs() <= b.half[a])) {
                if self.table.active && self.table.terrain.hit_at(o.pos, o.dmg) {
                    self.rebuild_terrain_boxes();
                }
                self.events.impacts.push(o.pos);
                spent = true;
            }
            if spent {
                self.flying.orbs.swap_remove(k);
                continue;
            }
            self.flying.orbs[k] = o;
            k += 1;
        }
    }

    /// Mortar shells fly to the ground: the one whose time is up goes off where it lands.
    fn step_mortars(&mut self) {
        if self.flying.mortars.is_empty() {
            return;
        }
        let mut landed = Vec::new();
        for m in self.flying.mortars.iter_mut() {
            m.left -= DT;
            if m.left <= 0.0 {
                landed.push(*m);
            }
        }
        self.flying.mortars.retain(|m| m.left > 0.0);
        for m in landed {
            self.explode(m.owner as usize, WeaponKind::Explosive, m.target, m.dmg, m.elem);
        }
    }

    /// First living cube of bot `j` along the world segment p0 -> p1: (cube index, entry parameter). The torso group rotates with the torso;
    /// the legs group with the legs, and each articulated leg segment is tested at its swung pose (the cubes are unposed, not the shot).
    pub(super) fn sweep_bot(&self, j: usize, p0: [f32; 3], p1: [f32; 3]) -> Option<(usize, f32)> {
        let body = self.bodies[j].as_ref()?;
        let m = self.mechs[j];
        let mut best: Option<(usize, f32)> = None;
        let mut offer = |hit: Option<(usize, f32)>| {
            if let Some(h) = hit {
                if best.is_none_or(|b| h.1 < b.1) {
                    best = Some(h);
                }
            }
        };
        let (t0, t1) = (Self::world_to_local(&m, m.torso_yaw, p0), Self::world_to_local(&m, m.torso_yaw, p1));
        match (m.toppled, body.arm_rig()) {
            // crawling: the arms are drawn swinging about their shoulders, so test them at their swung pose
            (true, Some(arms)) => {
                offer(body.sweep_torso_without_arms(t0, t1));
                for side in 0..2u8 {
                    let angle = crate::gait::crawl_arm_angle(m.gait_phase, m.gait_amp, side == 1);
                    let (y, z) = (arms.shoulder_y, arms.pivot_z[side as usize]);
                    offer(body.sweep_arm(side, crate::gait::unpose_arm(y, z, angle, t0), crate::gait::unpose_arm(y, z, angle, t1)));
                }
            }
            _ => offer(body.sweep(GROUP_TORSO, t0, t1)),
        }
        let (l0, l1) = (Self::world_to_local(&m, m.leg_yaw, p0), Self::world_to_local(&m, m.leg_yaw, p1));
        match body.rig() {
            None => offer(body.sweep(GROUP_LEGS, l0, l1)),
            Some(rig) => {
                offer(body.sweep_leg(0, SEG_FIXED, l0, l1));
                for side in 0..2u8 {
                    let angles = crate::gait::leg_angles(m.gait_phase, m.gait_amp, side == 1);
                    for seg in [crate::body::SEG_THIGH, crate::body::SEG_SHIN, crate::body::SEG_FOOT] {
                        offer(body.sweep_leg(side, seg, crate::gait::unpose(&rig, seg, angles, l0), crate::gait::unpose(&rig, seg, angles, l1)));
                    }
                }
            }
        }
        best
    }

    /// A projectile arrives (on a bot's cube, on the environment, or spent in the air). `dmg` is the damage the shot carries (0 = the classic
    /// weapon's own number) and `elem` its element (packet shots; the classic weapons count as kinetic, vortex and explosion).
    /// `size`: how wide it goes off (1.0 as usual).
    pub(super) fn shot_lands(&mut self, owner: usize, kind: WeaponKind, pos: [f32; 3], on: Option<(usize, usize)>, dmg: f32, elem: u8, size: f32) {
        let style = if dmg > 0.0 { elem } else { classic_style(kind) };
        if dmg > 0.0 && elem == crate::status::FIRE && !self.table.ground.slicks.is_empty() {
            self.table.ground.ignite_near([pos[0], pos[2]]);
        }
        if on.is_none() && self.table.active && kind == WeaponKind::Kinetic {
            let d = if dmg > 0.0 { dmg } else { self.weapons.get(owner).map_or(SHOT_DAMAGE, |w| w.damage) };
            if self.table.terrain.hit_at(pos, d) {
                self.rebuild_terrain_boxes();
            }
        }
        match kind {
            WeaponKind::Kinetic => match on {
                Some((j, ci)) => {
                    let base = if dmg > 0.0 { dmg } else { self.weapons.get(owner).map_or(SHOT_DAMAGE, |w| w.damage) };
                    let damage = base * self.rule_mult(owner);
                    self.bank_nuke(owner, damage, pos);
                    if self.statuses.enabled && dmg > 0.0 {
                        self.give_status(j, elem, damage, Some(owner));
                    }
                    self.note_damage(owner, j, style, damage);
                    let through = self.soak(j, damage);
                    let dm = self.bodies[j].as_mut().map(|b| b.damage(ci, through)).unwrap_or_default();
                    let over = through - dm.dealt;
                    self.after_damage(j, pos, dm, true);
                    if owner == 0 && over > 0.5 {
                        self.spill_damage(j, ci, over, pos);
                    }
                    if dmg > 0.0 && elem == crate::status::LIGHTNING {
                        self.lightning_arcs(owner, j, ci, damage, style, pos);
                        self.lightning_chain(owner, j, damage, style, pos);
                    }
                }
                None => self.events.impacts.push(pos),
            },
            WeaponKind::Vortex => {
                self.flying.fields.push(Field {
                    pos,
                    radius: kind.stats().radius * size,
                    ttl: tune().vortex_life,
                    life: tune().vortex_life,
                    owner: owner as u8,
                    dmg,
                });
                self.events.impacts.push(pos);
            }
            WeaponKind::Explosive | WeaponKind::Nuclear => self.explode_sized(owner, kind, pos, dmg, style, size),
        }
    }
}
