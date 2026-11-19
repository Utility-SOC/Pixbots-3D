//! Weight versus torso capacity: how much a bot's mass slows it down. A heavy build on a small or low-rarity torso turns slowest
//! (the cost of going big), then loses speed and acceleration. A build at or under capacity keeps its full agility.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MobilityScale {
    pub speed: f32,
    pub accel: f32,
    pub turn: f32,
}

impl MobilityScale {
    pub const FULL: MobilityScale = MobilityScale { speed: 1.0, accel: 1.0, turn: 1.0 };
}

const MIN_SCALE: f32 = 0.25;

/// `load` = mass / capacity. At or below 1 there is no penalty; above it each stat falls off, turning hardest.
fn falloff(load: f32, k: f32) -> f32 {
    if load <= 1.0 {
        1.0
    } else {
        (1.0 / (1.0 + k * (load - 1.0))).max(MIN_SCALE)
    }
}

pub fn mobility(mass: f32, capacity: f32) -> MobilityScale {
    let load = if capacity > 0.0 { mass / capacity } else { 99.0 };
    MobilityScale { speed: falloff(load, 0.45), accel: falloff(load, 0.7), turn: falloff(load, 0.9) }
}

/// Torso capacity from its size and rarity: a bigger, rarer torso carries more. Placeholder curve, to tune with the bench.
pub fn torso_capacity(torso_hexes: usize, torso_rarity: u8) -> f32 {
    10.0 * torso_hexes as f32 * (1.0 + 0.5 * torso_rarity as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn at_or_under_capacity_is_full() {
        assert_eq!(mobility(100.0, 100.0), MobilityScale::FULL);
        assert_eq!(mobility(10.0, 100.0), MobilityScale::FULL);
    }

    #[test]
    fn heavier_is_never_faster_and_turn_suffers_most() {
        let mut last = mobility(100.0, 100.0);
        for m in [110.0, 150.0, 200.0, 400.0, 2000.0] {
            let s = mobility(m, 100.0);
            assert!(s.speed <= last.speed && s.accel <= last.accel && s.turn <= last.turn);
            assert!(s.turn <= s.speed + 1e-6, "turn should be penalised at least as much as speed");
            assert!(s.turn >= MIN_SCALE - 1e-6);
            last = s;
        }
    }

    #[test]
    fn a_bigger_or_rarer_torso_carries_more() {
        assert!(torso_capacity(18, 0) < torso_capacity(30, 0));
        assert!(torso_capacity(18, 0) < torso_capacity(18, 3));
        // same heavy build: the rarer torso turns faster
        assert!(mobility(300.0, torso_capacity(18, 3)).turn > mobility(300.0, torso_capacity(18, 0)).turn);
    }

    #[test]
    fn zero_capacity_does_not_divide_by_zero() {
        assert!(mobility(10.0, 0.0).turn >= MIN_SCALE);
    }
}
