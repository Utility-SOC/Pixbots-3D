//! Heal Beacon: a pulse the player fires with the heal key (G's `HealBeaconSystem`: the player's beacon is a button, not an autocast).
//!
//! The tile stores the energy the flow carries into it (G: x (1 + 0.5 x rarity), then 0.1 hit points per unit of that). 3D bodies are cubes
//! with their own hit-point scale, so the pulse mends a **share of the whole body** instead: the share is `MAX_SHARE x p / (p + HALF)` where
//! `p` is G's pulse power. G's cooldown is kept: 5 s less 0.7 s per rarity step, never under 2 s. Several beacons add their power and the
//! quickest interval wins.

use crate::flow::BuildFlow;
use crate::model::Build;

/// The most of the body one pulse can mend, however much energy feeds it.
pub const MAX_SHARE: f32 = 0.5;
/// Pulse power (G's hit points) at which a pulse mends half of `MAX_SHARE`.
pub const HALF_POWER: f64 = 60.0;

/// What the build's beacons do together.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beacon {
    /// Share of the body's hit points one pulse mends (0..`MAX_SHARE`).
    pub share: f32,
    /// Seconds between pulses.
    pub interval: f32,
}

/// G's pulse interval for a beacon of this rarity.
pub fn interval_for(rarity: u8) -> f32 {
    (5.0 - 0.7 * rarity.min(4) as f32).max(2.0)
}

/// The build's Heal Beacons as one pulse, or `None` when it has none.
pub fn beacon(build: &Build, flow: &BuildFlow) -> Option<Beacon> {
    let mut power = 0.0f64;
    let mut interval = f32::MAX;
    let mut any = false;
    for part in &build.parts {
        for t in part.tiles.iter().filter(|t| matches!(t.tile_type.as_str(), "Heal Beacon" | "Heartwood Beacon")) {
            let arrived = flow
                .parts
                .iter()
                .find(|f| f.slot == Some(part.slot))
                .and_then(|f| f.cells.iter().find(|c| c.coord == (t.coord.q, t.coord.r)))
                .map_or(0.0, |c| c.energy);
            power += arrived * (1.0 + 0.5 * t.rarity.min(4) as f64) * 0.1;
            // Heartwood's signature (decided 2026-11-25): the same beacon at double the fire rate, so it pulses twice as often (never faster than once a second)
            let base = interval_for(t.rarity);
            interval = interval.min(if t.tile_type == "Heartwood Beacon" { (base / 2.0).max(1.0) } else { base });
            any = true;
        }
    }
    any.then(|| Beacon { share: MAX_SHARE * (power / (power + HALF_POWER)) as f32, interval })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{BodySlot, Part, Tile};
    use pixbots_core::hex::HexCoord;

    fn build_with(rarity: u8, beacons: usize) -> Build {
        let mut core = Tile::fresh("Core Reactor", 3);
        core.coord = HexCoord::new(0, 0);
        core.faces = vec![0];
        let mut tiles = vec![core];
        for i in 0..beacons {
            let mut t = Tile::fresh("Heal Beacon", rarity);
            t.coord = HexCoord::new(1 + i as i32, 0);
            tiles.push(t);
        }
        let hexes: Vec<HexCoord> = (0..8).map(|q| HexCoord::new(q, 0)).collect();
        Build {
            name: "b".into(),
            parts: vec![Part { slot: BodySlot::Torso, rarity: 3, name: "torso".into(), hexes, fixed_sinks: vec![], tiles, blocks: None, grown: None }],
        }
    }

    #[test]
    fn the_heartwood_beacon_pulses_twice_as_often_as_a_plain_one_of_the_same_rarity() {
        let mut plain = build_with(2, 1);
        let mut signature = build_with(2, 1);
        for p in signature.parts.iter_mut() {
            for t in p.tiles.iter_mut().filter(|t| t.tile_type == "Heal Beacon") {
                t.tile_type = "Heartwood Beacon".to_string();
            }
        }
        let a = beacon(&plain, &crate::flow::simulate_build(&plain)).unwrap();
        let b = beacon(&signature, &crate::flow::simulate_build(&signature)).expect("a Heartwood Beacon is a beacon");
        assert!((b.interval - a.interval / 2.0).abs() < 1e-4 || b.interval == 1.0, "{} against {}", b.interval, a.interval);
        assert!((b.share - a.share).abs() < 1e-6, "the same mend per pulse");
        plain.parts.clear();
    }

    #[test]
    fn no_beacon_no_pulse_and_a_fed_beacon_mends_a_share_below_the_cap() {
        let none = build_with(2, 0);
        assert!(beacon(&none, &crate::flow::simulate_build(&none)).is_none());
        let b = build_with(2, 1);
        let p = beacon(&b, &crate::flow::simulate_build(&b)).expect("one beacon");
        assert!(p.share > 0.0 && p.share < MAX_SHARE, "{p:?}");
    }

    #[test]
    fn rarity_shortens_the_cooldown_to_a_floor() {
        assert_eq!(interval_for(0), 5.0);
        assert!((interval_for(2) - 3.6).abs() < 1e-5);
        assert_eq!(interval_for(4), 2.2);
        assert!(interval_for(4) >= 2.0);
    }
}
