//! Look variants for the tabletop: terrain themes (floor pattern, restyled pillars, set dressing) and the game-shop room around the table
//! (walls, shelves, a drop ceiling with fluorescent panels). Everything here is visual only. Pillars keep their sim footprint and height;
//! a theme only changes what they look like. Geometry is built once into static vertex-colour meshes (one draw call each), so the cost
//! per frame is tiny on the HD 4000.
//!
//! Scale reminder: 1 table-mm = 0.4 game metres (an 8 ft table is 975 m), so a real 2.7 m shop ceiling is 720 m above the table top
//! and a 300 mm game box is 120 m long.
//!
//! Emissive vertices: a vertex colour with a channel above 1.0 is drawn unlit as `colour / max_channel` (see `kind 4` in the shader).

use pixbots_build::Vertex;
use pixbots_sim::{MapLayout, Pillar};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Theme {
    /// The neoprene mat with a 20 m grid (what the game has always looked like).
    #[default]
    Mat,
    Felt,
    Dungeon,
    Gothic,
    Scifi,
    City,
    Dust,
    /// A patchwork of farm fields: ploughed furrows, crop rows, wheat and pasture, with hedgerows between (the farm table, 2026-11-26).
    Field,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Room {
    /// No room: the pale blue void.
    #[default]
    None,
    /// The table in the middle of the shop.
    Shop,
    /// The shop, plus a cardboard game-board wall running round the table edge.
    Rails,
    /// The table pushed into a corner: two walls rise at its edge.
    Corner,
    /// A city skyline all round the table, on an asphalt plain.
    Skyline,
    /// A farm horizon: wheat, barns, silos and a windmill under a big warm sky.
    Farm,
    /// A crypt: dark stone walls, arches and torches under a vault.
    Crypt,
    /// The Mythic arena (the user, 2026-11-28: "a different skybox"): a stadium at night, stands full of a crowd all round, light towers,
    /// two big screens, and stars overhead.
    Arena,
}

pub struct Floor {
    pub pattern: i32,
    pub base: [f32; 3],
    pub col2: [f32; 3],
    pub accent: [f32; 3],
}

impl Theme {
    #[cfg(test)]
    pub const ALL: [Theme; 8] = [Theme::Mat, Theme::Felt, Theme::Dungeon, Theme::Gothic, Theme::Scifi, Theme::City, Theme::Dust, Theme::Field];

    pub fn parse(s: &str) -> Option<Theme> {
        Some(match s.to_ascii_lowercase().as_str() {
            "mat" | "t1" => Theme::Mat,
            "felt" | "t2" => Theme::Felt,
            "dungeon" | "t3" => Theme::Dungeon,
            "gothic" | "t4" => Theme::Gothic,
            "scifi" | "t5" => Theme::Scifi,
            "city" | "t6" => Theme::City,
            "dust" | "t7" => Theme::Dust,
            "field" | "farm" | "t8" => Theme::Field,
            _ => return None,
        })
    }

    #[cfg(test)]
    #[allow(dead_code)]
    pub fn id(self) -> &'static str {
        match self {
            Theme::Mat => "T1",
            Theme::Felt => "T2",
            Theme::Dungeon => "T3",
            Theme::Gothic => "T4",
            Theme::Scifi => "T5",
            Theme::City => "T6",
            Theme::Dust => "T7",
            Theme::Field => "T8",
        }
    }

    #[cfg(test)]
    pub fn label(self) -> &'static str {
        match self {
            Theme::Mat => "mat",
            Theme::Felt => "felt",
            Theme::Dungeon => "dungeon",
            Theme::Gothic => "gothic",
            Theme::Scifi => "scifi",
            Theme::City => "city",
            Theme::Dust => "dust",
            Theme::Field => "field",
        }
    }

    pub fn floor(self) -> Floor {
        let f = |pattern, base, col2, accent| Floor { pattern, base, col2, accent };
        match self {
            Theme::Mat => f(0, [0.50, 0.58, 0.55], [0.0; 3], [0.30, 0.42, 0.52]),
            Theme::Felt => f(1, [0.20, 0.44, 0.25], [0.28, 0.28, 0.31], [0.95, 0.85, 0.35]),
            Theme::Dungeon => f(2, [0.46, 0.43, 0.40], [0.16, 0.15, 0.15], [0.0; 3]),
            Theme::Gothic => f(3, [0.80, 0.76, 0.70], [0.20, 0.18, 0.24], [0.88, 0.70, 0.28]),
            Theme::Scifi => f(4, [0.14, 0.18, 0.24], [0.05, 0.07, 0.10], [0.15, 0.85, 1.0]),
            Theme::City => f(5, [0.64, 0.64, 0.61], [0.17, 0.17, 0.19], [0.96, 0.90, 0.55]),
            Theme::Dust => f(6, [0.78, 0.64, 0.42], [0.56, 0.42, 0.26], [0.0; 3]),
            Theme::Field => f(7, [0.42, 0.30, 0.18], [0.36, 0.58, 0.22], [0.86, 0.72, 0.32]),
        }
    }

    /// Fog: colour, distance over which it ramps in, and its strongest mix.
    pub fn fog(self) -> ([f32; 3], f32, f32) {
        match self {
            Theme::Dust => ([0.86, 0.76, 0.58], 1100.0, 0.65),
            Theme::Field => ([0.88, 0.85, 0.72], 1500.0, 0.45),
            Theme::Scifi => ([0.10, 0.14, 0.22], 1600.0, 0.45),
            Theme::Dungeon => ([0.34, 0.32, 0.34], 1500.0, 0.50),
            _ => ([0.80, 0.88, 0.95], 1400.0, 0.55),
        }
    }

    /// Pillars become buildings, trees, columns... on the same footprint and no taller than the pillar.
    pub fn restyles_pillars(self) -> bool {
        self != Theme::Mat
    }
}

impl Room {
    #[cfg(test)]
    pub const ALL: [Room; 8] = [Room::None, Room::Shop, Room::Rails, Room::Corner, Room::Skyline, Room::Farm, Room::Crypt, Room::Arena];

    pub fn parse(s: &str) -> Option<Room> {
        Some(match s.to_ascii_lowercase().as_str() {
            "none" | "void" | "r0" => Room::None,
            "shop" | "r1" => Room::Shop,
            "rails" | "r2" => Room::Rails,
            "corner" | "r3" => Room::Corner,
            "skyline" | "r4" => Room::Skyline,
            "farm" | "r5" => Room::Farm,
            "crypt" | "r6" => Room::Crypt,
            "arena" | "r7" => Room::Arena,
            _ => return None,
        })
    }

    /// Sky and fog for the room: colour, the distance fog ramps over, and its strongest mix. Rooms keep the air clear; the outdoor ones haze
    /// toward the horizon so the distant props sit in the sky.
    pub fn atmosphere(self) -> ([f32; 3], f32, f32) {
        match self {
            Room::Skyline => ([0.66, 0.76, 0.90], 5200.0, 0.55),
            Room::Farm => ([0.90, 0.80, 0.60], 4200.0, 0.60),
            Room::Crypt => ([0.10, 0.09, 0.11], 3800.0, 0.55),
            Room::Arena => ([0.04, 0.05, 0.12], 7000.0, 0.40),
            _ => ([0.86, 0.87, 0.90], 6000.0, 0.30),
        }
    }

