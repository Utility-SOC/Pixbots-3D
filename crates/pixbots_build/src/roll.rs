//! The garage roll: every hex of a part lies flat on the table as a hexagonal plate (the garage layout), and rolls up into the cube it
//! becomes in the mech (and back). The mapping is the fold itself: a real hex is the cell `fold_layout` placed it in, so each cell has two
//! homes, a flat plate position in the garage layout and a cube position in the folded bot. Cells with no hex of their own (fill, struts,
//! the pelvis, greebles) ride along with their nearest real hex and shrink away as the plates flatten.
//!
//! The animation is plain CPU maths per cell (`roll_vertices`), a few hundred cells per frame, so it needs no new vertex format and the
//! endpoints are exactly the static meshes: at `u = 0` the cube vertices equal the fold mesh, at `u = 1` only the flat plates remain.
//!
//! `u` is the unrolled amount: 0 = the mech, 1 = flat on the table.

use crate::chassis::Chassis;
use crate::mesh::{build_fold_ranges, category_color, hex_to_plane, tile_depth, CellRange, Vertex, HEX_FLAT};
use crate::model::{BodySlot, Build, Part};
use pixbots_core::hex::HexCoord;
use pixbots_dmath::Det as _;

/// Where parts without any plate park (metres above the table).
const PLATE_LIFT: f32 = 0.6;
/// Gap between parts on the garage table (metres).
const PART_GAP: f32 = 7.0;
/// How high a cell hops while it rolls (metres).
const HOP: f32 = 7.0;

#[derive(Clone, Debug)]
pub struct RollCell {
    pub slot: BodySlot,
    /// Where the cube sits in the folded mech, and where its plate lies in the garage layout (bot-local metres).
    pub fold_centre: [f32; 3],
    pub slab_centre: [f32; 3],
    /// 0..1: when this cell rolls relative to the others (0 = first when opening, 1 = last).
    pub delay: f32,
    /// The cube's geometry (frame, module details, greebles) relative to `fold_centre`. Empty for a cube buried inside the mech.
    pub cube: Vec<Vertex>,
    /// The flat hexagonal plate relative to `slab_centre`. Empty for cells with no hex of their own.
    pub plate: Vec<Vertex>,
    /// What the plate is, for the garage inspector (None for cells with no hex of their own).
    pub info: Option<PlateInfo>,
}

/// What a plate stands for: its hex, and the tile on it (name, G category 0-6, rarity 0-4) if any.
#[derive(Clone, Debug, PartialEq)]
pub struct PlateInfo {
    pub slot: BodySlot,
    pub hex: (i32, i32),
    pub tile: Option<(String, u8, u8)>,
}

#[derive(Clone, Debug, Default)]
pub struct RollMesh {
    pub cells: Vec<RollCell>,
    /// The most vertices `roll_vertices` can emit for the whole mesh at once (for sizing a GPU buffer).
    pub max_vertices: usize,
    /// Radius of the garage layout about the origin (metres), so a camera can frame it.
    pub layout_radius: f32,
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    smooth((x - a) / (b - a))
}

/// A flat pointy-top hexagonal prism: `radius` to the corners, `height` thick, standing on y = 0 around the origin (centre at mid-height).
fn hex_plate(out: &mut Vec<Vertex>, radius: f32, height: f32, colour: [f32; 3]) {
    let corner = |k: usize| {
        let a = (30.0 + 60.0 * k as f32).to_radians();
        [radius * a.dcos(), radius * a.dsin()]
    };
    let (y0, y1) = (-height * 0.5, height * 0.5);
    for k in 0..6 {
        let (a, b) = (corner(k), corner((k + 1) % 6));
        // top cap triangle (fan around the centre), facing +Y
        for p in [[0.0, y1, 0.0], [b[0], y1, b[1]], [a[0], y1, a[1]]] {
            out.push(Vertex { pos: p, normal: [0.0, 1.0, 0.0], color: colour });
        }
        // side quad, facing outward
        let mid = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
        let l = mid[0].dhypot(mid[1]).max(1e-6);
        let n = [mid[0] / l, 0.0, mid[1] / l];
        let side = [colour[0] * 0.8, colour[1] * 0.8, colour[2] * 0.8];
        for p in [[a[0], y0, a[1]], [b[0], y0, b[1]], [b[0], y1, b[1]], [a[0], y0, a[1]], [b[0], y1, b[1]], [a[0], y1, a[1]]] {
            out.push(Vertex { pos: p, normal: n, color: side });
        }
    }
}

