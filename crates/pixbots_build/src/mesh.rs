//! Turns a `Build` into one static vertex array per body part: every valid hex becomes a hexagonal prism (a thin base
//! plate where nothing is built, a taller coloured block where a tile sits). 1 hex tile = 2 m flat-to-flat.
//!
//! The block depths and colours below are VISUAL stand-ins keyed on tile category/rarity/name. They are not game rules
//! (no weapon or stat comes from here); real per-tile weight and element tint arrive when the tile rules are ported.

use crate::chassis::{Chassis, Style};
use crate::model::{BodySlot, Build, Part, Tile};
use pixbots_core::hex::HexCoord;
use pixbots_dmath::Det as _;
use std::collections::HashSet;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
}

/// How hex tiles become blocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeshMode {
    /// Hexagonal prisms laid flat in the part's plane (exact hex layout, not cubes).
    Slab,
    /// One 2 m cube per hex; the hex's six sides become the cube's six faces (see `fold_cell`).
    Fold,
}

#[derive(Clone, Debug)]
pub struct PartMesh {
    pub slot: BodySlot,
    pub verts: Vec<Vertex>,
    /// For a shaped leg: where its joints sit, so a renderer can articulate it. Vertices above the hip (the pelvis) stay put.
    pub joints: Option<LegJoints>,
}

/// Joint heights of a leg in bot-local metres (ankle < knee < hip) and the hinge axis position (z) of the leg.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LegJoints {
    pub ankle: f32,
    pub knee: f32,
    pub hip: f32,
    pub pivot_z: f32,
}

/// Marks the hip bridge's cubes (each leg's half of the block both legs hang from), plated on the best legs.
const HIP: HexCoord = HexCoord { q: i32::MAX, r: i32::MAX - 4 };
const HIP_PLATE: HexCoord = HexCoord { q: i32::MAX, r: i32::MAX - 5 };
/// Marks the blanks under a short leg: drawn only.
const BLANK: HexCoord = HexCoord { q: i32::MAX, r: i32::MAX - 6 };
/// Marks the waist's cubes (the bottom of the torso, which the legs hang on) and the plate a better torso wears over them.
const WAIST_PLATE: HexCoord = HexCoord { q: i32::MAX, r: i32::MAX - 3 };
const WAIST: HexCoord = HexCoord { q: i32::MAX, r: i32::MAX - 1 };
/// Marks shape ornaments (shoulder caps, crests, horns): synthetic cubes drawn in the palette's accent colour.
const ACCENT: HexCoord = HexCoord { q: i32::MAX, r: i32::MAX - 2 };

/// Hex tile size: flat-to-flat 2 m, so circumradius = 1 / cos(30 deg).
pub const HEX_FLAT: f32 = 2.0;
/// How far (metres, from a cube's centre) a body kit may stand off the part's cubes: a cube is 2 m, so a kit stands about a metre proud of the voxel surface.
const KIT_REACH: f32 = 2.1;
const GAP: f32 = 0.07;

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn mul(a: [f32; 3], s: f32) -> [f32; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// Push a triangle, flipping the winding if needed so it faces `n` (counter-clockwise seen from outside).
fn tri(out: &mut Vec<Vertex>, a: [f32; 3], b: [f32; 3], c: [f32; 3], n: [f32; 3], color: [f32; 3]) {
    let facing = dot(cross(sub(b, a), sub(c, a)), n);
    let (b, c) = if facing < 0.0 { (c, b) } else { (b, c) };
    for p in [a, b, c] {
        out.push(Vertex { pos: p, normal: n, color });
    }
}

/// A hexagonal prism: base plane centred at `c` (normal `n`), extruded `depth` along `n`. `u`,`v` span the base plane.
fn prism(out: &mut Vec<Vertex>, c: [f32; 3], u: [f32; 3], v: [f32; 3], n: [f32; 3], depth: f32, radius: f32, color: [f32; 3]) {
    let corner = |k: usize, d: f32| -> [f32; 3] {
        let a = (30.0 + 60.0 * k as f32).to_radians();
        add(add(add(c, mul(u, radius * a.dcos())), mul(v, radius * a.dsin())), mul(n, d))
    };
    let top_c = add(c, mul(n, depth));
    let side = [color[0] * 0.78, color[1] * 0.78, color[2] * 0.78];
    for k in 0..6 {
        let k2 = (k + 1) % 6;
        tri(out, top_c, corner(k, depth), corner(k2, depth), n, color);
        // Back cap (faces into the body) so a slab is solid when seen from behind or inside.
        tri(out, c, corner(k, 0.0), corner(k2, 0.0), mul(n, -1.0), side);
        // Side quad, outward normal = middle of the two corners seen from the axis.
        let mid = add(corner(k, 0.0), corner(k2, 0.0));
        let nrm = {
            let m = sub(mid, mul(c, 2.0));
            let l = dot(m, m).sqrt().max(1e-6);
            mul(m, 1.0 / l)
        };
        tri(out, corner(k, 0.0), corner(k2, 0.0), corner(k2, depth), nrm, side);
        tri(out, corner(k, 0.0), corner(k2, depth), corner(k, depth), nrm, side);
    }
}

/// Bright, readable category palette (restomod: a little saturated, never dark).
pub(crate) fn category_color(t: &Tile) -> [f32; 3] {
    if t.tile_type == "Weapon Mount" || t.tile_type.contains("Missile") || t.tile_type.contains("Lance") {
        return [0.90, 0.28, 0.24];
    }
    if t.is_fixed || t.tile_type.contains("Link") || t.tile_type.contains("Return") || t.tile_type.contains("Intake") {
        return [0.62, 0.66, 0.72];
    }
    match t.category {
        0 => [0.32, 0.58, 0.86], // conduit
        1 => [0.20, 0.72, 0.66], // processor
        2 => [0.93, 0.78, 0.28], // storage
        3 => [0.62, 0.46, 0.86], // router
        4 => [0.96, 0.52, 0.16], // converter / core
        5 => [0.90, 0.28, 0.24], // output
        _ => [0.42, 0.78, 0.42], // special
    }
}

/// Visual extrusion depth in metres (stand-in until real tile weights are ported).
pub(crate) fn tile_depth(t: &Tile) -> f32 {
    let base = if t.tile_type == "Weapon Mount" || t.tile_type.contains("Missile") || t.tile_type.contains("Lance") {
        2.8
    } else if t.tile_type.contains("Core") || t.tile_type.contains("Reactor") {
        1.8
    } else if t.tile_type == "Amplifier" || t.tile_type == "Accumulator" {
        1.2
    } else {
        0.8
    };
    base + 0.14 * t.rarity as f32
}

/// Axial -> metres in the part plane (garage +y is down, so v is negated by the caller).
pub fn hex_to_plane(h: HexCoord) -> (f32, f32) {
    let x = HEX_FLAT * (h.q as f32 + h.r as f32 * 0.5);
    let y = HEX_FLAT * 0.866_025_4 * h.r as f32;
    (x, y)
}

fn is_limb(slot: BodySlot) -> bool {
    matches!(slot, BodySlot::LeftArm | BodySlot::RightArm | BodySlot::LeftLeg | BodySlot::RightLeg)
}

/// The hex where a limb attaches to the torso: the first hex, where every part with an Energy Intake begins (moving the intake moves energy, never the limb),
/// else its way back to the torso, else the first fixed sink, else the first hex in the list.
fn attach_hex(part: &Part) -> HexCoord {
    let first = HexCoord::new(0, 0);
    if part.hexes.contains(&first) && part.tiles.iter().any(|t| t.tile_type.contains("Intake")) {
        return first;
    }
    part.tiles
        .iter()
        .find(|t| t.tile_type.contains("Intake"))
        .or_else(|| part.tiles.iter().find(|t| t.tile_type.contains("Torso Return")))
        .map(|t| t.coord)
        .or_else(|| part.fixed_sinks.first().copied())
        .or_else(|| part.hexes.first().copied())
        .unwrap_or(HexCoord::new(0, 0))
}

fn build_part(part: &Part, chassis: &Chassis) -> PartMesh {
    let pl = chassis.placement(part.slot);
    let radius = (HEX_FLAT / 2.0) / (30.0f32).to_radians().dcos() - GAP;
    // Centre the part's footprint on its slot origin.
    let n = part.hexes.len().max(1) as f32;
    let (mut cx, mut cy) = (0.0, 0.0);
    for h in &part.hexes {
        let (x, y) = hex_to_plane(*h);
        cx += x;
        cy += y;
    }
    let (cx, cy) = (cx / n, cy / n);
    let mut verts = Vec::with_capacity(part.hexes.len() * 36 * 2);
    // Limbs hang vertically: if the part is longer along the plane's x axis than its y axis, lay x along world up instead,
    // with the attachment end (Energy Intake) at the top.
    let (mut xmin, mut xmax, mut ymin, mut ymax) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
    for h in &part.hexes {
        let (x, y) = hex_to_plane(*h);
        xmin = xmin.min(x);
        xmax = xmax.max(x);
        ymin = ymin.min(y);
        ymax = ymax.max(y);
    }
    let swapped = is_limb(part.slot) && (xmax - xmin) > (ymax - ymin) + 0.01;
    let ax = hex_to_plane(attach_hex(part)).0;
    let sgn = if (xmax - ax) < (ax - xmin) { 1.0 } else { -1.0 }; // attachment nearer the max end -> max end goes up
                                                                  // Garage +y points down on screen, so world "up" is -y in plane coordinates.
    let place = |h: HexCoord| -> [f32; 3] {
        let (x, y) = hex_to_plane(h);
        if swapped {
            add(add(pl.origin, mul(pl.up, (x - cx) * sgn)), mul(pl.right, y - cy))
        } else {
            add(add(pl.origin, mul(pl.right, x - cx)), mul(pl.up, -(y - cy)))
        }
    };
    let (u_axis, v_axis) = if swapped { (pl.up, pl.right) } else { (pl.right, pl.up) };
    for h in &part.hexes {
        let tile = part.tiles.iter().find(|t| t.coord == *h);
        let (depth, color) = match tile {
            Some(t) => (tile_depth(t), category_color(t)),
            None => (0.25, [0.55, 0.60, 0.66]),
        };
        prism(&mut verts, place(*h), u_axis, v_axis, pl.normal, depth, radius, color);
    }
    // Tiles outside the declared shape (multi-cell footprints) still get drawn so nothing silently vanishes.
    for t in part.tiles.iter().filter(|t| !part.hexes.contains(&t.coord)) {
        prism(&mut verts, place(t.coord), u_axis, v_axis, pl.normal, tile_depth(t), radius, category_color(t));
    }
    PartMesh { slot: part.slot, verts, joints: None }
}

/// Direction -> cube axis. Hex directions in G's order are E, SE, SW, W, NW, NE; the six cube faces are +X, +Z, -Y, -X, -Z, +Y,
/// so each hex neighbour of a tile lands on a different face of that tile's cube: a fully surrounded tile is wrapped by six cubes.
const DIR_AXIS: [[i32; 3]; 6] = [[1, 0, 0], [0, 0, 1], [0, -1, 0], [-1, 0, 0], [0, 0, -1], [0, 1, 0]];

/// Fold the hex plane into the cube lattice. Every hex lies in one of six 60-degree wedges between two adjacent hex
/// directions, (q, r) = a*d_i + b*d_{i+1} with a, b >= 0, and lands at a*axis_i + b*axis_{i+1}. Injective, and the six wedges share
/// their boundary rays, so the result is one connected sheet of cubes folded around the origin cube like the corner of a room.
pub fn fold_cell(h: HexCoord) -> [i32; 3] {
    let (q, r) = (h.q, h.r);
    // (a, b, i) for the wedge between direction i and i+1.
    let (a, b, i) = if q >= 0 && r >= 0 {
        (q, r, 0)
    } else if q <= 0 && r + q >= 0 {
        (r + q, -q, 1)
    } else if r >= 0 && q + r <= 0 {
        (r, -q - r, 2)
    } else if q <= 0 && r <= 0 {
        (-q, -r, 3)
    } else if q >= 0 && r + q <= 0 {
        (-r - q, q, 4)
    } else {
        (-r, q + r, 5)
    };
    let (d0, d1) = (DIR_AXIS[i], DIR_AXIS[(i + 1) % 6]);
    [a * d0[0] + b * d1[0], a * d0[1] + b * d1[1], a * d0[2] + b * d1[2]]
}

fn cuboid(out: &mut Vec<Vertex>, c: [f32; 3], size: [f32; 3], color: [f32; 3]) {
    cuboid_faces(out, c, size, color, [true; 6]);
}

/// Faces in order +Z, -Z, +X, -X, +Y, -Y; a `false` skips that face (buried against another cube).
fn cuboid_faces(out: &mut Vec<Vertex>, c: [f32; 3], size: [f32; 3], color: [f32; 3], draw: [bool; 6]) {
    let h = [size[0] * 0.5, size[1] * 0.5, size[2] * 0.5];
    let corner = |sx: f32, sy: f32, sz: f32| [c[0] + sx * h[0], c[1] + sy * h[1], c[2] + sz * h[2]];
    // (normal, four corners)
    let faces: [([f32; 3], [[f32; 3]; 4]); 6] = [
        ([0., 0., 1.], [corner(-1., -1., 1.), corner(1., -1., 1.), corner(1., 1., 1.), corner(-1., 1., 1.)]),
        ([0., 0., -1.], [corner(1., -1., -1.), corner(-1., -1., -1.), corner(-1., 1., -1.), corner(1., 1., -1.)]),
        ([1., 0., 0.], [corner(1., -1., 1.), corner(1., -1., -1.), corner(1., 1., -1.), corner(1., 1., 1.)]),
        ([-1., 0., 0.], [corner(-1., -1., -1.), corner(-1., -1., 1.), corner(-1., 1., 1.), corner(-1., 1., -1.)]),
        ([0., 1., 0.], [corner(-1., 1., 1.), corner(1., 1., 1.), corner(1., 1., -1.), corner(-1., 1., -1.)]),
        ([0., -1., 0.], [corner(-1., -1., -1.), corner(1., -1., -1.), corner(1., -1., 1.), corner(-1., -1., 1.)]),
    ];
    for (i, (n, q)) in faces.iter().enumerate() {
        if !draw[i] {
            continue;
        }
        let shade = if i == 4 {
            1.0
        } else if i == 5 {
            0.6
        } else {
            0.8
        };
        let col = [color[0] * shade, color[1] * shade, color[2] * shade];
        tri(out, q[0], q[1], q[2], *n, col);
        tri(out, q[0], q[2], q[3], *n, col);
    }
}

/// Corner light by how many of the three cells round it are filled (0fps' voxel ambient occlusion: both sides filled is as dark as all three):
/// the painted-miniature wash in the creases (the research report, item 24).
pub const AO_LEVELS: [f32; 4] = [0.45, 0.65, 0.82, 1.0];
/// How much lighter a convex edge's strip is, and its width as a share of the face (the report, item 25: drybrushed edges).
const EDGE_LIFT: f32 = 1.22;
const EDGE_WIDTH: f32 = 0.08;

/// A bot's cube, face by face like `cuboid_faces`, with each corner darkened by the cells round it (ambient occlusion, the quad split along the
/// lighter diagonal so the shading never creases) and a lighter strip along every convex edge.
fn cuboid_faces_ao(
    out: &mut Vec<Vertex>,
    c: [f32; 3],
    size: [f32; 3],
    color: [f32; 3],
    draw: [bool; 6],
    cell: Cell,
    occupied: &std::collections::HashSet<Cell>,
) {
    let h = [size[0] * 0.5, size[1] * 0.5, size[2] * 0.5];
    let corner = |sx: f32, sy: f32, sz: f32| [c[0] + sx * h[0], c[1] + sy * h[1], c[2] + sz * h[2]];
    let faces: [([f32; 3], [[f32; 3]; 4]); 6] = [
        ([0., 0., 1.], [corner(-1., -1., 1.), corner(1., -1., 1.), corner(1., 1., 1.), corner(-1., 1., 1.)]),
        ([0., 0., -1.], [corner(1., -1., -1.), corner(-1., -1., -1.), corner(-1., 1., -1.), corner(1., 1., -1.)]),
        ([1., 0., 0.], [corner(1., -1., 1.), corner(1., -1., -1.), corner(1., 1., -1.), corner(1., 1., 1.)]),
        ([-1., 0., 0.], [corner(-1., -1., -1.), corner(-1., -1., 1.), corner(-1., 1., 1.), corner(-1., 1., -1.)]),
        ([0., 1., 0.], [corner(-1., 1., 1.), corner(1., 1., 1.), corner(1., 1., -1.), corner(-1., 1., -1.)]),
        ([0., -1., 0.], [corner(-1., -1., -1.), corner(1., -1., -1.), corner(1., -1., 1.), corner(-1., -1., 1.)]),
    ];
    let occ = |d: [i32; 3]| occupied.contains(&[cell[0] + d[0], cell[1] + d[1], cell[2] + d[2]]);
    let sgn = |v: f32| if v > 0.0 { 1 } else { -1 };
    for (i, (n, q)) in faces.iter().enumerate() {
        if !draw[i] {
            continue;
        }
        let shade = if i == 4 {
            1.0
        } else if i == 5 {
            0.6
        } else {
            0.8
        };
        let ni = [n[0] as i32, n[1] as i32, n[2] as i32];
        let axis = (0..3).find(|a| ni[*a] != 0).unwrap_or(0);
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        // each corner's light from the three cells beside it in the layer the face looks into
        let ao: Vec<usize> = q
            .iter()
            .map(|p| {
                let (su, sv) = (sgn(p[u] - c[u]), sgn(p[v] - c[v]));
                let mut d1 = ni;
                d1[u] += su;
                let mut d2 = ni;
                d2[v] += sv;
                let mut dc = ni;
                dc[u] += su;
                dc[v] += sv;
                let (s1, s2, cc) = (occ(d1) as usize, occ(d2) as usize, occ(dc) as usize);
                if s1 == 1 && s2 == 1 {
                    0
                } else {
                    3 - (s1 + s2 + cc)
                }
            })
            .collect();
        let col = |k: usize, lift: f32| {
            let l = shade * AO_LEVELS[ao[k]] * lift;
            [color[0] * l, color[1] * l, color[2] * l]
        };
        let vtx = |p: [f32; 3], col: [f32; 3]| Vertex { pos: p, normal: *n, color: col };
        // split the quad along the lighter diagonal (0fps' flip), so the shading runs smoothly across it
        let (a, b, cc, d) = if ao[0] + ao[2] >= ao[1] + ao[3] { (0, 1, 2, 3) } else { (1, 2, 3, 0) };
        out.extend_from_slice(&[vtx(q[a], col(a, 1.0)), vtx(q[b], col(b, 1.0)), vtx(q[cc], col(cc, 1.0))]);
        out.extend_from_slice(&[vtx(q[a], col(a, 1.0)), vtx(q[cc], col(cc, 1.0)), vtx(q[d], col(d, 1.0))]);
        // convex edges: a thin, lighter strip just proud of the face along each edge with open air past it
        let lift = [n[0] * 0.012, n[1] * 0.012, n[2] * 0.012];
        let centre = [(q[0][0] + q[2][0]) * 0.5, (q[0][1] + q[2][1]) * 0.5, (q[0][2] + q[2][2]) * 0.5];
        for k in 0..4 {
            let (p0, p1) = (q[k], q[(k + 1) % 4]);
            let mid = [(p0[0] + p1[0]) * 0.5, (p0[1] + p1[1]) * 0.5, (p0[2] + p1[2]) * 0.5];
            let t_axis = if (mid[u] - centre[u]).abs() > (mid[v] - centre[v]).abs() { u } else { v };
            let mut t = [0i32; 3];
            t[t_axis] = sgn(mid[t_axis] - centre[t_axis]);
            let mut tn = t;
            for a in 0..3 {
                tn[a] += ni[a];
            }
            if occ(t) || occ(tn) {
                continue; // the surface carries on, or folds inward: not an outer edge
            }
            let inward = |p: [f32; 3]| {
                let mut r = add(p, lift);
                r[t_axis] -= (p[t_axis] - centre[t_axis]).signum() * size[t_axis] * EDGE_WIDTH;
                r
            };
            let (o0, o1, i0, i1) = (add(p0, lift), add(p1, lift), inward(p0), inward(p1));
            let (c0, c1) = (col(k, EDGE_LIFT), col((k + 1) % 4, EDGE_LIFT));
            out.extend_from_slice(&[vtx(o0, c0), vtx(o1, c1), vtx(i1, c1)]);
            out.extend_from_slice(&[vtx(o0, c0), vtx(i1, c1), vtx(i0, c0)]);
        }
    }
}

type Cell = [i32; 3];

/// A part's cubes in its own frame (centre cube at the origin, limbs turned vertical with the attachment end on top).
struct FoldFrame {
    cells: Vec<(HexCoord, Cell)>,
    attach: Cell,
    /// The plain cubes of a maker's part, in the same frame.
    armour: Vec<Cell>,
}

fn fold_frame(part: &Part) -> FoldFrame {
    // a part built block by block: its cubes are the blocks, block i being hex i, in the part's frame relative to its attach block
    if let Some(blocks) = part.blocks.as_ref().filter(|b| b.len() == part.hexes.len() && !b.is_empty()) {
        let ai = part.hexes.iter().position(|h| *h == attach_hex(part)).unwrap_or(0);
        let a = blocks[ai];
        let rel = |c: [i32; 3]| -> Cell { [c[0] - a[0], c[1] - a[1], c[2] - a[2]] };
        return FoldFrame { cells: part.hexes.iter().zip(blocks).map(|(h, c)| (*h, rel(*c))).collect(), attach: [0, 0, 0], armour: Vec::new() };
    }
    let n = part.hexes.len().max(1) as f32;
    let (mut cx, mut cy) = (0.0, 0.0);
    for h in &part.hexes {
        let (x, y) = hex_to_plane(*h);
        cx += x;
        cy += y;
    }
    let (cx, cy) = (cx / n, cy / n);
    let centre = part
        .hexes
        .iter()
        .min_by(|a, b| {
            let da = {
                let (x, y) = hex_to_plane(**a);
                (x - cx).powi(2) + (y - cy).powi(2)
            };
            let db = {
                let (x, y) = hex_to_plane(**b);
                (x - cx).powi(2) + (y - cy).powi(2)
            };
            da.total_cmp(&db)
        })
        .copied()
        .unwrap_or(HexCoord::new(0, 0));
    let c0 = fold_cell(centre);
    let rel = |h: HexCoord| -> Cell {
        let c = fold_cell(h);
        [c[0] - c0[0], c[1] - c0[1], c[2] - c0[2]]
    };
    let (mut lo, mut hi) = ([i32::MAX; 3], [i32::MIN; 3]);
    for h in &part.hexes {
        let c = rel(*h);
        for k in 0..3 {
            lo[k] = lo[k].min(c[k]);
            hi[k] = hi[k].max(c[k]);
        }
    }
    let mut long = 1usize; // prefer Y on ties so the identity mapping stays
    for k in [0usize, 2] {
        if hi[k] - lo[k] > hi[long] - lo[long] {
            long = k;
        }
    }
    let limb = is_limb(part.slot);
    let swap = limb && long != 1;
    let turn = |mut c: Cell| -> Cell {
        if swap {
            c.swap(long, 1);
        }
        c
    };
    let (lo2, hi2) = (turn(lo), turn(hi));
    let attach_rel_flat = rel(attach_hex(part));
    let attach_rel = turn(attach_rel_flat);
    let ysgn: i32 = if limb && (hi2[1] - attach_rel[1]) > (attach_rel[1] - lo2[1]) { -1 } else { 1 };
    let stand = |mut c: Cell| -> Cell {
        c = turn(c);
        c[1] *= ysgn;
        c
    };
    // a maker's part is armoured in the maker's own solid
    let armour = crate::partgen::maker_of(part).map_or_else(Vec::new, |m| crate::solid::armour(part.slot, m, &part.hexes));
    FoldFrame {
        cells: part.hexes.iter().map(|h| (*h, stand(rel(*h)))).collect(),
        attach: stand(attach_rel_flat),
        armour: armour.into_iter().map(|c| stand([c[0] - c0[0], c[1] - c0[1], c[2] - c0[2]])).collect(),
    }
}

/// Which way a part leaves the torso (cube axis direction).
fn leave_dir(slot: BodySlot) -> Cell {
    match slot {
        BodySlot::LeftArm => [-1, 0, 0],
        BodySlot::RightArm => [1, 0, 0],
        BodySlot::LeftLeg | BodySlot::RightLeg => [0, -1, 0],
        BodySlot::Head => [0, 1, 0],
        BodySlot::Backpack => [0, 0, 1],
        BodySlot::Drone => [0, 1, 0],
        BodySlot::Torso => [0, 0, 0],
    }
}

/// How to fill a part's volume: across the whole bounding box, as the authored stock designs always have been, or (`follow`: a generated part, whose shape is
/// the point) per row (a height) across that row's own extent, so a star's tips stay tips, a ring stays a ring. Returns (y, x0, x1, z0, z1) for each row.
fn fill_rows(cells: &[Cell], follow: bool) -> Vec<(i32, i32, i32, i32, i32)> {
    let (Some(ylo), Some(yhi)) = (cells.iter().map(|c| c[1]).min(), cells.iter().map(|c| c[1]).max()) else { return Vec::new() };
    let (Some(xlo), Some(xhi), Some(zlo), Some(zhi)) =
        (cells.iter().map(|c| c[0]).min(), cells.iter().map(|c| c[0]).max(), cells.iter().map(|c| c[2]).min(), cells.iter().map(|c| c[2]).max())
    else {
        return Vec::new();
    };
    let mut rows = Vec::new();
    for y in ylo..=yhi {
        let row: Vec<&Cell> = cells.iter().filter(|c| c[1] == y).collect();
        if let (Some(x0), Some(x1), Some(z0), Some(z1)) =
            (row.iter().map(|c| c[0]).min(), row.iter().map(|c| c[0]).max(), row.iter().map(|c| c[2]).min(), row.iter().map(|c| c[2]).max())
        {
            rows.push((y, x0, x1, z0, z1));
        }
    }
    if !follow {
        return (ylo..=yhi).map(|y| (y, xlo, xhi, zlo, zhi)).collect();
    }
    rows
}

fn h3(c: Cell, k: u32) -> u32 {
    let mut h = (c[0] as u32).wrapping_mul(0x9E37_79B1)
        ^ (c[1] as u32).wrapping_mul(0x85EB_CA77)
        ^ (c[2] as u32).wrapping_mul(0xC2B2_AE3D)
        ^ k.wrapping_mul(0x27D4_EB2F);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^ (h >> 12)
}

/// Small panels, vents and bolts on the exposed faces of structural cubes (deterministic per cell).
/// A pin hole (a Technic-ish socket: a pale ring and a dark centre) on some exposed side faces.
fn pin_holes(out: &mut Vec<Vertex>, centre: [f32; 3], cell: Cell, occupied: &std::collections::HashSet<Cell>, base: [f32; 3]) {
    for (axis, sign) in [(0usize, -1i32), (0, 1), (2, -1), (2, 1)] {
        let mut nb = cell;
        nb[axis] += sign;
        if occupied.contains(&nb) || h3(cell, 40 + axis as u32 * 2 + (sign > 0) as u32) % 100 >= 45 {
            continue;
        }
        let ring = [(base[0] * 1.15).min(1.0), (base[1] * 1.15).min(1.0), (base[2] * 1.15).min(1.0)];
        face_box(out, centre, axis, sign, [0.0, 0.0], [1.0, 1.0], 0.08, ring);
        face_box(out, centre, axis, sign, [0.0, 0.0], [0.56, 0.56], 0.12, [0.10, 0.11, 0.14]);
    }
}

fn greeble(out: &mut Vec<Vertex>, centre: [f32; 3], cell: Cell, occupied: &std::collections::HashSet<Cell>) {
    for axis in 0..3usize {
        for sign in [-1i32, 1] {
            let mut nb = cell;
            nb[axis] += sign;
            if occupied.contains(&nb) {
                continue; // face is buried against another cube
            }
            let seed = h3(cell, axis as u32 * 2 + (sign > 0) as u32);
            if seed % 100 >= 70 {
                continue;
            }
            let count = 1 + (seed >> 8) % 2;
            for i in 0..count {
                let g = h3(cell, seed ^ (i * 977 + 13));
                let f = |k: u32| ((g >> k) & 0xff) as f32 / 255.0;
                let height = 0.18 + 0.3 * f(0);
                let (w, d) = (0.45 + 0.7 * f(8), 0.35 + 0.8 * f(16));
                let (t1, t2) = ((f(24) - 0.5) * 0.9, (f(4) - 0.5) * 0.9);
                let mut size = [0.0f32; 3];
                let mut pos = centre;
                let (a1, a2) = ((axis + 1) % 3, (axis + 2) % 3);
                size[axis] = height;
                size[a1] = w;
                size[a2] = d;
                pos[axis] += sign as f32 * (HEX_FLAT * 0.5 + height * 0.5 - 0.02);
                pos[a1] += t1;
                pos[a2] += t2;
                let shade = if g.is_multiple_of(5) { [0.34, 0.37, 0.43] } else { [0.72, 0.75, 0.80] };
                cuboid(out, pos, size, shade);
            }
        }
    }
}

/// Shortest run of free cells joining `own` to `others` (face-connected). Empty if they already touch or no path is found nearby.
fn connect(own: &std::collections::HashSet<Cell>, others: &std::collections::HashSet<Cell>, avoid: &std::collections::HashSet<Cell>) -> Vec<Cell> {
    use std::collections::{HashMap, VecDeque};
    const DIRS: [Cell; 6] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];
    let mut queue: VecDeque<Cell> = VecDeque::new();
    let mut parent: HashMap<Cell, Cell> = HashMap::new();
    let mut starts: Vec<Cell> = own.iter().copied().collect();
    starts.sort(); // deterministic
    for c in starts {
        parent.insert(c, c);
        queue.push_back(c);
    }
    while let Some(c) = queue.pop_front() {
        for d in DIRS {
            let n = [c[0] + d[0], c[1] + d[1], c[2] + d[2]];
            if others.contains(&n) {
                // c touches the rest. Walk back to the part collecting only the carved cells.
                let mut path = Vec::new();
                let mut cur = c;
                while !own.contains(&cur) {
                    path.push(cur);
                    cur = parent[&cur];
                }
                return path;
            }
            if own.contains(&n) || avoid.contains(&n) || parent.contains_key(&n) || n.iter().any(|v| v.abs() > 30) {
                continue;
            }
            parent.insert(n, c);
            queue.push_back(n);
        }
    }
    Vec::new()
}

