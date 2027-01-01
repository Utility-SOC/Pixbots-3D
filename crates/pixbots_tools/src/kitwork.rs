//! The kit editor's work without a window: pieces added, turned, copied and bent, undo, and models brought in from and sent out to other 3D programs
//! (Wavefront OBJ). The pieces are the game's own (`pixbots_build::sculpt`), so what is made here is what the game wears.

use pixbots_build::sculpt::{SculptBrush, SculptPiece, SculptSet, SculptShape};
use pixbots_build::BodySlot;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// The most pieces a kit holds and the most corners or triangles a piece has (the game refuses more).
pub const MAX_PIECES: usize = 64;
pub const MAX_TRIS: usize = 4096;
/// The largest model file read.
const MAX_OBJ_BYTES: usize = 16 * 1024 * 1024;
const MAX_UNDO: usize = 100;

pub const SLOTS: [(BodySlot, &str); 7] = [
    (BodySlot::Torso, "Torso"),
    (BodySlot::LeftArm, "Left arm"),
    (BodySlot::RightArm, "Right arm"),
    (BodySlot::LeftLeg, "Left leg"),
    (BodySlot::RightLeg, "Right leg"),
    (BodySlot::Head, "Head"),
    (BodySlot::Backpack, "Backpack"),
];

pub fn slot_name(slot: BodySlot) -> &'static str {
    SLOTS.iter().find(|s| s.0 == slot).map_or("Drone", |s| s.1)
}

/// The same limb on the other side (the part itself for the middle ones).
pub fn other_side(slot: BodySlot) -> BodySlot {
    match slot {
        BodySlot::LeftArm => BodySlot::RightArm,
        BodySlot::RightArm => BodySlot::LeftArm,
        BodySlot::LeftLeg => BodySlot::RightLeg,
        BodySlot::RightLeg => BodySlot::LeftLeg,
        s => s,
    }
}

/// A kit being edited.
#[derive(Default)]
pub struct Work {
    pub set: SculptSet,
    pub active: Option<usize>,
    /// Corners of the active piece picked with the Points tool.
    pub points: Vec<usize>,
    /// Changed since it was last saved.
    pub dirty: bool,
    /// How often it changed (the picture is drawn again when this moves).
    pub stamp: u64,
    settled: Vec<SculptPiece>,
    open: bool,
    undo: Vec<Vec<SculptPiece>>,
    redo: Vec<Vec<SculptPiece>>,
}

impl Work {
    pub fn new(set: SculptSet) -> Work {
        Work { settled: set.pieces.clone(), active: (!set.pieces.is_empty()).then_some(0), set, ..Default::default() }
    }

    /// Something changed: it becomes one undo step at the next `settle` (so a whole drag is one step).
    pub fn touch(&mut self) {
        self.open = true;
        self.dirty = true;
        self.stamp += 1;
    }

