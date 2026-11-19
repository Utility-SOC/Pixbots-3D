//! Armatures: the catalog entry a bot is built on. Defines each part's hex cells, where parts attach, symmetry and locomotion.

use pixbots_core::hex::HexCoord;
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Locomotion {
    Legs,
    Tracks,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Symmetry {
    None,
    MirrorLeftRight,
}

/// Where this part plugs into another (slot numbers as in G: 1 torso, 2/3 arms, 4/5 legs, 6 head, 7 backpack, 8 drone).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttachPoint {
    pub cell: HexCoord,
    pub to_slot: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartSpec {
    pub slot: u8,
    pub cells: Vec<HexCoord>,
    pub attach: Vec<AttachPoint>,
    /// How far cells of this part can be upgraded (0 = no upgrades yet).
    pub upgrade_cap: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Armature {
    pub id: String,
    pub name: String,
    pub locomotion: Locomotion,
    pub symmetry: Symmetry,
    pub parts: Vec<PartSpec>,
}

impl Armature {
    pub fn part(&self, slot: u8) -> Option<&PartSpec> {
        self.parts.iter().find(|p| p.slot == slot)
    }

    pub fn total_cells(&self) -> usize {
        self.parts.iter().map(|p| p.cells.len()).sum()
    }

    /// Structural sanity: unique slots, unique cells per part, attach cells inside their part, attach targets exist.
    pub fn validate(&self) -> Result<(), String> {
        let mut slots = HashSet::new();
        for p in &self.parts {
            if !slots.insert(p.slot) {
                return Err(format!("duplicate slot {}", p.slot));
            }
            let cells: HashSet<HexCoord> = p.cells.iter().copied().collect();
            if cells.len() != p.cells.len() {
                return Err(format!("slot {} has duplicate cells", p.slot));
            }
            if cells.is_empty() {
                return Err(format!("slot {} has no cells", p.slot));
            }
            for a in &p.attach {
                if !cells.contains(&a.cell) {
                    return Err(format!("slot {} attach cell {:?} is outside the part", p.slot, (a.cell.q, a.cell.r)));
                }
            }
        }
        for p in &self.parts {
            for a in &p.attach {
                if !slots.contains(&a.to_slot) {
                    return Err(format!("slot {} attaches to missing slot {}", p.slot, a.to_slot));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(slot: u8, cells: &[(i32, i32)], attach: &[((i32, i32), u8)]) -> PartSpec {
        PartSpec {
            slot,
            cells: cells.iter().map(|(q, r)| HexCoord::new(*q, *r)).collect(),
            attach: attach.iter().map(|((q, r), t)| AttachPoint { cell: HexCoord::new(*q, *r), to_slot: *t }).collect(),
            upgrade_cap: 0,
        }
    }

    fn arm() -> Armature {
        Armature {
            id: "t".into(),
            name: "t".into(),
            locomotion: Locomotion::Legs,
            symmetry: Symmetry::None,
            parts: vec![part(1, &[(0, 0), (1, 0)], &[((1, 0), 2)]), part(2, &[(0, 0), (0, 1)], &[((0, 0), 1)])],
        }
    }

    #[test]
    fn valid_armature_passes() {
        assert_eq!(arm().validate(), Ok(()));
        assert_eq!(arm().total_cells(), 4);
        assert!(arm().part(2).is_some());
    }

    #[test]
    fn broken_armatures_are_reported() {
        let mut a = arm();
        a.parts[0].attach[0].cell = HexCoord::new(9, 9);
        assert!(a.validate().unwrap_err().contains("outside"));
        let mut a = arm();
        a.parts[1].attach[0].to_slot = 7;
        assert!(a.validate().unwrap_err().contains("missing slot"));
        let mut a = arm();
        a.parts.push(part(2, &[(0, 0)], &[]));
        assert!(a.validate().unwrap_err().contains("duplicate slot"));
    }
}
