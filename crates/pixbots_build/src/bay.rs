//! Drone Bays: a bay tile in a build puts one companion drone on the field (G's rule: "each gets its own independent drone").
//!
//! The tile's **drone setting** picks the class (`flow::DRONE_CLASSES`: quad rotor, hover orb, spider, flyer, recon plane, chinook). Its **rarity** sets
//! the base strength and the **energy link** (what the flow carries into the bay, cut by G's link efficiency for the rarity) adds up to half as much
//! again. An unlinked bay still flies its drone, as in G ("an unpowered bay never grounds the drone"); a linked one flies a stronger one.
//! A part with several bays gives several drones, up to `MAX_DRONES`.

use crate::flow::BuildFlow;
use crate::model::{BodySlot, Build, Part, Tile};
use pixbots_core::hex::HexCoord;
use pixbots_sim::{DroneKind, DroneShot};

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
    /// Strength multiplier handed to the drone (hit points, healing).
    pub power: f32,
    /// The gun its own hex field makes (`None` for a bay with no field).
    pub shot: Option<DroneShot>,
}

/// How many hexes a drone's field has by the bay's rarity (G: "even Common gets a 10-hex budget"; the shape here is the compact disc of that many hexes
/// round the core, where G rolls an organic outline).
pub const FIELD_HEXES: [usize; 5] = [10, 14, 19, 27, 37];

/// A drone's shot is its field's packet damage times this (a drone is a companion, not a second gun as big as the bot's own).
pub const DRONE_DAMAGE_SCALE: f32 = 0.5;

/// A fresh drone field for a bay of `rarity`, as G's `create_starter_drone` makes it: a core reactor at the centre aimed at a weapon mount beside it,
/// and a jumpjet of the same rarity. The player rearranges or replaces the mount like any other tile.
pub fn starter_loadout(rarity: u8) -> Part {
    let r = rarity.min(4);
    let origin = HexCoord::new(0, 0);
    let mut all: Vec<HexCoord> = (-4..=4).flat_map(|q| (-4..=4).map(move |r| HexCoord::new(q, r))).filter(|h| (h.q + h.r).abs() <= 4).collect();
    all.sort_by_key(|h| ((h.q.abs() + h.r.abs() + (h.q + h.r).abs()) / 2, h.r, h.q));
    all.truncate(FIELD_HEXES[r as usize]);
    let mut core = Tile::fresh("Core Reactor", r);
    core.coord = origin;
    core.faces = vec![0];
    core.is_fixed = true;
    let mut mount = Tile::fresh("Weapon Mount", r);
    mount.coord = HexCoord::new(1, 0);
    let mut jet = Tile::fresh("Jumpjet", r);
    jet.coord = HexCoord::new(-1, 0);
    jet.is_fixed = true;
    Part {
        slot: BodySlot::Torso,
        rarity: r,
        name: "Drone".into(),
        hexes: all,
        fixed_sinks: vec![origin, jet.coord],
        tiles: vec![core, mount, jet],
        blocks: None,
        grown: None,
    }
}

/// What a drone's own hex field fires: the field is run like a one-part bot, every weapon mount that gets energy adds its damage to one shot, the shot's
/// rate is the fastest mount's, and its element and projectile are the strongest mount's. `link` is the energy the bay passes up to the drone's core
/// (it adds up to half again to the damage, like the strength bonus); damage is scaled by `DRONE_DAMAGE_SCALE`. `None` when no mount gets energy.
pub fn drone_shot(loadout: &Part, link: f64) -> Option<DroneShot> {
    let mut field = loadout.clone();
    field.slot = BodySlot::Torso;
    let b = Build { name: "drone".into(), parts: vec![field] };
    let flow = crate::flow::simulate_build(&b);
    let shots = crate::shots::previews(&b, &flow);
    let best = shots.iter().max_by(|a, c| a.damage.partial_cmp(&c.damage).unwrap_or(std::cmp::Ordering::Equal))?;
    let bonus = 1.0 + 0.5 * (link / (link + LINK_HALF)) as f32;
    let rate = shots.iter().map(|p| p.rate).fold(0.0f32, f32::max).max(0.1);
    Some(DroneShot {
        damage: shots.iter().map(|p| p.damage).sum::<f32>() * bonus * DRONE_DAMAGE_SCALE,
        interval: 1.0 / rate,
        kind: best.kind,
        elem: best.elem,
        mix: best.mix,
    })
}

