//! Dummy projectiles (v0): enough to feel shooting. Fixed-capacity pool, swept-segment hit tests each tick against the ground and
//! the table's pillars, no recoil on the shooter (zero kickback is a design rule). Real weapons (from the hex framework, element
//! blending, damage) come later; this only proves the loop: fire, travel, impact.

pub const SHOT_SPEED: f32 = 320.0; // m/s
pub const SHOT_TTL: f32 = 2.2; // s
pub const MAX_SHOTS: usize = 512;
/// How many synergies a packet can carry (G's ten plus nuclear): the length of a shot's composition.
pub const SYNERGIES: usize = 11;
/// How far a shot can travel before it expires (the weapon's maximum range, about 704 m): shots converge here when nothing is hit, and
/// the renderer's view distance, culling and far plane are derived from it so projectiles stay visible for their whole flight.
pub const MAX_WEAPON_RANGE: f32 = SHOT_SPEED * SHOT_TTL;

/// An enemy a homing shot can go for: a bot by its place in the list (which holds for a wave), or a vehicle by its id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prey {
    Bot(u16),
    Vehicle(u32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    pub ttl: f32,
    pub owner: u8,
    /// Weapon kind (see `WeaponKind`): 0 kinetic, 1 vortex, 2 explosive, 3 nuclear.
    pub kind: u8,
    /// Damage this shot carries (0 = the classic weapon's own number) and its element (packet shots; tints the tracer).
    pub dmg: f32,
    pub elem: u8,
    /// The packet's composition, for drawing: each synergy's share of its energy, 0..=255 (raw, fire, ice, lightning, vortex, poison, explosion, kinetic,
    /// pierce, vampiric). All zero for the classic weapons. Cosmetic: not part of the state hash.
    pub mix: [u8; SYNERGIES],
    /// How many more bots this shot may pass through before it stops (a beam's; 0 = it stops at the first). Hashed only when non-zero.
    pub pierce: u8,
    /// A missile that steers onto the nearest enemy in reach (a Missile Rack set to SEEKING). Hashed only when set.
    pub seek: bool,
    /// How far beside the middle of its target a seeking missile steers, in the target's radii, to the right of its flight (0: the middle). At
    /// `weapons::STRAY_MISS` or more it is a close miss: it flies past and does not turn round. Hashed only when it is not 0.
    pub stray: f32,
    /// Who a seeking missile goes for, once it has chosen. Hashed only when it has.
    pub prey: Option<Prey>,
    /// How much wider than usual it goes off, whatever it is made of (an AREA rack's missile: 0.5 is half as wide again). Hashed only when it is not 0.
    pub area: f32,
    /// A shot that never steers, whatever it is made of (a radial burst's shots: they go all the way round, they do not curl back onto the target). Hashed only when set.
    pub straight: bool,
    /// Elements whose status it also leaves on a hit, at half strength (a Mythic Resonator's Sync), a bit each.
    pub procs: u16,
}

/// An axis-aligned box obstacle (the scale-reference pillars on the table).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pillar {
    pub center: [f32; 3],
    pub half: [f32; 3],
}

/// Segment p0 -> p1 against a box: entry parameter t in [0, 1], or None.
pub fn segment_vs_box(p0: [f32; 3], p1: [f32; 3], b: &Pillar) -> Option<f32> {
    let (mut tmin, mut tmax) = (0.0f32, 1.0f32);
    for k in 0..3 {
        let d = p1[k] - p0[k];
        let (lo, hi) = (b.center[k] - b.half[k], b.center[k] + b.half[k]);
        if d.abs() < 1e-9 {
            if p0[k] < lo || p0[k] > hi {
                return None;
            }
        } else {
            let (mut t0, mut t1) = ((lo - p0[k]) / d, (hi - p0[k]) / d);
            if t0 > t1 {
                std::mem::swap(&mut t0, &mut t1);
            }
            tmin = tmin.max(t0);
            tmax = tmax.min(t1);
            if tmin > tmax {
                return None;
            }
        }
    }
    Some(tmin)
}

/// Distance along a ray (unit `dir`) to the first thing it hits within `max` metres: the ground or a pillar.
pub fn ray_distance(origin: [f32; 3], dir: [f32; 3], max: f32, pillars: &[Pillar]) -> Option<f32> {
    let end = [origin[0] + dir[0] * max, origin[1] + dir[1] * max, origin[2] + dir[2] * max];
    let mut best: Option<f32> = None;
    if dir[1] < -1e-6 && origin[1] > 0.0 {
        let t = (-origin[1] / dir[1]).min(max);
        if t <= max {
            best = Some(t);
        }
    }
    for b in pillars {
        if let Some(t) = segment_vs_box(origin, end, b) {
            let d = t * max;
            best = Some(best.map_or(d, |c| c.min(d)));
        }
    }
    best
}

