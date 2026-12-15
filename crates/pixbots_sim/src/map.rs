//! The map as a list of table rectangles. Movement clamps to their union, the pillar lattice covers them, and enemies spawn on them.
//! A rectangle has a centre, half sizes along its own axes, and a yaw (the same convention as bot yaw: local -> world is
//! `[x*c - z*s, x*s + z*c]`), so a table can be rotated onto the end of the others to make an L.

use pixbots_dmath::Det as _;
use crate::projectile::Pillar;
use crate::rng::Rng;

/// Table 8 ft x 4 ft = 2438 x 1219 mm = ~975 x 488 m.
pub const TABLE_HALF_X: f32 = 487.5;
pub const TABLE_HALF_Z: f32 = 243.8;
/// Height of the wall round the table edge (the shop room draws it). Bots are held on the table by the map clamp, so no jump clears it;
/// shots below this height stop at the edge.
pub const TABLE_WALL_HEIGHT: f32 = 90.0;

/// Pillar lattice spacing and the margin kept between a pillar and a table edge.
const PILLAR_STEP: [f32; 2] = [100.0, 80.0];
const PILLAR_EDGE: f32 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TableRect {
    pub centre: [f32; 2],
    pub half: [f32; 2],
    pub yaw: f32,
}

impl TableRect {
    pub fn table(cx: f32, cz: f32, yaw: f32) -> TableRect {
        TableRect { centre: [cx, cz], half: [TABLE_HALF_X, TABLE_HALF_Z], yaw }
    }

    fn to_local(&self, x: f32, z: f32) -> [f32; 2] {
        let (s, c) = self.yaw.dsin_cos();
        let (dx, dz) = (x - self.centre[0], z - self.centre[1]);
        [dx * c + dz * s, -dx * s + dz * c]
    }

    pub fn to_world(&self, lx: f32, lz: f32) -> [f32; 2] {
        let (s, c) = self.yaw.dsin_cos();
        [self.centre[0] + lx * c - lz * s, self.centre[1] + lx * s + lz * c]
    }

    /// Whether (x, z) lies on the rectangle shrunk by `inset` metres on every side.
    pub fn contains(&self, x: f32, z: f32, inset: f32) -> bool {
        let l = self.to_local(x, z);
        l[0].abs() <= self.half[0] - inset && l[1].abs() <= self.half[1] - inset
    }

    /// The nearest point on the rectangle (itself, if inside).
    fn nearest(&self, x: f32, z: f32) -> [f32; 2] {
        self.nearest_inset(x, z, 0.0)
    }

    /// The nearest point on the rectangle shrunk by `inset` metres on every side.
    fn nearest_inset(&self, x: f32, z: f32, inset: f32) -> [f32; 2] {
        let l = self.to_local(x, z);
        let (hx, hz) = ((self.half[0] - inset).max(0.0), (self.half[1] - inset).max(0.0));
        self.to_world(l[0].clamp(-hx, hx), l[1].clamp(-hz, hz))
    }

    pub fn area(&self) -> f32 {
        4.0 * self.half[0] * self.half[1]
    }
}

/// The playable map: the union of its table rectangles.
#[derive(Clone, Debug, PartialEq)]
pub struct MapLayout {
    pub rects: Vec<TableRect>,
}

impl MapLayout {
    /// A single 8 ft x 4 ft table centred on the origin.
    pub fn single() -> MapLayout {
        MapLayout::grid(1, 1)
    }

    /// `tx` x `tz` tables pushed together, centred on the origin (clamped to 1..=8 each way).
    pub fn grid(tx: u32, tz: u32) -> MapLayout {
        let (tx, tz) = (tx.clamp(1, 8) as i32, tz.clamp(1, 8) as i32);
        let mut rects = Vec::new();
        for ix in 0..tx {
            for iz in 0..tz {
                let cx = (ix as f32 - (tx - 1) as f32 * 0.5) * TABLE_HALF_X * 2.0;
                let cz = (iz as f32 - (tz - 1) as f32 * 0.5) * TABLE_HALF_Z * 2.0;
                rects.push(TableRect::table(cx, cz, 0.0));
            }
        }
        MapLayout { rects }
    }

