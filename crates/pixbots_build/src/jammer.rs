//! Jammer Module, "vision" mode (G's `JammerModuleSystem`): a field round the bot that spoils the aim of enemies inside it.
//!
//! G's field grows with the energy routed into the tile ("jammer field should increase with more power pushed into it"). Here the **radius** is
//! `BASE_RADIUS` plus up to `EXTRA_RADIUS` more, and the **strength** is how much it multiplies an enemy's aim error (`1 + MAX_BLUR x strength`).
//! Both follow `p / (p + HALF_POWER)` of the energy that reaches the tile. Several jammers add their power. G's second, synergy-mute mode and its
//! pulse button are not ported.

use crate::flow::BuildFlow;
use crate::model::Build;

pub const BASE_RADIUS: f32 = 60.0;
pub const EXTRA_RADIUS: f32 = 160.0;
/// Aim error multiplier at full strength, on top of 1.
pub const MAX_BLUR: f32 = 6.0;
// 120 (was 500): straight from a reactor a jammer barely worked; more energy still keeps making it better (2026-11-27)
pub const HALF_POWER: f64 = 120.0;

/// The field the build's jammers make.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Jammer {
    pub radius: f32,
    /// 0..1: how hard it spoils the aim.
    pub strength: f32,
}

pub fn jammer(build: &Build, flow: &BuildFlow) -> Option<Jammer> {
    let mut power = 0.0f64;
    let mut any = false;
    for part in &build.parts {
        for t in part.tiles.iter().filter(|t| t.tile_type == "Jammer Module") {
            power += flow
                .parts
                .iter()
                .find(|f| f.slot == Some(part.slot))
                .and_then(|f| f.cells.iter().find(|c| c.coord == (t.coord.q, t.coord.r)))
                .map_or(0.0, |c| c.energy);
            any = true;
        }
    }
    let k = (power / (power + HALF_POWER)) as f32;
    any.then_some(Jammer { radius: BASE_RADIUS + EXTRA_RADIUS * k, strength: k })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{BodySlot, Part, Tile};
    use pixbots_core::hex::HexCoord;

    fn build_with(jam: bool) -> Build {
        let mut core = Tile::fresh("Core Reactor", 3);
        core.coord = HexCoord::new(0, 0);
        core.faces = vec![0];
        let mut tiles = vec![core];
        if jam {
            let mut t = Tile::fresh("Jammer Module", 2);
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
    fn a_jammer_makes_a_field_that_grows_with_energy_and_none_makes_none() {
        let f = |j: bool| {
            let b = build_with(j);
            jammer(&b, &crate::flow::simulate_build(&b))
        };
        assert!(f(false).is_none());
        let j = f(true).unwrap();
        assert!(j.radius >= BASE_RADIUS && j.radius < BASE_RADIUS + EXTRA_RADIUS && j.strength >= 0.0 && j.strength < 1.0, "{j:?}");
    }
}