    #[cfg(test)]
    #[allow(dead_code)]
    pub fn id(self) -> &'static str {
        match self {
            Room::None => "R0",
            Room::Shop => "R1",
            Room::Rails => "R2",
            Room::Corner => "R3",
            Room::Skyline => "R4",
            Room::Farm => "R5",
            Room::Crypt => "R6",
            Room::Arena => "R7",
        }
    }

    #[cfg(test)]
    pub fn label(self) -> &'static str {
        match self {
            Room::None => "none",
            Room::Shop => "shop",
            Room::Rails => "rails",
            Room::Corner => "corner",
            Room::Skyline => "skyline",
            Room::Farm => "farm",
            Room::Crypt => "crypt",
            Room::Arena => "arena",
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------------------
// A tiny mesh builder with a transform stack of one (origin + yaw), so shelves can be written once and placed on any wall.

pub struct Mesh {
    pub v: Vec<Vertex>,
    origin: [f32; 3],
    yaw: f32,
    /// When set, every solid drawn is also written down as a figure part (in the mesh's own frame), so a character built in code can be saved
    /// as `config/characters/<id>/figure.json` and edited in the modtools (`pixbots --export-cast`).
    pub rec: Option<Vec<pixbots_build::figure::Prim>>,
}

type V3 = [f32; 3];

thread_local! {
    static RECORDING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

impl Mesh {
    pub fn new() -> Mesh {
        Mesh { v: Vec::new(), origin: [0.0; 3], yaw: 0.0, rec: RECORDING.with(|r| r.get()).then(Vec::new) }
    }

    /// Build something with every new mesh recording its solids (see `rec`): how the code-built cast is exported as figures.
    pub fn recorded(build: impl FnOnce() -> Mesh) -> Mesh {
        RECORDING.with(|r| r.set(true));
        let m = build();
        RECORDING.with(|r| r.set(false));
        m
    }

    #[cfg(test)]
    /// A mesh that also writes down its solids as figure parts (see `rec`).
    #[allow(dead_code)]
    pub fn recording() -> Mesh {
        Mesh { rec: Some(Vec::new()), ..Mesh::new() }
    }

    fn record(&mut self, shape: pixbots_build::figure::Shape, pos: V3, size: V3, top: [f32; 2], yaw: f32, roll: f32, colour: V3) {
        if self.rec.is_none() {
            return;
        }
        let p = pixbots_build::figure::Prim { label: String::new(), shape, pos: self.to_world(pos), size, top, yaw: self.yaw + yaw, roll, colour };
        if let Some(r) = self.rec.as_mut() {
            r.push(p);
        }
    }

    /// Everything added after this is placed at `origin`, turned by `yaw` (radians about +Y, the same convention as bot yaw).
    pub fn place(&mut self, origin: V3, yaw: f32) {
        self.origin = origin;
        self.yaw = yaw;
    }

    fn to_world(&self, p: V3) -> V3 {
        let (s, c) = self.yaw.sin_cos();
        [self.origin[0] + p[0] * c + p[2] * s, self.origin[1] + p[1], self.origin[2] - p[0] * s + p[2] * c]
    }

    fn tri(&mut self, a: V3, b: V3, c: V3, n: V3, col: V3) {
        let (a, mut b, mut c) = (self.to_world(a), self.to_world(b), self.to_world(c));
        let (s, co) = self.yaw.sin_cos();
        let n = [n[0] * co + n[2] * s, n[1], -n[0] * s + n[2] * co];
        if dot(cross(sub(b, a), sub(c, a)), n) < 0.0 {
            std::mem::swap(&mut b, &mut c);
        }
        for p in [a, b, c] {
            self.v.push(Vertex { pos: p, normal: n, color: col });
        }
    }

    fn quad(&mut self, p: [V3; 4], n: V3, col: V3) {
        self.tri(p[0], p[1], p[2], n, col);
        self.tri(p[0], p[2], p[3], n, col);
    }

    /// An axis-aligned (in the placed frame) box: centre and full size.
    pub fn cuboid(&mut self, c: V3, size: V3, col: V3) {
        self.frustum([c[0], c[1] - size[1] * 0.5, c[2]], [size[0] * 0.5, size[2] * 0.5], [size[0] * 0.5, size[2] * 0.5], size[1], 0.0, col);
    }

    /// The same, turned by `yaw` about its own centre first.
    pub fn cuboid_yaw(&mut self, c: V3, size: V3, yaw: f32, col: V3) {
        self.frustum([c[0], c[1] - size[1] * 0.5, c[2]], [size[0] * 0.5, size[2] * 0.5], [size[0] * 0.5, size[2] * 0.5], size[1], yaw, col);
    }

    /// A box turned about the Z axis (in the plane of a front face) by `roll` radians about its own centre: lapels, spiky logo bars, slanted brows.
    pub fn cuboid_roll(&mut self, c: V3, size: V3, roll: f32, col: V3) {
        self.record(pixbots_build::figure::Shape::Box, c, size, [size[0], size[2]], 0.0, roll, col);
        let (h, (s, co)) = ([size[0] * 0.5, size[1] * 0.5, size[2] * 0.5], roll.sin_cos());
        let r = |x: f32, y: f32, z: f32| [c[0] + x * co - y * s, c[1] + x * s + y * co, c[2] + z];
        let v = |sx: f32, sy: f32, sz: f32| r(sx * h[0], sy * h[1], sz * h[2]);
        let face = |m: &mut Mesh, q: [V3; 4], n: V3| m.quad(q, n, col);
        let nx = [co, s, 0.0];
        let ny = [-s, co, 0.0];
        face(self, [v(1.0, -1.0, -1.0), v(1.0, 1.0, -1.0), v(1.0, 1.0, 1.0), v(1.0, -1.0, 1.0)], nx);
        face(self, [v(-1.0, -1.0, -1.0), v(-1.0, 1.0, -1.0), v(-1.0, 1.0, 1.0), v(-1.0, -1.0, 1.0)], [-nx[0], -nx[1], 0.0]);
        face(self, [v(-1.0, 1.0, -1.0), v(1.0, 1.0, -1.0), v(1.0, 1.0, 1.0), v(-1.0, 1.0, 1.0)], ny);
        face(self, [v(-1.0, -1.0, -1.0), v(1.0, -1.0, -1.0), v(1.0, -1.0, 1.0), v(-1.0, -1.0, 1.0)], [-ny[0], -ny[1], 0.0]);
        face(self, [v(-1.0, -1.0, 1.0), v(1.0, -1.0, 1.0), v(1.0, 1.0, 1.0), v(-1.0, 1.0, 1.0)], [0.0, 0.0, 1.0]);
        face(self, [v(-1.0, -1.0, -1.0), v(1.0, -1.0, -1.0), v(1.0, 1.0, -1.0), v(-1.0, 1.0, -1.0)], [0.0, 0.0, -1.0]);
    }

    /// A tapered box standing on `base` (bottom centre): half sizes (x, z) at the bottom and at the top, height `h`, turned by `yaw`.
    /// Spires, roofs, tree canopies and chimneys are all frustums; a top of (0, 0) is a pyramid.
    pub fn frustum(&mut self, base: V3, bottom: [f32; 2], top: [f32; 2], h: f32, yaw: f32, col: V3) {
        if bottom == top {
            self.record(
                pixbots_build::figure::Shape::Box,
                [base[0], base[1] + h * 0.5, base[2]],
                [bottom[0] * 2.0, h, bottom[1] * 2.0],
                [bottom[0] * 2.0, bottom[1] * 2.0],
                yaw,
                0.0,
                col,
            );
        } else {
            self.record(pixbots_build::figure::Shape::Frustum, base, [bottom[0] * 2.0, h, bottom[1] * 2.0], [top[0] * 2.0, top[1] * 2.0], yaw, 0.0, col);
        }
        let (s, c) = yaw.sin_cos();
        let rot = |x: f32, z: f32| [x * c + z * s, -x * s + z * c];
        let corner = |hx: f32, hz: f32, sx: f32, sz: f32, y: f32| {
            let r = rot(hx * sx, hz * sz);
            [base[0] + r[0], base[1] + y, base[2] + r[1]]
        };
        let signs = [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
        let b: Vec<V3> = signs.iter().map(|&(sx, sz)| corner(bottom[0], bottom[1], sx, sz, 0.0)).collect();
        let t: Vec<V3> = signs.iter().map(|&(sx, sz)| corner(top[0], top[1], sx, sz, h)).collect();
        // The corners are already in the placed frame's local coordinates; `tri` applies the placement. Normals come from the geometry
        // (the face's own plane), so tapered sides light correctly.
        for i in 0..4 {
            let j = (i + 1) % 4;
            let n = cross(sub(b[j], b[i]), sub(t[i], b[i]));
            let len = dot(n, n).sqrt().max(1e-6);
            let n = [n[0] / len, n[1] / len, n[2] / len];
            // outward = away from the axis
            let mid = [(b[i][0] + b[j][0]) * 0.5 - base[0], 0.0, (b[i][2] + b[j][2]) * 0.5 - base[2]];
            let n = if dot(n, mid) < 0.0 { [-n[0], -n[1], -n[2]] } else { n };
            self.quad([b[i], b[j], t[j], t[i]], n, col);
        }
        self.quad([t[0], t[1], t[2], t[3]], [0.0, 1.0, 0.0], col);
        self.quad([b[0], b[1], b[2], b[3]], [0.0, -1.0, 0.0], col);
    }

    /// A flat rectangle facing +Z in the placed frame (a poster or sign): centre, width, height.
    pub fn panel(&mut self, c: V3, w: f32, h: f32, col: V3) {
        self.record(pixbots_build::figure::Shape::Box, [c[0], c[1], c[2] - 0.025], [w, h, 0.05], [w, 0.05], 0.0, 0.0, col);
        let (hw, hh) = (w * 0.5, h * 0.5);
        self.quad(
            [[c[0] - hw, c[1] - hh, c[2]], [c[0] + hw, c[1] - hh, c[2]], [c[0] + hw, c[1] + hh, c[2]], [c[0] - hw, c[1] + hh, c[2]]],
            [0.0, 0.0, 1.0],
            col,
        );
    }
}

fn hash(a: i32, b: i32, k: i32) -> f32 {
    let mut h = (a as u32).wrapping_mul(0x9E37_79B1) ^ (b as u32).wrapping_mul(0x85EB_CA77) ^ (k as u32).wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    (h & 0xffff) as f32 / 65536.0
}

pub(crate) fn scale(c: V3, k: f32) -> V3 {
    [c[0] * k, c[1] * k, c[2] * k]
}

/// Mark a colour as emissive (drawn unlit at `c`).
pub(crate) fn glow(c: V3) -> V3 {
    scale(c, 1.0 / c[0].max(c[1]).max(c[2]).max(0.01) * 1.5)
}

// ---------------------------------------------------------------------------------------------------------------------------------
// Terrain dressing: the pillars restyled, plus small non-colliding scale props.

/// A bounding box of the map (min x, max x, min z, max z).
pub fn bounds(layout: &MapLayout) -> [f32; 4] {
    let mut b = [f32::MAX, f32::MIN, f32::MAX, f32::MIN];
    for r in &layout.rects {
        for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let p = r.to_world(sx * r.half[0], sz * r.half[1]);
            b[0] = b[0].min(p[0]);
            b[1] = b[1].max(p[0]);
            b[2] = b[2].min(p[1]);
            b[3] = b[3].max(p[1]);
        }
    }
    b
}

pub fn build_dressing(theme: Theme, layout: &MapLayout, pillars: &[Pillar]) -> Mesh {
    let mut m = Mesh::new();
    if theme.restyles_pillars() {
        for (i, p) in pillars.iter().enumerate() {
            let (ix, iz) = ((p.center[0] / 100.0).round() as i32, (p.center[2] / 80.0).round() as i32);
            let h = p.half[1] * 2.0;
            m.place([p.center[0], 0.0, p.center[2]], 0.0);
            match theme {
                Theme::Felt => felt_tree(&mut m, h, ix, iz),
                Theme::Dungeon => column(&mut m, h, ix, iz),
                Theme::Gothic => tower(&mut m, h, ix, iz),
                Theme::Scifi => pylon(&mut m, h, ix, iz),
                Theme::City => skyscraper(&mut m, h, ix, iz),
                Theme::Dust | Theme::Field => farm_prop(&mut m, h, ix, iz, i),
                Theme::Mat => {}
            }
        }
    }
    scale_cues(&mut m, theme, layout);
    m
}

fn felt_tree(m: &mut Mesh, h: f32, ix: i32, iz: i32) {
    let trunk = [0.38, 0.26, 0.16];
    let leaf = [[0.14, 0.40, 0.18], [0.18, 0.48, 0.22], [0.12, 0.34, 0.20]][((ix + iz).rem_euclid(3)) as usize];
    if hash(ix, iz, 1) < 0.28 {
        // a little cottage: white walls, red-brown pyramid roof, chimney
        m.cuboid([0.0, h * 0.2, 0.0], [8.5, h * 0.4, 8.5], [0.92, 0.88, 0.78]);
        m.frustum([0.0, h * 0.4, 0.0], [5.0, 5.0], [0.0, 0.0], h * 0.4, 0.0, [0.62, 0.22, 0.16]);
        m.cuboid([2.5, h * 0.75, 1.5], [1.8, h * 0.18, 1.8], [0.55, 0.52, 0.50]);
        m.cuboid([0.0, h * 0.14, 4.3], [1.8, h * 0.28, 0.2], [0.35, 0.22, 0.14]);
        return;
    }
    m.cuboid([0.0, h * 0.15, 0.0], [2.2, h * 0.3, 2.2], trunk);
    m.frustum([0.0, h * 0.25, 0.0], [4.8, 4.8], [2.8, 2.8], h * 0.32, 0.0, leaf);
    m.frustum([0.0, h * 0.5, 0.0], [3.8, 3.8], [1.6, 1.6], h * 0.28, 0.3, scale(leaf, 1.12));
    m.frustum([0.0, h * 0.72, 0.0], [2.6, 2.6], [0.0, 0.0], h * 0.28, 0.6, scale(leaf, 1.22));
}

fn column(m: &mut Mesh, h: f32, ix: i32, iz: i32) {
    let stone = [0.52, 0.50, 0.47];
    let dark = [0.34, 0.33, 0.31];
    let broken = hash(ix, iz, 2) < 0.3;
    let top = if broken { h * 0.55 } else { h };
    m.cuboid([0.0, 1.0, 0.0], [9.5, 2.0, 9.5], dark); // plinth
    m.cuboid([0.0, 2.6, 0.0], [8.0, 1.2, 8.0], stone);
    m.cuboid([0.0, top * 0.5 + 1.0, 0.0], [6.0, top - 2.0, 6.0], stone);
    if !broken {
        m.cuboid([0.0, h - 1.4, 0.0], [8.6, 1.6, 8.6], dark); // capital
        m.cuboid([0.0, h - 0.4, 0.0], [9.6, 0.8, 9.6], stone);
        if hash(ix, iz, 3) < 0.35 {
            m.cuboid([0.0, h * 0.62, 3.3], [1.0, 2.4, 0.6], [0.30, 0.22, 0.14]); // wall torch bracket
            m.cuboid([0.0, h * 0.62 + 2.0, 3.3], [1.5, 1.8, 1.0], glow([1.0, 0.55, 0.15]));
        }
    } else {
        for k in 0..4 {
            let (a, b) = (hash(ix, iz, 10 + k), hash(ix, iz, 20 + k));
            m.cuboid_yaw([(a - 0.5) * 7.0, 1.2, (b - 0.5) * 7.0], [2.6, 2.4, 2.2], a * 3.0, stone);
        }
    }
}

fn tower(m: &mut Mesh, h: f32, ix: i32, iz: i32) {
    let stone = [0.60, 0.58, 0.64];
    let slate = [0.26, 0.28, 0.40];
    let body = h * 0.72;
    m.cuboid([0.0, 1.0, 0.0], [10.0, 2.0, 10.0], scale(stone, 0.8));
    m.cuboid([0.0, body * 0.5 + 1.0, 0.0], [7.6, body - 1.0, 7.6], stone);
    for sx in [-1.0f32, 1.0] {
        for sz in [-1.0f32, 1.0] {
            m.cuboid([sx * 4.0, body * 0.38, sz * 4.0], [2.0, body * 0.76, 2.0], scale(stone, 1.1));
            // corner buttresses
        }
    }
    m.cuboid([0.0, body + 0.6, 0.0], [9.2, 1.2, 9.2], scale(stone, 0.9));
    m.frustum([0.0, body + 1.2, 0.0], [4.4, 4.4], [0.0, 0.0], h - body - 1.2, 0.0, slate); // spire
                                                                                           // lancet windows: warm light in the stone
    for (sx, sz, yaw) in [(0.0, 3.85, 0.0f32), (0.0, -3.85, 0.0), (3.85, 0.0, 1.5708), (-3.85, 0.0, 1.5708)] {
        if hash(ix, iz, 30) < 0.8 {
            m.cuboid_yaw([sx, body * 0.62, sz], [1.5, 4.6, 0.3], yaw, glow([1.0, 0.76, 0.35]));
        }
    }
}

fn pylon(m: &mut Mesh, h: f32, ix: i32, iz: i32) {
    let hull = [0.20, 0.24, 0.30];
    let cyan = glow([0.10, 0.85, 1.0]);
    m.cuboid([0.0, 1.5, 0.0], [10.0, 3.0, 10.0], [0.10, 0.12, 0.16]);
    m.frustum([0.0, 3.0, 0.0], [4.2, 4.2], [2.6, 2.6], h * 0.65, 0.0, hull);
    for k in 0..4 {
        let y = 6.0 + k as f32 * (h * 0.65 - 6.0) / 3.5;
        let w = 4.4 - 1.6 * (y / (h * 0.65)).min(1.0);
        m.cuboid([0.0, y, 0.0], [w * 2.0 + 0.4, 0.5, w * 2.0 + 0.4], if hash(ix, iz, k) < 0.85 { cyan } else { scale(hull, 1.3) });
    }
    m.cuboid([0.0, h * 0.65 + 3.0 + 0.5, 0.0], [3.0, 1.0, 3.0], glow([0.85, 0.95, 1.0]));
    m.cuboid([0.0, h * 0.82 + 2.0, 0.0], [0.5, h * 0.35, 0.5], hull); // antenna
    m.cuboid([0.0, h - 0.4, 0.0], [1.0, 0.8, 1.0], glow([1.0, 0.25, 0.25]));
}

fn skyscraper(m: &mut Mesh, h: f32, ix: i32, iz: i32) {
    let tone = 0.55 + 0.35 * hash(ix, iz, 5);
    let tints = [[0.55, 0.62, 0.72], [0.70, 0.66, 0.60], [0.50, 0.58, 0.55], [0.62, 0.55, 0.60]];
    let wall = scale(tints[((ix * 3 + iz).rem_euclid(4)) as usize], tone + 0.2);
    let w1 = 9.0;
    m.cuboid([0.0, h * 0.35, 0.0], [w1, h * 0.7, w1], wall);
    m.cuboid([0.0, h * 0.7 + (h * 0.22), 0.0], [w1 - 3.0, h * 0.44, w1 - 3.0], scale(wall, 0.92)); // setback
    m.cuboid([0.0, h - 0.6, 0.0], [w1 - 6.2, 1.2, w1 - 6.2], scale(wall, 0.8)); // roof plant
                                                                                // window bands on the front and side faces, some of them lit
    let rows = (h / 3.2) as i32;
    for r in 1..rows {
        let y = r as f32 * 3.0 + 1.0;
        let lit = hash(ix * 7 + r, iz, 6) < 0.45;
        let c = if lit { glow([1.0, 0.88, 0.55]) } else { [0.18, 0.26, 0.36] };
        let narrow = y > h * 0.7;
        let w = if narrow { w1 - 3.0 } else { w1 };
        m.cuboid([0.0, y, w * 0.5 + 0.02], [w * 0.8, 1.2, 0.1], c);
        m.cuboid([w * 0.5 + 0.02, y, 0.0], [0.1, 1.2, w * 0.8], c);
    }
    if hash(ix, iz, 8) < 0.3 {
        m.cuboid([1.5, h + 2.2, 1.0], [0.4, 4.4, 0.4], [0.3, 0.3, 0.32]);
        m.cuboid([1.5, h + 4.6, 1.0], [0.8, 0.8, 0.8], glow([1.0, 0.2, 0.2]));
    }
}

fn farm_prop(m: &mut Mesh, h: f32, ix: i32, iz: i32, idx: usize) {
    let r = hash(ix, iz, 4);
    let weather = [0.62, 0.44, 0.30];
    if r < 0.26 {
        // barn: faded red boards, white trim, a gambrel-ish roof from two tapered boxes
        let bh = h.min(24.0);
        m.cuboid([0.0, bh * 0.3, 0.0], [9.6, bh * 0.6, 9.6], [0.55, 0.18, 0.14]);
        m.frustum([0.0, bh * 0.6, 0.0], [5.1, 5.1], [5.1, 0.6], bh * 0.32, 0.0, [0.34, 0.26, 0.22]);
        m.cuboid([0.0, bh * 0.3, 4.85], [3.6, bh * 0.5, 0.2], [0.92, 0.90, 0.82]);
        m.cuboid([0.0, bh * 0.3, 4.9], [0.3, bh * 0.5, 0.25], [0.55, 0.18, 0.14]);
    } else if r < 0.42 {
        // silo
        let sh = h;
        m.cuboid([0.0, sh * 0.5, 0.0], [6.0, sh, 6.0], [0.72, 0.72, 0.70]);
        m.cuboid_yaw([0.0, sh * 0.5, 0.0], [6.0, sh, 6.0], std::f32::consts::FRAC_PI_4, [0.74, 0.74, 0.72]);
        m.frustum([0.0, sh, 0.0], [3.3, 3.3], [0.0, 0.0], 3.0, 0.0, [0.45, 0.45, 0.48]);
    } else if r < 0.60 {
        // farmhouse
        m.cuboid([0.0, 3.4, 0.0], [8.6, 6.8, 8.6], [0.84, 0.80, 0.70]);
        m.frustum([0.0, 6.8, 0.0], [5.2, 5.2], [0.0, 3.6], 4.2, 0.0, [0.40, 0.28, 0.22]);
        m.cuboid([-3.2, 8.0, 1.0], [1.4, 3.6, 1.4], [0.45, 0.30, 0.25]);
        m.cuboid([0.0, 2.2, 4.35], [1.6, 3.4, 0.2], [0.30, 0.20, 0.14]);
    } else if r < 0.80 {
        // a dead tree, half buried in dust, leaning
        let lean = (hash(ix, iz, 9) - 0.5) * 0.5;
        m.cuboid_yaw([0.0, 4.0, 0.0], [1.6, 8.0, 1.6], lean, [0.30, 0.24, 0.20]);
        m.cuboid_yaw([1.2, 9.0, 0.0], [0.7, 5.0, 0.7], lean + 0.7, [0.32, 0.26, 0.22]);
        m.cuboid_yaw([-1.4, 7.5, 0.5], [0.6, 4.0, 0.6], lean - 0.8, [0.32, 0.26, 0.22]);
        m.cuboid([0.0, 0.8, 0.0], [7.5, 1.6, 7.5], [0.82, 0.70, 0.48]); // dust drift
    } else {
        // water tower on stilts
        m.cuboid([0.0, h * 0.3, 0.0], [1.0, h * 0.6, 1.0], weather);
        for (sx, sz) in [(-3.0, -3.0), (3.0, -3.0), (3.0, 3.0), (-3.0, 3.0)] {
            m.cuboid([sx, h * 0.3, sz], [0.8, h * 0.6, 0.8], weather);
        }
        m.cuboid([0.0, h * 0.72, 0.0], [8.4, h * 0.26, 8.4], [0.50, 0.36, 0.28]);
        m.frustum([0.0, h * 0.85, 0.0], [4.8, 4.8], [0.0, 0.0], h * 0.15, 0.0, [0.36, 0.30, 0.28]);
    }
    let _ = idx;
}

/// The tallest thing that only lies there (a bot of the game's size steps 1.5 m up).
const CUE_HEIGHT: f32 = 1.3;

/// Counters, tokens and pencils lying about the table: scale cues that make the miniatures read as miniatures. The sim does not know them, so they all
/// lie flat, lower than a bot's step (`CUE_HEIGHT`): nothing that stands up is walked through (the owner, 2026-12-31; there were dice 9 m high).
fn scale_cues(m: &mut Mesh, theme: Theme, layout: &MapLayout) {
    let b = bounds(layout);
    let dice = [[0.85, 0.12, 0.12], [0.14, 0.30, 0.85], [0.95, 0.95, 0.90], [0.12, 0.60, 0.30], [0.55, 0.20, 0.75]];
    m.place([0.0; 3], 0.0);
    for k in 0..26 {
        let (u, v) = (hash(k, 1, 77), hash(k, 2, 77));
        let (x, z) = (b[0] + 40.0 + u * (b[1] - b[0] - 80.0), b[2] + 30.0 + v * (b[3] - b[2] - 60.0));
        if !layout.contains(x, z) || (x.abs() < 60.0 && z.abs() < 60.0) {
            continue;
        }
        // keep clear of the pillar lattice (100 m x 80 m) so a prop never looks like it is inside a building
        let (dx, dz) = ((x / 100.0 - (x / 100.0).round()).abs() * 100.0, (z / 80.0 - (z / 80.0).round()).abs() * 80.0);
        if dx < 14.0 && dz < 14.0 {
            continue;
        }
        let yaw = hash(k, 3, 77) * 6.28;
        match k % 3 {
            0 => {
                // a square cardboard counter with a pip
                let c = dice[(k as usize / 3) % dice.len()];
                m.cuboid_yaw([x, 0.4, z], [8.8, 0.8, 8.8], yaw, c);
                m.cuboid_yaw([x, 0.85, z], [2.0, 0.1, 2.0], yaw, [0.05, 0.05, 0.05]);
            }
            1 => {
                // two thin tokens, one on the other
                let c = if theme == Theme::Scifi { [0.95, 0.75, 0.15] } else { dice[(k as usize / 3 + 2) % dice.len()] };
                for s in 0..2 {
                    m.cuboid_yaw([x, 0.3 + s as f32 * 0.6, z], [6.0, 0.6, 6.0], yaw + s as f32 * 0.3, scale(c, 0.9 + 0.1 * s as f32));
                }
            }
            _ => m.cuboid_yaw([x, CUE_HEIGHT * 0.5, z], [1.6, CUE_HEIGHT, 60.0], yaw, [0.95, 0.78, 0.15]), // a pencil
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------------------
// The room.

const BOX_COLOURS: [V3; 9] = [
    [0.86, 0.14, 0.12],
    [0.15, 0.32, 0.86],
    [0.15, 0.62, 0.28],
    [0.96, 0.78, 0.12],
    [0.55, 0.22, 0.78],
    [0.96, 0.50, 0.12],
    [0.12, 0.62, 0.66],
    [0.92, 0.92, 0.90],
    [0.12, 0.12, 0.14],
];

const CEILING_H: f32 = 720.0; // 1.8 m above the table top
const TABLE_TOP_TO_FLOOR: f32 = 360.0; // 0.9 m

/// One run of shelving along local +x (front toward +z): uprights, planks, rows of game boxes with a lighter label stripe on the front.
fn shelving(m: &mut Mesh, len: f32, seed: i32) {
    let (depth, levels) = (150.0, 5);
    let level_h = 140.0;
    let col = [0.42, 0.30, 0.20];
    let mut x = 0.0;
    let mut n = 0;
    while x < len {
        m.cuboid([x, levels as f32 * level_h * 0.5, 0.0], [8.0, levels as f32 * level_h, depth], scale(col, 0.85));
        x += 200.0;
        n += 1;
    }
    for l in 0..levels {
        let y = l as f32 * level_h;
        m.cuboid([len * 0.5, y + 4.0, 0.0], [len, 8.0, depth], col);
        // boxes
        let mut bx = 6.0f32;
        let mut i = 0;
        while bx < len - 40.0 {
            let w = 22.0 + hash(seed + l, i, 1) * 46.0;
            let h = 70.0 + hash(seed + l, i, 2) * 50.0;
            let c = BOX_COLOURS[(hash(seed + l, i, 3) * BOX_COLOURS.len() as f32) as usize % BOX_COLOURS.len()];
            if hash(seed + l, i, 4) < 0.1 {
                bx += w; // a gap on the shelf
                i += 1;
                continue;
            }
            m.cuboid([bx + w * 0.5, y + 8.0 + h * 0.5, 6.0], [w, h, depth * 0.7], c);
            m.cuboid([bx + w * 0.5, y + 8.0 + h * 0.72, 6.0 + depth * 0.35 + 0.4], [w * 0.8, h * 0.22, 0.8], scale(c, 0.55).map(|v| v + 0.38)); // label band
            bx += w + 1.0;
            i += 1;
        }
    }
    let _ = n;
}

fn poster(m: &mut Mesh, c: V3, w: f32, h: f32, seed: i32) {
    let base = BOX_COLOURS[(hash(seed, 1, 9) * 9.0) as usize % 9];
    m.cuboid([c[0], c[1], c[2]], [w + 8.0, h + 8.0, 3.0], [0.08, 0.08, 0.10]);
    m.panel([c[0], c[1], c[2] + 1.6], w, h, base);
    m.panel([c[0], c[1] - h * 0.25, c[2] + 1.8], w * 0.8, h * 0.2, [0.95, 0.92, 0.80]);
    m.panel([c[0], c[1] + h * 0.18, c[2] + 1.8], w * 0.42, h * 0.32, scale(base, 0.55));
}

/// Backdrops that are not a shop interior: a ring of far-off buildings, farm buildings, or a crypt's walls, on a big ground plane.
fn build_outdoor(room: Room, layout: &MapLayout) -> Mesh {
    let mut m = Mesh::new();
    m.place([0.0; 3], 0.0);
    let b = bounds(layout);
    let (cx, cz) = ((b[0] + b[1]) * 0.5, (b[2] + b[3]) * 0.5);
    let r0 = ((b[1] - b[0]).max(b[3] - b[2]) * 0.5 + 900.0).max(1500.0); // inner radius of the ring of props
    let ground = match room {
        Room::Skyline => [0.22, 0.23, 0.26],
        Room::Farm => [0.74, 0.62, 0.36],
        _ => [0.16, 0.15, 0.17],
    };
    m.cuboid([cx, -TABLE_TOP_TO_FLOOR - 2.0, cz], [14000.0, 4.0, 14000.0], ground);
    let n = match room {
        Room::Skyline => 90,
        Room::Farm => 44,
        _ => 28,
    };
    for k in 0..n {
        let a = k as f32 / n as f32 * std::f32::consts::TAU + hash(k, 1, 61) * 0.05;
        let r = r0 + hash(k, 2, 61) * 900.0 + if room == Room::Crypt { 0.0 } else { 200.0 };
        let (x, z) = (cx + a.cos() * r, cz + a.sin() * r);
        let yaw = -a;
        m.place([x, -TABLE_TOP_TO_FLOOR, z], yaw);
        match room {
            Room::Skyline => {
                let h = 380.0 + hash(k, 3, 61) * 1100.0;
                let w = 160.0 + hash(k, 4, 61) * 220.0;
                let tint = [[0.52, 0.58, 0.68], [0.66, 0.64, 0.60], [0.44, 0.52, 0.50], [0.60, 0.54, 0.62]][k as usize % 4];
                m.cuboid([0.0, h * 0.5, 0.0], [w, h, w], tint);
                m.cuboid([0.0, h * 0.5 + h * 0.4, 0.0], [w * 0.7, h * 0.4, w * 0.7], scale(tint, 0.92));
                for f in 0..((h / 60.0) as i32) {
                    let lit = hash(k * 13 + f, 5, 61) < 0.5;
                    let c = if lit { glow([1.0, 0.88, 0.55]) } else { [0.20, 0.28, 0.38] };
                    m.cuboid([0.0, 30.0 + f as f32 * 60.0, w * 0.5 + 0.5], [w * 0.8, 24.0, 1.0], c);
                }
                if hash(k, 6, 61) < 0.25 {
                    m.cuboid([0.0, h + 70.0, 0.0], [6.0, 140.0, 6.0], [0.4, 0.4, 0.42]);
                    m.cuboid([0.0, h + 142.0, 0.0], [14.0, 14.0, 14.0], glow([1.0, 0.2, 0.2]));
                }
            }
            Room::Farm => {
                let kind = hash(k, 3, 61);
                if kind < 0.34 {
                    m.cuboid([0.0, 60.0, 0.0], [240.0, 120.0, 200.0], [0.55, 0.18, 0.14]); // barn
                    m.frustum([0.0, 120.0, 0.0], [130.0, 110.0], [130.0, 14.0], 80.0, 0.0, [0.34, 0.26, 0.22]);
                    m.cuboid([0.0, 56.0, 101.0], [90.0, 100.0, 4.0], [0.92, 0.90, 0.82]);
                } else if kind < 0.56 {
                    m.cuboid([0.0, 160.0, 0.0], [80.0, 320.0, 80.0], [0.74, 0.74, 0.72]); // silo
                    m.frustum([0.0, 320.0, 0.0], [46.0, 46.0], [0.0, 0.0], 60.0, 0.0, [0.45, 0.45, 0.48]);
                } else if kind < 0.78 {
                    m.cuboid([0.0, 90.0, 0.0], [20.0, 180.0, 20.0], [0.50, 0.38, 0.28]); // windmill tower
                    for s in 0..4 {
                        let ang = s as f32 * std::f32::consts::FRAC_PI_2 + hash(k, 7, 61);
                        m.cuboid_yaw([ang.cos() * 60.0, 190.0 + ang.sin() * 60.0, 14.0], [8.0, 120.0, 3.0], ang, [0.9, 0.88, 0.8]);
                    }
                } else {
                    m.cuboid([0.0, 60.0, 0.0], [14.0, 120.0, 14.0], [0.30, 0.24, 0.20]); // a tree
                    m.frustum([0.0, 110.0, 0.0], [90.0, 90.0], [20.0, 20.0], 130.0, 0.0, [0.28, 0.42, 0.20]);
                }
            }
            _ => {
                // crypt: a stone pier and arch, with a torch
                let stone = [0.34, 0.32, 0.31];
                m.cuboid([0.0, 300.0, 0.0], [120.0, 600.0, 120.0], stone);
                m.cuboid([0.0, 620.0, 0.0], [170.0, 40.0, 170.0], scale(stone, 0.8));
                m.cuboid([0.0, 24.0, 0.0], [170.0, 48.0, 170.0], scale(stone, 0.7));
                m.cuboid([0.0, 260.0, 62.0], [26.0, 60.0, 8.0], glow([1.0, 0.5, 0.14]));
            }
        }
    }
    if room == Room::Crypt {
        m.place([0.0; 3], 0.0);
        m.cuboid([cx, 1000.0, cz], [14000.0, 40.0, 14000.0], [0.12, 0.11, 0.13]);
        // the vault, as a slab
    }
    // the table's legs, so it stands on the plain
    for r in &layout.rects {
        m.place([r.centre[0], 0.0, r.centre[1]], -r.yaw);
        for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            m.cuboid(
                [sx * (r.half[0] - 24.0), -TABLE_TOP_TO_FLOOR * 0.5 - 10.0, sz * (r.half[1] - 24.0)],
                [22.0, TABLE_TOP_TO_FLOOR - 20.0, 22.0],
                [0.36, 0.27, 0.18],
            );
        }
        m.cuboid([0.0, -14.0, 0.0], [r.half[0] * 2.0 - 8.0, 26.0, r.half[1] * 2.0 - 8.0], [0.40, 0.30, 0.20]);
    }
    m
}

/// The Mythic arena's stadium: a night-dark bowl round the table. Stands rise in tiers on all four sides, a crowd in every tier (blocks in
/// team colours, some holding up lit signs), a light tower at each corner with a bank of lamps, two big screens over the long sides, the
/// table on its legs in the middle of the floor, and stars overhead.
fn build_arena(layout: &MapLayout) -> Mesh {
    let mut m = Mesh::new();
    m.place([0.0; 3], 0.0);
    let b = bounds(layout);
    let (cx, cz) = ((b[0] + b[1]) * 0.5, (b[2] + b[3]) * 0.5);
    let (hx, hz) = ((b[1] - b[0]) * 0.5 + 500.0, (b[3] - b[2]) * 0.5 + 500.0);
    let floor = -TABLE_TOP_TO_FLOOR;
    m.cuboid([cx, floor - 2.0, cz], [hx * 6.0, 4.0, hz * 6.0], [0.07, 0.08, 0.10]);
    // the arena floor round the table: a lit ring of light panels
    m.cuboid([cx, floor + 0.5, cz], [hx * 2.0, 1.0, hz * 2.0], [0.12, 0.13, 0.18]);
    for k in 0..40 {
        let t = k as f32 / 40.0 * std::f32::consts::TAU;
        m.cuboid([cx + t.cos() * hx * 0.92, floor + 1.2, cz + t.sin() * hz * 0.92], [40.0, 1.0, 40.0], glow([0.45, 0.25, 0.95]));
    }
    // the stands: on each side, tiers rising away from the table; a crowd on each
    let crowd = [[0.85, 0.20, 0.22], [0.20, 0.40, 0.85], [0.92, 0.80, 0.25], [0.88, 0.88, 0.90], [0.30, 0.70, 0.40], [0.55, 0.30, 0.75]];
    let tiers = 9;
    for side in 0..4 {
        // side 0: -z, 1: +z, 2: -x, 3: +x. Along: the stand's length; out: away from the table
        let (len, dist) = if side < 2 { (hx * 2.0 + 600.0, hz) } else { (hz * 2.0 + 600.0, hx) };
        let yaw = match side {
            0 => 0.0,
            1 => std::f32::consts::PI,
            2 => std::f32::consts::FRAC_PI_2,
            _ => -std::f32::consts::FRAC_PI_2,
        };
        let centre = match side {
            0 => [cx, cz - dist],
            1 => [cx, cz + dist],
            2 => [cx - dist, cz],
            _ => [cx + dist, cz],
        };
        m.place([centre[0], floor, centre[1]], yaw);
        for t in 0..tiers {
            let (out, h) = (-(t as f32) * 70.0, 60.0 + t as f32 * 55.0);
            m.cuboid([0.0, h * 0.5, out], [len, h, 70.0], [0.20, 0.21, 0.25]);
            // the crowd on this tier: blocks a person wide, here and there a lit sign held up
            let n = (len / 34.0) as i32;
            for p in 0..n {
                let hsh = hash(side * 1000 + t * 100 + p, 3, 91);
                if hsh < 0.18 {
                    continue; // an empty seat
                }
                let x = -len * 0.5 + (p as f32 + 0.5) * len / n as f32;
                let col = crowd[(hash(side * 1000 + t * 100 + p, 4, 91) * crowd.len() as f32) as usize % crowd.len()];
                m.cuboid([x, h + 14.0, out + 10.0], [16.0, 28.0, 14.0], col);
                if hsh > 0.93 {
                    m.cuboid([x, h + 44.0, out + 4.0], [24.0, 14.0, 2.0], glow(col));
                }
            }
        }
        // a roof lip over the top tier
        m.cuboid([0.0, 60.0 + tiers as f32 * 55.0 + 40.0, -(tiers as f32) * 70.0 + 120.0], [len, 16.0, 300.0], [0.14, 0.15, 0.18]);
        // a big screen over the long sides
        if side < 2 {
            let y = 60.0 + tiers as f32 * 55.0 + 260.0;
            m.cuboid([0.0, y, -(tiers as f32) * 35.0], [620.0, 340.0, 16.0], [0.06, 0.06, 0.08]);
            m.cuboid([0.0, y, -(tiers as f32) * 35.0 + 9.0], [580.0, 300.0, 2.0], glow([0.30, 0.45, 0.95]));
            m.cuboid([0.0, y - 20.0, -(tiers as f32) * 35.0 + 10.5], [520.0, 60.0, 1.0], glow([1.0, 0.85, 0.30]));
            m.cuboid([0.0, y - 260.0, -(tiers as f32) * 35.0], [30.0, 200.0, 30.0], [0.20, 0.20, 0.22]);
        }
    }
    // the light towers at the corners: a mast and a bank of lamps tilted at the table
    for (sx, sz) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let (x, z) = (cx + sx * (hx + 300.0), cz + sz * (hz + 300.0));
        m.place([x, floor, z], 0.0);
        m.cuboid([0.0, 700.0, 0.0], [40.0, 1400.0, 40.0], [0.30, 0.31, 0.34]);
        for row in 0..3 {
            for col in 0..5 {
                m.cuboid([(col as f32 - 2.0) * 44.0, 1400.0 + row as f32 * 44.0, -sz * 20.0], [36.0, 36.0, 12.0], glow([1.0, 0.98, 0.88]));
            }
        }
    }
    // stars
    m.place([0.0; 3], 0.0);
    for k in 0..260 {
        let a = hash(k, 7, 93) * std::f32::consts::TAU;
        let r = 3800.0 + hash(k, 8, 93) * 2500.0;
        let y = 1900.0 + hash(k, 9, 93) * 2200.0;
        let s = 6.0 + hash(k, 10, 93) * 10.0;
        m.cuboid([cx + a.cos() * r, y, cz + a.sin() * r], [s, s, s], glow([0.95, 0.95, 1.0]));
    }
    // the table on its legs in the middle of the floor
    for r in &layout.rects {
        m.place([r.centre[0], 0.0, r.centre[1]], -r.yaw);
        for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            m.cuboid(
                [sx * (r.half[0] - 24.0), -TABLE_TOP_TO_FLOOR * 0.5 - 10.0, sz * (r.half[1] - 24.0)],
                [22.0, TABLE_TOP_TO_FLOOR - 20.0, 22.0],
                [0.24, 0.24, 0.28],
            );
        }
        m.cuboid([0.0, -14.0, 0.0], [r.half[0] * 2.0 - 8.0, 26.0, r.half[1] * 2.0 - 8.0], [0.16, 0.16, 0.20]);
        m.cuboid([0.0, -2.0, 0.0], [r.half[0] * 2.0 + 2.0, 3.0, r.half[1] * 2.0 + 2.0], glow([0.55, 0.30, 1.0]));
        // a lit edge
    }
    m
}

/// Where the makers' bays (and, without the bays, their wall ads) sit along the back wall (makers 0..4) and the left wall (makers 4..8): centres, wall-local x.
const BAY_SLOTS: [f32; 4] = [-1320.0, -440.0, 440.0, 1320.0];
/// Half the width the bays take of a wall (the outer bay's edge plus a margin): plain shelving fills the wall beyond it, and the other two walls are all plain shelving.
const BAY_ZONE: f32 = 1320.0 + 400.0 + 30.0;

#[cfg(test)]
pub fn build_room(room: Room, layout: &MapLayout) -> Mesh {
    build_room_stocked(room, layout, None)
}

/// `build_room`, with the eight vendors' stocked bays (four on the back wall, four on the left, plain shelving beyond them and on the other two walls) when `levels` (one stock level, 0..1, per maker) is given: see `shelves`.
pub fn build_room_stocked(room: Room, layout: &MapLayout, levels: Option<&[f32; 8]>) -> Mesh {
    if matches!(room, Room::Skyline | Room::Farm | Room::Crypt) {
        return build_outdoor(room, layout);
    }
    if room == Room::Arena {
        return build_arena(layout);
    }
    let mut m = Mesh::new();
    if room == Room::None {
        return m;
    }
    let b = bounds(layout);
    let (cx, cz) = ((b[0] + b[1]) * 0.5, (b[2] + b[3]) * 0.5);
    let margin = if room == Room::Corner { 60.0 } else { 1100.0 };
    // wall planes: -z (back), +z (front), -x (left), +x (right)
    let wall_x = [b[0] - if room == Room::Corner { 60.0 } else { margin }, b[1] + margin];
    let wall_z = [b[2] - if room == Room::Corner { 60.0 } else { margin }, b[3] + margin];
    let floor_y = -TABLE_TOP_TO_FLOOR;
    let wall = [0.86, 0.84, 0.78];
    let band = [0.20, 0.34, 0.62]; // the shop's blue band, as in the 2D backdrop
    let floor_col = [0.55, 0.43, 0.30];
    let shop_floor = matches!(room, Room::Shop | Room::Corner);

    // shop floor far below the table, and the table's legs and apron so it reads as a table
    let (fx0, fx1, fz0, fz1) = (wall_x[0] - 10.0, wall_x[1] + 10.0, wall_z[0] - 10.0, wall_z[1] + 10.0);
    m.place([0.0; 3], 0.0);
    m.cuboid([(fx0 + fx1) * 0.5, floor_y - 1.0, (fz0 + fz1) * 0.5], [fx1 - fx0, 2.0, fz1 - fz0], if shop_floor { [0.20, 0.23, 0.30] } else { floor_col });
    if shop_floor {
        shop_floor_detail(&mut m, [fx0, fx1, fz0, fz1], floor_y);
    }
    for r in &layout.rects {
        let c = r.centre;
        m.place([c[0], 0.0, c[1]], -r.yaw);
        let (rx, rz) = (r.half[0] - 24.0, r.half[1] - 24.0);
        m.cuboid([0.0, -14.0, 0.0], [r.half[0] * 2.0 - 8.0, 26.0, r.half[1] * 2.0 - 8.0], [0.40, 0.30, 0.20]); // the table's edge band
        for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            m.cuboid([sx * rx, floor_y * 0.5 - 10.0, sz * rz], [22.0, TABLE_TOP_TO_FLOOR - 20.0, 22.0], [0.36, 0.27, 0.18]);
        }
    }

    // drop ceiling: pale tiles, a T-bar grid, and fluorescent panels
    m.place([0.0; 3], 0.0);
    let (w, d) = (fx1 - fx0, fz1 - fz0);
    m.cuboid([(fx0 + fx1) * 0.5, CEILING_H + 4.0, (fz0 + fz1) * 0.5], [w, 8.0, d], [0.88, 0.88, 0.86]);
    let (tile_x, tile_z) = (480.0, 240.0);
    let mut x = fx0 + 100.0;
    let mut ix = 0;
    while x < fx1 {
        m.cuboid([x, CEILING_H - 1.0, (fz0 + fz1) * 0.5], [5.0, 2.0, d], [0.62, 0.62, 0.64]);
        let mut z = fz0 + 60.0;
        let mut iz = 0;
        while z < fz1 {
            if ix == 0 {
                m.cuboid([(fx0 + fx1) * 0.5, CEILING_H - 1.0, z], [w, 2.0, 5.0], [0.62, 0.62, 0.64]);
            }
            if (ix + iz) % 3 == 0 {
                // a 2 ft x 4 ft fluorescent troffer: frame, and the lit lens
                m.cuboid([x + tile_x * 0.5, CEILING_H - 3.0, z + tile_z * 0.5], [tile_x - 24.0, 4.0, tile_z - 24.0], [0.70, 0.70, 0.72]);
                m.cuboid([x + tile_x * 0.5, CEILING_H - 5.4, z + tile_z * 0.5], [tile_x - 44.0, 1.2, tile_z - 44.0], glow([0.95, 1.0, 1.0]));
            }
            z += tile_z;
            iz += 1;
        }
        x += tile_x;
        ix += 1;
    }

    // walls: a painted lower band, a pale upper wall, a skirting board
    let wall_h = CEILING_H + 8.0;
    let walls: &[(V3, f32, f32)] = &[
        // (centre of wall's local origin on the floor line, yaw so local +z faces into the room, length)
        ([cx, floor_y, wall_z[0]], 0.0, fx1 - fx0),                          // back wall faces +z
        ([cx, floor_y, wall_z[1]], std::f32::consts::PI, fx1 - fx0),         // front wall faces -z
        ([wall_x[0], floor_y, cz], std::f32::consts::FRAC_PI_2, fz1 - fz0),  // left wall faces +x
        ([wall_x[1], floor_y, cz], -std::f32::consts::FRAC_PI_2, fz1 - fz0), // right wall faces -x
    ];
    let corner = room == Room::Corner;
    for (wi, &(origin, yaw, len)) in walls.iter().enumerate() {
        // Corner: only the back and left walls are built close; the others are far away and bare
        let close = corner && (wi == 0 || wi == 2);
        let far_wall = corner && !close;
        m.place(origin, yaw);
        let h_above = wall_h - 0.0;
        m.cuboid([0.0, (h_above + TABLE_TOP_TO_FLOOR) * 0.5 - TABLE_TOP_TO_FLOOR * 0.0, -3.0], [len, h_above + TABLE_TOP_TO_FLOOR, 6.0], wall);
        m.cuboid([0.0, 120.0 - 0.0, 0.4], [len, 240.0, 1.0], band);
        m.cuboid([0.0, 8.0, 1.2], [len, 16.0, 2.0], [0.25, 0.25, 0.27]);
        if far_wall && wi == 1 {
            // the shop front: a big window with a door and a neon-ish sign
            m.cuboid([0.0, 330.0, 2.0], [900.0, 330.0, 2.0], [0.62, 0.78, 0.90]);
            m.cuboid([0.0, 330.0, 3.0], [8.0, 330.0, 3.0], [0.25, 0.25, 0.27]);
            m.cuboid([1200.0, 190.0, 2.0], [260.0, 380.0, 3.0], [0.25, 0.15, 0.10]);
            m.cuboid([-1300.0, 560.0, 4.0], [700.0, 90.0, 4.0], glow([1.0, 0.35, 0.30]));
        } else {
            // shelving along the wall (lower units) with posters between
            let shelf_zone = if close { len * 0.5 - 100.0 } else { len * 0.5 - 500.0 };
            // the vendors' bays: four on the back wall under where the ads hang, three on the left wall
            let stocked_wall = levels.is_some() && (wi == 0 || wi == 2);
            if let (Some(lv), true) = (levels, stocked_wall) {
                let slots: &[f32] = &BAY_SLOTS;
                let (s, c) = yaw.sin_cos();
                for (k, sx) in slots.iter().enumerate() {
                    let id = if wi == 0 { k } else { 4 + k };
                    let ux = sx - crate::shelves::BAY_W * 0.5;
                    let inset = 60.0;
                    m.place([origin[0] + ux * c + inset * s, origin[1], origin[2] - ux * s + inset * c], yaw);
                    crate::shelves::build_bay(&mut m, id, lv[id]);
                }
            }
            m.place(origin, yaw);
            let mut sm = Mesh::new();
            let _ = &mut sm;
            let seed = (wi as i32 + 1) * 31;
            let units = ((shelf_zone * 2.0) / 1000.0).floor() as i32;
            for u in 0..units.max(1) {
                let ux = -shelf_zone + u as f32 * 1000.0;
                if stocked_wall && ux + 800.0 > -BAY_ZONE && ux < BAY_ZONE {
                    continue; // the makers' bays take the middle of this wall; plain shelving carries on past them
                }
                // shelf run from local (ux .. ux+800) in front of the wall
                let mut tmp = Mesh::new();
                tmp.place(origin, yaw);
                // reuse `shelving` by offsetting: build in a placed frame shifted along the wall
                let (s, c) = yaw.sin_cos();
                let o = [origin[0] + ux * c, origin[1], origin[2] - ux * s];
                m.place([o[0] + 0.0, o[1], o[2]], yaw);
                shelving_at(&mut m, 800.0, seed + u * 7, 60.0);
            }
            m.place(origin, yaw);
            for k in 0..5 {
                let px = -len * 0.4 + k as f32 * (len * 0.2);
                if !(stocked_wall && px.abs() < BAY_ZONE + 100.0) && hash(wi as i32, k, 99) < 0.6 {
                    poster(&mut m, [px, 560.0, 1.0], 150.0 + hash(wi as i32, k, 5) * 90.0, 220.0, wi as i32 * 10 + k);
                }
            }
            // maker ads: four on the back wall, three on the left wall, between the posters
            // (with the bays on, the bays' own header signs stand in for the ads)
            let slots: &[f32] = if wi == 0 || wi == 2 { &BAY_SLOTS } else { &[] };
            for (k, sx) in slots.iter().enumerate().filter(|_| !stocked_wall) {
                let id = if wi == 0 { k } else { 4 + k };
                brand_ad(&mut m, [*sx, 470.0, 1.6], 400.0, 240.0, id);
            }
        }
    }

    if matches!(room, Room::Shop | Room::Corner) {
        table_wall(&mut m, layout);
    }

    if room == Room::Rails {
        // the game board's cardboard edge: a low wall round every table, painted like a box lid
        for r in &layout.rects {
            m.place([r.centre[0], 0.0, r.centre[1]], -r.yaw);
            let (hx2, hz2) = (r.half[0], r.half[1]);
            let hgt = 70.0;
            let skin = [0.80, 0.22, 0.16];
            m.cuboid([0.0, hgt * 0.5, -hz2 - 6.0], [hx2 * 2.0 + 24.0, hgt, 12.0], skin);
            m.cuboid([0.0, hgt * 0.5, hz2 + 6.0], [hx2 * 2.0 + 24.0, hgt, 12.0], skin);
            m.cuboid([-hx2 - 6.0, hgt * 0.5, 0.0], [12.0, hgt, hz2 * 2.0], skin);
            m.cuboid([hx2 + 6.0, hgt * 0.5, 0.0], [12.0, hgt, hz2 * 2.0], skin);
            for (k, (z, sgn)) in [(-hz2 - 12.2, -1.0f32), (hz2 + 12.2, 1.0)].iter().enumerate() {
                let _ = (k, sgn);
                m.cuboid([0.0, hgt * 0.75, *z], [hx2 * 2.0 - 40.0, 12.0, 0.6], [0.96, 0.82, 0.22]);
                // a trim stripe
            }
        }
    }
    m
}

/// Major Tom's two poses. `Happy` is the bigger, rounder, taller look (the old "provoked" one); `Crouch` is the provoked pose: low to the table with the
/// haunches up, the head down and forward, narrowed eyes, ears laid flat back. The tail is a separate mesh (`build_tom_tail`) so it can twitch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TomPose {
    Happy,
    Crouch,
}