    /// An L: two tables side by side along x, and a third turned a quarter turn onto the +x end, flush with the -z edge so it runs off in +z.
    pub fn l_shape() -> MapLayout {
        let end_x = 2.0 * TABLE_HALF_X + TABLE_HALF_Z; // the turned table is 2 * TABLE_HALF_Z wide in x
        MapLayout {
            rects: vec![
                TableRect::table(-TABLE_HALF_X, 0.0, 0.0),
                TableRect::table(TABLE_HALF_X, 0.0, 0.0),
                TableRect::table(end_x, -TABLE_HALF_Z + TABLE_HALF_X, std::f32::consts::FRAC_PI_2),
            ],
        }
    }

    pub fn contains(&self, x: f32, z: f32) -> bool {
        self.rects.iter().any(|r| r.contains(x, z, 0.0))
    }

    /// Keep a point on the map and `inset` metres away from every table edge it can be near (a bot's body reaches that far from its centre, so a bot clamped to the
    /// bare edge would have half its body in the wall, where every shot to or from it is stopped by the wall). Unchanged if it is already that far inside;
    /// a point outside, or in the margin, is moved to the nearest point `inset` inside the nearest table. With `inset` 0 this is `clamp`.
    pub fn clamp_inset(&self, x: f32, z: f32, inset: f32) -> [f32; 2] {
        if inset <= 0.0 {
            return self.clamp(x, z);
        }
        if self.rects.iter().any(|r| r.contains(x, z, inset)) {
            return [x, z];
        }
        let mut best = [x, z];
        let mut best_d = f32::INFINITY;
        for r in &self.rects {
            let p = r.nearest_inset(x, z, inset);
            let d = (p[0] - x).powi(2) + (p[1] - z).powi(2);
            if d < best_d {
                best_d = d;
                best = p;
            }
        }
        best
    }

    /// Keep a point on the map: unchanged if it is on a table, else the nearest point of the nearest table (so a bot slides along edges).
    pub fn clamp(&self, x: f32, z: f32) -> [f32; 2] {
        if self.contains(x, z) {
            return [x, z];
        }
        let mut best = [x, z];
        let mut best_d = f32::INFINITY;
        for r in &self.rects {
            let p = r.nearest(x, z);
            let d = (p[0] - x).powi(2) + (p[1] - z).powi(2);
            if d < best_d {
                best_d = d;
                best = p;
            }
        }
        best
    }

