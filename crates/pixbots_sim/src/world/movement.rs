//! Moving bots: walking, jumping, climbing, falling, bumping into things and getting unstuck.

use super::*;

/// A bot standing still or only settling crushes nothing (metres a second, scaled with the bot).
const CRUSH_MIN_SPEED: f32 = 1.0;

/// The safety net for a pinned player.
#[derive(Default)]
pub(super) struct Unstick {
    /// The safety net for a pinned player (the game turns it on): ticks the player has held a move or jump input without going anywhere, where the last
    /// real movement was, and the rescue the app has not yet been told about.
    pub(super) enabled: bool,
    pub(super) ticks: u32,
    pub(super) from: [f32; 2],
    pub(super) rescue: Option<Rescue>,
}

impl World {
    /// Push a bot out of any pillar it is inside (the pillar's footprint grown by the bot's radius), along the shallower axis so it slides
    /// along a face; the velocity into the face is lost. A bot above a pillar's top (a jump) is not blocked.
    fn collide_pillars(pillars: &[Pillar], m: &mut MechState) -> bool {
        let mut touched = false;
        for p in pillars {
            if m.pos[1] >= p.center[1] + p.half[1] {
                continue;
            }
            let (hx, hz) = (p.half[0] + m.radius(), p.half[2] + m.radius());
            let (dx, dz) = (m.pos[0] - p.center[0], m.pos[2] - p.center[2]);
            if dx.abs() >= hx || dz.abs() >= hz {
                continue;
            }
            touched = true;
            let (px, pz) = (hx - dx.abs(), hz - dz.abs());
            if px < pz {
                m.pos[0] += px * dx.signum();
                m.vel[0] = 0.0;
            } else {
                m.pos[2] += pz * dz.signum();
                m.vel[1] = 0.0;
            }
        }
        touched
    }

    /// Turn the pinned-player safety net on (the game does; the benches and tests leave it off, so it cannot touch a hash).
    pub fn set_unstick_enabled(&mut self, on: bool) {
        self.unstick.enabled = on;
        self.unstick.ticks = 0;
    }

    /// The rescue the safety net made since the last call, if any.
    pub fn take_rescue(&mut self) -> Option<Rescue> {
        self.unstick.rescue.take()
    }

