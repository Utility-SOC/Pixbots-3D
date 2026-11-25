//! The modtools' windows (egui, P3.11): a script editor, a character editor and an animation timeline. Everything they do goes through `crate::edit` and the safe
//! saves, so what they write is what the game reads. Built with `--features gui`.

use crate::edit;
use eframe::egui;
use pixbots_build::character::Sheet;
use pixbots_build::motion::{Clip, Motion, CHANNELS};
use serde_json::Value;
use std::path::{Path, PathBuf};

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Scenes,
    Characters,
    Animation,
    Check,
}

pub struct App {
    root: PathBuf,
    tab: Tab,
    status: String,
    // scenes
    scene_files: Vec<PathBuf>,
    scene_path: Option<PathBuf>,
    scene: Value,
    step: usize,
    add_cmd: usize,
    // characters
    chars: Vec<String>,
    char_sel: Option<String>,
    sheet: Option<Sheet>,
    // animation
    clip_path: Option<PathBuf>,
    clip: Option<Clip>,
    track: usize,
    key: Option<usize>,
    scrub: f32,
    playing: bool,
    // check
    report: Vec<String>,
}

fn list(dir: &Path, ext_json: bool) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir).map(|d| d.flatten().map(|e| e.path()).filter(|p| if ext_json { p.extension().is_some_and(|e| e == "json") } else { p.is_dir() }).collect()).unwrap_or_default();
    v.sort();
    v
}

impl App {
    pub fn new(root: PathBuf) -> App {
        let scene_files = list(&root.join("config/cutscenes"), true);
        let chars = list(&root.join("config/characters"), false).iter().filter_map(|p| p.file_name().map(|n| n.to_string_lossy().to_string())).collect();
        App { root, tab: Tab::Scenes, status: "Ready.".into(), scene_files, scene_path: None, scene: Value::Null, step: 0, add_cmd: 0, chars, char_sel: None, sheet: None, clip_path: None, clip: None, track: 0, key: None, scrub: 0.0, playing: false, report: Vec::new() }
    }

