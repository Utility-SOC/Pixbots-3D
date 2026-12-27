//! Body kits: decorative smooth shells that dress a voxel bot. A kit is not part of the hex build and changes nothing about hit boxes, mass or energy;
//! it is how a player gives a bot a look. Where the voxel body is made of cubes, a kit is made of rounded boxes, cylinders and domes, so a kitted bot
//! reads as a styled machine rather than a block model. Every maker has one kit (see `docs/CORPS.md` for the looks); the first set is here.
//!
//! Pieces are generated from the bot's own measured parts (`KitCtx`: the bounds of the torso, head, arms and legs in bot-local metres, and the leg
//! joint heights) and appended to each slot's mesh, so they ride the torso, swing with an arm in a crawl and hinge with the leg segments. A leg piece
//! must therefore sit wholly inside one segment (thigh, shin or foot): a piece straddling a joint would tear when the knee bends.
//!
//! Coordinates: bot-local metres, +Y up, the bot's front is -Z (its back, where the tile grid shows, is +Z), left is -X. Kits keep clear of the back
//! plane's middle so the module grid stays readable from the chase camera.

use crate::mesh::{PartMesh, Vertex, HEX_FLAT};
use crate::model::BodySlot;
use pixbots_dmath::Det as _;

pub type V3 = [f32; 3];

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn mul(a: V3, k: f32) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn len(a: V3) -> f32 {
    dot(a, a).sqrt()
}
fn norm(a: V3) -> V3 {
    let l = len(a).max(1e-9);
    mul(a, 1.0 / l)
}

/// An emissive colour (drawn unlit): the brightest channel is lifted above 1.0, which is how the static shader marks glow.
pub fn glow(c: V3) -> V3 {
    mul(c, 1.5 / c[0].max(c[1]).max(c[2]).max(0.01))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub lo: V3,
    pub hi: V3,
}

impl Bounds {
    pub fn c(&self) -> V3 {
        mul(add(self.lo, self.hi), 0.5)
    }
    pub fn h(&self) -> V3 {
        mul(sub(self.hi, self.lo), 0.5)
    }
}

/// What a kit is fitted to: the bounds of each part of the bot (None where the build has no such part) and the leg joint heights.
#[derive(Clone, Debug, PartialEq)]
pub struct KitCtx {
    pub torso: Bounds,
    pub head: Option<Bounds>,
    pub larm: Option<Bounds>,
    pub rarm: Option<Bounds>,
    pub lleg: Option<Bounds>,
    pub rleg: Option<Bounds>,
    pub pack: Option<Bounds>,
    /// Leg joint heights (bot-local metres): ankle < knee < hip. Defaults sit at thirds of the leg when the legs are not articulated.
    pub ankle: f32,
    pub knee: f32,
    pub hip: f32,
}

impl KitCtx {
    pub fn arm(&self, side: f32) -> Option<Bounds> {
        if side < 0.0 {
            self.larm
        } else {
            self.rarm
        }
    }
    pub fn leg(&self, side: f32) -> Option<Bounds> {
        if side < 0.0 {
            self.lleg
        } else {
            self.rleg
        }
    }
}

/// The vertices of a kit, by body slot.
#[derive(Default)]
pub struct Pieces {
    v: [Vec<Vertex>; 8],
    /// Geometry that is allowed to stand clear of the part's cubes (branches, antennas): kept apart while a kit is made, then put on the end of its slot's
    /// vertices, and left out of the shrink-wrap (`conform_to_cells`) so a branch is not pulled back into the trunk.
    loose: [Vec<Vertex>; 8],
    loose_len: [usize; 8],
}

impl Pieces {
    pub fn slot(&mut self, s: BodySlot) -> &mut Vec<Vertex> {
        &mut self.v[s as usize - 1]
    }
    /// The slot's loose vertices (see `Pieces::loose`).
    pub fn loose(&mut self, s: BodySlot) -> &mut Vec<Vertex> {
        &mut self.loose[s as usize - 1]
    }
    /// How many vertices at the end of `of(s)` are loose.
    pub fn loose_len(&self, s: BodySlot) -> usize {
        self.loose_len[s as usize - 1]
    }
    pub fn of(&self, s: BodySlot) -> &[Vertex] {
        &self.v[s as usize - 1]
    }
    fn finish(&mut self) {
        for i in 0..8 {
            self.loose_len[i] = self.loose[i].len();
            let l = std::mem::take(&mut self.loose[i]);
            self.v[i].extend(l);
        }
    }
    pub fn total(&self) -> usize {
        self.v.iter().map(|v| v.len()).sum()
    }
}

// ------------------------------------------------------------------------------------------------------------------------------------------
// Smooth primitives. Every one emits plain triangles with smooth normals and a colour per vertex; the winding is made outward by checking the
// geometric normal against the shading normal, so no primitive has to get the order right by hand.

fn rot_matrix(rot: [f32; 3]) -> [[f32; 3]; 3] {
    let (sy, cy) = rot[0].dsin_cos();
    let (sp, cp) = rot[1].dsin_cos();
    let (sr, cr) = rot[2].dsin_cos();
    let ry = [[cy, 0.0, sy], [0.0, 1.0, 0.0], [-sy, 0.0, cy]];
    let rx = [[1.0, 0.0, 0.0], [0.0, cp, -sp], [0.0, sp, cp]];
    let rz = [[cr, -sr, 0.0], [sr, cr, 0.0], [0.0, 0.0, 1.0]];
    let mm = |a: [[f32; 3]; 3], b: [[f32; 3]; 3]| {
        let mut o = [[0.0; 3]; 3];
        for i in 0..3 {
            for j in 0..3 {
                o[i][j] = (0..3).map(|k| a[i][k] * b[k][j]).sum();
            }
        }
        o
    };
    mm(ry, mm(rx, rz))
}

fn rotv(m: &[[f32; 3]; 3], v: V3) -> V3 {
    [dot(m[0], v), dot(m[1], v), dot(m[2], v)]
}

fn tri(o: &mut Vec<Vertex>, p: [V3; 3], n: [V3; 3], col: V3) {
    let g = cross(sub(p[1], p[0]), sub(p[2], p[0]));
    let order: [usize; 3] = if dot(g, add(add(n[0], n[1]), n[2])) >= 0.0 { [0, 1, 2] } else { [0, 2, 1] };
    for k in order {
        o.push(Vertex { pos: p[k], normal: n[k], color: col });
    }
}

/// How a maker cuts its armour (the owner, 2026-12-24: "less blobby and more flat planes, angled flat planes, with some curves", some makers curvier
/// than others, and "different manufacturers should prefer different angles").
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edges {
    /// Flat planes at the maker's own two angles, in degrees from a plate's face: `fold`, how steeply the face slopes up from its border, and `bevel`,
    /// how its edges are cut (90 is a square corner). `face` is what the slopes make; `domes` says whether its domes stay round.
    Cut { fold: f32, bevel: f32, face: Face, domes: bool },
    /// Round, but tight at the corners (an aircraft's skin).
    Tight,
    /// Grown, not machined: as round as it was drawn.
    Round,
}

/// What a maker makes of a plate's face.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    /// Dead flat.
    Slab,
    /// A border sloping up to a smaller flat panel.
    Panel,
    /// Two slopes meeting in a sharp ridge down the middle.
    Ridge,
    /// A stealth aircraft's facets: the ridge stands off centre, one slope at `fold` and the other at `bevel`.
    Facet,
}

/// What a bot with no kit is cut to.
pub const HOUSE_EDGES: Edges = Edges::Cut { fold: 15.0, bevel: 45.0, face: Face::Panel, domes: true };

/// Each maker's angles.
pub fn edges_of(kit: &str) -> Edges {
    match kit {
        // plant machinery: slabs and square corners
        "prime" => Edges::Cut { fold: 0.0, bevel: 90.0, face: Face::Slab, domes: false },
        // the owner: "an F-117 vibe"
        "shadow" => Edges::Cut { fold: 12.0, bevel: 24.0, face: Face::Facet, domes: false },
        // the owner: "SHARP and narrow"
        "velocity" => Edges::Cut { fold: 30.0, bevel: 60.0, face: Face::Ridge, domes: true },
        // the owner: "very flat"
        "aegis" => Edges::Cut { fold: 0.0, bevel: 45.0, face: Face::Slab, domes: false },
        // optics housings: fifths of a right angle
        "farsight" => Edges::Cut { fold: 18.0, bevel: 36.0, face: Face::Panel, domes: true },
        // the holodeck wall: dead flat panels with a mitred edge
        "gridwork" => Edges::Cut { fold: 0.0, bevel: 45.0, face: Face::Slab, domes: true },
        "keeneye" => Edges::Tight,
        "heartwood" => Edges::Round,
        _ => HOUSE_EDGES,
    }
}

/// A maker's edges on one part. Velocity and Shadow keep their rounded helmets (the owner: "their old heads were better but the limbs are great").
pub fn edges_on(kit: &str, slot: BodySlot) -> Edges {
    match (kit, slot) {
        ("velocity" | "shadow", BodySlot::Head) => Edges::Round,
        _ => edges_of(kit),
    }
}

/// The cut edges of a stealth maker's plates catch a little violet light: without it a dark body is one dark mass (the owner, 2026-12-27).
pub fn rim(c: V3) -> V3 {
    add(mul(c, 0.7), [0.16, 0.13, 0.20])
}

/// The highest a panel may stand over its border (m).
const FOLD_MOST: f32 = 0.6;

thread_local! {
    static EDGES: std::cell::Cell<Edges> = const { std::cell::Cell::new(Edges::Round) };
}

/// Build shapes with these edges: every `Rb` and `ell` made inside `f` is cut that way.
pub fn with_edges<T>(e: Edges, f: impl FnOnce() -> T) -> T {
    let was = EDGES.with(|c| c.replace(e));
    let out = f();
    EDGES.with(|c| c.set(was));
    out
}

/// A triangle lit as one flat plane, facing away from `from`.
fn flat(o: &mut Vec<Vertex>, p: [V3; 3], from: V3, col: V3) {
    let g = cross(sub(p[1], p[0]), sub(p[2], p[0]));
    if len(g) < 1e-6 {
        return;
    }
    let mid = mul(add(add(p[0], p[1]), p[2]), 1.0 / 3.0);
    let n = if dot(g, sub(mid, from)) >= 0.0 { norm(g) } else { mul(norm(g), -1.0) };
    tri(o, p, [n; 3], col);
}

/// A rounded, optionally tapered and turned box. `half` is the half-size along x, y, z; `r` the corner radius; `rot` is (yaw, pitch, roll) in radians;
/// `top` scales the x and z size at the top relative to the bottom (1, 1 is a plain box). The surface is a grid of `n` x `n` quads per face, and the
/// colour callback gets (face, i, j) for each quad so a pattern (camouflage, grid lines, stripes) can be painted in flat cells.
pub struct Rb {
    pub c: V3,
    pub half: V3,
    pub r: f32,
    pub rot: [f32; 3],
    pub top: [f32; 2],
    pub n: usize,
}

impl Rb {
    pub fn new(c: V3, half: V3) -> Rb {
        Rb { c, half, r: 0.5, rot: [0.0; 3], top: [1.0, 1.0], n: 3 }
    }
    pub fn r(mut self, r: f32) -> Rb {
        self.r = r;
        self
    }
    pub fn rot(mut self, yaw: f32, pitch: f32, roll: f32) -> Rb {
        self.rot = [yaw, pitch, roll];
        self
    }
    pub fn taper(mut self, x: f32, z: f32) -> Rb {
        self.top = [x, z];
        self
    }
    pub fn n(mut self, n: usize) -> Rb {
        self.n = n.max(1);
        self
    }
    pub fn col(self, o: &mut Vec<Vertex>, colour: V3) {
        match EDGES.with(|c| c.get()) {
            Edges::Cut { fold, bevel, face, .. } => self.cut(o, colour, fold, bevel, face),
            _ => self.paint(o, &|_, _, _| colour),
        }
    }

