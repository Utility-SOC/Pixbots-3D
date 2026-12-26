//! Companion drones: small automated units that follow the player's bot, pick the nearest enemy and shoot it (or, for the Chinook, mend the bot).
//! The six kinds are the six silhouettes of Pixbots-G's drones (quad-rotor, hover orb, spider, flyer, recon plane, Chinook), each with its own flight and job.
//!
//! The drone layer is **off unless drones are set** (`World::set_drones`): nothing here runs, is hashed or is sent in a snapshot for a game without drones,
//! so the default sim hash is unchanged. A drone's step is a pure function of its own state, the owner's position and the enemies' positions (no random
//! numbers: its orbit and loiter come from its own phase), so it replays exactly.
//!
//! A downed drone (its hit points gone) lies out for `RESPAWN_SECONDS`, then returns whole beside its owner; a new wave brings every drone back at once.

use pixbots_dmath::Det as _;
pub const DT: f32 = 1.0 / 60.0;
/// Seconds a destroyed drone is gone before it respawns.
pub const RESPAWN_SECONDS: f32 = 20.0;
/// Radians per second of the orbit and loiter phase.
const PHASE_RATE: f32 = 1.2;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[repr(u8)]
pub enum DroneKind {
    /// Four rotors: the all-rounder, quick and light, circles its target.
    QuadRotor = 0,
    /// A hovering orb: slow and tough, fires heavy slow shots from close in.
    HoverOrb = 1,
    /// A spider: crawls on the ground, fast and close, a rapid stream of small shots.
    Spider = 2,
    /// A flyer: fast, wide strafing circles, quick medium shots.
    Flyer = 3,
    /// A recon plane: loiters high in a slow figure eight over the owner and picks off targets from far away with weak long shots.
    Recon = 4,
    /// A Chinook: a heavy twin-rotor that never fires and instead mends its owner's bot.
    Chinook = 5,
}

/// What a kind is: all numbers in metres, seconds and hit points.
#[derive(Clone, Copy, Debug)]
pub struct DroneStats {
    pub hp: f32,
    pub speed: f32,
    /// Height above the table while flying (a spider walks at 3).
    pub altitude: f32,
    /// How far from its target it circles, and how far from its owner it may stray.
    pub orbit: f32,
    pub leash: f32,
    /// How far from its owner it looks for enemies, and how far its shot reaches.
    pub search: f32,
    /// Seconds between shots (0 = never fires), damage and speed of a shot.
    pub interval: f32,
    pub damage: f32,
    pub shot_speed: f32,
    /// Hit points mended per pulse and seconds between pulses (0 = never mends).
    pub heal: f32,
    pub heal_every: f32,
    /// Hit-test radius (a sphere) for enemy shots.
    pub radius: f32,
}

impl DroneKind {
    pub const ALL: [DroneKind; 6] = [DroneKind::QuadRotor, DroneKind::HoverOrb, DroneKind::Spider, DroneKind::Flyer, DroneKind::Recon, DroneKind::Chinook];

    pub fn from_index(i: usize) -> DroneKind {
        Self::ALL[i % Self::ALL.len()]
    }