/// True if filling `fill` would leave a tile cube with no exposed face (modules must stay visible).
fn would_bury_tile(fill: Cell, tile_cells: &std::collections::HashSet<Cell>, occupied: &std::collections::HashSet<Cell>) -> bool {
    const DIRS: [Cell; 6] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];
    for d in DIRS {
        let n = [fill[0] + d[0], fill[1] + d[1], fill[2] + d[2]];
        if tile_cells.contains(&n) {
            let free = DIRS.iter().filter(|e| {
                let m = [n[0] + e[0], n[1] + e[1], n[2] + e[2]];
                m != fill && !occupied.contains(&m)
            });
            if free.count() == 0 {
                return true;
            }
        }
    }
    false
}

pub(crate) fn fold_layout(build: &Build, style: &crate::chassis::Style) -> (Vec<Vec<(HexCoord, Cell)>>, std::collections::HashSet<Cell>) {
    use std::collections::HashSet;
    let frames: Vec<FoldFrame> = build.parts.iter().map(fold_frame).collect();
    let torso_idx = build.parts.iter().position(|p| p.slot == BodySlot::Torso);
    let mut placed: Vec<Vec<(HexCoord, Cell)>> = vec![Vec::new(); build.parts.len()];
    let mut occupied: HashSet<Cell> = HashSet::new();
    // Torso first, centred on the origin.
    if let Some(ti) = torso_idx {
        placed[ti] = frames[ti].cells.clone();
        occupied.extend(frames[ti].cells.iter().map(|(_, c)| *c));
        // Free armour in the torso's centre so the body reads thick (never burying a module's last exposed face).
        // A maker's torso is armoured in the maker's solid instead of a core block and a rectangular chest.
        let torso_gen = crate::partgen::is_generated(&build.parts[ti]);
        // (the way back is plumbing and may lie under armour: a torso has the same cubes with it as without)
        let shows = |h: &HexCoord| build.parts[ti].tiles.iter().any(|t| t.coord == *h && t.tile_type != crate::returns::RETURN);
        let tile_cells: HashSet<Cell> = frames[ti].cells.iter().filter(|(h, _)| shows(h)).map(|(_, c)| *c).collect();
        let k = if build.parts[ti].blocks.is_some() || torso_gen { -1 } else { style.torso_core };
        for x in -k..=k {
            for y in -k..=k {
                for z in -k..=k {
                    let c = [x, y, z];
                    if !occupied.contains(&c) && !would_bury_tile(c, &tile_cells, &occupied) {
                        occupied.insert(c);
                        placed[ti].push((HexCoord::new(i32::MAX, i32::MAX), c));
                    }
                }
            }
        }
        // Broad chest: the upper rows of the torso across its full width, with a narrower waist below.
        if style.chest && build.parts[ti].blocks.is_none() && !torso_gen {
            let (tmin, tmax) = (frames[ti].cells.iter().map(|(_, c)| c[1]).min().unwrap_or(0), frames[ti].cells.iter().map(|(_, c)| c[1]).max().unwrap_or(0));
            let top_rows_from = (tmin + tmax) / 2; // upper half
            let (xlo, xhi) = (frames[ti].cells.iter().map(|(_, c)| c[0]).min().unwrap_or(0), frames[ti].cells.iter().map(|(_, c)| c[0]).max().unwrap_or(0));
            let (zlo, zhi) = (frames[ti].cells.iter().map(|(_, c)| c[2]).min().unwrap_or(0), frames[ti].cells.iter().map(|(_, c)| c[2]).max().unwrap_or(0));
            let _ = (xlo, xhi, zlo, zhi);
            let torso_cells: Vec<Cell> = frames[ti].cells.iter().map(|(_, c)| *c).collect();
            for (y, rx0, rx1, rz0, rz1) in fill_rows(&torso_cells, crate::partgen::is_generated(&build.parts[ti])) {
                // a torso that is not a box fills row by row (the chest follows the layout: a star's tips stay tips), a boxy one as it always has
                if y < top_rows_from || y > tmax {
                    continue;
                }
                for x in rx0..=rx1 {
                    for z in rz0..=rz1 {
                        let c = [x, y, z];
                        if !occupied.contains(&c) && !would_bury_tile(c, &tile_cells, &occupied) {
                            occupied.insert(c);
                            placed[ti].push((HexCoord::new(i32::MAX, i32::MAX), c));
                        }
                    }
                }
            }
        } else if torso_gen && build.parts[ti].blocks.is_none() {
            for c in &frames[ti].armour {
                if !occupied.contains(c) && !would_bury_tile(*c, &tile_cells, &occupied) {
                    occupied.insert(*c);
                    placed[ti].push((HexCoord::new(i32::MAX, i32::MAX), *c));
                }
            }
        }
    }
    // Torso is placed; legs next (they stand on the ground), then everything else routes around them.
    let mut order: Vec<usize> = (0..build.parts.len()).collect();
    order.sort_by_key(|&i| if build.parts[i].slot.is_leg() { 0 } else { 1 });
    let mut pelvis_done = false;
    for i in order {
        let part = &build.parts[i];
        if Some(i) == torso_idx {
            continue;
        }
        // Once the legs are down, build what they hang on: the waist, the hip bridge and any blanks.
        if !part.slot.is_leg() && !pelvis_done {
            pelvis_done = true;
            if let Some(ti) = torso_idx.filter(|_| style.pelvis) {
                build_hips(build, ti, style, &mut placed, &mut occupied);
            }
        }
        // The torso Link tile for this slot says where the part plugs in; the part's Intake/Return tile is its other end.
        let link_cell = torso_idx
            .and_then(|ti| {
                let torso = &build.parts[ti];
                torso
                    .tiles
                    .iter()
                    .find(|t| t.target_slot == Some(part.slot as u8))
                    .map(|t| t.coord)
                    .and_then(|hc| frames[ti].cells.iter().find(|(h, _)| *h == hc).map(|(_, c)| *c))
            })
            .unwrap_or([0, 0, 0]);
        let mut link_cell = link_cell;
        if style.shoulder_top && matches!(part.slot, BodySlot::LeftArm | BodySlot::RightArm) {
            if let Some(ti) = torso_idx {
                link_cell[1] = placed[ti].iter().map(|(_, c)| c[1]).max().unwrap_or(link_cell[1]);
            }
        }
        // On a maker's torso the head stands on the middle of the shoulders and the pack hangs from the upper back.
        let makers = torso_idx.filter(|ti| crate::partgen::is_generated(&build.parts[*ti]) && build.parts[*ti].blocks.is_none());
        if let Some(ti) = makers {
            let top = placed[ti].iter().filter(|(_, c)| c[0] == 0 && c[2] == 0).map(|(_, c)| c[1]).max().unwrap_or(0);
            match part.slot {
                BodySlot::Head => link_cell = [0, top, 0],
                BodySlot::Backpack => link_cell = [0, top - 1, 0],
                _ => {}
            }
        }
        let dir = leave_dir(part.slot);
        let mut d = [link_cell[0] + dir[0], link_cell[1] + dir[1], link_cell[2] + dir[2]];
        let mut guard = 0;
        while occupied.contains(&d) && guard < 32 {
            d = [d[0] + dir[0], d[1] + dir[1], d[2] + dir[2]];
            guard += 1;
        }
        let a = frames[i].attach;
        let (mut lo, mut hi) = ([i32::MAX; 3], [i32::MIN; 3]);
        for (_, c) in &frames[i].cells {
            for k in 0..3 {
                lo[k] = lo[k].min(c[k]);
                hi[k] = hi[k].max(c[k]);
            }
        }
        let is_arm = matches!(part.slot, BodySlot::LeftArm | BodySlot::RightArm);
        let leg_neighbourhood: HashSet<Cell> = if is_arm {
            let mut set = HashSet::new();
            for (j, other) in build.parts.iter().enumerate() {
                if other.slot.is_leg() {
                    for (_, c) in &placed[j] {
                        set.insert(*c);
                        for axis in 0..3 {
                            for sg in [-1, 1] {
                                let mut n = *c;
                                n[axis] += sg;
                                set.insert(n);
                            }
                        }
                    }
                }
            }
            set
        } else {
            HashSet::new()
        };
        let off: Cell = if matches!(part.slot, BodySlot::LeftLeg | BodySlot::RightLeg) {
            // Legs stand side by side under the torso, at the same ground level, centred front to back.
            let torso_min_y = torso_idx.map(|ti| placed[ti].iter().map(|(_, c)| c[1]).min().unwrap_or(0)).unwrap_or(0);
            let ox = if part.slot == BodySlot::LeftLeg { -1 - hi[0] - style.stance } else { 1 - lo[0] + style.stance };
            [ox, torso_min_y - 1 - bridge_rows(build, style) - hi[1], -((lo[2] + hi[2]) / 2)]
        } else {
            // Other parts leave the torso at their Link tile and slide until they no longer overlap. Arms must also clear the legs by one
            // full cube (no face contact), so they slide outward: the shoulders end up wider than the stance.
            let side: Cell = match part.slot {
                BodySlot::LeftArm => [-1, 0, 0],
                BodySlot::RightArm => [1, 0, 0],
                BodySlot::Head if makers.is_some() => [0, 1, 0],
                BodySlot::Head => [0, 0, 1],
                BodySlot::Backpack if crate::partgen::is_generated(part) => [0, 0, 1],
                BodySlot::Backpack => [0, 1, 0],
                _ => [1, 0, 0],
            };
            let mut slide = 0;
            loop {
                let off = [d[0] - a[0] + side[0] * slide, d[1] - a[1] + side[1] * slide, d[2] - a[2] + side[2] * slide];
                let clash = frames[i].cells.iter().any(|(_, c)| {
                    let n = [c[0] + off[0], c[1] + off[1], c[2] + off[2]];
                    occupied.contains(&n) || leg_neighbourhood.contains(&n)
                });
                if !clash || slide >= 12 {
                    break off;
                }
                slide += 1;
            }
        };
        placed[i] = frames[i].cells.iter().map(|(h, c)| (*h, [c[0] + off[0], c[1] + off[1], c[2] + off[2]])).collect();
        // Guarantee contact: carve the shortest strut of structural cubes to whatever is already placed.
        let own: HashSet<Cell> = placed[i].iter().map(|(_, c)| *c).collect();
        for c in connect(&own, &occupied, &leg_neighbourhood) {
            placed[i].push((HexCoord::new(i32::MAX, i32::MAX), c)); // no tile: structure + greebling
        }
        // On a maker's torso a collar of plate lies under the head (never round it: the face shows), so the head does not hang on one cube.
        if let Some(ti) = makers.filter(|_| part.slot == BodySlot::Head) {
            let low = placed[i].iter().map(|(_, c)| c[1]).min().unwrap_or(0);
            let head: HashSet<Cell> = placed[i].iter().map(|(_, c)| *c).collect();
            let feet: Vec<Cell> = head.iter().filter(|c| c[1] == low).copied().collect();
            let mut collar: Vec<Cell> = feet
                .iter()
                .flat_map(|f| (0..18).map(move |k| [f[0] + k % 3 - 1, f[1] - 1 - k / 9, f[2] + k / 3 % 3 - 1]))
                .filter(|c| !occupied.contains(c) && !head.contains(c))
                .collect();
            collar.sort_unstable();
            collar.dedup();
            for c in collar {
                if !would_bury_tile(c, &head, &occupied) {
                    occupied.insert(c);
                    placed[ti].push((HexCoord::new(i32::MAX, i32::MAX), c));
                }
            }
        }
        // Legs: stretch the shank (rows below the middle drop by `leg_stretch`, the gap is filled with copies of the middle row), then give
        // the leg a thigh (top row filled across) and a foot (bottom row filled across plus a toe forward). The lowest cube is the new ground.
        // (a part built block by block is exactly its blocks: no stretching, filling or ornaments; only the strut that joins it and the
        // pelvis between the legs)
        let built = part.blocks.is_some();
        let shaped_leg = style.leg_stretch > 0 && part.slot.is_leg() && !built;
        let mut leg_rows: Option<(i32, i32)> = None;
        if shaped_leg {
            // the leg's own cubes (not the connecting strut, which runs up to the torso)
            let real_y = |p: &Vec<(HexCoord, Cell)>| p.iter().filter(|(h, _)| h.q != i32::MAX).map(|(_, c)| c[1]).collect::<Vec<i32>>();
            let ys = real_y(&placed[i]);
            let (ylo, yhi) = (ys.iter().copied().min().unwrap_or(0), ys.iter().copied().max().unwrap_or(0));
            let (mid, extra) = ((ylo + yhi) / 2, style.leg_stretch);
            let mid_row: Vec<Cell> = placed[i].iter().filter(|(h, c)| h.q != i32::MAX && c[1] == mid).map(|(_, c)| *c).collect();
            for (_, c) in placed[i].iter_mut() {
                if c[1] < mid {
                    c[1] -= extra;
                }
            }
            for dy in 1..=extra {
                for c in &mid_row {
                    placed[i].push((HexCoord::new(i32::MAX, i32::MAX), [c[0], mid - dy, c[2]]));
                }
            }
            leg_rows = Some((ylo - extra, yhi));
        }
        occupied.extend(placed[i].iter().map(|(_, c)| *c));
        if let Some((foot_y, thigh_y)) = leg_rows {
            let real: Vec<Cell> = placed[i].iter().filter(|(h, _)| h.q != i32::MAX).map(|(_, c)| *c).collect();
            let (xlo, xhi) = (real.iter().map(|c| c[0]).min().unwrap_or(0), real.iter().map(|c| c[0]).max().unwrap_or(0));
            let (zlo, zhi) = (real.iter().map(|c| c[2]).min().unwrap_or(0), real.iter().map(|c| c[2]).max().unwrap_or(0));
            for (y, zfrom) in [(thigh_y, zlo), (foot_y, zlo - 1)] {
                for x in xlo..=xhi {
                    for z in zfrom..=zhi {
                        let c = [x, y, z];
                        if occupied.insert(c) {
                            placed[i].push((HexCoord::new(i32::MAX, i32::MAX), c));
                        }
                    }
                }
            }
        }
        let armour_on = |placed: &mut Vec<(HexCoord, Cell)>, occupied: &mut HashSet<Cell>, tiles: &HashSet<Cell>| {
            for c in &frames[i].armour {
                let c = [c[0] + off[0], c[1] + off[1], c[2] + off[2]];
                if !occupied.contains(&c) && !leg_neighbourhood.contains(&c) && !would_bury_tile(c, tiles, occupied) {
                    occupied.insert(c);
                    placed.push((HexCoord::new(i32::MAX, i32::MAX), c));
                }
            }
        };
        if part.slot == BodySlot::Backpack && !built {
            let tiles: HashSet<Cell> = placed[i].iter().filter(|(h, _)| part.tiles.iter().any(|t| t.coord == *h)).map(|(_, c)| *c).collect();
            armour_on(&mut placed[i], &mut occupied, &tiles);
        }
        // Chunky limbs and head: fill the part's bounding box with free armour (arms keep clear of the legs).
        if style.fill_limbs && !shaped_leg && !built && (is_limb(part.slot) || part.slot == BodySlot::Head) {
            let real: Vec<Cell> = placed[i].iter().filter(|(h, _)| h.q != i32::MAX).map(|(_, c)| *c).collect();
            let tile_cells_here: HashSet<Cell> = placed[i].iter().filter(|(h, _)| part.tiles.iter().any(|t| t.coord == *h)).map(|(_, c)| *c).collect();
            if crate::partgen::is_generated(part) {
                armour_on(&mut placed[i], &mut occupied, &tile_cells_here);
            } else {
                // each row (a height) fills across its own extent, so the limb's outline is the layout's, row by row, not one block
                for (y, rx0, rx1, rz0, rz1) in fill_rows(&real, false) {
                    for x in rx0..=rx1 {
                        for z in rz0..=rz1 {
                            let c = [x, y, z];
                            if !occupied.contains(&c) && !leg_neighbourhood.contains(&c) && !would_bury_tile(c, &tile_cells_here, &occupied) {
                                occupied.insert(c);
                                placed[i].push((HexCoord::new(i32::MAX, i32::MAX), c));
                            }
                        }
                    }
                }
            }
        }
        // Shape extras: shoulder armour and head ornaments. Accent cubes, each face-connected to the part it decorates.
        let add = |placed: &mut Vec<Vec<(HexCoord, Cell)>>, occupied: &mut HashSet<Cell>, tag: HexCoord, c: Cell| {
            if occupied.insert(c) {
                placed[i].push((tag, c));
            }
        };
        if is_arm && style.pauldron > 0 && !built {
            let ymax = placed[i].iter().map(|(_, c)| c[1]).max().unwrap_or(0);
            let top: Vec<Cell> = placed[i].iter().filter(|(_, c)| c[1] == ymax).map(|(_, c)| *c).collect();
            let out = if part.slot == BodySlot::LeftArm { -1 } else { 1 };
            for c in &top {
                add(&mut placed, &mut occupied, ACCENT, [c[0], c[1] + 1, c[2]]);
            }
            if style.pauldron >= 2 {
                for c in &top {
                    add(&mut placed, &mut occupied, ACCENT, [c[0] + out, c[1], c[2]]);
                    add(&mut placed, &mut occupied, ACCENT, [c[0] + out, c[1] + 1, c[2]]);
                }
            }
            if style.pauldron >= 3 {
                // knightly: a second tier over the flange, and a rim cube beyond it
                for c in &top {
                    add(&mut placed, &mut occupied, ACCENT, [c[0] + out, c[1] + 2, c[2]]);
                    add(&mut placed, &mut occupied, ACCENT, [c[0] + out * 2, c[1] + 1, c[2]]);
                }
            }
        }
        if part.slot == BodySlot::LeftArm && style.shield {
            // a heater shield outboard of the upper arm: free armour inside, an accent rim and boss. Face-connected to the arm's outer column.
            let (xlo, ylo, yhi) = (
                placed[i].iter().map(|(_, c)| c[0]).min().unwrap_or(0),
                placed[i].iter().map(|(_, c)| c[1]).min().unwrap_or(0),
                placed[i].iter().map(|(_, c)| c[1]).max().unwrap_or(0),
            );
            let (zlo, zhi) = (placed[i].iter().map(|(_, c)| c[2]).min().unwrap_or(0), placed[i].iter().map(|(_, c)| c[2]).max().unwrap_or(0));
            let (y0, y1, z0, z1) = ((yhi - 3).max(ylo), yhi, zlo - 1, zhi + 1);
            let x = xlo - 1;
            for y in y0..=y1 {
                for z in z0..=z1 {
                    let rim = y == y0 || y == y1 || z == z0 || z == z1;
                    let boss = y == (y0 + y1) / 2 && z == (z0 + z1) / 2;
                    let tag = if rim || boss { ACCENT } else { HexCoord::new(i32::MAX, i32::MAX) };
                    add(&mut placed, &mut occupied, tag, [x, y, z]);
                }
            }
        }
        if part.slot == BodySlot::Head && style.head != crate::chassis::HeadKind::Plain && !built {
            use crate::chassis::HeadKind;
            let real: Vec<Cell> = placed[i].iter().filter(|(h, _)| h.q != i32::MAX).map(|(_, c)| *c).collect();
            if let Some(&ytop) = real.iter().map(|c| &c[1]).max() {
                let top: Vec<Cell> = real.iter().filter(|c| c[1] == ytop).copied().collect();
                let (xlo, xhi) = (real.iter().map(|c| c[0]).min().unwrap_or(0), real.iter().map(|c| c[0]).max().unwrap_or(0));
                let (cx, cz) = ((xlo + xhi) / 2, (real.iter().map(|c| c[2]).min().unwrap_or(0) + real.iter().map(|c| c[2]).max().unwrap_or(0)) / 2);
                let t0 = top.iter().copied().min_by_key(|c| (c[0] - cx).abs() + (c[2] - cz).abs()).unwrap_or([cx, ytop, cz]);
                match style.head {
                    HeadKind::Crest => {
                        add(&mut placed, &mut occupied, ACCENT, [t0[0], ytop + 1, t0[2]]);
                        for sx in [-1, 1] {
                            add(&mut placed, &mut occupied, ACCENT, [t0[0] + sx, ytop + 1, t0[2]]);
                            add(&mut placed, &mut occupied, ACCENT, [t0[0] + sx, ytop + 2, t0[2]]);
                        }
                    }
                    HeadKind::Horns => {
                        for sx in [-1, 1] {
                            add(&mut placed, &mut occupied, ACCENT, [t0[0] + sx, ytop, t0[2]]);
                            add(&mut placed, &mut occupied, ACCENT, [t0[0] + sx, ytop + 1, t0[2]]);
                            add(&mut placed, &mut occupied, ACCENT, [t0[0] + sx * 2, ytop + 1, t0[2]]);
                        }
                    }
                    HeadKind::Dome => {
                        for c in &top {
                            add(&mut placed, &mut occupied, ACCENT, [c[0], ytop + 1, c[2]]);
                        }
                    }
                    HeadKind::Wide => {
                        for c in real.iter() {
                            if c[0] == xlo {
                                add(&mut placed, &mut occupied, HexCoord::new(i32::MAX, i32::MAX), [xlo - 1, c[1], c[2]]);
                            }
                            if c[0] == xhi {
                                add(&mut placed, &mut occupied, HexCoord::new(i32::MAX, i32::MAX), [xhi + 1, c[1], c[2]]);
                            }
                        }
                    }
                    HeadKind::Helm => {
                        let (zlo, zhi) = (real.iter().map(|c| c[2]).min().unwrap_or(0), real.iter().map(|c| c[2]).max().unwrap_or(0));
                        for c in &top {
                            add(&mut placed, &mut occupied, HexCoord::new(i32::MAX, i32::MAX), [c[0], ytop + 1, c[2]]);
                            // the cap over the head
                        }
                        for z in zlo..=zhi {
                            add(&mut placed, &mut occupied, ACCENT, [t0[0], ytop + 2, z]);
                            // the crest, brow to nape
                        }
                        add(&mut placed, &mut occupied, ACCENT, [t0[0], ytop + 3, zhi]); // the plume rises at the back and curls over
                        add(&mut placed, &mut occupied, ACCENT, [t0[0], ytop + 4, zhi]);
                        add(&mut placed, &mut occupied, ACCENT, [t0[0], ytop + 4, zhi + 1]);
                    }
                    HeadKind::Plain => {}
                }
            }
        }
    }
    (placed, occupied)
}

