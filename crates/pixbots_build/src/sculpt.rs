//! Kit sculpting: basic 3D shapes (cylinder, box, sphere, cone, wedge) with end tapering and
//! push/pull/round/square sculpting brushes that attach onto any bot part/kit plate.

use crate::mesh::{PartMesh, Vertex};
use crate::model::BodySlot;
use pixbots_dmath::Det as _;
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;
use std::path::PathBuf;

/// How far from the bot's feet a piece may sit, in metres. (It was 16, which refused every piece on a head, a backpack or a chest: they sit 10 to 40 m up. They
/// were saved and then, at the next start, the whole file was refused.)
pub const MAX_POS: f32 = 64.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum SculptShape {
    Cylinder,
    Box,
    Sphere,
    Cone,
    Wedge,
}

impl SculptShape {
    pub const ALL: [SculptShape; 5] = [SculptShape::Cylinder, SculptShape::Box, SculptShape::Sphere, SculptShape::Cone, SculptShape::Wedge];

    pub fn name(self) -> &'static str {
        match self {
            SculptShape::Cylinder => "CYLINDER",
            SculptShape::Box => "BOX",
            SculptShape::Sphere => "SPHERE",
            SculptShape::Cone => "CONE",
            SculptShape::Wedge => "WEDGE",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SculptBrush {
    Pull,
    Push,
    Inflate,
    Flatten,
    Pinch,
    Grab,
    Round,
    Square,
    Move,
}

impl SculptBrush {
    pub const ALL: [SculptBrush; 9] = [
        SculptBrush::Pull,
        SculptBrush::Push,
        SculptBrush::Inflate,
        SculptBrush::Flatten,
        SculptBrush::Pinch,
        SculptBrush::Grab,
        SculptBrush::Round,
        SculptBrush::Square,
        SculptBrush::Move,
    ];

    pub fn name(self) -> &'static str {
        match self {
            SculptBrush::Pull => "PULL",
            SculptBrush::Push => "PUSH",
            SculptBrush::Inflate => "INFLATE",
            SculptBrush::Flatten => "FLATTEN",
            SculptBrush::Pinch => "PINCH",
            SculptBrush::Grab => "GRAB",
            SculptBrush::Round => "ROUND",
            SculptBrush::Square => "SQUARE",
            SculptBrush::Move => "MOVE / LAY",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SculptPiece {
    #[serde(with = "slot_serde")]
    pub slot: BodySlot,
    pub shape: SculptShape,
    pub pos: [f32; 3],
    pub rot: [f32; 3],
    pub scale: [f32; 3],
    pub taper_top: f32,
    pub taper_bottom: f32,
    pub color: [f32; 3],
    pub verts: Vec<[f32; 3]>,
    pub tris: Vec<[u32; 3]>,
}

impl SculptPiece {
    pub fn new(slot: BodySlot, shape: SculptShape, color: [f32; 3]) -> Self {
        let mut p = Self {
            slot,
            shape,
            pos: [0.0, 0.0, -1.6],
            rot: [0.0, 0.0, 0.0],
            scale: [1.4, 2.2, 1.4],
            taper_top: 1.0,
            taper_bottom: 1.0,
            color,
            verts: Vec::new(),
            tris: Vec::new(),
        };
        p.rebuild_shape();
        p
    }

    pub fn set_taper(&mut self, top: f32, bottom: f32) {
        self.taper_top = top.clamp(0.15, 2.0);
        self.taper_bottom = bottom.clamp(0.15, 2.0);
        self.rebuild_shape();
    }

    /// Generate the subdivided base mesh for `self.shape` with `taper_top` and `taper_bottom` applied along local Y.
    pub fn rebuild_shape(&mut self) {
        self.verts.clear();
        self.tris.clear();
        match self.shape {
            SculptShape::Cylinder | SculptShape::Cone => {
                let segs = 16usize;
                let rings = 6usize;
                let top_r = if self.shape == SculptShape::Cone { 0.12 * self.taper_top } else { self.taper_top };
                let bot_r = self.taper_bottom;
                for r in 0..=rings {
                    let v = r as f32 / rings as f32;
                    let y = -1.0 + 2.0 * v;
                    let rad = bot_r + (top_r - bot_r) * v;
                    for s in 0..segs {
                        let a = s as f32 * TAU / segs as f32;
                        self.verts.push([a.dcos() * rad, y, a.dsin() * rad]);
                    }
                }
                for r in 0..rings {
                    for s in 0..segs {
                        let s1 = (s + 1) % segs;
                        let a = (r * segs + s) as u32;
                        let b = (r * segs + s1) as u32;
                        let c = ((r + 1) * segs + s1) as u32;
                        let d = ((r + 1) * segs + s) as u32;
                        self.tris.push([a, c, b]);
                        self.tris.push([a, d, c]);
                    }
                }
                let bot_center = self.verts.len() as u32;
                self.verts.push([0.0, -1.0, 0.0]);
                let top_center = self.verts.len() as u32;
                self.verts.push([0.0, 1.0, 0.0]);
                for s in 0..segs {
                    let s1 = (s + 1) % segs;
                    self.tris.push([bot_center, s as u32, s1 as u32]);
                    let off = (rings * segs) as u32;
                    self.tris.push([top_center, off + s1 as u32, off + s as u32]);
                }
            }
            SculptShape::Sphere => {
                let segs = 16usize;
                let rings = 8usize;
                for r in 0..=rings {
                    let v = r as f32 / rings as f32;
                    let phi = v * std::f32::consts::PI;
                    let y = -phi.dcos();
                    let t = self.taper_bottom + (self.taper_top - self.taper_bottom) * v;
                    let rad = phi.dsin().max(0.02) * t;
                    for s in 0..segs {
                        let a = s as f32 * TAU / segs as f32;
                        self.verts.push([a.dcos() * rad, y, a.dsin() * rad]);
                    }
                }
                for r in 0..rings {
                    for s in 0..segs {
                        let s1 = (s + 1) % segs;
                        let a = (r * segs + s) as u32;
                        let b = (r * segs + s1) as u32;
                        let c = ((r + 1) * segs + s1) as u32;
                        let d = ((r + 1) * segs + s) as u32;
                        self.tris.push([a, c, b]);
                        self.tris.push([a, d, c]);
                    }
                }
            }
            SculptShape::Box | SculptShape::Wedge => {
                // Subdivided 4x4x4 box (or wedge) so brushes can sculpt faces smoothly.
                let n = 4usize;
                let mut add_face = |u_ax: [f32; 3], v_ax: [f32; 3], n_ax: [f32; 3]| {
                    let base = self.verts.len() as u32;
                    for j in 0..=n {
                        let vf = j as f32 / n as f32 * 2.0 - 1.0;
                        for i in 0..=n {
                            let uf = i as f32 / n as f32 * 2.0 - 1.0;
                            let mut p = [u_ax[0] * uf + v_ax[0] * vf + n_ax[0], u_ax[1] * uf + v_ax[1] * vf + n_ax[1], u_ax[2] * uf + v_ax[2] * vf + n_ax[2]];
                            let y01 = (p[1] + 1.0) * 0.5;
                            let t = self.taper_bottom + (self.taper_top - self.taper_bottom) * y01;
                            p[0] *= t;
                            p[2] *= t;
                            if self.shape == SculptShape::Wedge {
                                p[2] *= 1.0 - y01 * 0.85;
                            }
                            self.verts.push(p);
                        }
                    }
                    let stride = (n + 1) as u32;
                    for j in 0..n as u32 {
                        for i in 0..n as u32 {
                            let a = base + j * stride + i;
                            let b = a + 1;
                            let c = a + stride + 1;
                            let d = a + stride;
                            self.tris.push([a, b, c]);
                            self.tris.push([a, c, d]);
                        }
                    }
                };
                add_face([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
                add_face([-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0]);
                add_face([0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]);
                add_face([0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]);
                add_face([1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]);
                add_face([1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]);
            }
        }
    }

    fn rot_point(&self, p: [f32; 3]) -> [f32; 3] {
        let (sx, cx) = self.rot[0].dsin_cos();
        let (sy, cy) = self.rot[1].dsin_cos();
        let (sz, cz) = self.rot[2].dsin_cos();
        let (x0, y0, z0) = (p[0] * self.scale[0], p[1] * self.scale[1], p[2] * self.scale[2]);
        let (y1, z1) = (y0 * cx - z0 * sx, y0 * sx + z0 * cx);
        let (x2, z2) = (x0 * cy + z1 * sy, -x0 * sy + z1 * cy);
        let (x3, y3) = (x2 * cz - y1 * sz, x2 * sz + y1 * cz);
        [x3 + self.pos[0], y3 + self.pos[1], z2 + self.pos[2]]
    }

    /// World-space (part-local) vertex positions.
    pub fn world_verts(&self) -> Vec<[f32; 3]> {
        self.verts.iter().map(|&p| self.rot_point(p)).collect()
    }

    /// A movement in part-local metres as a movement of this piece's own vertices (its turn and size undone).
    pub fn to_own(&self, d: [f32; 3]) -> [f32; 3] {
        let l = inv_rot_dir(self.rot, d);
        [0, 1, 2].map(|k| l[k] / self.scale[k].max(0.1))
    }

    /// Raycast against the transformed triangles of this piece. Returns `(t, hit_pos, normal)`.
    pub fn raycast(&self, origin: [f32; 3], dir: [f32; 3]) -> Option<(f32, [f32; 3], [f32; 3])> {
        let wv = self.world_verts();
        let mut best: Option<(f32, [f32; 3], [f32; 3])> = None;
        for &[ia, ib, ic] in &self.tris {
            let (a, b, c) = (wv[ia as usize], wv[ib as usize], wv[ic as usize]);
            if let Some((t, n)) = ray_tri(origin, dir, a, b, c) {
                if best.is_none_or(|(bt, _, _)| t < bt) {
                    let hit = [origin[0] + dir[0] * t, origin[1] + dir[1] * t, origin[2] + dir[2] * t];
                    best = Some((t, hit, n));
                }
            }
        }
        best
    }

    /// Apply a sculpting brush at `hit_world` with surface `normal_world`.
    /// Set `invert` to reverse directional brushes, or pass `grab_delta` for `SculptBrush::Grab`.
    pub fn apply_brush(
        &mut self,
        brush: SculptBrush,
        hit_world: [f32; 3],
        normal_world: [f32; 3],
        radius: f32,
        strength: f32,
        invert: bool,
        grab_delta: [f32; 3],
    ) {
        if brush == SculptBrush::Move || radius <= 1e-4 {
            return;
        }
        let dir_sign = if invert { -1.0 } else { 1.0 };
        let wv = self.world_verts();
        let inv_n = inv_rot_dir(self.rot, normal_world);
        let inv_grab = inv_rot_dir(self.rot, grab_delta);
        let mut adj: Vec<Vec<usize>> = if brush == SculptBrush::Round { vec![Vec::new(); self.verts.len()] } else { Vec::new() };
        let mut vnorms: Vec<[f32; 3]> = if brush == SculptBrush::Inflate { vec![[0.0; 3]; self.verts.len()] } else { Vec::new() };
        if brush == SculptBrush::Round {
            for &[a, b, c] in &self.tris {
                let (a, b, c) = (a as usize, b as usize, c as usize);
                adj[a].push(b);
                adj[a].push(c);
                adj[b].push(a);
                adj[b].push(c);
                adj[c].push(a);
                adj[c].push(b);
            }
        }
        if brush == SculptBrush::Inflate {
            for &[ia, ib, ic] in &self.tris {
                let (a, b, c) = (ia as usize, ib as usize, ic as usize);
                let n = tri_normal(self.verts[a], self.verts[b], self.verts[c]);
                for idx in [a, b, c] {
                    vnorms[idx][0] += n[0];
                    vnorms[idx][1] += n[1];
                    vnorms[idx][2] += n[2];
                }
            }
            for n in &mut vnorms {
                let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-6);
                *n = [n[0] / l, n[1] / l, n[2] / l];
            }
        }
        let orig = self.verts.clone();
        for (i, wp) in wv.iter().enumerate() {
            let d = ((wp[0] - hit_world[0]).powi(2) + (wp[1] - hit_world[1]).powi(2) + (wp[2] - hit_world[2]).powi(2)).sqrt();
            if d > radius {
                continue;
            }
            let w = (1.0 - d / radius).powi(2);
            match brush {
                SculptBrush::Pull => {
                    for k in 0..3 {
                        self.verts[i][k] += inv_n[k] * strength * w * dir_sign / self.scale[k].max(0.2);
                    }
                }
                SculptBrush::Push => {
                    for k in 0..3 {
                        self.verts[i][k] -= inv_n[k] * strength * w * dir_sign / self.scale[k].max(0.2);
                    }
                }
                SculptBrush::Inflate => {
                    for k in 0..3 {
                        self.verts[i][k] += vnorms[i][k] * strength * w * dir_sign / self.scale[k].max(0.2);
                    }
                }
                SculptBrush::Flatten => {
                    let off = (wp[0] - hit_world[0]) * normal_world[0] + (wp[1] - hit_world[1]) * normal_world[1] + (wp[2] - hit_world[2]) * normal_world[2];
                    let k_amt = (strength * w).clamp(0.0, 0.85);
                    for k in 0..3 {
                        self.verts[i][k] -= inv_n[k] * off * k_amt / self.scale[k].max(0.2);
                    }
                }
                SculptBrush::Pinch => {
                    let to_hit_w = [hit_world[0] - wp[0], hit_world[1] - wp[1], hit_world[2] - wp[2]];
                    let to_hit_l = inv_rot_dir(self.rot, to_hit_w);
                    let k_amt = (strength * w * 0.6 * dir_sign).clamp(-0.6, 0.6);
                    for k in 0..3 {
                        self.verts[i][k] += to_hit_l[k] * k_amt / self.scale[k].max(0.2);
                    }
                }
                SculptBrush::Grab => {
                    for k in 0..3 {
                        self.verts[i][k] += inv_grab[k] * w / self.scale[k].max(0.2);
                    }
                }
                SculptBrush::Round => {
                    if !adj[i].is_empty() {
                        let mut avg = [0.0f32; 3];
                        for &nb in &adj[i] {
                            avg[0] += orig[nb][0];
                            avg[1] += orig[nb][1];
                            avg[2] += orig[nb][2];
                        }
                        let inv = 1.0 / adj[i].len() as f32;
                        for k in 0..3 {
                            self.verts[i][k] += (avg[k] * inv - orig[i][k]) * (strength * w).clamp(0.0, 0.8);
                        }
                    }
                }
                SculptBrush::Square => {
                    for k in 0..3 {
                        let q = (orig[i][k] * 2.0).round() * 0.5;
                        self.verts[i][k] += (q - orig[i][k]) * (strength * w).clamp(0.0, 0.8);
                    }
                }
                SculptBrush::Move => {}
            }
        }
    }

    /// 1-to-4 midpoint subdivision for finer sculpting detail (capped at 4096 triangles).
    pub fn subdivide(&mut self) -> bool {
        if self.tris.len() * 4 > 4096 {
            return false;
        }
        use std::collections::HashMap;
        let mut midpoints: HashMap<(u32, u32), u32> = HashMap::new();
        let mut new_tris = Vec::with_capacity(self.tris.len() * 4);
        let mut get_mid = |a: u32, b: u32, verts: &mut Vec<[f32; 3]>| -> u32 {
            let key = if a < b { (a, b) } else { (b, a) };
            if let Some(&idx) = midpoints.get(&key) {
                return idx;
            }
            let va = verts[a as usize];
            let vb = verts[b as usize];
            let idx = verts.len() as u32;
            verts.push([(va[0] + vb[0]) * 0.5, (va[1] + vb[1]) * 0.5, (va[2] + vb[2]) * 0.5]);
            midpoints.insert(key, idx);
            idx
        };
        let old_tris = std::mem::take(&mut self.tris);
        for [a, b, c] in old_tris {
            let ab = get_mid(a, b, &mut self.verts);
            let bc = get_mid(b, c, &mut self.verts);
            let ca = get_mid(c, a, &mut self.verts);
            new_tris.push([a, ab, ca]);
            new_tris.push([ab, b, bc]);
            new_tris.push([ca, bc, c]);
            new_tris.push([ab, bc, ca]);
        }
        self.tris = new_tris;
        true
    }

    /// Validate bounds, finiteness, and triangle indices (refuses tampered or corrupt save data).
    pub fn validate(&self) -> Result<(), String> {
        let all_finite = |a: &[f32]| a.iter().all(|x| x.is_finite());
        if !all_finite(&self.pos) || !all_finite(&self.rot) || !all_finite(&self.scale) || !all_finite(&self.color) {
            return Err("non-finite transform or color".into());
        }
        if !self.taper_top.is_finite() || !self.taper_bottom.is_finite() || !(0.1..=2.5).contains(&self.taper_top) || !(0.1..=2.5).contains(&self.taper_bottom)
        {
            return Err("invalid taper".into());
        }
        if self.scale.iter().any(|&s| !(0.1..=8.0).contains(&s)) {
            return Err("scale out of bounds (0.1..=8.0)".into());
        }
        if self.pos.iter().any(|&p| p.abs() > MAX_POS) {
            return Err("position out of part bounds".into());
        }
        if self.verts.len() > 4096 || self.tris.len() > 4096 {
            return Err("sculpt mesh too large".into());
        }
        for v in &self.verts {
            if !all_finite(v) || v.iter().any(|&x| x.abs() > 16.0) {
                return Err("vertex out of bounds".into());
            }
        }
        let n = self.verts.len() as u32;
        for &[a, b, c] in &self.tris {
            if a >= n || b >= n || c >= n {
                return Err("triangle index out of range".into());
            }
        }
        Ok(())
    }

    /// True if no vertex of a torso sculpt blocks the chase camera's sight corridor (`|x| < 1.6, y > 6.0`).
    pub fn keeps_sight_line_clear(&self) -> bool {
        if self.slot != BodySlot::Torso {
            return true;
        }
        self.world_verts().iter().all(|v| v[0].abs() >= 1.6 || v[1] <= 6.0)
    }

    /// Emit flat-shaded `Vertex` triangles in part-local coordinates.
    pub fn to_mesh_verts(&self) -> Vec<Vertex> {
        let wv = self.world_verts();
        let mut out = Vec::with_capacity(self.tris.len() * 3);
        for &[ia, ib, ic] in &self.tris {
            let (a, b, c) = (wv[ia as usize], wv[ib as usize], wv[ic as usize]);
            let n = tri_normal(a, b, c);
            for p in [a, b, c] {
                out.push(Vertex { pos: p, normal: n, color: self.color });
            }
        }
        out
    }
}

pub(crate) mod slot_serde {
    use super::BodySlot;
    use serde::{Deserialize, Deserializer, Serializer};
    pub fn serialize<S: Serializer>(s: &BodySlot, ser: S) -> Result<S::Ok, S::Error> {
        ser.serialize_u8(*s as u8)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(de: D) -> Result<BodySlot, D::Error> {
        let v = u8::deserialize(de)?;
        Ok(match v {
            1 => BodySlot::Torso,
            2 => BodySlot::LeftArm,
            3 => BodySlot::RightArm,
            4 => BodySlot::LeftLeg,
            5 => BodySlot::RightLeg,
            6 => BodySlot::Head,
            7 => BodySlot::Backpack,
            _ => BodySlot::Drone,
        })
    }
}

/// Largest sculpt file read or written.
const MAX_FILE: usize = 8 * 1024 * 1024;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SculptSet {
    pub pieces: Vec<SculptPiece>,
    /// What was done to the worn parts and kits themselves (`reshape.rs`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub worn: Vec<crate::reshape::Reshape>,
}

impl SculptSet {
    pub fn path() -> Option<PathBuf> {
        Some(crate::save::user_dir()?.parent()?.join("sculpts.json"))
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        if text.len() > MAX_FILE {
            return Err("sculpt file too large".into());
        }
        let set: SculptSet = serde_json::from_str(text).map_err(|e| format!("bad sculpt json: {e}"))?;
        if set.pieces.len() > 64 || set.worn.len() > 200 {
            return Err("too many sculpt pieces".into());
        }
        for p in &set.pieces {
            p.validate()?;
        }
        for r in &set.worn {
            r.validate()?;
        }
        Ok(set)
    }

    pub fn load_default() -> Self {
        Self::path().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| Self::parse(&t).ok()).unwrap_or_default()
    }

    /// Save it where the game reads it. Nothing is written that could not be read back.
    pub fn save_default(&self) -> Result<(), String> {
        let text = serde_json::to_string(self).map_err(|e| e.to_string())?;
        Self::parse(&text)?;
        let Some(p) = Self::path() else { return Ok(()) };
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        std::fs::write(p, text).map_err(|e| e.to_string())
    }

    pub fn append_to_parts(&self, parts: &mut [PartMesh]) {
        for piece in &self.pieces {
            if let Some(pm) = parts.iter_mut().find(|m| m.slot == piece.slot) {
                pm.verts.extend(piece.to_mesh_verts());
            }
        }
    }
}

/// Raycast against a triangle soup of `Vertex` (used to snap sculpted pieces onto the kit plate).
pub fn raycast_verts(verts: &[Vertex], origin: [f32; 3], dir: [f32; 3]) -> Option<(f32, [f32; 3], [f32; 3])> {
    let mut best: Option<(f32, [f32; 3], [f32; 3])> = None;
    for tri in verts.as_chunks::<3>().0 {
        if let Some((t, n)) = ray_tri(origin, dir, tri[0].pos, tri[1].pos, tri[2].pos) {
            if best.is_none_or(|(bt, _, _)| t < bt) {
                let hit = [origin[0] + dir[0] * t, origin[1] + dir[1] * t, origin[2] + dir[2] * t];
                best = Some((t, hit, n));
            }
        }
    }
    best
}

pub(crate) fn tri_normal(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> [f32; 3] {
    let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let ac = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let n = [ab[1] * ac[2] - ab[2] * ac[1], ab[2] * ac[0] - ab[0] * ac[2], ab[0] * ac[1] - ab[1] * ac[0]];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-6);
    [n[0] / len, n[1] / len, n[2] / len]
}

fn inv_rot_dir(rot: [f32; 3], d: [f32; 3]) -> [f32; 3] {
    let (sx, cx) = (-rot[0]).dsin_cos();
    let (sy, cy) = (-rot[1]).dsin_cos();
    let (sz, cz) = (-rot[2]).dsin_cos();
    let (x1, y1) = (d[0] * cz - d[1] * sz, d[0] * sz + d[1] * cz);
    let (x2, z2) = (x1 * cy + d[2] * sy, -x1 * sy + d[2] * cy);
    [x2, y1 * cx - z2 * sx, y1 * sx + z2 * cx]
}

fn ray_tri(o: [f32; 3], d: [f32; 3], a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> Option<(f32, [f32; 3])> {
    let e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let p = [d[1] * e2[2] - d[2] * e2[1], d[2] * e2[0] - d[0] * e2[2], d[0] * e2[1] - d[1] * e2[0]];
    let det = e1[0] * p[0] + e1[1] * p[1] + e1[2] * p[2];
    if det.abs() < 1e-6 {
        return None;
    }
    let inv = 1.0 / det;
    let t = [o[0] - a[0], o[1] - a[1], o[2] - a[2]];
    let u = (t[0] * p[0] + t[1] * p[1] + t[2] * p[2]) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = [t[1] * e1[2] - t[2] * e1[1], t[2] * e1[0] - t[0] * e1[2], t[0] * e1[1] - t[1] * e1[0]];
    let v = (d[0] * q[0] + d[1] * q[1] + d[2] * q[2]) * inv;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let dist = (e2[0] * q[0] + e2[1] * q[1] + e2[2] * q[2]) * inv;
    (dist > 0.01).then(|| (dist, tri_normal(a, b, c)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cylinder_tapers_ends_and_brushes_modify_vertices() {
        let mut p = SculptPiece::new(BodySlot::LeftArm, SculptShape::Cylinder, [0.5, 0.6, 0.7]);
        p.set_taper(0.4, 0.6);
        let top_r = p.verts.iter().filter(|v| v[1] > 0.99 && (v[0] != 0.0 || v[2] != 0.0)).map(|v| v[0].dhypot(v[2])).next().unwrap();
        assert!((top_r - 0.4).abs() < 0.02, "top tapered to 0.4: {top_r}");

        let before = p.verts.clone();
        let (_, hit, norm) = p.raycast([0.0, 0.0, 10.0], [0.0, 0.0, -1.0]).expect("ray hits cylinder");
        p.apply_brush(SculptBrush::Pull, hit, norm, 2.0, 0.5, false, [0.0; 3]);
        assert_ne!(p.verts, before, "pull brush moved vertices");

        let before_inf = p.verts.clone();
        p.apply_brush(SculptBrush::Inflate, hit, norm, 2.0, 0.4, false, [0.0; 3]);
        assert_ne!(p.verts, before_inf, "inflate brush moved vertices");

        let before_flat = p.verts.clone();
        p.apply_brush(SculptBrush::Flatten, hit, norm, 2.0, 0.5, false, [0.0; 3]);
        assert_ne!(p.verts, before_flat, "flatten brush moved vertices");

        let before_pinch = p.verts.clone();
        p.apply_brush(SculptBrush::Pinch, hit, norm, 2.0, 0.5, false, [0.0; 3]);
        assert_ne!(p.verts, before_pinch, "pinch brush moved vertices");

        let before_grab = p.verts.clone();
        p.apply_brush(SculptBrush::Grab, hit, norm, 2.0, 0.5, false, [0.2, 0.0, 0.0]);
        assert_ne!(p.verts, before_grab, "grab brush moved vertices");

        let before_sq = p.verts.clone();
        p.apply_brush(SculptBrush::Square, hit, norm, 2.0, 0.6, false, [0.0; 3]);
        assert_ne!(p.verts, before_sq, "square brush quantized vertices");

        let tris_before = p.tris.len();
        assert!(p.subdivide());
        assert_eq!(p.tris.len(), tris_before * 4);
    }

    #[test]
    fn sculpt_set_appends_to_matching_part_mesh() {
        let mut set = SculptSet::default();
        set.pieces.push(SculptPiece::new(BodySlot::RightLeg, SculptShape::Box, [0.4, 0.5, 0.6]));
        let mut parts =
            vec![PartMesh { slot: BodySlot::Torso, verts: Vec::new(), joints: None }, PartMesh { slot: BodySlot::RightLeg, verts: Vec::new(), joints: None }];
        set.append_to_parts(&mut parts);
        assert!(parts[0].verts.is_empty());
        assert!(!parts[1].verts.is_empty());
    }

    #[test]
    fn all_shapes_round_trip_and_bad_saves_are_rejected() {
        let mut set = SculptSet::default();
        for shape in SculptShape::ALL {
            let p = SculptPiece::new(BodySlot::LeftArm, shape, [0.4, 0.5, 0.6]);
            assert!(!p.verts.is_empty() && !p.tris.is_empty());
            assert!(p.validate().is_ok());
            set.pieces.push(p);
        }
        let json = serde_json::to_string(&set).unwrap();
        let parsed = SculptSet::parse(&json).expect("round trip succeeds");
        assert_eq!(parsed.pieces.len(), 5);

        // Huge scale rejected
        let mut bad_scale = set.pieces[0].clone();
        bad_scale.scale = [500.0, 1.0, 1.0];
        let bad_json = serde_json::to_string(&SculptSet { pieces: vec![bad_scale], ..Default::default() }).unwrap();
        assert!(SculptSet::parse(&bad_json).is_err(), "huge scale rejected");

        // Huge position rejected
        let mut bad_pos = set.pieces[0].clone();
        bad_pos.pos = [0.0, 99.0, 0.0];
        let bad_json = serde_json::to_string(&SculptSet { pieces: vec![bad_pos], ..Default::default() }).unwrap();
        assert!(SculptSet::parse(&bad_json).is_err(), "out-of-bounds position rejected");

        // Out-of-bounds triangle index rejected
        let mut bad_tri = set.pieces[0].clone();
        bad_tri.tris.push([0, 1, 9999]);
        let bad_json = serde_json::to_string(&SculptSet { pieces: vec![bad_tri], ..Default::default() }).unwrap();
        assert!(SculptSet::parse(&bad_json).is_err(), "out-of-range tri index rejected");
    }

    #[test]
    fn a_piece_on_any_part_of_any_stock_bot_is_read_back() {
        for name in ["starter", "testbed", "mythic", "heartwood_testbed"] {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config/builds").join(format!("{name}.json"));
            let b = crate::load_build(&path.to_string_lossy()).unwrap();
            for part in crate::build_meshes(&b, &crate::Chassis::standard(), crate::mesh::MeshMode::Fold) {
                for v in part.verts.iter().step_by(50) {
                    let mut p = SculptPiece::new(part.slot, SculptShape::Box, [0.5; 3]);
                    p.pos = v.pos;
                    let text = serde_json::to_string(&SculptSet { pieces: vec![p], ..Default::default() }).unwrap();
                    assert!(SculptSet::parse(&text).is_ok(), "{name} {:?} {:?}", part.slot, v.pos);
                }
            }
        }
    }

    #[test]
    fn torso_sculpt_sight_line_clearance_check_works() {
        let mut p = SculptPiece::new(BodySlot::Torso, SculptShape::Box, [0.5, 0.5, 0.5]);
        assert!(p.keeps_sight_line_clear(), "default offset is clear of sight corridor");
        p.pos = [0.0, 9.0, 0.0];
        assert!(!p.keeps_sight_line_clear(), "piece placed high above torso centre blocks sight line");
    }
}
