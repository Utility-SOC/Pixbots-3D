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
//! - **Ships** (the Coast tables, 2026-11-27): frigate, destroyer, cruiser and battleship sail only on deep water. Each keeps to a stand-off range
//!   from its target, turning along the shore when the sea runs out ahead, and shells the beach from its deck guns (more guns, longer range and
//!   bigger shells up the line). The **carrier** carries no guns of its own: it launches a gunship or a fighter-bomber from its deck every few
//!   seconds until it is sunk.
//!
//! Like the drones, the layer is off unless a vehicle is on the table: nothing runs, is hashed or is sent. A step uses no random numbers (variety
//! comes from each vehicle's phase and pass count), so a run replays exactly.

use pixbots_dmath::Det as _;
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
    Frigate = 3,
    Destroyer = 4,
    Cruiser = 5,
    Battleship = 6,
    Carrier = 7,
}

/// Seconds between a carrier's launches, and how many of its aircraft may be up at once.
pub const CARRIER_LAUNCH_EVERY: f32 = 9.0;
pub const CARRIER_MAX_AIRCRAFT: u8 = 4;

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
    pub const ALL: [VehicleKind; 8] = [
        VehicleKind::Tank,
        VehicleKind::Helicopter,
        VehicleKind::Bomber,
        VehicleKind::Frigate,
        VehicleKind::Destroyer,
        VehicleKind::Cruiser,
        VehicleKind::Battleship,
        VehicleKind::Carrier,
    ];

    pub fn id(self) -> &'static str {
        ["tank", "helicopter", "bomber", "frigate", "destroyer", "cruiser", "battleship", "carrier"][self as usize]
    }

    pub fn name(self) -> &'static str {
        ["TANK", "GUNSHIP", "FIGHTER-BOMBER", "FRIGATE", "DESTROYER", "CRUISER", "BATTLESHIP", "CARRIER"][self as usize]
    }

    /// A ship: it sails only on deep water.
    /// Low observability (2026-11-27, the user: some vehicles should be stealthy and not subject to seeking weapons): seeking missiles never lock
    /// on, but vampiric shots still chase it and lightning still bends onto it. The bomber is a stealth bomber.
    pub fn stealthy(self) -> bool {
        matches!(self, VehicleKind::Bomber)
    }

    pub fn naval(self) -> bool {
        self as u8 >= VehicleKind::Frigate as u8
    }

    /// A ship's half length and half beam (metres), for drawing and for keeping it off the shore.
    pub fn hull(self) -> [f32; 2] {
        match self {
            VehicleKind::Frigate => [22.0, 5.0],
            VehicleKind::Destroyer => [28.0, 6.0],
            VehicleKind::Cruiser => [36.0, 8.0],
            VehicleKind::Battleship => [46.0, 10.0],
            VehicleKind::Carrier => [52.0, 13.0],
            _ => [self.stats().radius, self.stats().radius],
        }
    }

    /// `tank`, `helicopter` (`heli`, `gunship`), `bomber` (`jet`, `plane`).
    pub fn parse(s: &str) -> Option<VehicleKind> {
        match s.trim().to_ascii_lowercase().as_str() {
            "tank" => Some(VehicleKind::Tank),
            "helicopter" | "heli" | "gunship" | "chopper" => Some(VehicleKind::Helicopter),
            "bomber" | "jet" | "plane" | "fighter" => Some(VehicleKind::Bomber),
            "frigate" => Some(VehicleKind::Frigate),
            "destroyer" => Some(VehicleKind::Destroyer),
            "cruiser" => Some(VehicleKind::Cruiser),
            "battleship" => Some(VehicleKind::Battleship),
            "carrier" => Some(VehicleKind::Carrier),
            _ => None,
        }
    }

    pub fn stats(self) -> VehicleStats {
        match self {
            VehicleKind::Tank => VehicleStats {
                hp: 1.3,
                speed: 12.0,
                turn: 0.7,
                turret: 1.3,
                altitude: 5.0,
                radius: 11.0,
                interval: 3.2,
                burst: 1,
                gap: 0.0,
                damage: 0.8,
                shot_speed: 150.0,
                range: 320.0,
                standoff: 120.0,
            },
            VehicleKind::Helicopter => VehicleStats {
                hp: 0.6,
                speed: 30.0,
                turn: 1.6,
                turret: 1.6,
                altitude: 46.0,
                radius: 9.0,
                interval: 4.2,
                burst: 4,
                gap: 0.2,
                damage: 0.22,
                shot_speed: 170.0,
                range: 270.0,
                standoff: 150.0,
            },
            VehicleKind::Bomber => VehicleStats {
                hp: 0.35,
                speed: 140.0,
                turn: 0.0,
                turret: 0.0,
                altitude: 64.0,
                radius: 10.0,
                interval: 0.13,
                burst: 1,
                gap: 0.0,
                damage: 0.45,
                shot_speed: 0.0,
                range: 75.0,
                standoff: 0.0,
            },
            // ships: up the line they are tougher and slower, with more guns, longer reach and bigger shells; the carrier fights with its aircraft
            VehicleKind::Frigate => VehicleStats {
                hp: 1.2,
                speed: 20.0,
                turn: 0.35,
                turret: 0.9,
                altitude: 2.5,
                radius: 14.0,
                interval: 3.5,
                burst: 2,
                gap: 0.4,
                damage: 0.30,
                shot_speed: 160.0,
                range: 320.0,
                standoff: 220.0,
            },
            VehicleKind::Destroyer => VehicleStats {
                hp: 1.8,
                speed: 24.0,
                turn: 0.30,
                turret: 0.9,
                altitude: 3.0,
                radius: 17.0,
                interval: 3.5,
                burst: 3,
                gap: 0.35,
                damage: 0.35,
                shot_speed: 165.0,
                range: 340.0,
                standoff: 240.0,
            },
            VehicleKind::Cruiser => VehicleStats {
                hp: 2.8,
                speed: 15.0,
                turn: 0.22,
                turret: 0.8,
                altitude: 3.5,
                radius: 21.0,
                interval: 4.0,
                burst: 4,
                gap: 0.3,
                damage: 0.40,
                shot_speed: 160.0,
                range: 380.0,
                standoff: 280.0,
            },
            VehicleKind::Battleship => VehicleStats {
                hp: 5.0,
                speed: 10.0,
                turn: 0.15,
                turret: 0.6,
                altitude: 4.0,
                radius: 26.0,
                interval: 6.0,
                burst: 3,
                gap: 0.6,
                damage: 0.90,
                shot_speed: 140.0,
                range: 460.0,
                standoff: 340.0,
            },
            VehicleKind::Carrier => VehicleStats {
                hp: 4.0,
                speed: 9.0,
                turn: 0.14,
                turret: 0.0,
                altitude: 4.5,
                radius: 28.0,
                interval: CARRIER_LAUNCH_EVERY,
                burst: 0,
                gap: 0.0,
                damage: 0.0,
                shot_speed: 0.0,
                range: 0.0,
                standoff: 380.0,
            },
        }
    }
}

