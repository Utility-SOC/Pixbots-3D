//! How a packet's elements bend its shot in flight (ported from G's `flight.rs` and `Projectile._calculate_stats`, scaled to this game's metres).
//!
//! Each effect scales with that element's share of the packet (`mix`, 0..=255 per synergy):
//! - **Vampiric** homes: it turns toward the nearest enemy in reach (`8 x share` per second; a kinetic and vampiric mix looks for the *furthest* one and
//!   passes through bots on the way).
//! - **Pierce** is the velocity stat: faster, and it passes through up to `4 x share` bots.
//! - **Ice** is heavy: slower, and it turns `1 + 3 x share` times harder.
//! - **Fire** drags: the shot slows as it flies (pierce and kinetic cancel it).
//! - **Poison** lobs: it falls as it goes, like a mortar.
//! - **Vortex** swirls: it wobbles from side to side.
//! - **Kinetic** is the straightener: it damps the poison lob and the vortex swirl.
//!
//! Not ported: lightning's blink hops and zig-zag (the zig-zag is only a visual in G) and poison mines.
//! Pure functions of the shot, so the sim stays deterministic.

use pixbots_dmath::Det as _;
use crate::projectile::SYNERGIES;

pub const FIRE: usize = 1;
pub const ICE: usize = 2;
pub const VORTEX: usize = 4;
pub const POISON: usize = 5;
pub const KINETIC: usize = 7;
pub const PIERCE: usize = 8;
pub const VAMPIRIC: usize = 9;

/// A shot with less than this share of vampiric does not home (G: 5%).
pub const HOMING_MIN: f32 = 0.05;
/// How far a homing shot looks for a target: this plus `HOMING_PER` x its vampiric share (metres).
pub const HOMING_BASE: f32 = 220.0;
pub const HOMING_PER: f32 = 160.0;
/// Turn rate at full vampiric (radians-ish per second, as G's lerp factor).
pub const TURN_RATE: f32 = 8.0;
/// A full-pierce shot flies this much faster than a plain one.
pub const PIERCE_SPEED: f32 = 1.0;
/// A full-ice shot flies this much slower.
pub const ICE_SLOW: f32 = 0.4;
/// Fire drag at full fire, as a share of the launch speed lost per second (G: 800 of 500).
pub const FIRE_DRAG: f32 = 1.6;
/// A dragged shot never slows below this share of its kind's speed.
pub const DRAG_FLOOR: f32 = 0.1;
/// Poison's fall (m/s gained per second at full poison) and the vortex swirl's side speed (m/s) and rate (rad/s).
pub const POISON_FALL: f32 = 200.0;
pub const SWIRL_SPEED: f32 = 125.0;
pub const SWIRL_RATE: f32 = 6.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shares {
    pub fire: f32,
    pub ice: f32,
    pub vortex: f32,
    pub poison: f32,
    pub kinetic: f32,
    pub pierce: f32,
    pub vampiric: f32,
}

pub fn shares(mix: &[u8; SYNERGIES]) -> Shares {
    let f = |k: usize| mix[k] as f32 / 255.0;
    Shares { fire: f(FIRE), ice: f(ICE), vortex: f(VORTEX), poison: f(POISON), kinetic: f(KINETIC), pierce: f(PIERCE), vampiric: f(VAMPIRIC) }
}

impl Shares {
    /// Does anything here change how the shot flies? (False for every classic weapon, so they cost nothing.)
    pub fn any(&self) -> bool {
        self.fire > 0.0 || self.ice > 0.0 || self.vortex > 0.0 || self.poison > 0.0 || self.pierce > 0.0 || self.vampiric >= HOMING_MIN
    }
    pub fn homes(&self) -> bool {
        self.vampiric >= HOMING_MIN
    }
    /// Seeks the furthest target (and goes through bots) when kinetic joins vampiric.
    pub fn hunts_far(&self) -> bool {
        self.kinetic > 0.0 && self.vampiric >= HOMING_MIN
    }
}

/// Speed at launch, as a multiple of the weapon kind's own.
pub fn launch_speed(s: &Shares) -> f32 {
    (1.0 + PIERCE_SPEED * s.pierce) * (1.0 - ICE_SLOW * s.ice)
}

/// Flight time at launch: a faster shot lives shorter so its range stays inside the view.
pub fn launch_ttl(base: f32, s: &Shares) -> f32 {
    base / (1.0 + PIERCE_SPEED * s.pierce)
}

/// How many bots a shot passes through before it stops.
pub fn pierce_passes(s: &Shares) -> u8 {
    ((4.0 * s.pierce) as u8).max(if s.hunts_far() { 2 } else { 0 })
}

pub fn homing_range(s: &Shares) -> f32 {
    HOMING_BASE + HOMING_PER * s.vampiric
}

fn norm(v: [f32; 3]) -> ([f32; 3], f32) {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if l < 1e-6 {
        ([0.0; 3], 0.0)
    } else {
        ([v[0] / l, v[1] / l, v[2] / l], l)
    }
}

