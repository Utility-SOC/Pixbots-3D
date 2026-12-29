//! One shaped shell over a broad, ragged stretch of bare cubes: the pack on a bot's back, mostly (the owner, 2026-12-28: neither a wall of little
//! blocks nor a bunch of loose pieces). It has one clean outline, the same left and right, however ragged the hex layout under it is, and rises from
//! that to a dome, stepped plates or a keel, as its maker builds. Drawing only.

use pixbots_dmath::Det as _;

use crate::kit::{glow, Rb};
use crate::mesh::{Vertex, HEX_FLAT};

type V3 = [f32; 3];

/// How far the outline stands outside the cubes (cubes).
const MARGIN: f32 = 0.2;
/// The outline's corners are rounded over this much (grown and aircraft shells only; cubes).
const SOFT: f32 = 1.2;
/// Steps of the drawing grid to a cube.
const FINE: i32 = 3;

/// A shell's outline: eight straight sides round its columns, the same left and right however ragged the pack is (cubes).
#[derive(Clone, Copy)]
struct Outline {
    middle: f32,
    /// Half its width, its lowest and highest edge, and where the lower and upper corners are cut: |x| - y <= low, |x| + y <= high.
    half: f32,
    y: [f32; 2],
    low: f32,
    high: f32,
}

impl Outline {
    fn round(columns: &[[i32; 2]]) -> Outline {
        let of = |f: &dyn Fn(f32, f32) -> f32| columns.iter().map(|c| f(c[0] as f32, c[1] as f32)).fold(f32::MIN, f32::max);
        let (right, left) = (of(&|x, _| x), -of(&|x, _| -x));
        // on a body's own middle line when it is near it
        let middle = if (left + right).abs() <= 1.0 { 0.0 } else { (left + right) * 0.5 };
        let edge = 0.5 + MARGIN;
        Outline {
            middle,
            half: of(&|x, _| (x - middle).abs()) + edge,
            y: [-of(&|_, y| -y) - edge, of(&|_, y| y) + edge],
            low: of(&|x, y| (x - middle).abs() - y) + 1.0 + MARGIN,
            high: of(&|x, y| (x - middle).abs() + y) + 1.0 + MARGIN,
        }
    }

    /// How far inside its sides a point is.
    fn sides(&self, x: f32, y: f32) -> [f32; 6] {
        let (a, cut) = (x - self.middle, std::f32::consts::FRAC_1_SQRT_2);
        [self.half - a, self.half + a, y - self.y[0], self.y[1] - y, (self.low - a.abs() + y) * cut, (self.high - a.abs() - y) * cut]
    }

    /// How far inside the outline a point is; `soft` rounds the corners.
    fn inside(&self, x: f32, y: f32, soft: f32) -> f32 {
        let d = self.sides(x, y);
        let near = d.iter().copied().fold(f32::MAX, f32::min);
        if soft <= 0.0 || near >= soft {
            return near;
        }
        soft - d.iter().map(|d| (soft - d).max(0.0).powi(2)).sum::<f32>().sqrt()
    }

    /// Its eight corners, in order.
    fn corners(&self) -> [[f32; 2]; 8] {
        let (h, [y0, y1]) = (self.half, self.y);
        let (bx, by) = ((self.low + y0).clamp(0.0, h), (h - self.low).max(y0));
        let (tx, ty) = ((self.high - y1).clamp(0.0, h), (self.high - h).min(y1));
        // (a narrow middle: both cuts meet on the side)
        let (by, ty) = if by > ty { ((by + ty) * 0.5, (by + ty) * 0.5) } else { (by, ty) };
        [[bx, y0], [h, by], [h, ty], [tx, y1], [-tx, y1], [-h, ty], [-h, by], [-bx, y0]].map(|p| [p[0] + self.middle, p[1]])
    }

