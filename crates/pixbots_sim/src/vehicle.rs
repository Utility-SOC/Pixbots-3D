//! Vehicles: the units that are not mechs (the user, 2026-11-26: "helicopters, fighter bombers who can go fast in straight lines but cannot turn,
//! tanks... which enemies can use freely and bosses can spam en masse"). Each is a point with a heading, hit points and one gun: no cubes and no
//! legs, so they cost a fraction of a bot and a boss can put a squadron in the air.
//!
//! - **Tank:** on the ground, slow and tough. Its hull turns slowly toward a stand-off ring round its target and its turret turns on its own to lay
//!   a heavy shell on it. Pillars stop it (the world pushes it out).
//! - **Gunship (helicopter):** hovers high over the table, so walls and pillars do not stop it; circles its target at range and fires bursts of rockets.
//! - **Fighter-bomber:** very fast and **cannot turn**. It crosses the table in a straight line, drops a stick of bombs as it passes its target, flies
//!   off the edge and comes back from another side after a pause, its line marked on the table for a moment first (a fair warning). A friendly
//!   one (the air strike power-up) makes one pass along the player's aim and carpets the whole crossing.
//!
//! Like the drones, the layer is off unless a vehicle is on the table: nothing runs, is hashed or is sent. A step uses no random numbers (variety
//! comes from each vehicle's phase and pass count), so a run replays exactly.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub const DT: f32 = 1.0 / 60.0;
/// Seconds before a fighter-bomber's next pass that its line is decided and shown on the table.
pub const WARN_SECONDS: f32 = 1.6;
/// How far past the table's edge a fighter-bomber flies before it turns round off the table (it is out of sight and out of reach there).
const OFF_TABLE: f32 = 140.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[repr(u8)]
pub enum VehicleKind {
    Tank = 0,
    Helicopter = 1,
    Bomber = 2,
}

/// What a kind is: metres, seconds, radians and hit points.
#[derive(Clone, Copy, Debug)]
pub struct VehicleStats {
    /// Hit points as a share of an ordinary enemy bot's this wave.
    pub hp: f32,
    /// Top speed, and how fast the hull or airframe turns (0: it cannot turn).
    pub speed: f32,
    pub turn: f32,
    /// How fast the gun turns on its own (a tank's turret; the others aim with the airframe).
    pub turret: f32,
    /// Height of its centre over the table.
    pub altitude: f32,
    /// Hit-test radius (a sphere).
    pub radius: f32,
    /// Seconds between bursts, shots in a burst and seconds between them.
    pub interval: f32,
    pub burst: u8,
    pub gap: f32,
    /// A shot's damage as a share of the side's reference damage (`Vehicle::power`), and its speed.
    pub damage: f32,
    pub shot_speed: f32,
    /// How far it fires (a bomber: how far either side of its target it bombs), and the distance it keeps from its target.
    pub range: f32,
    pub standoff: f32,
}

impl VehicleKind {
    pub const ALL: [VehicleKind; 3] = [VehicleKind::Tank, VehicleKind::Helicopter, VehicleKind::Bomber];

    pub fn id(self) -> &'static str {
        ["tank", "helicopter", "bomber"][self as usize]
    }

    pub fn name(self) -> &'static str {
        ["TANK", "GUNSHIP", "FIGHTER-BOMBER"][self as usize]
    }

    /// `tank`, `helicopter` (`heli`, `gunship`), `bomber` (`jet`, `plane`).
    pub fn parse(s: &str) -> Option<VehicleKind> {
        match s.trim().to_ascii_lowercase().as_str() {
            "tank" => Some(VehicleKind::Tank),
            "helicopter" | "heli" | "gunship" | "chopper" => Some(VehicleKind::Helicopter),
            "bomber" | "jet" | "plane" | "fighter" => Some(VehicleKind::Bomber),
            _ => None,
        }
    }

    pub fn stats(self) -> VehicleStats {
        match self {
            VehicleKind::Tank => VehicleStats { hp: 1.3, speed: 12.0, turn: 0.7, turret: 1.3, altitude: 5.0, radius: 11.0, interval: 3.2, burst: 1, gap: 0.0, damage: 0.8, shot_speed: 150.0, range: 320.0, standoff: 120.0 },
            VehicleKind::Helicopter => VehicleStats { hp: 0.6, speed: 30.0, turn: 1.6, turret: 1.6, altitude: 46.0, radius: 9.0, interval: 4.2, burst: 4, gap: 0.2, damage: 0.22, shot_speed: 170.0, range: 270.0, standoff: 150.0 },
            VehicleKind::Bomber => VehicleStats { hp: 0.35, speed: 140.0, turn: 0.0, turret: 0.0, altitude: 64.0, radius: 10.0, interval: 0.13, burst: 1, gap: 0.0, damage: 0.45, shot_speed: 0.0, range: 75.0, standoff: 0.0 },
        }
    }
}