/// A specific enemy unit targeted by an RTS order.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum RtsTarget {
    Vehicle(u32),
    Mech(usize),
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
    /// Launched from a carrier's deck (the carrier counts its own aircraft up).
    /// A low-observable build of its kind (later waves): seeking shots cannot lock it, it wears a shimmer.
    pub stealth: bool,
    pub escort: bool,
    /// One-time roll when a decoy spawns: whether this vehicle locked onto the decoy instead of the player.
    pub decoy_fooled: bool,
    /// Player-issued RTS waypoint/target `[x, z]` (Carrier RTS mode).
    pub order_pos: Option<[f32; 2]>,
    /// The order is an attack-move: a tank or ship stops to fight whatever comes into range on the way.
    pub attack_move: bool,
    /// Told to hold its ground: it does not move on its own, and still fires.
    pub hold: bool,
    /// Specific enemy unit to pursue and focus fire on (Carrier RTS mode).
    pub order_target: Option<RtsTarget>,
    /// Patrol endpoints `[a, b]` (Carrier RTS mode): moves toward `b`, then swaps to `[b, a]`.
    pub patrol: Option<([f32; 2], [f32; 2])>,
    /// Stable runtime id assigned by `World` so piloting survives list compaction.
    pub id: u32,
    /// Optional hex-grid weapon loadout configured in the Carrier setup garage (no Nuclear/Vortex).
    pub loadout: Option<crate::drone::DroneShot>,
}

/// What a vehicle did this step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Act {
    /// A shot: from, unit direction.
    pub fire: Option<([f32; 3], [f32; 3])>,
    /// A bomb let go here (it falls forward along the flight line).
    pub bomb: Option<[f32; 3]>,
    /// A battleship's main battery fires a salvo onto this spot on the table.
    pub salvo: Option<[f32; 2]>,
    /// It left the table for good (a finished air strike, a gunship whose time is up).
    pub gone: bool,
    /// A carrier launches an aircraft from its deck now (the world makes it and counts it against the carrier's wing).
    pub launch: bool,
}

/// The unit vector a heading faces (0 faces -z).
pub fn forward(yaw: f32) -> [f32; 2] {
    [yaw.dsin(), -yaw.dcos()]
}