    fn area(&self) -> f32 {
        let p = self.corners();
        (0..8).map(|k| p[k][0] * p[(k + 1) % 8][1] - p[(k + 1) % 8][0] * p[k][1]).sum::<f32>() * 0.5
    }
}

/// Whether these columns fill enough of an outline to wear one shell. A thin, sprawling part would be drawn far bigger than it is.
pub fn fits(columns: &[[i32; 2]]) -> bool {
    Outline::round(columns).area() <= columns.len() as f32 * 2.6
}

/// How far a grown or curved shell stands out over its rim, in cubes. `e`: how far inside the outline; `x`, `y`: where, `x` from its middle.
fn height(kit: &str, e: f32, x: f32, y: f32) -> f32 {
    let dome = |wide: f32| {
        let t = 1.0 - (e.max(0.0) / wide).min(1.0);
        (1.0 - t * t).max(0.0).sqrt()
    };
    match kit {
        "heartwood" => 0.4 * dome(1.2) + 0.12 * (e.clamp(0.0, 4.0)) + 0.3 * bark(x, y) * e.clamp(0.0, 1.0),
        "keeneye" => 0.45 * dome(1.4) + 0.08 * e.clamp(0.0, 4.0),
        _ => (e.max(0.0) * 0.7).min(0.5),
    }
}

/// One step of a straight-cut shell, from the rim inward: how much of the outline's width and height is left, how far its middle moves sideways
/// (share of the half width), how far it stands out (cubes), and the colour (trim, main, dark, a rim light, a lamp) of the band leading to it.
type Step = ([f32; 2], f32, f32, usize);

fn steps(kit: &str) -> &'static [Step] {
    match kit {
        // very flat: a cut edge, a broad slab, and one low plate on it
        "aegis" => &[([0.92, 0.92], 0.0, 0.3, 0), ([0.66, 0.66], 0.0, 0.3, 1), ([0.62, 0.62], 0.0, 0.45, 0), ([0.0, 0.0], 0.0, 0.45, 1)],
        // square sides and square steps
        "prime" => &[([1.0, 1.0], 0.0, 0.25, 0), ([0.8, 0.8], 0.0, 0.25, 0), ([0.8, 0.8], 0.0, 0.6, 2), ([0.0, 0.0], 0.0, 0.6, 0)],
        // a sharp keel from top to bottom
        "velocity" => &[([0.86, 0.9], 0.0, 0.15, 1), ([0.42, 0.8], 0.0, 0.55, 0), ([0.0, 0.62], 0.0, 1.1, 0)],
        // a stealth aircraft's facets round a ridge that stands off centre
        "shadow" => &[([0.95, 0.95], 0.0, 0.1, 3), ([0.55, 0.62], 0.1, 0.55, 2), ([0.52, 0.59], 0.1, 0.57, 3), ([0.0, 0.34], 0.2, 0.8, 2)],
        // dead flat panels with a lit joint
        "gridwork" => {
            &[([0.95, 0.95], 0.0, 0.25, 0), ([0.64, 0.64], 0.0, 0.25, 0), ([0.61, 0.61], 0.0, 0.25, 4), ([0.58, 0.58], 0.0, 0.4, 0), ([0.0, 0.0], 0.0, 0.4, 0)]
        }
        _ => &[([0.9, 0.9], 0.0, 0.3, 0), ([0.62, 0.62], 0.0, 0.3, 1), ([0.55, 0.55], 0.0, 0.5, 0), ([0.0, 0.0], 0.0, 0.5, 1)],
    }
}

/// How many dark cooling slots a maker cuts in the middle plate.
fn slots(kit: &str) -> i32 {
    match kit {
        "aegis" | "farsight" => 3,
        "keeneye" => 2,
        "prime" => 4,
        _ => 0,
    }
}

/// The bark's ridges, 0 in a groove to 1 on a ridge: they run up the trunk and wander a little.
fn bark(x: f32, y: f32) -> f32 {
    let wander = 0.2 * (y * 0.7).dsin();
    ((x + wander) * std::f32::consts::PI / 2.2).dcos().abs().sqrt()
}