    /// The box as flat planes: every edge cut at `bevel` degrees from the broader face beside it, and a plate (thin one way, broad the others) with its
    /// face raised from the border at `fold` degrees, to a ridge or a smaller flat panel.
    fn cut(self, o: &mut Vec<Vertex>, colour: V3, fold: f32, bevel: f32, shape: Face) {
        let h = self.half.map(|x| x.max(0.05));
        let most = (self.r * 0.75).min(h[0].min(h[1]).min(h[2]) * 0.6);
        // how far the face across axis `a` stops short of its edge along axis `k`
        let slope = bevel.to_radians().dtan();
        let short = |a: usize, k: usize| -> f32 {
            if bevel >= 89.0 {
                return 0.0;
            }
            // the broad face of the two is the one across the thinner axis; its setback and the other's are the two legs of the cut
            let (along, down) = if slope <= 1.0 { (most, most * slope) } else { (most / slope, most) };
            if h[a] < h[k] || (h[a] == h[k] && a < k) {
                along
            } else {
                down
            }
        };
        let m = rot_matrix(self.rot);
        let place = |p: V3| {
            let t = ((p[1] / h[1] + 1.0) * 0.5).clamp(0.0, 1.0);
            add(self.c, rotv(&m, [p[0] * (1.0 + (self.top[0] - 1.0) * t), p[1], p[2] * (1.0 + (self.top[1] - 1.0) * t)]))
        };
        let face = |o: &mut Vec<Vertex>, p: [V3; 3]| flat(o, p.map(place), self.c, colour);
        // (a small inlay or a light keeps one colour)
        let edge = if shape == Face::Facet && most > 0.2 { rim(colour) } else { colour };
        // the corner of side `s` as it lies on the face across axis `a`
        let at = |s: V3, a: usize| -> V3 {
            let mut p = [0.0; 3];
            for k in 0..3 {
                p[k] = s[k] * if k == a { h[k] } else { h[k] - short(a, k) };
            }
            p
        };
        let thin = (0..3).min_by(|&a, &b| h[a].total_cmp(&h[b])).unwrap_or(0);
        for a in 0..3usize {
            let (mut d, mut b) = ((a + 1) % 3, (a + 2) % 3);
            if h[d] > h[b] {
                std::mem::swap(&mut d, &mut b); // `b` the long way, `d` the short
            }
            let side = |sa: f32, sb: f32, sd: f32| {
                let mut s = [0.0; 3];
                (s[a], s[b], s[d]) = (sa, sb, sd);
                s
            };
            for sa in [-1.0f32, 1.0] {
                let ring = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(sb, sd)| at(side(sa, sb, sd), a));
                // a broad plate's two faces, and the front and back of anything a sharp-edged maker builds
                let keen = matches!(shape, Face::Ridge | Face::Facet) && a == 2;
                // (never a top or an underside: a raised one on a leg would cross the joint above it)
                if shape != Face::Slab && a != 1 && h[d] > 1.0 && h[a] > 0.4 && ((a == thin && h[a] < h[d] * 0.75) || keen) {
                    let up = fold.to_radians().dtan();
                    let wide = h[d] - short(a, d);
                    // how far the slopes run in from the long sides (at -d and at +d) and from the ends, and how high they get
                    let (low, high, end, rise) = match shape {
                        Face::Facet => {
                            let steep = bevel.to_radians().dtan();
                            let rise = 2.0 * wide * up * steep / (up + steep);
                            (rise / steep, rise / up, (rise / steep).min(h[b] - short(a, b)), rise)
                        }
                        Face::Ridge => (wide, wide, wide.min(h[b] - short(a, b)), wide * up),
                        _ => {
                            let run = (FOLD_MOST / up).min(wide);
                            (run, run, run, run * up)
                        }
                    };
                    let top = ring.map(|p| {
                        let mut q = p;
                        q[a] += sa * rise;
                        q[b] -= p[b].signum() * end;
                        q[d] += if p[d] < 0.0 { low } else { -high };
                        q
                    });
                    for k in 0..4 {
                        let n = (k + 1) % 4;
                        face(o, [ring[k], ring[n], top[n]]);
                        face(o, [ring[k], top[n], top[k]]);
                    }
                    face(o, [top[0], top[1], top[2]]);
                    face(o, [top[0], top[2], top[3]]);
                } else {
                    face(o, [ring[0], ring[1], ring[2]]);
                    face(o, [ring[0], ring[2], ring[3]]);
                }
            }
            // the four edges that run along axis `a`, between the faces across `b` and `d`
            for (sb, sd) in [(-1.0f32, -1.0f32), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
                let (n, f) = (side(-1.0, sb, sd), side(1.0, sb, sd));
                for p in [[at(n, b), at(f, b), at(f, d)], [at(n, b), at(f, d), at(n, d)]] {
                    flat(o, p.map(place), self.c, edge);
                }
            }
        }
        for k in 0..8 {
            let s = [0, 1, 2].map(|b| if k >> b & 1 == 1 { 1.0f32 } else { -1.0 });
            face(o, [at(s, 0), at(s, 1), at(s, 2)]);
        }
    }
    pub fn paint(self, o: &mut Vec<Vertex>, colour: &dyn Fn(usize, usize, usize) -> V3) {
        let h = [self.half[0].max(0.05), self.half[1].max(0.05), self.half[2].max(0.05)];
        // a painted pattern keeps its grid of cells; on a cut kit the cells are flat and the corners tight
        let edges = EDGES.with(|c| c.get());
        let planes = matches!(edges, Edges::Cut { .. });
        let round = match edges {
            Edges::Round => self.r,
            Edges::Tight => self.r * 0.55,
            Edges::Cut { bevel, .. } if bevel >= 89.0 => 0.02,
            Edges::Cut { .. } => self.r.min(0.3),
        };
        let r = round.min(h[0]).min(h[1]).min(h[2]) * 0.999;
        let m = rot_matrix(self.rot);
        let n = self.n;
        // a point on the unit cube's surface -> position and normal on the rounded box
        let surf = |p: V3| -> (V3, V3) {
            let q = [p[0] * h[0], p[1] * h[1], p[2] * h[2]];
            let inner = [q[0].clamp(-(h[0] - r), h[0] - r), q[1].clamp(-(h[1] - r), h[1] - r), q[2].clamp(-(h[2] - r), h[2] - r)];
            let d = sub(q, inner);
            let l = len(d);
            let (pos, nor) = if l < 1e-5 {
                let a = (0..3).max_by(|&i, &j| p[i].abs().total_cmp(&p[j].abs())).unwrap_or(0);
                let mut nn = [0.0; 3];
                nn[a] = p[a].signum();
                (q, nn)
            } else {
                let nn = mul(d, 1.0 / l);
                (add(inner, mul(nn, r)), nn)
            };
            let t = (p[1] + 1.0) * 0.5; // 0 at the bottom, 1 at the top
            let sx = 1.0 + (self.top[0] - 1.0) * t;
            let sz = 1.0 + (self.top[1] - 1.0) * t;
            let pos = [pos[0] * sx, pos[1], pos[2] * sz];
            (add(self.c, rotv(&m, pos)), norm(rotv(&m, nor)))
        };
        for a in 0..3usize {
            for sgn in [-1.0f32, 1.0] {
                let face = a * 2 + (sgn > 0.0) as usize;
                for i in 0..n {
                    for j in 0..n {
                        let (u0, u1) = (-1.0 + 2.0 * i as f32 / n as f32, -1.0 + 2.0 * (i + 1) as f32 / n as f32);
                        let (v0, v1) = (-1.0 + 2.0 * j as f32 / n as f32, -1.0 + 2.0 * (j + 1) as f32 / n as f32);
                        let pt = |u: f32, v: f32| {
                            let mut p = [0.0; 3];
                            p[a] = sgn;
                            p[(a + 1) % 3] = u;
                            p[(a + 2) % 3] = v;
                            surf(p)
                        };
                        let (q00, q10, q11, q01) = (pt(u0, v0), pt(u1, v0), pt(u1, v1), pt(u0, v1));
                        let col = colour(face, i, j);
                        if planes {
                            flat(o, [q00.0, q10.0, q11.0], self.c, col);
                            flat(o, [q00.0, q11.0, q01.0], self.c, col);
                            continue;
                        }
                        tri(o, [q00.0, q10.0, q11.0], [q00.1, q10.1, q11.1], col);
                        tri(o, [q00.0, q11.0, q01.0], [q00.1, q11.1, q01.1], col);
                    }
                }
            }
        }
    }
}

/// A cylinder from `a` to `b` with flat caps.
pub fn cyl(o: &mut Vec<Vertex>, a: V3, b: V3, r: f32, segs: usize, col: V3) {
    let d = norm(sub(b, a));
    let up = if d[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
    let u = norm(cross(d, up));
    let w = cross(d, u);
    let ring = |k: usize| -> V3 {
        let t = k as f32 / segs as f32 * std::f32::consts::TAU;
        add(mul(u, t.dcos()), mul(w, t.dsin()))
    };
    for k in 0..segs {
        let (r0, r1) = (ring(k), ring(k + 1));
        let (p00, p01, p10, p11) = (add(a, mul(r0, r)), add(b, mul(r0, r)), add(a, mul(r1, r)), add(b, mul(r1, r)));
        tri(o, [p00, p10, p11], [r0, r1, r1], col);
        tri(o, [p00, p11, p01], [r0, r1, r0], col);
        tri(o, [a, p10, p00], [mul(d, -1.0); 3], col);
        tri(o, [b, p01, p11], [d; 3], col);
    }
}

/// An ellipsoid (or its upper half, a dome) with radii `rad`, turned by `rot`.
pub fn ell(o: &mut Vec<Vertex>, c: V3, rad: V3, rot: [f32; 3], hemi: bool, col: V3) {
    let m = rot_matrix(rot);
    // small lamps and bosses stay round on every kit
    let planes = matches!(EDGES.with(|e| e.get()), Edges::Cut { domes: false, .. }) && rad.iter().filter(|r| **r > 0.9).count() >= 2;
    let (nl, nn) = match (planes, hemi) {
        (true, true) => (2, 8),
        (true, false) => (4, 8),
        (false, true) => (4usize, 12usize),
        (false, false) => (8, 12),
    };
    let top = if hemi { std::f32::consts::FRAC_PI_2 } else { std::f32::consts::PI };
    let pt = |i: usize, j: usize| -> (V3, V3) {
        let th = i as f32 / nl as f32 * top; // 0 at the pole
        let ph = j as f32 / nn as f32 * std::f32::consts::TAU;
        let u = [th.dsin() * ph.dcos(), th.dcos(), th.dsin() * ph.dsin()];
        let p = [u[0] * rad[0], u[1] * rad[1], u[2] * rad[2]];
        let nor = norm([u[0] / rad[0].max(0.01), u[1] / rad[1].max(0.01), u[2] / rad[2].max(0.01)]);
        (add(c, rotv(&m, p)), norm(rotv(&m, nor)))
    };
    for i in 0..nl {
        for j in 0..nn {
            let (a, b, d, e) = (pt(i, j), pt(i + 1, j), pt(i + 1, j + 1), pt(i, j + 1));
            if planes {
                flat(o, [a.0, b.0, d.0], c, col);
                flat(o, [a.0, d.0, e.0], c, col);
                continue;
            }
            tri(o, [a.0, b.0, d.0], [a.1, b.1, d.1], col);
            tri(o, [a.0, d.0, e.0], [a.1, d.1, e.1], col);
        }
    }
    if hemi {
        // the flat underside, so a dome is a closed shell
        let base = |j: usize| {
            let ph = j as f32 / nn as f32 * std::f32::consts::TAU;
            add(c, rotv(&m, [ph.dcos() * rad[0], 0.0, ph.dsin() * rad[2]]))
        };
        let down = norm(rotv(&m, [0.0, -1.0, 0.0]));
        for j in 0..nn {
            tri(o, [c, base(j + 1), base(j)], [down; 3], col);
        }
    }
}

// ------------------------------------------------------------------------------------------------------------------------------------------
// Patterns for painted cells.

fn hash(a: i32, b: i32, k: i32) -> f32 {
    let mut h = (a as u32).wrapping_mul(0x9E37_79B1) ^ (b as u32).wrapping_mul(0x85EB_CA77) ^ (k as u32).wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    (h & 0xffff) as f32 / 65536.0
}

/// MARPAT-style digital woodland camouflage: crisp square pixels in four colours, with blotches at several scales so it reads as a pattern and not noise.
pub fn marpat(face: usize, i: usize, j: usize, seed: i32) -> V3 {
    let (i, j) = (i as i32, j as i32);
    let f = face as i32 * 31 + seed;
    let v = hash(i, j, f) * 0.35 + hash(i / 2, j / 2, f + 7) * 0.40 + hash(i / 3, j / 3, f + 13) * 0.25;
    if v < 0.22 {
        [0.10, 0.10, 0.09] // black
    } else if v < 0.42 {
        [0.30, 0.22, 0.15] // brown
    } else if v < 0.66 {
        [0.33, 0.40, 0.22] // green
    } else {
        [0.66, 0.60, 0.42] // tan
    }
}

// ------------------------------------------------------------------------------------------------------------------------------------------
// The kits. Each is a function of the fitted bot; `mirror` runs a closure for the left (-1) and right (+1) side.

pub(crate) fn mirror(mut f: impl FnMut(f32)) {
    f(-1.0);
    f(1.0);
}

/// A leg piece for one segment of a leg: `seg` 0 foot, 1 shin, 2 thigh, giving the vertical range it must stay inside.
fn seg_range(c: &KitCtx, seg: usize) -> (f32, f32) {
    match seg {
        0 => (0.0, c.ankle),
        1 => (c.ankle, c.knee),
        _ => (c.knee, c.hip),
    }
}

/// Which kit a maker has.
#[derive(Clone, Copy, Debug)]
pub struct KitDef {
    pub id: &'static str,
    pub maker: &'static str,
    pub blurb: &'static str,
    /// The kit's three paint channels, the colours the player's main, limbs and trim pots replace (P3.12). Declared, not counted: the
    /// channels used to be the three most-used colours of the built pieces, counted on every rebuild, so they could change with the bot's
    /// shape or the kit's tier. Frozen from that count on the standard bot (2026-11-26), so every kit paints as before.
    pub palette: [Option<V3>; 3],
    build: fn(&KitCtx, &mut Pieces),
}

pub fn kits() -> Vec<KitDef> {
    vec![
        KitDef { id: "aegis", maker: "Aegis Dynamics", blurb: "Heavy armour panels, a kite shield, big layered pauldrons, a plumed bucket helm. Silver, royal blue, gold.", palette: [Some([0.95, 0.78, 0.22]), Some([0.66, 0.74, 0.88]), Some([0.17, 0.3, 0.66])], build: aegis },
        KitDef { id: "farsight", maker: "Farsight Optics", blurb: "Lithe and sleek: slim sleeves on every limb in digital woodland camouflage, one huge optic on the head, a long scope on the back.", palette: [Some([0.33, 0.4, 0.22]), Some([0.3, 0.22, 0.15]), Some([0.66, 0.6, 0.42])], build: farsight },
        KitDef { id: "velocity", maker: "Velocity Works", blurb: "A sleek anime mecha: a faired chest, a blade-crest helm, swept wing pauldrons, back thrusters, shin fins. White, orange, graphite.", palette: [Some([0.93, 0.94, 0.96]), Some([0.95, 0.55, 0.15]), Some([0.18, 0.2, 0.26])], build: velocity },
        KitDef { id: "keeneye", maker: "Keeneye Sensing", blurb: "AWACS parts: a rotodome on a pylon, a radar nose, round sensor pods, swept wing fairings, fuselage panel lines. Ivory, brass, green.", palette: [Some([0.95, 0.94, 0.88]), Some([0.8, 0.62, 0.25]), Some([0.35, 0.33, 0.26])], build: keeneye },
        KitDef { id: "prime", maker: "Prime Circuits", blurb: "Construction equipment: yellow shell plates, hazard stripes, safety rails, a roll cage and amber beacon, hydraulic rams, a bucket, tracked feet.", palette: [Some([0.95, 0.78, 0.1]), Some([0.18, 0.2, 0.26]), Some([0.1, 0.1, 0.11])], build: prime },
        KitDef { id: "shadow", maker: "Shadow Systems", blurb: "A stealth aircraft on legs: black off-centre facets, a canted V tail, stepped shoulders, thin gold inlays. Black, violet, gold.", palette: [Some([0.88, 0.72, 0.3]), Some([0.5, 0.25, 0.7]), Some(STEALTH)], build: shadow },
        KitDef { id: "gridwork", maker: "Gridwork Distribution", blurb: "The wall of a holodeck: glossy black panels with a glowing amber grid, long sleek lines, smooth round shoulders.", palette: [Some([0.03, 0.03, 0.04]), Some([0.85, 0.25, 0.25]), None], build: gridwork },
        KitDef { id: "heartwood", maker: "Heartwood Biologics", blurb: "Elves and ents: ridged bark plates, a mossy back, root-splayed feet, branch bracers with leaf cuffs, a leaf crest over two warm amber eyes. Bark, moss, leaf green.", palette: [Some([0.3, 0.62, 0.28]), Some([0.36, 0.24, 0.14]), Some([0.22, 0.14, 0.08])], build: heartwood },
    ]
}

/// The garage picker's cycle: no kit, then each maker's kit in `kits()` order, then no kit again. An unknown current id starts the cycle over.
pub fn next_kit(current: Option<&str>) -> Option<&'static str> {
    let all = kits();
    match current.and_then(|c| all.iter().position(|k| k.id.eq_ignore_ascii_case(c.trim()))) {
        None => all.first().map(|k| k.id),
        Some(i) => all.get(i + 1).map(|k| k.id),
    }
}