/// A battleship's main battery (the user, 2026-12-14: "I should be punting 16 inch shells 17 miles"): three heavy turrets that train slowly and
/// lob a rolling salvo of shells in a high arc onto a spot far off. The turrets are placed fore and aft of the bridge, as the model shows them.
pub const BATTERY_TURRETS: [f32; 3] = [-0.45, 0.45, -0.63];
/// Radians a second the main battery trains, metres the guns reach at their lowest and highest, and seconds to reload a piloted salvo.
pub const BATTERY_TRAIN: f32 = 0.55;
pub const BATTERY_MIN_RANGE: f32 = 100.0;
pub const BATTERY_MAX_RANGE: f32 = 750.0;
pub const BATTERY_RELOAD: f32 = 5.0;
/// A shell's damage as a share of the side's reference damage: the player's battery, and an enemy's (the same salvo damage as before).
pub const BATTERY_DAMAGE: f32 = 1.6;

/// A piloted battleship's range for where the player looks: raise the view to reach further.
pub fn battery_range(aim_pitch: f32) -> f32 {
    let k = ((aim_pitch + 0.35) / 0.6).clamp(0.0, 1.0);
    BATTERY_MIN_RANGE + (BATTERY_MAX_RANGE - BATTERY_MIN_RANGE) * k
}

/// Where a battery at `pos`, laid along `yaw` for `range` metres, drops its salvo: on the same bearing, shortened to stay on the table.
pub fn battery_target(pos: [f32; 3], yaw: f32, range: f32, half: [f32; 2]) -> [f32; 2] {
    let a = forward(yaw);
    let mut r = range;
    for (p, d, h) in [(pos[0], a[0], half[0]), (pos[2], a[1], half[1])] {
        if d.abs() > 1e-4 {
            r = r.min(((h * d.signum() - p) / d).max(0.0));
        }
    }
    [pos[0] + a[0] * r, pos[2] + a[1] * r]
}

/// A vehicle at the end of its hit points works this well (speed, turning, reloading).
pub const WORN: f32 = 0.55;
/// A piloted fighter-bomber: metres a second at cruise (half as much again with the throttle open, half with it back), and radians a second it
/// turns: a circle of about 100 m.
pub const BOMBER_CRUISE: f32 = 70.0;
pub const BOMBER_TURN: f32 = 0.7;
/// A hit on a weak spot does this many times its damage.
pub const CRIT: f32 = 3.0;

/// Each vehicle's weak spots (2026-11-28, the user: "smallish spots I can hit for critical damage"), in its own frame (x to starboard, y up,
/// z astern) with their radii, matching what the models show: a tank's engine deck, a gunship's tail rotor and rotor hub, a bomber's glowing
/// engine, a warship's bridge windows and funnel top, a carrier's island and radar mast.
pub fn weak_spots(kind: VehicleKind) -> Vec<([f32; 3], f32)> {
    let [hl, hb] = kind.hull();
    let deck = -kind.stats().altitude + if kind == VehicleKind::Carrier { 9.0 } else { 5.0 };
    match kind {
        VehicleKind::Tank => vec![([0.0, 3.0, 10.0], 3.5)],
        VehicleKind::Helicopter => vec![([1.0, 2.8, 18.5], 3.0), ([0.0, 4.5, 0.0], 2.5)],
        VehicleKind::Bomber => vec![([0.0, 0.0, 13.4], 2.6)],
        VehicleKind::Carrier => vec![([hb, deck + 10.0, hl * 0.15], hb * 0.5), ([hb, deck + 19.0, hl * 0.15], 3.0)],
        _ => vec![([0.0, deck + 6.5, -hl * 0.29], hb * 0.7), ([0.0, deck + 10.5, hl * 0.15], hb * 0.6)],
    }
}

/// The heading that faces along (dx, dz).
pub fn heading(dx: f32, dz: f32) -> f32 {
    dx.datan2(-dz)
}

/// `a - b` wrapped into -PI..PI.
pub fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

fn turn_toward(from: f32, to: f32, max: f32) -> f32 {
    from + wrap(to - from).clamp(-max, max)
}

impl Vehicle {
    /// Hidden from seeking shots: a bomber, or a low-observable build of another kind.
    pub fn stealthy(&self) -> bool {
        self.kind.stealthy() || self.stealth
    }