/// The colour of a shell drawn on the grid.
fn colour(kit: &str, x: f32, y: f32, [trim, main, dark]: [V3; 3]) -> V3 {
    match kit {
        "heartwood" => {
            let t = ((bark(x, y) - 0.52) * 6.0).clamp(0.0, 1.0);
            [0, 1, 2].map(|k| dark[k] * 0.8 * (1.0 - t) + main[k] * t)
        }
        "farsight" => match crate::kit::marpat(1, ((x + 90.0) * FINE as f32) as usize, ((y + 90.0) * FINE as f32) as usize, 7)[0] {
            v if v > 0.5 => trim,
            v if v > 0.31 => main,
            _ => dark,
        },
        _ => trim,
    }
}

/// A point of the grid, with everything the triangles round it share.
#[derive(Clone, Copy)]
struct Node {
    x: f32,
    y: f32,
    /// How far inside the outline (below zero: outside).
    e: f32,
    /// How far the shell stands out here, and how it leans sideways and up.
    rise: f32,
    lean: [f32; 2],
    colour: V3,
}

/// The point between two where the outline runs. The shell meets its wall there, so it stands out by nothing.
fn between(a: Node, b: Node) -> Node {
    let t = a.e / (a.e - b.e);
    let mix = |p: f32, q: f32| p + (q - p) * t;
    let near = if t < 0.5 { a } else { b };
    Node { x: mix(a.x, b.x), y: mix(a.y, b.y), e: 0.0, rise: 0.0, lean: [mix(a.lean[0], b.lean[0]), mix(a.lean[1], b.lean[1])], colour: near.colour }
}

/// Draw the shell over `columns` (x, y of cubes), whose cubes lie between the planes `z` (front, back). `ymin` as in `kit_cover::centre`.
/// Whole for the whole part: what hung on a lost cube is cut away later.
pub fn shell(kit: &str, columns: &[[i32; 2]], z: [f32; 2], ymin: i32, col: [V3; 3], out: &mut Vec<Vertex>) {
    if columns.is_empty() {
        return;
    }
    let line = Outline::round(columns);
    let z = [z[0] - 0.15, z[1] + 0.15];
    if matches!(kit, "heartwood" | "keeneye" | "farsight") {
        curved(kit, columns, &line, z, ymin, col, out);
    } else {
        cut(kit, &line, z, ymin, col, out);
    }
    // cooling slots, one over the other on the middle plate
    let n = slots(kit);
    let top = if matches!(kit, "farsight" | "keeneye") { height(kit, line.half, 0.0, 0.0) } else { steps(kit).last().map_or(0.0, |s| s.2) };
    let tall = line.y[1] - line.y[0];
    for k in 0..n {
        let y = line.y[0] + tall * (0.5 + (k as f32 - (n - 1) as f32 * 0.5) * 0.085);
        let at = [line.middle * HEX_FLAT, (y - ymin as f32) * HEX_FLAT + HEX_FLAT * 0.5, z[1] + top * HEX_FLAT];
        Rb::new(at, [line.half * HEX_FLAT * 0.3, tall * HEX_FLAT * 0.02, 0.12]).r(0.05).n(1).col(out, mul(col[2], 0.45));
    }
}