/// A box standing on one face of a cube. `u`,`v` are offsets across the face (metres from its centre, cube half-size 1.0).
fn face_box(out: &mut Vec<Vertex>, c: [f32; 3], axis: usize, sign: i32, uv: [f32; 2], wh: [f32; 2], height: f32, color: [f32; 3]) {
    let (a1, a2) = ((axis + 1) % 3, (axis + 2) % 3);
    let mut size = [0.0f32; 3];
    size[axis] = height;
    size[a1] = wh[0];
    size[a2] = wh[1];
    let mut pos = c;
    pos[axis] += sign as f32 * (HEX_FLAT * 0.5 + height * 0.5 - 0.02);
    pos[a1] += uv[0];
    pos[a2] += uv[1];
    cuboid(out, pos, size, color);
}

fn rarity_color(r: u8) -> Option<[f32; 3]> {
    match r {
        0 => None,
        1 => Some([0.45, 0.85, 0.45]),
        2 => Some([0.35, 0.65, 1.0]),
        3 => Some([0.75, 0.45, 1.0]),
        _ => Some([1.0, 0.82, 0.30]),
    }
}

/// What each module looks like, built from small boxes on the cube's best exposed face. Looks are visual only (the rules never
/// read this); a later cosmetic "set" can swap these per theme. Unknown tile types get a neutral category marker.
fn module_details(out: &mut Vec<Vertex>, p: [f32; 3], cell: Cell, t: &Tile, occupied: &std::collections::HashSet<Cell>) {
    // Prefer the top, then sides, then bottom: the first exposed face.
    let order: [(usize, i32); 6] = [(1, 1), (0, 1), (0, -1), (2, 1), (2, -1), (1, -1)];
    let Some(&(axis, sign)) = order.iter().find(|(a, sg)| {
        let mut n = cell;
        n[*a] += *sg;
        !occupied.contains(&n)
    }) else {
        return; // buried
    };
    let name = t.tile_type.as_str();
    let steel = [0.62, 0.66, 0.72];
    let dark = [0.22, 0.24, 0.28];
    let mut fb = |uv: [f32; 2], wh: [f32; 2], h: f32, col: [f32; 3]| face_box(out, p, axis, sign, uv, wh, h, col);
    if name.contains("Splitter") {
        fb([0.0, -0.5], [0.4, 0.7], 0.45, steel);
        fb([-0.5, 0.35], [0.3, 0.6], 0.55, [0.70, 0.52, 0.95]);
        fb([0.5, 0.35], [0.3, 0.6], 0.55, [0.70, 0.52, 0.95]);
        fb([0.0, 0.55], [0.3, 0.45], 0.7, [0.85, 0.70, 1.0]);
    } else if name.contains("Reflector") || name.contains("Mirror") {
        fb([0.0, 0.0], [1.6, 1.6], 0.12, [0.80, 0.95, 1.0]);
        for (u, v, w, h) in [(0.0, 0.85, 1.7, 0.2), (0.0, -0.85, 1.7, 0.2), (0.85, 0.0, 0.2, 1.5), (-0.85, 0.0, 0.2, 1.5)] {
            fb([u, v], [w, h], 0.28, steel);
        }
    } else if name.contains("Amplifier") {
        for (u, h) in [(-0.55, 0.5), (0.0, 0.8), (0.55, 0.5)] {
            fb([u, 0.0], [0.22, 1.5], h, [1.0, 0.78, 0.30]);
        }
    } else if name.contains("Core") || name.contains("Reactor") {
        let big = !name.contains("Micro");
        let w = if big { 0.95 } else { 0.6 };
        fb([0.0, 0.0], [w, w], if big { 0.4 } else { 0.28 }, crate::kit::glow([1.0, 0.72, 0.22]));
        for (u, v) in [(-0.8, -0.8), (0.8, -0.8), (-0.8, 0.8), (0.8, 0.8)] {
            fb([u, v], [0.25, 0.25], 0.3, [0.98, 0.45, 0.12]);
        }
    } else if name.contains("Accumulator") || name.contains("Buffer") || name.contains("Cell") || t.category == 2 {
        fb([-0.45, 0.0], [0.7, 1.3], 0.55, [0.95, 0.80, 0.30]);
        fb([0.45, 0.0], [0.7, 1.3], 0.55, [0.95, 0.80, 0.30]);
        fb([0.0, 0.0], [1.7, 0.25], 0.3, dark);
    } else if name.contains("Catalyst") || name.contains("Infuser") || name.contains("Resonator") {
        for (u, v) in [(-0.7, 0.0), (0.7, 0.0), (0.0, -0.7), (0.0, 0.7)] {
            fb([u, v], [0.3, 0.3], 0.35, [0.30, 0.85, 0.80]);
        }
        fb([0.0, 0.0], [0.3, 0.3], 0.9, [0.55, 1.0, 0.95]);
    } else if name.contains("Actuator") || name.contains("Jumpjet") || name.contains("Thruster") {
        fb([0.0, 0.0], [0.35, 0.35], 0.9, dark);
        fb([0.0, 0.0], [1.1, 1.1], 0.2, steel);
    } else if name.contains("Shield") {
        fb([0.0, 0.0], [1.8, 1.8], 0.15, [0.45, 0.85, 1.0]);
        fb([0.0, 0.0], [0.6, 0.6], 0.35, [0.85, 0.97, 1.0]);
    } else if name.contains("Link") {
        for (u, v, w, h) in [(0.0, 0.8, 1.8, 0.25), (0.0, -0.8, 1.8, 0.25), (0.8, 0.0, 0.25, 1.4), (-0.8, 0.0, 0.25, 1.4)] {
            fb([u, v], [w, h], 0.3, [0.85, 0.88, 0.92]);
        }
    } else if name.contains("Intake") || name.contains("Return") {
        fb([0.0, 0.0], [1.5, 1.5], 0.15, steel);
        fb([0.0, 0.0], [1.05, 1.05], 0.3, steel);
        fb([0.0, 0.0], [0.6, 0.6], 0.45, dark);
    } else if name.contains("Weapon") || name.contains("Missile") || name.contains("Lance") {
        fb([0.0, 0.0], [0.9, 0.9], 0.25, [0.35, 0.10, 0.10]);
    } else {
        fb([0.0, 0.0], [0.7, 0.7], 0.25, steel);
    }
    // Rarity trim: corner pips (none for Common).
    if let Some(col) = rarity_color(t.rarity) {
        for (u, v) in [(-0.82, -0.82), (0.82, -0.82), (-0.82, 0.82), (0.82, 0.82)] {
            fb([u, v], [0.2, 0.2], 0.12 + 0.03 * t.rarity as f32, col);
        }
    }
}