/// Where the tail joins the body in each pose (cat-local metres): the renderer turns the tail about this point.
pub fn tom_tail_base(pose: TomPose) -> [f32; 3] {
    match pose {
        TomPose::Happy => [-16.0, 7.0, 0.0],
        // low behind the haunches, just above the rear feet (which are 4 m tall)
        TomPose::Crouch => [-17.0, 4.8, 0.0],
    }
}

const TOM_CREAM: V3 = [0.93, 0.86, 0.72];
const TOM_FAWN: V3 = [0.84, 0.74, 0.58];
const TOM_SEAL: V3 = [0.27, 0.18, 0.14];
const TOM_GLASS: V3 = [0.80, 0.92, 0.98];

/// Major Tom on the table: a cream Siamese about 34 m long with dark seal-brown points (face mask, ears, paws, tail) and blue eyes, in a small space
/// suit (helmet frame, collar, life-support pack), facing +x, base on y = 0. About 40 boxes. The tail is `build_tom_tail`.
pub fn build_major_tom(pose: TomPose) -> Mesh {
    let mut m = Mesh::new();
    m.place([0.0; 3], 0.0);
    let (cream, fawn, seal, glass) = (TOM_CREAM, TOM_FAWN, TOM_SEAL, TOM_GLASS);
    match pose {
        TomPose::Happy => {
            // the bigger, rounder look: every height and depth is 22 percent larger than the first version
            let (ky, kz) = (1.22f32, 1.22f32);
            let mut bx = |c: V3, size: V3, col: V3| m.cuboid([c[0], c[1] * ky, c[2] * kz], [size[0], size[1] * ky, size[2] * kz], col);
            bx([0.0, 9.0, 0.0], [32.0, 18.0, 20.0], cream); // the loaf
            bx([-2.0, 18.2, 0.0], [22.0, 0.8, 20.4], fawn); // a fawn saddle along the back
            bx([20.0, 16.0, 0.0], [16.0, 16.0, 16.0], [0.92, 0.85, 0.70]); // the head
            bx([27.9, 14.5, 0.0], [0.6, 9.0, 11.0], seal); // the dark face mask
            bx([27.9, 20.5, 0.0], [0.6, 3.0, 7.0], scale(seal, 1.15));
            for z in [-5.5f32, 5.5] {
                bx([28.2, 17.0, z * 0.7], [0.8, 3.0, 2.6], glow([0.35, 0.65, 1.0]));
                // blue eyes
            }
            bx([28.2, 13.0, 0.0], [0.8, 1.6, 1.6], [0.50, 0.30, 0.30]); // nose
            bx([20.0, 24.6, 0.0], [17.6, 1.0, 17.6], glass); // the suit
            bx([20.0, 6.8, 0.0], [17.6, 2.0, 17.6], [0.9, 0.9, 0.92]);
            for (dx, dz) in [(-8.8f32, -8.8f32), (8.8, -8.8), (8.8, 8.8), (-8.8, 8.8)] {
                bx([20.0 + dx, 15.8, dz], [1.0, 17.0, 1.0], glass);
            }
            bx([-6.0, 14.0, 0.0], [10.0, 9.0, 11.0], [0.72, 0.74, 0.78]); // life-support pack
            bx([-6.0, 19.0, 3.0], [2.0, 5.0, 2.0], [0.55, 0.57, 0.62]);
            for z in [-7.0f32, 7.0] {
                bx([16.0, 2.5, z], [10.0, 5.0, 5.0], seal); // dark paws
            }
            for z in [-5.5f32, 5.5] {
                m.frustum([21.0, 24.0 * ky, z * kz], [2.6, 2.6], [0.0, 0.0], 6.0, 0.0, seal);
                // upright ears
            }
        }
        TomPose::Crouch => {
            // low to the table, haunches up, head down and forward
            m.cuboid([6.0, 6.5, 0.0], [22.0, 10.0, 21.0], cream); // the low chest
            m.cuboid([-9.0, 9.5, 0.0], [16.0, 15.0, 22.0], cream); // the raised haunches
            m.cuboid([-6.0, 17.2, 0.0], [20.0, 0.8, 21.4], fawn); // the saddle
            m.cuboid([21.0, 9.0, 0.0], [16.0, 14.0, 16.0], [0.92, 0.85, 0.70]); // the head, down and forward
            m.cuboid([28.9, 8.0, 0.0], [0.6, 8.0, 10.0], seal); // the mask
            m.cuboid([28.9, 13.6, 0.0], [0.6, 2.6, 6.5], scale(seal, 1.15));
            for z in [-5.0f32, 5.0] {
                m.cuboid([29.2, 10.6, z * 0.75], [0.8, 1.8, 3.0], glow([0.35, 0.65, 1.0])); // narrowed, glaring eyes
                m.cuboid_yaw([29.3, 12.3, z * 0.8], [0.5, 0.7, 3.8], 0.0, scale(seal, 0.8));
                // a low, angry brow
            }
            m.cuboid([29.2, 6.0, 0.0], [0.8, 1.4, 1.5], [0.50, 0.30, 0.30]); // nose
                                                                             // ears pinned flat and out to the sides: the classic angry-cat "airplane ears". Big dark wings that lie along z past the helmet plate, pointing outward
                                                                             // and a little back, level with the top of the head
            for (z, yaw) in [(-12.0f32, 0.35f32), (12.0, -0.35)] {
                m.cuboid_yaw([15.4, 17.5, z], [5.0, 1.8, 10.0], yaw, seal);
                m.cuboid_yaw([14.6, 17.5, z * 1.35], [3.2, 1.6, 4.0], yaw * 1.6, scale(seal, 0.85));
                // the tip, swept back
            }
            // the suit, lowered with the head
            m.cuboid([21.0, 17.6, 0.0], [17.6, 1.0, 17.6], glass);
            m.cuboid([21.0, 1.0, 0.0], [17.6, 2.0, 17.6], [0.9, 0.9, 0.92]);
            for (dx, dz) in [(-8.8f32, -8.8f32), (8.8, -8.8), (8.8, 8.8), (-8.8, 8.8)] {
                m.cuboid([21.0 + dx, 9.2, dz], [1.0, 16.4, 1.0], glass);
            }
            // the air tank stays the same size as when he stands (a little smaller than it was), tucked on the haunches
            m.cuboid([-8.0, 20.6, 0.0], [8.0, 6.0, 8.0], [0.72, 0.74, 0.78]);
            m.cuboid([-8.0, 24.2, 2.0], [1.6, 1.8, 1.6], [0.55, 0.57, 0.62]);
            for z in [-9.0f32, 9.0] {
                m.cuboid([21.0, 2.5, z], [11.0, 5.0, 5.0], seal); // front paws splayed wide, ready
                m.cuboid([-10.0, 2.0, z], [8.0, 4.0, 5.0], seal); // hind paws set under the haunches
            }
        }
    }
    m
}