/// Every Drone Bay in the build, in part then tile order, with the energy the flow carried into it.
pub fn bays(build: &Build, flow: &BuildFlow) -> Vec<Bay> {
    let mut out = Vec::new();
    for part in &build.parts {
        for t in part.tiles.iter().filter(|t| t.tile_type == "Drone Bay") {
            let r = t.rarity.min(4) as usize;
            let arrived = flow
                .parts
                .iter()
                .find(|f| f.slot == Some(part.slot))
                .and_then(|f| f.cells.iter().find(|c| c.coord == (t.coord.q, t.coord.r)))
                .map_or(0.0, |c| c.energy);
            let link = arrived * LINK_EFFICIENCY[r];
            let bonus = 1.0 + 0.5 * (link / (link + LINK_HALF)) as f32;
            let shot = t.loadout.as_deref().map(|l| {
                drone_shot(l, link).unwrap_or(DroneShot {
                    damage: 0.0,
                    interval: 1.0,
                    kind: pixbots_sim::WeaponKind::Kinetic,
                    elem: 0,
                    mix: [0; pixbots_sim::SYNERGIES],
                })
            });
            out.push(Bay {
                slot: part.slot,
                coord: (t.coord.q, t.coord.r),
                kind: DroneKind::from_index(t.syn.unwrap_or(0) as usize),
                rarity: t.rarity,
                link,
                power: BASE_POWER[r] * bonus,
                shot,
            });
            if out.len() >= MAX_DRONES {
                return out;
            }
        }
    }
    out
}

/// What `World::set_drone_bays` takes.
pub fn drone_specs(build: &Build, flow: &BuildFlow) -> Vec<(DroneKind, f32, Option<DroneShot>)> {
    bays(build, flow).into_iter().map(|b| (b.kind, b.power, b.shot)).collect()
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
        Build {
            name: "b".into(),
            parts: vec![Part { slot: BodySlot::Torso, rarity: 2, name: "torso".into(), hexes, fixed_sinks: vec![], tiles, blocks: None, grown: None }],
        }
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

    #[test]
    fn a_starter_field_has_a_fed_mount_grows_with_rarity_and_edits_change_the_drone_gun() {
        for r in 0..5u8 {
            let f = starter_loadout(r);
            assert_eq!(f.hexes.len(), FIELD_HEXES[r as usize]);
            assert!(f.tiles.iter().all(|t| f.hexes.contains(&t.coord)), "tiles sit on the field");
            let s = drone_shot(&f, 0.0).expect("the starter mount is fed by its core");
            assert!(s.damage > 0.0 && s.interval > 0.0);
        }
        let weak = drone_shot(&starter_loadout(0), 0.0).unwrap().damage;
        let strong = drone_shot(&starter_loadout(4), 0.0).unwrap().damage;
        assert!(strong > weak * 5.0, "a mythic field hits much harder: {strong} vs {weak}");
        assert!(drone_shot(&starter_loadout(2), 200.0).unwrap().damage > drone_shot(&starter_loadout(2), 0.0).unwrap().damage, "link energy adds");
        let mut unarmed = starter_loadout(1);
        unarmed.tiles.retain(|t| t.tile_type != "Weapon Mount");
        assert!(drone_shot(&unarmed, 0.0).is_none(), "no mount, no gun");
        let mut amped = starter_loadout(1);
        let mut a = Tile::fresh("Amplifier", 1);
        a.coord = HexCoord::new(0, 1);
        // the core's face points east at the mount; an amplifier placed in between would be on the path, so put the mount behind one
        amped.tiles.iter_mut().find(|t| t.tile_type == "Weapon Mount").unwrap().coord = HexCoord::new(2, 0);
        a.coord = HexCoord::new(1, 0);
        amped.tiles.push(a);
        assert!(
            drone_shot(&amped, 0.0).unwrap().damage > drone_shot(&starter_loadout(1), 0.0).unwrap().damage,
            "an amplifier in the field makes the drone hit harder"
        );
    }

    #[test]
    fn a_bay_made_or_loaded_carries_a_field_that_survives_save_and_load() {
        let t = Tile::fresh("Drone Bay", 3);
        assert_eq!(t.loadout.as_ref().map(|l| l.hexes.len()), Some(FIELD_HEXES[3]));
        let mut b = build_with(&[(2, 3)]);
        let l = b.parts[0].tiles.iter_mut().find(|t| t.tile_type == "Drone Bay").unwrap().loadout.as_mut().unwrap();
        let mut amp = Tile::fresh("Amplifier", 0);
        amp.coord = HexCoord::new(0, -1);
        l.tiles.push(amp);
        let back = crate::load::parse_build(&crate::save::to_json(&b)).unwrap();
        let lb = back.parts[0].tiles.iter().find(|t| t.tile_type == "Drone Bay").unwrap().loadout.as_ref().unwrap();
        assert_eq!(lb.hexes.len(), FIELD_HEXES[3]);
        assert!(lb.tiles.iter().any(|t| t.tile_type == "Amplifier"), "the edit is in the saved field");
        assert!(lb.tiles.iter().all(|t| t.loadout.is_none()));
    }
}