/// One vehicle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vehicle {
    pub kind: VehicleKind,
    /// 0 the player's side, 1 the enemy's.
    pub team: u8,
    pub pos: [f32; 3],
    /// Heading of the hull or airframe (0 faces -z, as the bots do), and where its gun points.
    pub yaw: f32,
    pub aim: f32,
    pub hp: f32,
    pub max_hp: f32,
    /// The reference damage its shots are a share of (set from its side's guns when it is made).
    pub power: f32,
    pub cool: f32,
    pub burst_left: u8,
    /// Seconds it has been out (drives its orbit, bob and rotor).
    pub phase: f32,
    /// A fighter-bomber off the table: seconds until its next pass (its line is set and shown for the last `WARN_SECONDS`).
    pub wait: f32,
    pub passes: u16,
    /// A friendly air strike makes one pass and is gone.
    pub one_pass: bool,
    /// Seconds left before it leaves the table (0: it stays until destroyed).
    pub life: f32,
    pub alive: bool,
    /// Seconds since it was last hit (for the flash).
    pub hurt_age: f32,
}

/// What a vehicle did this step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Act {
    /// A shot: from, unit direction.
    pub fire: Option<([f32; 3], [f32; 3])>,
    /// A bomb let go here (it falls forward along the flight line).
    pub bomb: Option<[f32; 3]>,
    /// It left the table for good (a finished air strike, a gunship whose time is up).
    pub gone: bool,
}

/// The unit vector a heading faces (0 faces -z).
pub fn forward(yaw: f32) -> [f32; 2] {
    [yaw.sin(), -yaw.cos()]
}

/// The heading that faces along (dx, dz).
pub fn heading(dx: f32, dz: f32) -> f32 {
    dx.atan2(-dz)
}

/// `a - b` wrapped into -PI..PI.
pub fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

fn turn_toward(from: f32, to: f32, max: f32) -> f32 {
    from + wrap(to - from).clamp(-max, max)
}

impl Vehicle {
    /// `ref_hp`: an ordinary enemy bot's hit points this wave (a kind's `hp` is a share of it).
    pub fn new(kind: VehicleKind, team: u8, pos: [f32; 2], yaw: f32, power: f32, ref_hp: f32) -> Vehicle {
        let st = kind.stats();
        let hp = st.hp * ref_hp.max(1.0);
        Vehicle { kind, team, pos: [pos[0], st.altitude, pos[1]], yaw, aim: yaw, hp, max_hp: hp, power, cool: 1.0 + (pos[0] * 0.013 + pos[1] * 0.007).sin().abs() * 1.5, burst_left: 0, phase: (pos[0] * 0.031 + pos[1] * 0.017).rem_euclid(TAU), wait: 0.0, passes: 0, one_pass: false, life: 0.0, alive: true, hurt_age: 9.0 }
    }

    /// A fighter-bomber waiting off the table, `delay` seconds before its first pass.
    pub fn bomber_waiting(team: u8, power: f32, ref_hp: f32, delay: f32, n: u16) -> Vehicle {
        let mut v = Vehicle::new(VehicleKind::Bomber, team, [0.0, 0.0], 0.0, power, ref_hp);
        v.wait = delay.max(WARN_SECONDS + 0.1);
        v.passes = n; // staggers the angle each one comes in from
        v.pos = [1.0e4, v.pos[1], 1.0e4]; // far off the table until its line is set
        v
    }