/// A shell in flat planes: rings of its outline, each smaller and further out than the last.
fn cut(kit: &str, line: &Outline, [front, back]: [f32; 2], ymin: i32, col: [V3; 3], out: &mut Vec<Vertex>) {
    let corners = line.corners();
    let up = (line.y[0] + line.y[1]) * 0.5;
    let ring = |[w, h]: [f32; 2], aside: f32, z: f32| {
        corners.map(|c| {
            let x = line.middle + (c[0] - line.middle) * w + aside * line.half;
            [x * HEX_FLAT, (up + (c[1] - up) * h - ymin as f32) * HEX_FLAT + HEX_FLAT * 0.5, z]
        })
    };
    let paint = |k: usize| match k {
        0..=2 => col[k],
        3 => crate::kit::rim(col[2]),
        _ => glow([1.0, 0.62, 0.12]),
    };
    let heart = [line.middle * HEX_FLAT, (up - ymin as f32) * HEX_FLAT + HEX_FLAT * 0.5, (front + back) * 0.5];
    let mut band = |a: [V3; 8], b: [V3; 8], c: V3| {
        for k in 0..8 {
            let n = (k + 1) % 8;
            for t in [[a[k], a[n], b[n]], [a[k], b[n], b[k]]] {
                let e = |k: usize| [0, 1, 2].map(|i| t[k][i] - t[0][i]);
                if cross(e(1), e(2)).iter().map(|x| x * x).sum::<f32>() < 1e-8 {
                    continue;
                }
                let normal = facing(t, [0, 1, 2].map(|i| (t[0][i] + t[1][i] + t[2][i]) / 3.0 - heart[i]));
                lay(out, t.map(|pos| Vertex { pos, normal, color: c }), normal);
            }
        }
    };
    let rim = ring([1.0; 2], 0.0, back);
    let under = ring([1.0; 2], 0.0, front);
    band(under, rim, paint(steps(kit)[0].3));
    let mut last = rim;
    for (left, aside, high, c) in steps(kit) {
        let next = ring(*left, *aside, back + high * HEX_FLAT);
        band(last, next, paint(*c));
        last = next;
    }
    // the side against the body: a cut edge and a flat plate
    let plate = ring([0.88; 2], 0.0, front - 0.4);
    band(under, plate, paint(steps(kit)[0].3));
    band(plate, ring([0.0; 2], 0.0, front - 0.4), paint(1));
}