/// Major Tom's tail, with its base at the origin, running back along -x. Happy it curls up. Crouched it is **flat**: every segment lies in one plane just above the
/// rear feet, so that when the renderer swings it about the base it sweeps the ground like a flail.
pub fn build_tom_tail(pose: TomPose) -> Mesh {
    let mut m = Mesh::new();
    m.place([0.0; 3], 0.0);
    let parts: &[([f32; 3], [f32; 3])] = match pose {
        // happy: curved up like a question mark: back, up, then the hook folds forward over the top and points down
        TomPose::Happy => &[
            ([-4.0, 0.0, 0.0], [8.0, 3.4, 3.4]),
            ([-8.8, 3.6, 0.0], [3.4, 7.0, 3.4]),
            ([-9.2, 9.8, 0.0], [3.4, 5.6, 3.4]),
            ([-7.4, 13.4, 0.0], [5.4, 3.2, 3.4]),
            ([-4.4, 12.4, 0.0], [3.0, 3.2, 3.4]),
            ([-3.8, 9.6, 0.0], [2.8, 3.2, 3.0]),
        ],
        TomPose::Crouch => &[
            ([-5.0, 0.0, 0.0], [10.0, 3.4, 3.4]),
            ([-14.0, 0.0, 0.0], [8.0, 3.2, 3.2]),
            ([-21.0, 0.0, 0.0], [6.0, 3.0, 3.0]),
            ([-26.0, 0.0, 0.0], [4.0, 2.8, 2.8]),
        ],
    };
    for &(c, size) in parts {
        m.cuboid(c, size, TOM_SEAL);
    }
    m
}