/// Extents of a part's hexes in the plane: (centre x, centre y, width, height) in metres, including the hex's own size.
fn plane_extents(part: &Part) -> (f32, f32, f32, f32) {
    let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
    for h in &part.hexes {
        let (x, y) = hex_to_plane(*h);
        lo = [lo[0].min(x), lo[1].min(y)];
        hi = [hi[0].max(x), hi[1].max(y)];
    }
    if part.hexes.is_empty() {
        return (0.0, 0.0, HEX_FLAT, HEX_FLAT);
    }
    ((lo[0] + hi[0]) * 0.5, (lo[1] + hi[1]) * 0.5, hi[0] - lo[0] + HEX_FLAT, hi[1] - lo[1] + HEX_FLAT)
}

/// Garage layout: part anchors (x, z) on the table, in rows (arms with the torso between them, then the legs, then head and backpack),
/// centred on the origin. Parts never overlap: each row is packed edge to edge with `PART_GAP` between parts and rows.
fn garage_anchors(build: &Build) -> Vec<[f32; 2]> {
    let ext: Vec<(f32, f32, f32, f32)> = build.parts.iter().map(plane_extents).collect();
    let rows: [&[BodySlot]; 3] = [
        &[BodySlot::LeftArm, BodySlot::Torso, BodySlot::RightArm],
        &[BodySlot::LeftLeg, BodySlot::RightLeg],
        &[BodySlot::Head, BodySlot::Backpack, BodySlot::Drone],
    ];
    let mut anchors = vec![[0.0f32; 2]; build.parts.len()];
    let mut row_z = 0.0f32;
    let mut placed_rows: Vec<(f32, f32)> = Vec::new(); // (z centre, height)
    for row in rows {
        let members: Vec<usize> = (0..build.parts.len()).filter(|&i| row.contains(&build.parts[i].slot)).collect();
        if members.is_empty() {
            continue;
        }
        // keep the listed order within the row
        let mut members = members;
        members.sort_by_key(|&i| row.iter().position(|s| *s == build.parts[i].slot).unwrap_or(9));
        let row_h = members.iter().map(|&i| ext[i].3).fold(0.0, f32::max);
        let total: f32 = members.iter().map(|&i| ext[i].2).sum::<f32>() + PART_GAP * (members.len() as f32 - 1.0);
        let mut x = -total * 0.5;
        for &i in &members {
            anchors[i] = [x + ext[i].2 * 0.5, row_z + row_h * 0.5];
            x += ext[i].2 + PART_GAP;
        }
        placed_rows.push((row_z + row_h * 0.5, row_h));
        row_z += row_h + PART_GAP;
    }
    // centre the whole layout on z = 0
    let (zmin, zmax) = (0.0f32, row_z - PART_GAP);
    let mid = (zmin + zmax) * 0.5;
    for a in anchors.iter_mut() {
        a[1] -= mid;
    }
    anchors
}