/// A shell drawn on a fine grid: bark, an aircraft's smooth skin, camouflage.
fn curved(kit: &str, columns: &[[i32; 2]], line: &Outline, [front, back]: [f32; 2], ymin: i32, col: [V3; 3], out: &mut Vec<Vertex>) {
    let smooth = kit != "farsight";
    let soft = if smooth { SOFT } else { 0.0 };
    // the rounded outline is let out until no cube's corner is left outside it
    let corner = |c: &[i32; 2]| [(-0.5, -0.5), (-0.5, 0.5), (0.5, -0.5), (0.5, 0.5)].map(|d| line.inside(c[0] as f32 + d.0, c[1] as f32 + d.1, soft));
    let least = columns.iter().flat_map(corner).fold(f32::MAX, f32::min);
    let inside = |x: f32, y: f32| line.inside(x, y, soft) + (MARGIN * 0.5 - least).max(0.0);
    let step = 1.0 / FINE as f32;
    let from = [(line.middle - line.half).floor() - 1.0, line.y[0].floor() - 1.0];
    let count = |wide: f32| ((wide + 4.0).ceil() as i32 * FINE + 1) as usize;
    let (wide, high) = (count(line.half * 2.0), count(line.y[1] - line.y[0]));
    let middle = line.middle;
    let rise = |x: f32, y: f32| height(kit, inside(x, y), x - middle, y);
    let nodes: Vec<Node> = (0..wide * high)
        .map(|n| {
            let (x, y) = (from[0] + (n % wide) as f32 * step, from[1] + (n / wide) as f32 * step);
            let e = inside(x, y);
            let mut node = Node { x, y, e, rise: 0.0, lean: [0.0; 2], colour: col[1] };
            // (a little past the outline too: the points on it are read between two of these)
            if e > -1.5 * step {
                let d = 0.5 * step;
                node.rise = height(kit, e, x - middle, y);
                if smooth {
                    node.lean = [(rise(x - d, y) - rise(x + d, y)) / step, (rise(x, y - d) - rise(x, y + d)) / step];
                    node.colour = colour(kit, x - middle, y, col);
                }
            }
            node
        })
        .collect();
    let place = |n: Node, z: f32| [n.x * HEX_FLAT, (n.y - ymin as f32) * HEX_FLAT + HEX_FLAT * 0.5, z];
    let mut face = |t: [Node; 3]| {
        let patch = colour_of_patch(kit, smooth, &t, col);
        // (the side against the body is lower)
        for (side, k) in [(1.0f32, 1.0f32), (-1.0, 0.35)] {
            let p = t.map(|n| place(n, if side > 0.0 { back } else { front } + side * k * n.rise * HEX_FLAT));
            let plane = facing(p, [0.0, 0.0, side]);
            let point = |i: usize| Vertex {
                pos: p[i],
                normal: if smooth { unit([t[i].lean[0] * k, t[i].lean[1] * k, side]) } else { plane },
                color: patch.unwrap_or(t[i].colour),
            };
            lay(out, [point(0), point(1), point(2)], plane);
        }
    };
    let mut rim: Vec<[Node; 2]> = Vec::new();
    for j in 0..high - 1 {
        for i in 0..wide - 1 {
            let q = [nodes[j * wide + i], nodes[j * wide + i + 1], nodes[(j + 1) * wide + i + 1], nodes[(j + 1) * wide + i]];
            if q.iter().all(|n| n.e <= 0.0) {
                continue;
            }
            // cut along the diagonal the surface bends least across, so a crease falls on an edge
            let bend = |a: usize, b: usize, c: usize, d: usize| (q[a].e + q[b].e - q[c].e - q[d].e).abs() + (q[a].e - q[b].e).abs();
            let cut = if bend(0, 2, 1, 3) <= bend(1, 3, 0, 2) { [[0, 1, 2], [0, 2, 3]] } else { [[0, 1, 3], [1, 2, 3]] };
            for t in cut.map(|t| t.map(|k| q[k])) {
                let mut kept: Vec<Node> = Vec::with_capacity(4);
                let mut edge: Vec<Node> = Vec::with_capacity(2);
                for k in 0..3 {
                    let (a, b) = (t[k], t[(k + 1) % 3]);
                    if a.e > 0.0 {
                        kept.push(a);
                    }
                    if (a.e > 0.0) != (b.e > 0.0) {
                        let m = between(a, b);
                        kept.push(m);
                        edge.push(m);
                    }
                }
                for k in 2..kept.len() {
                    face([kept[0], kept[k - 1], kept[k]]);
                }
                if let [a, b] = edge[..] {
                    rim.push([a, b]);
                }
            }
        }
    }
    // the wall round the outside
    for [a, b] in rim {
        let away = [a.x - middle, a.y - (line.y[0] + line.y[1]) * 0.5, 0.0];
        let q = [place(a, back), place(b, back), place(b, front), place(a, front)];
        let c = if smooth { a.colour } else { colour(kit, a.x, a.y, col) };
        for t in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
            let normal = facing(t, away);
            lay(out, t.map(|pos| Vertex { pos, normal, color: c }), normal);
        }
    }
}