    /// A fighter-bomber's line is set and shown (it is about to cross, or crossing).
    pub fn warning(&self) -> bool {
        self.kind == VehicleKind::Bomber && self.alive && self.wait > 0.0 && self.wait <= WARN_SECONDS
    }

    /// On the table and in the fight (a waiting fighter-bomber is not).
    pub fn active(&self) -> bool {
        self.alive && self.wait <= 0.0
    }

    /// Take damage; true when it is destroyed by it.
    pub fn hurt(&mut self, amount: f32) -> bool {
        if !self.active() {
            return false;
        }
        self.hp -= amount;
        self.hurt_age = 0.0;
        if self.hp <= 0.0 {
            self.alive = false;
            return true;
        }
        false
    }

    /// One step toward `target` (its side's enemy to fight; None: it holds), on a table `half` metres from the centre each way.
    pub fn step(&mut self, target: Option<[f32; 3]>, half: [f32; 2]) -> Act {
        let mut act = Act::default();
        if !self.alive {
            return act;
        }
        self.phase += DT;
        self.hurt_age += DT;
        self.cool = (self.cool - DT).max(0.0);
        if self.life > 0.0 {
            self.life -= DT;
            if self.life <= 0.0 {
                self.alive = false;
                act.gone = true;
                return act;
            }
        }
        match self.kind {
            VehicleKind::Tank => self.step_tank(target, half, &mut act),
            VehicleKind::Helicopter => self.step_heli(target, half, &mut act),
            VehicleKind::Bomber => self.step_bomber(target, half, &mut act),
        }
        act
    }

    fn muzzle_shot(&mut self, from: [f32; 3], at: [f32; 3]) -> Option<([f32; 3], [f32; 3])> {
        let d = [at[0] - from[0], at[1] - from[1], at[2] - from[2]];
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        (len > 1.0).then(|| (from, [d[0] / len, d[1] / len, d[2] / len]))
    }

    fn step_tank(&mut self, target: Option<[f32; 3]>, half: [f32; 2], act: &mut Act) {
        let st = self.kind.stats();
        let Some(t) = target else { return };
        let (dx, dz) = (t[0] - self.pos[0], t[2] - self.pos[2]);
        let d = dx.hypot(dz);
        let want = heading(dx, dz);
        // the hull: close to the stand-off ring, back off inside it, and on it circle (changing direction every eight seconds)
        let side = if ((self.phase / 8.0) as i32) % 2 == 0 { 1.0 } else { -1.0 };
        let goal = if d > st.standoff + 20.0 {
            want
        } else if d < st.standoff - 40.0 {
            want + PI
        } else {
            want + FRAC_PI_2 * side
        };
        self.yaw = turn_toward(self.yaw, goal, st.turn * DT);
        let v = st.speed * wrap(goal - self.yaw).cos().max(0.15);
        let f = forward(self.yaw);
        self.pos[0] = (self.pos[0] + f[0] * v * DT).clamp(-half[0] + st.radius, half[0] - st.radius);
        self.pos[2] = (self.pos[2] + f[1] * v * DT).clamp(-half[1] + st.radius, half[1] - st.radius);
        // the turret lays the gun on its own, and fires only when it is on target
        self.aim = turn_toward(self.aim, want, st.turret * DT);
        if self.cool <= 0.0 && d <= st.range && wrap(want - self.aim).abs() < 0.06 {
            let a = forward(self.aim);
            let from = [self.pos[0] + a[0] * 12.0, self.pos[1] + 5.0, self.pos[2] + a[1] * 12.0];
            act.fire = self.muzzle_shot(from, [t[0], t[1] + 10.0, t[2]]);
            self.cool = st.interval;
        }
    }