/// Build the roll for a bot: one `RollCell` per cube of the folded mech.
pub fn build_roll(build: &Build, chassis: &Chassis) -> RollMesh {
    let mut ranges: Vec<Vec<CellRange>> = Vec::new();
    let meshes = build_fold_ranges(build, &chassis.style, &std::collections::HashSet::new(), Some(&mut ranges));
    let anchors = garage_anchors(build);
    let radius = (HEX_FLAT / 2.0) / (30.0f32).to_radians().dcos() - 0.07;
    let mut cells: Vec<RollCell> = Vec::new();
    let mut layout_radius = 0.0f32;
    for (i, part) in build.parts.iter().enumerate() {
        let (cx, cy, _, _) = plane_extents(part);
        let slab_of = |h: HexCoord| {
            let (x, y) = hex_to_plane(h);
            [anchors[i][0] + (x - cx), PLATE_LIFT, anchors[i][1] + (y - cy)]
        };
        // how far each real hex is from the part's centre, for the roll order
        let max_d = part
            .hexes
            .iter()
            .map(|h| {
                let (x, y) = hex_to_plane(*h);
                (x - cx).dhypot(y - cy)
            })
            .fold(1.0, f32::max);
        let first = cells.len();
        for &(h, _cell, centre, start, end) in &ranges[i] {
            let real = h.q != i32::MAX;
            let cube: Vec<Vertex> = meshes[i].verts[start..end]
                .iter()
                .map(|v| Vertex { pos: [v.pos[0] - centre[0], v.pos[1] - centre[1], v.pos[2] - centre[2]], normal: v.normal, color: v.color })
                .collect();
            let info = if real {
                Some(PlateInfo {
                    slot: part.slot,
                    hex: (h.q, h.r),
                    tile: part.tiles.iter().find(|t| t.coord == h).map(|t| (t.tile_type.clone(), t.category, t.rarity)),
                })
            } else {
                None
            };
            let (slab_centre, plate, delay) = if real {
                let (x, y) = hex_to_plane(h);
                let tile = part.tiles.iter().find(|t| t.coord == h);
                let (colour, height) = match tile {
                    Some(t) => (category_color(t), 0.5 + 0.35 * tile_depth(t)),
                    None => ([0.56, 0.60, 0.67], 0.45),
                };
                let mut plate = Vec::new();
                hex_plate(&mut plate, radius, height, colour);
                let mut centre = slab_of(h);
                centre[1] = height * 0.5 + 0.05; // the plate stands on the table
                (centre, plate, (((x - cx).dhypot(y - cy)) / max_d).clamp(0.0, 1.0))
            } else {
                ([0.0; 3], Vec::new(), 0.0) // filled in below from the nearest real hex
            };
            cells.push(RollCell { slot: part.slot, fold_centre: centre, slab_centre, delay, cube, plate, info });
        }
        // synthetic cells follow their nearest real hex (by fold distance) in the same part
        let reals: Vec<usize> = (first..cells.len()).filter(|&k| !cells[k].plate.is_empty()).collect();
        for k in first..cells.len() {
            if !cells[k].plate.is_empty() {
                continue;
            }
            let c = cells[k].fold_centre;
            let nearest = reals.iter().copied().min_by(|&a, &b| {
                let d =
                    |j: usize| (cells[j].fold_centre[0] - c[0]).powi(2) + (cells[j].fold_centre[1] - c[1]).powi(2) + (cells[j].fold_centre[2] - c[2]).powi(2);
                d(a).partial_cmp(&d(b)).unwrap_or(std::cmp::Ordering::Equal)
            });
            if let Some(n) = nearest {
                cells[k].slab_centre = cells[n].slab_centre;
                cells[k].delay = cells[n].delay;
            } else {
                cells[k].slab_centre = [anchors[i][0], PLATE_LIFT, anchors[i][1]];
            }
        }
    }
    for c in &cells {
        layout_radius = layout_radius.max(c.slab_centre[0].dhypot(c.slab_centre[2]));
    }
    let max_vertices = cells.iter().map(|c| c.cube.len() + c.plate.len()).sum();
    RollMesh { cells, max_vertices, layout_radius }
}

/// Which plate a ray from `origin` along `dir` (both in the garage layout's frame) lands on, if any: the nearest plate whose hexagon the ray
/// crosses at the plate's own height. Returns the cell index.
pub fn pick_plate(roll: &RollMesh, origin: [f32; 3], dir: [f32; 3]) -> Option<usize> {
    let mut best: Option<(f32, usize)> = None;
    for (i, c) in roll.cells.iter().enumerate() {
        if c.plate.is_empty() || dir[1].abs() < 1e-5 {
            continue;
        }
        let top = c.slab_centre[1] + c.plate.iter().map(|v| v.pos[1]).fold(f32::MIN, f32::max);
        let t = (top - origin[1]) / dir[1];
        if t <= 0.0 {
            continue;
        }
        let (px, pz) = (origin[0] + dir[0] * t - c.slab_centre[0], origin[2] + dir[2] * t - c.slab_centre[2]);
        if px.dhypot(pz) <= HEX_FLAT * 0.5 + 0.1 && best.map_or(true, |b| t < b.0) {
            best = Some((t, i));
        }
    }
    best.map(|b| b.1)
}

