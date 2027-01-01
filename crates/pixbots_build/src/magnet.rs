//! Magnet: loot on the table drifts toward the bot (G's `MagnetTile`: its power sets the pull).
//!
//! The tile's power is the energy the flow carries into it (G adds a 1.5x bonus for lightning, which the flow's own element handling already
//! covers). The pull reaches `MAX_EXTRA` metres past the usual pickup radius at most: `MAX_EXTRA x p / (p + HALF)`. Several magnets add their power.
//! Mythic Magnet's filter and repel modes are not ported.

use crate::flow::BuildFlow;
use crate::model::Build;

/// The longest reach a magnet can add, in metres.
pub const MAX_EXTRA: f32 = 160.0;
/// Power at which the reach is half of `MAX_EXTRA`.
// 120 (was 300): the pull should be felt from a plain reactor, and grow with every amplifier (2026-11-27)
pub const HALF_POWER: f64 = 120.0;

/// Extra pickup reach (metres) from the build's magnets; 0 with none.
pub fn extra_reach(build: &Build, flow: &BuildFlow) -> f32 {
    let mut power = 0.0f64;
    for part in &build.parts {
        for t in part.tiles.iter().filter(|t| t.tile_type == "Magnet") {
            power += flow
                .parts
                .iter()
                .find(|f| f.slot == Some(part.slot))
                .and_then(|f| f.cells.iter().find(|c| c.coord == (t.coord.q, t.coord.r)))
                .map_or(0.0, |c| c.energy);
        }
    }
    MAX_EXTRA * (power / (power + HALF_POWER)) as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{BodySlot, Part, Tile};
    use pixbots_core::hex::HexCoord;

    fn build_with(magnet: bool) -> Build {
        let mut core = Tile::fresh("Core Reactor", 3);
        core.coord = HexCoord::new(0, 0);
        core.faces = vec![0];
        let mut tiles = vec![core];
        if magnet {
            let mut t = Tile::fresh("Magnet", 2);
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
    fn a_fed_magnet_adds_reach_and_none_adds_nothing() {
        let r = |m: bool| {
            let b = build_with(m);
            extra_reach(&b, &crate::flow::simulate_build(&b))
        };
        assert_eq!(r(false), 0.0);
        assert!(r(true) > 0.0 && r(true) < MAX_EXTRA);
    }
}