    /// Watch the player: holding a move or jump input for `STUCK_SECONDS` without getting `STUCK_DISTANCE` away from where it was means something has it
    /// pinned (whatever it is), so it is lifted to the nearest open spot toward the middle of the table. Not while dead, thrown or paralysed.
    pub(super) fn watch_stuck(&mut self, intent: bool) {
        let m = self.mechs[0];
        let paralysed = self.statuses.of.first().is_some_and(|s| s.paralysed > 0.0);
        let thrown = self.cat.thrown.first().is_some_and(|t| t.is_some());
        if !intent || m.dead || paralysed || thrown {
            self.unstick.ticks = 0;
            self.unstick.from = [m.pos[0], m.pos[2]];
            return;
        }
        if (m.pos[0] - self.unstick.from[0]).dhypot(m.pos[2] - self.unstick.from[1]) > STUCK_DISTANCE {
            self.unstick.ticks = 0;
            self.unstick.from = [m.pos[0], m.pos[2]];
            return;
        }
        self.unstick.ticks += 1;
        if (self.unstick.ticks as f32) < STUCK_SECONDS * TICK_HZ as f32 {
            return;
        }
        // lift it out: the first ring (from 20 m out) with an open spot, the open spot closest to the middle of the table
        let free = |x: f32, z: f32, me: &MechState, mechs: &[MechState], solid: &[Pillar], layout: &MapLayout| {
            if !layout.contains(x, z) {
                return false;
            }
            let t = MechState { pos: [x, 0.0, z], ..*me };
            !Self::inside_pillar(solid, &t)
                && mechs.iter().enumerate().all(|(j, o)| j == 0 || o.dead || (o.pos[0] - x).dhypot(o.pos[2] - z) > o.radius() + me.radius() + 2.0)
        };
        let mut target = None;
        'rings: for ring in 0..40 {
            let r = 20.0 + ring as f32 * 6.0;
            let mut best: Option<(f32, [f32; 2])> = None;
            for k in 0..24 {
                let a = k as f32 * std::f32::consts::TAU / 24.0;
                let (x, z) = (m.pos[0] + a.dcos() * r, m.pos[2] + a.dsin() * r);
                if free(x, z, &m, &self.mechs, &self.table.solid, &self.table.layout) {
                    let d = x * x + z * z;
                    if best.is_none_or(|(b, _)| d < b) {
                        best = Some((d, [x, z]));
                    }
                }
            }
            if let Some((_, p)) = best {
                target = Some(p);
                break 'rings;
            }
        }
        self.unstick.ticks = 0;
        let Some(to) = target else { return };
        let near = |p: [f32; 3]| self.mechs.iter().enumerate().filter(|(j, o)| *j != 0 && !o.dead && (o.pos[0] - p[0]).dhypot(o.pos[2] - p[2]) < 20.0).count();
        let probe = MechState { pos: m.pos, ..m };
        self.unstick.rescue = Some(Rescue {
            from: m.pos,
            to: [to[0], 0.0, to[1]],
            toppled: m.toppled,
            regions: m.regions,
            frozen: self.statuses.of.first().is_some_and(|s| s.frozen > 0.0),
            enemies_within_20: near(m.pos),
            pillar_within_12: self
                .table
                .solid
                .iter()
                .any(|p| (probe.pos[0] - p.center[0]).abs() < p.half[0] + 12.0 && (probe.pos[2] - p.center[2]).abs() < p.half[2] + 12.0),
        });
        self.events.impacts.push([m.pos[0], 6.0, m.pos[2]]);
        let me = &mut self.mechs[0];
        me.pos = [to[0], 0.0, to[1]];
        me.vel = [0.0, 0.0];
        me.vel_y = 0.0;
        self.unstick.from = to;
    }

    /// A bot of the AI's whose target stands on a roof above it goes up after it (the Mythic arena: walking is planned on the flat, so
    /// without this a bot would hug the building's wall). Near the building it turns to the target and drives at it, and it fires its
    /// jumpjets, from a good tank of fuel, until it clears the roof; then it lets go and lands. Out of fuel on the way, it drops, refuels
    /// and tries again. Nothing changes on a table without walkable tops.
    pub(super) fn climb(&self, i: usize, cmd: &mut PlayerCommand) {
        if self.table.floors.is_empty() {
            return;
        }
        let m = self.mechs[i];
        if m.dead || m.toppled {
            return;
        }
        let Some(ti) = crate::ai::nearest_enemy(&self.mechs, i) else { return };
        let t = self.mechs[ti];
        let s = m.s();
        // above what we stand on (in mid-air, what is under us: a hop toward a roof stays a climb until we are over it)
        let ground = Self::floor_under(&self.table.floors, m.pos[0], m.pos[2], m.pos[1] + 0.01, 0.0);
        if t.pos[1] <= ground + STEP_UP * s {
            return; // not above us (or only a step up, which is walked)
        }
        let under = |f: &&Pillar, p: [f32; 3]| (p[0] - f.center[0]).abs() <= f.half[0] + 0.5 && (p[2] - f.center[2]).abs() <= f.half[2] + 0.5;
        let top_of = |f: &Pillar| f.center[1] + f.half[1];
        let gap_to = |f: &Pillar| ((m.pos[0] - f.center[0]).abs() - f.half[0]).max(0.0).dhypot(((m.pos[2] - f.center[2]).abs() - f.half[2]).max(0.0));
        let steer = |cmd: &mut PlayerCommand, to: [f32; 2], hurry: i8| {
            let off = crate::vehicle::wrap((to[0] - m.pos[0]).datan2(-(to[1] - m.pos[2])) - m.leg_yaw);
            cmd.leg_turn = ((off * 3.0).clamp(-1.0, 1.0) * 127.0) as i8;
            cmd.throttle = if off.abs() < 0.6 { hurry } else { 30 };
            cmd.strafe = 0;
        };
        let has_jets = self.jumpjets.get(i).is_some_and(|j| j.is_some());
        if has_jets {
            // jets: near the building, drive at the target and burn until clear of the roof it stands on
            let Some(roof) = self.table.floors.iter().filter(|f| under(f, t.pos) && top_of(f) <= t.pos[1] + 0.5).max_by(|a, b| top_of(a).total_cmp(&top_of(b)))
            else {
                return;
            };
            if gap_to(roof) > CLIMB_REACH * s {
                return; // still on the way: the ordinary approach brings it closer
            }
            steer(cmd, [t.pos[0], t.pos[2]], 127);
            // burn until clear of the roof's top, and keep a little height until actually over it (or the bot falls short at the edge)
            let over = (m.pos[0] - roof.center[0]).abs() <= roof.half[0] && (m.pos[2] - roof.center[2]).abs() <= roof.half[2];
            let want = m.pos[1] < top_of(roof) + 2.0 * s || (!over && m.pos[1] < top_of(roof) + 10.0 * s);
            if (m.jetting || m.fuel >= CLIMB_FUEL) && want && m.fuel > 0.02 {
                cmd.buttons |= BTN_JUMPJET;
            }
            return;
        }
        // no jets: the stairs. The building is the lowest walkable top under the target above step height (a tier on it has no
        // stairs: from the building's roof the bot shoots up at it)
        let Some(block) = self
            .table
            .floors
            .iter()
            .filter(|f| under(f, t.pos) && top_of(f) > STEP_UP * s + 0.01 && top_of(f) <= t.pos[1] + 0.5)
            .min_by(|a, b| top_of(a).total_cmp(&top_of(b)))
        else {
            return;
        };
        if m.pos[1] >= top_of(block) - 0.1 || gap_to(block) > STAIRS_REACH * s {
            return; // up already, or still far off
        }
        if m.pos[1] > 0.5 {
            steer(cmd, [block.center[0], block.center[2]], 127); // on the stairs: on up
            return;
        }
        // the foot of this building's nearest flight: the step at step height closest to us among those near the building
        let near_block = |f: &Pillar| {
            ((f.center[0] - block.center[0]).abs() - f.half[0] - block.half[0])
                .max(0.0)
                .dhypot(((f.center[2] - block.center[2]).abs() - f.half[2] - block.half[2]).max(0.0))
                < STAIR_RUN
        };
        let Some(foot) = self.table.floors.iter().filter(|f| top_of(f) <= STEP_UP * s + 0.01 && near_block(f)).min_by(|a, b| gap_to(a).total_cmp(&gap_to(b)))
        else {
            return;
        };
        steer(cmd, [foot.center[0], foot.center[2]], 127);
    }

    /// An AI bot standing up on something (a roof, a stair) does not walk, back or strafe off a drop of more than a step, unless its target
    /// is down there: holding its range from up high, it stands its ground at the edge. Nothing changes on a table without walkable tops.
    pub(super) fn ledge_guard(&self, i: usize, cmd: &mut PlayerCommand) {
        if self.table.floors.is_empty() {
            return;
        }
        let m = self.mechs[i];
        if m.pos[1] < 0.5 || m.dead {
            return;
        }
        if let Some(ti) = crate::ai::nearest_enemy(&self.mechs, i) {
            if self.mechs[ti].pos[1] < m.pos[1] - STEP_UP * m.s() {
                return; // the target is below: going down is the point
            }
        }
        let (sy, cy) = m.leg_yaw.dsin_cos();
        let (fwd, right) = ([sy, -cy], [cy, sy]);
        let look = 8.0 * m.s();
        let drops = |dir: [f32; 2]| {
            let (x, z) = (m.pos[0] + dir[0] * look, m.pos[2] + dir[1] * look);
            Self::floor_under(&self.table.floors, x, z, m.pos[1] + STEP_UP * m.s(), 0.0) < m.pos[1] - STEP_UP * m.s()
        };
        if cmd.throttle != 0 && drops([fwd[0] * cmd.throttle.signum() as f32, fwd[1] * cmd.throttle.signum() as f32]) {
            cmd.throttle = 0;
        }
        if cmd.strafe != 0 && drops([right[0] * cmd.strafe.signum() as f32, right[1] * cmd.strafe.signum() as f32]) {
            cmd.strafe = 0;
        }
    }

    /// The highest walkable top under (x, z), its footprint grown by `grow`, that is no higher than `reach` (0, the table, if none).
    fn floor_under(floors: &[Pillar], x: f32, z: f32, reach: f32, grow: f32) -> f32 {
        let mut best = 0.0f32;
        for f in floors {
            let top = f.center[1] + f.half[1];
            if top <= reach && top > best && (x - f.center[0]).abs() <= f.half[0] + grow && (z - f.center[2]).abs() <= f.half[2] + grow {
                best = top;
            }
        }
        best
    }

    /// Is the bot inside a pillar's footprint (grown by its radius) and below its top?
    pub(super) fn inside_pillar(pillars: &[Pillar], m: &MechState) -> bool {
        pillars.iter().any(|p| {
            m.pos[1] < p.center[1] + p.half[1]
                && (m.pos[0] - p.center[0]).abs() < p.half[0] + m.radius() - 0.01
                && (m.pos[2] - p.center[2]).abs() < p.half[2] + m.radius() - 0.01
        })
    }

    /// Put a bot where it can stand: pushed out of pillars, kept on the table, and, if the table edge and a pillar leave it no room (a gap narrower than the
    /// bot, a corner pocket: Major Tom's throw can land a bot in one), moved to the nearest free spot so it is never pinned. The search is a fixed spiral,
    /// so it is deterministic.
    pub(super) fn settle(pillars: &[Pillar], layout: &MapLayout, m: &mut MechState) {
        if !Self::collide_pillars(pillars, m) {
            return; // touched nothing: nothing to put right (the bulk of every tick)
        }
        let c = layout.clamp(m.pos[0], m.pos[2]);
        m.pos[0] = c[0];
        m.pos[2] = c[1];
        if !Self::inside_pillar(pillars, m) {
            return;
        }
        let (x0, z0) = (m.pos[0], m.pos[2]);
        for ring in 1..=60 {
            let r = ring as f32 * 2.0;
            for k in 0..16 {
                let a = k as f32 * std::f32::consts::TAU / 16.0;
                let (x, z) = (x0 + a.dcos() * r, z0 + a.dsin() * r);
                if !layout.contains(x, z) {
                    continue;
                }
                let mut t = *m;
                t.pos[0] = x;
                t.pos[2] = z;
                if !Self::inside_pillar(pillars, &t) {
                    m.pos[0] = x;
                    m.pos[2] = z;
                    m.vel = [0.0, 0.0];
                    return;
                }
            }
        }
    }

    /// The player coming down on an enemy, bot or vehicle, with a Ram Plate: it takes a share of its hit points, more the harder the fall.
    fn stomp(&mut self) {
        let (Some(share), me) = (self.gadgets.spec.stomp, self.mechs[0]) else { return };
        let fall = -me.vel_y;
        if me.dead || me.pos[1] <= 0.0 || fall < STOMP_MIN_FALL || self.gadgets.ram_cd > 0.0 {
            return;
        }
        let force = share * (0.4 + 0.6 * ((fall - STOMP_MIN_FALL) / (STOMP_FULL_FALL - STOMP_MIN_FALL)).clamp(0.0, 1.0)) * self.rule_mult(0);
        let apart = |p: [f32; 3]| (p[0] - me.pos[0]).dhypot(p[2] - me.pos[2]);
        let under = (1..self.mechs.len())
            .filter(|&j| !self.mechs[j].dead && self.mechs[j].team != me.team && self.bodies[j].is_some())
            .filter(|&j| {
                let e = &self.mechs[j];
                let up = me.pos[1] - e.pos[1];
                up > 2.0 * e.s() && up <= 14.0 * e.s().max(me.s()) && apart(e.pos) < me.radius() + e.radius()
            })
            .min_by(|a, b| apart(self.mechs[*a].pos).total_cmp(&apart(self.mechs[*b].pos)));
        let at = [me.pos[0], me.pos[1], me.pos[2]];
        if let Some(j) = under {
            let max = self.bodies[j].as_ref().map_or(0.0, |b| b.max_hp());
            let big = self.waves.match_mode || self.bosses.active.iter().any(|b| b.0 == j);
            let dmg = max * if big { force.min(STOMP_BIG_SHARE) } else { force };
            self.note_damage(0, j, 7, dmg);
            self.strike(j, dmg);
        } else {
            let reach = |v: &crate::vehicle::Vehicle| v.kind.stats().radius;
            let Some(i) = self.vehicles.iter().position(|v| {
                let up = me.pos[1] - v.pos[1];
                v.active() && v.team != me.team && up >= 0.0 && up <= reach(v) + 3.0 && apart(v.pos) < reach(v) + me.radius()
            }) else {
                return;
            };
            let v = &self.vehicles[i];
            let dmg = v.max_hp * if v.kind.naval() { force.min(STOMP_BIG_SHARE) } else { force };
            self.vehicle_struck(i, dmg, at);
        }
        self.gadgets.ram_cd = RAM_COOLDOWN;
        self.flying.blasts.push(Blast { pos: at, radius: 9.0 * me.s(), kind: WeaponKind::Kinetic });
        self.events.impacts.push(at);
        if self.jumpjets[0].is_some() {
            self.mechs[0].vel_y = STOMP_HOP; // off it again, not stood in the wreck
        }
    }

    /// Living bots do not overlap: any two closer than two radii are pushed apart equally (then kept on the map).
    pub(super) fn separate_bots(&mut self) {
        self.stomp();
        let n = self.mechs.len();
        let mut rams: Vec<(usize, [f32; 3], f32)> = Vec::new();
        for i in 0..n {
            for j in (i + 1)..n {
                if self.mechs[i].dead
                    || self.mechs[j].dead
                    || (self.mechs[i].pos[1] - self.mechs[j].pos[1]).abs() > 14.0 * self.mechs[i].s().max(self.mechs[j].s())
                {
                    continue;
                }
                let (dx, dz) = (self.mechs[j].pos[0] - self.mechs[i].pos[0], self.mechs[j].pos[2] - self.mechs[i].pos[2]);
                let d = dx.dhypot(dz);
                let min = self.mechs[i].radius() + self.mechs[j].radius();
                if d >= min {
                    continue;
                }
                let (nx, nz) = if d > 1e-4 { (dx / d, dz / d) } else { (1.0, 0.0) };
                // a Ram Plate: the player running into an enemy hurts it where they meet, harder the faster it was going
                if let (Some(_), 0) = (self.gadgets.spec.ram, i) {
                    let (me, e) = (self.mechs[0], self.mechs[j]);
                    let speed = me.vel[0] * nx + me.vel[1] * nz; // toward the enemy
                    if e.team != me.team && self.gadgets.ram_cd <= 0.0 && speed > RAM_MIN_SPEED * me.s() {
                        let at = [me.pos[0] + nx * me.radius(), me.pos[1] + 6.0 * me.s() - me.drop, me.pos[2] + nz * me.radius()];
                        rams.push((j, at, speed / (MAX_SPEED * me.s()).max(1.0)));
                    }
                }
                let push = (min - d) * 0.5;
                for (k, sign) in [(i, -1.0f32), (j, 1.0)] {
                    let p = self.table.layout.clamp(self.mechs[k].pos[0] + nx * push * sign, self.mechs[k].pos[2] + nz * push * sign);
                    self.mechs[k].pos[0] = p[0];
                    self.mechs[k].pos[2] = p[1];
                }
            }
        }
        if let (Some(dmg), Some((j, at, k))) = (self.gadgets.spec.ram, rams.into_iter().next()) {
            self.gadgets.ram_cd = RAM_COOLDOWN;
            self.flying.blasts.push(Blast { pos: at, radius: 3.0, kind: WeaponKind::Kinetic });
            self.contact_damage(0, j, at, dmg * k.clamp(0.3, 1.5) * self.rule_mult(0), 7);
            match self.gadgets.spec.ram_school {
                // EMBER: the ram sets it burning
                Some(1) => {
                    if self.statuses.enabled {
                        self.give_status(j, crate::status::FIRE, dmg, Some(0));
                    }
                }
                // BALANCED: a big knock back
                Some(2) => {
                    let (me, e) = (self.mechs[0], self.mechs[j]);
                    let (dx, dz) = (e.pos[0] - me.pos[0], e.pos[2] - me.pos[2]);
                    let l = dx.dhypot(dz).max(1e-3);
                    let p = self.table.layout.clamp(e.pos[0] + dx / l * MELEE_KNOCK * 1.5 * me.s(), e.pos[2] + dz / l * MELEE_KNOCK * 1.5 * me.s());
                    self.mechs[j].pos[0] = p[0];
                    self.mechs[j].pos[2] = p[1];
                }
                _ => {}
            }
        }
    }

    /// A bot with no gun left still fights: fire shoves the enemy in front of it (2026-11-27, the user: "I may need a melee option"), on a short
    /// cooldown, hitting the cubes it strikes and knocking the target back.
    pub(super) fn melee(&mut self, i: usize) {
        if self.melee_cd > 0.0 {
            return;
        }
        let me = self.mechs[i];
        let (s, c) = me.torso_yaw.dsin_cos();
        let fwd = [s, -c];
        let best = (0..self.mechs.len())
            .filter(|&j| j != i && !self.mechs[j].dead && self.mechs[j].team != me.team && self.bodies[j].is_some())
            .filter_map(|j| {
                let e = self.mechs[j];
                let (dx, dz) = (e.pos[0] - me.pos[0], e.pos[2] - me.pos[2]);
                let d = dx.dhypot(dz);
                let reach = me.radius() + e.radius() + MELEE_REACH * me.s();
                (d <= reach && (dx * fwd[0] + dz * fwd[1]) / d.max(1e-3) > 0.4).then_some((j, d))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        self.melee_cd = MELEE_COOLDOWN;
        let Some((j, d)) = best else { return };
        let e = self.mechs[j];
        let (ux, uz) = ((e.pos[0] - me.pos[0]) / d.max(1e-3), (e.pos[2] - me.pos[2]) / d.max(1e-3));
        let at = [e.pos[0] - ux * e.radius() * 0.6, e.pos[1] + 8.0 * e.s() - e.drop, e.pos[2] - uz * e.radius() * 0.6];
        self.flying.blasts.push(Blast { pos: at, radius: 2.5, kind: WeaponKind::Kinetic });
        self.contact_damage(i, j, at, MELEE_DAMAGE * self.rule_mult(i), 7);
        let p = self.table.layout.clamp(e.pos[0] + ux * MELEE_KNOCK * me.s(), e.pos[2] + uz * MELEE_KNOCK * me.s());
        self.mechs[j].pos[0] = p[0];
        self.mechs[j].pos[2] = p[1];
    }

    /// Destructible pieces do not stop a bot: the one it walks into is crushed to rubble, whole (the owner, 2026-12-31: what stands above the ground
    /// "should stop me or be crushed"). Everything else that stands stops it. Swarm bots are too small to crush anything.
    fn crush_ahead(&mut self, i: usize) {
        let m = self.mechs[i];
        if !self.table.active || m.dead || m.kind == SWARM_KIND || m.vel[0].dhypot(m.vel[1]) < CRUSH_MIN_SPEED * m.s() || (i == 0 && self.tiles.phase) {
            return;
        }
        let next = [m.pos[0] + m.vel[0] * DT, m.pos[1], m.pos[2] + m.vel[1] * DT];
        if let Some(at) = self.table.terrain.crush_at(next, m.radius()) {
            self.events.impacts.push([at[0], (at[1] * 0.5).min(6.0), at[2]]);
            self.events.impacts.push([next[0], 3.0 * m.s(), next[2]]);
            self.rebuild_terrain_boxes();
        }
    }

    pub(super) fn step_mech(&mut self, i: usize, c: PlayerCommand) {
        self.crush_ahead(i);
        // A destroyed bot ignores all input: it coasts to a stop and stays as a wreck.
        let c = if self.mechs[i].dead { PlayerCommand { player: c.player, seq: c.seq, ..Default::default() } } else { c };
        let mut mob = self.mobility[i];
        if self.mechs[i].toppled {
            mob.speed *= TOPPLED_SPEED;
            mob.accel *= TOPPLED_ACCEL;
            mob.turn *= TOPPLED_TURN;
        }
        if i == 0 {
            let k = self.zone_state.speed_mult();
            mob.speed *= k * self.tiles.agility.2;
            mob.accel *= k * self.tiles.agility.0;
            mob.turn *= self.tiles.agility.1;
        }
        if let Some(s) = self.statuses.of.get(i) {
            let k = s.speed_mult();
            mob.speed *= k;
            mob.accel *= k;
        }
        self.fire_held[i] = c.buttons & BTN_FIRE_1 != 0;
        // fire control: the trigger and the alpha strike are held, the group and mode keys act on the press
        let pressed = c.buttons & !self.fire[i].buttons_prev;
        self.fire[i].buttons_prev = c.buttons;
        self.fire[i].trigger = c.buttons & BTN_FIRE_1 != 0;
        if self.fire[i].trigger && !self.mechs[i].dead {
            self.tactics.last_fire[i] = self.tick.max(1);
        }
        self.fire[i].alpha = c.buttons & BTN_FIRE_2 != 0;
        if pressed & BTN_FIRE_MODE != 0 {
            let a = self.fire[i].active as usize % GROUP_COUNT;
            self.fire[i].modes[a] = self.fire[i].modes[a].next(); // the mode belongs to the active group
        }
        let step = (pressed & BTN_GROUP_NEXT != 0) as i32 - (pressed & BTN_GROUP_PREV != 0) as i32;
        if step != 0 {
            // the next group in that direction that has any weapon in it
            let used = self.mounts[i].iter().fold(0u8, |a, m| a | m.groups);
            for k in 1..=GROUP_COUNT as i32 {
                let g = (self.fire[i].active as i32 + step * k).rem_euclid(GROUP_COUNT as i32) as u8;
                if used & (1 << g) != 0 {
                    self.fire[i].active = g;
                    self.fire[i].cursor = 0;
                    break;
                }
            }
        }
        // with built weapons the number keys pick a fire group; the classic four guns are picked one by one
        let built = !self.mounts[i].is_empty();
        if built && c.weapon >= 1 && c.weapon as usize <= GROUP_COUNT {
            let g = c.weapon - 1;
            if self.fire[i].active != g && self.mounts[i].iter().any(|m| m.groups & (1 << g) != 0) {
                self.fire[i].active = g;
                self.fire[i].cursor = 0;
            }
        }
        let m = &mut self.mechs[i];
        if !built && c.weapon >= 1 && (c.weapon as usize) <= WEAPON_COUNT {
            m.weapon = c.weapon - 1;
        }
        // Legs steer and throttle; the torso aims independently (decoupled torso).
        m.leg_yaw += (c.leg_turn as f32 / 127.0) * LEG_TURN_RATE * mob.turn * DT;
        // Torso: mouse input moves the aim point; the torso chases it with acceleration and a rate cap.
        if c.buttons & BTN_TORSO_LOCK != 0 {
            m.aim_yaw = m.leg_yaw; // locked: the torso follows the legs (with its usual weight)
        } else if c.buttons & BTN_CURSOR != 0 {
            // Cursor aim: the client sends where the cursor points as a yaw offset from the torso heading; the torso chases it, so the
            // further the cursor is from the centre, the harder (and longer) the torso turns. Centre the cursor to stop.
            m.aim_yaw = m.torso_yaw + c.torso_turn as f32 * 0.001;
        } else {
            m.aim_yaw += c.torso_turn as f32 * 0.001;
        }
        let err = (m.aim_yaw - m.torso_yaw).clamp(-MAX_AIM_LEAD, MAX_AIM_LEAD);
        m.aim_yaw = m.torso_yaw + err;
        let (max_rate, acc) = (TORSO_MAX_RATE * mob.turn, TORSO_ACCEL * mob.turn);
        let want = err.signum() * max_rate.min((2.0 * 0.6 * acc * err.abs()).sqrt()); // plan braking at 60% of the available deceleration: no overshoot
        let dv = (want - m.torso_vel).clamp(-acc * DT, acc * DT);
        m.torso_vel += dv;
        m.torso_yaw += m.torso_vel * DT;
        if err.abs() < 1e-3 && m.torso_vel.abs() < 0.05 {
            m.torso_yaw = m.aim_yaw;
            m.torso_vel = 0.0;
        }
        // Vertical aim: the mouse moves the pitch aim point (clamped); the torso tilts after it with the same weight.
        m.aim_pitch = if c.buttons & BTN_CURSOR != 0 {
            // cursor aim: the client sends the absolute pitch of the world direction under the cursor
            (c.torso_pitch as f32 * 0.001).clamp(PITCH_MIN, PITCH_MAX)
        } else {
            (m.aim_pitch + c.torso_pitch as f32 * 0.001).clamp(PITCH_MIN, PITCH_MAX)
        };
        chase(&mut m.torso_pitch, &mut m.pitch_vel, m.aim_pitch, TORSO_MAX_RATE * PITCH_RATE_SCALE * mob.turn, TORSO_ACCEL * mob.turn);
        let (s, co) = m.leg_yaw.dsin_cos();
        // OpenGL convention: +X right, +Y up, -Z forward. Positive yaw turns clockwise seen from above.
        let fwd = [s, -co];
        let right = [co, s];
        let stick = c.throttle as f32 / 127.0;
        let t = if c.buttons & BTN_CRUISE != 0 {
            // Engine power: W/S move the lever; the bot holds that speed. Brake = all stop.
            m.lever = (m.lever + stick * LEVER_RATE * DT).clamp(-REVERSE_MAX, 1.0);
            if c.buttons & BTN_BRAKE != 0 {
                m.lever = 0.0;
            }
            m.lever
        } else {
            m.lever = 0.0;
            stick.max(-REVERSE_MAX) // reversing is slow in either throttle mode
        };
        let st = c.strafe as f32 / 127.0 * STRAFE_MAX;
        let top = MAX_SPEED
            * mob.speed
            * self.director.rule.speed_mult()
            * if self.table.active { self.table.terrain.speed_mult_at(m.pos[0], m.pos[2]) } else { 1.0 };
        let mut want = [(fwd[0] * t + right[0] * st) * top, (fwd[1] * t + right[1] * st) * top];
        let mag = want[0].dhypot(want[1]);
        if mag > top {
            want = [want[0] / mag * top, want[1] / mag * top]; // diagonals never beat straight ahead
        }
        for k in 0..2 {
            let d = want[k] - m.vel[k];
            let max = ACCEL * mob.accel * DT * if m.pos[1] > 0.05 { AIR_CONTROL } else { 1.0 };
            m.vel[k] += d.clamp(-max, max);
        }
        // What the bot stands on: the table (0), or the highest walkable top under its centre that is not above its feet (the arena's
        // buildings and steps). With no walkable pieces it is 0 and everything below runs exactly as it always has.
        let floor = Self::floor_under(&self.table.floors, m.pos[0], m.pos[2], m.pos[1] + 0.01, 0.0);
        // Jumpjets (base configuration): hold the jump button to thrust while fuel lasts; fuel refills on the ground.
        m.jetting = false;
        let power = if i == 0 { 1.0 - self.tiles.phase_drain } else { 1.0 };
        if let Some(mut spec) = self.jumpjets[i] {
            // a drained bot's jets push and refill weaker
            spec.thrust = GRAVITY + (spec.thrust - GRAVITY) * power;
            spec.regen_ground *= power;
            spec.regen_air *= power;
            let grounded = m.pos[1] <= floor + 0.001 && m.vel_y <= 0.0;
            let want = c.buttons & BTN_JUMPJET != 0 && !m.toppled && !m.dead;
            if want && m.fuel > 0.0 && (!grounded || m.fuel >= LAUNCH_FUEL) {
                m.jetting = true;
                m.fuel = (m.fuel - spec.burn * DT).max(0.0);
                m.vel_y = (m.vel_y + (spec.thrust - GRAVITY) * DT).min(spec.max_rise);
            } else {
                m.vel_y -= GRAVITY * DT;
            }
            m.pos[1] += m.vel_y * DT;
            if m.pos[1] <= floor {
                m.pos[1] = floor;
                m.vel_y = m.vel_y.max(0.0);
                if !m.jetting {
                    m.fuel = (m.fuel + spec.regen_ground * DT).min(1.0);
                }
            } else if !m.jetting {
                m.fuel = (m.fuel + spec.regen_air * DT).min(1.0);
            }
        }
        if self.jumpjets[i].is_none() && !self.table.floors.is_empty() && m.pos[1] > floor {
            // no jets: off a roof edge it simply falls
            m.vel_y -= GRAVITY * DT;
            m.pos[1] = (m.pos[1] + m.vel_y * DT).max(floor);
            if m.pos[1] <= floor {
                m.vel_y = 0.0;
            }
        }
        let on_map = self.table.layout.clamp_inset(m.pos[0] + m.vel[0] * DT, m.pos[2] + m.vel[1] * DT, self.table.edge_margin * m.s());
        // sliding along an edge: drop the velocity component that pushed the bot off the map
        if (on_map[0] - (m.pos[0] + m.vel[0] * DT)).abs() > 1e-4 {
            m.vel[0] = 0.0;
        }
        if (on_map[1] - (m.pos[2] + m.vel[1] * DT)).abs() > 1e-4 {
            m.vel[1] = 0.0;
        }
        m.pos[0] = on_map[0];
        m.pos[2] = on_map[1];
        if !self.table.floors.is_empty() {
            // a step no higher than `STEP_UP` (scaled with the bot) is walked up, not bumped into: stairs make the arena's levels
            // (the step it is touching: its footprint grown by the bot's radius, since the bot's front meets the step before its centre)
            let up = Self::floor_under(&self.table.floors, m.pos[0], m.pos[2], m.pos[1] + STEP_UP * m.s(), m.radius());
            if up > m.pos[1] {
                m.pos[1] = up;
                m.vel_y = m.vel_y.max(0.0);
            }
        }
        m.eye = if c.eye == [0; 3] {
            [m.pos[0], m.pos[1] + 12.0 * m.s(), m.pos[2]]
        } else {
            [m.pos[0] + c.eye[0] as f32 * 0.01, m.pos[1] + c.eye[1] as f32 * 0.01, m.pos[2] + c.eye[2] as f32 * 0.01]
        };
        crate::gait::step(m, DT);
        if i == 0 && self.tiles.phase && !m.dead {
            // a working Phase Shifter walks through the table's pieces (water and the edge still hold): every piece it stands in drains
            // the bot's power a little more each tick; clear of them it comes back over about two seconds
            let inside = self
                .table
                .solid
                .iter()
                .filter(|b| {
                    !self.table.water.contains(b)
                        && (m.pos[0] - b.center[0]).abs() <= b.half[0]
                        && (m.pos[2] - b.center[2]).abs() <= b.half[2]
                        && m.pos[1] <= b.center[1] + b.half[1]
                })
                .count();
            self.tiles.phase_drain = if inside > 0 {
                (self.tiles.phase_drain + PHASE_DRAIN * inside as f32).min(PHASE_DRAIN_MAX)
            } else {
                (self.tiles.phase_drain - DT / PHASE_RECOVER).max(0.0)
            };
            Self::settle(&self.table.water, &self.table.layout, m);
        } else {
            Self::settle(&self.table.solid, &self.table.layout, m);
        }
    }
}