    fn step_heli(&mut self, target: Option<[f32; 3]>, half: [f32; 2], act: &mut Act) {
        let st = self.kind.stats();
        let bob = (self.phase * 1.3).sin() * 2.0;
        self.pos[1] = st.altitude + bob;
        let Some(t) = target else { return };
        // circle the target at the stand-off range: aim for a point on the ring a little ahead of where it is now
        let around = heading(self.pos[0] - t[0], self.pos[2] - t[2]) + 0.12;
        let ring = forward(around);
        let goal = [t[0] + ring[0] * st.standoff, t[2] + ring[1] * st.standoff];
        let (gx, gz) = (goal[0] - self.pos[0], goal[1] - self.pos[2]);
        let gd = gx.hypot(gz);
        if gd > 0.5 {
            let step = (st.speed * DT).min(gd);
            self.pos[0] = (self.pos[0] + gx / gd * step).clamp(-half[0], half[0]);
            self.pos[2] = (self.pos[2] + gz / gd * step).clamp(-half[1], half[1]);
        }
        let (dx, dz) = (t[0] - self.pos[0], t[2] - self.pos[2]);
        let d = dx.hypot(dz);
        let want = heading(dx, dz);
        self.yaw = turn_toward(self.yaw, want, st.turn * DT);
        self.aim = self.yaw;
        if self.cool <= 0.0 && d <= st.range && wrap(want - self.yaw).abs() < 0.25 {
            if self.burst_left == 0 {
                self.burst_left = st.burst;
            }
            self.burst_left -= 1;
            // a rocket pod each side, in turn; each rocket a little off the last (rockets scatter)
            let f = forward(self.yaw);
            let s = if self.burst_left % 2 == 0 { 1.0 } else { -1.0 };
            let from = [self.pos[0] + f[0] * 6.0 - f[1] * 5.0 * s, self.pos[1] - 3.0, self.pos[2] + f[1] * 6.0 + f[0] * 5.0 * s];
            let spread = (self.phase * 7.3).sin() * 6.0;
            act.fire = self.muzzle_shot(from, [t[0] - f[1] * spread, t[1] + 8.0, t[2] + f[0] * spread]);
            self.cool = if self.burst_left > 0 { st.gap } else { st.interval };
        }
    }

    /// Set a fighter-bomber's next line: it comes in from off the table, aimed to cross over `t`, from an angle that turns by the golden angle each pass.
    fn plan_pass(&mut self, t: [f32; 3], half: [f32; 2]) {
        let theta = self.passes as f32 * 2.399_963 + (self.max_hp * 0.37).rem_euclid(TAU);
        let f = forward(theta);
        let back = half[0].max(half[1]) + OFF_TABLE;
        self.yaw = theta;
        self.aim = theta;
        self.pos = [t[0] - f[0] * back, self.kind.stats().altitude, t[2] - f[1] * back];
    }

    fn step_bomber(&mut self, target: Option<[f32; 3]>, half: [f32; 2], act: &mut Act) {
        let st = self.kind.stats();
        if self.wait > 0.0 {
            let before = self.wait;
            self.wait -= DT;
            // the line is set (and shown) a moment before it comes
            if before > WARN_SECONDS && self.wait <= WARN_SECONDS {
                let t = target.unwrap_or([0.0, 0.0, 0.0]);
                self.plan_pass(t, half);
            }
            return;
        }
        let f = forward(self.yaw);
        self.pos[0] += f[0] * st.speed * DT;
        self.pos[2] += f[1] * st.speed * DT;
        let on_table = self.pos[0].abs() < half[0] && self.pos[2].abs() < half[1];
        // bombs: a friendly strike carpets the crossing; an enemy drops its stick only either side of its target
        let over = match target {
            _ if self.one_pass => on_table,
            Some(t) => on_table && ((self.pos[0] - t[0]) * f[0] + (self.pos[2] - t[2]) * f[1]).abs() < st.range,
            None => false,
        };
        if over && self.cool <= 0.0 {
            act.bomb = Some([self.pos[0], self.pos[1] - 4.0, self.pos[2]]);
            self.cool = st.interval;
        }
        // past the far edge and flying away: round again off the table, or home
        let out = self.pos[0].abs() > half[0] + OFF_TABLE || self.pos[2].abs() > half[1] + OFF_TABLE;
        let away = self.pos[0] * f[0] + self.pos[2] * f[1] > 0.0;
        if out && away {
            self.passes += 1;
            if self.one_pass {
                self.alive = false;
                act.gone = true;
            } else {
                self.wait = 3.5 + (self.passes % 4) as f32 * 0.9;
            }
        }
    }
}