/// Which kit each body slot wears: every piece of every kit can be mixed and matched (Aegis arms, a Velocity torso, a Heartwood head...). Indexed by
/// `BodySlot as usize - 1`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct KitSet {
    pub slots: [Option<&'static str>; 8],
    /// The rarity tier of the kits (0 plain to 4 Mythic, 5 champion: `kit_tier`), written `@N` after the kit text. Every kit of the set is at this tier.
    pub tier: u8,
}

/// The short names the saved file and `--kit` use for each slot.
pub const SLOT_KEYS: [&str; 8] = ["torso", "larm", "rarm", "lleg", "rleg", "head", "pack", "drone"];

fn slot_key_index(k: &str) -> Option<usize> {
    let k = k.trim().to_ascii_lowercase();
    SLOT_KEYS.iter().position(|s| *s == k).or(match k.as_str() {
        "arm" | "arms" => Some(1), // (handled as both arms in `parse`)
        "leg" | "legs" => Some(3),
        _ => None,
    })
}

impl KitSet {
    /// Every slot in one maker's kit (an unknown id leaves the bot bare).
    pub fn all(id: &str) -> KitSet {
        let k = by_id(id).map(|k| k.id);
        KitSet { slots: [k; 8], tier: 0 }
    }

    /// The text `parse` reads back: `torso=aegis,larm=prime,...@tier` (bare slots left out).
    pub fn to_text(&self) -> String {
        let parts: Vec<String> = self.slots.iter().enumerate().filter_map(|(i, s)| s.map(|k| format!("{}={k}", SLOT_KEYS[i]))).collect();
        format!("{}@{}", parts.join(","), self.tier)
    }

    pub fn is_bare(&self) -> bool {
        self.slots.iter().all(|s| s.is_none())
    }

    /// `heartwood` (every slot), or `torso=aegis,head=velocity,arms=prime` (named slots; `arms` and `legs` mean both; unknown names and kits are ignored).
    pub fn parse(text: &str) -> KitSet {
        let (text, tier) = match text.trim().rsplit_once('@') {
            Some((t, n)) => (t.trim(), n.trim().parse::<u8>().unwrap_or(0).min(crate::kit_tier::MAX_TIER)),
            None => (text.trim(), 0),
        };
        let mut set = KitSet::parse_plain(text);
        set.tier = tier;
        set
    }

    fn parse_plain(text: &str) -> KitSet {
        if !text.contains('=') {
            return KitSet::all(text);
        }
        let mut set = KitSet::default();
        for part in text.split(',') {
            let Some((slot, id)) = part.split_once('=') else { continue };
            let kit = by_id(id).map(|k| k.id);
            let key = slot.trim().to_ascii_lowercase();
            match key.as_str() {
                "arms" => (set.slots[1], set.slots[2]) = (kit, kit),
                "legs" => (set.slots[3], set.slots[4]) = (kit, kit),
                "all" => set.slots = [kit; 8],
                _ => {
                    if let Some(i) = slot_key_index(&key) {
                        set.slots[i] = kit;
                    }
                }
            }
        }
        set
    }

    /// The text `parse` reads back: the single id when every slot is the same, else the named slots that wear something. Empty when bare.
    pub fn encode(&self) -> String {
        if self.is_bare() {
            return String::new();
        }
        let tier = if self.tier > 0 { format!("@{}", self.tier) } else { String::new() };
        if self.slots.iter().all(|s| *s == self.slots[0]) {
            return format!("{}{tier}", self.slots[0].unwrap_or(""));
        }
        format!("{}{tier}", SLOT_KEYS.iter().zip(&self.slots).filter_map(|(k, s)| s.map(|id| format!("{k}={id}"))).collect::<Vec<_>>().join(","))
    }

    /// Step one slot (`Some(i)`, the slot index) or every slot together (`None`, following the torso) to the next kit: none, then each maker, then none.
    pub fn cycle(&mut self, slot: Option<usize>) {
        match slot {
            Some(i) if i < 8 => self.slots[i] = next_kit(self.slots[i]),
            _ => {
                let next = next_kit(self.slots[0]);
                self.slots = [next; 8];
            }
        }
    }

    /// A short readable summary for the garage panel: one maker's name, or each slot that differs.
    pub fn describe(&self) -> String {
        if self.is_bare() {
            return "NO KIT".to_string();
        }
        let name = |id: &str| by_id(id).map_or(id.to_string(), |k| k.maker.split_whitespace().next().unwrap_or("").to_uppercase());
        let tier = if self.tier > 0 { format!(" {}", crate::kit_tier::tier_name(self.tier)) } else { String::new() };
        if self.slots.iter().all(|s| *s == self.slots[0]) {
            return format!("{}{tier}", self.slots[0].map_or("NO KIT".to_string(), name));
        }
        let label = ["TORSO", "L ARM", "R ARM", "L LEG", "R LEG", "HEAD", "PACK", "DRONE"];
        label.iter().zip(&self.slots).filter_map(|(l, s)| s.map(|id| format!("{l} {}", name(id)))).collect::<Vec<_>>().join(", ")
    }
}

/// Append each slot's pieces from the kit that slot wears. A kit's pieces are built once however many slots use it.
pub fn apply_set(parts: &mut [PartMesh], set: &KitSet, ctx: &KitCtx) -> [usize; 8] {
    let mut loose = [0usize; 8];
    let mut done: Vec<&'static str> = Vec::new();
    for id in set.slots.iter().flatten() {
        if done.contains(id) {
            continue;
        }
        done.push(id);
        let Some(kit) = by_id(id) else { continue };
        let p = build_pieces(&kit, ctx);
        for m in parts.iter_mut() {
            if set.slots[m.slot as usize - 1] == Some(*id) {
                m.verts.extend_from_slice(p.of(m.slot));
                loose[m.slot as usize - 1] = p.loose_len(m.slot);
            }
        }
    }
    loose
}

/// Append the tier's extra pieces (`kit_tier`) after the kits themselves. Done after the shrink-wrap so a halo or a fin may stand clear of the cubes.
pub fn apply_tiers(parts: &mut [PartMesh], set: &KitSet, ctx: &KitCtx, paint: Option<V3>) {
    if set.tier == 0 {
        return;
    }
    let mut done: Vec<&'static str> = Vec::new();
    for id in set.slots.iter().flatten() {
        if done.contains(id) {
            continue;
        }
        done.push(id);
        let extra = with_edges(edges_of(id), || crate::kit_tier::tier_pieces(id, set.tier, ctx, paint));
        for m in parts.iter_mut() {
            if set.slots[m.slot as usize - 1] == Some(*id) {
                m.verts.extend_from_slice(extra.of(m.slot));
            }
        }
    }
}

/// The three colours a kit is mostly made of, in order of how much of it each covers: its **colour channels** (P3.12: three in all, the user 2026-11-25). Paint's
/// three pots (main, limbs, trim) replace them in that order, so an unpainted kit is exactly as it was and a painted one wears the player's scheme. Glow is
/// never a channel (a lit eye stays lit); a kit's small details (camouflage blotches, a visor slit) are only a channel if they are among its three biggest.
#[cfg(test)]
fn kit_channels(kit: &KitDef, ctx: &KitCtx) -> Vec<V3> {
    let p = build_pieces(kit, ctx);
    let mut counts: Vec<(V3, f32)> = Vec::new(); // the area each covers
    for slot in 1..=8 {
        let Some(sl) = BodySlot::from_index(slot as i64) else { continue };
        for t in p.of(sl).as_chunks::<3>().0 {
            let c = t[0].color;
            let area = len(cross(sub(t[1].pos, t[0].pos), sub(t[2].pos, t[0].pos)));
            if c[0].max(c[1]).max(c[2]) > 1.0 {
                continue; // glow
            }
            match counts.iter_mut().find(|(k, _)| *k == c) {
                Some((_, n)) => *n += area,
                None => counts.push((c, area)),
            }
        }
    }
    counts.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0[0].total_cmp(&b.0[0])).then(a.0[1].total_cmp(&b.0[1])).then(a.0[2].total_cmp(&b.0[2])));
    counts.into_iter().map(|(c, _)| c).collect()
}