/// One tick of steering and drag: the new velocity. `to_target` is the vector to what it homes on (None when nothing is in reach), `kind_speed` the
/// weapon kind's own speed (the drag floor).
pub fn steer(vel: [f32; 3], to_target: Option<[f32; 3]>, s: &Shares, kind_speed: f32, dt: f32) -> [f32; 3] {
    let (mut dir, mut speed) = norm(vel);
    if speed == 0.0 {
        return vel;
    }
    if let (true, Some(t)) = (s.homes(), to_target) {
        let (want, _) = norm(t);
        let sharp = 1.0 + 3.0 * s.kinetic;
        let k = (TURN_RATE * s.vampiric * sharp / (1.0 + 3.0 * s.ice) * dt).min(1.0);
        let (d, _) = norm([dir[0] + (want[0] - dir[0]) * k, dir[1] + (want[1] - dir[1]) * k, dir[2] + (want[2] - dir[2]) * k]);
        if d != [0.0; 3] {
            dir = d;
        }
    }
    if s.fire > 0.0 {
        let drag = (FIRE_DRAG * s.fire * (1.0 - s.pierce) - s.kinetic).max(0.0) * kind_speed;
        speed = (speed - drag * dt).max(DRAG_FLOOR * kind_speed).min(speed);
    }
    [dir[0] * speed, dir[1] * speed, dir[2] * speed]
}

/// The sideways and downward push poison and vortex add on top of the shot's own velocity, `age` seconds after launch.
pub fn push(vel: [f32; 3], s: &Shares, age: f32) -> [f32; 3] {
    let straight = (1.0 - s.kinetic).clamp(0.0, 1.0);
    let mut out = [0.0f32; 3];
    if s.poison > 0.0 {
        out[1] -= POISON_FALL * s.poison * age * straight;
    }
    if s.vortex > 0.0 {
        let (h, _) = norm([vel[0], 0.0, vel[2]]);
        let side = SWIRL_SPEED * s.vortex * straight * (age * SWIRL_RATE).dcos();
        out[0] += -h[2] * side;
        out[2] += h[0] * side;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mix(k: usize, v: u8) -> [u8; SYNERGIES] {
        let mut m = [0; SYNERGIES];
        m[k] = v;
        m
    }
    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn a_classic_or_plain_kinetic_shot_is_not_bent() {
        assert!(!shares(&[0; SYNERGIES]).any());
        assert!(!shares(&mix(KINETIC, 255)).any());
        assert!(!shares(&mix(0, 255)).any());
    }

    #[test]
    fn a_vampiric_shot_turns_toward_its_target_and_keeps_its_speed() {
        let s = shares(&mix(VAMPIRIC, 255));
        let v = steer([100.0, 0.0, 0.0], Some([0.0, 0.0, 50.0]), &s, 100.0, DT);
        assert!(v[2] > 5.0 && v[0] < 100.0, "turned {v:?}");
        assert!(((v[0] * v[0] + v[2] * v[2]).sqrt() - 100.0).abs() < 0.01, "speed kept");
        let mut w = [100.0, 0.0, 0.0];
        for _ in 0..90 {
            w = steer(w, Some([0.0, 0.0, 50.0]), &s, 100.0, DT);
        }
        assert!(w[2] > 99.0, "after a second and a half it flies at the target: {w:?}");
        assert_eq!(steer([100.0, 0.0, 0.0], None, &s, 100.0, DT), [100.0, 0.0, 0.0], "nothing to chase: straight");
    }

    #[test]
    fn ice_turns_slower_and_flies_slower_and_pierce_is_fast_with_passes() {
        let vamp = steer([100.0, 0.0, 0.0], Some([0.0, 0.0, 1.0]), &shares(&mix(VAMPIRIC, 255)), 100.0, DT)[2];
        let mut both = mix(VAMPIRIC, 200);
        both[ICE] = 255;
        let icy = steer([100.0, 0.0, 0.0], Some([0.0, 0.0, 1.0]), &shares(&both), 100.0, DT)[2];
        assert!(icy < vamp * 0.5, "{icy} vs {vamp}");
        assert!(launch_speed(&shares(&mix(ICE, 255))) < 0.7);
        let p = shares(&mix(PIERCE, 255));
        assert!(launch_speed(&p) > 1.9 && pierce_passes(&p) == 4 && launch_ttl(2.0, &p) < 1.1);
        assert_eq!(pierce_passes(&shares(&mix(PIERCE, 0))), 0);
        let mut kv = mix(VAMPIRIC, 128);
        kv[KINETIC] = 127;
        assert!(shares(&kv).hunts_far() && pierce_passes(&shares(&kv)) >= 2, "kinetic and vampiric go through");
    }

    #[test]
    fn fire_drags_to_a_floor_and_kinetic_or_pierce_cancel_it() {
        let run = |m: [u8; SYNERGIES]| {
            let s = shares(&m);
            let mut v = [100.0, 0.0, 0.0];
            for _ in 0..600 {
                v = steer(v, None, &s, 100.0, DT);
            }
            v[0]
        };
        assert!((run(mix(FIRE, 255)) - DRAG_FLOOR * 100.0).abs() < 0.01, "stops at the floor");
        let mut k = mix(FIRE, 80);
        k[KINETIC] = 175;
        assert_eq!(run(k), 100.0, "kinetic cancels it");
        assert!(run(mix(FIRE, 128)) < 100.0);
    }

    #[test]
    fn poison_falls_vortex_swirls_and_kinetic_straightens_both() {
        let v = [100.0, 0.0, 0.0];
        assert!(push(v, &shares(&mix(POISON, 255)), 1.0)[1] < -100.0);
        let w = push(v, &shares(&mix(VORTEX, 255)), 0.0);
        assert!(w[2] > 100.0 && w[1] == 0.0, "sideways at the start of the wobble: {w:?}");
        let mut straight = mix(POISON, 128);
        straight[KINETIC] = 127;
        assert!(push(v, &shares(&straight), 1.0)[1] > -60.0, "straightened: half the fall of the same poison alone");
        assert_eq!(push(v, &shares(&[0; SYNERGIES]), 3.0), [0.0; 3]);
    }
}
