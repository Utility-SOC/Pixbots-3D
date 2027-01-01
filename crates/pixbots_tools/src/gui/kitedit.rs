//! The kit editor: the game's sculpting studio with exact numbers, any colour, single corners, twist and bend, and models from other 3D programs.
//! The part is drawn by a small renderer of its own (a depth buffer into a picture), so the page needs nothing from the graphics card.

use crate::kitwork::{self, slot_name, Work, SLOTS};
use eframe::egui;
use pixbots_build::mesh::{MeshMode, Vertex};
use pixbots_build::sculpt::{raycast_verts, SculptBrush, SculptSet, SculptShape, MAX_POS};
use pixbots_build::{kit, kit_tier, BodySlot, Chassis};
use std::path::{Path, PathBuf};

type V3 = [f32; 3];

const MAKERS: [&str; 9] = ["", "farsight", "aegis", "shadow", "velocity", "keeneye", "prime", "gridwork", "heartwood"];
const COLOURS: [(&str, V3); 6] = [
    ("Steel", [0.62, 0.66, 0.72]),
    ("Dark", [0.22, 0.24, 0.28]),
    ("White", [0.92, 0.92, 0.90]),
    ("Red", [0.80, 0.16, 0.14]),
    ("Yellow", [0.95, 0.75, 0.10]),
    ("Blue", [0.16, 0.36, 0.80]),
];

#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Select,
    Brush,
    Points,
}

pub struct KitPage {
    work: Work,
    tool: Tool,
    brush: SculptBrush,
    radius: f32,
    strength: f32,
    both: bool,
    /// The part shown, in which maker's kit and at which tier, on which bot.
    slot: usize,
    maker: usize,
    tier: u8,
    bot: String,
    base: Option<(String, Vec<Vertex>, V3)>,
    colour: V3,
    // the camera
    yaw: f32,
    pitch: f32,
    dist: f32,
    look: V3,
    picture: Option<(u64, egui::TextureHandle)>,
    grab: Option<V3>,
    // files
    into: String,
    name: String,
    model: String,
    model_size: f32,
    said: String,
    sure: Option<Ask>,
}

#[derive(Clone, PartialEq)]
enum Ask {
    New,
    Worn,
    File(PathBuf),
}