/// Where a cell is at unrolled amount `u`: progress (0 = cube, 1 = plate), centre, and the rotation matrix of its tumble.
fn cell_pose(cell: &RollCell, u: f32) -> (f32, [f32; 3], [[f32; 3]; 3]) {
    let p = smooth(((u - 0.45 * cell.delay) / 0.55).clamp(0.0, 1.0));
    let (f, s) = (cell.fold_centre, cell.slab_centre);
    let centre = [f[0] + (s[0] - f[0]) * p, f[1] + (s[1] - f[1]) * p + HOP * (std::f32::consts::PI * p).dsin(), f[2] + (s[2] - f[2]) * p];
    // tumble about the horizontal axis at right angles to the direction of travel, one full turn over the trip
    let (dx, dz) = (s[0] - f[0], s[2] - f[2]);
    let len = dx.dhypot(dz);
    let (ax, az) = if len > 1e-3 { (dz / len, -dx / len) } else { (1.0, 0.0) };
    let a = p * std::f32::consts::TAU;
    let (sn, cs) = a.dsin_cos();
    let t = 1.0 - cs;
    // Rodrigues for the axis (ax, 0, az)
    let r = [[cs + ax * ax * t, -az * sn, ax * az * t], [az * sn, cs, -ax * sn], [ax * az * t, ax * sn, cs + az * az * t]];
    (p, centre, r)
}

/// Emit this cell's geometry at unrolled amount `u` (cube while it is mostly folded, plate once it is mostly flat; each shrinks away at
/// the swap so the change hides inside the tumble).
pub fn roll_vertices(cell: &RollCell, u: f32, out: &mut Vec<Vertex>) {
    roll_vertices_hl(cell, u, false, out)
}

/// The same, with the plate picked in the garage drawn raised and brightened.
pub fn roll_vertices_hl(cell: &RollCell, u: f32, highlight: bool, out: &mut Vec<Vertex>) {
    roll_vertices_tint(cell, u, highlight, None, out)
}

