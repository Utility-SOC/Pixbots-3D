//! Multi-hex module footprints: a set of hex offsets from an anchor (the anchor is always offset (0, 0)), rotatable in six steps.

use crate::hexmath::{add, rotate};
use pixbots_core::hex::{HexCoord, DIRECTIONS};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FootprintKind {
    Single,
    Line2,
    Line3,
    /// Three mutually adjacent hexes (a triangle).
    Tri3,
    /// Two triangles sharing an edge.
    Rhombus4,
    Bar4,
    /// Centre plus its six neighbours.
    Flower7,
}

pub const ALL_KINDS: [FootprintKind; 7] = [
    FootprintKind::Single,
    FootprintKind::Line2,
    FootprintKind::Line3,
    FootprintKind::Tri3,
    FootprintKind::Rhombus4,
    FootprintKind::Bar4,
    FootprintKind::Flower7,
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Footprint {
    pub kind: FootprintKind,
    offsets: Vec<HexCoord>,
}

impl Footprint {
    pub fn new(kind: FootprintKind) -> Footprint {
        let h = HexCoord::new;
        let offsets = match kind {
            FootprintKind::Single => vec![h(0, 0)],
            FootprintKind::Line2 => vec![h(0, 0), h(1, 0)],
            FootprintKind::Line3 => vec![h(0, 0), h(1, 0), h(2, 0)],
            FootprintKind::Tri3 => vec![h(0, 0), h(1, 0), h(0, 1)],
            FootprintKind::Rhombus4 => vec![h(0, 0), h(1, 0), h(0, 1), h(1, 1)],
            FootprintKind::Bar4 => vec![h(0, 0), h(1, 0), h(2, 0), h(3, 0)],
            FootprintKind::Flower7 => {
                let mut v = vec![h(0, 0)];
                v.extend_from_slice(&DIRECTIONS);
                v
            }
        };
        Footprint { kind, offsets }
    }

    pub fn len(&self) -> usize {
        self.offsets.len()
    }

    pub fn is_empty(&self) -> bool {
        self.offsets.is_empty()
    }

    /// The offsets as authored (rotation 0).
    pub fn offsets(&self) -> &[HexCoord] {
        &self.offsets
    }

    /// Offsets rotated `steps` x 60 degrees clockwise.
    pub fn rotated(&self, steps: u8) -> Vec<HexCoord> {
        self.offsets.iter().map(|o| rotate(*o, steps)).collect()
    }

    /// The grid cells covered when the anchor sits at `anchor` with `steps` rotation.
    pub fn cells_at(&self, anchor: HexCoord, steps: u8) -> Vec<HexCoord> {
        self.offsets.iter().map(|o| add(anchor, rotate(*o, steps))).collect()
    }

    /// Number of genuinely different orientations (a flower has 1, a line has 3 after mirroring is ignored: 6 as sets).
    pub fn distinct_orientations(&self) -> usize {
        let mut seen: Vec<Vec<HexCoord>> = Vec::new();
        for s in 0..6 {
            let mut v = self.rotated(s);
            v.sort_by_key(|h| (h.q, h.r));
            if !seen.contains(&v) {
                seen.push(v);
            }
        }
        seen.len()
    }

    /// Every cell touches the rest through hex adjacency (a footprint must be one connected module).
    pub fn is_connected(&self) -> bool {
        let mut seen = vec![self.offsets[0]];
        let mut i = 0;
        while i < seen.len() {
            for d in 0..6 {
                let n = seen[i].neighbor(d);
                if self.offsets.contains(&n) && !seen.contains(&n) {
                    seen.push(n);
                }
            }
            i += 1;
        }
        seen.len() == self.offsets.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_anchor() {
        let want = [1, 2, 3, 3, 4, 4, 7];
        for (k, n) in ALL_KINDS.iter().zip(want) {
            let f = Footprint::new(*k);
            assert_eq!(f.len(), n, "{k:?}");
            assert_eq!(f.offsets()[0], HexCoord::new(0, 0), "{k:?} anchor");
        }
    }

    #[test]
    fn every_footprint_is_connected_and_has_no_duplicate_cells() {
        for k in ALL_KINDS {
            let f = Footprint::new(k);
            assert!(f.is_connected(), "{k:?}");
            for r in 0..6 {
                let mut v = f.rotated(r);
                v.sort_by_key(|h| (h.q, h.r));
                v.dedup();
                assert_eq!(v.len(), f.len(), "{k:?} rot {r}");
            }
        }
    }

    #[test]
    fn rotation_keeps_footprints_connected_and_anchored() {
        for k in ALL_KINDS {
            let f = Footprint::new(k);
            for r in 0..6 {
                let rot = Footprint { kind: k, offsets: f.rotated(r) };
                assert!(rot.is_connected(), "{k:?} rot {r}");
                assert_eq!(rot.offsets()[0], HexCoord::new(0, 0));
            }
        }
    }

    #[test]
    fn orientation_counts_match_symmetry() {
        assert_eq!(Footprint::new(FootprintKind::Single).distinct_orientations(), 1);
        assert_eq!(Footprint::new(FootprintKind::Flower7).distinct_orientations(), 1);
        assert_eq!(Footprint::new(FootprintKind::Line3).distinct_orientations(), 6); // anchored at one end: 6 directions
        assert_eq!(Footprint::new(FootprintKind::Tri3).distinct_orientations(), 6);
    }

    #[test]
    fn cells_at_moves_with_the_anchor() {
        let f = Footprint::new(FootprintKind::Line3);
        let c = f.cells_at(HexCoord::new(5, -2), 0);
        assert_eq!(c, vec![HexCoord::new(5, -2), HexCoord::new(6, -2), HexCoord::new(7, -2)]);
        let c1 = f.cells_at(HexCoord::new(0, 0), 1); // E rotated once = SE
        assert_eq!(c1[1], HexCoord::new(0, 1));
    }
}
