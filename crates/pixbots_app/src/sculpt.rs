//! Interactive 3D Kit Sculpting studio on the hobby workbench.
//! The worn part in its worn kit stands on the bench and every brush works on it at once (`pixbots_build::reshape`).
//! Also lets the player spawn basic 3D shapes (cylinder, box, sphere, cone, wedge), taper their ends,
//! sculpt them with Pull/Push/Inflate/Flatten/Pinch/Grab/Round/Square brushes (with live X-symmetry,
//! Shift=Smooth, Ctrl=Invert, Undo/Redo, 3-axis rotation & scale), and lay/snap them onto any part's kit plate.

use glam::{Mat4, Vec3, Vec4};
use pixbots_build::mesh::Vertex;
use pixbots_build::model::BodySlot;
use pixbots_build::reshape::{Reshape, Worn};
use pixbots_build::sculpt::{SculptBrush, SculptPiece, SculptSet, SculptShape};

/// The top of the workbench's cutting mat, which the part stands on.
const MAT: f32 = 0.4;
/// A brush works every frame the button is held: on the kit, this much of its strength each time.
const WORN_PACE: f32 = 0.15;

/// What a stroke works on, from the press to the release.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Under {
    Kit,
    Shape(usize),
}

/// One step of the undo list: the shapes, and the kit's points.
pub type Step = (Vec<SculptPiece>, Vec<[f32; 3]>);