/// How many rows the hip bridge has: one, two when either leg is Rare or better.
fn bridge_rows(build: &Build, style: &Style) -> i32 {
    let best = build.parts.iter().filter(|p| p.slot.is_leg()).map(|p| p.rarity).max().unwrap_or(0);
    style.hip_rise + i32::from(style.pelvis && best >= 2)
}

/// What holds the legs on, from the top down (the owner, 2026-12-29: a bot used to hang both legs on one cube, and a single shot took them off):
/// - the **waist**, part of the torso: its lowest rows, filled out to a solid block up to the first row broad enough to carry it. From Rare up the
///   torso brings its own plate over the waist: the front, then the back too (Legendary), then the sides (Mythic);
/// - the **hip bridge**, part of both legs (each has its own half): a second row from Rare, deeper from Legendary, plated at Mythic;
/// - **blanks** under the shorter of two unequal legs, down to the ground: drawn, and nothing else (no health, weight or hit box).
fn build_hips(build: &Build, torso: usize, style: &Style, placed: &mut [Vec<(HexCoord, Cell)>], occupied: &mut HashSet<Cell>) {
    let legs: Vec<usize> = (0..build.parts.len()).filter(|j| build.parts[*j].slot.is_leg()).collect();
    // (the struts that join each leg to the torso are not leg here: they reach the torso, and would leave no gap to fill)
    let real = |cells: &[(HexCoord, Cell)]| cells.iter().filter(|(h, _)| h.q != i32::MAX).map(|(_, c)| c[1]).max();
    let Some(leg_top) = legs.iter().filter_map(|j| real(&placed[*j])).max() else { return };
    let torso_low = placed[torso].iter().map(|(_, c)| c[1]).min().unwrap_or(0);
    let half = 2 + style.stance;
    for &leg in &legs {
        let rarity = build.parts[leg].rarity;
        let (deep, tag) = (if rarity >= 3 { 2 } else { 1 }, if rarity >= 4 { HIP_PLATE } else { HIP });
        // the left leg's half, or the right's with the middle; a lone leg has it all
        let mine = |x: i32| legs.len() == 1 || if build.parts[leg].slot == BodySlot::LeftLeg { x < 0 } else { x >= 0 };
        for y in leg_top + 1..torso_low {
            for x in (-half..=half).filter(|x| mine(*x)) {
                for z in -deep..=deep {
                    if occupied.insert([x, y, z]) {
                        placed[leg].push((tag, [x, y, z]));
                    }
                }
            }
        }
        let foot = |j: usize| placed[j].iter().map(|(_, c)| c[1]).min().unwrap_or(0);
        let (sole, ground) = (foot(leg), legs.iter().map(|j| foot(*j)).min().unwrap_or(0));
        let under: Vec<Cell> = placed[leg].iter().filter(|(_, c)| c[1] == sole).flat_map(|(_, c)| (ground..sole).map(|y| [c[0], y, c[2]])).collect();
        for c in under {
            if occupied.insert(c) {
                placed[leg].push((BLANK, c));
            }
        }
    }
    // (a torso built block by block stays as it was built)
    let part = &build.parts[torso];
    if part.blocks.is_some() {
        return;
    }
    let row = |y: i32| (-half..=half).flat_map(move |x| (-1..=1).map(move |z| [x, y, z]));
    let carries = |y: i32| row(y).filter(|c| occupied.contains(c)).count() >= WAIST_CARRIES;
    let top = (torso_low..torso_low + 2).find(|y| carries(*y)).unwrap_or(torso_low + 2);
    let tiles: HashSet<Cell> = placed[torso].iter().filter(|(h, _)| part.tiles.iter().any(|t| t.coord == *h)).map(|(_, c)| *c).collect();
    for y in torso_low..=top {
        for c in row(y) {
            if !occupied.contains(&c) && !would_bury_tile(c, &tiles, occupied) {
                occupied.insert(c);
                placed[torso].push((WAIST, c));
            }
        }
        // plate goes on the outside of whatever is there
        let mut plate = |from: Cell, axis: usize, way: i32| {
            let mut c = from;
            while occupied.contains(&c) {
                c[axis] += way;
            }
            if !would_bury_tile(c, &tiles, occupied) {
                occupied.insert(c);
                placed[torso].push((WAIST_PLATE, c));
            }
        };
        for x in -half..=half {
            if part.rarity >= 2 {
                plate([x, y, -1], 2, -1);
            }
            if part.rarity >= 3 {
                plate([x, y, 1], 2, 1);
            }
        }
        if part.rarity >= 4 {
            for z in -1..=1 {
                plate([-half, y, z], 0, -1);
                plate([half, y, z], 0, 1);
            }
        }
    }
}

/// How many of a row's cubes must be there for the waist to hang on it.
const WAIST_CARRIES: usize = 9;

/// Joint heights shared by both legs (from the legs' own cubes, not the pelvis or the connecting strut): the foot is the lowest row, the
/// thigh the highest, the knee splits the rest. Also the last x cell of the left leg, to tell the legs apart.
fn shared_leg_joints(build: &Build, placed: &[Vec<(HexCoord, Cell)>], ymin: i32, style: &crate::chassis::Style) -> Option<(LegJoints, i32)> {
    if style.leg_stretch <= 0 {
        return None;
    }
    let (mut rows, mut zs) = (Vec::new(), Vec::new());
    let mut left_max_x: Option<i32> = None;
    for (i, part) in build.parts.iter().enumerate().filter(|(_, p)| p.slot.is_leg()) {
        for (_, c) in placed[i].iter().filter(|(h, _)| h.q != i32::MAX) {
            rows.push(c[1]);
            zs.push(c[2]);
            if part.slot == BodySlot::LeftLeg {
                left_max_x = Some(left_max_x.map_or(c[0], |m| m.max(c[0])));
            }
        }
    }
    match (rows.iter().min(), rows.iter().max(), zs.iter().min(), zs.iter().max()) {
        (Some(&foot), Some(&thigh), Some(&zlo), Some(&zhi)) => {
            let n = thigh - foot + 1;
            let edge = |row: i32| (row - ymin) as f32 * HEX_FLAT;
            Some((
                LegJoints { ankle: edge(foot + 1), knee: edge(foot + (n + 1) / 2), hip: edge(thigh + 1), pivot_z: (zlo + zhi) as f32 * 0.5 * HEX_FLAT },
                left_max_x.unwrap_or(-1),
            ))
        }
        _ => None,
    }
}

/// Where one cell's cube geometry sits in a part's vertex list (for the garage roll): the hex it came from (q == i32::MAX for fill, struts
/// and the pelvis), its cell, the cube centre in bot-local metres, and the vertex range [start, end).
pub(crate) type CellRange = (HexCoord, Cell, [f32; 3], usize, usize);

fn build_fold(build: &Build, style: &crate::chassis::Style, dead_rel: &std::collections::HashSet<Cell>) -> Vec<PartMesh> {
    build_fold_ranges(build, style, dead_rel, None)
}