/// Where along `p0`-`p1` (0..1) the segment first enters a sphere, if it does.
pub fn segment_sphere(p0: [f32; 3], p1: [f32; 3], c: [f32; 3], r: f32) -> Option<f32> {
    crate::drone::segment_sphere(p0, p1, c, r)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HALF: [f32; 2] = [487.5, 243.8];

    #[test]
    fn a_tank_closes_to_its_standoff_and_fires_only_when_its_turret_is_on_target() {
        let mut v = Vehicle::new(VehicleKind::Tank, 1, [-400.0, 0.0], 0.0, 40.0, 1.0);
        let t = [100.0, 10.0, 0.0];
        let mut fired = 0;
        let mut first_dist = None;
        for _ in 0..60 * 60 {
            let a = v.step(Some(t), HALF);
            if let Some((_, dir)) = a.fire {
                fired += 1;
                // on target: the shot heads at the target
                let to = [t[0] - v.pos[0], t[2] - v.pos[2]];
                let len = to[0].hypot(to[1]);
                assert!((dir[0] * to[0] + dir[2] * to[1]) / len > 0.95, "aimed at the target");
                first_dist.get_or_insert(len);
            }
        }
        assert!(fired >= 5, "a tank keeps shelling: {fired}");
        let d = (t[0] - v.pos[0]).hypot(t[2] - v.pos[2]);
        assert!(d < VehicleKind::Tank.stats().standoff + 60.0, "it closed in: {d}");
        assert!(v.pos[0].abs() <= HALF[0] && v.pos[2].abs() <= HALF[1], "on the table");
    }

    #[test]
    fn a_gunship_hovers_high_circles_at_range_and_fires_in_bursts() {
        let mut v = Vehicle::new(VehicleKind::Helicopter, 1, [300.0, 200.0], 0.0, 40.0, 1.0);
        let t = [0.0, 10.0, 0.0];
        let mut shots = Vec::new();
        for k in 0..60 * 30 {
            if v.step(Some(t), HALF).fire.is_some() {
                shots.push(k);
            }
        }
        assert!(v.pos[1] > 40.0, "it flies high: {}", v.pos[1]);
        let d = v.pos[0].hypot(v.pos[2]);
        assert!((d - VehicleKind::Helicopter.stats().standoff).abs() < 40.0, "it holds its ring: {d}");
        assert!(shots.len() >= 8, "bursts of rockets: {}", shots.len());
        assert!(shots.windows(2).any(|w| w[1] - w[0] <= 13), "rockets in a burst come quickly");
    }

    #[test]
    fn a_fighter_bomber_flies_straight_warns_first_bombs_over_its_target_and_comes_round_again() {
        let mut v = Vehicle::bomber_waiting(1, 30.0, 1.0, 2.0, 0);
        let t = [50.0, 10.0, -30.0];
        let mut warned = false;
        let mut bombs = Vec::new();
        let mut yaw_in_flight = None;
        for _ in 0..60 * 30 {
            warned |= v.warning();
            let a = v.step(Some(t), HALF);
            if v.active() {
                // it cannot turn: the heading never changes during a pass
                match yaw_in_flight {
                    Some(y) if v.passes == 0 => assert_eq!(y, v.yaw),
                    _ => yaw_in_flight = Some(v.yaw),
                }
            }
            if let Some(b) = a.bomb {
                bombs.push(b);
            }
        }
        assert!(warned, "its line is shown before it comes");
        assert!(v.passes >= 2, "it comes round again: {}", v.passes);
        assert!(!bombs.is_empty());
        assert!(bombs.iter().all(|b| (b[0] - t[0]).hypot(b[2] - t[2]) < VehicleKind::Bomber.stats().range + 10.0), "the stick falls round the target");
    }

    #[test]
    fn a_friendly_air_strike_carpets_one_crossing_and_goes_home() {
        let mut v = Vehicle::new(VehicleKind::Bomber, 0, [-HALF[0] - 100.0, 0.0], heading(1.0, 0.0), 60.0, 1.0);
        v.one_pass = true;
        let mut bombs = 0;
        let mut gone = false;
        for _ in 0..60 * 20 {
            let a = v.step(None, HALF);
            bombs += a.bomb.is_some() as u32;
            gone |= a.gone;
        }
        assert!(gone && !v.alive);
        assert!(bombs >= 30, "a carpet the length of the table: {bombs}");
    }
}