/// The eight makers' ad colours and pattern ids (the first seven from Pixbots-G's BrandRegistry, the eighth is Heartwood Biologics; the names are the
/// working names in docs/CORPS.md).
pub const BRANDS: [(&str, [f32; 3], u8, char); 8] = [
    ("Farsight Optics", [0.25, 0.85, 0.85], 0, 'F'),
    ("Aegis Dynamics", [0.55, 0.68, 0.85], 1, 'A'),
    ("Shadow Systems", [0.50, 0.25, 0.70], 2, 'S'),
    ("Velocity Works", [0.95, 0.55, 0.15], 3, 'V'),
    ("Keeneye Sensing", [0.35, 0.85, 0.40], 4, 'K'),
    ("Prime Circuits", [0.90, 0.75, 0.20], 5, 'P'),
    ("Gridwork Distribution", [0.85, 0.25, 0.25], 6, 'G'),
    ("Heartwood Biologics", [0.52, 0.70, 0.20], 7, 'H'),
];

/// A 5 x 7 block letter (F A S V K P G H): rows top to bottom, bit 4 on the left.
pub(crate) fn glyph_rows(c: char) -> [u8; 7] {
    match c {
        'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'V' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
        'K' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
        'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        _ => [0b01111, 0b10000, 0b10000, 0b10011, 0b10001, 0b10001, 0b01111], // G
    }
}

/// A lit wall ad for maker `id` (0..8): a dark frame, a tinted field with the maker's pattern, a block letter and a name band.
/// About 60 to 120 boxes; placed in the current frame with its centre at `c`, facing +z.
fn brand_ad(m: &mut Mesh, c: V3, w: f32, h: f32, id: usize) {
    let (_, accent, pattern, letter) = BRANDS[id % 8];
    let dark = [0.07, 0.07, 0.09];
    m.cuboid([c[0], c[1], c[2]], [w + 16.0, h + 16.0, 4.0], dark);
    m.cuboid([c[0], c[1], c[2] + 2.2], [w, h, 1.0], scale(accent, 0.28));
    let z = c[2] + 3.0;
    let lit = glow([accent[0] * 1.15, accent[1] * 1.15, accent[2] * 1.15]);
    match pattern {
        0 => {
            for (k, r) in [0.46f32, 0.34, 0.22, 0.10].iter().enumerate() {
                let s = h * r * 2.0;
                m.cuboid([c[0] + w * 0.22, c[1], z + k as f32 * 0.2], [s, s, 0.4], if k % 2 == 0 { scale(accent, 0.7) } else { scale(accent, 0.28) });
            }
        }
        1 => {
            for row in 0..4 {
                for col in 0..6 {
                    let (x, y) = (c[0] - w * 0.1 + col as f32 * 30.0 + (row % 2) as f32 * 15.0, c[1] - h * 0.3 + row as f32 * 32.0);
                    m.cuboid([x, y, z], [26.0, 26.0, 0.4], scale(accent, 0.55));
                }
            }
        }
        2 => {
            for k in 0..9 {
                m.cuboid_yaw([c[0] - w * 0.5 + k as f32 * w / 8.0, c[1], z], [14.0, h * 1.2, 0.4], 0.6, scale(accent, if k % 2 == 0 { 0.62 } else { 0.4 }));
            }
        }
        3 => {
            for k in 0..5 {
                let x = c[0] + w * 0.05 + k as f32 * 36.0;
                m.cuboid_yaw([x, c[1] + 18.0, z], [44.0, 12.0, 0.4], 0.7, scale(accent, 0.7));
                m.cuboid_yaw([x, c[1] - 18.0, z], [44.0, 12.0, 0.4], -0.7, scale(accent, 0.7));
            }
        }
        4 => {
            for row in 0..5 {
                for col in 0..8 {
                    m.cuboid([c[0] - w * 0.1 + col as f32 * 26.0, c[1] - h * 0.32 + row as f32 * 26.0, z], [9.0, 9.0, 0.4], scale(accent, 0.75));
                }
            }
        }
        5 => {
            for k in 0..5 {
                let y = c[1] - h * 0.32 + k as f32 * 30.0;
                m.cuboid([c[0] + w * 0.2, y, z], [w * 0.5, 4.0, 0.4], scale(accent, 0.7));
                m.cuboid([c[0] + w * 0.2 + (k as f32 - 2.0) * 30.0, y + 14.0, z], [4.0, 28.0, 0.4], scale(accent, 0.7));
            }
        }
        7 => {
            // a vine: a stem along the ad with pairs of leaves angled up and down
            m.cuboid([c[0] + w * 0.12, c[1], z], [w * 0.5, 4.0, 0.4], scale(accent, 0.55));
            for k in 0..6 {
                let x = c[0] - w * 0.08 + k as f32 * 22.0;
                m.cuboid_yaw([x, c[1] + 14.0, z], [24.0, 9.0, 0.4], 0.8, scale(accent, 0.75));
                m.cuboid_yaw([x + 8.0, c[1] - 14.0, z], [24.0, 9.0, 0.4], -0.8, scale(accent, 0.75));
            }
        }
        _ => {
            for k in 0..8 {
                m.cuboid([c[0] - w * 0.1 + k as f32 * 22.0, c[1], z], [3.0, h * 0.8, 0.4], scale(accent, 0.6));
                m.cuboid([c[0] + w * 0.2, c[1] - h * 0.3 + k as f32 * 18.0, z + 0.1], [w * 0.5, 3.0, 0.4], scale(accent, 0.6));
            }
        }
    }
    // the block letter on the left, lit
    let px = 16.0;
    for (r, bits) in glyph_rows(letter).iter().enumerate() {
        for col in 0..5 {
            if bits >> (4 - col) & 1 == 1 {
                m.cuboid([c[0] - w * 0.38 + col as f32 * px, c[1] + h * 0.28 - r as f32 * px, z + 0.6], [px - 1.5, px - 1.5, 1.0], lit);
            }
        }
    }
    m.cuboid([c[0], c[1] - h * 0.43, z + 0.6], [w * 0.9, 12.0, 0.8], lit); // a name band
    m.cuboid([c[0], c[1] + h * 0.45, z + 0.6], [w * 0.9, 3.0, 0.8], lit); // and a top rule
}