pub(crate) fn build_fold_ranges(
    build: &Build,
    style: &crate::chassis::Style,
    dead_rel: &std::collections::HashSet<Cell>,
    mut ranges: Option<&mut Vec<Vec<CellRange>>>,
) -> Vec<PartMesh> {
    let (mut placed, mut occupied) = fold_layout(build, style);
    let intact = placed.clone();
    // Stand the whole bot on the table (from the intact bot, so damage never changes its height).
    let ymin = occupied.iter().map(|c| c[1]).min().unwrap_or(0);
    if !dead_rel.is_empty() {
        // Destroyed cubes (cells as the sim reports them, y measured up from the lowest cube) vanish; their neighbours become exposed.
        let dead: std::collections::HashSet<Cell> = dead_rel.iter().map(|c| [c[0], c[1] + ymin, c[2]]).collect();
        for v in placed.iter_mut() {
            // blanks go with the foot they stand under
            let feet: HashSet<Cell> = v.iter().filter(|(h, _)| *h != BLANK).map(|(_, c)| *c).collect();
            let lost = |c: &Cell| (1..32).map(|up| [c[0], c[1] + up, c[2]]).find(|c| feet.contains(c)).is_none_or(|c| dead.contains(&c));
            v.retain(|(h, c)| {
                let gone = if *h == BLANK { lost(c) } else { dead.contains(c) };
                if gone {
                    occupied.remove(c);
                }
                !gone
            });
        }
    }
    // cubes that are gone, and the living ones beside them: their edges are burnt
    let gone: std::collections::HashSet<Cell> = dead_rel.iter().map(|c| [c[0], c[1] + ymin, c[2]]).collect();
    let burnt = |c: &Cell| {
        !gone.is_empty() && (0..6).any(|k| gone.contains(&[c[0] + [1, -1, 0, 0, 0, 0][k], c[1] + [0, 0, 1, -1, 0, 0][k], c[2] + [0, 0, 0, 0, 1, -1][k]]))
    };
    // the garage's flat layout keeps every hex's own colour; only the standing bot hides its workings under a kit
    let flat = ranges.is_some();
    let shared = shared_leg_joints(build, &intact, ymin, style);
    let pos = |c: Cell| -> [f32; 3] { [c[0] as f32 * HEX_FLAT, (c[1] - ymin) as f32 * HEX_FLAT + HEX_FLAT * 0.5, c[2] as f32 * HEX_FLAT] };
    let inset = if style.look == crate::chassis::Look::Clay { HEX_FLAT - 0.16 } else { HEX_FLAT - 0.04 };
    let exposed = |c: Cell| -> [bool; 6] {
        let free = |d: Cell| !occupied.contains(&[c[0] + d[0], c[1] + d[1], c[2] + d[2]]);
        [free([0, 0, 1]), free([0, 0, -1]), free([1, 0, 0]), free([-1, 0, 0]), free([0, 1, 0]), free([0, -1, 0])]
    };
    let mut out = Vec::new();
    for (i, part) in build.parts.iter().enumerate() {
        let mut verts = Vec::with_capacity(placed[i].len() * 80);
        // Arms end in a hand: the lowest row of real cubes. It hangs a little lower with a dark wrist joint in the gap.
        let is_arm = matches!(part.slot, BodySlot::LeftArm | BodySlot::RightArm);
        let hand_y = if is_arm { placed[i].iter().filter(|(h, _)| h.q != i32::MAX).map(|(_, c)| c[1]).min() } else { None };
        let part_cells: std::collections::HashSet<Cell> = placed[i].iter().map(|(_, c)| *c).collect();
        let mut part_ranges: Vec<CellRange> = Vec::new();
        let has_kit = style.kits.slots.get((part.slot as usize).saturating_sub(1)).copied().flatten().is_some();
        for (h, c) in &placed[i] {
            let cell_start = verts.len();
            let mut p = pos(*c);
            if hand_y == Some(c[1]) && h.q != i32::MAX {
                p[1] -= 0.5;
                if part_cells.contains(&[c[0], c[1] + 1, c[2]]) {
                    // wrist: dark joint block with two pins, centred in the gap above the hand
                    let jy = p[1] + 1.25;
                    cuboid(&mut verts, [p[0], jy, p[2]], [1.15, 0.7, 1.15], [0.20, 0.22, 0.27]);
                    for sx in [-1.0f32, 1.0] {
                        cuboid(&mut verts, [p[0] + sx * 0.62, jy, p[2]], [0.18, 0.38, 0.38], [0.75, 0.78, 0.84]);
                    }
                }
            }
            // a three-hex tile's other hexes are part of it (drawn in its colour, without the anchor's details)
            match part.tile_index_at(*h).map(|k| &part.tiles[k]) {
                // plate is armour, kit or not
                _ if *h == WAIST_PLATE || *h == HIP_PLATE => {
                    cuboid_faces_ao(&mut verts, p, [inset, inset, inset], style.palette.secondary, exposed(*c), *c, &occupied);
                }
                _ if *h == BLANK => cuboid_faces_ao(&mut verts, p, [inset, inset, inset], UNDER_KIT, exposed(*c), *c, &occupied),
                // under a maker's kit the workings are a plain dark frame (the user, 2026-12-13: no markers or muzzles showing through a kit)
                _ if has_kit && !flat => cuboid_faces_ao(&mut verts, p, [inset, inset, inset], UNDER_KIT, exposed(*c), *c, &occupied),
                Some(t) if t.coord != *h => {
                    cuboid_faces_ao(&mut verts, p, [inset, inset, inset], category_color(t), exposed(*c), *c, &occupied);
                }
                Some(t) => {
                    cuboid_faces_ao(&mut verts, p, [inset, inset, inset], category_color(t), exposed(*c), *c, &occupied);
                    if !has_kit {
                        module_details(&mut verts, p, *c, t, &occupied);
                        if t.tile_type == "Lance Mount" {
                            // a capital beam weapon (2026-11-27, the user: "the lance is a giant beam weapon"): a long heavy barrel, a cooling shroud,
                            // and a glowing emitter at the muzzle
                            let gun = [0.24, 0.26, 0.30];
                            cuboid(&mut verts, [p[0], p[1], p[2] - HEX_FLAT * 2.6], [1.7, 1.7, HEX_FLAT * 4.2], gun);
                            cuboid(&mut verts, [p[0], p[1], p[2] - HEX_FLAT * 1.4], [2.4, 2.4, 0.7], [0.36, 0.38, 0.44]);
                            cuboid(&mut verts, [p[0], p[1], p[2] - HEX_FLAT * 3.0], [2.2, 2.2, 0.5], [0.36, 0.38, 0.44]);
                            cuboid(&mut verts, [p[0], p[1] + 1.0, p[2] - HEX_FLAT * 2.2], [0.5, 0.5, HEX_FLAT * 2.6], [0.9, 0.28, 0.24]);
                            cuboid(&mut verts, [p[0], p[1], p[2] - HEX_FLAT * 4.75], [1.3, 1.3, 0.4], [0.55, 0.95, 1.0]);
                        } else if t.tile_type == "Orbiting Array" {
                            // a sphere on the component (the user): a voxel ball of three crossed blocks round a core, in G's teal, with a bright band
                            let c0 = [p[0], p[1] + HEX_FLAT * 0.9, p[2]];
                            let teal = [0.1, 0.6, 0.8];
                            cuboid(&mut verts, c0, [2.2, 2.2, 2.2], teal);
                            cuboid(&mut verts, c0, [3.0, 1.5, 1.5], teal);
                            cuboid(&mut verts, c0, [1.5, 3.0, 1.5], teal);
                            cuboid(&mut verts, c0, [1.5, 1.5, 3.0], teal);
                            cuboid(&mut verts, c0, [2.5, 0.35, 2.5], [0.6, 0.95, 1.0]);
                        } else if t.tile_type == "Weapon Mount" || t.tile_type.contains("Missile") {
                            cuboid(&mut verts, [p[0], p[1], p[2] - HEX_FLAT * 1.1], [0.9, 0.9, HEX_FLAT * 1.2], [0.30, 0.31, 0.35]);
                            // the barrel's end in the element it is set to, or a dull red
                            let lit = t.syn.filter(|s| *s > 0).map_or([0.75, 0.16, 0.12], |s| crate::kit::glow(element_tint(s)));
                            cuboid(&mut verts, [p[0], p[1], p[2] - HEX_FLAT * 1.72], [0.62, 0.62, 0.16], lit);
                        }
                    }
                }
                None => {
                    // Untouched structure: an armoured cube in the shape's colours, dressed according to the look.
                    let base = if *h == WAIST || *h == HIP {
                        [0.30, 0.33, 0.38]
                    } else if *h == ACCENT {
                        style.palette.accent
                    } else if part.slot.is_leg() || part.slot == BodySlot::Backpack {
                        style.palette.secondary
                    } else {
                        style.palette.primary
                    };
                    let ex = exposed(*c);
                    cuboid_faces_ao(&mut verts, p, [inset, inset, inset], base, ex, *c, &occupied);
                    match style.look {
                        crate::chassis::Look::Plain => greeble(&mut verts, p, *c, &occupied),
                        crate::chassis::Look::PinHoles => pin_holes(&mut verts, p, *c, &occupied, base),
                        _ => {}
                    }
                }
            }
            if burnt(c) {
                char_verts(&mut verts[cell_start..]);
            }
            part_ranges.push((*h, *c, p, cell_start, verts.len()));
        }
        if part.slot == BodySlot::Head {
            head_face(&mut verts, &placed[i], &occupied, part, pos);
            if let Some(last) = part_ranges.last_mut() {
                last.4 = verts.len(); // the visor belongs to the head's last cube as far as animation goes
            }
        }
        if let Some(r) = ranges.as_deref_mut() {
            r.push(part_ranges);
        }
        let joints = if part.slot.is_leg() { shared.map(|(j, _)| j) } else { None };
        out.push(PartMesh { slot: part.slot, verts, joints });
    }
    let dressed: Vec<usize> = out.iter().map(|m| m.verts.len()).collect();
    let edges = style.kits.slots[BodySlot::Torso as usize - 1].map_or(crate::kit::HOUSE_EDGES, crate::kit::edges_of);
    crate::kit::with_edges(edges, || frame_pieces(&mut out, build, &intact, ymin, style, shared.map(|(j, _)| j)));
    if let Some(r) = ranges {
        // in the garage's folding animation they ride with their part's last cube, so the folded bot is the standing bot exactly
        for (cells, m) in r.iter_mut().zip(&out) {
            if let Some(last) = cells.last_mut() {
                last.4 = m.verts.len();
            }
        }
    }
    // A maker's body kit: smooth decorative pieces fitted to the intact bot and appended to each slot's mesh (so they ride its animation).
    if !style.kits.is_bare() {
        if let Some(ctx) = kit_ctx(build, &intact, ymin, shared.map(|(j, _)| j)) {
            let before: Vec<usize> = out.iter().map(|m| m.verts.len()).collect();
            let loose = crate::kit::apply_set(&mut out, &style.kits, &ctx);
            // a painted bot's kit wears its scheme (an unpainted one keeps its maker's colours)
            if style.palette != crate::chassis::Palette::STEEL {
                let p = style.palette;
                crate::kit::recolour(&mut out, &before, &style.kits, &ctx, [p.primary, p.secondary, p.accent]);
            }
            // the kit is fitted to each part's bounds; it is shrink-wrapped onto the part's real cubes, so the bot's outline is its hex layout (the kit
            // conforms to the extent `KIT_REACH` allows)
            let mut fitted: Vec<(usize, usize)> = before.iter().map(|s| (*s, *s)).collect();
            for (k, (m, start)) in out.iter_mut().zip(before).enumerate() {
                if let Some(i) = build.parts.iter().position(|p| p.slot == m.slot) {
                    let cells: std::collections::HashSet<Cell> = intact[i].iter().map(|(_, c)| *c).collect();
                    // (the kit's loose pieces, on the end, stand clear: branches and antennas are not pulled back onto the cubes)
                    let end = m.verts.len() - loose[m.slot as usize - 1].min(m.verts.len() - start);
                    fitted[k] = (start, end);
                    crate::kit::conform_to_cells(
                        &mut m.verts[..end],
                        start,
                        &cells,
                        ymin,
                        if matches!(kit_edges(style, m.slot), crate::kit::Edges::Cut { face: crate::kit::Face::Ridge | crate::kit::Face::Facet, .. }) {
                            KIT_REACH + 0.5
                        } else {
                            KIT_REACH
                        },
                    );
                    // what the wrap still leaves bare is dressed in the maker's style (painted bots in their own colours)
                    if let Some(kit) = style.kits.slots[m.slot as usize - 1].and_then(crate::kit::by_id) {
                        let p = style.palette;
                        let col = if p != crate::chassis::Palette::STEEL { [p.primary, p.secondary, p.accent] } else { crate::kit_cover::colours(kit.palette) };
                        let mut col = col;
                        if kit.id == "velocity" && !matches!(m.slot, BodySlot::Torso | BodySlot::Head | BodySlot::Backpack) {
                            col[0] = SLENDER; // its limbs are a bright blade on a dark frame, which reads as thin
                        }
                        let mut extra = Vec::new();
                        crate::kit_cover::dress(kit.id, kit_edges(style, m.slot), &cells, &gone, !m.slot.is_leg(), &m.verts[start..], ymin, col, &mut extra);
                        m.verts.append(&mut extra);
                    }
                }
            }
            crate::kit::apply_tiers(&mut out, &style.kits, &ctx, (style.palette != crate::chassis::Palette::STEEL).then_some(style.palette.accent));
            // last, the whole dress gets its depth from front to back (the loose branches and tails keep their shape)
            for (m, (start, end)) in out.iter_mut().zip(fitted) {
                if style.kits.slots[m.slot as usize - 1].is_none() {
                    continue;
                }
                let own = match m.slot {
                    BodySlot::Torso => Some(ctx.torso),
                    BodySlot::Backpack => ctx.pack,
                    BodySlot::LeftArm => ctx.larm,
                    BodySlot::RightArm => ctx.rarm,
                    BodySlot::LeftLeg => ctx.lleg,
                    BodySlot::RightLeg => ctx.rleg,
                    _ => None,
                };
                let Some(b) = own else { continue };
                let Some(swell) = crate::kit_depth::swell_of(kit_edges(style, m.slot), m.slot, &b, ctx.pack.is_some()) else { continue };
                let tail = m.verts.split_off(start);
                let (kit, rest) = tail.split_at(end - start);
                let (loose, extra) = rest.split_at(loose[m.slot as usize - 1].min(rest.len()));
                let mut dress = [kit, extra].concat();
                swell.apply(&mut dress, &b);
                m.verts.append(&mut dress);
                m.verts.extend_from_slice(loose);
                if m.slot == BodySlot::Backpack && !flat {
                    let left = build.parts.iter().position(|p| p.slot == m.slot).map(|i| placed[i].iter().map(|(h, _)| *h).collect()).unwrap_or_default();
                    bolt_on(build, style, &ctx, &left, m, start);
                }
            }
        }
    }
    if !gone.is_empty() {
        // what was fixed to a lost cube falls with it, and what is beside one is burnt
        for (m, start) in out.iter_mut().zip(dressed) {
            let Some(i) = build.parts.iter().position(|p| p.slot == m.slot) else { continue };
            let cells: Vec<Cell> = intact[i].iter().map(|(_, c)| *c).collect();
            let known: std::collections::HashSet<Cell> = cells.iter().copied().collect();
            let mut kept = Vec::with_capacity(m.verts.len() - start);
            for t in shatter(&m.verts[start..]).as_chunks::<3>().0 {
                let mid = mul(add(add(t[0].pos, t[1].pos), t[2].pos), 1.0 / 3.0);
                let Some(c) = nearest_cell(mid, &cells, &known, ymin) else { continue };
                if gone.contains(&c) {
                    continue;
                }
                let at = kept.len();
                kept.extend_from_slice(t);
                if burnt(&c) {
                    char_verts(&mut kept[at..]);
                }
            }
            m.verts.truncate(start);
            m.verts.append(&mut kept);
        }
    }
    out
}