    /// `ref_hp`: an ordinary enemy bot's hit points this wave (a kind's `hp` is a share of it).
    pub fn new(kind: VehicleKind, team: u8, pos: [f32; 2], yaw: f32, power: f32, ref_hp: f32) -> Vehicle {
        let st = kind.stats();
        let hp = st.hp * ref_hp.max(1.0);
        Vehicle {
            kind,
            team,
            pos: [pos[0], st.altitude, pos[1]],
            yaw,
            aim: yaw,
            hp,
            max_hp: hp,
            power,
            cool: 1.0 + (pos[0] * 0.013 + pos[1] * 0.007).dsin().abs() * 1.5,
            burst_left: 0,
            phase: (pos[0] * 0.031 + pos[1] * 0.017).rem_euclid(TAU),
            wait: 0.0,
            passes: 0,
            one_pass: false,
            life: 0.0,
            alive: true,
            hurt_age: 9.0,
            escort: false,
            stealth: false,
            decoy_fooled: false,
            order_pos: None,
            attack_move: false,
            hold: false,
            order_target: None,
            patrol: None,
            id: 0,
            loadout: None,
        }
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
    /// How well it still works (2026-11-28, the user: a vehicle's performance should degrade as it is hurt): 1 whole, down to `WORN` at the end.
    pub fn perf(&self) -> f32 {
        let k = if self.max_hp > 0.0 { (self.hp / self.max_hp).clamp(0.0, 1.0) } else { 1.0 };
        WORN + (1.0 - WORN) * k
    }

    /// Its stats as it is now: slower to move, turn and lay its guns the more it is hurt.
    pub fn stats_now(&self) -> VehicleStats {
        let mut st = self.kind.stats();
        let k = self.perf();
        st.speed *= k;
        st.turn *= k;
        st.turret *= k;
        st
    }

    /// A point in its own frame (x to starboard, y up, z astern) in the world.
    pub fn to_world(&self, l: [f32; 3]) -> [f32; 3] {
        let (s, c) = self.yaw.dsin_cos();
        [self.pos[0] + l[0] * c - l[2] * s, self.pos[1] + l[1], self.pos[2] + l[0] * s + l[2] * c]
    }

    /// The spheres a shot can hit: one for a tank or an aircraft; for a ship, three along its hull, so its bow and stern are not ghosts.
    pub fn hit_spheres(&self) -> Vec<([f32; 3], f32)> {
        let r = self.kind.stats().radius;
        if !self.kind.naval() {
            return vec![(self.pos, r)];
        }
        let [hl, hb] = self.kind.hull();
        let rr = (hb * 1.9).max(hl * 0.42);
        [-0.62f32, 0.0, 0.62].iter().map(|z| (self.to_world([0.0, 0.0, z * hl]), rr)).collect()
    }

    /// Its weak spots in the world, with their radii (`weak_spots`).
    pub fn weak_points(&self) -> Vec<([f32; 3], f32)> {
        weak_spots(self.kind).into_iter().map(|(l, r)| (self.to_world(l), r)).collect()
    }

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
        self.step_sea(target, half, &|_, _| true)
    }