    pub fn id(self) -> &'static str {
        ["quad", "orb", "spider", "flyer", "recon", "chinook"][self as usize]
    }

    pub fn name(self) -> &'static str {
        ["QUAD-ROTOR", "HOVER ORB", "SPIDER", "FLYER", "RECON PLANE", "CHINOOK"][self as usize]
    }

    /// `quad`, `orb`, `spider`, `flyer`, `recon`, `chinook` (or an index 0..5).
    pub fn parse(s: &str) -> Option<DroneKind> {
        let s = s.trim().to_ascii_lowercase();
        Self::ALL.iter().copied().find(|k| k.id() == s).or_else(|| s.parse::<usize>().ok().filter(|i| *i < 6).map(Self::from_index))
    }

    /// A comma list (`quad,recon,chinook`; `all` is one of each). Unknown names are skipped.
    pub fn parse_list(s: &str) -> Vec<DroneKind> {
        if s.trim().eq_ignore_ascii_case("all") {
            return Self::ALL.to_vec();
        }
        s.split(',').filter_map(Self::parse).collect()
    }

    pub fn stats(self) -> DroneStats {
        match self {
            DroneKind::QuadRotor => DroneStats {
                hp: 90.0,
                speed: 120.0,
                altitude: 26.0,
                orbit: 55.0,
                leash: 120.0,
                search: 300.0,
                interval: 0.5,
                damage: 30.0,
                shot_speed: 300.0,
                heal: 0.0,
                heal_every: 0.0,
                radius: 5.0,
            },
            DroneKind::HoverOrb => DroneStats {
                hp: 160.0,
                speed: 70.0,
                altitude: 20.0,
                orbit: 35.0,
                leash: 90.0,
                search: 220.0,
                interval: 1.0,
                damage: 55.0,
                shot_speed: 220.0,
                heal: 0.0,
                heal_every: 0.0,
                radius: 6.0,
            },
            DroneKind::Spider => DroneStats {
                hp: 110.0,
                speed: 150.0,
                altitude: 3.0,
                orbit: 28.0,
                leash: 100.0,
                search: 170.0,
                interval: 0.22,
                damage: 14.0,
                shot_speed: 320.0,
                heal: 0.0,
                heal_every: 0.0,
                radius: 4.5,
            },
            DroneKind::Flyer => DroneStats {
                hp: 70.0,
                speed: 210.0,
                altitude: 38.0,
                orbit: 85.0,
                leash: 170.0,
                search: 320.0,
                interval: 0.35,
                damage: 22.0,
                shot_speed: 340.0,
                heal: 0.0,
                heal_every: 0.0,
                radius: 5.0,
            },
            DroneKind::Recon => DroneStats {
                hp: 60.0,
                speed: 90.0,
                altitude: 75.0,
                orbit: 120.0,
                leash: 220.0,
                search: 560.0,
                interval: 1.4,
                damage: 18.0,
                shot_speed: 420.0,
                heal: 0.0,
                heal_every: 0.0,
                radius: 5.0,
            },
            DroneKind::Chinook => DroneStats {
                hp: 240.0,
                speed: 60.0,
                altitude: 34.0,
                orbit: 40.0,
                leash: 70.0,
                search: 0.0,
                interval: 0.0,
                damage: 0.0,
                shot_speed: 0.0,
                heal: 14.0,
                heal_every: 1.0,
                radius: 8.0,
            },
        }
    }
}

/// What a drone's own hex field makes of its gun (see `pixbots_build::bay`): damage and rate of its shot, the projectile and the packet's element.
/// A damage of 0 is an unarmed drone (the weapon mount was taken out or gets no energy).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DroneShot {
    pub damage: f32,
    pub interval: f32,
    pub kind: crate::weapons::WeaponKind,
    pub elem: u8,
    pub mix: [u8; crate::projectile::SYNERGIES],
}

/// What the flock has been told to do (three states, one key cycles them).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Order {
    /// Fly with the owner and fight what comes near it (the plain behaviour).
    #[default]
    Follow,
    /// Hold the spot (x, z) where the order was given and fight what comes near it, however far the owner goes.
    Guard([f32; 2]),
    /// Go after the nearest enemy anywhere, up to two and a half times the usual search and leash.
    Attack,
}

impl Order {
    /// Follow -> Guard here -> Attack -> Follow.
    pub fn next(self, here: [f32; 3]) -> Order {
        match self {
            Order::Follow => Order::Guard([here[0], here[2]]),
            Order::Guard(_) => Order::Attack,
            Order::Attack => Order::Follow,
        }
    }
    pub fn index(self) -> u8 {
        match self {
            Order::Follow => 0,
            Order::Guard(_) => 1,
            Order::Attack => 2,
        }
    }
    pub fn label(self) -> &'static str {
        ["FOLLOW", "GUARD", "ATTACK"][self.index() as usize]
    }
}

