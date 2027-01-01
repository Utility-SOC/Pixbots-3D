//! Interactive 3D Kit Sculpting studio on the hobby workbench.
//! Lets the player spawn basic 3D shapes (cylinder, box, sphere, cone, wedge), taper their ends,
//! sculpt them with Pull/Push/Inflate/Flatten/Pinch/Grab/Round/Square brushes (with live X-symmetry,
//! Shift=Smooth, Ctrl=Invert, Undo/Redo, 3-axis rotation & scale), and lay/snap them onto any part's kit plate.

use glam::{Mat4, Vec3, Vec4};
use pixbots_build::mesh::Vertex;
use pixbots_build::model::BodySlot;
use pixbots_build::sculpt::{raycast_verts, SculptBrush, SculptPiece, SculptSet, SculptShape};

/// Vertical lift so the part/kit plate sits cleanly on top of the workbench cutting mat (`y = 0.4`).
pub const PLATE_LIFT: f32 = 10.0;

#[derive(Clone, Debug)]
pub struct Sculptor {
    pub slot: BodySlot,
    pub base_verts: Vec<Vertex>,
    pub pieces: Vec<SculptPiece>,
    pub active: Option<usize>,
    pub brush: SculptBrush,
    pub brush_radius: f32,
    pub brush_strength: f32,
    pub mirror_x: bool,
    /// 0 = ALL, 1 = X, 2 = Y, 3 = Z
    pub scale_axis: u8,
    pub yaw: f32,
    pub pitch: f32,
    pub dist: f32,
    pub hover: Option<([f32; 3], [f32; 3])>,
    pub plate_hover: Option<([f32; 3], [f32; 3])>,
    pub grab_prev: Option<[f32; 3]>,
    pub palette_choices: Vec<([f32; 3], &'static str)>,
    pub color_idx: usize,
    pub undo_stack: Vec<Vec<SculptPiece>>,
    pub redo_stack: Vec<Vec<SculptPiece>>,
    pub message: String,
}

#[derive(Clone, Debug, Default)]
pub struct SculptFrame {
    pub base_verts: Vec<Vertex>,
    pub piece_verts: Vec<Vertex>,
    pub hover: Option<[f32; 3]>,
    pub brush_radius: f32,
    pub eye: [f32; 3],
    pub target: [f32; 3],
    pub lines: Vec<String>,
}

impl Sculptor {
    pub fn new(slot: BodySlot, base_verts: Vec<Vertex>, set: &SculptSet, palette: pixbots_build::Palette) -> Self {
        let pieces = set.pieces.clone();
        let active = pieces.iter().position(|p| p.slot == slot);
        let palette_choices = vec![
            (palette.accent, "ACCENT"),
            (palette.primary, "MAIN"),
            (palette.secondary, "LIMBS"),
            ([0.62, 0.66, 0.72], "STEEL"),
            ([0.22, 0.24, 0.28], "DARK"),
        ];
        Self {
            slot,
            base_verts,
            pieces,
            active,
            brush: SculptBrush::Pull,
            brush_radius: 1.8,
            brush_strength: 0.28,
            mirror_x: false,
            scale_axis: 0,
            yaw: 0.45,
            pitch: 0.42,
            dist: 34.0,
            hover: None,
            plate_hover: None,
            grab_prev: None,
            palette_choices,
            color_idx: 0,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            message: "SPAWN A SHAPE (1-5) OR PICK A BRUSH (B)".to_string(),
        }
    }

    pub fn into_set(self) -> SculptSet {
        SculptSet { pieces: self.pieces }
    }