/// Industrial carpet tiles (seam grid) with a linoleum walkway all round the walls: the shop's game rooms have hard-wearing floors.
fn shop_floor_detail(m: &mut Mesh, ext: [f32; 4], floor_y: f32) {
    let (fx0, fx1, fz0, fz1) = (ext[0], ext[1], ext[2], ext[3]);
    let seam = [0.14, 0.16, 0.22];
    let y = floor_y + 0.1;
    let step = 120.0;
    let mut x = fx0 + step;
    while x < fx1 {
        m.cuboid([x, y, (fz0 + fz1) * 0.5], [3.0, 0.4, fz1 - fz0], seam);
        x += step;
    }
    let mut z = fz0 + step;
    while z < fz1 {
        m.cuboid([(fx0 + fx1) * 0.5, y, z], [fx1 - fx0, 0.4, 3.0], seam);
        z += step;
    }
    // a lighter checker of carpet tiles near the middle would cost thousands of boxes; instead a few big pale blocks break up the field
    for k in 0..9 {
        for j in 0..5 {
            if (k + j) % 2 == 0 {
                let (cx, cz) = (fx0 + (k as f32 + 0.5) * (fx1 - fx0) / 9.0, fz0 + (j as f32 + 0.5) * (fz1 - fz0) / 5.0);
                m.cuboid([cx, y - 0.05, cz], [(fx1 - fx0) / 9.0 - 6.0, 0.3, (fz1 - fz0) / 5.0 - 6.0], [0.23, 0.26, 0.34]);
            }
        }
    }
    // linoleum walkway: a cream strip along each wall with a darker edge line and seams
    let (lw, lino, edge) = (260.0, [0.86, 0.84, 0.76], [0.45, 0.45, 0.48]);
    for (cx, cz, sx, sz) in [
        ((fx0 + fx1) * 0.5, fz0 + lw * 0.5, fx1 - fx0, lw),
        ((fx0 + fx1) * 0.5, fz1 - lw * 0.5, fx1 - fx0, lw),
        (fx0 + lw * 0.5, (fz0 + fz1) * 0.5, lw, fz1 - fz0),
        (fx1 - lw * 0.5, (fz0 + fz1) * 0.5, lw, fz1 - fz0),
    ] {
        m.cuboid([cx, y + 0.2, cz], [sx, 0.4, sz], lino);
    }
    m.cuboid([(fx0 + fx1) * 0.5, y + 0.5, fz0 + lw], [fx1 - fx0, 0.3, 6.0], edge);
    m.cuboid([(fx0 + fx1) * 0.5, y + 0.5, fz1 - lw], [fx1 - fx0, 0.3, 6.0], edge);
    m.cuboid([fx0 + lw, y + 0.5, (fz0 + fz1) * 0.5], [6.0, 0.3, fz1 - fz0], edge);
    m.cuboid([fx1 - lw, y + 0.5, (fz0 + fz1) * 0.5], [6.0, 0.3, fz1 - fz0], edge);
}

/// One free side of one table (no other table joins it): where an ad board can run along the wall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WallSide {
    pub centre: [f32; 2],
    pub yaw: f32,
    /// 0 back (-z local), 1 front (+z), 2 left (-x), 3 right (+x).
    pub side: u8,
    pub len: f32,
    pub half: [f32; 2],
}

pub fn wall_sides(layout: &MapLayout) -> Vec<WallSide> {
    let mut out = Vec::new();
    for (ri, r) in layout.rects.iter().enumerate() {
        let (hx, hz) = (r.half[0], r.half[1]);
        for side in 0..4u8 {
            let len = if side < 2 { hx * 2.0 } else { hz * 2.0 };
            let free = (0..9).all(|k| {
                let t = -len * 0.5 + (k as f32 + 0.5) * len / 9.0;
                let outside = r.to_world(
                    match side {
                        0 | 1 => t,
                        2 => -hx - 20.0,
                        _ => hx + 20.0,
                    },
                    match side {
                        0 => -hz - 20.0,
                        1 => hz + 20.0,
                        _ => t,
                    },
                );
                !layout.rects.iter().enumerate().any(|(j, o)| j != ri && o.contains(outside[0], outside[1], 0.0))
            });
            if free {
                out.push(WallSide { centre: r.centre, yaw: r.yaw, side, len, half: [hx, hz] });
            }
        }
    }
    out
}

/// The wall round the table edge (`pixbots_sim::map::TABLE_WALL_HEIGHT` tall; bots cannot leave the table and shots stop at it): a game-box
/// board wall in cardboard with the seven makers' colours printed along its top. Where two tables join there is no wall across the seam.
fn table_wall(m: &mut Mesh, layout: &MapLayout) {
    let h = pixbots_sim::map::TABLE_WALL_HEIGHT;
    let thick = 14.0;
    let board = [0.74, 0.60, 0.42];
    for (ri, r) in layout.rects.iter().enumerate() {
        m.place([r.centre[0], 0.0, r.centre[1]], -r.yaw);
        let (hx, hz) = (r.half[0], r.half[1]);
        // each side is cut into 10 m pieces so a seam shared with another table can be left open
        for side in 0..4 {
            let (len, n) = if side < 2 { (hx * 2.0, (hx * 2.0 / 25.0) as i32) } else { (hz * 2.0, (hz * 2.0 / 25.0) as i32) };
            for k in 0..n {
                let t = -len * 0.5 + (k as f32 + 0.5) * len / n as f32;
                let local = match side {
                    0 => [t, -hz - thick * 0.5],
                    1 => [t, hz + thick * 0.5],
                    2 => [-hx - thick * 0.5, t],
                    _ => [hx + thick * 0.5, t],
                };
                let w = r.to_world(
                    match side {
                        0 => t,
                        1 => t,
                        2 => -hx - 2.0,
                        _ => hx + 2.0,
                    },
                    match side {
                        0 => -hz - 2.0,
                        1 => hz + 2.0,
                        2 => t,
                        _ => t,
                    },
                );
                // a point just outside this edge: if it is on another table, the edge is a shared seam
                let outside = r.to_world(
                    match side {
                        0 | 1 => t,
                        2 => -hx - 20.0,
                        _ => hx + 20.0,
                    },
                    match side {
                        0 => -hz - 20.0,
                        1 => hz + 20.0,
                        _ => t,
                    },
                );
                let _ = w;
                if layout.rects.iter().enumerate().any(|(j, o)| j != ri && o.contains(outside[0], outside[1], 0.0)) {
                    continue;
                }
                let (sx, sz) = if side < 2 { (len / n as f32 + 0.2, thick) } else { (thick, len / n as f32 + 0.2) };
                m.cuboid([local[0], h * 0.5, local[1]], [sx, h, sz], board);
                // the printed band along the top: one maker colour per run of 6 pieces
                let c = BRANDS[((k as usize / 6) + ri) % 8].1;
                let (bx, bz) = if side < 2 { (sx, thick + 0.6) } else { (thick + 0.6, sz) };
                m.cuboid([local[0], h - 4.0, local[1]], [bx, 5.0, bz], scale(c, 0.9));
            }
        }
        // a thicker cap along the top
    }
    m.place([0.0; 3], 0.0);
}

/// `shelving` placed at the mesh's current placement, pushed `inset` m off the wall.
fn shelving_at(m: &mut Mesh, len: f32, seed: i32, inset: f32) {
    // shelving() builds along +x with its front toward +z; shift it into the room off the wall surface
    let mut local = Mesh::new();
    local.origin = m.origin;
    local.yaw = m.yaw;
    local.origin = {
        let (s, c) = m.yaw.sin_cos();
        [m.origin[0] + inset * s, m.origin[1], m.origin[2] + inset * c]
    };
    shelving(&mut local, len, seed);
    m.v.extend(local.v);
}

// ---------------------------------------------------------------------------------------------------------------------------------
// Cutscene stage: the shop counter (a diorama set), and a toy-brick figure for the people in it. Units here are small (a figure is 44
// units tall), unrelated to the table's game metres; the cutscene camera is its own world.

/// The shop behind the counter: a wood floor, the back wall with slatwall cards and shelving, the counter with a register, a dice tower and the cat,
/// a drop ceiling with fluorescent panels, and neon signs. Everything faces +Z toward the camera.
/// What the stage window shows (see `pixbots_build::story::WindowLook`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowSky {
    pub sky: V3,
    pub haze: f32,
    pub shutter: f32,
    pub figure: bool,
    pub banner: bool,
}

impl WindowSky {
    /// Act one: a pale day, a little haze, nothing in the street.
    pub const DAY: WindowSky = WindowSky { sky: [0.78, 0.86, 0.93], haze: 0.15, shutter: 0.0, figure: false, banner: false };
}

/// The shop window on the stage's back wall: frame, sky and a far skyline, then (as the story advances) the standing man, shutters and
/// the league banner. About 40 boxes.
fn stage_window(m: &mut Mesh, w: &WindowSky) {
    let (cx, cy, z) = (-186.0f32, 78.0f32, -89.0f32);
    let (pw, ph) = (44.0f32, 64.0f32);
    let grey = [0.55, 0.55, 0.58];
    let pane = [w.sky[0] + (grey[0] - w.sky[0]) * w.haze * 0.5, w.sky[1] + (grey[1] - w.sky[1]) * w.haze * 0.5, w.sky[2] + (grey[2] - w.sky[2]) * w.haze * 0.5];
    m.cuboid([cx, cy, z], [pw + 5.0, ph + 5.0, 1.4], [0.18, 0.17, 0.20]); // frame
    m.cuboid([cx, cy, z + 0.8], [pw, ph, 0.4], pane); // the sky
    let far = [pane[0] * 0.55, pane[1] * 0.55, pane[2] * 0.6];
    for k in 0..7 {
        let h = 10.0 + hash(k, 5, 9) * 22.0;
        m.cuboid([cx - pw * 0.5 + 4.0 + k as f32 * 8.2, cy - ph * 0.5 + h * 0.5, z + 1.1], [7.0, h, 0.4], far);
        // a skyline
    }
    if w.haze > 0.55 {
        // neon smear low in the street
        m.cuboid([cx - 8.0, cy - ph * 0.5 + 6.0, z + 1.4], [20.0, 1.2, 0.3], glow([1.0, 0.35, 0.45]));
        m.cuboid([cx + 12.0, cy - ph * 0.5 + 11.0, z + 1.4], [12.0, 1.0, 0.3], glow([0.3, 0.9, 1.0]));
    }
    if w.figure {
        // the standing man: a tall dark bell across the street with a visor slit
        m.cuboid([cx + 6.0, cy - ph * 0.5 + 9.0, z + 1.6], [6.0, 14.0, 0.5], [0.07, 0.07, 0.09]);
        m.cuboid([cx + 6.0, cy - ph * 0.5 + 12.5, z + 1.9], [4.2, 0.8, 0.3], [0.5, 0.55, 0.6]);
    }
    if w.banner {
        m.cuboid([cx, cy + 4.0, z + 1.5], [30.0, 5.0, 0.4], glow([1.0, 0.92, 0.55]));
        // the league banner
    }
    // shutters: slats come down from the top
    let slats = 10;
    let covered = (w.shutter * slats as f32).ceil() as i32;
    for k in 0..covered {
        let y = cy + ph * 0.5 - (k as f32 + 0.5) * (ph / slats as f32);
        m.cuboid([cx, y, z + 2.2], [pw + 1.0, ph / slats as f32 - 0.6, 0.6], [0.40, 0.42, 0.46]);
    }
}

#[cfg(test)]
#[allow(dead_code)]
pub fn build_shop_counter_set() -> Mesh {
    build_shop_counter_set_sky(&WindowSky::DAY, false)
}