/// Repaint the kit pieces (from vertex `start[i]` on, per part, so only what `apply_set` added) in the scheme's three colours: each kit's channel colours are
/// swapped for the scheme's `[main, limbs, trim]`. A kit with fewer than three channels uses the first ones.
pub fn recolour(parts: &mut [PartMesh], start: &[usize], set: &KitSet, _ctx: &KitCtx, scheme: [V3; 3]) {
    let mut maps: Vec<(&'static str, [Option<V3>; 3])> = Vec::new();
    for id in set.slots.iter().flatten() {
        if maps.iter().all(|(k, _)| k != id) {
            if let Some(kit) = by_id(id) {
                maps.push((id, kit.palette));
            }
        }
    }
    for (m, from) in parts.iter_mut().zip(start) {
        let Some(id) = set.slots[m.slot as usize - 1] else { continue };
        let Some((_, ch)) = maps.iter().find(|(k, _)| *k == id) else { continue };
        for v in m.verts.iter_mut().skip(*from) {
            if let Some(i) = ch.iter().position(|c| *c == Some(v.color)) {
                v.color = scheme[i];
            } else if let Some(i) = ch.iter().position(|c| c.map(rim) == Some(v.color)) {
                v.color = rim(scheme[i]);
            }
        }
    }
}

pub fn by_id(id: &str) -> Option<KitDef> {
    kits().into_iter().find(|k| k.id.eq_ignore_ascii_case(id.trim()))
}

const STEEL: V3 = [0.66, 0.74, 0.88];
const ROYAL: V3 = [0.17, 0.30, 0.66];
const GOLD: V3 = [0.95, 0.78, 0.22];
const DARK: V3 = [0.07, 0.08, 0.11];
/// A stealth aircraft's dark grey: black would hide its own facets.
const STEALTH: V3 = [0.19, 0.195, 0.235];
const WHITE: V3 = [0.93, 0.94, 0.96];
const GRAPHITE: V3 = [0.18, 0.20, 0.26];

/// Aegis: heavy armour panels, a kite shield, big layered pauldrons, a plumed bucket helm.
fn aegis(c: &KitCtx, o: &mut Pieces) {
    let t = c.torso;
    let (tc, th) = (t.c(), t.h());
    {
        let v = o.slot(BodySlot::Torso);
        // the breastplate and faulds: thick front panels with gold trim
        Rb::new([tc[0], tc[1] + th[1] * 0.25, t.lo[2] - 0.2], [th[0] * 1.02, th[1] * 0.62, 1.3]).r(0.8).taper(0.92, 1.0).col(v, STEEL);
        Rb::new([tc[0], tc[1] - th[1] * 0.32, t.lo[2] - 0.1], [th[0] * 0.95, th[1] * 0.28, 1.0]).r(0.6).col(v, ROYAL);
        Rb::new([tc[0], tc[1] + th[1] * 0.04, t.lo[2] - 0.6], [th[0] * 1.04, 0.35, 1.5]).r(0.3).col(v, GOLD);
        ell(v, [tc[0], tc[1] + th[1] * 0.3, t.lo[2] - 1.4], [1.5, 1.7, 0.8], [0.0; 3], true, GOLD); // the crest boss
        mirror(|s| {
            Rb::new([tc[0] + s * (th[0] + 0.5), tc[1] - th[1] * 0.1, tc[2]], [0.9, th[1] * 0.55, th[2] * 0.9]).r(0.5).col(v, STEEL); // side panels
                                                                                                                                     // the pauldrons: a dome, a gold flange and a second tier
            ell(v, [tc[0] + s * (th[0] + 1.6), t.hi[1] - 0.3, tc[2]], [3.4, 2.7, 3.6], [0.0; 3], true, STEEL);
            Rb::new([tc[0] + s * (th[0] + 2.4), t.hi[1] - 1.4, tc[2]], [2.6, 0.9, 3.4]).r(0.5).col(v, GOLD);
            Rb::new([tc[0] + s * (th[0] + 1.2), t.hi[1] + 1.8, tc[2]], [1.9, 0.8, 2.4]).r(0.5).col(v, ROYAL);
        });
    }
    mirror(|s| {
        if let Some(a) = c.arm(s) {
            let (ac, ah) = (a.c(), a.h());
            let v = o.slot(if s < 0.0 { BodySlot::LeftArm } else { BodySlot::RightArm });
            Rb::new([ac[0], a.lo[1] + ah[1] * 0.55, ac[2]], [ah[0] + 0.6, ah[1] * 0.5, ah[2] + 0.6]).r(0.7).col(v, ROYAL); // the vambrace
            Rb::new([ac[0], a.lo[1] + ah[1] * 0.2, ac[2]], [ah[0] + 0.8, 0.4, ah[2] + 0.8]).r(0.3).col(v, GOLD);
            if s < 0.0 {
                // the kite shield, outboard of the arm
                let sx = a.lo[0] - 1.4;
                Rb::new([sx, ac[1] + 0.5, ac[2]], [0.7, ah[1] * 0.95 + 1.0, 3.6]).r(0.6).taper(1.0, 0.55).col(v, STEEL);
                Rb::new([sx - 0.2, ac[1] + 0.5, ac[2]], [0.5, ah[1] * 0.95 + 1.5, 4.0]).r(0.5).taper(1.0, 0.55).col(v, GOLD);
                ell(v, [sx - 0.9, ac[1] + 1.0, ac[2]], [0.9, 1.3, 1.3], [0.0, 0.0, std::f32::consts::FRAC_PI_2], true, GOLD);
            }
        }
    });
    if let Some(h) = c.head {
        let (hc, hh) = (h.c(), h.h());
        let v = o.slot(BodySlot::Head);
        Rb::new([hc[0], hc[1], hc[2]], [hh[0] + 0.7, hh[1] + 0.5, hh[2] + 0.7]).r(1.1).col(v, STEEL); // the bucket helm
        Rb::new([hc[0], hc[1] + 0.2, h.lo[2] - 0.6], [hh[0] * 0.85, 0.28, 0.3]).r(0.1).col(v, DARK); // the visor slit
        Rb::new([hc[0], hc[1] + hh[1] + 0.9, hc[2]], [0.5, 0.7, hh[2] + 0.4]).r(0.3).col(v, GOLD); // the crest
        ell(v, [hc[0], hc[1] + hh[1] + 1.6, h.hi[2] + 0.6], [0.7, 1.9, 0.7], [0.5, 0.0, 0.0], false, GOLD);
        // the plume
    }
    mirror(|s| {
        if let Some(l) = c.leg(s) {
            let (lc, lh) = (l.c(), l.h());
            let v = o.slot(if s < 0.0 { BodySlot::LeftLeg } else { BodySlot::RightLeg });
            let (k0, k1) = seg_range(c, 2);
            Rb::new([lc[0], (k0 + k1) * 0.5, lc[2]], [lh[0] + 0.5, (k1 - k0) * 0.5 - 0.4, lh[2] + 0.5]).r(0.7).col(v, STEEL); // the cuisse
            ell(v, [lc[0], k0 + 0.9, l.lo[2] - 0.2], [1.3, 1.0, 1.0], [0.0; 3], true, GOLD); // the knee cop (kept above the knee)
            let (a0, a1) = seg_range(c, 1);
            Rb::new([lc[0], (a0 + a1) * 0.5, lc[2]], [lh[0] + 0.5, (a1 - a0) * 0.5 - 0.4, lh[2] + 0.5]).r(0.6).col(v, ROYAL); // the greave
            let (f0, f1) = seg_range(c, 0);
            Rb::new([lc[0], (f0 + f1) * 0.5, lc[2] - 0.6], [lh[0] + 0.6, (f1 - f0) * 0.5 - 0.15, lh[2] + 1.4]).r(0.6).col(v, GOLD);
            // the sabaton
        }
    });
}

/// Farsight: lithe and sleek, digital camouflage sleeves, one huge optic.
fn farsight(c: &KitCtx, o: &mut Pieces) {
    let t = c.torso;
    let (tc, th) = (t.c(), t.h());
    let camo = |seed: i32| move |f: usize, i: usize, j: usize| marpat(f, i, j, seed);
    {
        let v = o.slot(BodySlot::Torso);
        // a camouflage vest over the front half, and slim shoulder caps
        Rb::new([tc[0], tc[1], t.lo[2] + th[2] * 0.45], [th[0] + 0.35, th[1] * 0.96, th[2] * 0.55 + 0.3]).r(0.9).n(8).paint(v, &camo(1));
        Rb::new([tc[0], tc[1] + th[1] * 0.1, t.lo[2] - 0.35], [th[0] * 0.5, th[1] * 0.35, 0.3]).r(0.2).col(v, WHITE); // a white chest panel
        mirror(|s| {
            ell(v, [tc[0] + s * (th[0] + 0.6), t.hi[1] - 0.6, tc[2]], [1.7, 1.3, 2.3], [0.0; 3], true, WHITE);
        });
        // the long scope on the back, off to one side so the module grid stays visible
        let (sx, z) = (tc[0] + th[0] * 0.7, t.hi[2] + 1.0);
        cyl(v, [sx, t.lo[1] + th[1] * 0.4, z], [sx, t.hi[1] + 7.0, z], 0.7, 10, WHITE);
        for k in 0..3 {
            let y = t.lo[1] + th[1] * (0.7 + 0.7 * k as f32);
            cyl(v, [sx, y - 0.25, z], [sx, y + 0.25, z], 1.0, 10, [0.25, 0.85, 0.85]);
        }
        cyl(v, [sx, t.hi[1] + 7.0, z], [sx, t.hi[1] + 8.4, z], 0.9, 10, [0.85, 0.2, 0.22]);
    }
    mirror(|s| {
        if let Some(a) = c.arm(s) {
            let (ac, ah) = (a.c(), a.h());
            let v = o.slot(if s < 0.0 { BodySlot::LeftArm } else { BodySlot::RightArm });
            Rb::new([ac[0], ac[1], ac[2]], [ah[0] + 0.3, ah[1] * 0.98, ah[2] + 0.3]).r(0.9).n(8).paint(v, &camo(3 + s as i32)); // the sleeve
            Rb::new([ac[0], a.lo[1] + 0.6, ac[2]], [ah[0] + 0.45, 0.35, ah[2] + 0.45]).r(0.2).col(v, [0.25, 0.85, 0.85]);
            // a cyan cuff
        }
        if let Some(l) = c.leg(s) {
            let (lc, lh) = (l.c(), l.h());
            let v = o.slot(if s < 0.0 { BodySlot::LeftLeg } else { BodySlot::RightLeg });
            for seg in [1usize, 2] {
                let (y0, y1) = seg_range(c, seg);
                Rb::new([lc[0], (y0 + y1) * 0.5, lc[2]], [lh[0] + 0.25, (y1 - y0) * 0.5 - 0.3, lh[2] + 0.25])
                    .r(0.8)
                    .n(8)
                    .paint(v, &camo(11 + seg as i32 + s as i32)); // sleek camouflage sleeves
            }
            let (f0, f1) = seg_range(c, 0);
            Rb::new([lc[0], (f0 + f1) * 0.5, lc[2] - 0.5], [lh[0] + 0.3, (f1 - f0) * 0.5 - 0.05, lh[2] + 1.0]).r(0.5).col(v, WHITE);
            // slim white boots
        }
    });
    if let Some(h) = c.head {
        let (hc, hh) = (h.c(), h.h());
        let v = o.slot(BodySlot::Head);
        Rb::new([hc[0], hc[1], hc[2]], [hh[0] + 0.3, hh[1] + 0.2, hh[2] + 0.3]).r(1.0).col(v, WHITE); // a smooth white head
                                                                                                      // one huge optic: a barrel, a rim, a glowing lens
        let lens = [hc[0] - hh[0] * 0.25, hc[1] + 0.1, h.lo[2] - 0.2];
        cyl(v, lens, add(lens, [0.0, 0.0, -2.6]), hh[1] * 0.85, 14, [0.82, 0.85, 0.90]);
        cyl(v, add(lens, [0.0, 0.0, -2.6]), add(lens, [0.0, 0.0, -3.0]), hh[1] * 0.95, 14, [0.85, 0.2, 0.22]);
        ell(
            v,
            add(lens, [0.0, 0.0, -3.0]),
            [hh[1] * 0.7, hh[1] * 0.7, 0.9],
            [std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2, 0.0],
            true,
            glow([0.25, 0.85, 0.85]),
        );
        Rb::new([hc[0], hc[1] + hh[1] + 0.9, hc[2] + hh[2] * 0.4], [0.3, 1.2, 1.6]).r(0.2).col(v, [0.85, 0.2, 0.22]);
        // the sensor fin
    }
}

/// Velocity: a sleek anime mecha.
fn velocity(c: &KitCtx, o: &mut Pieces) {
    let t = c.torso;
    let (tc, th) = (t.c(), t.h());
    let orange = [0.95, 0.55, 0.15];
    {
        let v = o.slot(BodySlot::Torso);
        Rb::new([tc[0], tc[1] + th[1] * 0.15, t.lo[2] - 0.1], [th[0] * 0.86, th[1] * 0.82, 1.3]).r(0.7).taper(0.7, 1.0).col(v, WHITE); // a faired chest, tapering down
        Rb::new([tc[0], tc[1] + th[1] * 0.2, t.lo[2] - 1.0], [th[0] * 0.5, 0.35, 0.5]).r(0.2).col(v, orange); // chevron stripes
        Rb::new([tc[0], tc[1] - th[1] * 0.05, t.lo[2] - 1.0], [th[0] * 0.38, 0.35, 0.5]).r(0.2).col(v, orange);
        Rb::new([tc[0], tc[1] - th[1] * 0.6, t.lo[2] - 0.1], [th[0] * 0.6, th[1] * 0.25, 1.1]).r(0.6).col(v, GRAPHITE); // a slim waist skirt
        mirror(|s| {
            // winged pauldrons, swept back
            Rb::new([tc[0] + s * (th[0] + 1.7), t.hi[1] - 0.6, tc[2] + 0.5], [1.0, 0.8, 3.8]).r(0.5).taper(1.7, 1.25).rot(0.0, 0.0, s * -0.45).col(v, WHITE);
            Rb::new([tc[0] + s * (th[0] + 2.6), t.hi[1] - 0.2, tc[2] + 1.6], [0.35, 0.45, 2.6]).r(0.2).rot(s * 0.25, 0.0, 0.0).col(v, orange);
            // back thrusters
            let (x, z) = (tc[0] + s * th[0] * 0.55, t.hi[2] + 1.6);
            cyl(v, [x, tc[1] - th[1] * 0.1, z], [x, tc[1] + th[1] * 0.7, z], 1.1, 10, WHITE);
            cyl(v, [x, tc[1] + th[1] * 0.7, z], [x, tc[1] + th[1] * 0.95, z], 0.8, 10, glow(orange));
        });
    }
    mirror(|s| {
        if let Some(a) = c.arm(s) {
            let (ac, ah) = (a.c(), a.h());
            let v = o.slot(if s < 0.0 { BodySlot::LeftArm } else { BodySlot::RightArm });
            // slender (the owner): a narrow white blade front to back, over the arm's dark frame, running to a point at the hand
            Rb::new([ac[0], ac[1], ac[2]], [ah[0] * 0.42, ah[1] * 0.97, ah[2] + 0.55]).r(0.4).taper(1.7, 1.0).col(v, WHITE);
            Rb::new([ac[0] + s * (ah[0] + 0.5), a.lo[1] + ah[1] * 0.5, ac[2]], [0.22, ah[1] * 0.7, 1.7]).r(0.2).taper(1.0, 0.15).col(v, orange);
            // a forearm fin
        }
        if let Some(l) = c.leg(s) {
            let (lc, lh) = (l.c(), l.h());
            let v = o.slot(if s < 0.0 { BodySlot::LeftLeg } else { BodySlot::RightLeg });
            let (k0, k1) = seg_range(c, 2);
            Rb::new([lc[0], (k0 + k1) * 0.5, lc[2]], [lh[0] * 0.38, (k1 - k0) * 0.5 - 0.3, lh[2] * 0.6 + 0.35]).r(0.4).taper(1.5, 1.1).col(v, WHITE);
            let (a0, a1) = seg_range(c, 1);
            Rb::new([lc[0], (a0 + a1) * 0.5, lc[2]], [lh[0] * 0.3, (a1 - a0) * 0.5 - 0.3, lh[2] * 0.55 + 0.35]).r(0.4).taper(1.7, 1.2).col(v, WHITE); // the shin, narrow at the ankle
            Rb::new([lc[0] + s * (lh[0] + 0.4), (a0 + a1) * 0.5, l.hi[2] + 0.4], [0.22, (a1 - a0) * 0.48, 1.9]).r(0.2).taper(1.0, 0.1).col(v, orange); // a shin fin
            let (f0, f1) = seg_range(c, 0);
            Rb::new([lc[0], (f0 + f1) * 0.5, lc[2] - 0.7], [lh[0] + 0.4, (f1 - f0) * 0.5 - 0.05, lh[2] + 1.2]).r(0.5).col(v, WHITE);
        }
    });
    if let Some(h) = c.head {
        with_edges(edges_on("velocity", BodySlot::Head), || {
            let (hc, hh) = (h.c(), h.h());
            let v = o.slot(BodySlot::Head);
            Rb::new([hc[0], hc[1], hc[2]], [hh[0] + 0.4, hh[1] + 0.3, hh[2] + 0.4]).r(1.1).taper(0.85, 1.0).col(v, WHITE);
            Rb::new([hc[0], hc[1] + 0.1, h.lo[2] - 0.5], [hh[0] * 0.8, 0.5, 0.35]).r(0.15).col(v, glow([0.3, 0.9, 1.0])); // a glowing visor band
                                                                                                                          // the V-fin: two blades, angled outward
            mirror(|s| {
                Rb::new([hc[0] + s * 1.1, hc[1] + hh[1] + 1.5, h.lo[2] + hh[2] * 0.5], [0.25, 1.8, 0.7])
                    .r(0.15)
                    .taper(0.4, 0.5)
                    .rot(0.0, 0.0, s * -0.5)
                    .col(v, orange);
            });
            Rb::new([hc[0], hc[1] + hh[1] + 0.6, hc[2]], [0.5, 0.45, hh[2]]).r(0.2).col(v, WHITE);
        });
    }
}

/// Keeneye: AWACS parts.
fn keeneye(c: &KitCtx, o: &mut Pieces) {
    let t = c.torso;
    let (tc, th) = (t.c(), t.h());
    let (ivory, brass, green) = ([0.95, 0.94, 0.88], [0.80, 0.62, 0.25], [0.35, 0.85, 0.40]);
    {
        let v = o.slot(BodySlot::Torso);
        // the fuselage chest, with panel lines
        Rb::new([tc[0], tc[1] + th[1] * 0.1, t.lo[2] - 0.1], [th[0] * 1.0, th[1] * 0.75, 1.4]).r(1.0).n(8).paint(v, &|_, i, j| {
            if i % 4 == 0 || j % 4 == 0 {
                [0.35, 0.33, 0.26]
            } else {
                ivory
            }
        });
        Rb::new([tc[0], tc[1] - th[1] * 0.1, t.lo[2] - 1.0], [th[0] * 0.7, 0.35, 0.45]).r(0.2).col(v, brass);
    }
    {
        let v = o.loose(BodySlot::Torso);
        // twin radar domes on short pylons over the shoulders, a lit rim round each. (The user, 2026-12-04: nothing may stand on the chase camera's line of
        // sight, so the one big rotodome over the middle of the back is gone: the sight corridor above the torso's centre stays clear.)
        mirror(|s| {
            let (px, pz) = (tc[0] + s * (th[0] + 1.3), tc[2] + th[2] * 0.1);
            cyl(v, [px, t.hi[1] - 0.6, pz], [px, t.hi[1] + 1.6, pz], 0.5, 10, GRAPHITE);
            ell(v, [px, t.hi[1] + 1.9, pz], [2.5, 1.2, 2.5], [0.0; 3], true, ivory);
            cyl(v, [px, t.hi[1] + 1.8, pz], [px, t.hi[1] + 2.1, pz], 2.6, 20, glow(green)); // a lit rim
            ell(v, [tc[0] + s * (th[0] + 1.3), t.hi[1] - 0.8, tc[2] + 3.2], [2.0, 2.0, 2.2], [0.0; 3], false, ivory); // round sensor pods, set back from the pylons
            cyl(
                v,
                [tc[0] + s * (th[0] + 1.3), t.hi[1] - 0.8, tc[2] + 3.2 - 2.3],
                [tc[0] + s * (th[0] + 1.3), t.hi[1] - 0.8, tc[2] + 3.2 - 2.8],
                1.0,
                10,
                glow(green),
            );
            cyl(v, [tc[0] + s * th[0] * 0.9, t.hi[1], t.hi[2] + 0.5], [tc[0] + s * (th[0] * 1.1 + 0.8), t.hi[1] + 3.5, t.hi[2] + 0.5], 0.18, 6, GRAPHITE);
            // whip antennas, out at the sides
        });
    }
    mirror(|s| {
        if let Some(a) = c.arm(s) {
            let (ac, ah) = (a.c(), a.h());
            let v = o.slot(if s < 0.0 { BodySlot::LeftArm } else { BodySlot::RightArm });
            Rb::new([ac[0], ac[1], ac[2]], [ah[0] + 0.4, ah[1] * 0.97, ah[2] + 0.4]).r(0.9).col(v, ivory);
            Rb::new([ac[0] + s * (ah[0] + 0.9), ac[1], ac[2] + 0.5], [0.3, ah[1] * 0.6, ah[2] + 2.0]).r(0.2).taper(1.0, 0.4).col(v, ivory); // a swept wing fairing
            Rb::new([ac[0], a.hi[1] - 1.0, ac[2]], [ah[0] + 0.55, 0.35, ah[2] + 0.55]).r(0.2).col(v, brass);
        }
        if let Some(l) = c.leg(s) {
            let (lc, lh) = (l.c(), l.h());
            let v = o.slot(if s < 0.0 { BodySlot::LeftLeg } else { BodySlot::RightLeg });
            for (seg, col) in [(2usize, ivory), (1, ivory)] {
                let (y0, y1) = seg_range(c, seg);
                Rb::new([lc[0], (y0 + y1) * 0.5, lc[2]], [lh[0] + 0.4, (y1 - y0) * 0.5 - 0.3, lh[2] + 0.4]).r(0.9).col(v, col);
            }
            let (k0, _) = seg_range(c, 2);
            Rb::new([lc[0], k0 + 0.5, lc[2]], [lh[0] + 0.55, 0.3, lh[2] + 0.55]).r(0.2).col(v, brass);
            let (f0, f1) = seg_range(c, 0);
            Rb::new([lc[0], (f0 + f1) * 0.5, lc[2] - 0.5], [lh[0] + 0.5, (f1 - f0) * 0.5 - 0.05, lh[2] + 1.2]).r(0.6).col(v, brass);
        }
    });
    if let Some(h) = c.head {
        let (hc, hh) = (h.c(), h.h());
        let v = o.slot(BodySlot::Head);
        Rb::new([hc[0], hc[1], hc[2]], [hh[0] + 0.4, hh[1] + 0.3, hh[2] + 0.4]).r(1.0).col(v, ivory);
        ell(v, [hc[0], hc[1] - 0.1, h.lo[2] - 0.9], [hh[0] * 0.85, hh[1] * 0.75, 2.4], [0.0; 3], false, ivory); // the radar nose
        for k in 0..2 {
            cyl(
                v,
                [hc[0], hc[1] - 0.1, h.lo[2] - 0.2 - k as f32 * 0.9],
                [hc[0], hc[1] - 0.1, h.lo[2] - 0.35 - k as f32 * 0.9],
                hh[0] * (0.88 - 0.12 * k as f32),
                16,
                brass,
            );
        }
        ell(v, [hc[0], hc[1] + 0.4, h.lo[2] - 3.2], [0.8, 0.8, 0.5], [std::f32::consts::FRAC_PI_2, 0.0, 0.0], true, glow(green));
        // a sensor eye
    }
}

/// Prime: construction equipment. Yellow, utilitarian, safety rails.
fn prime(c: &KitCtx, o: &mut Pieces) {
    let t = c.torso;
    let (tc, th) = (t.c(), t.h());
    let (yellow, steel, amber) = ([0.95, 0.78, 0.10], [0.60, 0.62, 0.66], [1.0, 0.65, 0.10]);
    let hazard = move |_: usize, i: usize, j: usize| if (i + j).is_multiple_of(2) { yellow } else { [0.08, 0.08, 0.09] };
    {
        let v = o.slot(BodySlot::Torso);
        Rb::new([tc[0], tc[1] + th[1] * 0.2, t.lo[2] - 0.1], [th[0] * 1.0, th[1] * 0.65, 1.4]).r(0.4).col(v, yellow); // a heavy shell plate
        Rb::new([tc[0], tc[1] - th[1] * 0.6, tc[2]], [th[0] * 1.03, th[1] * 0.2, th[2] * 1.03]).r(0.3).n(10).paint(v, &hazard); // a hazard-striped belt
        mirror(|s| {
            Rb::new([tc[0] + s * (th[0] + 0.7), tc[1] + th[1] * 0.2, tc[2]], [0.8, th[1] * 0.5, th[2] * 0.8]).r(0.3).col(v, yellow); // side plates
            Rb::new([tc[0] + s * (th[0] + 1.4), t.hi[1] - 0.2, tc[2]], [2.0, 1.4, 3.0]).r(0.4).col(v, yellow);
            // blocky shoulder housings
        });
        // the safety rails: four posts and two loops around the top of the torso
        let (rx, rz, y0, y1) = (th[0] + 0.4, th[2] + 0.4, t.hi[1], t.hi[1] + 2.6);
        for (sx, sz) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            cyl(v, [tc[0] + sx * rx, y0, tc[2] + sz * rz], [tc[0] + sx * rx, y1, tc[2] + sz * rz], 0.22, 8, steel);
        }
        for y in [y1, (y0 + y1) * 0.5] {
            for (a, b2) in [((-1.0f32, -1.0f32), (1.0f32, -1.0f32)), ((1.0, -1.0), (1.0, 1.0)), ((1.0, 1.0), (-1.0, 1.0)), ((-1.0, 1.0), (-1.0, -1.0))] {
                cyl(v, [tc[0] + a.0 * rx, y, tc[2] + a.1 * rz], [tc[0] + b2.0 * rx, y, tc[2] + b2.1 * rz], 0.18, 8, steel);
            }
        }
    }
    mirror(|s| {
        if let Some(a) = c.arm(s) {
            let (ac, ah) = (a.c(), a.h());
            let v = o.slot(if s < 0.0 { BodySlot::LeftArm } else { BodySlot::RightArm });
            Rb::new([ac[0], a.lo[1] + ah[1] * 0.55, ac[2]], [ah[0] + 0.5, ah[1] * 0.48, ah[2] + 0.5]).r(0.4).col(v, yellow);
            // a hydraulic ram along the outside of the arm
            let rx = ac[0] + s * (ah[0] + 0.9);
            cyl(v, [rx, a.lo[1] + ah[1] * 0.3, ac[2]], [rx, a.hi[1] - 1.0, ac[2]], 0.5, 10, GRAPHITE);
            cyl(v, [rx, a.lo[1] + ah[1] * 0.9, ac[2]], [rx, a.hi[1] - 0.2, ac[2]], 0.3, 10, steel);
            if s > 0.0 {
                // a bucket on the right forearm, with teeth
                Rb::new([ac[0] + 0.4, a.lo[1] - 0.2, ac[2] - 1.0], [ah[0] + 1.2, 1.1, ah[2] + 1.6]).r(0.5).taper(1.0, 0.8).col(v, yellow);
                for k in -1..=1 {
                    Rb::new([ac[0] + 0.4 + k as f32 * 1.3, a.lo[1] - 1.3, ac[2] - 2.8], [0.3, 0.6, 0.5]).r(0.1).taper(0.4, 0.4).col(v, steel);
                }
            }
        }
        if let Some(l) = c.leg(s) {
            let (lc, lh) = (l.c(), l.h());
            let v = o.slot(if s < 0.0 { BodySlot::LeftLeg } else { BodySlot::RightLeg });
            for seg in [2usize, 1] {
                let (y0, y1) = seg_range(c, seg);
                Rb::new([lc[0], (y0 + y1) * 0.5, lc[2]], [lh[0] + 0.5, (y1 - y0) * 0.5 - 0.3, lh[2] + 0.5]).r(0.4).col(v, yellow);
            }
            let (k0, k1) = seg_range(c, 2);
            cyl(v, [lc[0] + s * (lh[0] + 0.8), k0 + 0.5, l.lo[2] - 0.6], [lc[0] + s * (lh[0] + 0.8), k1 - 0.5, l.lo[2] - 0.6], 0.4, 10, GRAPHITE); // a ram on the thigh
            let (f0, f1) = seg_range(c, 0);
            // tracked feet: wide dark pads with tread bands
            Rb::new([lc[0], (f0 + f1) * 0.5, lc[2] - 0.4], [lh[0] + 0.8, (f1 - f0) * 0.5 - 0.05, lh[2] + 1.6]).r(0.3).n(10).paint(v, &|_, i, _| {
                if i % 2 == 0 {
                    [0.10, 0.10, 0.11]
                } else {
                    GRAPHITE
                }
            });
        }
    });
    if let Some(h) = c.head {
        let (hc, hh) = (h.c(), h.h());
        let v = o.slot(BodySlot::Head);
        Rb::new([hc[0], hc[1] - 0.2, hc[2]], [hh[0] + 0.3, hh[1] * 0.85, hh[2] + 0.3]).r(0.5).col(v, yellow); // a hard-hat head
                                                                                                              // the roll cage over the cab
        let (rx, rz, y0, y1) = (hh[0] + 0.5, hh[2] + 0.5, hc[1], h.hi[1] + 2.2);
        for (sx, sz) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            cyl(v, [hc[0] + sx * rx, y0, hc[2] + sz * rz], [hc[0] + sx * rx, y1, hc[2] + sz * rz], 0.2, 8, steel);
        }
        for (a, b2) in [((-1.0f32, -1.0f32), (1.0f32, -1.0f32)), ((1.0, 1.0), (-1.0, 1.0)), ((-1.0, -1.0), (-1.0, 1.0)), ((1.0, -1.0), (1.0, 1.0))] {
            cyl(v, [hc[0] + a.0 * rx, y1, hc[2] + a.1 * rz], [hc[0] + b2.0 * rx, y1, hc[2] + b2.1 * rz], 0.2, 8, steel);
        }
        ell(v, [hc[0], y1 + 0.1, hc[2]], [0.9, 0.9, 0.9], [0.0; 3], true, glow(amber));
        // the amber beacon
    }
}