    fn open_scene(&mut self, p: PathBuf) {
        match std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|t| serde_json::from_str::<Value>(&t).map_err(|e| e.to_string())) {
            Ok(v) => {
                self.scene = v;
                self.step = 0;
                self.status = format!("Opened {}", p.display());
                self.scene_path = Some(p);
            }
            Err(e) => self.status = format!("{}: {e}", p.display()),
        }
    }

    fn open_character(&mut self, id: String) {
        let f = self.root.join("config/characters").join(&id).join("sheet.json");
        self.sheet = std::fs::read_to_string(&f).ok().and_then(|t| Sheet::parse(&t).ok());
        self.char_sel = Some(id);
    }

    fn play_scene(&mut self) {
        let Some(p) = self.scene_path.clone() else { return };
        let exe = self.root.join("target/release/pixbots");
        let exe = if exe.exists() { exe } else { self.root.join("target/debug/pixbots") };
        match std::process::Command::new(exe).arg("--cutscene").arg(&p).current_dir(&self.root).spawn() {
            Ok(_) => self.status = format!("Playing {} in the game...", p.display()),
            Err(e) => self.status = format!("Could not start the game: {e} (build it: cargo build --release -p pixbots_app)"),
        }
    }

    fn scenes_ui(&mut self, ui: &mut egui::Ui) {
        egui::Panel::left("scene_list").default_size(220.0).show_inside(ui, |ui| {
            ui.heading("Scenes");
            egui::ScrollArea::vertical().show(ui, |ui| {
                for p in self.scene_files.clone() {
                    let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    if ui.selectable_label(self.scene_path.as_ref() == Some(&p), name).clicked() {
                        self.open_scene(p);
                    }
                }
            });
        });
        egui::CentralPanel::default().show_inside(ui, |ui| {
            if self.scene_path.is_none() {
                ui.label("Pick a scene on the left.");
                return;
            }
            ui.horizontal(|ui| {
                if ui.button("Save").clicked() {
                    let p = self.scene_path.clone().unwrap();
                    self.status = match crate::save_scene(&p, &self.scene) {
                        Ok(n) => format!("Saved {} ({n} bytes; the old file is kept as .bak)", p.display()),
                        Err(e) => e,
                    };
                }
                if ui.button("Play in the game").clicked() {
                    self.play_scene();
                }
                egui::ComboBox::from_id_salt("addcmd").selected_text(edit::COMMANDS[self.add_cmd]).show_ui(ui, |ui| {
                    for (i, c) in edit::COMMANDS.iter().enumerate() {
                        ui.selectable_value(&mut self.add_cmd, i, *c);
                    }
                });
                if ui.button("Add step").clicked() {
                    let actor = self.scene.get("actors").and_then(|a| a.as_object()).and_then(|a| a.keys().next().cloned()).unwrap_or_default();
                    let at = self.step + 1;
                    if let Ok(i) = edit::add_step(&mut self.scene, at, edit::new_step(edit::COMMANDS[self.add_cmd], &actor)) {
                        self.step = i;
                    }
                }
                if ui.button("Up").clicked() {
                    if let Ok(i) = edit::move_step(&mut self.scene, self.step, -1) {
                        self.step = i;
                    }
                }
                if ui.button("Down").clicked() {
                    if let Ok(i) = edit::move_step(&mut self.scene, self.step, 1) {
                        self.step = i;
                    }
                }
                if ui.button("Delete").clicked() {
                    let _ = edit::delete_step(&mut self.scene, self.step);
                    self.step = self.step.saturating_sub(1);
                }
            });
            ui.separator();
            let steps: Vec<String> = self.scene.get("steps").and_then(|s| s.as_array()).map(|a| a.iter().map(edit::describe).collect()).unwrap_or_default();
            egui::ScrollArea::vertical().id_salt("steps").max_height(ui.available_height() * 0.5).show(ui, |ui| {
                for (i, d) in steps.iter().enumerate() {
                    if ui.selectable_label(self.step == i, format!("{:>3}  {d}", i + 1)).clicked() {
                        self.step = i;
                    }
                }
            });
            ui.separator();
            // the selected step's fields, edited in place by type
            let at = self.step;
            let keys: Vec<String> = self.scene["steps"].get(at).and_then(|s| s.as_object()).map(|o| o.keys().cloned().collect()).unwrap_or_default();
            for k in keys {
                let cur = self.scene["steps"][at][&k].clone();
                match cur {
                    Value::String(mut s) => {
                        ui.horizontal(|ui| {
                            ui.label(&k);
                            let multi = k == "text";
                            let changed = if multi { ui.add(egui::TextEdit::multiline(&mut s).desired_width(f32::INFINITY)).changed() } else { ui.text_edit_singleline(&mut s).changed() };
                            if changed {
                                let _ = edit::set_field(&mut self.scene, at, &k, Value::from(s));
                            }
                        });
                    }
                    Value::Number(n) => {
                        let mut x = n.as_f64().unwrap_or(0.0);
                        ui.horizontal(|ui| {
                            ui.label(&k);
                            if ui.add(egui::DragValue::new(&mut x).speed(0.05)).changed() {
                                let _ = edit::set_field(&mut self.scene, at, &k, Value::from(x));
                            }
                        });
                    }
                    Value::Array(a) if a.len() == 2 => {
                        let (mut x, mut y) = (a[0].as_f64().unwrap_or(0.0), a[1].as_f64().unwrap_or(0.0));
                        ui.horizontal(|ui| {
                            ui.label(&k);
                            let c = ui.add(egui::DragValue::new(&mut x).speed(0.01)).changed() | ui.add(egui::DragValue::new(&mut y).speed(0.01)).changed();
                            if c {
                                let _ = edit::set_field(&mut self.scene, at, &k, serde_json::json!([x, y]));
                            }
                        });
                    }
                    _ => {}
                }
            }
        });
    }

    fn characters_ui(&mut self, ui: &mut egui::Ui) {
        egui::Panel::left("char_list").default_size(200.0).show_inside(ui, |ui| {
            ui.heading("Characters");
            for id in self.chars.clone() {
                if ui.selectable_label(self.char_sel.as_deref() == Some(&id), &id).clicked() {
                    self.open_character(id);
                }
            }
        });
        egui::CentralPanel::default().show_inside(ui, |ui| {
            let Some(id) = self.char_sel.clone() else {
                ui.label("Pick a character on the left.");
                return;
            };
            let Some(sheet) = self.sheet.as_mut() else {
                ui.label(format!("{id} has no sheet.json (or it does not parse)."));
                return;
            };
            ui.heading(&sheet.name.clone());
            ui.horizontal(|ui| {
                ui.label("name");
                ui.text_edit_singleline(&mut sheet.name);
            });
            ui.horizontal(|ui| {
                ui.label("voice");
                ui.text_edit_singleline(&mut sheet.voice);
            });
            ui.horizontal(|ui| {
                ui.label("colour");
                ui.color_edit_button_rgb(&mut sheet.colour);
            });
            ui.add(egui::Slider::new(&mut sheet.idle.hum, 0.0..=1.0).text("hum (constant vibration)"));
            ui.add(egui::Slider::new(&mut sheet.idle.talk_hop, 0.0..=12.0).text("hop while talking"));
            ui.add(egui::Slider::new(&mut sheet.idle.talk_rate, 0.0..=20.0).text("talk rate"));
            ui.add(egui::Slider::new(&mut sheet.idle.squash, 0.0..=0.4).text("squash and stretch"));
            if ui.button("Save sheet").clicked() {
                let p = self.root.join("config/characters").join(&id).join("sheet.json");
                self.status = match crate::save_sheet(&p, sheet) {
                    Ok(_) => format!("Saved {}", p.display()),
                    Err(e) => e,
                };
            }
            ui.separator();
            ui.label("Clips");
            let dir = self.root.join("config/characters").join(&id).join("clips");
            for p in list(&dir, true) {
                let n = p.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                if ui.button(format!("Edit {n}")).clicked() {
                    if let Ok(c) = std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|t| Clip::parse(&t)) {
                        self.clip = Some(c);
                        self.clip_path = Some(p);
                        self.track = 0;
                        self.key = None;
                        self.tab = Tab::Animation;
                    }
                }
            }
            if ui.button("New clip").clicked() {
                let mut n = 1;
                while dir.join(format!("clip{n}.json")).exists() {
                    n += 1;
                }
                let name = format!("clip{n}");
                self.clip = Some(edit::new_clip(&name));
                self.clip_path = Some(dir.join(format!("{name}.json")));
                self.tab = Tab::Animation;
            }
        });
    }

    fn animation_ui(&mut self, ui: &mut egui::Ui) {
        let Some(clip) = self.clip.as_mut() else {
            ui.label("Open a clip from the Characters tab (or make a new one).");
            return;
        };
        ui.horizontal(|ui| {
            ui.label("name");
            ui.text_edit_singleline(&mut clip.name);
            let mut len = clip.length;
            if ui.add(egui::DragValue::new(&mut len).speed(0.02).range(0.05..=30.0).suffix(" s")).changed() {
                edit::set_length(clip, len);
            }
            ui.checkbox(&mut clip.looping, "loop");
            if ui.button(if self.playing { "Stop" } else { "Play" }).clicked() {
                self.playing = !self.playing;
            }
            if ui.button("Save clip").clicked() {
                if let Some(p) = self.clip_path.clone() {
                    let renamed = p.with_file_name(format!("{}.json", clip.name));
                    self.status = match crate::save_clip(&renamed, clip) {
                        Ok(_) => {
                            self.clip_path = Some(renamed.clone());
                            format!("Saved {}", renamed.display())
                        }
                        Err(e) => e,
                    };
                }
            }
        });
        ui.horizontal(|ui| {
            for (i, t) in clip.tracks.iter().enumerate() {
                if ui.selectable_label(self.track == i, &t.channel).clicked() {
                    self.track = i;
                    self.key = None;
                }
            }
            for ch in CHANNELS {
                if !clip.tracks.iter().any(|t| t.channel == ch) && ui.small_button(format!("+ {ch}")).clicked() {
                    let _ = edit::add_track(clip, ch);
                }
            }
        });
        if self.playing {
            self.scrub += ui.input(|i| i.stable_dt);
            if self.scrub > clip.length {
                if clip.looping {
                    self.scrub %= clip.length;
                } else {
                    self.scrub = clip.length;
                    self.playing = false;
                }
            }
            ui.request_repaint();
        }
        ui.add(egui::Slider::new(&mut self.scrub, 0.0..=clip.length).text("time"));
        // the timeline: the track's curve, its keys draggable, click on empty space to add one, right-click a key to remove it
        let (resp, painter) = ui.allocate_painter(egui::vec2(ui.available_width(), 260.0), egui::Sense::click_and_drag());
        let r = resp.rect;
        painter.rect_filled(r, 2.0, egui::Color32::from_gray(30));
        let Some(tr) = clip.tracks.get(self.track).cloned() else { return };
        let length = clip.length;
        let (lo, hi) = tr.keys.iter().fold((-1.0f32, 1.0f32), |(a, b), k| (a.min(k.v - 0.5), b.max(k.v + 0.5)));
        let to_screen = |t: f32, v: f32| egui::pos2(r.left() + 10.0 + (r.width() - 20.0) * t / length, r.bottom() - 10.0 - (r.height() - 20.0) * (v - lo) / (hi - lo));
        let from_screen = |p: egui::Pos2| ((p.x - r.left() - 10.0) / (r.width() - 20.0) * length, lo + (r.bottom() - 10.0 - p.y) / (r.height() - 20.0) * (hi - lo));
        let zero = to_screen(0.0, 0.0).y;
        painter.line_segment([egui::pos2(r.left(), zero), egui::pos2(r.right(), zero)], (1.0, egui::Color32::from_gray(70)));
        let pts: Vec<egui::Pos2> = (0..=120).filter_map(|i| {
            let t = length * i as f32 / 120.0;
            tr.eval(t).map(|v| to_screen(t, v))
        }).collect();
        painter.add(egui::Shape::line(pts, (2.0, egui::Color32::LIGHT_BLUE)));
        let x = to_screen(self.scrub, 0.0).x;
        painter.line_segment([egui::pos2(x, r.top()), egui::pos2(x, r.bottom())], (1.0, egui::Color32::YELLOW));
        let pointer = resp.interact_pointer_pos();
        let near = |p: egui::Pos2| tr.keys.iter().position(|k| to_screen(k.t, k.v).distance(p) < 9.0);
        if resp.drag_started() {
            self.key = pointer.and_then(near);
        }
        if let (true, Some(k), Some(p)) = (resp.dragged(), self.key, pointer) {
            let (t, v) = from_screen(p);
            self.key = edit::move_key(clip, self.track, k, t, v).ok();
        }
        if resp.clicked() {
            if let Some(p) = pointer {
                if near(p).is_none() {
                    let (t, v) = from_screen(p);
                    self.key = edit::add_key(clip, self.track, t, v).ok();
                }
            }
        }
        if resp.secondary_clicked() {
            if let Some(k) = pointer.and_then(near) {
                let _ = edit::delete_key(clip, self.track, k);
                self.key = None;
            }
        }
        if let Some(tr) = clip.tracks.get(self.track) {
            for (i, k) in tr.keys.iter().enumerate() {
                let c = if Some(i) == self.key { egui::Color32::YELLOW } else { egui::Color32::WHITE };
                painter.circle_filled(to_screen(k.t, k.v), 5.0, c);
            }
        }
        // a stand-in figure showing the pose at the scrub time
        let m: Motion = clip.eval(self.scrub);
        ui.horizontal(|ui| {
            ui.label(format!("pose: x {:.2}  y {:.2}  tilt {:.2}  squash {:.2}", m.x, m.y, m.tilt, m.squash));
        });
        let (fresp, fp) = ui.allocate_painter(egui::vec2(ui.available_width(), 110.0), egui::Sense::hover());
        let fr = fresp.rect;
        let base = egui::pos2(fr.center().x + m.x * 6.0, fr.bottom() - 6.0 - m.y * 5.0);
        let (w, h) = (34.0 / m.squash.max(0.2).sqrt(), 70.0 * m.squash);
        let body = egui::Rect::from_min_size(egui::pos2(base.x - w / 2.0, base.y - h), egui::vec2(w, h));
        fp.add(egui::epaint::RectShape::filled(body.rotate_bb(egui::emath::Rot2::from_angle(m.tilt)), 6.0, egui::Color32::from_rgb(77, 139, 212)));
    }

    fn check_ui(&mut self, ui: &mut egui::Ui) {
        if ui.button("Run the checks").clicked() {
            let r = crate::check(&self.root);
            self.report = r.errors.iter().map(|e| format!("ERROR {e}")).chain(r.notes.iter().map(|n| format!("note {n}"))).collect();
            self.report.insert(0, format!("{} scenes, {} sheets, {} clips: {} error(s)", r.scenes, r.sheets, r.clips, r.errors.len()));
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            for l in &self.report {
                ui.label(l);
            }
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::top("tabs").show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.tab, Tab::Scenes, "Scenes");
                ui.selectable_value(&mut self.tab, Tab::Characters, "Characters");
                ui.selectable_value(&mut self.tab, Tab::Animation, "Animation");
                ui.selectable_value(&mut self.tab, Tab::Check, "Check");
                ui.separator();
                ui.label(&self.status);
            });
        });
        match self.tab {
            Tab::Scenes => self.scenes_ui(ui),
            Tab::Characters => self.characters_ui(ui),
            Tab::Animation => egui::CentralPanel::default().show_inside(ui, |ui| self.animation_ui(ui)).inner,
            Tab::Check => egui::CentralPanel::default().show_inside(ui, |ui| self.check_ui(ui)).inner,
        }
    }
}

/// Open the window on the game's folder.
pub fn run(root: PathBuf) -> Result<(), String> {
    let opts = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([1100.0, 720.0]).with_title("Pixbots modtools"), ..Default::default() };
    eframe::run_native("Pixbots modtools", opts, Box::new(move |_cc| Ok(Box::new(App::new(root))))).map_err(|e| e.to_string())
}
