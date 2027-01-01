//! Jumpjet tiles (2026-11-27, the user: "jumpjet tiles added should increase the duration/efficiency of jumpjets... more power, longer, faster
//! recharge"). Every bot has basic jets (`pixbots_sim::JumpjetSpec::BASE`); each Jumpjet tile, and the energy the flow carries into them, makes
//! them better: fuel lasts longer (a slower burn), refills faster on the ground and in the air, pushes harder and climbs faster. The count of
//! tiles and the power factor `k = e / (e + HALF_ENERGY)` of their summed energy both count; the tile count stops adding after `MAX_TILES`.
use crate::flow::BuildFlow;
use crate::model::Build;
use pixbots_sim::JumpjetSpec;

pub const HALF_ENERGY: f64 = 60.0;
pub const MAX_TILES: f32 = 6.0;

/// The build's jets (the basic ones when it carries no Jumpjet tile).
pub fn spec(build: &Build, flow: &BuildFlow) -> JumpjetSpec {
    let mut n = 0.0f32;
    let mut power = 0.0f64;
    for part in &build.parts {
        for t in part.tiles.iter().filter(|t| t.tile_type == "Jumpjet") {
            n += 1.0;
            power += flow
                .parts
                .iter()
                .find(|f| f.slot == Some(part.slot))
                .and_then(|f| f.cells.iter().find(|c| c.coord == (t.coord.q, t.coord.r)))
                .map_or(0.0, |c| c.energy);
        }
    }
    let base = JumpjetSpec::BASE;
    if n == 0.0 {
        return base;
    }
    let n = n.min(MAX_TILES);
    let k = (power / (power + HALF_ENERGY)) as f32;
    JumpjetSpec {
        thrust: base.thrust + 3.0 * n + 12.0 * k,
        burn: base.burn / (1.0 + 0.35 * n + 1.0 * k),
        regen_ground: base.regen_ground * (1.0 + 0.25 * n + 1.0 * k),
        regen_air: base.regen_air * (1.0 + 0.25 * n + 1.0 * k),
        max_rise: base.max_rise + 1.5 * n + 6.0 * k,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{BodySlot, Part, Tile};
    use pixbots_core::hex::HexCoord;

    /// A reactor, `amps` amplifiers, then `jets` Jumpjet tiles in a row.
    fn rig(amps: usize, jets: usize) -> Build {
        let mut core = Tile::fresh("Core Reactor", 2);
        core.coord = HexCoord::new(0, 0);
        core.faces = vec![0];
        let mut tiles = vec![core];
        for k in 0..amps {
            let mut a = Tile::fresh("Amplifier", 1);
            a.coord = HexCoord::new(k as i32 + 1, 0);
            tiles.push(a);
        }
        for k in 0..jets {
            let mut j = Tile::fresh("Jumpjet", 1);
            j.coord = HexCoord::new((amps + k) as i32 + 1, 0);
            tiles.push(j);
        }
        let hexes: Vec<HexCoord> = (0..14).map(|q| HexCoord::new(q, 0)).collect();
        Build {
            name: "b".into(),
            parts: vec![Part { slot: BodySlot::Torso, rarity: 3, name: "t".into(), hexes, fixed_sinks: vec![], tiles, blocks: None, grown: None }],
        }
    }

    fn of(b: &Build) -> JumpjetSpec {
        spec(b, &crate::flow::simulate_build(b))
    }

    #[test]
    fn more_jumpjet_tiles_and_more_power_make_longer_faster_jets() {
        let none = of(&rig(0, 0));
        assert_eq!(none, JumpjetSpec::BASE, "no tile: the basic jets");
        let one = of(&rig(0, 1));
        let three = of(&rig(0, 3));
        let powered = of(&rig(6, 1));
        let seconds = |s: &JumpjetSpec| 1.0 / s.burn;
        assert!(seconds(&one) > seconds(&none) && seconds(&three) > seconds(&one), "more tiles, longer flights");
        assert!(
            seconds(&powered) > seconds(&one) && powered.regen_ground > one.regen_ground && powered.thrust > one.thrust,
            "more power, longer, faster recharge, harder push"
        );
    }
}