    pub fn push_undo(&mut self) {
        if self.undo_stack.len() >= 32 {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(self.pieces.clone());
        self.redo_stack.clear();
    }

    pub fn undo(&mut self) {
        let Some(prev) = self.undo_stack.pop() else {
            self.message = "NOTHING TO UNDO".to_string();
            return;
        };
        self.redo_stack.push(self.pieces.clone());
        self.pieces = prev;
        self.active = self.pieces.iter().position(|p| p.slot == self.slot);
        self.message = "UNDID LAST EDIT".to_string();
    }

    pub fn redo(&mut self) {
        let Some(next) = self.redo_stack.pop() else {
            self.message = "NOTHING TO REDO".to_string();
            return;
        };
        self.undo_stack.push(self.pieces.clone());
        self.pieces = next;
        self.active = self.pieces.iter().position(|p| p.slot == self.slot);
        self.message = "REDID EDIT".to_string();
    }

    pub fn camera(&self) -> (Vec3, Vec3) {
        let target = Vec3::new(0.0, PLATE_LIFT, 0.0);
        let eye = target + Vec3::new(self.yaw.sin() * self.pitch.cos(), self.pitch.sin(), self.yaw.cos() * self.pitch.cos()) * self.dist;
        (eye, target)
    }

    pub fn view_proj(&self, aspect: f32) -> Mat4 {
        let (eye, target) = self.camera();
        glam::camera::rh::proj::opengl::perspective(40f32.to_radians(), aspect.max(0.1), 1.0, 4000.0)
            * glam::camera::rh::view::look_at_mat4(eye, target, Vec3::Y)
    }

    pub fn spawn(&mut self, shape: SculptShape) {
        self.push_undo();
        let col = self.palette_choices[self.color_idx].0;
        let mut piece = SculptPiece::new(self.slot, shape, col);
        if let Some((hp, _)) = self.plate_hover {
            piece.pos = hp;
        }
        self.pieces.push(piece);
        self.active = Some(self.pieces.len() - 1);
        self.message = format!("ADDED {} ON {}", shape.name(), slot_name(self.slot));
    }

    pub fn duplicate_active(&mut self) {
        let Some(i) = self.active else { return };
        self.push_undo();
        let mut copy = self.pieces[i].clone();
        copy.pos[0] += 1.2;
        self.pieces.push(copy);
        self.active = Some(self.pieces.len() - 1);
        self.message = "DUPLICATED PIECE".to_string();
    }

    pub fn subdivide_active(&mut self) {
        let Some(i) = self.active else { return };
        self.push_undo();
        if self.pieces[i].subdivide() {
            self.message = format!("SUBDIVIDED ({} TRIS)", self.pieces[i].tris.len());
        } else {
            self.undo_stack.pop();
            self.message = "MAX DETAIL REACHED (4096 TRIS)".to_string();
        }
    }

    pub fn cycle_brush(&mut self) {
        let idx = SculptBrush::ALL.iter().position(|&b| b == self.brush).unwrap_or(0);
        self.brush = SculptBrush::ALL[(idx + 1) % SculptBrush::ALL.len()];
        self.message = format!("BRUSH: {}", self.brush.name());
    }

    pub fn adjust_strength(&mut self, delta: f32) {
        self.brush_strength = (self.brush_strength + delta).clamp(0.05, 1.0);
        self.message = format!("BRUSH STRENGTH: {:.0}%", self.brush_strength * 100.0);
    }

    pub fn cycle_scale_axis(&mut self) {
        self.scale_axis = (self.scale_axis + 1) % 4;
        let label = ["ALL", "X", "Y", "Z"][self.scale_axis as usize];
        self.message = format!("SCALE AXIS: {label}");
    }

    pub fn cycle_color(&mut self) {
        self.color_idx = (self.color_idx + 1) % self.palette_choices.len();
        let (col, name) = self.palette_choices[self.color_idx];
        if let Some(i) = self.active {
            self.push_undo();
            self.pieces[i].color = col;
        }
        self.message = format!("COLOR: {name}");
    }

    pub fn snap_to_plate(&mut self) {
        let (Some(i), Some((hp, _))) = (self.active, self.plate_hover) else {
            self.message = "HOVER OVER THE KIT PLATE TO SNAP".to_string();
            return;
        };
        self.push_undo();
        self.pieces[i].pos = hp;
        self.message = "SNAPPED TO KIT PLATE".to_string();
    }

    pub fn taper_active(&mut self, delta_top: f32, delta_bot: f32) {
        let Some(i) = self.active else {
            self.message = "SPAWN A SHAPE FIRST (1-5)".to_string();
            return;
        };
        self.push_undo();
        let (t, b) = (self.pieces[i].taper_top + delta_top, self.pieces[i].taper_bottom + delta_bot);
        self.pieces[i].set_taper(t, b);
        self.message = format!("TAPER TOP {:.2} / BOT {:.2}", self.pieces[i].taper_top, self.pieces[i].taper_bottom);
    }

    pub fn nudge_active(&mut self, dx: f32, dy: f32, dz: f32) {
        let Some(i) = self.active else { return };
        self.pieces[i].pos[0] += dx;
        self.pieces[i].pos[1] += dy;
        self.pieces[i].pos[2] += dz;
    }

    /// Rotate active piece on `axis` (0=Pitch/X, 1=Yaw/Y, 2=Roll/Z).
    pub fn rotate_active(&mut self, axis: usize, delta: f32) {
        let Some(i) = self.active else { return };
        self.pieces[i].rot[axis] += delta;
    }

    pub fn scale_active(&mut self, factor: f32) {
        let Some(i) = self.active else { return };
        match self.scale_axis {
            1 => self.pieces[i].scale[0] = (self.pieces[i].scale[0] * factor).clamp(0.2, 8.0),
            2 => self.pieces[i].scale[1] = (self.pieces[i].scale[1] * factor).clamp(0.2, 8.0),
            3 => self.pieces[i].scale[2] = (self.pieces[i].scale[2] * factor).clamp(0.2, 8.0),
            _ => {
                for s in &mut self.pieces[i].scale {
                    *s = (*s * factor).clamp(0.2, 8.0);
                }
            }
        }
    }

    pub fn mirror_active(&mut self) {
        let Some(i) = self.active else { return };
        self.push_undo();
        let mirror_slot = match self.pieces[i].slot {
            BodySlot::LeftArm => BodySlot::RightArm,
            BodySlot::RightArm => BodySlot::LeftArm,
            BodySlot::LeftLeg => BodySlot::RightLeg,
            BodySlot::RightLeg => BodySlot::LeftLeg,
            other => other,
        };
        let mut copy = self.pieces[i].clone();
        copy.slot = mirror_slot;
        copy.pos[0] = -copy.pos[0];
        copy.rot = [copy.rot[0], -copy.rot[1], -copy.rot[2]];
        for v in &mut copy.verts {
            v[0] = -v[0];
        }
        for t in &mut copy.tris {
            t.swap(1, 2);
        }
        self.pieces.push(copy);
        self.message = format!("MIRRORED TO {}", slot_name(mirror_slot));
    }

    pub fn delete_active(&mut self) {
        let Some(i) = self.active else { return };
        self.push_undo();
        self.pieces.remove(i);
        self.active = self.pieces.iter().position(|p| p.slot == self.slot);
        self.message = "REMOVED PIECE".to_string();
    }

    pub fn pick(&mut self, px: [f32; 2], size: (u32, u32)) {
        let (w, h) = (size.0.max(1) as f32, size.1.max(1) as f32);
        let ndc = [px[0] / w * 2.0 - 1.0, 1.0 - px[1] / h * 2.0];
        let inv = self.view_proj(w / h).inverse();
        let near = inv * Vec4::new(ndc[0], ndc[1], -1.0, 1.0);
        let far = inv * Vec4::new(ndc[0], ndc[1], 1.0, 1.0);
        let (o, e) = (near.truncate() / near.w, far.truncate() / far.w);
        let d = (e - o).normalize_or_zero();
        let o_local = [o.x, o.y - PLATE_LIFT, o.z];
        let mut best: Option<(usize, f32, [f32; 3], [f32; 3])> = None;
        for (i, p) in self.pieces.iter().enumerate().filter(|(_, p)| p.slot == self.slot) {
            if let Some((t, hit, norm)) = p.raycast(o_local, [d.x, d.y, d.z]) {
                if best.is_none_or(|(_, bt, _, _)| t < bt) {
                    best = Some((i, t, hit, norm));
                }
            }
        }
        if let Some((i, _, hit, norm)) = best {
            self.active = Some(i);
            self.hover = Some((hit, norm));
        } else {
            self.hover = None;
        }
        self.plate_hover = raycast_verts(&self.base_verts, o_local, [d.x, d.y, d.z]).map(|(_, hp, hn)| (hp, hn));
    }

    pub fn begin_stroke(&mut self) {
        self.push_undo();
        self.grab_prev = self.hover.map(|(h, _)| h);
    }

    pub fn end_stroke(&mut self) {
        self.grab_prev = None;
    }

    pub fn stroke(&mut self, px: [f32; 2], size: (u32, u32), invert: bool, smooth_override: bool) {
        self.pick(px, size);
        let (Some(i), Some((hit, norm))) = (self.active, self.hover) else { return };
        let brush = if smooth_override { SculptBrush::Round } else { self.brush };
        if brush == SculptBrush::Move {
            let target = self.plate_hover.map(|(hp, _)| hp).unwrap_or(hit);
            let cur = self.pieces[i].pos;
            self.pieces[i].pos = [cur[0] + (target[0] - cur[0]) * 0.25, cur[1] + (target[1] - cur[1]) * 0.25, cur[2] + (target[2] - cur[2]) * 0.25];
            return;
        }
        let grab_delta = if brush == SculptBrush::Grab {
            let d = self.grab_prev.map_or([0.0; 3], |p| [hit[0] - p[0], hit[1] - p[1], hit[2] - p[2]]);
            self.grab_prev = Some(hit);
            d
        } else {
            [0.0; 3]
        };
        self.pieces[i].apply_brush(brush, hit, norm, self.brush_radius, self.brush_strength, invert, grab_delta);
        if self.mirror_x {
            let m_hit = [-hit[0], hit[1], hit[2]];
            let m_norm = [-norm[0], norm[1], norm[2]];
            let m_grab = [-grab_delta[0], grab_delta[1], grab_delta[2]];
            self.pieces[i].apply_brush(brush, m_hit, m_norm, self.brush_radius, self.brush_strength, invert, m_grab);
        }
    }

    pub fn frame(&self) -> SculptFrame {
        let (eye, target) = self.camera();
        let base_verts = self
            .base_verts
            .iter()
            .map(|v| {
                let mut vv = *v;
                vv.pos[1] += PLATE_LIFT;
                vv
            })
            .collect();
        let mut piece_verts = Vec::new();
        for p in self.pieces.iter().filter(|p| p.slot == self.slot) {
            for mut v in p.to_mesh_verts() {
                v.pos[1] += PLATE_LIFT;
                piece_verts.push(v);
            }
        }
        let hover = self.hover.map(|(h, _)| [h[0], h[1] + PLATE_LIFT, h[2]]);
        let count = self.pieces.iter().filter(|p| p.slot == self.slot).count();
        let axis_label = ["ALL", "X", "Y", "Z"][self.scale_axis as usize];
        let lines = vec![
            format!(
                "KIT SCULPTING: {} ({} PIECES)   BRUSH: {} (R {:.1}, STR {:.0}%)   SYM X: {}   SCALE: {}",
                slot_name(self.slot),
                count,
                self.brush.name(),
                self.brush_radius,
                self.brush_strength * 100.0,
                if self.mirror_x { "ON" } else { "OFF" },
                axis_label,
            ),
            "1-5 SHAPE  B BRUSH (PULL/PUSH/INFLATE/FLATTEN/PINCH/GRAB/ROUND/SQUARE/MOVE)  SHIFT=SMOOTH  CTRL=INVERT".to_string(),
            "L-DRAG SCULPT  R-DRAG ORBIT  [ ] TAPER  , . STRENGTH  R AXIS  +/- SCALE  Q/E TURN  X SYM  U SUBDIV  C COLOR  F SNAP  M MIRROR".to_string(),
            format!("CTRL+Z UNDO  CTRL+Y REDO  SHIFT+D DUP  DEL REMOVE  ENTER SAVE  ESC EXIT   |   {}", self.message),
        ];
        SculptFrame { base_verts, piece_verts, hover, brush_radius: self.brush_radius, eye: eye.into(), target: target.into(), lines }
    }
}

fn slot_name(slot: BodySlot) -> &'static str {
    match slot {
        BodySlot::Torso => "TORSO",
        BodySlot::LeftArm => "LEFT ARM",
        BodySlot::RightArm => "RIGHT ARM",
        BodySlot::LeftLeg => "LEFT LEG",
        BodySlot::RightLeg => "RIGHT LEG",
        BodySlot::Head => "HEAD",
        BodySlot::Backpack => "BACKPACK",
        BodySlot::Drone => "DRONE",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sculptor_undo_redo_duplicate_and_scale_axis_work() {
        let mut sc = Sculptor::new(BodySlot::LeftArm, Vec::new(), &SculptSet::default(), pixbots_build::Palette::STEEL);
        assert!(sc.pieces.is_empty());
        sc.spawn(SculptShape::Cylinder);
        assert_eq!(sc.pieces.len(), 1);
        sc.duplicate_active();
        assert_eq!(sc.pieces.len(), 2);
        sc.undo();
        assert_eq!(sc.pieces.len(), 1);
        sc.redo();
        assert_eq!(sc.pieces.len(), 2);

        sc.cycle_scale_axis(); // X
        let before_y = sc.pieces[1].scale[1];
        sc.scale_active(2.0);
        assert!((sc.pieces[1].scale[1] - before_y).abs() < 1e-5, "non-uniform X scale leaves Y unchanged");
    }

    #[test]
    fn a_turned_piece_is_mirrored_as_in_a_mirror() {
        let mut sc = Sculptor::new(BodySlot::LeftArm, Vec::new(), &SculptSet::default(), pixbots_build::Palette::STEEL);
        sc.spawn(SculptShape::Wedge);
        sc.pieces[0].rot = [0.3, 0.7, -0.4];
        sc.mirror_active();
        for (a, b) in sc.pieces[0].world_verts().iter().zip(sc.pieces[1].world_verts()) {
            assert!((a[0] + b[0]).abs() < 1e-4 && (a[1] - b[1]).abs() < 1e-4 && (a[2] - b[2]).abs() < 1e-4, "{a:?} {b:?}");
        }
    }
}