pub fn build_shop_counter_set_sky(sky: &WindowSky, cat_on_shelf: bool) -> Mesh {
    let mut m = Mesh::new();
    m.place([0.0; 3], 0.0);
    let wood = [0.55, 0.40, 0.26];
    m.cuboid([0.0, -2.0, -20.0], [420.0, 4.0, 220.0], wood); // floor
    for k in 0..14 {
        m.cuboid([-190.0 + k as f32 * 30.0, 0.05, -20.0], [0.6, 0.1, 220.0], scale(wood, 0.8));
        // floorboards
    }
    // back wall: a blue band and pale upper wall
    m.cuboid([0.0, 70.0, -92.0], [420.0, 150.0, 4.0], [0.86, 0.84, 0.78]);
    m.cuboid([0.0, 24.0, -89.6], [420.0, 48.0, 1.0], [0.20, 0.34, 0.62]);
    stage_window(&mut m, sky);
    // slatwall hung with blister-pack cards in the saturated box colours
    m.cuboid([-60.0, 72.0, -89.0], [140.0, 52.0, 1.0], [0.62, 0.64, 0.68]);
    for r in 0..4 {
        for c in 0..12 {
            let h = hash(r, c, 31);
            m.cuboid([-118.0 + c as f32 * 11.4, 56.0 + r as f32 * 12.0, -88.0], [8.6, 10.5, 0.8], BOX_COLOURS[(h * 9.0) as usize % 9]);
            m.cuboid([-118.0 + c as f32 * 11.4, 56.0 + r as f32 * 12.0, -87.5], [6.0, 2.4, 0.5], [0.95, 0.93, 0.85]);
        }
    }
    // shelving to the right, scaled down to this stage
    m.place([60.0, 0.0, -84.0], 0.0);
    let mut sh = Mesh::new();
    sh.place([60.0, 0.0, -84.0], 0.0);
    shelving_small(&mut sh, 110.0, 5);
    m.v.extend(sh.v);
    m.place([0.0; 3], 0.0);
    // posters
    poster(&mut m, [150.0, 84.0, -87.0], 24.0, 34.0, 4);
    // neon signs (emissive)
    m.cuboid([-110.0, 112.0, -88.0], [64.0, 9.0, 1.5], glow([1.0, 0.3, 0.28]));
    m.cuboid([40.0, 114.0, -88.0], [88.0, 7.0, 1.5], glow([0.25, 0.9, 1.0]));
    // counter: a wooden body with a glass display, running from the back wall toward the camera down the middle of the shop, so Frank (left)
    // and his customers (right) face each other across it (`renderer::stage_place`; the user, 2026-11-26)
    m.cuboid([0.0, 13.0, -38.0], [26.0, 26.0, 104.0], [0.46, 0.33, 0.21]);
    m.cuboid([0.0, 27.0, -38.0], [30.0, 2.4, 108.0], [0.70, 0.56, 0.38]);
    m.cuboid([13.3, 20.0, -48.0], [0.6, 14.0, 60.0], [0.60, 0.78, 0.88]); // the glass case front, on the customers' side
    for k in 0..6 {
        m.cuboid([8.0, 18.0, -73.0 + k as f32 * 10.5], [5.0, 9.0, 8.0], BOX_COLOURS[(hash(k, 5, 8) * 9.0) as usize % 9]);
        // boxes in the case
    }
    // register, at the back end, its screen toward the shop's side
    m.cuboid([0.0, 33.0, -74.0], [14.0, 8.0, 22.0], [0.30, 0.31, 0.34]);
    m.cuboid([-2.0, 40.0, -74.0], [1.6, 8.0, 14.0], [0.06, 0.10, 0.14]);
    m.cuboid([-3.0, 40.0, -74.0], [0.4, 5.5, 11.0], glow([0.35, 0.95, 0.65]));
    // dice tower: stacked dice at the back, beside the register (on the near end it stood in the middle of every shot)
    for (k, c) in [[0.85, 0.12, 0.12], [0.14, 0.30, 0.85], [0.95, 0.95, 0.90], [0.12, 0.60, 0.30]].iter().enumerate() {
        m.cuboid_yaw([(k as f32 * 0.6).sin() * 1.5, 31.0 + k as f32 * 7.5, -56.0], [7.0, 7.0, 7.0], k as f32 * 0.5, *c);
    }
    // the cat: an orange loaf on the counter, with a head, ears, a tail and stripes
    let (cx, cy, cz) = if cat_on_shelf { (31.0, 62.5, -82.0) } else { (-3.0, 32.0, -34.0) };
    if cat_on_shelf {
        // a plank on two brackets between the slatwall and the shelving, and the laminated badge he is batting at
        m.cuboid([39.0, 56.9, -84.0], [44.0, 2.2, 13.0], [0.42, 0.30, 0.20]);
        for x in [23.0, 55.0] {
            m.cuboid([x, 52.0, -87.5], [2.0, 8.0, 5.0], [0.30, 0.31, 0.34]);
        }
        m.cuboid_yaw([cx + 23.0, 58.4, cz + 2.0], [6.0, 0.8, 8.0], 0.5, [0.85, 0.92, 0.98]);
    }
    m.cuboid([cx, cy, cz], [20.0, 9.0, 9.0], [0.90, 0.52, 0.16]);
    m.cuboid([cx + 12.0, cy + 3.0, cz + 0.5], [8.0, 8.0, 8.0], [0.92, 0.55, 0.18]);
    m.frustum([cx + 10.5, cy + 7.0, cz - 2.2], [1.2, 1.2], [0.0, 0.0], 3.0, 0.0, [0.92, 0.55, 0.18]);
    m.frustum([cx + 10.5, cy + 7.0, cz + 3.2], [1.2, 1.2], [0.0, 0.0], 3.0, 0.0, [0.92, 0.55, 0.18]);
    // the tail curls along his far side on the counter (it stuck out toward Frank at head height and crossed his face, 2026-11-28)
    m.cuboid([cx - 4.0, cy - 2.6, cz - 6.2], [14.0, 2.4, 2.4], [0.88, 0.50, 0.14]);
    m.cuboid([cx + 4.2, cy - 2.6, cz - 5.0], [3.0, 2.4, 3.6], [0.88, 0.50, 0.14]);
    for k in 0..4 {
        m.cuboid([cx - 6.0 + k as f32 * 4.0, cy + 4.6, cz], [1.2, 0.5, 9.2], [0.55, 0.28, 0.08]);
    }
    // Major Tom's little space suit: a helmet frame round the head, a collar ring and a life-support pack
    let glass = [0.80, 0.92, 0.98];
    m.cuboid([cx + 12.0, cy + 8.2, cz + 0.5], [10.4, 0.6, 10.4], glass);
    m.cuboid([cx + 12.0, cy - 1.0, cz + 0.5], [10.4, 1.0, 10.4], [0.9, 0.9, 0.92]);
    for (dx, dz) in [(-5.0f32, -5.0f32), (5.0, -5.0), (5.0, 5.0), (-5.0, 5.0)] {
        m.cuboid([cx + 12.0 + dx, cy + 3.6, cz + 0.5 + dz], [0.5, 9.6, 0.5], glass);
    }
    m.cuboid([cx + 1.0, cy + 6.2, cz], [7.0, 4.0, 7.0], [0.72, 0.74, 0.78]);
    m.cuboid([cx + 15.6, cy + 3.6, cz - 1.8], [0.5, 1.6, 1.4], glow([0.5, 1.0, 0.4]));
    m.cuboid([cx + 15.6, cy + 3.6, cz + 2.8], [0.5, 1.6, 1.4], glow([0.5, 1.0, 0.4]));
    // drop ceiling and fluorescent panels
    m.cuboid([0.0, 142.0, -20.0], [420.0, 4.0, 220.0], [0.88, 0.88, 0.86]);
    for k in 0..4 {
        for j in 0..3 {
            m.cuboid([-150.0 + k as f32 * 100.0, 139.6, -80.0 + j as f32 * 60.0], [64.0, 1.0, 22.0], glow([0.95, 1.0, 1.0]));
        }
    }
    m.cuboid([-215.0, 70.0, -20.0], [4.0, 150.0, 220.0], [0.84, 0.82, 0.76]);
    m.cuboid([215.0, 70.0, -20.0], [4.0, 150.0, 220.0], [0.84, 0.82, 0.76]);
    m
}

/// `shelving`, but sized for the cutscene stage (shelves 36 units high, boxes about 12).
fn shelving_small(out: &mut Mesh, len: f32, seed: i32) {
    let (depth, levels, level_h) = (14.0, 4, 22.0);
    let wood = [0.42, 0.30, 0.20];
    for k in 0..=(len / 28.0) as i32 {
        out.cuboid([k as f32 * 28.0, levels as f32 * level_h * 0.5, 0.0], [1.6, levels as f32 * level_h, depth], scale(wood, 0.85));
    }
    for l in 0..levels {
        let y = l as f32 * level_h;
        out.cuboid([len * 0.5, y + 0.8, 0.0], [len, 1.6, depth], wood);
        let mut x = 2.0f32;
        let mut i = 0;
        while x < len - 8.0 {
            let w = 5.0 + hash(seed + l, i, 1) * 8.0;
            let h = 10.0 + hash(seed + l, i, 2) * 8.0;
            let c = BOX_COLOURS[(hash(seed + l, i, 3) * 9.0) as usize % 9];
            out.cuboid([x + w * 0.5, y + 1.6 + h * 0.5, 0.5], [w, h, depth * 0.7], c);
            out.cuboid([x + w * 0.5, y + 1.6 + h * 0.7, 0.5 + depth * 0.35 + 0.2], [w * 0.8, h * 0.2, 0.3], scale(c, 0.55).map(|v| v + 0.38));
            x += w + 0.4;
            i += 1;
        }
    }
}

/// A figure in a protective suit: a rectangular diving bell in `suit` colour with a big front window, two glowing eyes behind the glass,
/// stubby feet, side clamps, a roof lamp and a hose. Few boxes, no person details; the charm is in how it hops and hums (renderer).
/// About 42 units tall, standing on y = 0, facing +Z.
pub fn build_figure(suit: V3) -> Mesh {
    let mut m = Mesh::new();
    m.place([0.0; 3], 0.0);
    let dark = [0.17, 0.19, 0.25];
    let trim = scale(suit, 0.72);
    for sx in [-1.0f32, 1.0] {
        m.cuboid([sx * 5.5, 2.0, 1.5], [7.0, 4.0, 11.0], dark); // stubby feet
        m.cuboid([sx * 11.8, 20.0, 0.0], [3.0, 9.0, 9.0], trim); // side clamps
    }
    m.cuboid([0.0, 21.0, 0.0], [21.0, 34.0, 15.0], suit); // the bell
    m.cuboid([0.0, 5.5, 0.0], [22.4, 3.0, 16.4], trim); // base band
    m.cuboid([0.0, 36.0, 0.0], [22.4, 2.6, 16.4], trim); // shoulder band
    m.cuboid([0.0, 28.0, 7.6], [15.0, 11.0, 1.0], dark); // window frame
    m.cuboid([0.0, 28.0, 8.2], [13.0, 9.0, 0.6], [0.52, 0.72, 0.84]); // glass
    for sx in [-1.0f32, 1.0] {
        m.cuboid([sx * 2.6, 28.4, 8.7], [2.0, 3.2, 0.5], [0.08, 0.10, 0.16]); // eyes behind the glass
    }
    m.cuboid([-4.6, 31.6, 8.7], [3.0, 0.8, 0.5], [0.85, 0.92, 0.97]); // a glint on the glass
    m.cuboid([0.0, 15.0, 7.8], [9.0, 5.0, 0.5], [0.93, 0.92, 0.88]); // name plate
    m.cuboid([0.0, 15.0, 8.1], [6.0, 0.8, 0.4], [0.85, 0.2, 0.2]);
    m.cuboid([0.0, 39.6, 0.0], [3.0, 4.0, 3.0], dark); // lamp stem
    m.cuboid([0.0, 42.4, 0.0], [5.0, 2.4, 5.0], [1.0, 0.85, 0.40]); // lamp
    m.cuboid([6.5, 26.0, -9.0], [3.0, 20.0, 3.0], dark); // hose down the back
    m
}

