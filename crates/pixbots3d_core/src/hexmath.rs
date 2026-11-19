//! Hex helpers the sequel needs beyond `pixbots_core::hex`: rotation in 60 degree steps (clockwise, G's direction order).

use pixbots_core::hex::HexCoord;

/// Rotate a hex offset 60 degrees clockwise about the origin: E -> SE -> SW -> W -> NW -> NE -> E.
/// In cube coordinates (x, y, z) -> (-z, -x, -y); with x = q, z = r this is (q, r) -> (-r, q + r).
pub fn rotate60(h: HexCoord) -> HexCoord {
    HexCoord::new(-h.r, h.q + h.r)
}

pub fn rotate(h: HexCoord, steps: u8) -> HexCoord {
    let mut r = h;
    for _ in 0..(steps % 6) {
        r = rotate60(r);
    }
    r
}

pub fn add(a: HexCoord, b: HexCoord) -> HexCoord {
    HexCoord::new(a.q + b.q, a.r + b.r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pixbots_core::hex::DIRECTIONS;

    #[test]
    fn six_rotations_return_to_start() {
        let h = HexCoord::new(3, -1);
        assert_eq!(rotate(h, 6), h);
        assert_eq!(rotate(h, 0), h);
    }

    #[test]
    fn rotation_steps_through_directions_in_g_order() {
        for d in 0..6 {
            assert_eq!(rotate60(DIRECTIONS[d]), DIRECTIONS[(d + 1) % 6], "direction {d}");
        }
    }

    #[test]
    fn rotation_preserves_distance_from_origin() {
        let o = HexCoord::new(0, 0);
        for q in -4..=4 {
            for r in -4..=4 {
                let h = HexCoord::new(q, r);
                for s in 0..6 {
                    assert_eq!(rotate(h, s).distance(&o), h.distance(&o));
                }
            }
        }
    }
}