/// Shadow: art deco.
fn shadow(c: &KitCtx, o: &mut Pieces) {
    let t = c.torso;
    let (tc, th) = (t.c(), t.h());
    let (black, violet, gold) = (STEALTH, [0.50, 0.25, 0.70], [0.88, 0.72, 0.30]);
    {
        let v = o.slot(BodySlot::Torso);
        Rb::new([tc[0], tc[1] + th[1] * 0.1, t.lo[2] - 0.1], [th[0] * 0.98, th[1] * 0.78, 1.3]).r(0.7).taper(0.88, 1.0).col(v, black); // a black lacquer chest
        Rb::new([tc[0], tc[1] - th[1] * 0.25, t.lo[2] - 0.9], [th[0] * 0.6, 0.12, 0.4]).r(0.05).col(v, gold); // one thin gold line under the chevrons
        Rb::new([tc[0] - th[0] * 0.3, tc[1] + th[1] * 0.45, t.lo[2] - 1.0], [th[0] * 0.38, 0.28, 0.3]).r(0.1).rot(0.0, 0.0, -0.45).col(v, violet);
        Rb::new([tc[0] + th[0] * 0.3, tc[1] + th[1] * 0.45, t.lo[2] - 1.0], [th[0] * 0.38, 0.28, 0.3]).r(0.1).rot(0.0, 0.0, 0.45).col(v, violet);
        mirror(|s| {
            // ziggurat shoulders: three steps going up and in
            for (k, (hx, hy, col)) in [(2.6f32, 0.7f32, black), (2.0, 0.7, violet), (1.4, 0.7, black)].iter().enumerate() {
                Rb::new([tc[0] + s * (th[0] + 1.4 + 0.3 * k as f32), t.hi[1] - 1.2 + k as f32 * 0.95, tc[2]], [*hx, *hy, 3.2 - 0.5 * k as f32])
                    .r(0.15)
                    .col(v, *col);
            }
        });
    }
    {
        // the tail: two blades canted outward, as a stealth aircraft's are
        let v = o.loose(BodySlot::Torso);
        mirror(|s| {
            Rb::new([tc[0] + s * (th[0] * 0.45 + 1.0), t.hi[1] + 2.0, t.hi[2] + 0.8], [0.28, 2.9, 1.5])
                .r(0.2)
                .taper(0.5, 0.45)
                .rot(0.0, 0.25, s * -0.62)
                .col(v, black);
            Rb::new([tc[0] + s * (th[0] * 0.45 + 2.55), t.hi[1] + 4.2, t.hi[2] + 1.35], [0.32, 0.14, 0.95]).r(0.05).rot(0.0, 0.25, s * -0.62).col(v, gold);
        });
    }
    mirror(|s| {
        if let Some(a) = c.arm(s) {
            let (ac, ah) = (a.c(), a.h());
            let v = o.slot(if s < 0.0 { BodySlot::LeftArm } else { BodySlot::RightArm });
            Rb::new([ac[0], ac[1], ac[2]], [ah[0] + 0.35, ah[1] * 0.97, ah[2] + 0.35]).r(0.7).col(v, black);
            Rb::new([ac[0], a.lo[1] + ah[1] * 0.5, ac[2]], [ah[0] + 0.5, 0.14, ah[2] + 0.5]).r(0.05).col(v, gold);
            // one thin gold ring
        }
        if let Some(l) = c.leg(s) {
            let (lc, lh) = (l.c(), l.h());
            let v = o.slot(if s < 0.0 { BodySlot::LeftLeg } else { BodySlot::RightLeg });
            for seg in [2usize, 1] {
                let (y0, y1) = seg_range(c, seg);
                Rb::new([lc[0], (y0 + y1) * 0.5, lc[2]], [lh[0] + 0.4, (y1 - y0) * 0.5 - 0.3, lh[2] + 0.4]).r(0.7).taper(0.85, 0.85).col(v, black);
                Rb::new([lc[0], (y0 + y1) * 0.5, l.lo[2] - 0.3], [0.12, (y1 - y0) * 0.4, 0.25]).r(0.05).col(v, violet);
                // a violet stripe
            }
            let (f0, f1) = seg_range(c, 0);
            Rb::new([lc[0], (f0 + f1) * 0.5, lc[2] - 0.5], [lh[0] + 0.45, (f1 - f0) * 0.5 - 0.05, lh[2] + 1.2]).r(0.5).col(v, violet);
            // spats
        }
    });
    if let Some(h) = c.head {
        with_edges(edges_on("shadow", BodySlot::Head), || {
            let (hc, hh) = (h.c(), h.h());
            let v = o.slot(BodySlot::Head);
            Rb::new([hc[0], hc[1], hc[2]], [hh[0] + 0.4, hh[1] + 0.3, hh[2] + 0.4]).r(0.8).col(v, black);
            Rb::new([hc[0], hc[1] + 0.1, h.lo[2] - 0.5], [hh[0] * 0.85, 0.4, 0.3]).r(0.1).col(v, glow(violet)); // a violet visor band
                                                                                                                // a tiered crown
            for (k, (hx, col)) in [(1.0f32, gold), (0.75, violet), (0.5, gold)].iter().enumerate() {
                Rb::new([hc[0], hc[1] + hh[1] + 0.7 + k as f32 * 0.9, hc[2]], [(hh[0] + 0.2) * hx, 0.4, (hh[2] + 0.2) * hx]).r(0.15).col(v, *col);
            }
        });
    }
}

