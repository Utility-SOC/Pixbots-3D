//! The solid each maker builds a part to (the owner, 2026-12-29: "new layouts are the answer").
//!
//! The six sides of a hex are the six faces of its cube (`mesh::fold_cell`): east and west are right and left, south-east and north-west are back and
//! front, north-east and south-west are up and down. So a part's hex field folds into three sheets that cross at its middle hex: its outline seen
//! from the front, from the side and from above. A field makes a good body when those three outlines are, and `partgen` therefore grows a field in
//! cubes, not on the flat grid: the next hex is the one whose cube lies deepest in the maker's solid. The armour between the sheets (`armour`) is
//! the same solid, as large as the field reaches. Only `+ - * /` and `sqrt`: every machine must build the same body.

use crate::mesh::fold_cell;
use crate::model::BodySlot;
use pixbots_core::hex::HexCoord;

type Cell = [i32; 3];

/// How far out a point is in a maker's solid: 1 is on its skin. `p` is measured in half sizes along each axis (x across, y up, z front to back).
pub fn reach(maker: usize, p: [f32; 3]) -> f32 {
    let [x, y, z] = p.map(f32::abs);
    let (most, all, ball) = (x.max(y).max(z), x + y + z, (x * x + y * y + z * z).sqrt());
    match maker {
        // Farsight: a barrel standing on end
        0 => (x * x + z * z).sqrt().max(y),
        // Aegis: a block with its corners cut
        1 => most.max(all / 2.3),
        // Shadow: facets that meet in edges, no face square to anything
        2 => (all / 1.75).max(most),
        // Velocity: a sleek ellipsoid
        3 => ball * 0.95,
        // Keeneye: a smooth pod, fuller than a ball
        4 => (ball * 0.85).max(most),
        // Prime: a crate
        5 => most,
        // Gridwork: a cube with its edges mitred
        6 => most.max(all / 2.6),
        // Heartwood: a trunk, round but thick
        _ => ball * 0.88,
    }
}

/// The proportions a part is grown to.
#[derive(Clone, Copy)]
pub struct Shape {
    maker: usize,
    middle: [f32; 3],
    half: [f32; 3],
}

impl Shape {
    /// What `maker` builds for `slot`. A limb is as long as the `skeleton` (its plumbing) asks for.
    pub fn of(slot: BodySlot, maker: usize, skeleton: &[HexCoord]) -> Shape {
        // sleek makers build tall and narrow, Aegis broad
        let (across, up) = match maker {
            0 => (0.85, 1.3),
            1 => (1.15, 1.0),
            3 => (0.85, 1.25),
            _ => (1.0, 1.0),
        };
        let body = |x: f32, y: f32, z: f32| Shape { maker, middle: [0.0; 3], half: [x * across, y * up, z] };
        match slot {
            BodySlot::Torso => body(1.25, 1.2, 0.85),
            BodySlot::Backpack => body(1.0, 1.15, 1.1),
            BodySlot::Head | BodySlot::Drone => body(1.0, 0.9, 1.0),
            BodySlot::LeftArm | BodySlot::RightArm | BodySlot::LeftLeg | BodySlot::RightLeg => {
                let long = usize::from(slot.is_leg());
                let along = skeleton.iter().map(|h| fold_cell(*h)[long]);
                let (lo, hi) = (along.clone().min().unwrap_or(0) as f32, along.max().unwrap_or(0) as f32);
                let mut s = Shape { maker, middle: [0.0; 3], half: [1.0 * across; 3] };
                s.middle[long] = (lo + hi) * 0.5;
                s.half[long] = (hi - lo) * 0.5 + 0.6;
                s
            }
        }
    }

    /// How little a maker wants `h` in the field: how far out its cube lies, and the maker's own mark on the grid.
    pub fn cost(&self, h: HexCoord, noise: f32) -> f32 {
        let c = fold_cell(h);
        let out = reach(self.maker, [0, 1, 2].map(|k| (c[k] as f32 - self.middle[k]) / self.half[k]));
        let [a, b, z] = c.map(i32::abs);
        let (least, all) = (
            if a == 0 {
                b.min(z)
            } else if b == 0 {
                a.min(z)
            } else {
                a.min(b)
            },
            a + b + z,
        );
        out + match self.maker {
            // a hollow beside the middle
            2 => (if least == 1 && all <= 3 { 1.1 } else { 0.0 }) + noise * 0.03,
            // a honeycomb: every third hex off the middle lines a hole
            6 => (if least > 0 && (h.q + 2 * h.r).rem_euclid(3) == 0 { 1.1 } else { 0.0 }) + noise * 0.03,
            // rough bark
            7 => noise * 0.55,
            _ => noise * 0.03,
        }
    }
}

/// The deepest armour is laid from front to back in a chest, in cubes either side of its middle: the hexes may reach further, plain plate does not.
const CHEST_DEEP: i32 = 1;
/// A chassis of this many hexes is a cube deeper.
const BIG_CHEST: usize = 28;
/// The same behind a pack's middle.
const PACK_DEEP: i32 = 1;

/// The armour cubes between the three sheets of a folded field: the maker's solid, as large as the field itself reaches. In the fold's own cells.
pub fn armour(slot: BodySlot, maker: usize, field: &[HexCoord]) -> Vec<Cell> {
    let own: std::collections::BTreeSet<Cell> = field.iter().map(|h| fold_cell(*h)).collect();
    let Some(first) = own.first().copied() else { return Vec::new() };
    let (mut lo, mut hi) = (first, first);
    for c in &own {
        for k in 0..3 {
            lo[k] = lo[k].min(c[k]);
            hi[k] = hi[k].max(c[k]);
        }
    }
    let trunk = matches!(slot, BodySlot::Torso | BodySlot::Backpack);
    if trunk {
        // the same left and right, however the hexes fall
        let x = hi[0].max(-lo[0]);
        (lo[0], hi[0]) = (-x, x);
    }
    if trunk || matches!(slot, BodySlot::Head) {
        // no larger than this many hexes fold to when they are laid close: a hex far out stands out of the body, it does not swell it
        let size = (1..).find(|h| 1 + 6 * h + 6 * h * h >= field.len() as i32 * 4 / 5).unwrap_or(1).max(if slot == BodySlot::Torso { 2 } else { 1 });
        for (k, most) in [size, size + 1, size].into_iter().enumerate() {
            (lo[k], hi[k]) = (lo[k].max(-most), hi[k].min(most));
        }
    }
    if slot == BodySlot::Torso {
        let deep = CHEST_DEEP + i32::from(field.len() >= BIG_CHEST);
        (lo[2], hi[2]) = (lo[2].max(-deep), hi[2].min(deep));
    }
    if slot == BodySlot::Backpack {
        // (forward it reaches the back it hangs on)
        hi[2] = hi[2].min(PACK_DEEP);
    }
    let middle = [0, 1, 2].map(|k| (lo[k] + hi[k]) as f32 * 0.5);
    let half = [0, 1, 2].map(|k| (hi[k] - lo[k]) as f32 * 0.5 + 0.45);
    let mut out = Vec::new();
    for x in lo[0]..=hi[0] {
        for y in lo[1]..=hi[1] {
            for z in lo[2]..=hi[2] {
                let c = [x, y, z];
                if !own.contains(&c) && reach(maker, [0, 1, 2].map(|k| (c[k] as f32 - middle[k]) / half[k])) <= 1.0 {
                    out.push(c);
                }
            }
        }
    }
    out
}