    /// The hand is off the mouse: what changed since the last time is one step.
    pub fn settle(&mut self) {
        if !std::mem::take(&mut self.open) {
            return;
        }
        if self.undo.len() >= MAX_UNDO {
            self.undo.remove(0);
        }
        self.undo.push(std::mem::replace(&mut self.settled, self.set.pieces.clone()));
        self.redo.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self) {
        self.settle();
        if let Some(p) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.settled, p));
            self.back_to_settled();
        }
    }

    pub fn redo(&mut self) {
        self.settle();
        if let Some(p) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.settled, p));
            self.back_to_settled();
        }
    }

    fn back_to_settled(&mut self) {
        self.set.pieces = self.settled.clone();
        self.active = self.active.filter(|i| *i < self.set.pieces.len());
        self.points.clear();
        self.dirty = true;
        self.stamp += 1;
    }

    pub fn piece(&self) -> Option<&SculptPiece> {
        self.set.pieces.get(self.active?)
    }

    pub fn select(&mut self, i: Option<usize>) {
        if self.active != i {
            self.active = i;
            self.points.clear();
        }
    }

    pub fn add_piece(&mut self, p: SculptPiece) -> Result<(), String> {
        if self.set.pieces.len() >= MAX_PIECES {
            return Err(format!("a kit holds {MAX_PIECES} pieces at most"));
        }
        p.validate()?;
        self.set.pieces.push(p);
        self.select(Some(self.set.pieces.len() - 1));
        self.touch();
        Ok(())
    }

    pub fn add_shape(&mut self, slot: BodySlot, shape: SculptShape, color: [f32; 3], at: [f32; 3]) -> Result<(), String> {
        let mut p = SculptPiece::new(slot, shape, color);
        p.pos = at;
        self.add_piece(p)
    }

    pub fn duplicate(&mut self) -> Result<(), String> {
        let Some(mut p) = self.piece().cloned() else { return Err("pick a piece first".into()) };
        p.pos[0] = (p.pos[0] + 1.0).min(pixbots_build::sculpt::MAX_POS);
        self.add_piece(p)
    }

    /// A mirrored copy on the same limb of the other side (or the other half of the part, for the middle ones).
    pub fn mirror(&mut self) -> Result<(), String> {
        let Some(p) = self.piece() else { return Err("pick a piece first".into()) };
        let m = mirrored(p);
        self.add_piece(m)
    }

    /// Every piece of `slot` again, mirrored, on the other side. What was there stays.
    pub fn mirror_part(&mut self, slot: BodySlot) -> Result<usize, String> {
        if other_side(slot) == slot {
            return Err("only an arm or a leg has another side".into());
        }
        let all: Vec<SculptPiece> = self.set.pieces.iter().filter(|p| p.slot == slot).map(mirrored).collect();
        if all.is_empty() {
            return Err("there is nothing on this part yet".into());
        }
        if self.set.pieces.len() + all.len() > MAX_PIECES {
            return Err(format!("a kit holds {MAX_PIECES} pieces at most"));
        }
        let n = all.len();
        self.set.pieces.extend(all);
        self.touch();
        Ok(n)
    }

    pub fn delete(&mut self) {
        if let Some(i) = self.active.filter(|i| *i < self.set.pieces.len()) {
            let slot = self.set.pieces.remove(i).slot;
            let next = self.set.pieces.iter().position(|p| p.slot == slot);
            self.active = next;
            self.points.clear();
            self.touch();
        }
    }

    /// Change the active piece, and take it back when the game would refuse the result.
    pub fn change(&mut self, f: impl FnOnce(&mut SculptPiece)) -> Result<(), String> {
        let Some(p) = self.active.and_then(|i| self.set.pieces.get_mut(i)) else { return Err("pick a piece first".into()) };
        let was = p.clone();
        f(p);
        if let Err(e) = p.validate() {
            *p = was;
            return Err(e);
        }
        self.touch();
        Ok(())
    }

    /// One touch of a brush at a place on the active piece.
    #[allow(clippy::too_many_arguments)]
    pub fn brush(
        &mut self,
        b: SculptBrush,
        hit: [f32; 3],
        normal: [f32; 3],
        radius: f32,
        strength: f32,
        invert: bool,
        grab: [f32; 3],
        both: bool,
    ) -> Result<(), String> {
        self.change(|p| {
            p.apply_brush(b, hit, normal, radius, strength, invert, grab);
            if both {
                let flip = |v: [f32; 3]| [-v[0], v[1], v[2]];
                p.apply_brush(b, flip(hit), flip(normal), radius, strength, invert, flip(grab));
            }
        })
    }

    /// Move the picked corners by part-local metres.
    pub fn move_points(&mut self, d: [f32; 3]) -> Result<(), String> {
        let points = self.points.clone();
        self.change(|p| {
            let l = p.to_own(d);
            for i in points {
                if let Some(v) = p.verts.get_mut(i) {
                    for k in 0..3 {
                        v[k] += l[k];
                    }
                }
            }
        })
    }

    /// The corners lying at the same place as corner `i` (a box's faces each have their own).
    pub fn with_twins(&self, i: usize) -> Vec<usize> {
        let Some(p) = self.piece() else { return Vec::new() };
        let Some(at) = p.verts.get(i) else { return Vec::new() };
        (0..p.verts.len()).filter(|j| (0..3).all(|k| (p.verts[*j][k] - at[k]).abs() < 1e-4)).collect()
    }
}

