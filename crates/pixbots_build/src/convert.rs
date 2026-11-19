//! Convert a Pixbots-G build into the sequel's model: G's seven parts become the "standard" armature, and every G tile becomes a
//! single-cell module placement ("g:<tile type>"). Every existing G save and loadout therefore loads; unplaced cells are free armour.

use crate::model::Build;
use pixbots3d_core::{Armature, AttachPoint, FootprintKind, Locomotion, PartSpec, Placement, Symmetry};
use pixbots_core::hex::HexCoord;

pub const STANDARD_ID: &str = "standard";

/// The torso's Link tiles say which part plugs in where; every other part's Intake / Torso Return tile plugs it back into the torso (slot 1).
pub fn armature_from_build(b: &Build) -> Armature {
    let parts = b
        .parts
        .iter()
        .map(|p| {
            let mut attach: Vec<AttachPoint> = Vec::new();
            for t in &p.tiles {
                // Only real Link tiles point at another part; other tiles carry target_slot 0 in G saves.
                let link_to = t.target_slot.filter(|s| (1..=8).contains(s) && t.tile_type.contains("Link"));
                if let Some(to) = link_to {
                    if p.hexes.contains(&t.coord) {
                        attach.push(AttachPoint { cell: t.coord, to_slot: to });
                    }
                } else if p.slot as u8 != 1 && (t.tile_type.contains("Intake") || t.tile_type.contains("Torso Return")) && p.hexes.contains(&t.coord) {
                    attach.push(AttachPoint { cell: t.coord, to_slot: 1 });
                }
            }
            PartSpec { slot: p.slot as u8, cells: p.hexes.clone(), attach, upgrade_cap: 0 }
        })
        .collect();
    Armature { id: STANDARD_ID.into(), name: "Standard".into(), locomotion: Locomotion::Legs, symmetry: Symmetry::MirrorLeftRight, parts }
}

/// One single-cell placement per G tile, with its slot.
pub fn placements_from_build(b: &Build) -> Vec<(u8, Placement)> {
    let mut out = Vec::new();
    for p in &b.parts {
        for t in &p.tiles {
            out.push((p.slot as u8, Placement { module: format!("g:{}", t.tile_type), kind: FootprintKind::Single, anchor: HexCoord::new(t.coord.q, t.coord.r), rotation: 0 }));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::load::load_build;
    use pixbots3d_core::{validate_placement, Footprint};
    use std::collections::{HashMap, HashSet};

    #[test]
    fn real_g_loadout_converts_to_a_valid_armature_with_valid_placements() {
        let Some(home) = std::env::var_os("HOME") else { return };
        for name in ["loadouts/full_auto.json", "loadouts/full_myth80.json"] {
            let p = std::path::Path::new(&home).join(".local/share/godot/app_userdata/Pixbots-G").join(name);
            if !p.exists() {
                continue;
            }
            let b = load_build(p.to_str().unwrap()).unwrap();
            let arm = armature_from_build(&b);
            arm.validate().unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(arm.parts.len(), b.parts.len(), "{name}");
            // The torso should expose attach points for the other parts (arms, legs, head, backpack).
            assert!(arm.part(1).unwrap().attach.len() >= 4, "{name}: torso attach points");
            // Every tile places cleanly on its own part with no overlaps.
            let mut occupied: HashMap<u8, HashSet<HexCoord>> = HashMap::new();
            let single = Footprint::new(FootprintKind::Single);
            let mut n = 0;
            for (slot, pl) in placements_from_build(&b) {
                let cells: HashSet<HexCoord> = arm.part(slot).unwrap().cells.iter().copied().collect();
                let occ = occupied.entry(slot).or_default();
                let covered = validate_placement(&cells, occ, &single, pl.anchor, pl.rotation).unwrap_or_else(|e| panic!("{name} slot {slot}: {e:?}"));
                occ.extend(covered);
                n += 1;
            }
            assert_eq!(n, b.tile_count(), "{name}");
        }
    }

    #[test]
    fn standard_armature_totals_match_the_build() {
        let b = crate::load::parse_build(
            r#"{"components":{"1":{"slot_type":1,"valid_hexes":[{"q":0,"r":0},{"q":1,"r":0}],
            "tiles":[{"tile_type":"Right Arm Link","q":1,"r":0,"target_slot":3,"is_fixed":true}]},
            "3":{"slot_type":3,"valid_hexes":[{"q":0,"r":0}],"tiles":[{"tile_type":"Energy Intake","q":0,"r":0}]}}}"#,
        )
        .unwrap();
        let a = armature_from_build(&b);
        assert_eq!(a.total_cells(), 3);
        assert_eq!(a.part(1).unwrap().attach[0].to_slot, 3);
        assert_eq!(a.part(3).unwrap().attach[0].to_slot, 1);
    }
}
