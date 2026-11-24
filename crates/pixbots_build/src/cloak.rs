//! Cloak Generator: a toggled stealth with a limited charge (G's `CloakTile` and `CloakSystem`).
//!
//! The tile's **rarity** sets how long a full charge lasts (G's `cloak_duration_by_rarity`: 2.5, 3.5, 4.5, 6, 8 seconds) and the **energy** the flow carries
//! into it stretches that by up to half again. While cloaked, enemies only notice the bot close up; firing or taking a hit breaks it, and the first
//! 0.25 s after it breaks every shot does 2.5x damage (G's ambush). The charge refills after a pause. Several generators add their durations.

use crate::flow::BuildFlow;
use crate::model::Build;

/// G's `cloak_duration_by_rarity`, in seconds of full charge.
pub const DURATION: [f32; 5] = [2.5, 3.5, 4.5, 6.0, 8.0];
/// Energy at which the energy bonus reaches half of its cap (+50%).
pub const HALF_ENERGY: f64 = 200.0;

/// What the build's cloak generators give together.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cloak {
    /// Seconds of cloak a full charge holds.
    pub seconds: f32,
}

pub fn cloak(build: &Build, flow: &BuildFlow) -> Option<Cloak> {
    let mut seconds = 0.0f32;
    let mut any = false;
    for part in &build.parts {
        for t in part.tiles.iter().filter(|t| t.tile_type == "Cloak Generator") {
            let arrived = flow.parts.iter().find(|f| f.slot == Some(part.slot)).and_then(|f| f.cells.iter().find(|c| c.coord == (t.coord.q, t.coord.r))).map_or(0.0, |c| c.energy);
            seconds += DURATION[t.rarity.min(4) as usize] * (1.0 + 0.5 * (arrived / (arrived + HALF_ENERGY)) as f32);
            any = true;
        }
    }
    any.then_some(Cloak { seconds })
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
            let mut t = Tile::fresh("Cloak Generator", r);
            t.coord = HexCoord::new(1, 0);
            tiles.push(t);
        }
        let hexes: Vec<HexCoord> = (0..8).map(|q| HexCoord::new(q, 0)).collect();
        Build { name: "b".into(), parts: vec![Part { slot: BodySlot::Torso, rarity: 3, name: "torso".into(), hexes, fixed_sinks: vec![], tiles }] }
    }

    #[test]
    fn rarity_sets_the_duration_energy_stretches_it_and_no_generator_means_no_cloak() {
        let c = |r: Option<u8>| {
            let b = build_with(r);
            cloak(&b, &crate::flow::simulate_build(&b))
        };
        assert!(c(None).is_none());
        let (lo, hi) = (c(Some(0)).unwrap().seconds, c(Some(4)).unwrap().seconds);
        assert!(lo >= DURATION[0] && lo <= DURATION[0] * 1.5 && hi >= DURATION[4] && hi <= DURATION[4] * 1.5 && hi > lo);
    }
}