    /// `step`, with the sea: a ship sails only where `sea(x, z)` (deep water) holds.
    pub fn step_sea(&mut self, target: Option<[f32; 3]>, half: [f32; 2], sea: &dyn Fn(f32, f32) -> bool) -> Act {
        let mut act = Act::default();
        if !self.alive {
            return act;
        }
        self.phase += DT;
        self.hurt_age += DT;
        self.cool = (self.cool - DT * self.perf()).max(0.0); // a battered vehicle reloads slower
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
            _ => self.step_ship(target, half, sea, &mut act),
        }
        act
    }

    /// Direct player piloting of this vehicle (Carrier RTS hop-in).
    pub fn step_manual(
        &mut self,
        throttle: i8,
        strafe: i8,
        aim_yaw: f32,
        aim_pitch: f32,
        fire: bool,
        alt_fire: bool,
        half: [f32; 2],
        sea: &dyn Fn(f32, f32) -> bool,
    ) -> Act {
        let mut act = Act::default();
        if !self.alive {
            return act;
        }
        self.phase += DT;
        self.hurt_age += DT;
        self.cool = (self.cool - DT * self.perf()).max(0.0);
        let st = self.stats_now();
        if self.kind == VehicleKind::Bomber && (self.wait > 0.0 || self.pos[0].abs() > half[0] * 2.0) {
            self.wait = 0.0;
            self.pos = [0.0, st.altitude, half[1] * 0.5];
        }
        let fwd = forward(aim_yaw);
        let right = [-fwd[1], fwd[0]];
        let t_in = throttle as f32 / 127.0;
        let s_in = strafe as f32 / 127.0;
        let mx = fwd[0] * t_in + right[0] * s_in;
        let mz = fwd[1] * t_in + right[1] * s_in;
        let mag = mx.dhypot(mz);
        let (vx, vz) = if mag > 1.0 { (mx / mag, mz / mag) } else { (mx, mz) };
        let hull = self.kind.hull();
        let pad = if self.kind.naval() { hull[1] } else { st.radius };
        if self.kind.naval() {
            // a ship has a helm: throttle drives it along its own bow, left and right put the rudder over; the look only lays the guns
            self.yaw = wrap(self.yaw + s_in * st.turn * DT);
            let f = forward(self.yaw);
            let nx = (self.pos[0] + f[0] * st.speed * t_in * DT).clamp(-half[0] + pad, half[0] - pad);
            let nz = (self.pos[2] + f[1] * st.speed * t_in * DT).clamp(-half[1] + pad, half[1] - pad);
            if sea(nx, nz) {
                self.pos[0] = nx;
                self.pos[2] = nz;
            }
            self.pos[1] = st.altitude + (self.phase * 0.8).dsin() * 0.3;
            if self.kind == VehicleKind::Battleship {
                self.aim = turn_toward(self.aim, aim_yaw, BATTERY_TRAIN * self.perf() * DT);
                if (fire || alt_fire) && self.cool <= 0.0 {
                    act.salvo = Some(battery_target(self.pos, self.aim, battery_range(aim_pitch), half));
                    self.cool = BATTERY_RELOAD;
                }
                return act;
            }
        }
        if self.kind == VehicleKind::Bomber {
            // a plane: always flying forward, never sideways; it comes round in a wide circle toward where you look (strafe swings the look:
            // world_vehicles.rs). Past the table's edge it turns for home by itself.
            let out = self.pos[0].abs() > half[0] || self.pos[2].abs() > half[1];
            let want = if out { heading(-self.pos[0], -self.pos[2]) } else { aim_yaw };
            self.yaw = turn_toward(self.yaw, want, BOMBER_TURN * DT);
            let speed = BOMBER_CRUISE * (1.0 + 0.5 * t_in) * self.perf();
            let f = forward(self.yaw);
            self.pos[0] += f[0] * speed * DT;
            self.pos[2] += f[1] * speed * DT;
        }
        if self.kind != VehicleKind::Bomber && !self.kind.naval() {
            let nx = (self.pos[0] + vx * st.speed * DT).clamp(-half[0] + pad, half[0] - pad);
            let nz = (self.pos[2] + vz * st.speed * DT).clamp(-half[1] + pad, half[1] - pad);
            self.pos[0] = nx;
            self.pos[2] = nz;
        }
        if mag > 0.1 && self.kind != VehicleKind::Bomber && !self.kind.naval() {
            let move_yaw = heading(vx, vz);
            self.yaw = turn_toward(self.yaw, move_yaw, st.turn * DT);
        } else if self.kind == VehicleKind::Helicopter {
            self.yaw = turn_toward(self.yaw, aim_yaw, st.turn * DT);
        }
        self.aim = aim_yaw;
        if self.kind == VehicleKind::Helicopter {
            self.pos[1] = st.altitude + (self.phase * 1.3).dsin() * 1.5;
        } else if self.kind == VehicleKind::Bomber {
            self.pos[1] = st.altitude;
        }
        if (fire || alt_fire) && self.cool <= 0.0 {
            let (sp, cp) = aim_pitch.dsin_cos();
            let dir = [fwd[0] * cp, sp, fwd[1] * cp];
            let a = forward(self.aim);
            if self.kind == VehicleKind::Bomber {
                act.bomb = Some([self.pos[0], self.pos[1] - 2.0, self.pos[2]]);
                act.fire = Some(([self.pos[0] + a[0] * 10.0, self.pos[1], self.pos[2] + a[1] * 10.0], dir));
            } else if self.kind == VehicleKind::Carrier {
                act.fire = Some(([self.pos[0] + a[0] * 14.0, self.pos[1] + 8.0, self.pos[2] + a[1] * 14.0], dir));
            } else {
                act.fire = Some(([self.pos[0] + a[0] * 8.0, self.pos[1] + 2.0, self.pos[2] + a[1] * 8.0], dir));
            }
            self.cool = st.interval.max(0.15);
        }
        act
    }

    fn muzzle_shot(&mut self, from: [f32; 3], at: [f32; 3]) -> Option<([f32; 3], [f32; 3])> {
        let d = [at[0] - from[0], at[1] - from[1], at[2] - from[2]];
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        (len > 1.0).then(|| (from, [d[0] / len, d[1] / len, d[2] / len]))
    }

    fn step_tank(&mut self, target: Option<[f32; 3]>, half: [f32; 2], act: &mut Act) {
        let st = self.stats_now();
        // an order to move comes before the fight (the gun goes on laying itself on the way)
        let ordered = self.order_pos.is_some() || self.hold;
        let engaged = self.attack_move && target.is_some_and(|t| (t[0] - self.pos[0]).dhypot(t[2] - self.pos[2]) <= st.range);
        if let Some([ox, oz]) = self.order_pos.filter(|_| !engaged) {
            let (dx, dz) = (ox - self.pos[0], oz - self.pos[2]);
            if dx.dhypot(dz) > 20.0 {
                let goal = heading(dx, dz);
                self.yaw = turn_toward(self.yaw, goal, st.turn * DT);
                let v = st.speed * wrap(goal - self.yaw).dcos().max(0.15);
                let f = forward(self.yaw);
                self.pos[0] = (self.pos[0] + f[0] * v * DT).clamp(-half[0] + st.radius, half[0] - st.radius);
                self.pos[2] = (self.pos[2] + f[1] * v * DT).clamp(-half[1] + st.radius, half[1] - st.radius);
            } else if let Some((a, b)) = self.patrol {
                self.patrol = Some((b, a));
                self.order_pos = Some(a);
            } else {
                self.order_pos = None;
            }
        }
        let Some(t) = target else { return };
        let (dx, dz) = (t[0] - self.pos[0], t[2] - self.pos[2]);
        let d = dx.dhypot(dz);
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
        if !ordered {
            self.yaw = turn_toward(self.yaw, goal, st.turn * DT);
            let v = st.speed * wrap(goal - self.yaw).dcos().max(0.15);
            let f = forward(self.yaw);
            self.pos[0] = (self.pos[0] + f[0] * v * DT).clamp(-half[0] + st.radius, half[0] - st.radius);
            self.pos[2] = (self.pos[2] + f[1] * v * DT).clamp(-half[1] + st.radius, half[1] - st.radius);
        }
        // the turret lays the gun on its own, and fires only when it is on target
        self.aim = turn_toward(self.aim, want, st.turret * DT);
        if self.cool <= 0.0 && d <= st.range && wrap(want - self.aim).abs() < 0.06 {
            let a = forward(self.aim);
            let from = [self.pos[0] + a[0] * 12.0, self.pos[1] + 5.0, self.pos[2] + a[1] * 12.0];
            act.fire = self.muzzle_shot(from, [t[0], t[1] + 10.0, t[2]]);
            self.cool = st.interval;
        }
    }

    /// A ship: hold the stand-off range (close in, back off, or steam broadside along it, changing direction every twelve seconds), steering only
    /// where the sea goes on ahead of the bow, turning in place when it does not; its guns lay themselves and fire in bursts on target; a carrier
    /// launches instead.
    fn step_ship(&mut self, target: Option<[f32; 3]>, half: [f32; 2], sea: &dyn Fn(f32, f32) -> bool, act: &mut Act) {
        let st = self.stats_now();
        let hull = self.kind.hull();
        self.pos[1] = st.altitude + (self.phase * 0.8).dsin() * 0.3; // a slow swell
        let ordered = self.order_pos.is_some() || self.hold;
        let engaged = self.attack_move && target.is_some_and(|t| (t[0] - self.pos[0]).dhypot(t[2] - self.pos[2]) <= st.range);
        if let Some([ox, oz]) = self.order_pos.filter(|_| !engaged) {
            let (dx, dz) = (ox - self.pos[0], oz - self.pos[2]);
            let d = dx.dhypot(dz);
            if d > 25.0 {
                let goal = heading(dx, dz);
                let (px, pz) = (self.pos[0], self.pos[2]);
                let clear = |yaw: f32| {
                    let f = forward(yaw);
                    let r = [-f[1], f[0]];
                    let reach = hull[0] + 12.0;
                    sea(px + f[0] * reach, pz + f[1] * reach)
                        && sea(px + f[0] * hull[0] * 0.6 + r[0] * hull[1], pz + f[1] * hull[0] * 0.6 + r[1] * hull[1])
                        && sea(px + f[0] * hull[0] * 0.6 - r[0] * hull[1], pz + f[1] * hull[0] * 0.6 - r[1] * hull[1])
                };
                if let Some(y) = [0.0f32, 0.45, -0.45, 0.9, -0.9, 1.35, -1.35, PI].iter().map(|k| goal + k).find(|y| clear(*y)) {
                    self.yaw = turn_toward(self.yaw, y, st.turn * DT);
                    if clear(self.yaw) {
                        let v = st.speed * wrap(y - self.yaw).dcos().max(0.2);
                        let f = forward(self.yaw);
                        self.pos[0] = (self.pos[0] + f[0] * v * DT).clamp(-half[0] + hull[1], half[0] - hull[1]);
                        self.pos[2] = (self.pos[2] + f[1] * v * DT).clamp(-half[1] + hull[1], half[1] - hull[1]);
                    }
                }
            } else if let Some((a, b)) = self.patrol {
                self.patrol = Some((b, a));
                self.order_pos = Some(a);
            } else {
                self.order_pos = None;
            }
            if self.kind == VehicleKind::Carrier {
                if self.cool <= 0.0 {
                    act.launch = true;
                    self.cool = st.interval;
                }
                return;
            }
        }
        let Some(t) = target else { return };
        let (dx, dz) = (t[0] - self.pos[0], t[2] - self.pos[2]);
        let d = dx.dhypot(dz);
        let want = heading(dx, dz);
        let side = if ((self.phase / 12.0) as i32) % 2 == 0 { 1.0 } else { -1.0 };
        let goal = if d > st.standoff + 40.0 {
            want
        } else if d < st.standoff - 60.0 {
            want + PI
        } else {
            want + FRAC_PI_2 * side
        };
        // open water on a heading: the bow's way on, and both sides of the hull a little ahead
        let (px, pz) = (self.pos[0], self.pos[2]);
        let clear = |yaw: f32| {
            let f = forward(yaw);
            let r = [-f[1], f[0]];
            let reach = hull[0] + 12.0;
            sea(px + f[0] * reach, pz + f[1] * reach)
                && sea(px + f[0] * hull[0] * 0.6 + r[0] * hull[1], pz + f[1] * hull[0] * 0.6 + r[1] * hull[1])
                && sea(px + f[0] * hull[0] * 0.6 - r[0] * hull[1], pz + f[1] * hull[0] * 0.6 - r[1] * hull[1])
        };
        let heading_ok = [0.0f32, 0.45, -0.45, 0.9, -0.9, 1.35, -1.35, 1.8, -1.8, PI].iter().map(|k| goal + k).find(|y| clear(*y));
        match heading_ok {
            _ if ordered => {} // it has already made its way this step
            Some(y) => {
                self.yaw = turn_toward(self.yaw, y, st.turn * DT);
                if clear(self.yaw) {
                    let v = st.speed * wrap(y - self.yaw).dcos().max(0.2);
                    let f = forward(self.yaw);
                    self.pos[0] = (self.pos[0] + f[0] * v * DT).clamp(-half[0] + hull[1], half[0] - hull[1]);
                    self.pos[2] = (self.pos[2] + f[1] * v * DT).clamp(-half[1] + hull[1], half[1] - hull[1]);
                }
            }
            None => self.yaw = wrap(self.yaw + st.turn * DT), // hemmed in: come round on the spot
        }
        if self.kind == VehicleKind::Carrier {
            if self.cool <= 0.0 {
                act.launch = true;
                self.cool = st.interval;
            }
            return;
        }
        // the guns: a turret lays itself, and a burst goes when it is on target and in range
        self.aim = turn_toward(self.aim, want, st.turret * DT);
        if self.kind == VehicleKind::Battleship {
            if self.cool <= 0.0 && d <= st.range && wrap(want - self.aim).abs() < 0.08 {
                act.salvo = Some([t[0], t[2]]);
                self.cool = st.interval;
            }
            return;
        }
        if self.cool <= 0.0 && d <= st.range && wrap(want - self.aim).abs() < 0.08 {
            if self.burst_left == 0 {
                self.burst_left = st.burst;
            }
            self.burst_left -= 1;
            let a = forward(self.aim);
            let k = self.burst_left as f32 - (st.burst as f32 - 1.0) * 0.5; // the turrets along the deck, fore to aft
            let f = forward(self.yaw);
            let from = [self.pos[0] + f[0] * k * hull[0] * 0.3 + a[0] * 4.0, self.pos[1] + 5.0, self.pos[2] + f[1] * k * hull[0] * 0.3 + a[1] * 4.0];
            let spread = (self.phase * 5.1).dsin() * 5.0;
            act.fire = self.muzzle_shot(from, [t[0] - a[1] * spread, t[1] + 8.0, t[2] + a[0] * spread]);
            self.cool = if self.burst_left > 0 { st.gap } else { st.interval };
        }
    }

    fn step_heli(&mut self, target: Option<[f32; 3]>, half: [f32; 2], act: &mut Act) {
        let st = self.stats_now();
        let bob = (self.phase * 1.3).dsin() * 2.0;
        self.pos[1] = st.altitude + bob;
        let focus = self.order_pos.map(|o| [o[0], 0.0, o[1]]).or(target);
        if let (Some(op), Some((a, b))) = (self.order_pos, self.patrol) {
            if (op[0] - self.pos[0]).dhypot(op[1] - self.pos[2]) <= 65.0 {
                self.patrol = Some((b, a));
                self.order_pos = Some(a);
            }
        }
        let Some(f_pos) = focus else { return };
        let orbit_r = if self.order_pos.is_some() { 50.0 } else { st.standoff };
        let around = heading(self.pos[0] - f_pos[0], self.pos[2] - f_pos[2]) + 0.12;
        let ring = forward(around);
        let goal = [f_pos[0] + ring[0] * orbit_r, f_pos[2] + ring[1] * orbit_r];
        let (gx, gz) = (goal[0] - self.pos[0], goal[1] - self.pos[2]);
        let gd = gx.dhypot(gz);
        if gd > 0.5 {
            let step = (st.speed * DT).min(gd);
            self.pos[0] = (self.pos[0] + gx / gd * step).clamp(-half[0], half[0]);
            self.pos[2] = (self.pos[2] + gz / gd * step).clamp(-half[1], half[1]);
        }
        let Some(t) = target else {
            let want = heading(f_pos[0] - self.pos[0], f_pos[2] - self.pos[2]);
            self.yaw = turn_toward(self.yaw, want, st.turn * DT);
            self.aim = self.yaw;
            return;
        };
        let (dx, dz) = (t[0] - self.pos[0], t[2] - self.pos[2]);
        let d = dx.dhypot(dz);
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
            let s = if self.burst_left.is_multiple_of(2) { 1.0 } else { -1.0 };
            let from = [self.pos[0] + f[0] * 6.0 - f[1] * 5.0 * s, self.pos[1] - 3.0, self.pos[2] + f[1] * 6.0 + f[0] * 5.0 * s];
            let spread = (self.phase * 7.3).dsin() * 6.0;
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
        let st = self.stats_now();
        let aim_target = self.order_pos.map(|o| [o[0], 0.0, o[1]]).or(target);
        if self.wait > 0.0 {
            let before = self.wait;
            self.wait -= DT;
            // the line is set (and shown) a moment before it comes
            if before > WARN_SECONDS && self.wait <= WARN_SECONDS {
                let t = aim_target.unwrap_or([0.0, 0.0, 0.0]);
                self.plan_pass(t, half);
            }
            return;
        }
        let f = forward(self.yaw);
        self.pos[0] += f[0] * st.speed * DT;
        self.pos[2] += f[1] * st.speed * DT;
        let on_table = self.pos[0].abs() < half[0] && self.pos[2].abs() < half[1];
        // bombs: a friendly strike carpets the crossing; an enemy drops its stick only either side of its target
        let over = match aim_target {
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
                if let Some((a, b)) = self.patrol {
                    self.patrol = Some((b, a));
                    self.order_pos = Some(a);
                }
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

    #[test]
    fn a_piloted_battleship_steers_by_its_helm_and_lobs_a_salvo_where_the_guns_are_laid() {
        let mut v = Vehicle::new(VehicleKind::Battleship, 0, [0.0, 0.0], 0.0, 40.0, 1.0);
        v.cool = 0.0;
        // looking abeam with no throttle or rudder: the hull stays put while the guns train round, slowly
        let a = v.step_manual(0, 0, FRAC_PI_2, 0.0, true, false, HALF, &|_, _| true);
        let first = a.salvo.expect("fires where the guns point");
        assert!(first[1] < -200.0 && first[0].abs() < 20.0, "not trained round yet: {first:?}");
        for _ in 0..60 * 4 {
            v.step_manual(0, 0, FRAC_PI_2, 0.0, false, false, HALF, &|_, _| true);
        }
        assert_eq!((v.pos[0], v.pos[2], v.yaw), (0.0, 0.0, 0.0), "aiming does not drive the ship");
        assert!((v.aim - FRAC_PI_2).abs() < 0.05, "{}", v.aim);
        v.cool = 0.0;
        let far = v.step_manual(0, 0, FRAC_PI_2, 0.25, true, false, HALF, &|_, _| true).salvo.unwrap();
        assert!(far[0] > 450.0, "raised guns reach across the table: {far:?}");
        // the helm: rudder over turns the bow, throttle drives along it
        v.step_manual(127, 127, 0.0, 0.0, false, false, HALF, &|_, _| true);
        assert!(v.yaw > 0.0 && v.pos[2] < 0.0);
    }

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
                let len = to[0].dhypot(to[1]);
                assert!((dir[0] * to[0] + dir[2] * to[1]) / len > 0.95, "aimed at the target");
                first_dist.get_or_insert(len);
            }
        }
        assert!(fired >= 5, "a tank keeps shelling: {fired}");
        let d = (t[0] - v.pos[0]).dhypot(t[2] - v.pos[2]);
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
        let d = v.pos[0].dhypot(v.pos[2]);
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
        assert!(bombs.iter().all(|b| (b[0] - t[0]).dhypot(b[2] - t[2]) < VehicleKind::Bomber.stats().range + 10.0), "the stick falls round the target");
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

    #[test]
    fn a_piloted_bomber_never_slides_sideways_and_comes_round_in_a_wide_turn() {
        let mut v = Vehicle::new(VehicleKind::Bomber, 0, [0.0, 0.0], 0.0, 1.0, 100.0);
        let sea = |_: f32, _: f32| true;
        for _ in 0..30 {
            v.step_manual(0, 127, 0.0, 0.0, false, false, [400.0, 400.0], &sea);
        }
        assert!(v.pos[0].abs() < 1e-3 && v.pos[2] < -20.0, "strafe does nothing to the flight path: {:?}", v.pos);
        v.step_manual(0, 0, PI, 0.0, false, false, [400.0, 400.0], &sea);
        assert!(v.yaw.abs() < 0.02, "asked to turn about, it only begins to");
        let start = v.pos;
        let mut widest = 0.0f32;
        for _ in 0..(6 * 60) {
            v.step_manual(0, 0, PI, 0.0, false, false, [400.0, 400.0], &sea);
            widest = widest.max((v.pos[0] - start[0]).abs());
        }
        assert!(wrap(v.yaw - PI).abs() < 0.05 && widest > 150.0, "about, by a wide circle: yaw {} width {widest}", v.yaw);
    }
}