/// How much farther an attacking drone looks and strays.
pub const ATTACK_REACH: f32 = 2.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drone {
    pub kind: DroneKind,
    pub pos: [f32; 3],
    /// Heading (radians, 0 = -Z) for drawing: where it is travelling or looking.
    pub yaw: f32,
    pub hp: f32,
    /// Seconds until the next shot (or pulse, for a Chinook).
    pub cd: f32,
    /// Orbit and loiter phase; each drone starts at its own phase so a flock does not stack.
    pub phase: f32,
    /// Seconds a downed drone has left before it respawns (0 = flying).
    pub down: f32,
    /// How strong its bay makes it: scales hit points, shot damage and healing (1 = the plain stats).
    pub power: f32,
    /// Its gun from its own hex field; `None` = the kind's plain stats (the `--drones` flag).
    pub shot: Option<DroneShot>,
}

/// What a drone did this tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Act {
    /// A shot: from where, and the unit direction.
    pub fire: Option<([f32; 3], [f32; 3])>,
    /// Hit points to mend on the owner.
    pub heal: f32,
}

fn dist_xz(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

impl Drone {
    /// A drone flying beside `owner`, the `n`th of its flock.
    pub fn new(kind: DroneKind, owner: [f32; 3], n: usize) -> Drone {
        let phase = n as f32 * 2.4;
        let st = kind.stats();
        let (s, c) = phase.dsin_cos();
        Drone {
            kind,
            pos: [owner[0] + s * 18.0, st.altitude, owner[2] + c * 18.0],
            yaw: 0.0,
            hp: st.hp,
            cd: 0.5 + 0.1 * n as f32,
            phase,
            down: 0.0,
            power: 1.0,
            shot: None,
        }
    }

    /// The same drone with its bay's strength (clamped to 0.5..4).
    pub fn with_power(mut self, power: f32) -> Drone {
        self.power = power.clamp(0.5, 4.0);
        self.hp = self.max_hp();
        self
    }

    /// The same drone armed with the gun its hex field makes.
    pub fn with_shot(mut self, shot: Option<DroneShot>) -> Drone {
        self.shot = shot;
        self
    }

    pub fn max_hp(&self) -> f32 {
        self.kind.stats().hp * self.power
    }

    pub fn alive(&self) -> bool {
        self.down <= 0.0
    }

    /// Back to full health beside the owner (a new wave, or the respawn timer running out).
    pub fn restore(&mut self, owner: [f32; 3]) {
        let st = self.kind.stats();
        let (s, c) = self.phase.dsin_cos();
        self.pos = [owner[0] + s * 18.0, st.altitude, owner[2] + c * 18.0];
        self.hp = st.hp * self.power;
        self.down = 0.0;
    }

    /// Damage from an enemy shot; the drone is downed when its hit points run out. Returns true if this knocked it down.
    pub fn hurt(&mut self, amount: f32) -> bool {
        if !self.alive() {
            return false;
        }
        self.hp -= amount;
        if self.hp <= 0.0 {
            self.hp = 0.0;
            self.down = RESPAWN_SECONDS;
            return true;
        }
        false
    }

    /// One tick. `owner` is the owner's position (None while the owner is dead: the drone hovers), `enemies` the living enemies' positions.
    pub fn step(&mut self, owner: Option<[f32; 3]>, enemies: &[[f32; 3]]) -> Act {
        self.step_ordered(owner, enemies, Order::Follow)
    }

    /// One tick under an order. `Follow` is the plain `step`.
    pub fn step_ordered(&mut self, owner: Option<[f32; 3]>, enemies: &[[f32; 3]], order: Order) -> Act {
        let mut act = Act::default();
        if !self.alive() {
            self.down -= DT;
            if self.down <= 0.0 {
                self.down = 0.0;
                if let Some(o) = owner {
                    self.restore(o);
                } else {
                    self.down = DT; // wait for an owner to come back to
                }
            }
            return act;
        }
        let Some(owner) = owner else { return act };
        let st = self.kind.stats();
        self.phase += PHASE_RATE * DT;
        self.cd = (self.cd - DT).max(0.0);
        let real_owner = owner;
        // what it flies round and defends: the owner, or the spot it was told to hold
        let owner = match order {
            Order::Guard(p) => [p[0], owner[1], p[1]],
            _ => owner,
        };
        let reach = if order == Order::Attack { ATTACK_REACH } else { 1.0 };

        // the nearest enemy within the search range of the anchor (an attacker looks from where it is, and farther)
        let mut target: Option<[f32; 3]> = None;
        let mut best = st.search * reach;
        let interval = if st.interval > 0.0 { self.shot.map_or(st.interval, |s| s.interval) } else { 0.0 };
        let armed = self.shot.map_or(true, |s| s.damage > 0.0);
        if interval > 0.0 && armed {
            for e in enemies {
                let d = if order == Order::Attack { dist_xz(self.pos, *e) } else { dist_xz(owner, *e) };
                if d < best {
                    best = d;
                    target = Some(*e);
                }
            }
        }

        // where it wants to be
        let (s, c) = self.phase.dsin_cos();
        let mut want = match (self.kind, target) {
            (DroneKind::Recon, _) => {
                // a languid figure eight over the owner: x = sin t, z = sin 2t
                let r = st.orbit * 0.6;
                [owner[0] + (self.phase * 0.35).dsin() * r, 0.0, owner[2] + (self.phase * 0.7).dsin() * r * 0.5]
            }
            (_, Some(t)) => [t[0] + s * st.orbit, 0.0, t[2] + c * st.orbit],
            (DroneKind::Chinook, None) => [owner[0] + s * st.orbit * 0.5, 0.0, owner[2] + c * st.orbit * 0.5],
            (_, None) => [owner[0] + s * 26.0, 0.0, owner[2] + c * 26.0],
        };
        // never stray past the leash
        let (dx, dz) = (want[0] - owner[0], want[2] - owner[2]);
        let off = (dx * dx + dz * dz).sqrt();
        if off > st.leash * reach {
            want[0] = owner[0] + dx / off * st.leash * reach;
            want[2] = owner[2] + dz / off * st.leash * reach;
        }
        // fly there: speed-limited, easing in near the point
        let (mx, mz) = (want[0] - self.pos[0], want[2] - self.pos[2]);
        let dist = (mx * mx + mz * mz).sqrt();
        if dist > 0.01 {
            let v = st.speed.min(dist * 3.0);
            self.pos[0] += mx / dist * v * DT;
            self.pos[2] += mz / dist * v * DT;
            if v > 4.0 {
                self.yaw = mx.datan2(-mz);
            }
        }
        let bob = if self.kind == DroneKind::Spider { 0.0 } else { (self.phase * 2.3).dsin() * 1.2 };
        let alt = st.altitude + bob;
        self.pos[1] += (alt - self.pos[1]).clamp(-40.0 * DT, 40.0 * DT);

        if let Some(t) = target {
            // face what it is shooting
            self.yaw = (t[0] - self.pos[0]).datan2(-(t[2] - self.pos[2]));
            if self.cd <= 0.0 {
                let aim = [t[0], t[1] + 8.0, t[2]];
                let d = [aim[0] - self.pos[0], aim[1] - self.pos[1], aim[2] - self.pos[2]];
                let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                if len > 1.0 && len <= st.search * reach + 40.0 {
                    act.fire = Some((self.pos, [d[0] / len, d[1] / len, d[2] / len]));
                    self.cd = interval;
                }
            }
        }
        if st.heal > 0.0 && self.cd <= 0.0 && dist_xz(self.pos, real_owner) < 90.0 {
            act.heal = st.heal * self.power;
            self.cd = st.heal_every;
        }
        act
    }
}

/// Where the segment p0 -> p1 first enters a sphere (centre, radius), as a fraction of the segment.
pub fn segment_sphere(p0: [f32; 3], p1: [f32; 3], c: [f32; 3], r: f32) -> Option<f32> {
    let d = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
    let f = [p0[0] - c[0], p0[1] - c[1], p0[2] - c[2]];
    let a = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    let cc = f[0] * f[0] + f[1] * f[1] + f[2] * f[2] - r * r;
    if cc <= 0.0 {
        return Some(0.0);
    }
    if a < 1e-9 {
        return None;
    }
    let b = 2.0 * (f[0] * d[0] + f[1] * d[1] + f[2] * d[2]);
    let disc = b * b - 4.0 * a * cc;
    if disc < 0.0 {
        return None;
    }
    let t = (-b - disc.sqrt()) / (2.0 * a);
    (0.0..=1.0).contains(&t).then_some(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    const OWNER: [f32; 3] = [0.0, 0.0, 0.0];

    fn run(d: &mut Drone, owner: Option<[f32; 3]>, enemies: &[[f32; 3]], secs: f32) -> (u32, f32) {
        let (mut shots, mut healed) = (0, 0.0);
        for _ in 0..(secs / DT) as usize {
            let a = d.step(owner, enemies);
            shots += a.fire.is_some() as u32;
            healed += a.heal;
        }
        (shots, healed)
    }

    #[test]
    fn there_are_six_kinds_with_names_and_sane_stats() {
        assert_eq!(DroneKind::ALL.len(), 6);
        for (i, k) in DroneKind::ALL.iter().enumerate() {
            assert_eq!(*k as usize, i);
            assert_eq!(DroneKind::parse(k.id()), Some(*k));
            let s = k.stats();
            assert!(s.hp > 0.0 && s.speed > 0.0 && s.radius > 0.0 && s.leash > s.orbit * 0.5);
            assert!((s.interval > 0.0) != (s.heal > 0.0), "{:?} either fires or mends", k);
        }
        assert_eq!(DroneKind::parse_list("quad, recon,nonsense,chinook"), vec![DroneKind::QuadRotor, DroneKind::Recon, DroneKind::Chinook]);
        assert_eq!(DroneKind::parse_list("all").len(), 6);
    }

    #[test]
    fn a_drone_with_no_enemy_keeps_company_with_its_owner_at_its_own_height() {
        for k in DroneKind::ALL {
            let mut d = Drone::new(k, OWNER, 0);
            run(&mut d, Some(OWNER), &[], 8.0);
            let st = k.stats();
            assert!(dist_xz(d.pos, OWNER) <= st.leash + 1.0, "{k:?} stays on its leash: {}", dist_xz(d.pos, OWNER));
            assert!((d.pos[1] - st.altitude).abs() < 3.0, "{k:?} flies at {}", d.pos[1]);
        }
    }

    #[test]
    fn shooters_fire_at_the_nearest_enemy_in_range_and_ignore_the_far_one() {
        let near = [80.0, 0.0, 0.0];
        let far = [1500.0, 0.0, 0.0];
        for k in [DroneKind::QuadRotor, DroneKind::HoverOrb, DroneKind::Spider, DroneKind::Flyer, DroneKind::Recon] {
            let mut d = Drone::new(k, OWNER, 0);
            let (shots, _) = run(&mut d, Some(OWNER), &[far], 4.0);
            assert_eq!(shots, 0, "{k:?} sees nothing out of range");
            let (shots, _) = run(&mut d, Some(OWNER), &[far, near], 4.0);
            let want = (4.0 / k.stats().interval) as u32;
            assert!(shots >= want / 2 && shots <= want + 2, "{k:?}: {shots} shots in 4 s at one per {}", k.stats().interval);
            let (from, dir) = (0..600).find_map(|_| d.step(Some(OWNER), &[far, near]).fire).expect("it keeps firing");
            // the shot's line passes through the near enemy (it circles its target, so it can fire from any side)
            let to = [near[0] - from[0], near[1] + 8.0 - from[1], near[2] - from[2]];
            let along = to[0] * dir[0] + to[1] * dir[1] + to[2] * dir[2];
            let miss = ((to[0] - dir[0] * along).powi(2) + (to[1] - dir[1] * along).powi(2) + (to[2] - dir[2] * along).powi(2)).sqrt();
            assert!(along > 0.0 && miss < 1.0, "{k:?} aims at the near enemy: along {along}, miss {miss}");
        }
    }

    #[test]
    fn a_recon_plane_reaches_further_than_a_spider() {
        let t = [300.0, 0.0, 0.0];
        let mut recon = Drone::new(DroneKind::Recon, OWNER, 0);
        let mut spider = Drone::new(DroneKind::Spider, OWNER, 0);
        assert!(run(&mut recon, Some(OWNER), &[t], 5.0).0 > 0);
        assert_eq!(run(&mut spider, Some(OWNER), &[t], 5.0).0, 0);
    }

    #[test]
    fn the_recon_plane_loiters_in_a_figure_eight() {
        let mut d = Drone::new(DroneKind::Recon, OWNER, 0);
        let (mut lo_x, mut hi_x, mut lo_z, mut hi_z) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        for _ in 0..(40.0 / DT) as usize {
            d.step(Some(OWNER), &[]);
            lo_x = lo_x.min(d.pos[0]);
            hi_x = hi_x.max(d.pos[0]);
            lo_z = lo_z.min(d.pos[2]);
            hi_z = hi_z.max(d.pos[2]);
        }
        assert!(hi_x - lo_x > 60.0 && hi_z - lo_z > 20.0, "it sweeps a wide, flat figure: {} by {}", hi_x - lo_x, hi_z - lo_z);
        assert!(hi_x - lo_x > hi_z - lo_z, "wider than it is deep");
    }

    #[test]
    fn the_chinook_never_fires_and_mends_on_a_beat() {
        let mut d = Drone::new(DroneKind::Chinook, OWNER, 0);
        let (shots, healed) = run(&mut d, Some(OWNER), &[[60.0, 0.0, 0.0]], 10.0);
        assert_eq!(shots, 0);
        assert!(healed >= 9.0 * 14.0 && healed <= 11.0 * 14.0, "about a pulse a second: {healed}");
    }

    #[test]
    fn a_downed_drone_lies_out_then_returns_whole_beside_its_owner() {
        let mut d = Drone::new(DroneKind::QuadRotor, OWNER, 0);
        assert!(!d.hurt(40.0) && d.alive());
        assert!(d.hurt(100.0), "this one downs it");
        assert!(!d.alive() && !d.hurt(10.0), "a downed drone cannot be hurt again");
        let before = d.pos;
        run(&mut d, Some(OWNER), &[[50.0, 0.0, 0.0]], RESPAWN_SECONDS - 1.0);
        assert!(!d.alive() && d.pos == before, "it stays put while down");
        let (shots, _) = run(&mut d, Some(OWNER), &[[50.0, 0.0, 0.0]], 3.0);
        assert!(d.alive() && d.hp == DroneKind::QuadRotor.stats().hp, "back whole");
        assert!(shots > 0, "back in the fight");
    }

    #[test]
    fn with_no_owner_a_drone_hovers_and_waits() {
        let mut d = Drone::new(DroneKind::Flyer, OWNER, 1);
        let p = d.pos;
        assert_eq!(run(&mut d, None, &[[10.0, 0.0, 0.0]], 2.0), (0, 0.0));
        assert_eq!(d.pos, p);
    }

    #[test]
    fn the_step_is_deterministic() {
        let enemies = [[90.0, 0.0, 40.0], [-60.0, 0.0, 10.0]];
        let go = || {
            let mut d = Drone::new(DroneKind::Flyer, OWNER, 2);
            let mut shots = Vec::new();
            for _ in 0..600 {
                shots.push(d.step(Some(OWNER), &enemies));
            }
            (d, shots)
        };
        assert_eq!(go(), go());
    }

    #[test]
    fn a_segment_meets_a_sphere_where_it_should() {
        let c = [10.0, 0.0, 0.0];
        let t = segment_sphere([0.0, 0.0, 0.0], [20.0, 0.0, 0.0], c, 2.0).unwrap();
        assert!((t - 0.4).abs() < 1e-4, "{t}");
        assert!(segment_sphere([0.0, 5.0, 0.0], [20.0, 5.0, 0.0], c, 2.0).is_none());
        assert!(segment_sphere([0.0, 0.0, 0.0], [5.0, 0.0, 0.0], c, 2.0).is_none(), "stops short");
        assert_eq!(segment_sphere([10.5, 0.0, 0.0], [20.0, 0.0, 0.0], c, 2.0), Some(0.0), "starts inside");
    }

    #[test]
    fn power_scales_hit_points_damage_and_healing_and_a_respawn_keeps_it() {
        let owner = [0.0, 0.0, 0.0];
        let mut d = Drone::new(DroneKind::HoverOrb, owner, 0).with_power(2.0);
        assert_eq!(d.hp, DroneKind::HoverOrb.stats().hp * 2.0);
        assert!(!d.hurt(DroneKind::HoverOrb.stats().hp * 1.5), "twice the hit points");
        d.hurt(1000.0);
        d.down = 0.01;
        d.step(Some(owner), &[]);
        assert_eq!(d.hp, DroneKind::HoverOrb.stats().hp * 2.0, "back at its strong full health");
        let mut c = Drone::new(DroneKind::Chinook, owner, 0).with_power(2.0);
        c.cd = 0.0;
        assert_eq!(c.step(Some(owner), &[]).heal, DroneKind::Chinook.stats().heal * 2.0);
        assert_eq!(Drone::new(DroneKind::Spider, owner, 0).with_power(99.0).power, 4.0, "clamped");
    }

    #[test]
    fn the_order_cycles_follow_guard_attack_and_back() {
        let here = [10.0, 0.0, 20.0];
        let g = Order::Follow.next(here);
        assert_eq!(g, Order::Guard([10.0, 20.0]));
        assert_eq!(g.next(here), Order::Attack);
        assert_eq!(Order::Attack.next(here), Order::Follow);
        assert_eq!([Order::Follow, g, Order::Attack].map(|o| o.index()), [0, 1, 2]);
    }

    #[test]
    fn an_attacking_drone_goes_for_an_enemy_out_of_the_usual_reach_a_following_one_does_not_and_a_guard_stays_put() {
        let kind = DroneKind::from_index(0);
        let st = kind.stats();
        let owner = [0.0, 0.0, 0.0];
        let far_enemy = [[st.search * 1.8, 0.0, 0.0]];
        let fires = |order: Order| {
            let mut d = Drone::new(kind, owner, 0);
            (0..600).any(|_| d.step_ordered(Some(owner), &far_enemy, order).fire.is_some())
        };
        assert!(!fires(Order::Follow), "out of reach while following");
        assert!(fires(Order::Attack), "an attacker looks farther");
        // a guard holds its spot while the owner walks away
        let mut d = Drone::new(kind, owner, 0);
        let guard = Order::Guard([0.0, 0.0]);
        let mut o = owner;
        for _ in 0..900 {
            o[0] += 1.0;
            d.step_ordered(Some(o), &[], guard);
        }
        assert!(
            dist_xz(d.pos, [0.0, 0.0, 0.0]) < st.leash + 30.0,
            "still at its post, {} m from it with the owner {} m away",
            dist_xz(d.pos, [0.0, 0.0, 0.0]),
            o[0]
        );
        let mut f = Drone::new(kind, owner, 0);
        let mut o = owner;
        for _ in 0..900 {
            o[0] += 1.0;
            f.step_ordered(Some(o), &[], Order::Follow);
        }
        assert!(dist_xz(f.pos, owner) > 300.0, "a follower went along");
    }
}