/// Put the maker's thrusters, wings and shoulder weapons on a backpack that wears its kit from vertex `start` on. `left`: the hexes of the pack
/// that are not shot off; a weapon goes with its own.
fn bolt_on(build: &Build, style: &Style, ctx: &crate::kit::KitCtx, left: &HashSet<HexCoord>, m: &mut PartMesh, start: usize) {
    use crate::kit_pack::{Gun, GunKind};
    let Some(part) = build.parts.iter().find(|p| p.slot == BodySlot::Backpack) else { return };
    let Some(kit) = style.kits.slots[BodySlot::Backpack as usize - 1].and_then(crate::kit::by_id) else { return };
    let Some(pack) = ctx.pack else { return };
    let guns: Vec<Gun> = part
        .tiles
        .iter()
        .filter(|t| left.contains(&t.coord))
        .filter_map(|t| {
            let kind = match t.tile_type.as_str() {
                "Lance Mount" => GunKind::Lance,
                "Weapon Mount" => GunKind::Cannon,
                other if other.contains("Missile") => GunKind::Missiles,
                _ => return None,
            };
            Some(Gun { kind, light: t.syn.filter(|s| *s > 0).map_or([0.75, 0.16, 0.12], element_tint) })
        })
        .take(2)
        .collect();
    let back = crate::kit_pack::surface(&m.verts[start..], &pack);
    let p = style.palette;
    let col = if p != crate::chassis::Palette::STEEL { [p.primary, p.secondary, p.accent] } else { crate::kit_cover::colours(kit.palette) };
    let at = crate::kit_pack::Place { pack, back, torso: ctx.torso, head: ctx.head };
    crate::kit::with_edges(kit_edges(style, BodySlot::Backpack), || crate::kit_pack::rig(kit.id, &at, part.rarity, &guns, col, &mut m.verts));
}

/// How the kit on a slot is cut (sharp ridges stand further off the cubes than slabs do).
fn kit_edges(style: &crate::chassis::Style, slot: BodySlot) -> crate::kit::Edges {
    style.kits.slots[slot as usize - 1].map_or(crate::kit::HOUSE_EDGES, |k| crate::kit::edges_on(k, slot))
}

/// The frame of Velocity's limbs, behind their bright blades.
const SLENDER: [f32; 3] = [0.18, 0.20, 0.26];

/// The colour of a bot's cubes under a maker's kit.
const UNDER_KIT: [f32; 3] = [0.17, 0.18, 0.21];

/// A light in an element's colour (the synergy order: 1 fire, 2 ice, 3 lightning, 4 vortex, 5 poison, 6 explosion, 7 kinetic, 8 pierce, 9 vampiric).
fn element_tint(s: u8) -> [f32; 3] {
    match s {
        1 => [1.0, 0.42, 0.10],
        2 => [0.45, 0.85, 1.0],
        3 => [1.0, 0.95, 0.35],
        4 => [0.70, 0.35, 1.0],
        5 => [0.45, 1.0, 0.25],
        6 => [1.0, 0.60, 0.15],
        9 => [1.0, 0.15, 0.30],
        _ => [0.90, 0.92, 1.0],
    }
}

/// Burn some geometry: dark soot over most of its colour, and its lights out.
fn char_verts(verts: &mut [Vertex]) {
    for v in verts {
        for k in 0..3 {
            v.color[k] = v.color[k].min(1.0) * 0.38 + [0.035, 0.028, 0.024][k];
        }
    }
}

/// The same surface in triangles no bigger than about a cube, so a broad plate can lose the piece over a lost cube and keep the rest.
fn shatter(verts: &[Vertex]) -> Vec<Vertex> {
    let mut out = Vec::with_capacity(verts.len() * 2);
    let mut todo: Vec<[Vertex; 3]> = verts.as_chunks::<3>().0.iter().map(|t| [t[0], t[1], t[2]]).collect();
    while let Some(t) = todo.pop() {
        let edge = |k: usize| {
            let d = sub(t[(k + 1) % 3].pos, t[k].pos);
            dot(d, d)
        };
        let k = (0..3).max_by(|&a, &b| edge(a).total_cmp(&edge(b))).unwrap_or(0);
        if edge(k) <= (HEX_FLAT * 0.75).powi(2) {
            out.extend_from_slice(&t);
            continue;
        }
        let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
        let half = |x: [f32; 3], y: [f32; 3]| mul(add(x, y), 0.5);
        let mid = Vertex { pos: half(a.pos, b.pos), normal: half(a.normal, b.normal), color: a.color };
        todo.push([a, mid, c]);
        todo.push([mid, b, c]);
    }
    out
}

/// The cube of a part nearest to a point.
fn nearest_cell(p: [f32; 3], cells: &[Cell], known: &std::collections::HashSet<Cell>, ymin: i32) -> Option<Cell> {
    let own = [(p[0] / HEX_FLAT).round() as i32, ((p[1] - HEX_FLAT * 0.5) / HEX_FLAT).round() as i32 + ymin, (p[2] / HEX_FLAT).round() as i32];
    if known.contains(&own) {
        return Some(own);
    }
    let d2 = |c: &Cell| {
        let d = sub(p, [c[0] as f32 * HEX_FLAT, (c[1] - ymin) as f32 * HEX_FLAT + HEX_FLAT * 0.5, c[2] as f32 * HEX_FLAT]);
        dot(d, d)
    };
    cells.iter().copied().min_by(|a, b| d2(a).total_cmp(&d2(b)))
}

/// Body shape the cubes alone do not give: a waist under the chest, hips with a joint at each leg, and shoulders over bare arms. Drawing only:
/// they are never cells, so they change neither what can be hit nor the bot's mass (`fold_layout` sets both).
fn frame_pieces(out: &mut [PartMesh], build: &Build, placed: &[Vec<(HexCoord, Cell)>], ymin: i32, style: &crate::chassis::Style, joints: Option<LegJoints>) {
    use crate::kit::{cyl, Rb};
    let bounds = |slot: BodySlot| {
        let i = build.parts.iter().position(|p| p.slot == slot)?;
        let cells: Vec<Cell> = placed[i].iter().filter(|(h, _)| h.q != i32::MAX).map(|(_, c)| *c).collect();
        crate::kit::bounds_of(&cells, ymin)
    };
    let kitted = |slot: BodySlot| style.kits.slots.get((slot as usize).saturating_sub(1)).copied().flatten().is_some();
    let shade = |c: [f32; 3], k: f32| [c[0] * k, c[1] * k, c[2] * k];
    let joint = [0.20, 0.22, 0.26];
    let limb = |slot: BodySlot| if kitted(slot) { UNDER_KIT } else { shade(style.palette.secondary, 0.82) };
    let torso = bounds(BodySlot::Torso);
    let (left, right) = (bounds(BodySlot::LeftLeg), bounds(BodySlot::RightLeg));
    for m in out.iter_mut() {
        match m.slot {
            BodySlot::Torso => {
                let (Some(t), Some(j)) = (torso, joints) else { continue };
                let (c, h) = (t.c(), t.h());
                let gap = t.lo[1] - j.hip;
                if gap > 0.5 && gap < HEX_FLAT * 6.0 {
                    let half = [(h[0] * 0.55).clamp(1.5, 4.0), gap * 0.5 + 0.35, (h[2] * 0.75).clamp(1.4, 3.0)];
                    Rb::new([c[0], j.hip + gap * 0.5, c[2]], half).r(0.7).taper(1.15, 1.1).col(&mut m.verts, joint);
                    Rb::new([c[0], j.hip + gap * 0.5, c[2]], [half[0] + 0.25, 0.3, half[2] + 0.25]).r(0.2).col(&mut m.verts, shade(style.palette.accent, 0.9));
                }
            }
            BodySlot::LeftLeg | BodySlot::RightLeg => {
                let own = if m.slot == BodySlot::LeftLeg { left } else { right };
                let (Some(l), Some(j)) = (own, joints) else { continue };
                let (c, h) = (l.c(), l.h());
                // above the hinge, so it stays with the pelvis while the leg swings under it
                Rb::new([c[0], j.hip + 0.85, c[2]], [h[0] + 0.25, 0.85, (h[2] + 0.2).min(3.2)]).r(0.55).taper(0.85, 0.9).col(&mut m.verts, limb(m.slot));
                // the hinge itself, a drum along the axis the leg turns about
                cyl(&mut m.verts, [c[0] - h[0] - 0.35, j.hip, j.pivot_z], [c[0] + h[0] + 0.35, j.hip, j.pivot_z], 0.8, 10, joint);
                if let (BodySlot::LeftLeg, Some(r)) = (m.slot, right) {
                    let (a, b) = (c[0], r.c()[0]);
                    Rb::new([(a + b) * 0.5, j.hip + 0.8, c[2]], [(b - a).abs() * 0.5, 0.7, (h[2] * 0.7).clamp(1.0, 2.4)]).r(0.4).col(&mut m.verts, joint);
                }
            }
            BodySlot::LeftArm | BodySlot::RightArm if !kitted(m.slot) => {
                let Some(a) = bounds(m.slot) else { continue };
                let (c, h) = (a.c(), a.h());
                // a low rounded cap in the body's own colour, a little wider than the arm
                Rb::new([c[0], a.hi[1] - 0.1, c[2]], [h[0] + 0.3, 0.85, (h[2] + 0.3).min(3.2)])
                    .r(0.75)
                    .n(4)
                    .taper(0.9, 0.9)
                    .col(&mut m.verts, shade(style.palette.primary, 0.9));
            }
            _ => {}
        }
    }
}

/// Measure the bot for a body kit: the bounds of each part and the leg joints.
fn kit_ctx(build: &Build, placed: &[Vec<(HexCoord, Cell)>], ymin: i32, joints: Option<LegJoints>) -> Option<crate::kit::KitCtx> {
    let of = |slot: BodySlot| -> Option<crate::kit::Bounds> {
        let i = build.parts.iter().position(|p| p.slot == slot)?;
        let cells: Vec<Cell> = placed[i].iter().map(|(_, c)| *c).collect();
        crate::kit::bounds_of(&cells, ymin)
    };
    let torso = of(BodySlot::Torso)?;
    let (lleg, rleg) = (of(BodySlot::LeftLeg), of(BodySlot::RightLeg));
    let leg_top = lleg.or(rleg).map_or(torso.lo[1], |l| l.hi[1]);
    let (ankle, knee, hip) = match joints {
        Some(j) => (j.ankle, j.knee, j.hip),
        None => (leg_top / 6.0, leg_top / 2.0, leg_top),
    };
    Some(crate::kit::KitCtx {
        torso,
        head: of(BodySlot::Head),
        larm: of(BodySlot::LeftArm),
        rarm: of(BodySlot::RightArm),
        lleg,
        rleg,
        pack: of(BodySlot::Backpack),
        ankle,
        knee,
        hip,
    })
}

/// The face on the front of the head, reflecting the cockpit inside: a dark glass visor with two glowing eyes. Every bot's head gets one.
fn head_face(out: &mut Vec<Vertex>, cells: &[(HexCoord, Cell)], occupied: &std::collections::HashSet<Cell>, part: &Part, pos: impl Fn(Cell) -> [f32; 3]) {
    // Front-most head cube (smallest z, then highest y); real tiles only, not struts.
    let front = cells.iter().filter(|(h, _)| h.q != i32::MAX).map(|(_, c)| *c).min_by_key(|c| (c[2], -c[1]));
    let Some(c) = front else { return };
    let mut n = c;
    n[2] -= 1;
    if occupied.contains(&n) {
        return;
    }
    let p = pos(c);
    // A cockpit canopy, not a painted face: armoured brow, three framed glass panes with mullions, cheek posts, a chin plate with
    // vents and a sensor lens, all standing proud of the head's front face (BattleTech-style Bushwacker / Daishi / Supernova cues).
    let glow = rarity_color(part.rarity).unwrap_or([0.45, 0.90, 1.0]);
    let armour = [0.44, 0.47, 0.52];
    let dark = [0.17, 0.19, 0.23];
    let glass = [0.07, 0.17, 0.23];
    let glass_lit = crate::kit::glow([0.30, 0.90, 1.0]); // the cockpit's light shows through
    let mut fb = |uv: [f32; 2], wh: [f32; 2], depth: f32, col: [f32; 3]| face_box(out, p, 2, -1, uv, wh, depth, col);
    fb([0.0, 0.74], [2.0, 0.42], 0.50, armour); // heavy brow slab
    fb([0.0, 0.52], [1.7, 0.10], 0.62, dark); // brow shadow lip
    fb([-0.93, 0.18], [0.14, 0.78], 0.34, armour); // cheek posts
    fb([0.93, 0.18], [0.14, 0.78], 0.34, armour);
    fb([-0.56, 0.16], [0.56, 0.62], 0.10, glass); // left pane
    fb([0.56, 0.16], [0.56, 0.62], 0.10, glass); // right pane
    fb([0.0, 0.16], [0.48, 0.66], 0.20, glass_lit); // centre pane, lit from inside, sits proud
    for u in [-0.27f32, 0.27] {
        fb([u, 0.16], [0.08, 0.70], 0.24, dark); // mullions
    }
    fb([0.0, -0.20], [1.5, 0.12], 0.30, armour); // sill
    fb([0.0, -0.62], [1.30, 0.34], 0.34, armour); // chin plate
    for u in [-0.3f32, 0.0, 0.3] {
        fb([u, -0.62], [0.10, 0.20], 0.38, dark); // vent slits
    }
    fb([0.74, -0.62], [0.26, 0.26], 0.42, crate::kit::glow(glow)); // sensor lens
}

/// Each part's cube count in the laid-out bot (its displacement: armour fill and struts included), with its slot.
pub fn part_volumes(build: &Build, chassis: &Chassis) -> Vec<(BodySlot, usize)> {
    let (placed, _) = fold_layout(build, &chassis.style);
    build.parts.iter().zip(placed.iter()).map(|(p, cells)| (p.slot, cells.iter().filter(|(h, _)| *h != BLANK).count())).collect()
}

/// Total cube count of the laid-out bot (armour fill and struts included): the "mass" the torso has to carry.
pub fn bot_mass(build: &Build, chassis: &Chassis) -> usize {
    let (placed, occupied) = fold_layout(build, &chassis.style);
    occupied.len() - placed.iter().flatten().filter(|(h, _)| *h == BLANK).count()
}

/// Where a first-person camera sits (metres, bot-local): just in front of the head's front-most cube, or above the torso if there is no head.
pub fn bot_eye(build: &Build, chassis: &Chassis) -> [f32; 3] {
    let (placed, occupied) = fold_layout(build, &chassis.style);
    let ymin = occupied.iter().map(|c| c[1]).min().unwrap_or(0);
    let world = |c: Cell| [c[0] as f32 * HEX_FLAT, (c[1] - ymin) as f32 * HEX_FLAT + HEX_FLAT * 0.5, c[2] as f32 * HEX_FLAT];
    let head = build.parts.iter().position(|p| p.slot == BodySlot::Head);
    if let Some(hi) = head {
        if let Some(c) = placed[hi].iter().filter(|(h, _)| h.q != i32::MAX).map(|(_, c)| *c).min_by_key(|c| (c[2], -c[1])) {
            let p = world(c);
            return [p[0], p[1] + 0.2, p[2] - HEX_FLAT * 0.5 - 0.3];
        }
    }
    let top = occupied.iter().map(|c| c[1]).max().unwrap_or(0);
    [0.0, (top - ymin) as f32 * HEX_FLAT + HEX_FLAT, 0.0]
}

/// A weapon mount tile's barrel tip with which tile it is.
#[derive(Clone, Debug)]
pub struct MountMuzzle {
    pub muzzle: pixbots_sim::Muzzle,
    pub slot: BodySlot,
    pub coord: (i32, i32),
    pub tile_type: String,
}

/// Barrel tips of the bot's weapon mounts (bot-local metres) with the mount cube each belongs to (so a gun is lost with its arm), and which tile
/// each is. Arms' hand rows hang 0.5 m lower, as in the mesh.
pub fn weapon_muzzles(build: &Build, chassis: &Chassis) -> Vec<MountMuzzle> {
    let (placed, occupied) = fold_layout(build, &chassis.style);
    let ymin = occupied.iter().map(|c| c[1]).min().unwrap_or(0);
    let mut out = Vec::new();
    for (i, part) in build.parts.iter().enumerate() {
        let hand_y = if matches!(part.slot, BodySlot::LeftArm | BodySlot::RightArm) {
            placed[i].iter().filter(|(h, _)| h.q != i32::MAX).map(|(_, c)| c[1]).min()
        } else {
            None
        };
        let group = if part.slot.is_leg() { pixbots_sim::GROUP_LEGS } else { pixbots_sim::GROUP_TORSO };
        for (h, c) in &placed[i] {
            let Some(t) = part.tiles.iter().find(|t| t.coord == *h) else { continue };
            if t.tile_type == "Weapon Mount" || t.tile_type.contains("Missile") || t.tile_type.contains("Lance") || t.tile_type == "Orbiting Array" {
                let mut y = (c[1] - ymin) as f32 * HEX_FLAT + HEX_FLAT * 0.5;
                if hand_y == Some(c[1]) {
                    y -= 0.5;
                }
                out.push(MountMuzzle {
                    muzzle: pixbots_sim::Muzzle {
                        // barrel tip: 3.4 m ahead of a mount's centre, at the end of a Lance's long barrel
                        pos: [c[0] as f32 * HEX_FLAT, y, c[2] as f32 * HEX_FLAT - HEX_FLAT * if t.tile_type == "Lance Mount" { 4.9 } else { 1.7 }],
                        mount: Some((group, [c[0], c[1] - ymin, c[2]])),
                    },
                    slot: part.slot,
                    coord: (h.q, h.r),
                    tile_type: t.tile_type.clone(),
                });
            }
        }
    }
    out
}

