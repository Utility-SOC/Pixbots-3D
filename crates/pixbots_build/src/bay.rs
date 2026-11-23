//! Drone Bays: a bay tile in a build puts one companion drone on the field (G's rule: "each gets its own independent drone").
//!
//! The tile's **drone setting** picks the class (`flow::DRONE_CLASSES`: quad rotor, hover orb, spider, flyer, recon plane, chinook). Its **rarity** sets
//! the base strength and the **energy link** (what the flow carries into the bay, cut by G's link efficiency for the rarity) adds up to half as much
//! again. An unlinked bay still flies its drone, as in G ("an unpowered bay never grounds the drone"); a linked one flies a stronger one.
//! A part with several bays gives several drones, up to `MAX_DRONES`.

use crate::flow::BuildFlow;
use crate::model::{BodySlot, Build};
use pixbots_sim::DroneKind;

/// More bays than this are ignored (the sim's drone layer stays cheap).
pub const MAX_DRONES: usize = 6;
/// G's `DroneBayTile.LINK_EFFICIENCY_BY_RARITY`: the share of the link energy that reaches the drone's core.
pub const LINK_EFFICIENCY: [f64; 5] = [0.10, 0.25, 0.50, 0.75, 0.90];
/// Base strength by rarity (common..mythic).
pub const BASE_POWER: [f32; 5] = [1.0, 1.25, 1.5, 2.0, 2.75];
/// Link energy at which the bonus reaches half of its cap.
const LINK_HALF: f64 = 60.0;

/// One bay and the drone it flies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bay {
    pub slot: BodySlot,
    pub coord: (i32, i32),
    pub kind: DroneKind,
    pub rarity: u8,
    /// Energy that reached the drone's core over the link.
    pub link: f64,
    /// Strength multiplier handed to the drone (hit points, damage, healing).
    pub power: f32,
}

/// Every Drone Bay in the build, in part then tile order, with the energy the flow carried into it.
pub fn bays(build: &Build, flow: &BuildFlow) -> Vec<Bay> {
    let mut out = Vec::new();
    for part in &build.parts {
        for t in part.tiles.iter().filter(|t| t.tile_type == "Drone Bay") {
            let r = t.rarity.min(4) as usize;
            let arrived = flow.parts.iter().find(|f| f.slot == Some(part.slot)).and_then(|f| f.cells.iter().find(|c| c.coord == (t.coord.q, t.coord.r))).map_or(0.0, |c| c.energy);
            let link = arrived * LINK_EFFICIENCY[r];
            let bonus = 1.0 + 0.5 * (link / (link + LINK_HALF)) as f32;
            out.push(Bay { slot: part.slot, coord: (t.coord.q, t.coord.r), kind: DroneKind::from_index(t.syn.unwrap_or(0) as usize), rarity: t.rarity, link, power: BASE_POWER[r] * bonus });
            if out.len() >= MAX_DRONES {
                return out;
            }
        }
    }
    out
}

/// What `World::set_drone_bays` takes.
pub fn drone_specs(build: &Build, flow: &BuildFlow) -> Vec<(DroneKind, f32)> {
    bays(build, flow).into_iter().map(|b| (b.kind, b.power)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::Editor;
    use crate::model::{Part, Tile};
    use pixbots_core::hex::HexCoord;

    fn build_with(bays: &[(u8, u8)]) -> Build {
        let mut core = Tile::fresh("Core Reactor", 2);
        core.coord = HexCoord::new(0, 0);
        core.faces = vec![0];
        let mut tiles = vec![core];
        for (i, (class, rarity)) in bays.iter().enumerate() {
            let mut t = Tile::fresh("Drone Bay", *rarity);
            t.coord = HexCoord::new(1 + i as i32, 0);
            t.syn = Some(*class);
            tiles.push(t);
        }
        let hexes: Vec<HexCoord> = (0..8).map(|q| HexCoord::new(q, 0)).collect();
        Build { name: "b".into(), parts: vec![Part { slot: BodySlot::Torso, rarity: 2, name: "torso".into(), hexes, fixed_sinks: vec![], tiles }] }
    }

    #[test]
    fn a_bay_gives_one_drone_of_its_class_and_rarity_sets_the_strength() {
        let b = build_with(&[(4, 0)]);
        let v = bays(&b, &crate::flow::simulate_build(&b));
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].kind, DroneKind::Recon);
        let hi = build_with(&[(4, 4)]);
        let vh = bays(&hi, &crate::flow::simulate_build(&hi));
        assert!(vh[0].power > v[0].power * 2.0, "mythic {} vs common {}", vh[0].power, v[0].power);
        assert!(bays(&Build { name: "n".into(), parts: vec![] }, &BuildFlow::default()).is_empty());
    }

    #[test]
    fn energy_into_the_bay_adds_up_to_half_again_and_more_bays_more_drones_capped() {
        let b = build_with(&[(0, 2)]);
        let f = crate::flow::simulate_build(&b);
        let v = bays(&b, &f);
        assert!(v[0].link > 0.0, "the core's face points at the bay: {}", v[0].link);
        assert!(v[0].power >= BASE_POWER[2] && v[0].power <= BASE_POWER[2] * 1.5 + 1e-4);
        let many = build_with(&[(0, 0), (1, 0), (2, 0), (3, 0), (4, 0), (5, 0), (0, 1)]);
        assert_eq!(bays(&many, &crate::flow::simulate_build(&many)).len(), MAX_DRONES, "capped");
    }

    #[test]
    fn the_class_cycles_through_the_six_and_survives_a_save() {
        let mut e = Editor::new(build_with(&[(0, 1)]));
        let mut seen = vec![];
        for _ in 0..6 {
            seen.push(e.cycle_element(BodySlot::Torso, HexCoord::new(1, 0)).unwrap());
        }
        assert_eq!(seen, vec![1, 2, 3, 4, 5, 0], "six classes, then round");
        e.cycle_element(BodySlot::Torso, HexCoord::new(1, 0)).unwrap();
        e.cycle_element(BodySlot::Torso, HexCoord::new(1, 0)).unwrap();
        let json = crate::save::to_json(&e.build);
        let back = crate::load::parse_build(&json).expect("loads");
        assert_eq!(back.parts[0].tiles.iter().find(|t| t.tile_type == "Drone Bay").unwrap().syn, Some(2));
    }
}