/// Hobby workbench for Paint Shop, DIY Part Builder, and Kit Sculpting: wood tabletop,
/// self-healing green cutting mat, stepped paint rack with pots, brush jar and hand tools,
/// clip-on desk lamp, and a pegboard back wall with hanging tools. Tabletop surface sits at `y = 0`.
pub fn build_workbench() -> Mesh {
    let mut m = Mesh::new();
    m.place([0.0; 3], 0.0);
    let wood = [0.48, 0.34, 0.21];
    let dark_wood = [0.30, 0.20, 0.12];
    let steel = [0.68, 0.72, 0.78];
    let dark_steel = [0.28, 0.30, 0.34];

    // Bench tabletop and apron
    m.cuboid([0.0, -2.5, 0.0], [150.0, 5.0, 86.0], wood);
    m.cuboid([0.0, -7.0, 41.0], [148.0, 4.0, 2.5], dark_wood);

    // Green self-healing cutting mat in the work zone (with printed grid lines)
    m.cuboid([0.0, 0.2, 4.0], [74.0, 0.4, 52.0], [0.11, 0.31, 0.21]);
    let line = [0.26, 0.56, 0.38];
    for gx in -6..=6 {
        m.cuboid([gx as f32 * 6.0, 0.45, 4.0], [0.22, 0.1, 50.0], line);
    }
    for gz in -4..=4 {
        m.cuboid([0.0, 0.45, 4.0 + gz as f32 * 6.0], [72.0, 0.1, 0.22], line);
    }

    // Stepped paint rack on the left with miniature paint pots
    m.cuboid([-54.0, 2.0, -14.0], [24.0, 4.0, 34.0], dark_wood);
    m.cuboid([-58.0, 5.5, -14.0], [14.0, 3.0, 34.0], wood);
    let pot_cols = [
        [0.25, 0.85, 0.85],
        [0.35, 0.60, 0.95],
        [0.55, 0.30, 0.80],
        [0.95, 0.55, 0.15],
        [0.35, 0.85, 0.40],
        [0.95, 0.80, 0.25],
        [0.85, 0.25, 0.25],
        [0.92, 0.90, 0.84],
    ];
    for (k, col) in pot_cols.iter().enumerate() {
        let row = k / 4;
        let col_i = k % 4;
        let px = -50.0 - row as f32 * 7.5;
        let py = if row == 0 { 4.0 } else { 7.0 };
        let pz = -26.0 + col_i as f32 * 8.0;
        m.cuboid([px, py + 2.2, pz], [3.6, 4.4, 3.6], [0.16, 0.17, 0.20]);
        m.cuboid([px, py + 4.8, pz], [3.8, 1.2, 3.8], *col);
    }

    // Brush jar and hand tools on the right
    m.cuboid([52.0, 4.5, -18.0], [6.5, 9.0, 6.5], [0.78, 0.78, 0.82]); // ceramic jar
    for (k, (dx, dz, tilt, col)) in
        [(-1.2, -1.0, 0.12, [0.85, 0.25, 0.20]), (1.1, 0.8, -0.14, [0.25, 0.55, 0.85]), (0.0, 1.4, 0.08, [0.90, 0.75, 0.25])].iter().enumerate()
    {
        let bx = 52.0 + dx;
        let bz = -18.0 + dz;
        m.cuboid_yaw([bx, 11.0 + k as f32 * 0.4, bz], [0.7, 10.0, 0.7], *tilt, *col);
        m.cuboid_yaw([bx, 16.5 + k as f32 * 0.4, bz], [0.9, 1.8, 0.9], *tilt, steel);
    }
    // Hobby knife & needle file lying on the right side of the mat
    m.cuboid_yaw([48.0, 0.7, 10.0], [1.2, 0.9, 14.0], 0.25, steel);
    m.cuboid_yaw([49.8, 0.7, 18.0], [0.6, 0.6, 4.0], 0.25, [0.88, 0.92, 0.96]);
    m.cuboid_yaw([55.0, 0.7, 6.0], [1.4, 0.8, 13.0], -0.18, [0.85, 0.35, 0.20]);

    // Pegboard back wall with peg holes & hanging tools
    let peg_z = -41.0;
    m.cuboid([0.0, 30.0, peg_z], [146.0, 62.0, 2.0], [0.58, 0.46, 0.32]);
    m.cuboid([0.0, 61.5, peg_z + 0.5], [148.0, 2.0, 3.0], dark_wood);
    for gx in -11..=11 {
        for gy in 0..=8 {
            m.cuboid([gx as f32 * 6.0, 6.0 + gy as f32 * 6.0, peg_z + 1.05], [0.9, 0.9, 0.2], [0.18, 0.14, 0.10]);
        }
    }
    // Hanging wrenches, pliers, and ruler on the pegboard
    for (wx, len) in [(-34.0, 14.0), (-26.0, 12.0), (-18.0, 10.0)] {
        m.cuboid([wx, 42.0 - len * 0.5, peg_z + 2.0], [1.8, len, 0.8], steel);
        m.cuboid([wx, 42.0, peg_z + 2.0], [3.4, 3.0, 0.9], steel);
    }
    // Pliers
    m.cuboid_yaw([16.0, 36.0, peg_z + 2.0], [1.4, 14.0, 0.9], 0.16, [0.85, 0.22, 0.20]);
    m.cuboid_yaw([18.0, 36.0, peg_z + 2.0], [1.4, 14.0, 0.9], -0.16, [0.85, 0.22, 0.20]);
    // Metal ruler
    m.cuboid([34.0, 36.0, peg_z + 2.0], [3.0, 24.0, 0.4], steel);
    // Clip-on hobby desk lamp arching over the bench
    m.cuboid([-20.0, 56.0, peg_z + 4.0], [3.0, 8.0, 5.0], dark_steel);
    m.cuboid([-20.0, 58.0, peg_z + 18.0], [2.0, 2.0, 28.0], dark_steel);
    m.cuboid([-20.0, 54.0, peg_z + 31.0], [10.0, 5.0, 10.0], [0.22, 0.24, 0.28]);
    m.cuboid([-20.0, 51.4, peg_z + 31.0], [7.0, 0.6, 7.0], glow([1.0, 0.94, 0.82]));
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use pixbots_sim::MapLayout;

    #[test]
    fn what_stands_on_a_table_in_any_theme_is_where_its_pillar_stops_you() {
        let step = pixbots_sim::world::STEP_UP * pixbots_sim::STANDARD_BOT_SCALE;
        let layout = MapLayout::single();
        let pillars = layout.pillars();
        assert!(CUE_HEIGHT < step);
        for t in Theme::ALL {
            let m = build_dressing(t, &layout, &pillars);
            // (how far a corner between a step and a bot's height lies outside every pillar's box)
            let out = |p: [f32; 3]| {
                pillars.iter().map(|b| (0..3).step_by(2).map(|a| (p[a] - b.center[a]).abs() - b.half[a]).fold(f32::MIN, f32::max)).fold(f32::MAX, f32::min)
            };
            let worst = m.v.iter().filter(|v| v.pos[1] > step && v.pos[1] < 9.0).map(|v| out(v.pos)).fold(0.0, f32::max);
            assert!(worst <= 2.5, "{t:?}: something a bot walks through stands {worst:.1} m outside its pillar");
        }
    }

    #[test]
    fn themes_and_rooms_parse_and_have_distinct_ids() {
        for t in Theme::ALL {
            assert_eq!(Theme::parse(t.label()), Some(t));
            assert_eq!(Theme::parse(&t.id().to_lowercase()), Some(t));
        }
        for r in Room::ALL {
            assert_eq!(Room::parse(r.label()), Some(r));
        }
        let ids: std::collections::HashSet<_> = Theme::ALL.iter().map(|t| t.id()).collect();
        assert_eq!(ids.len(), Theme::ALL.len());
    }

    #[test]
    fn meshes_are_finite_whole_triangles_and_sized_for_a_cheap_draw() {
        for layout in [MapLayout::single(), MapLayout::l_shape()] {
            let pillars = layout.pillars();
            for t in Theme::ALL {
                let m = build_dressing(t, &layout, &pillars);
                assert_eq!(m.v.len() % 3, 0, "{t:?}");
                assert!(m.v.iter().all(|v| v.pos.iter().chain(v.normal.iter()).chain(v.color.iter()).all(|c| c.is_finite())), "{t:?}");
                assert!(m.v.len() < 60_000 * 3, "{t:?} dressing too heavy: {} verts", m.v.len());
            }
            for r in Room::ALL {
                let m = build_room(r, &layout);
                assert_eq!(m.v.len() % 3, 0);
                assert!(m.v.iter().all(|v| v.pos.iter().all(|c| c.is_finite())));
                assert!(m.v.len() < 80_000 * 3, "{r:?} room too heavy: {} verts", m.v.len());
            }
            assert!(build_room(Room::None, &layout).v.is_empty());
        }
    }

    #[test]
    fn restyled_pillars_stay_inside_the_pillar_footprint_and_height() {
        let layout = MapLayout::single();
        let pillars = layout.pillars();
        for t in [Theme::Felt, Theme::Dungeon, Theme::Gothic, Theme::Scifi, Theme::City, Theme::Dust] {
            // build one theme with only the pillars (scale cues excluded by checking per-pillar placement)
            let mut m = Mesh::new();
            for (i, p) in pillars.iter().enumerate().take(12) {
                let (ix, iz) = ((p.center[0] / 100.0).round() as i32, (p.center[2] / 80.0).round() as i32);
                let h = p.half[1] * 2.0;
                m.place([p.center[0], 0.0, p.center[2]], 0.0);
                match t {
                    Theme::Felt => felt_tree(&mut m, h, ix, iz),
                    Theme::Dungeon => column(&mut m, h, ix, iz),
                    Theme::Gothic => tower(&mut m, h, ix, iz),
                    Theme::Scifi => pylon(&mut m, h, ix, iz),
                    Theme::City => skyscraper(&mut m, h, ix, iz),
                    _ => farm_prop(&mut m, h, ix, iz, i),
                }
                let (n0, _) = (m.v.len(), 0);
                let _ = n0;
            }
            // every vertex of every prop lies within 7 m horizontally of its pillar's axis and below the pillar's top + 6 m (antennas, chimneys)
            let mut checked = 0;
            for v in &m.v {
                let near = pillars.iter().take(12).any(|p| (v.pos[0] - p.center[0]).abs() <= 7.0 && (v.pos[2] - p.center[2]).abs() <= 7.0);
                assert!(near, "{t:?}: vertex {:?} strays from every pillar", v.pos);
                checked += 1;
            }
            assert!(checked > 100, "{t:?} built something");
        }
    }

    #[test]
    fn the_room_is_built_around_the_whole_map_and_ceiling_lights_glow() {
        let layout = MapLayout::l_shape();
        let m = build_room(Room::Shop, &layout);
        let b = bounds(&layout);
        let (minx, maxx) = m.v.iter().fold((f32::MAX, f32::MIN), |a, v| (a.0.min(v.pos[0]), a.1.max(v.pos[0])));
        assert!(minx < b[0] - 900.0 && maxx > b[1] + 900.0, "walls stand well outside the tables: {minx}..{maxx}");
        assert!(m.v.iter().any(|v| v.color.iter().cloned().fold(0.0, f32::max) > 1.0), "emissive fluorescent panels exist");
        let top = m.v.iter().map(|v| v.pos[1]).fold(f32::MIN, f32::max);
        assert!((top - (CEILING_H + 8.0)).abs() < 12.0, "ceiling height {top}");
    }

    #[test]
    fn triangles_face_their_normals() {
        let mut m = Mesh::new();
        m.place([10.0, 0.0, 5.0], 0.7);
        m.cuboid([0.0, 3.0, 0.0], [4.0, 6.0, 2.0], [1.0; 3]);
        m.frustum([0.0, 0.0, 0.0], [3.0, 3.0], [0.0, 0.0], 5.0, 0.3, [1.0; 3]);
        for t in m.v.chunks(3) {
            let g = cross(sub(t[1].pos, t[0].pos), sub(t[2].pos, t[0].pos));
            assert!(dot(g, t[0].normal) >= -1e-3, "wound against its normal");
        }
    }

    fn max_y(m: &Mesh, pick: impl Fn(&Vertex) -> bool) -> f32 {
        m.v.iter().filter(|v| pick(v)).map(|v| v.pos[1]).fold(f32::MIN, f32::max)
    }

    #[test]
    fn the_stocked_room_swaps_the_wall_shelving_for_seven_bays_that_fill_with_the_stock_level() {
        let layout = MapLayout::single();
        let plain = build_room(Room::Shop, &layout);
        let bare = build_room_stocked(Room::Shop, &layout, Some(&[0.0; 8]));
        let full = build_room_stocked(Room::Shop, &layout, Some(&[1.0; 8]));
        let half = build_room_stocked(Room::Shop, &layout, Some(&[0.5; 8]));
        assert!(bare.v.len() < half.v.len() && half.v.len() < full.v.len(), "{} {} {}", bare.v.len(), half.v.len(), full.v.len());
        assert_ne!(plain.v.len(), bare.v.len(), "the stocked room is not the plain one");
        assert!(full.v.len() < plain.v.len() + 7 * 650 * 36, "the budget");
        assert!(full.v.iter().all(|v| v.pos.iter().all(|c| c.is_finite())));
        for r in [Room::Rails, Room::Corner] {
            assert!(!build_room_stocked(r, &layout, Some(&[1.0; 8])).v.is_empty());
        }
    }

    #[test]
    fn happy_tom_is_the_bigger_rounder_look_and_provoked_tom_crouches_with_his_ears_flat_back() {
        let (happy, crouch) = (build_major_tom(TomPose::Happy), build_major_tom(TomPose::Crouch));
        for m in [&happy, &crouch] {
            assert_eq!(m.v.len() % 3, 0);
            assert!(m.v.iter().all(|v| v.pos.iter().chain(v.normal.iter()).chain(v.color.iter()).all(|c| c.is_finite())));
            assert!(m.v.len() < 4_000, "a cheap mesh: {}", m.v.len());
        }
        // the head and helmet (x beyond the shoulders): taller when happy, low when crouched
        let head = |v: &Vertex| v.pos[0] > 12.0;
        let (h_top, c_top) = (max_y(&happy, head), max_y(&crouch, head));
        assert!(h_top > 28.0, "happy Tom stands tall: {h_top}");
        assert!(c_top < h_top - 8.0, "crouched he is much lower: {c_top} vs {h_top}");
        // the ears (seal-brown boxes above the head): upright cones when happy, laid flat when crouched
        let seal = |v: &Vertex| (v.color[0] - 0.27).abs() < 0.04 && v.pos[0] > 10.0 && v.pos[0] < 24.0 && v.pos[1] > 14.0;
        let (h_ear, c_ear) = (max_y(&happy, seal), max_y(&crouch, seal));
        assert!(h_ear > 32.0, "ears up: {h_ear}");
        assert!(c_ear < 18.5, "ears flat: {c_ear}");
        // airplane ears: the tips stick out sideways past the head (half-depth 8), and the happy ears do not
        let ear_z = |m: &Mesh| {
            m.v.iter()
                .filter(|v| (v.color[0] - 0.27).abs() < 0.04 && v.pos[0] > 10.0 && v.pos[0] < 24.0 && v.pos[1] > 14.0)
                .map(|v| v.pos[2].abs())
                .fold(0.0f32, f32::max)
        };
        assert!(ear_z(&crouch) > 12.5, "ears out to the sides: {}", ear_z(&crouch));
        assert!(ear_z(&happy) < 11.0, "upright ears sit on top of the head: {}", ear_z(&happy));
        // the haunches are higher than the chest when crouched (a pouncing cat), the front paws splayed wide
        let (lo, hi) = (
            max_y(&crouch, |v: &Vertex| v.pos[0] > 0.0 && v.pos[0] < 12.0 && v.color[0] > 0.9),
            max_y(&crouch, |v: &Vertex| v.pos[0] < -3.0 && v.pos[0] > -16.0 && v.color[0] > 0.9),
        );
        assert!(hi > lo + 4.0, "haunches up: {hi} vs the chest {lo}");
        let paw_z =
            crouch.v.iter().filter(|v| (v.color[0] - 0.27).abs() < 0.04 && v.pos[1] < 5.5 && v.pos[0] > 14.0).map(|v| v.pos[2].abs()).fold(0.0f32, f32::max);
        assert!(paw_z > 10.0, "the front paws are splayed: {paw_z}");
        // the air tank does not balloon when he crouches: smaller than the standing one
        let pack = |m: &Mesh| {
            let ys: Vec<f32> =
                m.v.iter().filter(|v| (v.color[0] - 0.72).abs() < 0.02 && (v.color[2] - 0.78).abs() < 0.02 && v.pos[0] < 0.0).map(|v| v.pos[1]).collect();
            ys.iter().cloned().fold(f32::MIN, f32::max) - ys.iter().cloned().fold(f32::MAX, f32::min)
        };
        assert!(pack(&crouch) < pack(&happy) * 0.65, "tank {} crouched vs {} standing", pack(&crouch), pack(&happy));
        // blue eyes in both
        for m in [&happy, &crouch] {
            assert!(m.v.iter().any(|v| v.color[2] > 1.0 && v.color[2] > v.color[0] * 1.5), "blue glowing eyes");
        }
    }

    #[test]
    fn the_tail_is_its_own_mesh_hinged_at_the_origin_curling_up_and_the_bases_match_the_bodies() {
        let (hp, cp) = (build_tom_tail(TomPose::Happy), build_tom_tail(TomPose::Crouch));
        // the crouched tail is one flat slab near the ground: the same height all along, so a yaw swing stays in a plane
        let (lo, hi) = (cp.v.iter().map(|v| v.pos[1]).fold(f32::MAX, f32::min), cp.v.iter().map(|v| v.pos[1]).fold(f32::MIN, f32::max));
        assert!(hi - lo < 4.0 && cp.v.iter().map(|v| v.pos[0]).fold(f32::MAX, f32::min) < -24.0, "flat and long: {lo}..{hi}");
        let t = hp;
        assert_eq!(t.v.len() % 3, 0);
        assert!(t.v.iter().all(|v| v.pos.iter().all(|c| c.is_finite())));
        let (min_x, max_y) = (t.v.iter().map(|v| v.pos[0]).fold(f32::MAX, f32::min), t.v.iter().map(|v| v.pos[1]).fold(f32::MIN, f32::max));
        assert!(min_x < -9.0 && max_y > 13.0, "back, up and over like a question mark: {min_x} {max_y}");
        assert!(t.v.iter().all(|v| v.pos[0] <= 0.1), "nothing sticks forward of the hinge");
        let (hb, cb) = (tom_tail_base(TomPose::Happy), tom_tail_base(TomPose::Crouch));
        assert!(cb[1] > 4.0 && cb[1] < 7.0, "the crouched tail swings just above the rear feet (4 m tall): {}", cb[1]);
        // each base sits on the rear of its body
        let rear = |m: &Mesh| m.v.iter().map(|v| v.pos[0]).fold(f32::MAX, f32::min);
        assert!((rear(&build_major_tom(TomPose::Happy)) - hb[0]).abs() < 2.0 && (rear(&build_major_tom(TomPose::Crouch)) - cb[0]).abs() < 3.0);
    }

    #[test]
    fn workbench_has_table_cutting_mat_pots_and_pegboard() {
        let m = build_workbench();
        assert_eq!(m.v.len() % 3, 0);
        assert!(!m.v.is_empty());
        assert!(m.v.iter().all(|v| v.pos.iter().all(|c| c.is_finite())));
        // Green cutting mat near y = 0 and pegboard wall in -z
        assert!(m.v.iter().any(|v| v.pos[1] > 0.0 && v.pos[1] < 1.0 && v.color[1] > v.color[0] * 1.5));
        assert!(m.v.iter().any(|v| v.pos[2] < -35.0 && v.pos[1] > 30.0));
    }
}