/// Barrel tips of the bot's weapon mounts (see `weapon_muzzles`).
pub fn muzzles(build: &Build, chassis: &Chassis) -> Vec<pixbots_sim::Muzzle> {
    weapon_muzzles(build, chassis).into_iter().map(|m| m.muzzle).collect()
}

/// Hit points by cube kind (placeholder balance, to tune): armour fill is cheap, modules cost more, the reactor core is the tough heart.
const HP_ARMOUR: f32 = 45.0;
/// The plate over a better torso's waist.
const HP_PLATE: f32 = 90.0;
const HP_MODULE: f32 = 90.0;
const HP_CORE: f32 = 150.0;

/// The bot as sim data: every cube with its group (legs rotate with the legs, everything else with the torso), hit points and core flag.
/// Cells are in the build lattice with y measured up from the bot's lowest cube, matching the mesh and the muzzles.
pub fn body_spec(build: &Build, chassis: &Chassis) -> pixbots_sim::BodySpec {
    let (placed, occupied) = fold_layout(build, &chassis.style);
    let ymin = occupied.iter().map(|c| c[1]).min().unwrap_or(0);
    let mut cubes = Vec::with_capacity(occupied.len());
    for (i, part) in build.parts.iter().enumerate() {
        let group = if part.slot.is_leg() { pixbots_sim::GROUP_LEGS } else { pixbots_sim::GROUP_TORSO };
        for (h, c) in placed[i].iter().filter(|(h, _)| *h != BLANK) {
            let tile = part.tiles.iter().find(|t| t.coord == *h);
            let (hp, core) = match tile {
                Some(t) if t.tile_type == "Core Reactor" => (HP_CORE, true),
                Some(_) => (HP_MODULE, false),
                None if *h == WAIST_PLATE || *h == HIP_PLATE => (HP_PLATE, false),
                None => (HP_ARMOUR, false),
            };
            // the head's real modules are the cockpit: destroy them all and the bot dies
            let head = part.slot == BodySlot::Head && tile.is_some();
            cubes.push(pixbots_sim::CubeSpec { cell: [c[0], c[1] - ymin, c[2]], group, hp, core, head });
        }
    }
    let rig = shared_leg_joints(build, &placed, ymin, &chassis.style).map(|(j, left_max_x)| pixbots_sim::LegRig {
        ankle: j.ankle,
        knee: j.knee,
        hip: j.hip,
        pivot_z: j.pivot_z,
        left_max_x,
    });
    // the arms, so their hit cubes can swing with the crawl (hinged where the renderer hinges them: the arm's top and z centre)
    let arm_cells = |slot: BodySlot| -> Vec<[i32; 3]> {
        build.parts.iter().enumerate().filter(|(_, p)| p.slot == slot).flat_map(|(i, _)| placed[i].iter().map(|(_, c)| [c[0], c[1] - ymin, c[2]])).collect()
    };
    let (left, right) = (arm_cells(BodySlot::LeftArm), arm_cells(BodySlot::RightArm));
    let arms = if left.is_empty() && right.is_empty() {
        None
    } else {
        let top = left.iter().chain(right.iter()).map(|c| c[1]).max().unwrap_or(0);
        let zc = |v: &Vec<[i32; 3]>| {
            let z = || v.iter().map(|c| c[2]);
            z().min().zip(z().max()).map_or(0.0, |(lo, hi)| (lo + hi) as f32 * 0.5 * HEX_FLAT)
        };
        Some(pixbots_sim::ArmRig { shoulder_y: (top + 1) as f32 * HEX_FLAT, pivot_z: [zc(&left), zc(&right)], left, right })
    };
    pixbots_sim::BodySpec { cubes, rig, arms }
}

pub fn build_meshes(build: &Build, chassis: &Chassis, mode: MeshMode) -> Vec<PartMesh> {
    match mode {
        MeshMode::Slab => build.parts.iter().map(|p| build_part(p, chassis)).collect(),
        MeshMode::Fold => build_fold(build, &chassis.style, &std::collections::HashSet::new()),
    }
}

/// Fold-mode meshes with some cubes destroyed (cells in the sim's lattice: y up from the lowest cube).
pub fn build_meshes_masked(build: &Build, chassis: &Chassis, dead: &std::collections::HashSet<[i32; 3]>) -> Vec<PartMesh> {
    build_fold(build, &chassis.style, dead)
}

#[cfg(test)]
mod ao_tests {
    use super::*;

    #[test]
    fn a_crease_darkens_the_corners_beside_it_and_open_edges_get_a_lighter_strip() {
        let cell = [0, 0, 0];
        let lonely: std::collections::HashSet<Cell> = [cell].into_iter().collect();
        let mut alone = Vec::new();
        cuboid_faces_ao(&mut alone, [0.0; 3], [2.0; 3], [0.5; 3], [false, false, false, false, true, false], cell, &lonely);
        // a lone cube's top: every corner fully lit, and a strip on all four open edges (6 + 4 * 6 vertices)
        assert_eq!(alone.len(), 30);
        assert!(alone[..6].iter().all(|v| (v.color[0] - 0.5).abs() < 1e-5));
        assert!(alone[6..].iter().all(|v| v.color[0] > 0.55), "the edge strips are lighter");
        // a cube rising beside it, one up and one across: the top face's corners on that side darken, and that edge is no longer open
        let creased: std::collections::HashSet<Cell> = [cell, [1, 1, 0]].into_iter().collect();
        let mut c = Vec::new();
        cuboid_faces_ao(&mut c, [0.0; 3], [2.0; 3], [0.5; 3], [false, false, false, false, true, false], cell, &creased);
        let near: Vec<f32> = c[..6].iter().filter(|v| v.pos[0] > 0.0).map(|v| v.color[0]).collect();
        let far: Vec<f32> = c[..6].iter().filter(|v| v.pos[0] < 0.0).map(|v| v.color[0]).collect();
        assert!(near.iter().all(|x| *x < 0.5 * 0.9) && far.iter().all(|x| (x - 0.5).abs() < 1e-5), "near {near:?} far {far:?}");
        assert_eq!(c.len(), 6 + 3 * 6, "three open edges left");
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::load::parse_build;

    fn tiny() -> Build {
        parse_build(
            r#"{"components":{"1":{"slot_type":1,"valid_hexes":[{"q":0,"r":0},{"q":1,"r":0},{"q":0,"r":1}],
            "tiles":[{"tile_type":"Weapon Mount","category":5,"q":1,"r":0}]}}}"#,
        )
        .unwrap()
    }

    #[test]
    fn one_prism_is_72_vertices_per_hex_and_finite() {
        let m = build_meshes(&tiny(), &Chassis::standard(), MeshMode::Slab);
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].verts.len(), 3 * 6 * 12); // 3 hexes x 6 sides x (cap + back cap + 2 side) triangles x 3 vertices
        assert!(m[0].verts.iter().all(|v| v.pos.iter().chain(v.normal.iter()).all(|c| c.is_finite())));
    }

    #[test]
    fn weapon_mount_sticks_out_further_than_a_plain_plate() {
        let m = build_meshes(&tiny(), &Chassis::standard(), MeshMode::Slab);
        let max_z = m[0].verts.iter().map(|v| v.pos[2]).fold(f32::MIN, f32::max);
        let min_z = m[0].verts.iter().map(|v| v.pos[2]).fold(f32::MAX, f32::min);
        assert!(max_z > 2.5 && (max_z - min_z) > 2.5, "{min_z}..{max_z}"); // torso plane is z=0, mount depth ~2.8
    }

    #[test]
    fn triangles_face_their_normals() {
        let m = build_meshes(&tiny(), &Chassis::standard(), MeshMode::Slab);
        for t in m[0].verts.chunks(3) {
            let g = cross(sub(t[1].pos, t[0].pos), sub(t[2].pos, t[0].pos));
            assert!(dot(g, t[0].normal) >= -1e-4);
        }
    }

    #[test]
    fn fold_puts_the_six_neighbours_on_the_six_faces_of_the_cube() {
        let o = HexCoord::new(0, 0);
        let mut faces: Vec<[i32; 3]> = (0..6).map(|d| fold_cell(o.neighbor(d))).collect();
        faces.sort();
        faces.dedup();
        assert_eq!(faces.len(), 6);
        for f in faces {
            assert_eq!(f.iter().map(|c| c.abs()).sum::<i32>(), 1, "{f:?} is not a face neighbour");
        }
    }

    #[test]
    fn fold_is_injective_and_keeps_distance_along_rays() {
        let mut seen = std::collections::HashSet::new();
        for q in -8..=8 {
            for r in -8..=8 {
                assert!(seen.insert(fold_cell(HexCoord::new(q, r))), "collision at {q},{r}");
            }
        }
        // Straight hex lines stay straight cube lines.
        assert_eq!(fold_cell(HexCoord::new(3, 0)), [3, 0, 0]);
        assert_eq!(fold_cell(HexCoord::new(0, 3)), [0, 0, 3]);
        assert_eq!(fold_cell(HexCoord::new(-3, 0)), [-3, 0, 0]);
    }

    fn face_components(cells: &std::collections::HashSet<Cell>) -> usize {
        let mut seen = std::collections::HashSet::new();
        let mut comps = 0;
        for &start in cells {
            if seen.contains(&start) {
                continue;
            }
            comps += 1;
            let mut stack = vec![start];
            while let Some(c) = stack.pop() {
                if !seen.insert(c) {
                    continue;
                }
                for axis in 0..3 {
                    for sgn in [-1, 1] {
                        let mut n = c;
                        n[axis] += sgn;
                        if cells.contains(&n) && !seen.contains(&n) {
                            stack.push(n);
                        }
                    }
                }
            }
        }
        comps
    }

    /// "It should all be touching": every placed cube must belong to one face-connected structure.
    #[test]
    fn real_loadout_is_one_face_connected_solid_in_fold_mode() {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config/g/loadouts/full_auto.json");
        if !p.exists() {
            return;
        }
        let b = crate::load::load_build(p.to_str().unwrap()).unwrap();
        let (placed, occupied) = fold_layout(&b, &crate::chassis::Style::standard());
        let mut owner: std::collections::HashMap<Cell, usize> = std::collections::HashMap::new();
        let mut clashes = Vec::new();
        for (i, v) in placed.iter().enumerate() {
            for (_, c) in v {
                if let Some(j) = owner.insert(*c, i) {
                    clashes.push(format!("{:?}<->{:?} at {:?}", b.parts[j].slot, b.parts[i].slot, c));
                }
            }
        }
        assert!(clashes.is_empty(), "cubes overlap: {:?}", clashes);
        assert_eq!(face_components(&occupied), 1, "bot is not one face-connected structure");
    }

    #[test]
    fn a_makers_bot_has_its_head_on_top_its_pack_behind_and_is_one_piece() {
        for maker in 0..8 {
            for rarity in 0..5 {
                let parts = crate::displacement::SLOTS.iter().filter_map(|s| crate::partgen::generate(*s, rarity, maker, 1)).collect();
                let b = Build { name: "b".into(), parts };
                let (placed, occupied) = fold_layout(&b, &crate::chassis::Style::standard());
                assert_eq!(placed.iter().map(Vec::len).sum::<usize>(), occupied.len(), "{maker} r{rarity}: cubes overlap");
                assert_eq!(face_components(&occupied), 1, "{maker} r{rarity} is in pieces");
                let of = |slot: BodySlot| &placed[b.parts.iter().position(|p| p.slot == slot).unwrap()];
                let mean = |slot: BodySlot, k: usize| of(slot).iter().map(|(_, c)| c[k] as f32).sum::<f32>() / of(slot).len() as f32;
                let (torso, head, pack) = (BodySlot::Torso, BodySlot::Head, BodySlot::Backpack);
                assert!(mean(head, 1) > mean(torso, 1) + 2.0 && mean(head, 2).abs() < 1.5, "{maker} r{rarity}: the head");
                assert!(mean(pack, 2) > mean(torso, 2) + 1.5 && mean(pack, 0).abs() < 1.0, "{maker} r{rarity}: the pack");
            }
        }
    }

    #[test]
    fn different_modules_in_the_same_slot_look_different() {
        let mk = |ty: &str| {
            parse_build(&format!(
                r#"{{"components":{{"1":{{"slot_type":1,"valid_hexes":[{{"q":0,"r":0}}],"tiles":[{{"tile_type":"{ty}","category":1,"q":0,"r":0}}]}}}}}}"#
            ))
            .unwrap()
        };
        let sig = |ty: &str| {
            let m = build_meshes(&mk(ty), &Chassis::standard(), MeshMode::Fold);
            let v = &m[0].verts;
            (v.len(), v.iter().fold(0u64, |h, x| h.wrapping_mul(31).wrapping_add(x.pos[0].to_bits() as u64 ^ x.color[1].to_bits() as u64)))
        };
        let kinds = ["Splitter", "Reflector", "Amplifier", "Core Reactor", "Actuator", "Shield Generator", "Right Arm Link", "Energy Intake"];
        let sigs: Vec<_> = kinds.iter().map(|k| sig(k)).collect();
        for i in 0..sigs.len() {
            for j in i + 1..sigs.len() {
                assert_ne!(sigs[i], sigs[j], "{} and {} look identical", kinds[i], kinds[j]);
            }
        }
    }

    #[test]
    fn higher_rarity_adds_trim() {
        let mk = |r: u8| {
            parse_build(&format!(
                r#"{{"components":{{"1":{{"slot_type":1,"valid_hexes":[{{"q":0,"r":0}}],"tiles":[{{"tile_type":"Amplifier","category":1,"rarity":{r},"q":0,"r":0}}]}}}}}}"#
            ))
            .unwrap()
        };
        let n = |r| build_meshes(&mk(r), &Chassis::standard(), MeshMode::Fold)[0].verts.len();
        assert!(n(3) > n(0));
    }

    /// User feedback: arms must not touch the legs, and the stance must be narrower than the shoulders.
    #[test]
    fn arms_do_not_touch_legs_and_stance_is_narrower_than_shoulders() {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config/g/loadouts/full_auto.json");
        if !p.exists() {
            return;
        }
        let b = crate::load::load_build(p.to_str().unwrap()).unwrap();
        let (placed, _) = fold_layout(&b, &crate::chassis::Style::standard());
        let cells = |pred: &dyn Fn(BodySlot) -> bool| -> Vec<Cell> {
            b.parts.iter().enumerate().filter(|(_, pt)| pred(pt.slot)).flat_map(|(i, _)| placed[i].iter().map(|(_, c)| *c)).collect()
        };
        let legs = cells(&|s| s.is_leg());
        let arms = cells(&|s| matches!(s, BodySlot::LeftArm | BodySlot::RightArm));
        for a in &arms {
            for l in &legs {
                let d: i32 = (0..3).map(|k| (a[k] - l[k]).abs()).sum();
                assert!(d > 1, "arm cube {a:?} touches leg cube {l:?}");
            }
        }
        let stance = legs.iter().map(|c| c[0].abs()).max().unwrap();
        let shoulders = arms.iter().map(|c| c[0].abs()).max().unwrap();
        assert!(stance < shoulders, "stance {stance} should be narrower than shoulders {shoulders}");
    }

    /// User feedback: overall narrower and taller, and not slender (limbs are thick blocks, not lattices).
    #[test]
    fn proportions_are_taller_than_wide_and_not_slender() {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config/g/loadouts/full_auto.json");
        if !p.exists() {
            return;
        }
        let b = crate::load::load_build(p.to_str().unwrap()).unwrap();
        let (placed, occupied) = fold_layout(&b, &crate::chassis::Style::standard());
        let ext = |k: usize| occupied.iter().map(|c| c[k]).max().unwrap() - occupied.iter().map(|c| c[k]).min().unwrap() + 1;
        let (w, h) = (ext(0), ext(1));
        assert!(h * 10 >= w * 11, "height {h} should be taller than wide ({w})");
        // Not slender: legs are filled boxes, so each leg has well over its tile count in cubes.
        for (i, part) in b.parts.iter().enumerate() {
            if part.slot.is_leg() {
                assert!(placed[i].len() >= 20, "{:?} has only {} cubes", part.slot, placed[i].len());
            }
        }
    }

    #[test]
    fn print_layout_of_real_loadout() {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config/g/loadouts/full_auto.json");
        if !p.exists() {
            return;
        }
        let b = crate::load::load_build(p.to_str().unwrap()).unwrap();
        for part in &b.parts {
            let f = fold_frame(part);
            let (mut lo, mut hi) = ([i32::MAX; 3], [i32::MIN; 3]);
            for (_, c) in &f.cells {
                for k in 0..3 {
                    lo[k] = lo[k].min(c[k]);
                    hi[k] = hi[k].max(c[k]);
                }
            }
            println!("FRAME {:?}: extents x{} y{} z{}", part.slot, hi[0] - lo[0] + 1, hi[1] - lo[1] + 1, hi[2] - lo[2] + 1);
        }
        let (placed, _) = fold_layout(&b, &crate::chassis::Style::standard());
        for (i, v) in placed.iter().enumerate() {
            let (mut lo, mut hi) = ([i32::MAX; 3], [i32::MIN; 3]);
            for (_, c) in v {
                for k in 0..3 {
                    lo[k] = lo[k].min(c[k]);
                    hi[k] = hi[k].max(c[k]);
                }
            }
            println!("LAYOUT {:?}: {} cubes, x {}..{} y {}..{} z {}..{}", b.parts[i].slot, v.len(), lo[0], hi[0], lo[1], hi[1], lo[2], hi[2]);
        }
    }

    #[test]
    fn destroyed_cubes_disappear_from_the_mesh_and_expose_what_is_behind() {
        let b = parse_build(r#"{"components":{"1":{"slot_type":1,"valid_hexes":[{"q":0,"r":0},{"q":1,"r":0},{"q":2,"r":0}],"tiles":[]}}}"#).unwrap();
        let ch = Chassis::standard();
        let intact: usize = build_meshes(&b, &ch, MeshMode::Fold).iter().map(|m| m.verts.len()).sum();
        let spec = body_spec(&b, &ch);
        let first = spec.cubes[0].cell;
        let mut dead = std::collections::HashSet::new();
        dead.insert(first);
        let masked: usize = build_meshes_masked(&b, &ch, &dead).iter().map(|m| m.verts.len()).sum();
        assert_ne!(intact, masked, "removing a cube changes the mesh");
        let all: std::collections::HashSet<_> = spec.cubes.iter().map(|c| c.cell).collect();
        let none: usize = build_meshes_masked(&b, &ch, &all).iter().map(|m| m.verts.len()).sum();
        assert_eq!(none, 0, "a fully destroyed bot has no geometry left");
    }

    #[test]
    fn real_loadout_has_a_body_with_one_core_and_matching_cubes() {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config/g/loadouts/full_auto.json");
        if !p.exists() {
            return;
        }
        let b = crate::load::load_build(p.to_str().unwrap()).unwrap();
        let ch = Chassis::standard();
        let spec = body_spec(&b, &ch);
        assert_eq!(spec.cubes.len(), bot_mass(&b, &ch), "one sim cube per mesh cube");
        assert_eq!(spec.cubes.iter().filter(|c| c.core).count(), 1, "exactly one reactor core");
        assert!(spec.cubes.iter().any(|c| c.head), "the head has cockpit cubes");
        let mz = muzzles(&b, &ch);
        assert!(
            !mz.is_empty() && mz.iter().all(|m| m.mount.map(|(g, c)| spec.cubes.iter().any(|q| q.group == g && q.cell == c)).unwrap_or(false)),
            "every muzzle is tied to a real cube"
        );
        assert!(spec.cubes.iter().any(|c| c.group == pixbots_sim::GROUP_LEGS) && spec.cubes.iter().any(|c| c.group == pixbots_sim::GROUP_TORSO));
        assert!(spec.cubes.iter().all(|c| c.cell[1] >= 0), "cells are measured up from the lowest cube");
        let unique: std::collections::HashSet<_> = spec.cubes.iter().map(|c| (c.group, c.cell)).collect();
        assert_eq!(unique.len(), spec.cubes.len(), "no two cubes share a cell");
    }

    /// How many single cubes would topple this body, and the body with its hips cut through: every leg cube the torso stands on.
    pub(crate) fn spine(spec: &pixbots_sim::BodySpec) -> (usize, pixbots_sim::Body) {
        let kill = |body: &mut pixbots_sim::Body, i: usize| while body.damage(i, 1000.0).dealt > 0.0 {};
        let single = (0..spec.cubes.len())
            .filter(|i| !spec.cubes[*i].core)
            .filter(|i| {
                let mut body = pixbots_sim::Body::from_spec(spec);
                kill(&mut body, *i);
                body.is_toppled() && !body.is_dead()
            })
            .count();
        let torso: std::collections::HashSet<[i32; 3]> = spec.cubes.iter().filter(|c| c.group != pixbots_sim::GROUP_LEGS).map(|c| c.cell).collect();
        let beside =
            |c: &[i32; 3]| (0..6).any(|k| torso.contains(&[c[0] + [1, -1, 0, 0, 0, 0][k], c[1] + [0, 0, 1, -1, 0, 0][k], c[2] + [0, 0, 0, 0, 1, -1][k]]));
        let mut body = pixbots_sim::Body::from_spec(spec);
        for (i, c) in spec.cubes.iter().enumerate() {
            if c.group == pixbots_sim::GROUP_LEGS && beside(&c.cell) {
                kill(&mut body, i);
            }
        }
        (single, body)
    }

    #[test]
    fn stock_builds_can_be_toppled_by_cutting_the_spine() {
        let ch = Chassis::standard();
        let mut report = Vec::new();
        for name in ["assassin", "gunner", "pyro", "ranger", "warden"] {
            let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../config/enemies/{name}.json"));
            let Ok(b) = crate::load::load_build(p.to_str().unwrap()) else { continue };
            let spec = body_spec(&b, &ch);
            let (cuts, body) = spine(&spec);
            assert_eq!(cuts, 0, "{name}: no single cube's loss topples it (the owner, 2026-12-29)");
            assert!(body.is_toppled() && !body.is_dead(), "{name}: with the hips cut through it falls, and lives");
            let armed = muzzles(&b, &ch).iter().any(|m| m.mount.is_some_and(|(g, cell)| body.is_attached(g, cell)));
            assert!(armed, "{name} still has a working gun after being toppled");
            report.push(name);
        }
        println!("SPINE {}", report.join(" | "));
    }

    #[test]
    fn hex_spacing_is_two_metres_flat_to_flat() {
        let (x0, _) = hex_to_plane(HexCoord::new(0, 0));
        let (x1, _) = hex_to_plane(HexCoord::new(1, 0));
        assert!((x1 - x0 - 2.0).abs() < 1e-5);
    }

    #[test]
    fn a_lost_cube_takes_its_plates_with_it_and_burns_its_neighbours() {
        let b = tiny();
        let mut ch = Chassis::standard();
        ch.style.kits = crate::kit::KitSet::all("aegis");
        let whole = build_meshes(&b, &ch, MeshMode::Fold);
        let ymin = fold_layout(&b, &ch.style).1.iter().map(|c| c[1]).min().unwrap();
        let ti = b.parts.iter().position(|p| p.slot == BodySlot::Torso).unwrap();
        let top = fold_layout(&b, &ch.style).0[ti].iter().map(|(_, c)| *c).max_by_key(|c| c[1]).unwrap();
        let hurt = build_meshes_masked(&b, &ch, &[[top[0], top[1] - ymin, top[2]]].into_iter().collect());
        let at = [top[0] as f32 * HEX_FLAT, (top[1] - ymin) as f32 * HEX_FLAT + HEX_FLAT * 0.5, top[2] as f32 * HEX_FLAT];
        // triangles whose middle is inside the lost cube's plate, above its middle
        let over = |ms: &[PartMesh]| {
            ms.iter()
                .filter(|m| m.slot == BodySlot::Torso)
                .flat_map(|m| m.verts.chunks_exact(3))
                .filter(|t| {
                    let c = mul(add(add(t[0].pos, t[1].pos), t[2].pos), 1.0 / 3.0);
                    (c[0] - at[0]).abs() < 0.9 && (c[2] - at[2]).abs() < 0.9 && c[1] > at[1] + 0.5
                })
                .count()
        };
        assert!(over(&whole) > 0 && over(&hurt) == 0, "{} then {}", over(&whole), over(&hurt));
        // and nothing is drawn for a bot whose every cube is gone
        let all: std::collections::HashSet<[i32; 3]> = fold_layout(&b, &ch.style).1.iter().map(|c| [c[0], c[1] - ymin, c[2]]).collect();
        assert!(build_meshes_masked(&b, &ch, &all).iter().all(|m| m.verts.is_empty()));
    }

    #[test]
    fn body_kits_hide_tile_markers_and_weapon_muzzles() {
        let b = tiny();
        let ch = Chassis::standard();
        let bare = build_meshes(&b, &ch, MeshMode::Fold);
        let mut ch_kit = Chassis::standard();
        ch_kit.style.kits = crate::kit::KitSet::all("aegis");
        let kitted = build_meshes(&b, &ch_kit, MeshMode::Fold);
        // Bare torso includes module_details + muzzle boxes on top of the cubes; kitted torso skips them before kit geometry.
        let bare_torso = bare.iter().find(|p| p.slot == BodySlot::Torso).unwrap();
        let kitted_torso = kitted.iter().find(|p| p.slot == BodySlot::Torso).unwrap();
        assert!(!kitted_torso.verts.is_empty() && !bare_torso.verts.is_empty());
        // Check that no kitted torso vertex has the Weapon Mount's barrel-end colour (an unset mount's dull red).
        let has_muzzle_colour =
            |verts: &[Vertex]| verts.iter().any(|v| (v.color[0] - 0.75).abs() < 0.01 && (v.color[1] - 0.16).abs() < 0.01 && (v.color[2] - 0.12).abs() < 0.01);
        assert!(has_muzzle_colour(&bare_torso.verts), "bare bot draws weapon muzzle");
        assert!(!has_muzzle_colour(&kitted_torso.verts), "body kit hides weapon muzzle");
    }
}