fn mirrored(p: &SculptPiece) -> SculptPiece {
    let mut m = p.clone();
    m.slot = other_side(p.slot);
    m.pos[0] = -m.pos[0];
    // (a mirror in x turns the two other axes' rotations round)
    m.rot = [m.rot[0], -m.rot[1], -m.rot[2]];
    for v in &mut m.verts {
        v[0] = -v[0];
    }
    for t in &mut m.tris {
        t.swap(1, 2);
    }
    m
}

/// Twist the piece round its long axis: `turn` radians from one end to the other.
pub fn twist(p: &mut SculptPiece, turn: f32) {
    for v in &mut p.verts {
        let (s, c) = (turn * 0.5 * v[1]).sin_cos();
        (v[0], v[2]) = (v[0] * c - v[2] * s, v[0] * s + v[2] * c);
    }
}

/// Bend the piece: its ends move towards +z by `by` of its own half length.
pub fn bend(p: &mut SculptPiece, by: f32) {
    for v in &mut p.verts {
        v[2] += by * v[1] * v[1];
    }
}

/// Roughen or smooth the whole piece one step: every corner goes towards the middle of its neighbours.
pub fn smooth(p: &mut SculptPiece) {
    let mut near: Vec<Vec<usize>> = vec![Vec::new(); p.verts.len()];
    for t in &p.tris {
        for k in 0..3 {
            near[t[k] as usize].extend([t[(k + 1) % 3] as usize, t[(k + 2) % 3] as usize]);
        }
    }
    let was = p.verts.clone();
    for (v, near) in p.verts.iter_mut().zip(&near).filter(|(_, n)| !n.is_empty()) {
        for k in 0..3 {
            let mid = near.iter().map(|j| was[*j][k]).sum::<f32>() / near.len() as f32;
            v[k] += (mid - v[k]) * 0.5;
        }
    }
}

/// A model from another 3D program as a piece: its corners and faces, centred and made `size` metres across its longest side. Textures are left out.
pub fn read_obj(text: &str, slot: BodySlot, color: [f32; 3], size: f32) -> Result<SculptPiece, String> {
    if text.len() > MAX_OBJ_BYTES {
        return Err("the file is too large".into());
    }
    let (mut verts, mut tris): (Vec<[f32; 3]>, Vec<[u32; 3]>) = (Vec::new(), Vec::new());
    for (n, line) in text.lines().enumerate() {
        let mut w = line.split_whitespace();
        match w.next() {
            Some("v") => {
                let c: Vec<f32> = w.take(3).filter_map(|x| x.parse().ok()).filter(|x: &f32| x.is_finite()).collect();
                let c: [f32; 3] = c.try_into().map_err(|_| format!("line {}: a corner needs three numbers", n + 1))?;
                verts.push(c);
                if verts.len() > MAX_TRIS {
                    return Err(format!("the model has more than {MAX_TRIS} corners: simplify it in the program it was made in"));
                }
            }
            Some("f") => {
                let mut face = Vec::new();
                for c in w {
                    let i: i64 = c.split('/').next().unwrap_or("").parse().map_err(|_| format!("line {}: a face that cannot be read", n + 1))?;
                    // (1 is the first corner; a negative number counts back from the newest)
                    let i = if i < 0 { verts.len() as i64 + i } else { i - 1 };
                    if i < 0 || i as usize >= verts.len() {
                        return Err(format!("line {}: a face names a corner that is not there", n + 1));
                    }
                    face.push(i as u32);
                }
                for k in 1..face.len().saturating_sub(1) {
                    tris.push([face[0], face[k], face[k + 1]]);
                }
                if tris.len() > MAX_TRIS {
                    return Err(format!("the model has more than {MAX_TRIS} triangles: simplify it in the program it was made in"));
                }
            }
            _ => {}
        }
    }
    if tris.is_empty() {
        return Err("there is no shape in this file".into());
    }
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for v in &verts {
        for k in 0..3 {
            lo[k] = lo[k].min(v[k]);
            hi[k] = hi[k].max(v[k]);
        }
    }
    let half = (0..3).map(|k| (hi[k] - lo[k]) * 0.5).fold(0.0f32, f32::max);
    if !half.is_finite() || half <= 1e-9 {
        return Err("the model has no size".into());
    }
    for v in &mut verts {
        for k in 0..3 {
            v[k] = (v[k] - (lo[k] + hi[k]) * 0.5) / half;
        }
    }
    let mut p = SculptPiece::new(slot, SculptShape::Box, color);
    p.scale = [(size * 0.5).clamp(0.1, 8.0); 3];
    (p.verts, p.tris) = (verts, tris);
    p.validate()?;
    Ok(p)
}