/// Add a triangle, wound so that it is seen from the side it faces.
pub(crate) fn lay(out: &mut Vec<Vertex>, mut t: [Vertex; 3], faces: V3) {
    let e = |k: usize| [0, 1, 2].map(|i| t[k].pos[i] - t[0].pos[i]);
    let g = cross(e(1), e(2));
    if g[0] * faces[0] + g[1] * faces[1] + g[2] * faces[2] < 0.0 {
        t.swap(1, 2);
    }
    out.extend(t);
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn mul(a: V3, k: f32) -> V3 {
    a.map(|x| x * k)
}

/// Camouflage colours a triangle as one patch; anything smooth goes by its corners.
fn colour_of_patch(kit: &str, smooth: bool, t: &[Node; 3], col: [V3; 3]) -> Option<V3> {
    (!smooth).then(|| colour(kit, (t[0].x + t[1].x + t[2].x) / 3.0, (t[0].y + t[1].y + t[2].y) / 3.0, col))
}

/// The plane through three points, turned to look along `to`.
pub(crate) fn facing(p: [V3; 3], to: V3) -> V3 {
    let e = |k: usize| [0, 1, 2].map(|i| p[k][i] - p[0][i]);
    let (a, b) = (e(1), e(2));
    let g = unit(cross(a, b));
    if g[0] * to[0] + g[1] * to[1] + g[2] * to[2] < 0.0 {
        g.map(|x| -x)
    } else {
        g
    }
}

fn unit(v: V3) -> V3 {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if l < 1e-9 {
        [0.0, 0.0, 1.0]
    } else {
        v.map(|x| x / l)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ragged, lopsided pack.
    fn ragged() -> Vec<[i32; 2]> {
        let rows = [".....#.#.", ".....###.", "...#....#", "##.#.####", "..#####..", ".#######.", "..####.#.", ".....#...", "......#.."];
        let mut c: Vec<[i32; 2]> = rows
            .iter()
            .enumerate()
            .flat_map(|(y, r)| r.chars().enumerate().filter(|(_, c)| *c == '#').map(move |(x, _)| [x as i32 - 4, 8 - y as i32]))
            .collect();
        c.sort_unstable();
        c
    }

    fn drawn(kit: &str) -> Vec<Vertex> {
        let mut out = Vec::new();
        shell(kit, &ragged(), [-1.0, 1.0], 0, [[0.5; 3], [0.4; 3], [0.1; 3]], &mut out);
        out
    }

    #[test]
    fn every_makers_shell_covers_every_cube_and_faces_outward() {
        assert!(fits(&ragged()));
        for k in crate::kit::kits() {
            let v = drawn(k.id);
            let tris = v.as_chunks::<3>().0;
            assert!(!tris.is_empty() && tris.len() < 6000, "{}: {} triangles", k.id, tris.len());
            for t in tris {
                let e = |k: usize| [0, 1, 2].map(|i| t[k].pos[i] - t[0].pos[i]);
                let g = cross(e(1), e(2));
                assert!(g.iter().zip(t[0].normal).map(|(a, b)| a * b).sum::<f32>() >= -1e-4, "{}: a triangle seen from the wrong side", k.id);
            }
            // looking straight at the back, something of the shell stands behind each corner of each cube
            for c in ragged() {
                for (dx, dy) in [(-0.45, -0.45), (0.45, -0.45), (-0.45, 0.45), (0.45, 0.45)] {
                    let p = [(c[0] as f32 + dx) * HEX_FLAT, (c[1] as f32 + dy) * HEX_FLAT + HEX_FLAT * 0.5];
                    let over = |t: &[Vertex; 3]| {
                        let s = [0, 1, 2].map(|k| {
                            let (a, b) = (t[k].pos, t[(k + 1) % 3].pos);
                            (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
                        });
                        t[0].pos[2] > 1.0 && (s.iter().all(|x| *x >= -1e-4) || s.iter().all(|x| *x <= 1e-4))
                    };
                    assert!(tris.iter().any(over), "{}: {c:?} is bare", k.id);
                }
            }
        }
    }

    #[test]
    fn a_ragged_pack_gets_the_same_outline_left_and_right() {
        let c = Outline::round(&ragged()).corners();
        for k in 0..4 {
            assert!((c[k][0] + c[7 - k][0]).abs() < 1e-5 && (c[k][1] - c[7 - k][1]).abs() < 1e-5, "{c:?}");
        }
    }

    #[test]
    fn a_thin_sprawling_part_wears_no_shell() {
        let cross: Vec<[i32; 2]> = (-6..=6).flat_map(|k| [[k, 0], [0, k]]).collect();
        assert!(!fits(&cross));
    }
}
