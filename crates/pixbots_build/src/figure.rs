//! Characters as data (the user, 2026-11-25: "a character creator tool"). A figure is a list of simple solids (boxes and tapered boxes) with a colour each, in the
//! stage's units (about 45 tall, y up, the front toward -z), saved as `config/characters/<id>/figure.json`. A cutscene actor with `"figure": "fig:<id>"` is drawn
//! from it; the modtool's Figure tab edits it with a live preview. The built-in cast (`cast.rs`) stays code: this is how new characters are made without any.

use pixbots_dmath::Det as _;
use serde_json::{json, Value};

pub const MAX_PARTS: usize = 1200;
/// Colours above 1 glow (drawn unlit, as the lights and screens of the built-in cast are).
pub const MAX_COLOUR: f32 = 4.0;
pub const MAX_SIZE: f32 = 200.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// A box: `size` is its full extent.
    Box,
    /// A tapered box standing on its base: `size` is the base's full width and depth and the height; `top` is the full width and depth at the top.
    Frustum,
}

impl Shape {
    pub fn name(self) -> &'static str {
        match self {
            Shape::Box => "box",
            Shape::Frustum => "frustum",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Prim {
    pub label: String,
    pub shape: Shape,
    /// The centre of a box, or the middle of a frustum's base.
    pub pos: [f32; 3],
    pub size: [f32; 3],
    pub top: [f32; 2],
    /// Turn about the vertical axis, radians.
    pub yaw: f32,
    /// A box's tilt in the plane of its front face (slanted brows, lapels), radians; applied before `yaw`.
    pub roll: f32,
    pub colour: [f32; 3],
}

impl Prim {
    pub fn new_box(label: &str, pos: [f32; 3], size: [f32; 3], colour: [f32; 3]) -> Prim {
        Prim { label: label.to_string(), shape: Shape::Box, pos, size, top: [size[0], size[2]], yaw: 0.0, roll: 0.0, colour }
    }

    /// The part's corners in the figure's frame, exactly as the game draws it: a box tilted by `roll` (in its front face's plane) then turned by
    /// `yaw` about its centre; a frustum standing on `pos`, its base and top turned by `yaw`. For previews that must match the game.
    pub fn corners(&self) -> Vec<[f32; 3]> {
        let (sy, cy) = self.yaw.dsin_cos();
        let turn = |x: f32, y: f32, z: f32| [self.pos[0] + x * cy + z * sy, self.pos[1] + y, self.pos[2] - x * sy + z * cy];
        let mut out = Vec::with_capacity(8);
        match self.shape {
            Shape::Box => {
                let (sr, cr) = self.roll.dsin_cos();
                let h = [self.size[0] / 2.0, self.size[1] / 2.0, self.size[2] / 2.0];
                for sx in [-1.0f32, 1.0] {
                    for syy in [-1.0f32, 1.0] {
                        for sz in [-1.0f32, 1.0] {
                            let (x, y) = (sx * h[0], syy * h[1]);
                            out.push(turn(x * cr - y * sr, x * sr + y * cr, sz * h[2]));
                        }
                    }
                }
            }
            Shape::Frustum => {
                for (hx, hz, y) in [(self.size[0] / 2.0, self.size[2] / 2.0, 0.0), (self.top[0] / 2.0, self.top[1] / 2.0, self.size[1])] {
                    for (sx, sz) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                        out.push(turn(sx * hx, y, sz * hz));
                    }
                }
            }
        }
        out
    }

    /// A copy mirrored across the middle (x to -x, yaw reversed).
    pub fn mirrored(&self) -> Prim {
        Prim { label: format!("{} (mirrored)", self.label), pos: [-self.pos[0], self.pos[1], self.pos[2]], yaw: -self.yaw, roll: -self.roll, ..self.clone() }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Figure {
    pub name: String,
    pub parts: Vec<Prim>,
}

fn arr<const N: usize>(v: Option<&Value>, what: &str) -> Result<[f32; N], String> {
    let a = v.and_then(|x| x.as_array()).filter(|a| a.len() == N).ok_or_else(|| format!("{what} must be {N} numbers"))?;
    let mut out = [0.0f32; N];
    for (i, x) in a.iter().enumerate() {
        out[i] = x.as_f64().filter(|f| f.is_finite()).ok_or_else(|| format!("{what} must be {N} numbers"))? as f32;
    }
    Ok(out)
}

impl Figure {
    pub fn to_json(&self) -> Value {
        json!({
            "name": self.name,
            "parts": self.parts.iter().map(|p| {
                let mut o = json!({"label": p.label, "shape": p.shape.name(), "pos": p.pos, "size": p.size, "top": p.top, "yaw": p.yaw, "colour": p.colour});
                if p.roll != 0.0 {
                    o["roll"] = json!(p.roll);
                }
                o
            }).collect::<Vec<_>>(),
        })
    }

    pub fn parse(text: &str) -> Result<Figure, String> {
        let v: Value = serde_json::from_str(text).map_err(|e| format!("figure json: {e}"))?;
        let name = v.get("name").and_then(|n| n.as_str()).unwrap_or("figure").to_string();
        let list = v.get("parts").and_then(|p| p.as_array()).ok_or("a figure needs a \"parts\" list")?;
        if list.len() > MAX_PARTS {
            return Err(format!("a figure may have at most {MAX_PARTS} parts"));
        }
        let mut parts = Vec::new();
        for (i, p) in list.iter().enumerate() {
            let at = |e: String| format!("part {}: {e}", i + 1);
            let shape = match p.get("shape").and_then(|s| s.as_str()).unwrap_or("box") {
                "box" => Shape::Box,
                "frustum" => Shape::Frustum,
                other => return Err(at(format!("unknown shape {other:?} (box or frustum)"))),
            };
            let size = arr::<3>(p.get("size"), "size").map_err(at)?;
            if size.iter().any(|s| *s <= 0.0 || *s > MAX_SIZE) {
                return Err(at(format!("size must be above 0 and at most {MAX_SIZE}")));
            }
            let colour = arr::<3>(p.get("colour"), "colour").map_err(at)?;
            if colour.iter().any(|c| !(0.0..=MAX_COLOUR).contains(c)) {
                return Err(at(format!("colour must be three numbers from 0 to 1 (up to {MAX_COLOUR} for a light that glows)")));
            }
            let top = if p.get("top").is_some() { arr::<2>(p.get("top"), "top").map_err(at)? } else { [size[0], size[2]] };
            parts.push(Prim {
                label: p.get("label").and_then(|l| l.as_str()).unwrap_or("").to_string(),
                shape,
                pos: arr::<3>(p.get("pos"), "pos").map_err(at)?,
                size,
                top,
                yaw: p.get("yaw").and_then(|y| y.as_f64()).unwrap_or(0.0) as f32,
                roll: p.get("roll").and_then(|y| y.as_f64()).unwrap_or(0.0) as f32,
                colour,
            });
        }
        Ok(Figure { name, parts })
    }

    /// The figure's bounds (lowest, highest), for the preview.
    pub fn bounds(&self) -> ([f32; 3], [f32; 3]) {
        let mut lo = [f32::MAX; 3];
        let mut hi = [f32::MIN; 3];
        for p in &self.parts {
            let (c0, c1) = match p.shape {
                Shape::Box => (
                    [p.pos[0] - p.size[0] / 2.0, p.pos[1] - p.size[1] / 2.0, p.pos[2] - p.size[2] / 2.0],
                    [p.pos[0] + p.size[0] / 2.0, p.pos[1] + p.size[1] / 2.0, p.pos[2] + p.size[2] / 2.0],
                ),
                Shape::Frustum => {
                    let w = p.size[0].max(p.top[0]) / 2.0;
                    let d = p.size[2].max(p.top[1]) / 2.0;
                    ([p.pos[0] - w, p.pos[1], p.pos[2] - d], [p.pos[0] + w, p.pos[1] + p.size[1], p.pos[2] + d])
                }
            };
            for k in 0..3 {
                lo[k] = lo[k].min(c0[k]);
                hi[k] = hi[k].max(c1[k]);
            }
        }
        if self.parts.is_empty() {
            ([0.0; 3], [0.0; 3])
        } else {
            (lo, hi)
        }
    }

    /// A small starter figure: a bell body, a head and two arms, in one colour, standing on the floor.
    pub fn starter(name: &str, colour: [f32; 3]) -> Figure {
        let dark = [colour[0] * 0.6, colour[1] * 0.6, colour[2] * 0.6];
        Figure {
            name: name.to_string(),
            parts: vec![
                Prim {
                    label: "body".into(),
                    shape: Shape::Frustum,
                    pos: [0.0, 0.0, 0.0],
                    size: [20.0, 28.0, 16.0],
                    top: [14.0, 10.0],
                    yaw: 0.0,
                    roll: 0.0,
                    colour,
                },
                Prim::new_box("head", [0.0, 36.0, 0.0], [12.0, 12.0, 12.0], [0.95, 0.80, 0.68]),
                Prim::new_box("left arm", [-12.0, 18.0, 0.0], [5.0, 18.0, 6.0], dark),
                Prim::new_box("right arm", [12.0, 18.0, 0.0], [5.0, 18.0, 6.0], dark),
            ],
        }
    }
}

/// Load `config/characters/<id>/figure.json` through the mod overlay.
impl Figure {
    /// A fingerprint of the figure's parts (their shapes, places and colours; not the labels' formatting or the file's layout).
    pub fn fingerprint(&self) -> String {
        let text = self.to_json().get("parts").map(|p| p.to_string()).unwrap_or_default();
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in text.bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        format!("{h:016x}")
    }
}

/// The key an exported figure carries: the fingerprint of the code drawing it was exported from (`pixbots --export-cast`). While the file's
/// own parts still have that fingerprint it is unedited, and if the code's drawing has changed since, the game draws from the code
/// (2026-11-29: a stale export hid the influencer's new selfie stick). A file saved in the modtools loses the stamp and always wins.
pub const FROM_CODE: &str = "_from_code";

/// A figure file and its export stamp, if it has one.
pub fn load_stamped(id: &str) -> Result<(Figure, Option<String>), String> {
    let rel = format!("config/characters/{id}/figure.json");
    let text = crate::modfs::read_to_string(&rel).map_err(|e| format!("{rel}: {e}"))?;
    let f = Figure::parse(&text).map_err(|e| format!("{rel}: {e}"))?;
    let stamp = serde_json::from_str::<Value>(&text).ok().and_then(|v| v.get(FROM_CODE).and_then(|s| s.as_str()).map(str::to_string));
    Ok((f, stamp))
}

/// Which drawing to use for a character with a figure file: the file, unless it is an unedited export of a code drawing that has changed
/// since (then the code: `false`). `code` is the fingerprint of the code's drawing now (None: the character is not drawn by code).
pub fn file_wins(file: &Figure, stamp: Option<&str>, code: Option<&str>) -> bool {
    match (stamp, code) {
        (Some(s), Some(c)) => file.fingerprint() != s || s == c,
        _ => true,
    }
}

pub fn load(id: &str) -> Result<Figure, String> {
    let rel = format!("config/characters/{id}/figure.json");
    let text = crate::modfs::read_to_string(&rel).map_err(|e| format!("{rel}: {e}"))?;
    Figure::parse(&text).map_err(|e| format!("{rel}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unedited_export_gives_way_to_a_newer_code_drawing_and_an_edited_file_never_does() {
        let fig = |x: f32| Figure::parse(&format!(r#"{{"name":"t","parts":[{{"shape":"box","pos":[{x},0,0],"size":[1,1,1],"colour":[1,0,0]}}]}}"#)).unwrap();
        let exported = fig(1.0);
        let stamp = exported.fingerprint();
        let code_same = stamp.clone();
        let code_new = fig(2.0).fingerprint();
        assert!(file_wins(&exported, Some(&stamp), Some(&code_same)), "unedited, code unchanged: the file (it is the same)");
        assert!(!file_wins(&exported, Some(&stamp), Some(&code_new)), "unedited, code changed: the code");
        let edited = fig(5.0);
        assert!(file_wins(&edited, Some(&stamp), Some(&code_new)), "edited: the file, whatever the code did");
        assert!(file_wins(&exported, None, Some(&code_new)), "no stamp (saved in the modtools, or old): the file");
        assert!(file_wins(&exported, Some(&stamp), None), "not a code character: the file");
        assert_eq!(fig(1.0).fingerprint(), stamp, "the same parts, the same fingerprint");
    }

    #[test]
    fn corners_follow_the_turn_the_tilt_and_the_taper() {
        let b = Prim::new_box("b", [10.0, 5.0, 0.0], [4.0, 2.0, 2.0], [1.0; 3]);
        let xs: Vec<f32> = b.corners().iter().map(|c| c[0]).collect();
        assert!(xs.iter().cloned().fold(f32::MAX, f32::min) == 8.0 && xs.iter().cloned().fold(f32::MIN, f32::max) == 12.0);
        let turned = Prim { yaw: std::f32::consts::FRAC_PI_2, ..b.clone() };
        let zs: Vec<f32> = turned.corners().iter().map(|c| c[2]).collect();
        assert!((zs.iter().cloned().fold(f32::MIN, f32::max) - 2.0).abs() < 1e-4, "a quarter turn puts the long side along z: {zs:?}");
        let tilted = Prim { roll: std::f32::consts::FRAC_PI_2, ..b.clone() };
        let ys: Vec<f32> = tilted.corners().iter().map(|c| c[1]).collect();
        assert!((ys.iter().cloned().fold(f32::MIN, f32::max) - 7.0).abs() < 1e-4, "a quarter tilt stands the long side up: {ys:?}");
        let f = Prim { shape: Shape::Frustum, top: [0.0, 0.0], ..Prim::new_box("f", [0.0; 3], [4.0, 6.0, 4.0], [1.0; 3]) };
        assert!(f.corners()[4..].iter().all(|c| c[0] == 0.0 && c[1] == 6.0 && c[2] == 0.0), "a pyramid's top is a point");
    }

    #[test]
    fn a_figure_round_trips_and_mirrors() {
        let f = Figure::starter("Pip", [0.3, 0.5, 0.8]);
        assert_eq!(Figure::parse(&f.to_json().to_string()).unwrap(), f);
        let m = f.parts[2].mirrored();
        assert_eq!(m.pos, [12.0, 18.0, 0.0]);
        let (lo, hi) = f.bounds();
        assert!(lo[1] == 0.0 && hi[1] > 40.0, "{lo:?} {hi:?}");
    }

    #[test]
    fn a_bad_figure_names_the_part_and_the_problem() {
        assert!(Figure::parse("{}").unwrap_err().contains("parts"));
        assert!(Figure::parse(r#"{"parts":[{"shape":"sphere","size":[1,1,1],"pos":[0,0,0],"colour":[1,1,1]}]}"#).unwrap_err().contains("part 1"));
        assert!(Figure::parse(r#"{"parts":[{"size":[0,1,1],"pos":[0,0,0],"colour":[1,1,1]}]}"#).unwrap_err().contains("size"));
        assert!(Figure::parse(r#"{"parts":[{"size":[1,1,1],"pos":[0,0,0],"colour":[5,1,1]}]}"#).unwrap_err().contains("colour"));
        assert!(
            Figure::parse(r#"{"parts":[{"size":[1,1,1],"pos":[0,0,0],"colour":[2,1,1],"roll":0.3}]}"#).unwrap().parts[0].roll == 0.3,
            "a glowing, tilted part"
        );
        assert!(Figure::parse(r#"{"parts":[{"size":[1,1,1],"pos":[0,0],"colour":[1,1,1]}]}"#).unwrap_err().contains("pos"));
    }
}