#[cfg(test)]
mod hip_tests {
    use super::*;

    /// How many leg cubes still hang on the reactor with `gone` shot away.
    fn legs_left(spec: &pixbots_sim::BodySpec, gone: Option<Cell>) -> usize {
        let all: std::collections::HashMap<Cell, u8> = spec.cubes.iter().filter(|c| Some(c.cell) != gone).map(|c| (c.cell, c.group)).collect();
        let root = spec.cubes.iter().find(|c| c.core).unwrap().cell;
        let (mut seen, mut stack) = (HashSet::from([root]), vec![root]);
        while let Some(c) = stack.pop() {
            for (k, d) in [(0, 1), (0, -1), (1, 1), (1, -1), (2, 1), (2, -1)] {
                let mut n = c;
                n[k] += d;
                if all.contains_key(&n) && seen.insert(n) {
                    stack.push(n);
                }
            }
        }
        seen.iter().filter(|c| all[*c] == pixbots_sim::GROUP_LEGS).count()
    }

    #[test]
    fn no_single_cube_holds_both_legs_on() {
        let starter = crate::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap();
        let mut bots = vec![("starter".to_string(), starter)];
        for maker in 0..8 {
            for rarity in 0..5 {
                let parts = crate::displacement::SLOTS.iter().filter_map(|s| crate::partgen::generate(*s, rarity, maker, 1)).collect();
                bots.push((format!("maker {maker} rarity {rarity}"), Build { name: "hips".into(), parts }));
            }
        }
        let mut weak = Vec::new();
        for (name, b) in &bots {
            let spec = body_spec(b, &Chassis::standard());
            let whole = legs_left(&spec, None);
            for c in spec.cubes.iter().filter(|c| !c.core) {
                let lost = whole - legs_left(&spec, Some(c.cell));
                if lost * 2 > whole {
                    weak.push(format!("{name}: {:?} drops {lost} of {whole}", c.cell));
                }
            }
        }
        assert!(weak.is_empty(), "{weak:#?}");
    }

    fn maker_bot(maker: usize, rarity: u8, right_leg: u8) -> Build {
        let of = |s: &BodySlot| if *s == BodySlot::RightLeg { right_leg } else { rarity };
        Build { name: "hips".into(), parts: crate::displacement::SLOTS.iter().filter_map(|s| crate::partgen::generate(*s, of(s), maker, 1)).collect() }
    }

    #[test]
    fn a_waist_of_torso_cubes_stands_on_a_bridge_both_legs_share_and_rarer_parts_are_thicker() {
        for maker in 0..8 {
            let mut bridge = Vec::new();
            for rarity in 0..5 {
                let b = maker_bot(maker, rarity, rarity);
                let (placed, _) = fold_layout(&b, &Style::standard());
                let cells = |slot: BodySlot| &placed[b.parts.iter().position(|p| p.slot == slot).unwrap()];
                let torso: HashSet<Cell> = cells(BodySlot::Torso).iter().map(|(_, c)| *c).collect();
                let halves = [BodySlot::LeftLeg, BodySlot::RightLeg]
                    .map(|s| cells(s).iter().filter(|(h, _)| *h == HIP || *h == HIP_PLATE).map(|(_, c)| *c).collect::<Vec<Cell>>());
                assert!(halves.iter().all(|h| h.len() >= 5), "maker {maker} rarity {rarity}: a half of the bridge in each leg");
                let joint = halves.iter().flatten().filter(|c| torso.contains(&[c[0], c[1] + 1, c[2]])).count();
                assert!(joint >= 5, "maker {maker} rarity {rarity}: the waist meets the bridge on {joint} cubes");
                bridge.push(halves.iter().map(|h| h.len()).sum::<usize>());
                let plate: Vec<Cell> = cells(BodySlot::Torso).iter().filter(|(h, _)| *h == WAIST_PLATE).map(|(_, c)| *c).collect();
                let on = [plate.iter().any(|c| c[2] <= -2), plate.iter().any(|c| c[2] >= 2), plate.iter().any(|c| c[0].abs() >= 3)];
                assert_eq!(on, [rarity >= 2, rarity >= 3, rarity >= 4], "maker {maker} rarity {rarity}: plate in front, behind, at the sides");
            }
            assert!(bridge[2] > bridge[0] && bridge[3] > bridge[2], "maker {maker}: {bridge:?}");
        }
    }

    #[test]
    fn a_weapon_on_the_pack_goes_when_its_cube_is_shot_off() {
        let ch = Chassis { style: Style { kits: crate::kit::KitSet::parse("prime"), ..Style::standard() }, ..Chassis::standard() };
        let mut b = maker_bot(5, 2, 2);
        let i = b.parts.iter().position(|p| p.slot == BodySlot::Backpack).unwrap();
        // a generated pack has its plumbing only: mount something on a free hex
        let pack = &mut b.parts[i];
        let hex = *pack.hexes.iter().find(|h| pack.tiles.iter().all(|t| t.coord != **h)).unwrap();
        pack.tiles.push(Tile { coord: hex, ..pack.tiles[0].clone() });
        let k = pack.tiles.len() - 1;
        let mut drawn = |tile: &str, shot: bool| {
            b.parts[i].tiles[k].tile_type = tile.into();
            let (placed, occupied) = fold_layout(&b, &ch.style);
            let low = occupied.iter().map(|c| c[1]).min().unwrap();
            let cell = placed[i].iter().find(|(h, _)| *h == hex).unwrap().1;
            let dead = HashSet::from_iter(shot.then_some([cell[0], cell[1] - low, cell[2]]));
            build_meshes_masked(&b, &ch, &dead).iter().find(|m| m.slot == BodySlot::Backpack).unwrap().verts.len()
        };
        assert!(drawn("Lance Mount", false) > drawn("Amplifier", false), "it carries a lance and shows it");
        assert_eq!(drawn("Lance Mount", true), drawn("Amplifier", true), "the mount is gone, and the lance with it");
    }

    #[test]
    fn a_short_leg_stands_on_blanks_that_are_only_drawn() {
        let mut seen = 0;
        for maker in 0..8 {
            let b = maker_bot(maker, 0, 4);
            let ch = Chassis::standard();
            let (placed, occupied) = fold_layout(&b, &ch.style);
            let sole = |s: BodySlot| {
                let i = b.parts.iter().position(|p| p.slot == s).unwrap();
                placed[i].iter().map(|(_, c)| c[1]).min().unwrap()
            };
            assert_eq!(sole(BodySlot::LeftLeg), sole(BodySlot::RightLeg), "maker {maker}: both legs reach the ground");
            let blanks: Vec<Cell> = placed.iter().flatten().filter(|(h, _)| *h == BLANK).map(|(_, c)| *c).collect();
            seen += blanks.len();
            let spec = body_spec(&b, &ch);
            assert_eq!(spec.cubes.len() + blanks.len(), occupied.len(), "no hit box");
            assert_eq!(bot_mass(&b, &ch), spec.cubes.len(), "no weight");
        }
        assert!(seen > 0, "some maker's Mythic leg is longer than its Common one");
    }
}
