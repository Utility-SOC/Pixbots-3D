//! Placing a module on a part: rotation, bounds, overlap, and the cost curve.

use crate::footprint::{Footprint, FootprintKind};
use pixbots_core::hex::HexCoord;
use pixbots_dmath::Det as _;
use std::collections::HashSet;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placement {
    pub module: String,
    pub kind: FootprintKind,
    pub anchor: HexCoord,
    pub rotation: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceError {
    /// A footprint cell falls outside the part's shape.
    OutsidePart(HexCoord),
    /// A footprint cell is already used by another module.
    Occupied(HexCoord),
}

/// Valid if every covered cell is inside the part and free. Returns the covered cells.
pub fn validate_placement(
    part_cells: &HashSet<HexCoord>,
    occupied: &HashSet<HexCoord>,
    fp: &Footprint,
    anchor: HexCoord,
    rotation: u8,
) -> Result<Vec<HexCoord>, PlaceError> {
    let cells = fp.cells_at(anchor, rotation);
    for c in &cells {
        if !part_cells.contains(c) {
            return Err(PlaceError::OutsidePart(*c));
        }
        if occupied.contains(c) {
            return Err(PlaceError::Occupied(*c));
        }
    }
    Ok(cells)
}

/// Cost (and, by the same curve, weight and output) of a module covering `cells` hexes. Mildly sub-linear so large modules are a
/// convenience and a silhouette, never a free discount worth abusing: 1 cell = base, 7 cells = about 5.4x base. To be tuned
/// with the solver and bench.
pub fn module_cost(base: f32, cells: usize) -> f32 {
    base * (cells.max(1) as f32).dpowf(0.87)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(w: i32, h: i32) -> HashSet<HexCoord> {
        let mut s = HashSet::new();
        for r in 0..h {
            for q in 0..w {
                s.insert(HexCoord::new(q - r / 2, r));
            }
        }
        s
    }

    #[test]
    fn valid_placement_returns_cells() {
        let part = rect(6, 5);
        let cells = validate_placement(&part, &HashSet::new(), &Footprint::new(FootprintKind::Line3), HexCoord::new(1, 1), 0).unwrap();
        assert_eq!(cells.len(), 3);
    }

    #[test]
    fn outside_and_occupied_are_rejected() {
        let part = rect(3, 3);
        let fp = Footprint::new(FootprintKind::Line3);
        assert!(matches!(validate_placement(&part, &HashSet::new(), &fp, HexCoord::new(2, 0), 0), Err(PlaceError::OutsidePart(_))));
        let mut occ = HashSet::new();
        occ.insert(HexCoord::new(1, 0));
        assert_eq!(validate_placement(&part, &occ, &fp, HexCoord::new(0, 0), 0), Err(PlaceError::Occupied(HexCoord::new(1, 0))));
    }

    #[test]
    fn rotation_changes_which_cells_are_covered() {
        let part = rect(8, 8);
        let fp = Footprint::new(FootprintKind::Tri3);
        let a = validate_placement(&part, &HashSet::new(), &fp, HexCoord::new(2, 3), 0).unwrap();
        let b = validate_placement(&part, &HashSet::new(), &fp, HexCoord::new(2, 3), 2).unwrap();
        assert_ne!(a, b);
    }

    #[test]
    fn cost_curve_is_monotonic_and_sublinear() {
        assert!((module_cost(10.0, 1) - 10.0).abs() < 1e-4);
        let mut last = 0.0;
        for n in 1..=12 {
            let c = module_cost(10.0, n);
            assert!(c > last);
            last = c;
        }
        assert!(module_cost(10.0, 7) < 70.0 && module_cost(10.0, 7) > module_cost(10.0, 3));
    }
}