/// The pieces of one part (or of the whole kit) as an OBJ, each an object of its own, where they sit on the part.
pub fn write_obj(set: &SculptSet, slot: Option<BodySlot>) -> String {
    let mut out = String::from("# Pixbots kit pieces\n");
    let mut first = 1;
    for (i, p) in set.pieces.iter().enumerate().filter(|(_, p)| slot.is_none_or(|s| p.slot == s)) {
        let _ = writeln!(out, "o {}_{}", slot_name(p.slot).replace(' ', "_"), i + 1);
        for v in p.world_verts() {
            let _ = writeln!(out, "v {} {} {}", v[0], v[1], v[2]);
        }
        for t in &p.tris {
            let _ = writeln!(out, "f {} {} {}", t[0] as usize + first, t[1] as usize + first, t[2] as usize + first);
        }
        first += p.verts.len();
    }
    out
}

/// Save a kit where the game or a mod keeps it: read back by the game's own parser first, and the old file kept as `.bak`.
pub fn save(set: &SculptSet, path: &Path) -> Result<(), String> {
    let text = serde_json::to_string(set).map_err(|e| e.to_string())?;
    SculptSet::parse(&text)?;
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    if path.exists() {
        std::fs::copy(path, path.with_extension("json.bak")).map_err(|e| format!("could not keep the old file: {e}"))?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, path)).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn open(path: &Path) -> Result<SculptSet, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display())).and_then(|t| SculptSet::parse(&t))
}

/// A kit's file under the game's folder or a mod's, by the name typed (letters, numbers, `-` and `_`).
pub fn file_for(base: &Path, name: &str) -> Result<PathBuf, String> {
    let name = name.trim().to_lowercase().replace(' ', "_");
    if name.is_empty() || name.len() > 40 || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        return Err("give the kit a name of letters and numbers".into());
    }
    Ok(base.join("config/sculpts").join(format!("{name}.json")))
}

#[cfg(test)]
mod tests {
    use super::*;

    const GREY: [f32; 3] = [0.5; 3];

    fn arm() -> Work {
        let mut w = Work::default();
        w.add_shape(BodySlot::LeftArm, SculptShape::Cylinder, GREY, [1.0, 0.5, -1.0]).unwrap();
        w.settle();
        w
    }

    #[test]
    fn a_whole_drag_is_one_undo_step() {
        let mut w = arm();
        for _ in 0..5 {
            w.change(|p| p.pos[1] += 0.1).unwrap();
        }
        w.settle();
        w.undo();
        assert_eq!(w.piece().unwrap().pos, [1.0, 0.5, -1.0]);
        w.redo();
        assert!((w.piece().unwrap().pos[1] - 1.0).abs() < 1e-5);
        w.undo();
        w.undo();
        assert!(w.set.pieces.is_empty() && !w.can_undo() && w.active.is_none());
    }

    #[test]
    fn a_change_the_game_would_refuse_is_taken_back() {
        let mut w = arm();
        let before = w.piece().unwrap().verts.clone();
        assert!(w.change(|p| p.pos[0] = 99.0).is_err());
        assert!(w.change(|p| bend(p, f32::NAN)).is_err());
        assert_eq!((w.piece().unwrap().pos[0], &w.piece().unwrap().verts), (1.0, &before));
    }

