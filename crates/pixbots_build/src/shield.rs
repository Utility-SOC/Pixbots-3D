//! Shield Generator: a pool that soaks damage before the body does (G's `ShieldTile`).
//!
//! G turns the energy the tile stores into shield hit points: `energy x rarity multiplier x 2`, with the multiplier `[1.1, 1.5, 2.5, 5, 10]`. 3D bodies
//! are cubes with their own hit-point scale, so the pool is a **share of the body's total hit points**: `MAX_SHARE x p / (p + HALF)` with `p` G's
//! shield hit points. After `RECHARGE_DELAY` seconds without a hit it refills in `RECHARGE_SECONDS`. Several generators add their power.

use crate::flow::BuildFlow;
use crate::model::Build;

/// G's `energy_mult_by_rarity` for the Shield Generator.
pub const ENERGY_MULT: [f64; 5] = [1.1, 1.5, 2.5, 5.0, 10.0];
/// G's energy to shield hit points ratio.
pub const CONVERSION: f64 = 2.0;
/// The largest pool, as a share of the body's hit points.
pub const MAX_SHARE: f32 = 1.0;
/// Shield power (G's hit points) at which the pool is half of `MAX_SHARE`.
pub const HALF_POWER: f64 = 400.0;
/// Seconds without a hit before the shield starts to refill (G: 3 s, shorter on some tiles; kept at 3).
pub const RECHARGE_DELAY: f32 = 3.0;
/// Seconds an empty shield takes to refill once it starts.
pub const RECHARGE_SECONDS: f32 = 8.0;

/// The pool the build's generators give, as a share of body hit points (0 when it has none).
pub fn pool_share(build: &Build, flow: &BuildFlow) -> f32 {
    let mut power = 0.0f64;
    for part in &build.parts {
        for t in part.tiles.iter().filter(|t| t.tile_type == "Shield Generator") {
            let arrived = flow
                .parts
                .iter()
                .find(|f| f.slot == Some(part.slot))
                .and_then(|f| f.cells.iter().find(|c| c.coord == (t.coord.q, t.coord.r)))
                .map_or(0.0, |c| c.energy);
            power += arrived * ENERGY_MULT[t.rarity.min(4) as usize] * CONVERSION;
        }
    }
    MAX_SHARE * (power / (power + HALF_POWER)) as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{BodySlot, Part, Tile};
    use pixbots_core::hex::HexCoord;

    fn build_with(rarity: Option<u8>) -> Build {
        let mut core = Tile::fresh("Core Reactor", 3);
        core.coord = HexCoord::new(0, 0);
        core.faces = vec![0];
        let mut tiles = vec![core];
        if let Some(r) = rarity {
            let mut t = Tile::fresh("Shield Generator", r);
            t.coord = HexCoord::new(1, 0);
            tiles.push(t);
        }
        let hexes: Vec<HexCoord> = (0..8).map(|q| HexCoord::new(q, 0)).collect();
        Build {
            name: "b".into(),
            parts: vec![Part { slot: BodySlot::Torso, rarity: 3, name: "torso".into(), hexes, fixed_sinks: vec![], tiles, blocks: None, grown: None }],
        }
    }

    #[test]
    fn no_generator_no_shield_and_rarity_grows_the_pool_below_the_cap() {
        let share = |r: Option<u8>| {
            let b = build_with(r);
            pool_share(&b, &crate::flow::simulate_build(&b))
        };
        assert_eq!(share(None), 0.0);
        let (lo, hi) = (share(Some(0)), share(Some(4)));
        assert!(lo > 0.0 && hi > lo && hi < MAX_SHARE, "{lo} {hi}");
    }
}