/// Gridwork: the wall of a holodeck. Glossy black with a glowing amber grid, and long sleek lines.
fn gridwork(c: &KitCtx, o: &mut Pieces) {
    let t = c.torso;
    let (tc, th) = (t.c(), t.h());
    let (black, amber, red) = ([0.03, 0.03, 0.04], [1.0, 0.62, 0.08], [0.85, 0.25, 0.25]);
    let grid = move |_: usize, i: usize, j: usize| if i.is_multiple_of(4) || j.is_multiple_of(4) { glow(amber) } else { black };
    {
        let v = o.slot(BodySlot::Torso);
        Rb::new([tc[0], tc[1] + th[1] * 0.12, t.lo[2] - 0.1], [th[0] * 1.0, th[1] * 0.8, 1.3]).r(1.0).n(12).paint(v, &grid);
        Rb::new([tc[0], tc[1] - th[1] * 0.62, t.lo[2] - 0.1], [th[0] * 0.9, th[1] * 0.2, 1.1]).r(0.8).col(v, red);
        mirror(|s| {
            ell(v, [tc[0] + s * (th[0] + 1.4), t.hi[1] - 0.8, tc[2]], [2.6, 2.6, 3.0], [0.0; 3], false, black); // smooth round shoulders
            Rb::new([tc[0] + s * (th[0] + 1.4), t.hi[1] - 0.8, tc[2]], [2.75, 0.12, 3.15]).r(0.05).col(v, glow(amber)); // with an amber ring
                                                                                                                        // long swept blades down the back, off the grid
            Rb::new([tc[0] + s * (th[0] * 0.85), tc[1] - th[1] * 0.1, t.hi[2] + 1.3], [0.35, th[1] * 0.9, 1.0]).r(0.3).taper(0.5, 1.0).col(v, black);
            Rb::new([tc[0] + s * (th[0] * 0.85), tc[1] - th[1] * 0.1, t.hi[2] + 2.35], [0.12, th[1] * 0.85, 0.1]).r(0.05).col(v, glow(amber));
        });
    }
    mirror(|s| {
        if let Some(a) = c.arm(s) {
            let (ac, ah) = (a.c(), a.h());
            let v = o.slot(if s < 0.0 { BodySlot::LeftArm } else { BodySlot::RightArm });
            Rb::new([ac[0], ac[1], ac[2]], [ah[0] + 0.3, ah[1] * 0.97, ah[2] + 0.3]).r(0.9).n(8).paint(v, &grid);
            Rb::new([ac[0] + s * (ah[0] + 0.4), ac[1], ac[2]], [0.1, ah[1] * 0.9, 0.1]).r(0.05).col(v, glow(red));
            // a long red line
        }
        if let Some(l) = c.leg(s) {
            let (lc, lh) = (l.c(), l.h());
            let v = o.slot(if s < 0.0 { BodySlot::LeftLeg } else { BodySlot::RightLeg });
            for seg in [2usize, 1] {
                let (y0, y1) = seg_range(c, seg);
                Rb::new([lc[0], (y0 + y1) * 0.5, lc[2]], [lh[0] + 0.3, (y1 - y0) * 0.5 - 0.3, lh[2] + 0.3]).r(0.9).n(8).paint(v, &grid);
                Rb::new([lc[0] + s * (lh[0] + 0.4), (y0 + y1) * 0.5, lc[2]], [0.1, (y1 - y0) * 0.45, 0.1]).r(0.05).col(v, glow(red));
            }
            let (f0, f1) = seg_range(c, 0);
            Rb::new([lc[0], (f0 + f1) * 0.5, lc[2] - 0.5], [lh[0] + 0.4, (f1 - f0) * 0.5 - 0.05, lh[2] + 1.2]).r(0.7).col(v, black);
        }
    });
    if let Some(h) = c.head {
        let (hc, hh) = (h.c(), h.h());
        let v = o.slot(BodySlot::Head);
        Rb::new([hc[0], hc[1], hc[2]], [hh[0] + 0.35, hh[1] + 0.3, hh[2] + 0.35]).r(1.2).col(v, black);
        Rb::new([hc[0], hc[1] + 0.1, h.lo[2] - 0.5], [hh[0] * 0.9, 0.35, 0.25]).r(0.1).col(v, glow(red)); // a thin red visor line
        Rb::new([hc[0], hc[1] + hh[1] + 0.5, hc[2]], [0.15, 0.1, hh[2] + 0.2]).r(0.05).col(v, glow(amber));
    }
}

/// Heartwood: elves and ents. Ridged bark plates, a moss and lichen back, branch bracers with leaf cuffs, root-splayed feet, a leaf crest.
fn heartwood(c: &KitCtx, o: &mut Pieces) {
    let t = c.torso;
    let (tc, th) = (t.c(), t.h());
    let (bark, dark_bark, moss, leaf, blossom) = ([0.36, 0.24, 0.14], [0.22, 0.14, 0.08], [0.35, 0.52, 0.22], [0.30, 0.62, 0.28], [0.95, 0.90, 0.75]);
    let amber = [1.0, 0.65, 0.15];
    // ridged bark: vertical grooves in a darker tone
    let ridged = move |_: usize, i: usize, _j: usize| if i.is_multiple_of(3) { dark_bark } else { bark };
    {
        let v = o.slot(BodySlot::Torso);
        Rb::new([tc[0], tc[1] + th[1] * 0.1, t.lo[2] - 0.1], [th[0] * 1.0, th[1] * 0.8, 1.4]).r(0.8).n(9).paint(v, &ridged);
        // a living knot in the chest, ringed in moss, glowing softly
        ell(v, [tc[0], tc[1] + th[1] * 0.1, t.lo[2] - 1.4], [1.1, 1.3, 0.6], [0.0; 3], false, dark_bark);
        ell(v, [tc[0], tc[1] + th[1] * 0.1, t.lo[2] - 1.85], [0.55, 0.7, 0.25], [0.0; 3], false, glow(amber));
        mirror(|s| {
            // shoulders: bark pauldrons with a leaf fan sprouting upward
            Rb::new([tc[0] + s * (th[0] + 1.3), t.hi[1] - 0.9, tc[2]], [2.2, 1.1, 2.8]).r(0.7).n(5).paint(v, &ridged);
            for k in 0..3 {
                let a = (k as f32 - 1.0) * 0.55;
                ell(v, [tc[0] + s * (th[0] + 1.3 + a * 1.2), t.hi[1] + 0.9, tc[2] + (k as f32 - 1.0) * 1.1], [0.55, 1.5, 0.3], [0.0, 0.0, -a * s], false, leaf);
            }
        });
        // the back: a bed of moss with ferns, and a few pale blossoms
        Rb::new([tc[0], tc[1] + th[1] * 0.05, t.hi[2] + 0.7], [th[0] * 0.92, th[1] * 0.85, 1.2]).r(0.9).n(6).col(v, moss);
        // (ferns sit to either side of the middle line: the sight corridor above the centre of the back stays clear)
        for k in [-2i32, -1, 1, 2] {
            ell(v, [tc[0] + k as f32 * th[0] * 0.42, t.hi[1] + 0.3, t.hi[2] + 1.0], [0.6, 1.3, 0.3], [0.0, 0.0, k as f32 * 0.25], true, leaf);
        }

        for (k, (dx, dy)) in [(-0.5f32, 0.2f32), (0.3, -0.3), (0.6, 0.4)].iter().enumerate() {
            let _ = k;
            ell(v, [tc[0] + dx * th[0], tc[1] + dy * th[1], t.hi[2] + 2.0], [0.35, 0.35, 0.3], [0.0; 3], true, blossom);
        }
    }
    {
        // the crown of the tree: from each shoulder a branch sweeps up and out and forks, a cluster of leaves at every tip, and vines hang from it
        let v = o.loose(BodySlot::Torso);
        mirror(|s| {
            let root = [tc[0] + s * (th[0] + 1.3), t.hi[1] - 0.6, tc[2]];
            let fork = [root[0] + s * 2.4, root[1] + 2.4, tc[2] - 0.3];
            let tip_a = [fork[0] + s * 2.2, fork[1] + 1.6, tc[2] - 1.2];
            let tip_b = [fork[0] + s * 0.9, fork[1] + 2.6, tc[2] + 1.0];
            for (a, b, r) in [(root, fork, 0.5f32), (fork, tip_a, 0.3), (fork, tip_b, 0.28)] {
                cyl(v, a, b, r, 7, dark_bark);
            }
            for (tip, n) in [(tip_a, 4usize), (tip_b, 3)] {
                for k in 0..n {
                    let a = k as f32 / n as f32 * std::f32::consts::TAU;
                    ell(
                        v,
                        [tip[0] + a.dcos() * 1.3, tip[1] + 0.2 + (k % 2) as f32 * 0.6, tip[2] + a.dsin() * 1.3],
                        [1.0, 1.3, 0.6],
                        [0.0, a, -a.dcos() * 0.6],
                        true,
                        leaf,
                    );
                }
            }
            // vines: hanging from the fork and the shoulder, a few links each, swaying a little, with a leaf on every other link
            for (top, hang, sway) in [(fork, 7.0f32, 0.5f32), (root, 6.0, -0.4)] {
                let links = 4;
                let mut p = [top[0], top[1] - 0.2, top[2] + 1.0];
                for i in 0..links {
                    let n = [
                        top[0] + s * (0.2 + 0.15 * i as f32),
                        top[1] - hang * (i + 1) as f32 / links as f32,
                        top[2] + 1.0 + sway * ((i + 1) as f32 * 1.6).dsin(),
                    ];
                    cyl(v, p, n, 0.12, 5, dark_bark);
                    if i == 3 {
                        ell(v, n, [0.3, 0.5, 0.18], [0.0, 0.0, 0.5 * s], true, leaf);
                    }
                    p = n;
                }
            }
        });
    }
    mirror(|s| {
        if let Some(a) = c.arm(s) {
            let (ac, ah) = (a.c(), a.h());
            let v = o.slot(if s < 0.0 { BodySlot::LeftArm } else { BodySlot::RightArm });
            // a branch bracer: a bark sleeve, a twig crossing it, and a leaf cuff at the wrist
            Rb::new([ac[0], ac[1] + ah[1] * 0.1, ac[2]], [ah[0] + 0.4, ah[1] * 0.8, ah[2] + 0.4]).r(0.7).n(5).paint(v, &ridged);
            Rb::new([ac[0] + s * (ah[0] + 0.5), ac[1] + ah[1] * 0.2, ac[2]], [0.18, ah[1] * 0.7, 0.18]).r(0.1).rot(0.0, 0.0, s * 0.12).col(v, dark_bark);
            for k in 0..3 {
                ell(
                    v,
                    [ac[0] + (k as f32 - 1.0) * 0.55, a.lo[1] + 0.4, ac[2] - ah[2] * 0.6],
                    [0.35, 0.9, 0.25],
                    [0.0, 0.0, (k as f32 - 1.0) * 0.5],
                    false,
                    leaf,
                );
            }
        }
        if let Some(l) = c.leg(s) {
            let (lc, lh) = (l.c(), l.h());
            let v = o.slot(if s < 0.0 { BodySlot::LeftLeg } else { BodySlot::RightLeg });
            for seg in [2usize, 1] {
                let (y0, y1) = seg_range(c, seg);
                Rb::new([lc[0], (y0 + y1) * 0.5, lc[2]], [lh[0] + 0.4, (y1 - y0) * 0.5 - 0.3, lh[2] + 0.4]).r(0.7).n(5).taper(0.9, 0.9).paint(v, &ridged);
            }
            // moss at the knee, inside the shin segment
            let (k0, k1) = seg_range(c, 1);
            Rb::new([lc[0], k0 + (k1 - k0) * 0.85, lc[2] - 0.3], [lh[0] + 0.5, 0.35, lh[2] + 0.6]).r(0.3).col(v, moss);
            // the foot: roots splaying out in front and to the sides, all inside the foot segment
            let (f0, f1) = seg_range(c, 0);
            let fy = (f0 + f1) * 0.5;
            Rb::new([lc[0], fy, lc[2] - 0.3], [lh[0] + 0.5, (f1 - f0) * 0.5 - 0.05, lh[2] + 0.8]).r(0.6).col(v, dark_bark);
            for (k, yaw) in [-0.7f32, 0.0, 0.7].iter().enumerate() {
                let _ = k;
                Rb::new([lc[0] + yaw.dsin() * (lh[0] + 1.2), f0 + 0.3, l.lo[2] - 1.4 - yaw.dcos() * 0.4], [0.35, 0.25, 1.3])
                    .r(0.2)
                    .rot(*yaw, 0.0, 0.0)
                    .taper(0.6, 0.5)
                    .col(v, bark);
            }
        }
    });
    if let Some(h) = c.head {
        let (hc, hh) = (h.c(), h.h());
        let v = o.slot(BodySlot::Head);
        Rb::new([hc[0], hc[1], hc[2]], [hh[0] + 0.4, hh[1] + 0.3, hh[2] + 0.4]).r(0.9).n(5).paint(v, &ridged);
        // two warm amber eyes under a brow ridge
        mirror(|s| {
            ell(v, [hc[0] + s * hh[0] * 0.45, hc[1] + 0.2, h.lo[2] - 0.5], [0.4, 0.28, 0.2], [0.0; 3], false, glow(amber));
            Rb::new([hc[0] + s * hh[0] * 0.45, hc[1] + 0.8, h.lo[2] - 0.5], [0.55, 0.12, 0.2]).r(0.05).col(v, dark_bark);
        });
        // a leaf crest: a low fan of leaves swept back and out over the head (kept under a metre above it: it must not stand in the line of sight)
        for k in -2..=2 {
            let a = k as f32 * 0.5;
            ell(v, [hc[0] + k as f32 * 0.95, hc[1] + hh[1] + 0.35, hc[2] + 0.9], [0.5, 0.6, 0.9], [0.0, 0.0, -a], false, if k % 2 == 0 { leaf } else { moss });
        }
        ell(v, [hc[0], hc[1] + hh[1] + 0.25, h.lo[2] - 0.2], [0.3, 0.3, 0.25], [0.0, -0.5, 0.0], false, blossom);
    }
}