/// Where a segment p0 -> p1 first meets the environment (ground or a pillar): parameter t in 0..=1.
pub fn env_hit(p0: [f32; 3], p1: [f32; 3], pillars: &[Pillar]) -> Option<f32> {
    let mut best: Option<f32> = None;
    if p1[1] <= 0.0 && p0[1] > 0.0 {
        best = Some(p0[1] / (p0[1] - p1[1]));
    }
    for b in pillars {
        // cheap reject: segment bounding box vs pillar footprint
        if (p0[0].min(p1[0]) > b.center[0] + b.half[0]) || (p0[0].max(p1[0]) < b.center[0] - b.half[0]) {
            continue;
        }
        if (p0[2].min(p1[2]) > b.center[2] + b.half[2]) || (p0[2].max(p1[2]) < b.center[2] - b.half[2]) {
            continue;
        }
        if let Some(t) = segment_vs_box(p0, p1, b) {
            best = Some(best.map_or(t, |c| c.min(t)));
        }
    }
    best
}

/// Advance one shot by `dt` against the environment only; returns Some(impact position) if it hit something this step.
pub fn step_shot(s: &mut Shot, dt: f32, pillars: &[Pillar]) -> Option<[f32; 3]> {
    let p0 = s.pos;
    let p1 = [p0[0] + s.vel[0] * dt, p0[1] + s.vel[1] * dt, p0[2] + s.vel[2] * dt];
    s.ttl -= dt;
    match env_hit(p0, p1, pillars) {
        Some(t) => Some([p0[0] + (p1[0] - p0[0]) * t, p0[1] + (p1[1] - p0[1]) * t, p0[2] + (p1[2] - p0[2]) * t]),
        None => {
            s.pos = p1;
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weapon_range_is_speed_times_lifetime() {
        assert!((MAX_WEAPON_RANGE - 704.0).abs() < 0.1);
    }

    #[test]
    fn a_shot_hits_the_ground() {
        let mut s = Shot {
            pos: [0.0, 2.0, 0.0],
            vel: [0.0, -300.0, 0.0],
            ttl: 2.0,
            owner: 0,
            kind: 0,
            dmg: 0.0,
            elem: 0,
            mix: [0; SYNERGIES],
            pierce: 0,
            seek: false,
            stray: 0.0,
            prey: None,
            area: 0.0,
            straight: false,
            procs: 0,
        }; // 5 m per tick, starts 2 m up
        let hit = step_shot(&mut s, 1.0 / 60.0, &[]).expect("ground hit");
        assert!(hit[1].abs() < 1e-3 && hit[0].abs() < 1e-3);
    }

    #[test]
    fn a_fast_shot_cannot_tunnel_through_a_pillar() {
        let b = Pillar { center: [0.0, 10.0, -100.0], half: [5.0, 10.0, 5.0] };
        // 320 m/s at 60 Hz moves 5.3 m a tick; start so one step straddles the 10 m deep pillar entirely
        let mut s = Shot {
            pos: [0.0, 5.0, -90.0],
            vel: [0.0, 0.0, -2000.0],
            ttl: 2.0,
            owner: 0,
            kind: 0,
            dmg: 0.0,
            elem: 0,
            mix: [0; SYNERGIES],
            pierce: 0,
            seek: false,
            stray: 0.0,
            prey: None,
            area: 0.0,
            straight: false,
            procs: 0,
        };
        let hit = step_shot(&mut s, 1.0 / 60.0, &[b]).expect("swept hit");
        assert!((hit[2] + 95.0).abs() < 1e-3, "enters the near face at z=-95, got {hit:?}");
    }

    #[test]
    fn ray_distance_finds_ground_pillar_or_nothing() {
        let b = Pillar { center: [0.0, 10.0, -100.0], half: [5.0, 10.0, 5.0] };
        assert!((ray_distance([0.0, 10.0, 0.0], [0.0, 0.0, -1.0], 900.0, &[b]).unwrap() - 95.0).abs() < 1e-3, "pillar face");
        let d = ray_distance([0.0, 10.0, 0.0], [0.0, -0.6, -0.8], 900.0, &[]).unwrap();
        assert!((d - 16.666).abs() < 0.01, "ground: {d}");
        assert!(ray_distance([0.0, 10.0, 0.0], [0.0, 0.2, -0.98], 900.0, &[b]).is_none(), "aimed at the sky");
    }

    #[test]
    fn a_miss_keeps_flying() {
        let mut s = Shot {
            pos: [50.0, 5.0, 0.0],
            vel: [0.0, 0.0, -300.0],
            ttl: 2.0,
            owner: 0,
            kind: 0,
            dmg: 0.0,
            elem: 0,
            mix: [0; SYNERGIES],
            pierce: 0,
            seek: false,
            stray: 0.0,
            prey: None,
            area: 0.0,
            straight: false,
            procs: 0,
        };
        assert!(step_shot(&mut s, 1.0 / 60.0, &crate::map::MapLayout::single().pillars()).is_none());
        assert!(s.pos[2] < 0.0 && s.ttl < 2.0);
    }
}