impl Default for KitPage {
    fn default() -> Self {
        KitPage {
            work: Work::default(),
            tool: Tool::Select,
            brush: SculptBrush::Pull,
            radius: 1.8,
            strength: 0.12,
            both: false,
            slot: 0,
            maker: 1,
            tier: 0,
            bot: "starter".into(),
            base: None,
            colour: COLOURS[0].1,
            yaw: 3.7,
            pitch: 0.35,
            dist: 24.0,
            look: [0.0; 3],
            picture: None,
            grab: None,
            into: String::new(),
            name: String::new(),
            model: String::new(),
            model_size: 3.0,
            said: String::new(),
            sure: None,
        }
    }
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: V3, b: V3, k: f32) -> V3 {
    [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
}
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn unit(a: V3) -> V3 {
    let l = dot(a, a).sqrt().max(1e-9);
    [a[0] / l, a[1] / l, a[2] / l]
}

/// Where the eye is and which way the picture's right, up and depth go.
#[derive(Clone, Copy)]
struct Cam {
    eye: V3,
    right: V3,
    up: V3,
    ahead: V3,
    /// Pixels a metre at one metre away.
    zoom: f32,
    mid: [f32; 2],
}

impl Cam {
    fn new(yaw: f32, pitch: f32, dist: f32, look: V3, size: [f32; 2]) -> Cam {
        let back = [yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos()];
        let ahead = [-back[0], -back[1], -back[2]];
        let right = unit(cross(ahead, [0.0, 1.0, 0.0]));
        Cam { eye: add(look, back, dist), right, up: cross(right, ahead), ahead, zoom: size[1] * 1.37, mid: [size[0] * 0.5, size[1] * 0.5] }
    }

    /// Pixel x and y, and the distance ahead.
    fn see(&self, p: V3) -> Option<[f32; 3]> {
        let d = sub(p, self.eye);
        let z = dot(d, self.ahead);
        (z > 0.2).then(|| [self.mid[0] + dot(d, self.right) * self.zoom / z, self.mid[1] - dot(d, self.up) * self.zoom / z, z])
    }

    fn ray(&self, at: [f32; 2]) -> V3 {
        let (x, y) = ((at[0] - self.mid[0]) / self.zoom, (self.mid[1] - at[1]) / self.zoom);
        unit(add(add(self.ahead, self.right, x), self.up, y))
    }

    /// A movement of so many pixels at distance `z`, in metres.
    fn slide(&self, px: [f32; 2], z: f32) -> V3 {
        add(add([0.0; 3], self.right, px[0] * z / self.zoom), self.up, -px[1] * z / self.zoom)
    }
}

/// A picture with a depth for every pixel.
struct Canvas {
    w: usize,
    h: usize,
    px: Vec<egui::Color32>,
    depth: Vec<f32>,
}

impl Canvas {
    fn new(w: usize, h: usize) -> Canvas {
        Canvas { w, h, px: vec![egui::Color32::from_rgb(38, 42, 50); w * h], depth: vec![0.0; w * h] }
    }

    fn triangle(&mut self, cam: &Cam, p: [V3; 3], normal: V3, colour: V3, lit: f32) {
        let (Some(a), Some(b), Some(c)) = (cam.see(p[0]), cam.see(p[1]), cam.see(p[2])) else { return };
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
        if area.abs() < 1e-6 {
            return;
        }
        // (both sides are drawn: a model from elsewhere may be wound either way)
        let n = if dot(normal, sub(cam.eye, p[0])) < 0.0 { [-normal[0], -normal[1], -normal[2]] } else { normal };
        let shade = 0.38 + 0.50 * dot(n, unit([0.45, 0.80, 0.40])).max(0.0) + 0.16 * dot(n, unit(sub(cam.eye, p[0]))).max(0.0) + lit;
        let byte = |x: f32| ((x * shade).clamp(0.0, 1.0).powf(1.0 / 1.6) * 255.0) as u8;
        let col = egui::Color32::from_rgb(byte(colour[0]), byte(colour[1]), byte(colour[2]));
        let span = |k: usize, top: usize| {
            let (lo, hi) = (a[k].min(b[k]).min(c[k]), a[k].max(b[k]).max(c[k]));
            (lo.floor().clamp(0.0, top as f32) as usize, (hi.ceil().clamp(0.0, top as f32)) as usize)
        };
        let ((x0, x1), (y0, y1)) = (span(0, self.w), span(1, self.h));
        let (ia, ib, ic) = (1.0 / a[2], 1.0 / b[2], 1.0 / c[2]);
        for y in y0..y1 {
            for x in x0..x1 {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let u = ((b[0] - fx) * (c[1] - fy) - (c[0] - fx) * (b[1] - fy)) / area;
                let v = ((c[0] - fx) * (a[1] - fy) - (a[0] - fx) * (c[1] - fy)) / area;
                let w = 1.0 - u - v;
                if u < 0.0 || v < 0.0 || w < 0.0 {
                    continue;
                }
                let near = u * ia + v * ib + w * ic;
                let i = y * self.w + x;
                if near > self.depth[i] {
                    (self.depth[i], self.px[i]) = (near, col);
                }
            }
        }
    }
}

impl KitPage {
    /// Just in front of the part's middle (the bot faces -z), where a new piece goes.
    fn front(&self) -> V3 {
        self.base.as_ref().filter(|b| !b.1.is_empty()).map_or([0.0; 3], |b| [b.2[0], b.2[1], b.1.iter().map(|v| v.pos[2]).fold(f32::MAX, f32::min)])
    }

    fn slot(&self) -> BodySlot {
        SLOTS[self.slot].0
    }

    /// The part under the pieces, as the game builds it: its triangles and its middle.
    fn base(&mut self, root: &Path) -> (&[Vertex], V3) {
        let key = format!("{}|{}|{}|{}", self.bot, self.slot, self.maker, self.tier);
        if self.base.as_ref().is_none_or(|b| b.0 != key) {
            let slot = self.slot();
            let mut set = kit::KitSet::all(MAKERS[self.maker]);
            set.tier = self.tier;
            let path = root.join("config/builds").join(format!("{}.json", self.bot));
            let verts = match pixbots_build::load_build(&path.to_string_lossy()) {
                Ok(b) => {
                    let chassis = Chassis::standard().with_kits(set);
                    pixbots_build::build_meshes(&b, &chassis, MeshMode::Fold).into_iter().find(|p| p.slot == slot).map(|p| p.verts).unwrap_or_default()
                }
                Err(e) => {
                    self.said = e;
                    Vec::new()
                }
            };
            let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
            for v in &verts {
                for k in 0..3 {
                    lo[k] = lo[k].min(v.pos[k]);
                    hi[k] = hi[k].max(v.pos[k]);
                }
            }
            let mid = if verts.is_empty() { [0.0; 3] } else { [0, 1, 2].map(|k| (lo[k] + hi[k]) * 0.5) };
            self.look = mid;
            self.base = Some((key, verts, mid));
            self.work.stamp += 1;
        }
        self.base.as_ref().map_or((&[], [0.0; 3]), |b| (&b.1, b.2))
    }

    fn paint(&self, cam: &Cam, size: [usize; 2]) -> egui::ColorImage {
        let mut c = Canvas::new(size[0], size[1]);
        for t in self.base.iter().flat_map(|b| b.1.as_chunks::<3>().0) {
            c.triangle(cam, [t[0].pos, t[1].pos, t[2].pos], t[0].normal, t[0].color, 0.0);
        }
        for (i, p) in self.work.set.pieces.iter().enumerate().filter(|(_, p)| p.slot == self.slot()) {
            let lit = if self.work.active == Some(i) { 0.14 } else { 0.0 };
            for t in p.to_mesh_verts().as_chunks::<3>().0 {
                c.triangle(cam, [t[0].pos, t[1].pos, t[2].pos], t[0].normal, t[0].color, lit);
            }
        }
        egui::ColorImage::new(size, c.px)
    }

    fn told<T>(&mut self, r: Result<T, String>, done: &str) -> Option<T> {
        match r {
            Ok(v) => {
                if !done.is_empty() {
                    self.said = done.to_string();
                }
                Some(v)
            }
            Err(e) => {
                self.said = e;
                None
            }
        }
    }

    /// Open something else, or ask first when what is open was not saved.
    fn ask(&mut self, what: Ask) {
        if self.work.dirty {
            self.sure = Some(what);
        } else {
            self.load(what);
        }
    }

    fn load(&mut self, what: Ask) {
        self.sure = None;
        let set = match &what {
            Ask::New => Ok(SculptSet::default()),
            Ask::Worn => match SculptSet::path() {
                Some(p) if p.exists() => kitwork::open(&p),
                _ => Err("your bot wears no pieces of its own yet".into()),
            },
            Ask::File(p) => kitwork::open(p),
        };
        if let Some(set) = self.told(set, "Opened.") {
            let stamp = self.work.stamp;
            self.work = Work::new(set);
            self.work.stamp = stamp + 1;
            if let Some(s) = self.work.piece().map(|p| p.slot) {
                self.slot = SLOTS.iter().position(|x| x.0 == s).unwrap_or(0);
            }
            if let Ask::File(p) = what {
                self.name = p.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            }
        }
    }

    fn base_dir(&self, root: &Path) -> PathBuf {
        if self.into.is_empty() {
            root.to_path_buf()
        } else {
            root.join("mods").join(&self.into)
        }
    }

    pub fn ui(&mut self, root: &Path, ui: &mut egui::Ui) {
        egui::Panel::left("kit_left").default_size(250.0).show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt("kit_left_scroll").show(ui, |ui| self.left(root, ui));
        });
        egui::Panel::right("kit_right").default_size(270.0).show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt("kit_right_scroll").show(ui, |ui| self.right(ui));
        });
        egui::CentralPanel::default().show(ui, |ui| self.middle(root, ui));
        if !ui.input(|i| i.pointer.any_down()) {
            self.work.settle();
        }
    }

    fn left(&mut self, root: &Path, ui: &mut egui::Ui) {
        ui.heading("Kit editor");
        ui.horizontal_wrapped(|ui| {
            if ui.button("New").clicked() {
                self.ask(Ask::New);
            }
            if ui.button("Open what my bot wears").clicked() {
                self.ask(Ask::Worn);
            }
        });
        if let Some(what) = self.sure.clone() {
            ui.colored_label(egui::Color32::YELLOW, "The kit that is open has not been saved.");
            ui.horizontal(|ui| {
                if ui.button("Open without saving").clicked() {
                    self.load(what);
                }
                if ui.button("Cancel").clicked() {
                    self.sure = None;
                }
            });
        }
        ui.horizontal(|ui| {
            ui.label("Folder");
            egui::ComboBox::from_id_salt("kit_into").selected_text(if self.into.is_empty() { "the game's config" } else { &self.into }).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.into, String::new(), "the game's config");
                for (dir, _) in pixbots_build::modfs::discover(&root.join("mods")) {
                    let name = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    ui.selectable_value(&mut self.into, name.clone(), name);
                }
            });
        });
        for p in super::list(&self.base_dir(root).join("config/sculpts"), true) {
            let name = p.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            if ui.link(name).clicked() {
                self.ask(Ask::File(p));
            }
        }
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.name).hint_text("name").desired_width(110.0));
            if ui.button("Save").clicked() {
                let r = kitwork::file_for(&self.base_dir(root), &self.name).and_then(|p| kitwork::save(&self.work.set, &p).map(|_| p));
                if let Some(p) = self.told(r, "") {
                    self.said = format!("Saved {}", p.display());
                    self.work.dirty = false;
                }
            }
        });
        if ui
            .button("Wear it on my bot")
            .on_hover_text("Puts this kit on your own bot. What it wore is kept beside it as a .bak file. Close the game first.")
            .clicked()
        {
            let r = SculptSet::path().ok_or("your save folder was not found".to_string()).and_then(|p| kitwork::save(&self.work.set, &p));
            if self.told(r, "Your bot wears it from the next start of the game.").is_some() {
                self.work.dirty = false;
            }
        }
        ui.separator();
        ui.label("Show it on");
        ui.horizontal_wrapped(|ui| {
            for (i, s) in SLOTS.iter().enumerate() {
                if ui.selectable_label(self.slot == i, s.1).clicked() {
                    self.slot = i;
                    let slot = self.slot();
                    let first = self.work.set.pieces.iter().position(|p| p.slot == slot);
                    self.work.select(first);
                }
            }
        });
        ui.horizontal(|ui| {
            let shown = |m: &str| if m.is_empty() { "no kit".to_string() } else { m.to_string() };
            egui::ComboBox::from_id_salt("kit_base").selected_text(shown(MAKERS[self.maker])).width(90.0).show_ui(ui, |ui| {
                for (i, m) in MAKERS.iter().enumerate() {
                    ui.selectable_value(&mut self.maker, i, shown(m));
                }
            });
            egui::ComboBox::from_id_salt("kit_base_tier").selected_text(kit_tier::tier_name(self.tier)).width(110.0).show_ui(ui, |ui| {
                for t in 0..=kit_tier::MAX_TIER {
                    ui.selectable_value(&mut self.tier, t, kit_tier::tier_name(t));
                }
            });
        });
        ui.horizontal(|ui| {
            ui.label("Bot");
            egui::ComboBox::from_id_salt("kit_bot").selected_text(&self.bot).show_ui(ui, |ui| {
                for p in super::list(&root.join("config/builds"), true) {
                    let n = p.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    ui.selectable_value(&mut self.bot, n.clone(), n);
                }
            });
        });
        ui.separator();
        ui.label(format!("Pieces ({} of {})", self.work.set.pieces.len(), kitwork::MAX_PIECES));
        ui.horizontal_wrapped(|ui| {
            for s in SculptShape::ALL {
                if ui.button(format!("+ {}", s.name().to_lowercase())).clicked() {
                    let at = self.front();
                    let r = self.work.add_shape(self.slot(), s, self.colour, at);
                    self.told(r, "Added. Drag it onto the part, or type where it goes.");
                }
            }
        });
        let slot = self.slot();
        let rows: Vec<(usize, String)> = (self.work.set.pieces.iter().enumerate())
            .filter(|(_, p)| p.slot == slot)
            .map(|(i, p)| (i, format!("{}. {} ({} triangles)", i + 1, p.shape.name().to_lowercase(), p.tris.len())))
            .collect();
        for (i, label) in rows {
            if ui.selectable_label(self.work.active == Some(i), label).clicked() {
                self.work.select(Some(i));
                self.work.stamp += 1;
            }
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("Duplicate").clicked() {
                let r = self.work.duplicate();
                self.told(r, "Duplicated.");
            }
            if ui.button("Mirror").on_hover_text("A mirrored copy on the other side").clicked() {
                let r = self.work.mirror();
                self.told(r, "Mirrored.");
            }
            if ui.button("Delete").clicked() {
                self.work.delete();
            }
        });
        if kitwork::other_side(slot) != slot
            && ui.button(format!("Copy everything here to the {}", slot_name(kitwork::other_side(slot)).to_lowercase())).clicked()
        {
            let r = self.work.mirror_part(slot);
            self.told(r, "Copied to the other side.");
        }
        ui.separator();
        ui.label("Models from other programs (.obj)");
        ui.add(egui::TextEdit::singleline(&mut self.model).hint_text("path of the file").desired_width(f32::INFINITY));
        ui.horizontal(|ui| {
            ui.add(egui::DragValue::new(&mut self.model_size).range(0.3..=16.0).speed(0.05).suffix(" m"));
            if ui.button("Bring in").clicked() {
                let path = PathBuf::from(self.model.trim());
                let r = std::fs::read_to_string(&path)
                    .map_err(|e| format!("{}: {e}", path.display()))
                    .and_then(|t| kitwork::read_obj(&t, self.slot(), self.colour, self.model_size))
                    .and_then(|mut p| {
                        p.pos = self.front();
                        self.work.add_piece(p)
                    });
                self.told(r, "Brought in.");
            }
            if ui.button("Send out").on_hover_text("Writes every piece of the kit to that path").clicked() {
                let path = PathBuf::from(self.model.trim());
                let r = if path.extension().is_none_or(|e| e != "obj") {
                    Err("give a path that ends in .obj".to_string())
                } else if path.exists() {
                    Err("that file is already there: choose another name".to_string())
                } else {
                    std::fs::write(&path, kitwork::write_obj(&self.work.set, None)).map_err(|e| format!("{}: {e}", path.display()))
                };
                self.told(r, "Written.");
            }
        });
    }

    fn right(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.add_enabled(self.work.can_undo(), egui::Button::new("Undo")).clicked() {
                self.work.undo();
            }
            if ui.add_enabled(self.work.can_redo(), egui::Button::new("Redo")).clicked() {
                self.work.redo();
            }
        });
        ui.separator();
        ui.horizontal(|ui| {
            for (t, name) in [(Tool::Select, "Pick and move"), (Tool::Brush, "Brush"), (Tool::Points, "Corners")] {
                ui.selectable_value(&mut self.tool, t, name);
            }
        });
        match self.tool {
            Tool::Select => {
                ui.label("Drag a piece to slide it over the part.");
            }
            Tool::Brush => {
                ui.horizontal_wrapped(|ui| {
                    for b in SculptBrush::ALL.into_iter().filter(|b| *b != SculptBrush::Move) {
                        ui.selectable_value(&mut self.brush, b, b.name().to_lowercase());
                    }
                });
                ui.add(egui::Slider::new(&mut self.radius, 0.2..=6.0).text("size"));
                ui.add(egui::Slider::new(&mut self.strength, 0.01..=1.0).text("strength"));
                ui.checkbox(&mut self.both, "both halves at once");
                ui.label("Shift smooths, Ctrl turns the brush round.");
            }
            Tool::Points => {
                ui.label(format!("{} corner(s) picked. Click one; Shift adds more; drag to move them.", self.work.points.len()));
                let mut d = [0.0f32; 3];
                ui.horizontal(|ui| {
                    for (k, axis) in ["x", "y", "z"].into_iter().enumerate() {
                        for (sign, mark) in [(-1.0, "-"), (1.0, "+")] {
                            if ui.small_button(format!("{axis}{mark}")).clicked() {
                                d[k] = 0.1 * sign;
                            }
                        }
                    }
                });
                if d != [0.0; 3] {
                    let r = self.work.move_points(d);
                    self.told(r, "");
                }
                if ui.button("Pick every corner").clicked() {
                    self.work.points = (0..self.work.piece().map_or(0, |p| p.verts.len())).collect();
                }
            }
        }
        ui.separator();
        let Some(was) = self.work.piece().cloned() else {
            ui.label("Pick a piece, or add one on the left.");
            return;
        };
        let mut p = was.clone();
        let row = |ui: &mut egui::Ui, name: &str, v: &mut V3, speed: f32, range: std::ops::RangeInclusive<f32>, suffix: &str| -> bool {
            let mut moved = false;
            ui.horizontal(|ui| {
                ui.add_sized([44.0, 18.0], egui::Label::new(name));
                for x in v.iter_mut() {
                    moved |= ui.add(egui::DragValue::new(x).speed(speed).range(range.clone()).max_decimals(2).suffix(suffix)).changed();
                }
            });
            moved
        };
        let mut moved = row(ui, "place", &mut p.pos, 0.02, -MAX_POS..=MAX_POS, "");
        let mut turn = p.rot.map(f32::to_degrees);
        if row(ui, "turn", &mut turn, 0.5, -360.0..=360.0, "°") {
            p.rot = turn.map(f32::to_radians);
            moved = true;
        }
        moved |= row(ui, "size", &mut p.scale, 0.02, 0.1..=8.0, "");
        ui.horizontal_wrapped(|ui| {
            ui.label("colour");
            moved |= ui.color_edit_button_rgb(&mut p.color).changed();
            for (name, c) in COLOURS {
                if ui.small_button(name).clicked() {
                    p.color = c;
                    moved = true;
                }
            }
        });
        if moved {
            self.colour = p.color;
            let r = self.work.change(|x| (x.pos, x.rot, x.scale, x.color) = (p.pos, p.rot, p.scale, p.color));
            self.told(r, "");
        }
        if ui.button("Every piece of this part in this colour").clicked() {
            let (slot, c) = (self.slot(), p.color);
            self.work.set.pieces.iter_mut().filter(|x| x.slot == slot).for_each(|x| x.color = c);
            self.work.touch();
        }
        ui.separator();
        type Shape = (&'static str, fn(&mut pixbots_build::sculpt::SculptPiece));
        let all: [Shape; 6] = [
            ("Twist left", |p| kitwork::twist(p, 0.2)),
            ("Twist right", |p| kitwork::twist(p, -0.2)),
            ("Bend back", |p| kitwork::bend(p, 0.1)),
            ("Bend forward", |p| kitwork::bend(p, -0.1)),
            ("Smooth all", kitwork::smooth),
            ("Finer", |p| {
                p.subdivide();
            }),
        ];
        ui.horizontal_wrapped(|ui| {
            for (name, f) in all {
                if ui.button(name).clicked() {
                    let r = self.work.change(f);
                    self.told(r, "");
                }
            }
        });
        // (the ends are part of the plain shape, so changing them starts the piece again)
        let plain = was.verts.len() == pixbots_build::sculpt::SculptPiece::new(was.slot, was.shape, was.color).verts.len();
        if plain {
            let (mut top, mut bottom) = (p.taper_top, p.taper_bottom);
            ui.label("ends (the piece goes back to its plain shape first)");
            let a = ui.add(egui::Slider::new(&mut top, 0.15..=2.0).text("top")).changed();
            let b = ui.add(egui::Slider::new(&mut bottom, 0.15..=2.0).text("bottom")).changed();
            if a || b {
                let r = self.work.change(|x| x.set_taper(top, bottom));
                self.work.points.clear();
                self.told(r, "");
            }
        }
    }

    fn middle(&mut self, root: &Path, ui: &mut egui::Ui) {
        ui.label(if self.said.is_empty() { "Right drag turns the view, the wheel comes closer, middle drag slides it." } else { &self.said });
        self.base(root);
        let size = ui.available_size().max(egui::vec2(160.0, 160.0));
        let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
        // (at most 900 pixels wide: an old laptop draws that while you drag)
        let shrink = (900.0 / size.x).min(1.0);
        let px = [(size.x * shrink) as usize, (size.y * shrink) as usize];
        let (delta, wheel, keys) = ui.input(|i| (i.pointer.delta(), i.smooth_scroll_delta().y, i.modifiers));
        if resp.dragged_by(egui::PointerButton::Secondary) {
            self.yaw -= delta.x * 0.008;
            self.pitch = (self.pitch + delta.y * 0.008).clamp(-1.5, 1.5);
            self.work.stamp += 1;
        }
        if resp.hovered() && wheel != 0.0 {
            self.dist = (self.dist * (1.0 - wheel * 0.002)).clamp(3.0, 120.0);
            self.work.stamp += 1;
        }
        let cam = Cam::new(self.yaw, self.pitch, self.dist, self.look, [px[0] as f32, px[1] as f32]);
        let step = [delta.x * shrink, delta.y * shrink];
        if resp.dragged_by(egui::PointerButton::Middle) {
            let d = cam.slide(step, self.dist);
            self.look = sub(self.look, d);
            self.work.stamp += 1;
        }
        // (a drag is known only once the hand has moved a little: it began where the button went down)
        let pressed = if resp.drag_started() { ui.input(|i| i.pointer.press_origin()) } else { None };
        let at = pressed.or(resp.interact_pointer_pos()).or(resp.hover_pos()).map(|p| [(p.x - rect.left()) * shrink, (p.y - rect.top()) * shrink]);
        if let Some(at) = at {
            self.hand(&cam, at, step, &resp, keys);
        }
        // the picture is drawn again only when something in it changed
        let stamp = self.work.stamp.wrapping_mul(8191) ^ ((px[0] as u64) << 40) ^ ((px[1] as u64) << 20);
        if self.picture.as_ref().is_none_or(|p| p.0 != stamp) {
            let cam = Cam::new(self.yaw, self.pitch, self.dist, self.look, [px[0] as f32, px[1] as f32]);
            let t = ui.ctx().load_texture("kit_view", self.paint(&cam, px), egui::TextureOptions::LINEAR);
            self.picture = Some((stamp, t));
        }
        let painter = ui.painter_at(rect);
        if let Some((_, t)) = &self.picture {
            painter.image(t.id(), rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
        }
        if self.tool == Tool::Points {
            if let Some(p) = self.work.piece() {
                for (i, v) in p.world_verts().into_iter().enumerate() {
                    if let Some(s) = cam.see(v) {
                        let picked = self.work.points.contains(&i);
                        let (r, c) = if picked { (4.0, egui::Color32::YELLOW) } else { (1.8, egui::Color32::from_rgb(150, 220, 255)) };
                        painter.circle_filled(rect.min + egui::vec2(s[0], s[1]) / shrink, r, c);
                    }
                }
            }
        }
        if let (Tool::Brush, Some(at)) = (self.tool, resp.hover_pos()) {
            painter.circle_stroke(at, self.radius * cam.zoom / self.dist / shrink, egui::Stroke::new(1.0, egui::Color32::YELLOW));
        }
    }

    /// What the left button does in the picture.
    fn hand(&mut self, cam: &Cam, at: [f32; 2], step: [f32; 2], resp: &egui::Response, keys: egui::Modifiers) {
        let ray = cam.ray(at);
        let slot = self.slot();
        let hit = (self.work.set.pieces.iter().enumerate())
            .filter(|(_, p)| p.slot == slot)
            .filter_map(|(i, p)| p.raycast(cam.eye, ray).map(|h| (i, h)))
            .min_by(|a, b| a.1 .0.total_cmp(&b.1 .0));
        let started = resp.drag_started_by(egui::PointerButton::Primary);
        let dragged = resp.dragged_by(egui::PointerButton::Primary);
        match self.tool {
            Tool::Select => {
                if resp.clicked() || started {
                    self.work.select(hit.map(|h| h.0));
                    self.work.stamp += 1;
                }
                if dragged && !started && step != [0.0; 2] && self.work.active.is_some() {
                    // over the part it lies on the part; beside it, it slides in the plane of the picture
                    let on = self.base.as_ref().and_then(|b| raycast_verts(&b.1, cam.eye, ray)).map(|h| h.1);
                    let r = self.work.change(|p| {
                        p.pos = on.unwrap_or_else(|| {
                            let z = dot(sub(p.pos, cam.eye), cam.ahead).max(1.0);
                            add(p.pos, cam.slide(step, z), 1.0)
                        });
                    });
                    self.told(r, "");
                }
            }
            Tool::Brush => {
                if started {
                    self.work.select(hit.map(|h| h.0).or(self.work.active));
                    self.grab = hit.map(|h| h.1 .1);
                }
                let Some((_, (_, place, normal))) = hit.filter(|h| Some(h.0) == self.work.active) else { return };
                if (dragged && step != [0.0; 2]) || resp.clicked() {
                    let brush = if keys.shift { SculptBrush::Round } else { self.brush };
                    let grab = self.grab.map_or([0.0; 3], |g| sub(place, g));
                    self.grab = Some(place);
                    let r = self.work.brush(brush, place, normal, self.radius, self.strength, keys.command, grab, self.both);
                    self.told(r, "");
                }
            }
            Tool::Points => {
                let Some(p) = self.work.piece() else { return };
                if resp.clicked() || started {
                    let near = (p.world_verts().into_iter().enumerate())
                        .filter_map(|(i, v)| cam.see(v).map(|s| (i, (s[0] - at[0]).hypot(s[1] - at[1]), s[2])))
                        .filter(|c| c.1 < 9.0)
                        .min_by(|a, b| (a.1 + a.2 * 0.5).total_cmp(&(b.1 + b.2 * 0.5)));
                    match near {
                        Some((i, ..)) if started && self.work.points.contains(&i) => {}
                        Some((i, ..)) => {
                            let twins = self.work.with_twins(i);
                            if !keys.shift {
                                self.work.points.clear();
                            }
                            self.work.points.extend(twins);
                        }
                        None if !keys.shift => self.work.points.clear(),
                        None => {}
                    }
                }
                if dragged && !started && step != [0.0; 2] && !self.work.points.is_empty() {
                    let z = self.work.piece().and_then(|p| Some(dot(sub(*p.world_verts().get(self.work.points[0])?, cam.eye), cam.ahead))).unwrap_or(self.dist);
                    let r = self.work.move_points(cam.slide(step, z));
                    self.told(r, "");
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    #[test]
    fn the_page_draws_every_part_and_tool() {
        let mut p = KitPage::default();
        for slot in 0..SLOTS.len() {
            p.slot = slot;
            p.maker = slot + 1;
            p.tier = slot as u8;
            p.work.add_shape(SLOTS[slot].0, SculptShape::ALL[slot % 5], [0.5; 3], [0.0; 3]).unwrap();
            for tool in [Tool::Select, Tool::Brush, Tool::Points] {
                p.tool = tool;
                egui::__run_test_ui(|ui| p.ui(&root(), ui));
            }
            assert!(!p.base(&root()).0.is_empty(), "{}", SLOTS[slot].1);
        }
    }

    #[test]
    fn what_is_near_hides_what_is_behind_and_a_ray_goes_where_the_eye_sees() {
        let cam = Cam::new(0.4, 0.3, 20.0, [1.0, 2.0, 3.0], [200.0, 160.0]);
        let s = cam.see([1.0, 2.0, 3.0]).unwrap();
        assert!((s[0] - 100.0).abs() < 1e-3 && (s[1] - 80.0).abs() < 1e-3 && (s[2] - 20.0).abs() < 1e-3);
        let p = [2.5, 3.0, 1.0];
        let s = cam.see(p).unwrap();
        let d = unit(sub(p, cam.eye));
        assert!(dot(cam.ray([s[0], s[1]]), d) > 0.99999);
        let moved = cam.see(add(p, cam.slide([7.0, -4.0], s[2]), 1.0)).unwrap();
        assert!((moved[0] - s[0] - 7.0).abs() < 0.01 && (moved[1] - s[1] + 4.0).abs() < 0.01);

        let cam = Cam::new(0.0, 0.0, 10.0, [0.0; 3], [40.0, 40.0]);
        let at = |z: f32| [[-5.0, -5.0, z], [5.0, -5.0, z], [0.0, 6.0, z]];
        let mut c = Canvas::new(40, 40);
        c.triangle(&cam, at(1.0), [0.0, 0.0, 1.0], [1.0, 0.0, 0.0], 0.0);
        c.triangle(&cam, at(-1.0), [0.0, 0.0, 1.0], [0.0, 1.0, 0.0], 0.0);
        let mid = c.px[20 * 40 + 20];
        assert!(mid.r() > 100 && mid.g() == 0, "the red one is in front: {mid:?}");
    }

    /// Real mouse movements over the picture: each tool does its work, and one drag is one undo step.
    #[test]
    fn dragging_in_the_picture_moves_bends_and_picks() {
        let mut p = KitPage { slot: 1, ..Default::default() };
        p.base(&root());
        let front = p.front();
        p.work.add_shape(BodySlot::LeftArm, SculptShape::Box, [0.5; 3], front).unwrap();
        p.work.change(|x| x.scale = [3.0; 3]).unwrap();
        p.work.settle();
        p.look = front;
        let ctx = egui::Context::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0));
        // the middle of the picture, between the two side panels: the box is there
        let mid = egui::pos2(595.0, 410.0);
        let drag = |p: &mut KitPage, button: egui::PointerButton| {
            let press = |at, pressed| egui::Event::PointerButton { pos: at, button, pressed, modifiers: Default::default() };
            let mut frames: Vec<Vec<egui::Event>> = vec![vec![], vec![egui::Event::PointerMoved(mid)], vec![press(mid, true)]];
            frames.extend((1..=6).map(|k| vec![egui::Event::PointerMoved(mid + egui::vec2(4.0, 3.0) * k as f32)]));
            frames.push(vec![press(mid + egui::vec2(24.0, 18.0), false)]);
            frames.push(vec![]);
            for events in frames {
                ctx.run_ui(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ui| p.ui(&root(), ui)).drop_without_applying_deltas();
            }
        };
        let piece = |p: &KitPage| p.work.piece().cloned().expect("still picked");

        let yaw = p.yaw;
        drag(&mut p, egui::PointerButton::Secondary);
        assert_ne!(p.yaw, yaw, "the right button turns the view");
        p.yaw = yaw;
        p.pitch = 0.35;

        let was = piece(&p);
        drag(&mut p, egui::PointerButton::Primary);
        assert_ne!(piece(&p).pos, was.pos, "the piece slides");
        p.work.undo();
        assert_eq!(piece(&p).pos, was.pos, "one drag, one step");

        p.tool = Tool::Brush;
        drag(&mut p, egui::PointerButton::Primary);
        assert_ne!(piece(&p).verts, was.verts, "the brush changes it");
        p.work.undo();
        assert_eq!(piece(&p).verts, was.verts);

        p.tool = Tool::Points;
        // a corner brought to the middle of the picture is picked and dragged
        let corner = piece(&p).world_verts()[0];
        p.look = corner;
        p.dist = 12.0;
        drag(&mut p, egui::PointerButton::Primary);
        assert!(!p.work.points.is_empty(), "a corner was picked");
        assert_ne!(piece(&p).verts, was.verts, "and moved");
    }
}