/// Fit a kit to a laid-out bot and return the pieces. `parts` is each part's cell list in bot-local metres is NOT needed here: the caller passes the
/// bounds it already measured.
pub fn build_pieces(kit: &KitDef, ctx: &KitCtx) -> Pieces {
    let mut p = Pieces::default();
    with_edges(edges_of(kit.id), || (kit.build)(ctx, &mut p));
    p.finish();
    p
}

/// Append a kit's pieces to the part meshes (each slot's vertices go on the end of that slot's mesh, so they ride the same animation).
pub fn apply(parts: &mut [PartMesh], kit: &KitDef, ctx: &KitCtx) {
    let p = build_pieces(kit, ctx);
    for m in parts.iter_mut() {
        let extra = p.of(m.slot);
        m.verts.extend_from_slice(extra);
    }
}

/// Shrink-wrap a kit onto the part's real cubes. A kit is fitted to a part's bounding box, which would make every shape a block; so each kit vertex (from
/// `start` on) that stands further than `reach` metres from the nearest cube centre is pulled toward that cube until it is `reach` away. The shell stays one
/// whole, smooth surface (nothing is cut), and its outline becomes the cubes' own: a star's tips stay tips, a ring stays a ring, and the kit conforms to the
/// layout to the extent `reach` allows (a bit over one cube: the kit stands a little proud of the voxels). `cells` are the part's cubes in the bot's lattice,
/// `ymin` the lattice row of the lowest cube.
pub fn conform_to_cells(verts: &mut [Vertex], start: usize, cells: &std::collections::HashSet<[i32; 3]>, ymin: i32, reach: f32) {
    if start >= verts.len() || cells.is_empty() {
        return;
    }
    let centre = |c: &[i32; 3]| -> V3 { [c[0] as f32 * HEX_FLAT, (c[1] - ymin) as f32 * HEX_FLAT + HEX_FLAT * 0.5, c[2] as f32 * HEX_FLAT] };
    let all: Vec<V3> = cells.iter().map(centre).collect();
    for v in verts[start..].iter_mut() {
        let p = v.pos;
        let lc = [(p[0] / HEX_FLAT).round() as i32, ((p[1] - HEX_FLAT * 0.5) / HEX_FLAT).round() as i32 + ymin, (p[2] / HEX_FLAT).round() as i32];
        // the nearest cube: look in the neighbourhood first (nearly always enough), then everywhere
        let mut best: Option<(f32, V3)> = None;
        'search: for r in [1i32, 3] {
            for dx in -r..=r {
                for dy in -r..=r {
                    for dz in -r..=r {
                        let c = [lc[0] + dx, lc[1] + dy, lc[2] + dz];
                        if cells.contains(&c) {
                            let q = centre(&c);
                            let d = len(sub(p, q));
                            if best.is_none_or(|(b, _)| d < b) {
                                best = Some((d, q));
                            }
                        }
                    }
                }
            }
            if best.is_some() {
                break 'search;
            }
        }
        if best.is_none() {
            for q in &all {
                let d = len(sub(p, *q));
                if best.is_none_or(|(b, _)| d < b) {
                    best = Some((d, *q));
                }
            }
        }
        if let Some((d, q)) = best {
            if d > reach {
                v.pos = add(q, mul(sub(p, q), reach / d));
            }
        }
    }
    // a flat plane whose corners moved is lit as the plane it is now
    let from = start + (3 - start % 3) % 3;
    for t in verts[from..].as_chunks_mut::<3>().0 {
        if t[0].normal == t[1].normal && t[1].normal == t[2].normal {
            let g = cross(sub(t[1].pos, t[0].pos), sub(t[2].pos, t[0].pos));
            if len(g) > 1e-6 {
                let n = if dot(g, t[0].normal) >= 0.0 { norm(g) } else { mul(norm(g), -1.0) };
                for v in t {
                    v.normal = n;
                }
            }
        }
    }
}