#[derive(Clone, Debug)]
pub struct Sculptor {
    pub slot: BodySlot,
    /// The worn part and kit (None only when there is no part).
    pub worn: Option<Worn>,
    /// What was done to other parts and kits.
    pub kept: Vec<Reshape>,
    /// The middle of the part's foot in the bot's own metres, and how big the part is.
    pub foot: [f32; 3],
    pub size: [f32; 3],
    pub under: Option<Under>,
    pub stroke_on: Option<Under>,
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
    pub undo_stack: Vec<Step>,
    pub redo_stack: Vec<Step>,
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
    pub fn new(slot: BodySlot, worn: Option<Worn>, set: &SculptSet, palette: pixbots_build::Palette) -> Self {
        let (lo, hi) = worn.as_ref().map_or(([-2.0, 0.0, -2.0], [2.0, 4.0, 2.0]), |w| w.bounds());
        let size = [0, 1, 2].map(|k| hi[k] - lo[k]);
        let message = match worn.as_ref().map(|w| w.place.kit.as_str()) {
            Some("bare") | None => "YOUR PART IS ON THE BENCH: DRAG ON IT TO SCULPT".to_string(),
            Some(kit) => format!("YOUR {} KIT IS ON THE BENCH: DRAG ON IT TO SCULPT", kit.to_uppercase()),
        };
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
            worn,
            kept: set.worn.clone(),
            foot: [(lo[0] + hi[0]) * 0.5, lo[1], (lo[2] + hi[2]) * 0.5],
            size,
            under: None,
            stroke_on: None,
            pieces,
            active,
            brush: SculptBrush::Pull,
            brush_radius: (size.iter().fold(0.0f32, |a, b| a.max(*b)) * 0.16).clamp(1.2, 4.0),
            brush_strength: 0.28,
            mirror_x: false,
            scale_axis: 0,
            // near enough to fill the picture
            yaw: 0.45,
            pitch: 0.3,
            dist: (size.iter().map(|s| s * s).sum::<f32>().sqrt() * 1.7).clamp(14.0, 120.0),
            hover: None,
            plate_hover: None,
            grab_prev: None,
            palette_choices,
            color_idx: 0,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            message,
        }
    }

    /// The part in `slot` of bot `b` on the bench, in the kit it wears.
    pub fn of_bot(slot: BodySlot, b: &pixbots_build::Build, chassis: &pixbots_build::Chassis, set: &SculptSet) -> Self {
        let parts = pixbots_build::build_meshes(b, chassis, pixbots_build::MeshMode::Fold);
        let verts = parts.into_iter().find(|p| p.slot == slot).map(|p| p.verts).unwrap_or_default();
        let place = pixbots_build::reshape::Place::of(b, chassis, slot).filter(|_| !verts.is_empty());
        Self::new(slot, place.map(|p| Worn::new(slot, &verts, p, set)), set, chassis.style.palette)
    }

    /// Everything to be saved, or why it cannot be.
    pub fn to_set(&self) -> Result<SculptSet, String> {
        let mut worn = self.kept.clone();
        if let Some(w) = &self.worn {
            w.keep_in(&mut worn)?;
        }
        Ok(SculptSet { pieces: self.pieces.clone(), worn })
    }

    fn step(&self) -> Step {
        (self.pieces.clone(), self.worn.as_ref().map(|w| w.piece.verts.clone()).unwrap_or_default())
    }

    fn go_to(&mut self, (pieces, kit): Step) {
        self.pieces = pieces;
        if let Some(w) = self.worn.as_mut() {
            w.piece.verts = kit;
        }
        self.active = self.pieces.iter().position(|p| p.slot == self.slot);
    }

    /// The worn part and kit back to how they come (undo takes that back too).
    pub fn plain_kit(&mut self) {
        self.push_undo();
        if let Some(w) = self.worn.as_mut() {
            w.plain();
        }
        self.message = "THE KIT IS PLAIN AGAIN (CTRL+Z UNDOES)".to_string();
    }

    pub fn push_undo(&mut self) {
        if self.undo_stack.len() >= 32 {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(self.step());
        self.redo_stack.clear();
    }

    pub fn undo(&mut self) {
        let Some(prev) = self.undo_stack.pop() else {
            self.message = "NOTHING TO UNDO".to_string();
            return;
        };
        self.redo_stack.push(self.step());
        self.go_to(prev);
        self.message = "UNDID LAST EDIT".to_string();
    }

    pub fn redo(&mut self) {
        let Some(next) = self.redo_stack.pop() else {
            self.message = "NOTHING TO REDO".to_string();
            return;
        };
        self.undo_stack.push(self.step());
        self.go_to(next);
        self.message = "REDID EDIT".to_string();
    }

    pub fn camera(&self) -> (Vec3, Vec3) {
        let target = Vec3::new(0.0, MAT + self.size[1] * 0.5, 0.0);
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
        // where the pointer is on the part, or else on the middle of its front
        piece.pos = self.plate_hover.map_or([self.foot[0], self.foot[1] + self.size[1] * 0.5, self.foot[2] - self.size[2] * 0.5], |(hp, _)| hp);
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
        // (the part faces the bench's near side: half a turn from how it stands on the bot)
        let d = Vec3::new(-d.x, d.y, -d.z);
        let o_local = [self.foot[0] - o.x, o.y - MAT + self.foot[1], self.foot[2] - o.z];
        let mut best: Option<(usize, f32, [f32; 3], [f32; 3])> = None;
        for (i, p) in self.pieces.iter().enumerate().filter(|(_, p)| p.slot == self.slot) {
            if let Some((t, hit, norm)) = p.raycast(o_local, [d.x, d.y, d.z]) {
                if best.is_none_or(|(_, bt, _, _)| t < bt) {
                    best = Some((i, t, hit, norm));
                }
            }
        }
        let kit = self.worn.as_ref().and_then(|w| w.piece.raycast(o_local, [d.x, d.y, d.z]));
        self.plate_hover = kit.map(|(_, hp, hn)| (hp, hn));
        // whichever is in front is under the brush
        (self.under, self.hover) = match (best, kit) {
            (Some((i, t, hit, norm)), k) if k.is_none_or(|k| t <= k.0) => {
                self.active = Some(i);
                (Some(Under::Shape(i)), Some((hit, norm)))
            }
            (_, Some((_, hit, norm))) => (Some(Under::Kit), Some((hit, norm))),
            _ => (None, None),
        };
    }

    pub fn begin_stroke(&mut self) {
        self.stroke_on = self.under;
        if self.under.is_some() {
            self.push_undo();
        }
        self.grab_prev = self.hover.map(|(h, _)| h);
    }

    pub fn end_stroke(&mut self) {
        self.grab_prev = None;
        self.stroke_on = None;
    }

    pub fn stroke(&mut self, px: [f32; 2], size: (u32, u32), invert: bool, smooth_override: bool) {
        self.pick(px, size);
        let (Some(on), Some((hit, norm))) = (self.stroke_on, self.hover) else { return };
        if self.under != Some(on) {
            return; // the brush slid off what it began on
        }
        let brush = if smooth_override { SculptBrush::Round } else { self.brush };
        if brush == SculptBrush::Move {
            let Under::Shape(i) = on else {
                self.message = "MOVE LAYS SHAPES ON THE KIT: PICK ANOTHER BRUSH (B) FOR THE KIT ITSELF".to_string();
                return;
            };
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
        let (piece, strength) = match on {
            Under::Shape(i) => (&mut self.pieces[i], self.brush_strength),
            Under::Kit => match self.worn.as_mut() {
                Some(w) => (&mut w.piece, self.brush_strength * WORN_PACE),
                None => return,
            },
        };
        piece.apply_brush(brush, hit, norm, self.brush_radius, strength, invert, grab_delta);
        if self.mirror_x {
            // about the middle of the part: an arm is not in the middle of the bot
            let m_hit = [2.0 * self.foot[0] - hit[0], hit[1], hit[2]];
            let m_norm = [-norm[0], norm[1], norm[2]];
            let m_grab = [-grab_delta[0], grab_delta[1], grab_delta[2]];
            piece.apply_brush(brush, m_hit, m_norm, self.brush_radius, strength, invert, m_grab);
        }
        if on == Under::Kit {
            if let Some(w) = self.worn.as_mut() {
                w.hold();
            }
        }
    }

    pub fn frame(&self) -> SculptFrame {
        let (eye, target) = self.camera();
        let on_bench = |p: [f32; 3]| [self.foot[0] - p[0], p[1] - self.foot[1] + MAT, self.foot[2] - p[2]];
        let turned = |n: [f32; 3]| [-n[0], n[1], -n[2]];
        let mut base_verts = self.worn.as_ref().map(|w| w.verts()).unwrap_or_default();
        for v in &mut base_verts {
            (v.pos, v.normal) = (on_bench(v.pos), turned(v.normal));
        }
        let mut piece_verts = Vec::new();
        for p in self.pieces.iter().filter(|p| p.slot == self.slot) {
            for mut v in p.to_mesh_verts() {
                (v.pos, v.normal) = (on_bench(v.pos), turned(v.normal));
                piece_verts.push(v);
            }
        }
        let hover = self.hover.map(|(h, _)| on_bench(h));
        let count = self.pieces.iter().filter(|p| p.slot == self.slot).count();
        let axis_label = ["ALL", "X", "Y", "Z"][self.scale_axis as usize];
        let lines = vec![
            format!(
                "KIT SCULPTING: {} + {} SHAPES   BRUSH: {} (R {:.1}, STR {:.0}%)   SYM X: {}   SCALE: {}",
                slot_name(self.slot),
                count,
                self.brush.name(),
                self.brush_radius,
                self.brush_strength * 100.0,
                if self.mirror_x { "ON" } else { "OFF" },
                axis_label,
            ),
            "B BRUSH (PULL/PUSH/INFLATE/FLATTEN/PINCH/GRAB/ROUND/SQUARE/MOVE)  SHIFT=SMOOTH  CTRL=INVERT".to_string(),
            "L-DRAG SCULPT YOUR KIT  R-DRAG ORBIT  WHEEL BRUSH SIZE  CTRL+WHEEL ZOOM  , . STRENGTH  X SYM  0 PLAIN KIT".to_string(),
            "ADD A SHAPE 1-5:  WASD MOVE  Q/E TURN  +/- SCALE  R AXIS  [ ] TAPER  U SUBDIV  C COLOR  F SNAP  M MIRROR  DEL REMOVE".to_string(),
            format!("CTRL+Z UNDO  CTRL+Y REDO  SHIFT+D DUP  ENTER SAVE  ESC EXIT   |   {}", self.message),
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
    fn the_worn_kit_stands_on_the_bench_in_view_and_a_drag_sculpts_it_with_no_shape_added() {
        // the owner, 2027-01-01: "The kit sculpter still isn't loading kit parts as a starting point"
        let b = pixbots_build::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap();
        let chassis = pixbots_build::Chassis::standard().with_kits(pixbots_build::kit::KitSet::parse("prime"));
        for part in &b.parts {
            let set = SculptSet::default();
            let mut sc = Sculptor::of_bot(part.slot, &b, &chassis, &set);
            let size = (1280, 720);
            let f = sc.frame();
            let vp = sc.view_proj(1280.0 / 720.0);
            let seen = f.base_verts.iter().filter(|v| {
                let p = vp * Vec3::from(v.pos).extend(1.0);
                p.w > 0.0 && p.x.abs() < p.w && p.y.abs() < p.w
            });
            assert!(!f.base_verts.is_empty() && seen.count() * 100 > f.base_verts.len() * 97, "{:?} is in the picture", part.slot);
            assert!(f.base_verts.iter().all(|v| v.pos[1] >= MAT - 0.01), "{:?} stands on the mat", part.slot);
            // the middle of the picture, or the nearest place to it where the part is
            let at = (0..400).map(|k| [640.0 + (k as f32 * 0.7).sin() * k as f32 * 0.5, 360.0 + (k as f32 * 0.7).cos() * k as f32 * 0.5]);
            let px = at.into_iter().find(|p| {
                sc.pick(*p, size);
                sc.under == Some(Under::Kit)
            });
            let px = px.expect("the kit is under the pointer");
            sc.begin_stroke();
            for _ in 0..8 {
                sc.stroke(px, size, false, false);
            }
            sc.end_stroke();
            let made = sc.to_set().unwrap();
            assert!(made.pieces.is_empty() && made.worn.len() == 1, "{:?}", part.slot);
            sc.undo();
            assert!(sc.to_set().unwrap().worn.is_empty());
            sc.redo();
            assert_eq!(sc.to_set().unwrap().worn, made.worn);
            sc.plain_kit();
            assert!(sc.to_set().unwrap().worn.is_empty());
            // opened again it is as it was left, and Enter with nothing done keeps it
            assert_eq!(Sculptor::of_bot(part.slot, &b, &chassis, &made).to_set().unwrap().worn, made.worn);
        }
    }

    #[test]
    fn sculptor_undo_redo_duplicate_and_scale_axis_work() {
        let mut sc = Sculptor::new(BodySlot::LeftArm, None, &SculptSet::default(), pixbots_build::Palette::STEEL);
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
        let mut sc = Sculptor::new(BodySlot::LeftArm, None, &SculptSet::default(), pixbots_build::Palette::STEEL);
        sc.spawn(SculptShape::Wedge);
        sc.pieces[0].rot = [0.3, 0.7, -0.4];
        sc.mirror_active();
        for (a, b) in sc.pieces[0].world_verts().iter().zip(sc.pieces[1].world_verts()) {
            assert!((a[0] + b[0]).abs() < 1e-4 && (a[1] - b[1]).abs() < 1e-4 && (a[2] - b[2]).abs() < 1e-4, "{a:?} {b:?}");
        }
    }
}