/// The same, with the flat plate washed toward `tint` once the plates lie flat (the garage's energy view). The cube is never tinted.
pub fn roll_vertices_tint(cell: &RollCell, u: f32, highlight: bool, tint: Option<[f32; 3]>, out: &mut Vec<Vertex>) {
    let (p, centre, r) = cell_pose(cell, u);
    let lift = if highlight && u > 0.98 { 0.9 } else { 0.0 };
    let centre = [centre[0], centre[1] + lift, centre[2]];
    // a cross-fade of size while it tumbles: the cube shrinks into the plate as the plate grows out of it
    let morph = smoothstep(0.3, 0.7, p);
    let cube_scale = if cell.plate.is_empty() { 1.0 - smoothstep(0.3, 0.5, p) } else { 1.0 - morph };
    let plate_scale = if cell.plate.is_empty() { 0.0 } else { morph };
    for (which, (verts, scale)) in [(&cell.cube, cube_scale), (&cell.plate, plate_scale)].into_iter().enumerate() {
        if scale < 0.002 {
            continue;
        }
        let wash = if which == 1 && u > 0.98 { tint } else { None };
        for v in verts.iter() {
            let q = [v.pos[0] * scale, v.pos[1] * scale, v.pos[2] * scale];
            let rot = |m: [f32; 3]| {
                [
                    r[0][0] * m[0] + r[0][1] * m[1] + r[0][2] * m[2],
                    r[1][0] * m[0] + r[1][1] * m[1] + r[1][2] * m[2],
                    r[2][0] * m[0] + r[2][1] * m[1] + r[2][2] * m[2],
                ]
            };
            let w = rot(q);
            let base = match wash {
                Some(t) => [v.color[0] * 0.25 + t[0] * 0.75, v.color[1] * 0.25 + t[1] * 0.75, v.color[2] * 0.25 + t[2] * 0.75],
                None => v.color,
            };
            let c = if highlight && u > 0.98 { [(base[0] * 0.6 + 0.5).min(1.0), (base[1] * 0.6 + 0.5).min(1.0), (base[2] * 0.6 + 0.5).min(1.0)] } else { base };
            out.push(Vertex { pos: [centre[0] + w[0], centre[1] + w[1], centre[2] + w[2]], normal: rot(v.normal), color: c });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::load::parse_build;
    use crate::mesh::{build_meshes, MeshMode};

    fn build() -> Build {
        // a torso with a core, two arms, two legs and a head: enough parts to exercise the layout
        parse_build(
            r#"{"components":{
            "1":{"slot_type":1,"valid_hexes":[{"q":0,"r":0},{"q":1,"r":0},{"q":-1,"r":0},{"q":0,"r":1},{"q":0,"r":-1},{"q":1,"r":-1},{"q":-1,"r":1}],
                 "tiles":[{"tile_type":"Core Reactor","category":4,"q":0,"r":0}]},
            "2":{"slot_type":2,"valid_hexes":[{"q":0,"r":0},{"q":1,"r":0},{"q":2,"r":0}],"tiles":[{"tile_type":"Weapon Mount","category":5,"q":2,"r":0}]},
            "3":{"slot_type":3,"valid_hexes":[{"q":0,"r":0},{"q":1,"r":0},{"q":2,"r":0}],"tiles":[]},
            "4":{"slot_type":4,"valid_hexes":[{"q":0,"r":0},{"q":0,"r":1},{"q":0,"r":2}],"tiles":[]},
            "5":{"slot_type":5,"valid_hexes":[{"q":0,"r":0},{"q":0,"r":1},{"q":0,"r":2}],"tiles":[]},
            "6":{"slot_type":6,"valid_hexes":[{"q":0,"r":0},{"q":1,"r":0}],"tiles":[]}}}"#,
        )
        .unwrap()
    }

    fn real_hexes(b: &Build) -> usize {
        b.parts.iter().map(|p| p.hexes.len()).sum()
    }

    #[test]
    fn every_real_hex_has_a_plate_and_every_cube_is_accounted_for() {
        let b = build();
        let ch = Chassis::standard();
        let roll = build_roll(&b, &ch);
        let plates = roll.cells.iter().filter(|c| !c.plate.is_empty()).count();
        assert_eq!(plates, real_hexes(&b), "one plate per hex");
        let fold = build_meshes(&b, &ch, MeshMode::Fold);
        let fold_verts: usize = fold.iter().map(|m| m.verts.len()).sum();
        let cube_verts: usize = roll.cells.iter().map(|c| c.cube.len()).sum();
        assert_eq!(cube_verts, fold_verts, "the cells carry exactly the folded mech's geometry");
        assert!(roll.cells.iter().filter(|c| !c.plate.is_empty()).count() > 0 && roll.cells.iter().any(|c| !c.cube.is_empty()));
    }

    #[test]
    fn folded_is_the_mech_exactly_and_flat_is_only_plates() {
        let b = build();
        let ch = Chassis::standard();
        let roll = build_roll(&b, &ch);
        let fold = build_meshes(&b, &ch, MeshMode::Fold);
        // u = 0: the multiset of positions equals the fold mesh's
        let mut got: Vec<[i64; 3]> = Vec::new();
        for c in &roll.cells {
            let mut v = Vec::new();
            roll_vertices(c, 0.0, &mut v);
            assert_eq!(v.len(), c.cube.len(), "all cube vertices, no plate, when folded");
            got.extend(v.iter().map(|v| v.pos.map(|x| (x * 50.0 + 0.317).round() as i64)));
        }
        let mut want: Vec<[i64; 3]> = fold.iter().flat_map(|m| m.verts.iter().map(|v| v.pos.map(|x| (x * 50.0 + 0.317).round() as i64))).collect();
        got.sort();
        want.sort();
        assert_eq!(got, want, "u = 0 reproduces the folded mech");
        // u = 1: plates only, lying flat on the table
        for c in &roll.cells {
            let mut v = Vec::new();
            roll_vertices(c, 1.0, &mut v);
            assert_eq!(v.len(), c.plate.len(), "only the plate remains");
            assert!(v.iter().all(|v| v.pos[1] > 0.0 && v.pos[1] < 3.0), "plates lie on the table");
            if !c.plate.is_empty() {
                let mid = v.iter().fold([0.0f32; 3], |a, v| [a[0] + v.pos[0], a[1] + v.pos[1], a[2] + v.pos[2]]);
                let n = v.len() as f32;
                assert!(((mid[0] / n) - c.slab_centre[0]).abs() < 0.05 && ((mid[2] / n) - c.slab_centre[2]).abs() < 0.05, "plates centred on their slot");
            }
        }
    }

    #[test]
    fn garage_plates_never_overlap_and_the_layout_is_centred() {
        let b = build();
        let roll = build_roll(&b, &Chassis::standard());
        let plates: Vec<[f32; 3]> = roll.cells.iter().filter(|c| !c.plate.is_empty()).map(|c| c.slab_centre).collect();
        for (i, a) in plates.iter().enumerate() {
            for q in &plates[i + 1..] {
                let d = (a[0] - q[0]).dhypot(a[2] - q[2]);
                assert!(d >= HEX_FLAT - 1e-3, "two plates {d} m apart overlap: {a:?} {q:?}");
            }
        }
        let n = plates.len() as f32;
        let (mx, mz) = (plates.iter().map(|p| p[0]).sum::<f32>() / n, plates.iter().map(|p| p[2]).sum::<f32>() / n);
        assert!(mx.abs() < 6.0 && mz.abs() < 6.0, "centred on the origin: {mx} {mz}");
        assert!(roll.layout_radius > 5.0 && roll.layout_radius < 80.0);
    }

    #[test]
    fn mid_roll_is_finite_hops_up_and_never_larger_than_the_cell() {
        let b = build();
        let roll = build_roll(&b, &Chassis::standard());
        let mut high = 0.0f32;
        for k in 1..20 {
            let u = k as f32 / 20.0;
            let mut all = Vec::new();
            for c in &roll.cells {
                roll_vertices(c, u, &mut all);
            }
            assert!(all.len() <= roll.max_vertices);
            assert!(all.iter().all(|v| v.pos.iter().chain(v.normal.iter()).all(|x| x.is_finite())));
            high = high.max(all.iter().map(|v| v.pos[1]).fold(0.0, f32::max));
        }
        assert!(high > 8.0, "cells hop while they roll");
    }

    #[test]
    fn a_ray_picks_the_plate_under_it() {
        let b = build();
        let roll = build_roll(&b, &Chassis::standard());
        for (k, c) in roll.cells.iter().enumerate().filter(|(_, c)| !c.plate.is_empty()) {
            let target = [c.slab_centre[0], c.slab_centre[1], c.slab_centre[2]];
            // from 30 m up and 20 m back, aimed straight at the plate's centre
            let origin = [target[0], 30.0, target[2] + 20.0];
            let d = [target[0] - origin[0], target[1] - origin[1], target[2] - origin[2]];
            let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            assert_eq!(pick_plate(&roll, origin, [d[0] / len, d[1] / len, d[2] / len]), Some(k));
        }
        assert_eq!(pick_plate(&roll, [0.0, 30.0, 0.0], [0.0, 1.0, 0.0]), None, "looking up hits nothing");
        assert_eq!(pick_plate(&roll, [500.0, 30.0, 500.0], [0.0, -1.0, 0.0]), None, "off the layout hits nothing");
    }

    #[test]
    fn plates_know_what_they_are() {
        let b = build();
        let roll = build_roll(&b, &Chassis::standard());
        let infos: Vec<&PlateInfo> = roll.cells.iter().filter_map(|c| c.info.as_ref()).collect();
        assert_eq!(infos.len(), real_hexes(&b));
        assert!(infos.iter().any(|i| i.tile.as_ref().map_or(false, |t| t.0 == "Core Reactor")), "the reactor is labelled");
        assert!(infos.iter().any(|i| i.tile.is_none()), "empty hexes have no tile");
    }

    #[test]
    fn delays_order_the_roll_from_the_centre_out() {
        let b = build();
        let roll = build_roll(&b, &Chassis::standard());
        let torso: Vec<&RollCell> = roll.cells.iter().filter(|c| c.slot == BodySlot::Torso && !c.plate.is_empty()).collect();
        let core = torso.iter().min_by(|a, b| a.delay.partial_cmp(&b.delay).unwrap()).unwrap();
        assert!(core.delay < 0.01, "the part's centre hex rolls first");
        assert!(torso.iter().any(|c| c.delay > 0.9), "its outer hexes roll last");
        assert!(roll.cells.iter().all(|c| (0.0..=1.0).contains(&c.delay)));
    }
}