    /// Half the size of the bounding box about the origin (x, z): for the renderer's far plane and culling.
    pub fn half_extents(&self) -> [f32; 2] {
        let mut e = [0.0f32; 2];
        for r in &self.rects {
            for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let p = r.to_world(sx * r.half[0], sz * r.half[1]);
                e[0] = e[0].max(p[0].abs());
                e[1] = e[1].max(p[1].abs());
            }
        }
        e
    }

    /// The pillar lattice (100 m x 80 m, heights 14..46 m) over every table, skipping the spawn point at the origin. One shared lattice, so
    /// tables pushed together get no doubled pillars at the seams.
    pub fn pillars(&self) -> Vec<Pillar> {
        let e = self.half_extents();
        let (nx, nz) = ((e[0] / PILLAR_STEP[0]).floor() as i32, (e[1] / PILLAR_STEP[1]).floor() as i32);
        let mut v = Vec::new();
        for ix in -nx..=nx {
            for iz in -nz..=nz {
                let (x, z) = (ix as f32 * PILLAR_STEP[0], iz as f32 * PILLAR_STEP[1]);
                if (ix == 0 && iz == 0) || !self.rects.iter().any(|r| r.contains(x, z, PILLAR_EDGE)) {
                    continue;
                }
                let h = 14.0 + ((ix * 7 + iz * 13).rem_euclid(5) as f32) * 8.0;
                v.push(Pillar { center: [x, h * 0.5, z], half: [5.0, h * 0.5, 5.0] });
            }
        }
        v
    }

    /// A random spot on the map, kept 15% in from table edges; tables are picked in proportion to their area.
    pub fn random_spot(&self, r: &mut Rng) -> [f32; 2] {
        let total: f32 = self.rects.iter().map(TableRect::area).sum();
        let mut pick = r.next_f32() * total;
        let mut rect = &self.rects[self.rects.len() - 1];
        for t in &self.rects {
            if pick < t.area() {
                rect = t;
                break;
            }
            pick -= t.area();
        }
        let (u, w) = (r.next_f32() * 2.0 - 1.0, r.next_f32() * 2.0 - 1.0);
        rect.to_world(u * rect.half[0] * 0.85, w * rect.half[1] * 0.85)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::SimRng;

    #[test]
    fn a_grid_matches_the_old_single_and_multi_table_sizes() {
        assert_eq!(MapLayout::single().half_extents(), [TABLE_HALF_X, TABLE_HALF_Z]);
        assert_eq!(MapLayout::grid(2, 2).half_extents(), [TABLE_HALF_X * 2.0, TABLE_HALF_Z * 2.0]);
        assert_eq!(MapLayout::grid(0, 99).rects.len(), 8, "clamped to 1 x 8");
        assert_eq!(MapLayout::single().pillars().len(), 9 * 5 - 1, "a single table keeps its 9 x 5 pillar grid");
    }

    #[test]
    fn the_l_has_three_tables_that_touch_and_leave_a_notch() {
        let l = MapLayout::l_shape();
        assert_eq!(l.rects.len(), 3);
        // on the arms, and on the turned table's far end
        assert!(l.contains(0.0, 0.0) && l.contains(-900.0, 200.0) && l.contains(900.0, -200.0));
        assert!(l.contains(1200.0, 600.0), "the turned table runs off in +z");
        // the notch (inside the bounding box of the L but off every table) and the outside are not map
        assert!(!l.contains(-900.0, 600.0) && !l.contains(0.0, 400.0), "the corner opposite the turned table is empty");
        assert!(!l.contains(1600.0, 0.0));
        // the turned table joins the arm: a point on the seam is on both
        assert!(l.contains(975.0, 0.0) && l.contains(990.0, 0.0));
    }

    #[test]
    fn clamp_keeps_points_on_the_union_and_slides_along_edges() {
        let l = MapLayout::l_shape();
        assert_eq!(l.clamp(10.0, 20.0), [10.0, 20.0], "on the map: unchanged");
        let p = l.clamp(0.0, 400.0); // off the long edge (z = 243.8)
        assert!((p[0] - 0.0).abs() < 1e-3 && (p[1] - TABLE_HALF_Z).abs() < 1e-3, "pulled to the nearest edge point: {p:?}");
        let q = l.clamp(1600.0, 100.0); // off the turned table's far side
        assert!(l.rects.iter().any(|r| r.contains(q[0], q[1], -0.01)) && q[0] < 1463.0, "{q:?}");
        for (x, z) in [(-5000.0, -5000.0), (5000.0, 5000.0), (3000.0, -300.0), (-1200.0, 900.0)] {
            let c = l.clamp(x, z);
            assert!(l.rects.iter().any(|r| r.contains(c[0], c[1], -0.01)), "({x},{z}) -> {c:?} is on a table");
        }
    }

    #[test]
    fn pillars_stand_on_every_table_and_never_off_the_map() {
        let l = MapLayout::l_shape();
        let p = l.pillars();
        assert!(p.iter().all(|b| l.contains(b.center[0], b.center[2]) && (b.center[1] - b.half[1]).abs() < 1e-4));
        let on_turned = p.iter().filter(|b| b.center[0] > 990.0).count();
        assert!(on_turned >= 8, "the turned table has pillars too: {on_turned}");
        assert!(p.iter().any(|b| b.center[0] < -400.0) && p.iter().any(|b| b.center[2] > 300.0));
    }

    #[test]
    fn random_spots_are_on_the_map_and_reach_every_table() {
        let l = MapLayout::l_shape();
        let mut rng = SimRng::new(7);
        let r = rng.stream("spawn");
        let mut seen = [false; 3];
        for _ in 0..300 {
            let s = l.random_spot(r);
            assert!(l.contains(s[0], s[1]));
            for (k, t) in l.rects.iter().enumerate() {
                seen[k] |= t.contains(s[0], s[1], 0.0);
            }
        }
        assert!(seen.iter().all(|&b| b), "{seen:?}");
    }
}