/// Bounds of a set of cube cells in bot-local metres (a cell's cube spans its centre plus or minus half a cell).
pub fn bounds_of(cells: &[[i32; 3]], ymin: i32) -> Option<Bounds> {
    let first = cells.first()?;
    let pos = |c: &[i32; 3]| [c[0] as f32 * HEX_FLAT, (c[1] - ymin) as f32 * HEX_FLAT + HEX_FLAT * 0.5, c[2] as f32 * HEX_FLAT];
    let (mut lo, mut hi) = (pos(first), pos(first));
    for c in cells {
        let p = pos(c);
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    let h = HEX_FLAT * 0.5;
    Some(Bounds { lo: sub(lo, [h; 3]), hi: add(hi, [h; 3]) })
}

#[cfg(test)]
mod tests {

    #[test]
    fn each_maker_cuts_its_plates_at_its_own_angles() {
        // the angles (whole degrees from the face, up to a right angle) between a broad plate's face and every plane of it that leans along one axis
        let angles = |id: &str| {
            let mut v = Vec::new();
            with_edges(edges_of(id), || Rb::new([0.0; 3], [4.0, 6.0, 1.0]).r(0.8).col(&mut v, [1.0; 3]));
            let mut out: Vec<i32> = v
                .iter()
                .filter(|p| p.normal[0].abs() < 1e-3 || p.normal[1].abs() < 1e-3)
                .map(|p| p.normal[2].abs().min(1.0).acos().to_degrees().round() as i32)
                .collect();
            out.sort_unstable();
            out.dedup();
            out
        };
        assert_eq!(angles("prime"), [0, 90]);
        assert_eq!(angles("shadow"), [12, 24, 90]);
        assert_eq!(angles("velocity"), [30, 60, 90]);
        assert_eq!(angles("aegis"), [0, 45, 90]);
        assert_eq!(angles("farsight"), [0, 18, 36, 90]);
        assert_eq!(angles("gridwork"), [0, 45, 90]);
        // bark is not machined: its light rolls round the corners
        let mut v = Vec::new();
        with_edges(edges_of("heartwood"), || Rb::new([0.0; 3], [4.0, 6.0, 1.0]).r(0.8).col(&mut v, [1.0; 3]));
        assert!(v.as_chunks::<3>().0.iter().any(|t| t[0].normal != t[1].normal));
    }

    #[test]
    fn velocity_and_shadow_keep_their_rounded_heads_on_angled_bodies() {
        for id in ["velocity", "shadow"] {
            let mut p = Pieces::default();
            let k = by_id(id).unwrap();
            with_edges(edges_of(id), || (k.build)(&ctx(), &mut p));
            let round = |s: BodySlot| p.of(s).as_chunks::<3>().0.iter().filter(|t| t[0].normal != t[1].normal).count();
            assert!(round(BodySlot::Head) > 100, "{id}: a rounded helmet");
            assert_eq!(round(BodySlot::LeftArm), 0, "{id}: flat planes on the arm");
        }
    }

    #[test]
    fn a_cut_box_is_a_closed_shell() {
        for id in ["prime", "shadow", "velocity", "aegis", "farsight", "gridwork"] {
            for half in [[4.0f32, 6.0, 1.0], [1.12, 1.12, 1.12], [3.0, 0.2, 3.0]] {
                let mut v = Vec::new();
                with_edges(edges_of(id), || Rb::new([1.0, 2.0, 3.0], half).r(0.5).taper(0.8, 0.9).col(&mut v, [1.0; 3]));
                // in a closed shell the planes' areas, as vectors, cancel out
                let sum = v.as_chunks::<3>().0.iter().fold([0.0; 3], |a, t| {
                    let g = cross(sub(t[1].pos, t[0].pos), sub(t[2].pos, t[0].pos));
                    add(a, g)
                });
                assert!(len(sum) < 0.02, "{id} {half:?}: {sum:?}");
            }
        }
    }

    #[test]
    fn a_kit_set_reads_back_from_its_text() {
        let k = KitSet::parse("torso=aegis,head=velocity,arms=prime@3");
        assert_eq!(KitSet::parse(&k.to_text()), k);
        assert_eq!(KitSet::parse(&KitSet::default().to_text()), KitSet::default());
    }

    use super::*;

    #[test]
    fn every_kit_declares_the_channels_it_paints_and_they_are_its_main_colours() {
        for k in kits() {
            // every declared channel is one of the colours that cover most of the standard bot, so paint shows where it is put
            let main = kit_channels(&k, &ctx());
            for c in k.palette.iter().flatten() {
                assert!(main.iter().take(5).any(|m| m == c), "{}: {c:?} is not one of the kit's main colours {main:?}", k.id);
            }
            assert!(k.palette[0].is_some() && k.palette[1].is_some(), "{}: at least two channels", k.id);
        }
    }

    /// A plausible stock bot: a torso 6 x 8 x 4 m, a head, arms and legs, and joints at 2, 6 and 12 m.
    fn ctx() -> KitCtx {
        let b = |lo: V3, hi: V3| Some(Bounds { lo, hi });
        KitCtx {
            torso: Bounds { lo: [-6.0, 12.0, -3.0], hi: [6.0, 22.0, 3.0] },
            head: b([-2.0, 22.0, -2.0], [2.0, 26.0, 2.0]),
            larm: b([-10.0, 12.0, -1.5], [-8.0, 22.0, 1.5]),
            rarm: b([8.0, 12.0, -1.5], [10.0, 22.0, 1.5]),
            lleg: b([-5.0, 0.0, -2.0], [-2.0, 12.0, 2.0]),
            rleg: b([2.0, 0.0, -2.0], [5.0, 12.0, 2.0]),
            pack: None,
            ankle: 2.0,
            knee: 6.0,
            hip: 12.0,
        }
    }

    /// The chase camera sits behind the bot and above, and the crosshair line runs over the middle of its back. (The user, 2026-12-04: Heartwood's branches
    /// and Keeneye's dome must not make the player miss shots.) Nothing of these two kits may stand in a corridor 1.6 m either side of the middle line,
    /// above the torso's top and behind the face of the head, apart from what hugs the head.
    #[test]
    fn heartwood_and_keeneye_leave_the_line_of_sight_clear() {
        let c = ctx();
        let head = c.head.unwrap();
        for id in ["heartwood", "keeneye"] {
            let kit = by_id(id).unwrap();
            let pieces = build_pieces(&kit, &c);
            for slot in [BodySlot::Torso, BodySlot::Head, BodySlot::Backpack] {
                for v in pieces.of(slot) {
                    let [x, y, z] = v.pos;
                    let near_head = (x - head.c()[0]).abs() < head.h()[0] + 0.8 && (z - head.c()[2]).abs() < head.h()[2] + 0.9 && y < head.hi[1] + 1.0;
                    let in_corridor = (x - c.torso.c()[0]).abs() < 1.6 && y > c.torso.hi[1] + 0.4 && z > head.lo[2];
                    assert!(!in_corridor || near_head, "{id} {slot:?}: a piece stands in the line of sight at {:?}", v.pos);
                }
            }
        }
    }

    #[test]
    fn heartwood_has_branches_and_leaves_up_high_and_vines_hanging() {
        let c = ctx();
        let v = build_pieces(&by_id("heartwood").unwrap(), &c);
        let torso = v.of(BodySlot::Torso);
        let top = torso.iter().map(|p| p.pos[1]).fold(f32::MIN, f32::max);
        assert!(top > c.torso.hi[1] + 3.5, "a crown stands well above the shoulders: {top}");
        let low = torso.iter().filter(|p| p.pos[1] < c.torso.hi[1] - 4.0 && p.pos[0].abs() > c.torso.h()[0] + 0.5).count();
        assert!(low > 0, "vines hang down the sides");
    }

    #[test]
    fn there_is_a_kit_for_each_of_the_eight_makers_and_lookup_works() {
        let ids: Vec<&str> = kits().iter().map(|k| k.id).collect();
        assert_eq!(ids, vec!["aegis", "farsight", "velocity", "keeneye", "prime", "shadow", "gridwork", "heartwood"]);
        assert!(by_id("PRIME").is_some() && by_id(" shadow ").is_some() && by_id("nope").is_none());
        let makers: std::collections::HashSet<_> = kits().iter().map(|k| k.maker).collect();
        assert_eq!(makers.len(), 8);
    }

    #[test]
    fn the_picker_cycles_through_every_kit_and_back_to_none() {
        let mut cur: Option<&'static str> = None;
        let mut seen = Vec::new();
        for _ in 0..kits().len() {
            cur = next_kit(cur);
            seen.push(cur.expect("a kit"));
        }
        assert_eq!(seen, kits().iter().map(|k| k.id).collect::<Vec<_>>());
        assert_eq!(next_kit(cur), None, "after the last kit, none again");
        assert_eq!(next_kit(Some("nonsense")), Some(kits()[0].id), "an unknown id starts over");
        assert_eq!(next_kit(Some(" HEARTWOOD ")), None);
    }

    #[test]
    fn kit_sets_parse_encode_cycle_and_mix_pieces_per_slot() {
        assert!(KitSet::parse("").is_bare() && KitSet::parse("nonsense").is_bare());
        let all = KitSet::parse(" Heartwood ");
        assert!(all.slots.iter().all(|s| *s == Some("heartwood")));
        assert_eq!(all.encode(), "heartwood");
        let mixed = KitSet::parse("torso=aegis,arms=velocity,head=heartwood,legs=bogus,wing=prime");
        assert_eq!(mixed.slots[0], Some("aegis"));
        assert_eq!((mixed.slots[1], mixed.slots[2]), (Some("velocity"), Some("velocity")));
        assert_eq!(mixed.slots[5], Some("heartwood"));
        assert_eq!((mixed.slots[3], mixed.slots[4], mixed.slots[6]), (None, None, None), "unknown kits and slots are ignored");
        assert_eq!(KitSet::parse(&mixed.encode()), mixed, "it round-trips");
        // cycling one slot leaves the others alone; cycling all follows the torso
        let mut s = mixed;
        s.cycle(Some(5));
        assert_eq!(s.slots[5], None, "heartwood is last, so one more step is none");
        assert_eq!(s.slots[0], Some("aegis"));
        s.cycle(None);
        assert!(s.slots.iter().all(|x| *x == Some("farsight")), "all slots to the kit after the torso's (aegis)");
        assert!(mixed.describe().contains("TORSO AEGIS") && mixed.describe().contains("HEAD HEARTWOOD"));
        assert_eq!(KitSet::default().describe(), "NO KIT");
    }

    #[test]
    fn a_mixed_set_puts_each_slots_pieces_from_its_own_kit_and_only_those() {
        let c = ctx();
        let mut parts: Vec<PartMesh> = [BodySlot::Torso, BodySlot::Head, BodySlot::LeftArm, BodySlot::RightArm, BodySlot::LeftLeg, BodySlot::RightLeg]
            .iter()
            .map(|s| PartMesh { slot: *s, verts: Vec::new(), joints: None })
            .collect();
        let set = KitSet::parse("torso=aegis,head=heartwood");
        apply_set(&mut parts, &set, &c);
        let aegis = build_pieces(&by_id("aegis").unwrap(), &c);
        let heart = build_pieces(&by_id("heartwood").unwrap(), &c);
        let of = |s: BodySlot| parts.iter().find(|m| m.slot == s).unwrap().verts.len();
        assert_eq!(of(BodySlot::Torso), aegis.of(BodySlot::Torso).len());
        assert_eq!(of(BodySlot::Head), heart.of(BodySlot::Head).len());
        assert_eq!(of(BodySlot::LeftArm) + of(BodySlot::RightLeg), 0, "slots without a kit stay bare");
    }

    #[test]
    fn every_kit_is_finite_whole_triangles_with_unit_normals_and_a_sane_size() {
        let c = ctx();
        for k in kits() {
            let p = build_pieces(&k, &c);
            assert!(p.total() > 300, "{} is nearly empty", k.id);
            assert!(p.total() < 40_000, "{} is {} vertices", k.id, p.total());
            for s in [
                BodySlot::Torso,
                BodySlot::Head,
                BodySlot::LeftArm,
                BodySlot::RightArm,
                BodySlot::LeftLeg,
                BodySlot::RightLeg,
                BodySlot::Backpack,
                BodySlot::Drone,
            ] {
                let v = p.of(s);
                assert_eq!(v.len() % 3, 0, "{} {:?}", k.id, s);
                for x in v {
                    assert!(x.pos.iter().chain(x.normal.iter()).chain(x.color.iter()).all(|f| f.is_finite()), "{} {:?}", k.id, s);
                    assert!((len(x.normal) - 1.0).abs() < 0.02, "{} {:?}: normal length {}", k.id, s, len(x.normal));
                }
            }
        }
    }

    #[test]
    fn triangles_wind_outward_so_back_face_culling_shows_every_piece() {
        // a closed convex piece: every triangle's geometric normal agrees with its vertex normals
        let mut v = Vec::new();
        Rb::new([0.0; 3], [2.0, 3.0, 1.5]).r(0.7).taper(0.8, 1.0).rot(0.4, 0.2, 0.1).col(&mut v, [1.0; 3]);
        ell(&mut v, [5.0, 0.0, 0.0], [1.0, 2.0, 1.0], [0.3, 0.0, 0.0], false, [1.0; 3]);
        cyl(&mut v, [0.0, 0.0, 5.0], [0.0, 3.0, 5.0], 0.5, 10, [1.0; 3]);
        for t in v.chunks(3) {
            let g = cross(sub(t[1].pos, t[0].pos), sub(t[2].pos, t[0].pos));
            if len(g) < 1e-6 {
                continue; // a degenerate sliver at a pole
            }
            let n = add(add(t[0].normal, t[1].normal), t[2].normal);
            assert!(dot(g, n) > 0.0, "a triangle faces inward");
        }
    }

    #[test]
    fn pieces_stay_on_the_slot_they_decorate_and_near_the_bot() {
        let c = ctx();
        for k in kits() {
            let p = build_pieces(&k, &c);
            for s in [BodySlot::Torso, BodySlot::Head, BodySlot::LeftArm, BodySlot::RightArm, BodySlot::LeftLeg, BodySlot::RightLeg] {
                for x in p.of(s) {
                    // nothing floats off into the distance: within 12 m of the bot's overall box
                    assert!(x.pos[0].abs() < 22.0 && x.pos[1] > -1.0 && x.pos[1] < 45.0 && x.pos[2].abs() < 16.0, "{} {:?} {:?}", k.id, s, x.pos);
                }
            }
            assert!(p.of(BodySlot::Backpack).is_empty() && p.of(BodySlot::Drone).is_empty(), "{}: nothing is bolted to slots the bot may not have", k.id);
        }
    }

    #[test]
    fn leg_pieces_never_straddle_a_joint_so_the_knees_can_bend() {
        // The renderer assigns each leg triangle to pelvis, thigh, shin or foot by its height. A piece wholly inside one segment bends rigidly with it,
        // so every leg triangle's three heights must fall in the same segment.
        let c = ctx();
        let seg = |y: f32| {
            if y >= c.hip {
                0
            } else if y >= c.knee {
                1
            } else if y >= c.ankle {
                2
            } else {
                3
            }
        };
        for k in kits() {
            let p = build_pieces(&k, &c);
            for s in [BodySlot::LeftLeg, BodySlot::RightLeg] {
                for t in p.of(s).chunks(3) {
                    let segs: Vec<i32> = t.iter().map(|v| seg(v.pos[1])).collect();
                    assert!(
                        segs.iter().all(|x| *x == segs[0]),
                        "{} {:?}: a triangle crosses a joint ({:?} at heights {:?})",
                        k.id,
                        s,
                        segs,
                        t.iter().map(|v| v.pos[1]).collect::<Vec<_>>()
                    );
                }
            }
        }
    }

    #[test]
    fn each_kit_carries_its_makers_colours() {
        let c = ctx();
        let has = |p: &Pieces, f: &dyn Fn(V3) -> bool| {
            [BodySlot::Torso, BodySlot::Head, BodySlot::LeftArm, BodySlot::RightArm, BodySlot::LeftLeg, BodySlot::RightLeg]
                .iter()
                .any(|s| p.of(*s).iter().any(|v| f(v.color)))
        };
        let near = |a: V3, b: V3| len(sub(a, b)) < 0.06;
        let glows = |c: V3| c[0].max(c[1]).max(c[2]) > 1.0;
        for k in kits() {
            let p = build_pieces(&k, &c);
            let ok = match k.id {
                "aegis" => has(&p, &|c| near(c, GOLD)) && has(&p, &|c| near(c, ROYAL)) && has(&p, &|c| near(c, STEEL)),
                "farsight" => has(&p, &|c| near(c, [0.33, 0.40, 0.22])) && has(&p, &|c| near(c, [0.66, 0.60, 0.42])) && has(&p, &glows), // camouflage greens and tans, a glowing lens
                "velocity" => has(&p, &|c| near(c, [0.95, 0.55, 0.15])) && has(&p, &|c| near(c, WHITE)) && has(&p, &glows),
                "keeneye" => has(&p, &|c| near(c, [0.95, 0.94, 0.88])) && has(&p, &|c| near(c, [0.80, 0.62, 0.25])) && has(&p, &glows),
                "prime" => has(&p, &|c| near(c, [0.95, 0.78, 0.10])) && has(&p, &|c| near(c, [0.08, 0.08, 0.09])) && has(&p, &glows), // yellow and black hazard, an amber beacon
                "shadow" => has(&p, &|c| near(c, [0.50, 0.25, 0.70])) && has(&p, &|c| near(c, [0.88, 0.72, 0.30])) && has(&p, &|c| near(c, STEALTH)),
                "gridwork" => has(&p, &|c| near(c, [0.03, 0.03, 0.04])) && has(&p, &glows),
                "heartwood" => has(&p, &|c| near(c, [0.36, 0.24, 0.14])) && has(&p, &|c| near(c, [0.30, 0.62, 0.28])) && has(&p, &glows), // bark, leaf green, amber eyes
                _ => false,
            };
            assert!(ok, "{} is missing its colours", k.id);
        }
    }

    #[test]
    fn kits_are_deterministic_and_adapt_to_a_bot_with_missing_parts() {
        let mut c = ctx();
        for k in kits() {
            assert_eq!(build_pieces(&k, &c).total(), build_pieces(&k, &c).total());
        }
        c.head = None;
        c.larm = None;
        c.rleg = None;
        for k in kits() {
            let p = build_pieces(&k, &c);
            assert!(
                p.of(BodySlot::Head).is_empty() && p.of(BodySlot::LeftArm).is_empty() && p.of(BodySlot::RightLeg).is_empty(),
                "{} decorates parts that are not there",
                k.id
            );
            assert!(!p.of(BodySlot::Torso).is_empty());
        }
    }

    #[test]
    fn the_camouflage_is_four_colour_digital_blotches_and_the_same_every_time() {
        let mut counts = std::collections::HashMap::new();
        for f in 0..6 {
            for i in 0..8 {
                for j in 0..8 {
                    let c = marpat(f, i, j, 1);
                    *counts.entry([(c[0] * 100.0) as i32, (c[1] * 100.0) as i32, (c[2] * 100.0) as i32]).or_insert(0) += 1;
                    assert_eq!(c, marpat(f, i, j, 1));
                }
            }
        }
        assert_eq!(counts.len(), 4, "black, brown, green, tan: {counts:?}");
        assert!(counts.values().all(|n| *n > 8), "every colour is really used: {counts:?}");
        assert_ne!(marpat(2, 3, 4, 1), marpat(2, 3, 4, 99).map(|x| x + 5.0), "different seeds differ");
    }

    #[test]
    fn bounds_of_cells_match_the_cube_lattice() {
        let b = bounds_of(&[[0, 0, 0], [2, 3, -1]], 0).unwrap();
        assert_eq!(b.lo, [-1.0, 0.0, -3.0]);
        assert_eq!(b.hi, [5.0, 8.0, 1.0]);
        assert!(bounds_of(&[], 0).is_none());
    }

    #[test]
    fn a_kit_is_shrink_wrapped_onto_the_cubes_it_is_fitted_to() {
        use std::collections::HashSet;
        // one cube at the lattice origin; a shell vertex 10 m away is pulled in to the reach, one already close is left alone
        let cells: HashSet<[i32; 3]> = [[0, 0, 0]].into_iter().collect();
        let mut v = vec![
            Vertex { pos: [10.0, 1.0, 0.0], normal: [1.0, 0.0, 0.0], color: [1.0; 3] },
            Vertex { pos: [1.5, 1.0, 0.0], normal: [1.0, 0.0, 0.0], color: [1.0; 3] },
        ];
        conform_to_cells(&mut v, 0, &cells, 0, 2.1);
        let centre = [0.0, HEX_FLAT * 0.5, 0.0];
        assert!((len(sub(v[0].pos, centre)) - 2.1).abs() < 1e-3, "pulled in: {:?}", v[0].pos);
        assert_eq!(v[1].pos, [1.5, 1.0, 0.0], "near enough: untouched");
        // an empty cube set leaves everything as it is
        let mut w = vec![Vertex { pos: [9.0, 9.0, 9.0], normal: [0.0; 3], color: [1.0; 3] }];
        conform_to_cells(&mut w, 0, &HashSet::new(), 0, 2.1);
        assert_eq!(w[0].pos, [9.0, 9.0, 9.0]);
    }

    #[test]
    fn a_kit_tier_is_written_after_an_at_sign_and_round_trips() {
        let s = KitSet::parse("aegis@3");
        assert_eq!((s.tier, s.slots[0]), (3, Some("aegis")));
        assert_eq!(s.encode(), "aegis@3");
        assert_eq!(KitSet::parse(&s.encode()), s);
        assert_eq!(s.describe(), "AEGIS LEGENDARY");
        let m = KitSet::parse("torso=prime,head=shadow@5");
        assert_eq!(m.tier, 5);
        assert_eq!(KitSet::parse(&m.encode()), m);
        assert_eq!(KitSet::parse("aegis").tier, 0, "no tier is the plain kit");
        assert_eq!(KitSet::parse("aegis@99").tier, crate::kit_tier::MAX_TIER, "past the Grand Championship's kit is that kit");
        let c = ctx();
        let mut plain: Vec<PartMesh> = vec![PartMesh { slot: BodySlot::Torso, verts: Vec::new(), joints: None }];
        let mut tiered = plain.clone();
        for (set, parts) in [("aegis", &mut plain), ("aegis@4", &mut tiered)] {
            let set = KitSet::parse(set);
            apply_set(parts, &set, &c);
            apply_tiers(parts, &set, &c, None);
        }
        assert!(tiered[0].verts.len() > plain[0].verts.len(), "a Mythic kit is the plain kit and more");
        assert_eq!(&tiered[0].verts[..plain[0].verts.len()], &plain[0].verts[..], "it adds to the kit, it does not replace it");
    }

    #[test]
    fn a_kit_has_up_to_three_channels_and_painting_swaps_only_those() {
        let c = ctx();
        for k in kits() {
            let ch = kit_channels(&k, &c);
            assert!(!ch.is_empty(), "{} has a main colour", k.id);
        }
        let aegis = by_id("aegis").unwrap();
        let ch = aegis.palette;
        assert!(ch[1].is_some() && ch[2].is_some());
        let mut parts: Vec<PartMesh> = [BodySlot::Torso, BodySlot::Head, BodySlot::LeftArm, BodySlot::RightArm, BodySlot::LeftLeg, BodySlot::RightLeg]
            .iter()
            .map(|s| PartMesh { slot: *s, verts: Vec::new(), joints: None })
            .collect();
        let set = KitSet::parse("aegis");
        apply_set(&mut parts, &set, &c);
        let before: Vec<Vec<[f32; 3]>> = parts.iter().map(|m| m.verts.iter().map(|v| v.color).collect()).collect();
        let red = [0.9, 0.1, 0.1];
        let (green, blue) = ([0.1, 0.8, 0.1], [0.1, 0.2, 0.9]);
        let start = vec![0; parts.len()];
        recolour(&mut parts, &start, &set, &c, [red, green, blue]);
        let mut changed = 0;
        for (m, b) in parts.iter().zip(&before) {
            for (v, old) in m.verts.iter().zip(b) {
                if v.color != *old {
                    changed += 1;
                    assert!([red, green, blue].contains(&v.color));
                    assert!(ch.contains(&Some(*old)), "only a channel colour was swapped");
                } else {
                    assert!(!ch.contains(&Some(*old)) || old[0] > 5.0, "every channel colour was swapped");
                }
            }
        }
        assert!(changed > 100, "the kit was repainted ({changed} vertices)");
        assert_eq!(parts[0].verts.len(), before[0].len(), "painting changes no geometry");
    }
}
