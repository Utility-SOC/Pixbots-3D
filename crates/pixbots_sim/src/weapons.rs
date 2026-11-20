//! The weapon roster: four kinds with their own projectile and effect. Kinetic is the plain gun (its damage and rate come from the bot's
//! `WeaponSpec`); the rest are single heavy projectiles fired from the first working muzzle. Real weapons come from the hex framework
//! later (element ratios); this is the variety to play with until then.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum WeaponKind {
    #[default]
    Kinetic = 0,
    /// A slow gravitational orb: where it lands it leaves a vortex that drags bots in and chews at them.
    Vortex = 1,
    /// A shell that bursts on impact: damage to every cube in a radius, strongest at the centre.
    Explosive = 2,
    /// A slow warhead with a huge, devastating blast.
    Nuclear = 3,
}

pub const WEAPON_COUNT: usize = 4;

/// What a non-kinetic weapon does (kinetic reads the bot's `WeaponSpec` instead).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeaponStats {
    pub speed: f32,
    pub ttl: f32,
    /// Seconds between shots.
    pub interval: f32,
    /// Blast / vortex radius (m).
    pub radius: f32,
    /// Damage to a cube at the centre of the blast (explosive, nuclear) or per pulse (vortex).
    pub damage: f32,
    /// Fraction of the damage left at the edge of the radius.
    pub edge: f32,
}

impl WeaponKind {
    pub fn from_index(i: usize) -> WeaponKind {
        match i {
            1 => WeaponKind::Vortex,
            2 => WeaponKind::Explosive,
            3 => WeaponKind::Nuclear,
            _ => WeaponKind::Kinetic,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            WeaponKind::Kinetic => "KINETIC",
            WeaponKind::Vortex => "VORTEX",
            WeaponKind::Explosive => "EXPLOSIVE",
            WeaponKind::Nuclear => "NUCLEAR",
        }
    }

    pub fn stats(self) -> WeaponStats {
        match self {
            WeaponKind::Kinetic => WeaponStats { speed: crate::projectile::SHOT_SPEED, ttl: crate::projectile::SHOT_TTL, interval: 0.14, radius: 0.0, damage: 0.0, edge: 0.0 },
            WeaponKind::Vortex => WeaponStats { speed: 150.0, ttl: 3.2, interval: 1.6, radius: 48.0, damage: 14.0, edge: 0.5 },
            WeaponKind::Explosive => WeaponStats { speed: 210.0, ttl: 3.0, interval: 0.8, radius: 24.0, damage: 55.0, edge: 0.25 },
            WeaponKind::Nuclear => WeaponStats { speed: 95.0, ttl: 7.4, interval: 6.0, radius: 150.0, damage: 420.0, edge: 0.3 },
        }
    }
}

/// A standing vortex: pulls enemy bots toward its centre and damages the cube between them and it, a few times a second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Field {
    pub pos: [f32; 3],
    pub radius: f32,
    pub ttl: f32,
    pub life: f32,
    pub owner: u8,
}

pub const VORTEX_LIFE: f32 = 4.5;
/// Pull speed at the centre of a vortex (m/s), falling to zero at its edge.
pub const VORTEX_PULL: f32 = 34.0;
/// Seconds between a vortex's damage pulses.
pub const VORTEX_PULSE: f32 = 0.25;

/// A blast for the client to draw (an expanding sphere); pure event, cleared every tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blast {
    pub pos: [f32; 3],
    pub radius: f32,
    pub kind: WeaponKind,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_roster_is_ordered_and_escalating() {
        for i in 0..WEAPON_COUNT {
            assert_eq!(WeaponKind::from_index(i) as usize, i);
        }
        assert!(WeaponKind::Nuclear.stats().radius > 4.0 * WeaponKind::Explosive.stats().radius);
        assert!(WeaponKind::Nuclear.stats().interval > WeaponKind::Explosive.stats().interval);
        assert!(WeaponKind::Nuclear.stats().speed < WeaponKind::Explosive.stats().speed, "the warhead is slow");
        assert_eq!(WeaponKind::from_index(99), WeaponKind::Kinetic);
    }
}