    #[test]
    fn the_other_arm_gets_the_mirror_image_even_of_a_turned_piece() {
        let mut w = arm();
        w.change(|p| p.rot = [0.3, 0.7, -0.4]).unwrap();
        let of = |w: &Work| w.piece().unwrap().world_verts();
        let left = of(&w);
        w.mirror().unwrap();
        assert_eq!(w.piece().unwrap().slot, BodySlot::RightArm);
        for (a, b) in left.iter().zip(of(&w)) {
            assert!((a[0] + b[0]).abs() < 1e-4 && (a[1] - b[1]).abs() < 1e-4 && (a[2] - b[2]).abs() < 1e-4, "{a:?} {b:?}");
        }
        assert_eq!(w.mirror_part(BodySlot::LeftArm), Ok(1));
        assert!(w.mirror_part(BodySlot::Head).is_err());
    }

    #[test]
    fn picked_corners_move_by_the_metres_asked_for() {
        let mut w = arm();
        w.change(|p| (p.rot, p.scale) = ([0.2, 0.5, 0.1], [2.0, 3.0, 0.5])).unwrap();
        w.points = w.with_twins(3);
        let was = w.piece().unwrap().world_verts();
        w.move_points([0.3, -0.2, 0.1]).unwrap();
        let now = w.piece().unwrap().world_verts();
        for k in 0..3 {
            assert!((now[3][k] - was[3][k] - [0.3, -0.2, 0.1][k]).abs() < 1e-4);
        }
        assert_eq!(was[40], now[40], "the others stay");
    }

    #[test]
    fn a_model_goes_out_and_comes_back_and_a_bad_one_is_refused() {
        let w = arm();
        let back = read_obj(&write_obj(&w.set, None), BodySlot::Head, GREY, 4.0).unwrap();
        assert_eq!(back.tris.len(), w.piece().unwrap().tris.len());
        let widest = back.world_verts().iter().flat_map(|v| [v[0], v[1], v[2] + 1.6]).fold(0.0f32, |a, b| a.max(b.abs()));
        assert!((widest - 2.0).abs() < 1e-3, "4 m across: {widest}");
        // a square face of four corners, with textures and normals named, counted from the end
        let quad = "v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nf -4/1/1 -3/2/1 -2/3/1 -1/4/1\n";
        assert_eq!(read_obj(quad, BodySlot::Torso, GREY, 1.0).unwrap().tris, [[0, 1, 2], [0, 2, 3]]);
        for bad in ["", "v 1 2\n", "v 0 0 0\nf 1 2 3\n", "v 0 0 0\nv 0 0 0\nv 0 0 0\nf 1 2 3\n", "v 0 0 nan\n", "v 0 0 0\nf 1 x 1\n"] {
            assert!(read_obj(bad, BodySlot::Torso, GREY, 1.0).is_err(), "{bad:?}");
        }
        let big = "v 0 0 0\n".repeat(MAX_TRIS + 1);
        assert!(read_obj(&big, BodySlot::Torso, GREY, 1.0).unwrap_err().contains("simplify"));
    }

    #[test]
    fn a_kit_is_saved_with_the_old_one_kept_and_the_mod_check_reads_it() {
        let d = std::env::temp_dir().join(format!("pixbots_kitwork_{}", std::process::id()));
        let f = file_for(&d, "My Kit").unwrap();
        assert!(f.ends_with("config/sculpts/my_kit.json"));
        assert!(file_for(&d, "../x").is_err() && file_for(&d, " ").is_err());
        let w = arm();
        save(&w.set, &f).unwrap();
        save(&SculptSet::default(), &f).unwrap();
        assert!(open(&f).unwrap().pieces.is_empty());
        assert_eq!(open(&f.with_extension("json.bak")).unwrap().pieces.len(), 1);
        let rel = "config/sculpts/my_kit.json";
        assert_eq!(pixbots_build::modcheck::check_file(rel, &std::fs::read_to_string(&f).unwrap()), None);
        assert!(pixbots_build::modcheck::check_file(rel, "{\"pieces\": 3}").is_some());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn twist_bend_and_smooth_keep_the_piece_sound() {
        let mut w = arm();
        let was = w.piece().unwrap().verts.clone();
        for f in [(|p| twist(p, 1.5)) as fn(&mut SculptPiece), |p| bend(p, 0.5), smooth] {
            w.change(f).unwrap();
        }
        assert_ne!(w.piece().unwrap().verts, was);
    }
}
