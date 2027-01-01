//! The modtools' windows (egui, P3.11): a script editor, a character editor and an animation timeline. Everything they do goes through `crate::edit` and the safe
//! saves, so what they write is what the game reads. Built with `--features gui`.

use crate::edit;
use eframe::egui;
use pixbots_build::character::Sheet;
use pixbots_build::motion::{Clip, Motion, CHANNELS};
use pixbots_build::{BodySlot, Editor, HexCoord};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// A change the JSON tree asks for.
pub enum JsonAct {
    Set(Value),
    Remove,
    Push,
    AddKey(String),
}

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Modes,
    Language,
    Sound,
    Events,
    Tables,
    Scenes,
    Characters,
    Animation,
    Figures,
    Kits,
    KitEditor,
    Terrain,
    Cameras,
    Files,
    Builds,
    Mods,
    Check,
}

pub struct App {
    pages: modpages::Pages,
    kit_page: kitedit::KitPage,
    /// The tile on the Builds page that goes to the next hex clicked.
    lifting: Option<HexCoord>,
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
    // figures (the character creator)
    fig_ids: Vec<String>,
    fig_id: Option<String>,
    fig: Option<pixbots_build::figure::Figure>,
    fig_sel: usize,
    new_fig: String,
    // cameras
    cam_json: Value,
    cam_sel: usize,
    // terrain (the table layout editor)
    terr_list: Vec<PathBuf>,
    terr_path: Option<PathBuf>,
    terr: pixbots_build::terrainfile::TerrainFile,
    terr_sel: Option<usize>,
    terr_art: usize,
    new_terr: String,
    /// The seed the built-in tables are generated with (the game picks one per run; any seed shows one of the family's layouts).
    terr_seed: u64,
    // kits (the kit designer: renders the real game)
    kit_id: usize,
    kit_tier: u8,
    kit_pots: [String; 3],
    preview: Option<egui::TextureHandle>,
    // files (the generic JSON editor over every config file)
    file_list: Vec<(String, PathBuf)>,
    file_sel: Option<usize>,
    file_json: Value,
    file_filter: String,
    new_key: String,
    // builds (the hex editor)
    build_list: Vec<(String, PathBuf)>,
    build_path: Option<PathBuf>,
    editor: Option<Editor>,
    slot: usize,
    pick: Option<HexCoord>,
    tile_type: usize,
    tile_rarity: u8,
    // mods
    mod_report: Vec<String>,
    new_mod: String,
    // check
    report: Vec<String>,
    /// The Events tab's new-event form.
    ev_wave: u32,
    ev_title: String,
    /// The open scene has changes not yet saved, and the scene a second click will open anyway.
    dirty: bool,
    discard: Option<PathBuf>,
    /// The Tables & ads tab's two files, read when the tab is first opened.
    stages_json: Value,
    beats_json: Value,
}

const PATTERNS: [&str; 5] = ["normal", "shotgun", "burst all round", "beam", "mortar"];

const SLOTS: [(BodySlot, &str); 7] = [
    (BodySlot::Torso, "Torso"),
    (BodySlot::Head, "Head"),
    (BodySlot::LeftArm, "Left arm"),
    (BodySlot::RightArm, "Right arm"),
    (BodySlot::LeftLeg, "Left leg"),
    (BodySlot::RightLeg, "Right leg"),
    (BodySlot::Backpack, "Backpack"),
];

/// Save a figure the safe way (checked by the game's parser, the old file kept as `.bak`).
/// Run the scene generators (`tools/story_scenes.py`, `tools/rep_scenes.py`); the status line says what they wrote and kept.
fn regenerate_scenes(root: &std::path::Path) -> String {
    if !root.join("tools/story_scenes.py").is_file() {
        return "The scene generators are part of the source code, not of this download.".into();
    }
    let mut out = Vec::new();
    for tool in ["tools/story_scenes.py", "tools/rep_scenes.py"] {
        match std::process::Command::new("python3").args(["-I", tool]).current_dir(root).output() {
            Ok(o) if o.status.success() => {
                let text = String::from_utf8_lossy(&o.stdout);
                let kept = text.lines().filter(|l| l.starts_with("kept")).count();
                out.push(format!(
                    "{}: {}{}",
                    tool.trim_start_matches("tools/"),
                    text.lines().last().unwrap_or("done"),
                    if kept > 0 { format!(", {kept} edited kept") } else { String::new() }
                ));
            }
            Ok(o) => out.push(format!("{tool} failed: {}", String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or(""))),
            Err(e) => out.push(format!("could not run {tool}: {e}")),
        }
    }
    out.join("; ")
}

/// The game's program: beside the modtools in a download, under `target/` in a source checkout.
fn game_exe(root: &std::path::Path) -> Option<PathBuf> {
    let name = if cfg!(windows) { "pixbots.exe" } else { "pixbots" };
    ["", "target/release", "target/debug"].iter().map(|d| root.join(d).join(name)).find(|p| p.is_file())
}

/// Re-export one character from the game's own drawing (`pixbots --export-cast --refresh --only ID`); the status line.
fn refresh_figure(root: &std::path::Path, id: &str) -> String {
    let Some(bin) = game_exe(root) else { return "The game is not here: the modtools belong in the game's folder.".into() };
    match std::process::Command::new(&bin).args(["--export-cast", "--refresh", "--only", id]).current_dir(root).output() {
        Ok(o) if o.status.success() => format!("Refreshed {id} from the game's drawing. {}", String::from_utf8_lossy(&o.stdout).lines().last().unwrap_or("")),
        Ok(o) => format!("Refresh failed: {}", String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or("")),
        Err(e) => format!("Could not run the game: {e}"),
    }
}

fn save_figure(path: &Path, f: &pixbots_build::figure::Figure) -> Result<(), String> {
    let text = serde_json::to_string_pretty(&f.to_json()).map_err(|e| e.to_string())?;
    pixbots_build::figure::Figure::parse(&text).map_err(|e| format!("refusing to save: {e}"))?;
    if path.exists() {
        let _ = std::fs::copy(path, path.with_extension("json.bak"));
    }
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    std::fs::write(path, format!("{text}\n")).map_err(|e| e.to_string())
}

/// A binary PPM (P6) as (width, height, rgb bytes).
pub fn parse_ppm(b: &[u8]) -> Result<(usize, usize, Vec<u8>), String> {
    let mut pos = 0;
    let mut tok = || -> Option<String> {
        while pos < b.len() && (b[pos] as char).is_whitespace() {
            pos += 1;
        }
        let s = pos;
        while pos < b.len() && !(b[pos] as char).is_whitespace() {
            pos += 1;
        }
        (s < pos).then(|| String::from_utf8_lossy(&b[s..pos]).to_string())
    };
    if tok().as_deref() != Some("P6") {
        return Err("not a P6 picture".into());
    }
    let w: usize = tok().and_then(|t| t.parse().ok()).ok_or("bad width")?;
    let h: usize = tok().and_then(|t| t.parse().ok()).ok_or("bad height")?;
    let _max = tok();
    let start = pos + 1;
    let data = b.get(start..start + w * h * 3).ok_or("the picture is cut short")?.to_vec();
    Ok((w, h, data))
}

/// Every `.json` under `dir`, as (path under the game's folder, absolute path).
fn json_tree(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut v: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    v.sort();
    for p in v {
        if p.is_dir() {
            json_tree(root, &p, out);
        } else if p.extension().is_some_and(|e| e == "json") {
            if let Ok(rel) = p.strip_prefix(root) {
                out.push((rel.to_string_lossy().replace('\\', "/"), p));
            }
        }
    }
}

fn list(dir: &Path, ext_json: bool) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|d| d.flatten().map(|e| e.path()).filter(|p| if ext_json { p.extension().is_some_and(|e| e == "json") } else { p.is_dir() }).collect())
        .unwrap_or_default();
    v.sort();
    v
}

impl App {
    /// Open on a tab and a file (for screenshots and shortcuts): `PIXBOTS_TOOLS_TAB` (scenes, characters, animation, files, builds, mods, check) and
    /// `PIXBOTS_TOOLS_OPEN` (a path under the game's folder, such as `config/builds/starter.json`).
    fn start_at(mut self) -> App {
        if let Ok(t) = std::env::var("PIXBOTS_TOOLS_TAB") {
            self.tab = match t.as_str() {
                "events" => Tab::Events,
                "tables" => Tab::Tables,
                "characters" => Tab::Characters,
                "animation" => Tab::Animation,
                "files" => Tab::Files,
                "figures" => Tab::Figures,
                "kits" => Tab::Kits,
                "kiteditor" => Tab::KitEditor,
                "terrain" => Tab::Terrain,
                "cameras" => Tab::Cameras,
                "builds" => Tab::Builds,
                "mods" => Tab::Mods,
                "modes" => Tab::Modes,
                "language" => Tab::Language,
                "sound" => Tab::Sound,
                "check" => Tab::Check,
                _ => Tab::Scenes,
            };
        }
        if let Ok(f) = std::env::var("PIXBOTS_TOOLS_OPEN") {
            let p = self.root.join(&f);
            match self.tab {
                Tab::Scenes => self.open_scene(p),
                Tab::Files => {
                    if let Some(i) = self.file_list.iter().position(|(r, _)| *r == f) {
                        if let Ok(v) = std::fs::read_to_string(&self.file_list[i].1)
                            .map_err(|e| e.to_string())
                            .and_then(|t| serde_json::from_str::<Value>(&t).map_err(|e| e.to_string()))
                        {
                            self.file_json = v;
                            self.file_sel = Some(i);
                        }
                    }
                }
                Tab::Terrain => {
                    if let Ok(t) = std::fs::read_to_string(&p)
                        .map_err(|e| e.to_string())
                        .and_then(|t| pixbots_build::terrainfile::TerrainFile::parse(&t, pixbots_build::terrainfile::default_extents()))
                    {
                        self.terr = t;
                        self.terr_path = Some(p);
                    }
                }
                Tab::Figures => {
                    if let Ok(fg) = pixbots_build::figure::load(&f) {
                        self.fig = Some(fg);
                        self.fig_id = Some(f.clone());
                    }
                }
                Tab::Builds => {
                    if let Ok(b) = pixbots_build::load_build(&p.to_string_lossy()) {
                        self.editor = Some(Editor::new(b));
                        self.build_path = Some(p);
                    }
                }
                _ => {}
            }
        }
        self
    }

    pub fn new(root: PathBuf) -> App {
        Self::new_with_progress(root, |_, _| {})
    }

    pub fn new_with_progress(root: PathBuf, mut progress: impl FnMut(f32, &'static str)) -> App {
        progress(0.15, "Scanning cutscenes and characters...");
        let scene_files = list(&root.join("config/cutscenes"), true);
        let chars = list(&root.join("config/characters"), false).iter().filter_map(|p| p.file_name().map(|n| n.to_string_lossy().to_string())).collect();
        progress(0.45, "Loading cameras, terrain, and figures...");
        let cam_json = std::fs::read_to_string(root.join("config/tables/cameras.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
        let terr_list = pixbots_build::modfs::list("config/terrain").into_iter().filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
        let fig_ids = {
            let mut v = Vec::new();
            for d in pixbots_build::modfs::list("config/characters") {
                if d.join("figure.json").exists() {
                    if let Some(n) = d.file_name() {
                        v.push(n.to_string_lossy().to_string());
                    }
                }
            }
            v
        };
        progress(0.75, "Indexing config files and builds...");
        let file_list = {
            let mut v = Vec::new();
            json_tree(&root, &root.join("config"), &mut v);
            v.retain(|(r, _)| !r.starts_with("config/g/"));
            v
        };
        let build_list = {
            let mut v = Vec::new();
            json_tree(&root, &root.join("config/builds"), &mut v);
            json_tree(&root, &root.join("config/enemies"), &mut v);
            v
        };
        progress(1.0, "Ready.");
        App {
            pages: Default::default(),
            kit_page: Default::default(),
            lifting: None,
            cam_json,
            cam_sel: 0,
            terr_list,
            terr_path: None,
            terr: Default::default(),
            terr_sel: None,
            terr_art: 0,
            new_terr: String::new(),
            terr_seed: 1,
            fig_ids,
            fig_id: None,
            fig: None,
            fig_sel: 0,
            new_fig: String::new(),
            kit_id: 0,
            kit_tier: 0,
            kit_pots: [String::new(), String::new(), String::new()],
            preview: None,
            tab: Tab::Scenes,
            status: "Ready.".into(),
            scene_files,
            scene_path: None,
            scene: Value::Null,
            step: 0,
            add_cmd: 0,
            chars,
            file_list,
            file_sel: None,
            file_json: Value::Null,
            file_filter: String::new(),
            new_key: String::new(),
            build_list,
            build_path: None,
            editor: None,
            slot: 0,
            pick: None,
            tile_type: 0,
            tile_rarity: 2,
            mod_report: Vec::new(),
            new_mod: String::new(),
            char_sel: None,
            sheet: None,
            clip_path: None,
            clip: None,
            track: 0,
            key: None,
            scrub: 0.0,
            playing: false,
            report: Vec::new(),
            ev_wave: 0,
            ev_title: String::new(),
            dirty: false,
            discard: None,
            stages_json: Value::Null,
            beats_json: Value::Null,
            root,
        }
    }

    /// Read every file again from disk (2026-11-28, the user: a "reload assets" button): the lists, tables, scenes, characters, figures and
    /// terrain. The tab and whatever was open stay open; the build being edited is kept as it is. Refused while a scene has unsaved changes.
    fn reload(&mut self) {
        if self.dirty {
            self.status = "The open scene has unsaved changes: save it first, then reload.".into();
            return;
        }
        let mut fresh = App::new(self.root.clone());
        fresh.tab = self.tab;
        if let Some(p) = self.scene_path.clone() {
            fresh.open_scene(p);
        }
        if let Some(c) = self.char_sel.clone() {
            fresh.open_character(c);
        }
        fresh.editor = self.editor.take();
        fresh.build_path = self.build_path.take();
        fresh.slot = self.slot;
        fresh.status = "Reloaded every file from disk.".into();
        *self = fresh;
    }

    fn open_scene(&mut self, p: PathBuf) {
        // unsaved changes are never thrown away by a single click
        if self.dirty && self.scene_path.as_ref() != Some(&p) && self.discard.as_ref() != Some(&p) {
            let cur = self.scene_path.as_ref().and_then(|c| c.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            self.status = format!("{cur} has unsaved changes: press Save, or click the other scene again to drop them.");
            self.discard = Some(p);
            return;
        }
        self.discard = None;
        self.dirty = false;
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
        let Some(exe) = game_exe(&self.root) else {
            self.status = "The game is not here: the modtools belong in the game's folder.".into();
            return;
        };
        match std::process::Command::new(exe).arg("--cutscene").arg(&p).current_dir(&self.root).spawn() {
            Ok(_) => self.status = format!("Playing {} in the game...", p.display()),
            Err(e) => self.status = format!("Could not start the game: {e}"),
        }
    }

    fn scenes_ui(&mut self, ui: &mut egui::Ui) {
        egui::Panel::left("scene_list").default_size(220.0).show(ui, |ui| {
            ui.heading("Scenes");
            // rebuild the story's scenes and the reps' visits from their sources (config/story/scenes.json and the reps' data); a scene
            // edited here is kept as it is (the generators skip any file not marked GENERATED)
            if ui
                .button("Regenerate story scenes")
                .on_hover_text("Rewrites the generated scenes from config/story/scenes.json; scenes you edited here are kept")
                .clicked()
            {
                self.status = regenerate_scenes(&self.root);
                self.scene_files = list(&self.root.join("config/cutscenes"), true);
            }
            egui::ScrollArea::vertical().show(ui, |ui| {
                for p in self.scene_files.clone() {
                    let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    if ui.selectable_label(self.scene_path.as_ref() == Some(&p), name).clicked() {
                        self.open_scene(p);
                    }
                }
            });
        });
        let before = self.scene.clone();
        egui::CentralPanel::default().show(ui, |ui| {
            let Some(path) = self.scene_path.clone() else {
                ui.label("Pick a scene on the left, or make a new event in the Events tab.");
                return;
            };
            ui.horizontal(|ui| {
                if ui.button(if self.dirty { "Save *" } else { "Save" }).clicked() {
                    let p = path.clone();
                    let was = crate::events::generated(&self.scene);
                    let mut out = self.scene.clone();
                    crate::events::detach(&mut out); // from now on the generator leaves this file alone
                    self.status = match crate::save_scene(&p, &out) {
                        Ok(n) => {
                            self.scene = out;
                            self.dirty = false;
                            format!(
                                "Saved {} ({n} bytes; the old file is kept as .bak){}",
                                p.display(),
                                if was.is_some() { "; marked as edited here, so the generator keeps it" } else { "" }
                            )
                        }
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
            if let Some(g) = crate::events::generated(&self.scene) {
                ui.colored_label(
                    egui::Color32::from_rgb(230, 190, 90),
                    format!("Made by {g}. Saving here marks it as edited, and the generator leaves it alone from then on."),
                );
            }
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
                    Value::String(mut s) if (k == "name" && self.scene["steps"][at]["cmd"] == "shot") || k == "actor" => {
                        // pick from what exists: the cameras of config/tables/cameras.json, the scene's own actors
                        let options: Vec<String> = if k == "actor" {
                            self.scene["actors"].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default()
                        } else {
                            self.cam_json["shots"]
                                .as_array()
                                .map(|a| a.iter().filter_map(|c| c["name"].as_str().map(str::to_string)).collect())
                                .unwrap_or_default()
                        };
                        ui.horizontal(|ui| {
                            ui.label(&k);
                            let mut pick = s.clone();
                            egui::ComboBox::from_id_salt(("pick", &k)).selected_text(&pick).show_ui(ui, |ui| {
                                for o in &options {
                                    ui.selectable_value(&mut pick, o.clone(), o);
                                }
                            });
                            if !options.contains(&s) {
                                ui.colored_label(egui::Color32::from_rgb(230, 120, 90), "not one of these");
                            }
                            if pick != s {
                                s = pick;
                                let _ = edit::set_field(&mut self.scene, at, &k, Value::from(s));
                            }
                        });
                    }
                    Value::String(mut s) => {
                        ui.horizontal(|ui| {
                            ui.label(&k);
                            let multi = k == "text";
                            let changed = if multi {
                                ui.add(egui::TextEdit::multiline(&mut s).desired_width(f32::INFINITY)).changed()
                            } else {
                                ui.text_edit_singleline(&mut s).changed()
                            };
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
        if self.scene != before && self.scene_path.as_ref().is_some_and(|_| !before.is_null()) {
            self.dirty = true;
        }
    }

    /// Each table's backdrop and surface, and the wall's scrolling ad text (the user, 2026-11-26). Writes `config/tables/stages.json` (looks) and
    /// `config/story/beats.json` (wall_ads), both checked by the game's own parsers before they are saved.
    fn tables_ui(&mut self, ui: &mut egui::Ui) {
        let read = |root: &PathBuf, rel: &str| {
            std::fs::read_to_string(root.join(rel)).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).unwrap_or(Value::Null)
        };
        if self.stages_json.is_null() {
            self.stages_json = read(&self.root, "config/tables/stages.json");
        }
        if self.beats_json.is_null() {
            self.beats_json = read(&self.root, "config/story/beats.json");
        }
        ui.heading("Tables");
        ui.label("Each table's room while you play on it, its room when a tournament is held on it, and its surface. Rooms: shop, rails and corner are the shop; skyline is the city; farm is the open fields under a big sky; crypt is the stone hall of pillars; arena is the Mythic arena's stadium at night; none is the void.");
        fn pick(ui: &mut egui::Ui, id: String, v: &mut Value, options: &[&str]) {
            let cur = v.as_str().unwrap_or("(game's choice)").to_string();
            let mut new = cur.clone();
            egui::ComboBox::from_id_salt(id).selected_text(&cur).show_ui(ui, |ui| {
                for o in options {
                    ui.selectable_value(&mut new, o.to_string(), *o);
                }
            });
            if new != cur {
                *v = Value::from(new);
            }
        }
        let mut show: Option<(String, String, String)> = None;
        if let Some(looks) = self.stages_json.get_mut("looks").and_then(|l| l.as_object_mut()) {
            egui::Grid::new("looks").striped(true).show(ui, |ui| {
                for h in ["table", "room in play", "room at a tournament", "surface", ""] {
                    ui.strong(h);
                }
                ui.end_row();
                for (k, l) in looks.iter_mut() {
                    ui.label(k);
                    for (field, opts) in [
                        ("room", &pixbots_build::tables::ROOMS[..]),
                        ("tournament_room", &pixbots_build::tables::ROOMS[..]),
                        ("surface", &pixbots_build::tables::SURFACES[..]),
                    ] {
                        if l.get(field).is_none() {
                            l[field] = Value::Null;
                        }
                        pick(ui, format!("{k}_{field}"), &mut l[field], opts);
                    }
                    ui.horizontal(|ui| {
                        if ui.button("Show in play").clicked() {
                            show = Some((k.clone(), l["room"].as_str().unwrap_or("shop").to_string(), l["surface"].as_str().unwrap_or("mat").to_string()));
                        }
                        if ui.button("Show tournament").clicked() {
                            show = Some((
                                k.clone(),
                                l["tournament_room"].as_str().unwrap_or("shop").to_string(),
                                l["surface"].as_str().unwrap_or("mat").to_string(),
                            ));
                        }
                    });
                    ui.end_row();
                }
            });
        } else {
            ui.label("config/tables/stages.json has no \"looks\" (or does not read).");
        }
        if let Some((fam, room, theme)) = show {
            let exe = game_exe(&self.root).unwrap_or_default();
            match std::process::Command::new(exe)
                .args(["--terrain", &fam, "--room", &room, "--theme", &theme, "--build", "starter", "--wave", "--seconds", "120"])
                .current_dir(&self.root)
                .spawn()
            {
                Ok(_) => self.status = format!("Opening the {fam} table in the {room} room (a two-minute preview on a throwaway save)..."),
                Err(e) => self.status = format!("Could not start the game: {e}"),
            }
        }
        // each table's own slogans, and each sponsor's (a tournament's boards show only its sponsor)
        fn lines_field(ui: &mut egui::Ui, v: &mut Value) {
            let mut text = v.as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join("\n")).unwrap_or_default();
            if ui.add(egui::TextEdit::multiline(&mut text).desired_rows(2).desired_width(f32::INFINITY).hint_text("one slogan a line")).changed() {
                *v = Value::Array(text.lines().map(|l| l.trim().to_uppercase()).filter(|l| !l.is_empty()).map(Value::from).collect());
            }
            let bad: String = text.to_uppercase().chars().filter(|c| *c != '\n' && pixbots_build::tables::board_text_ok(&c.to_string()).is_err()).collect();
            if !bad.is_empty() {
                ui.colored_label(egui::Color32::from_rgb(230, 120, 90), format!("the boards cannot draw: {bad}"));
            }
        }
        egui::CollapsingHeader::new("Each table's ads (mixed into the boards while you play on it)").show(ui, |ui| {
            if let Some(looks) = self.stages_json.get_mut("looks").and_then(|l| l.as_object_mut()) {
                for (k, l) in looks.iter_mut() {
                    ui.label(k);
                    if l.get("ads").is_none() {
                        l["ads"] = Value::Array(Vec::new());
                    }
                    lines_field(ui, &mut l["ads"]);
                }
            }
        });
        egui::CollapsingHeader::new("Tournament sponsors' ads (the only names on the boards during their tournament)").show(ui, |ui| {
            if self.stages_json.get("sponsor_ads").is_none() {
                self.stages_json["sponsor_ads"] = serde_json::json!({});
            }
            if let Some(sp) = self.stages_json.get_mut("sponsor_ads").and_then(|l| l.as_object_mut()) {
                for k in ["farsight", "aegis", "shadow", "velocity", "keeneye", "prime", "gridwork", "heartwood"] {
                    ui.label(k);
                    let v = sp.entry(k.to_string()).or_insert(Value::Array(Vec::new()));
                    lines_field(ui, v);
                }
            }
        });
        if ui.button("Save tables").clicked() {
            self.status = match crate::edit::save_config("config/tables/stages.json", &self.root.join("config/tables/stages.json"), &self.stages_json) {
                Ok(n) => format!("Saved config/tables/stages.json ({n} bytes; the old file kept as .bak)"),
                Err(e) => e,
            };
        }
        ui.separator();
        ui.heading("Wall ads");
        ui.label("The scrolling LED boards round the table wall: the eight makers' names with these slogans between them. Each set comes in from its wave; the newest sets are shown and older ones roll off. The board font has A-Z, 0-9, space and . , ! - : ' only.");
        let ok_char = |c: char| c.is_ascii_uppercase() || c.is_ascii_digit() || " .,!-:'".contains(c);
        if let Some(ads) = self.beats_json.get_mut("wall_ads").and_then(|w| w.as_object_mut()) {
            for (key, label, lo, hi) in [("scrolling_from_wave", "boards scroll from wave", 1u64, 999u64), ("channels_shown", "sets shown at once", 1, 8)] {
                let mut v = ads.get(key).and_then(|x| x.as_u64()).unwrap_or(lo);
                ui.horizontal(|ui| {
                    ui.label(label);
                    if ui.add(egui::DragValue::new(&mut v).range(lo..=hi)).changed() {
                        ads.insert(key.to_string(), Value::from(v));
                    }
                });
            }
            let mut remove = None;
            if let Some(chans) = ads.get_mut("text_channels").and_then(|c| c.as_array_mut()) {
                for (i, ch) in chans.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        let mut w = ch.get("from_wave").and_then(|x| x.as_u64()).unwrap_or(1);
                        ui.label("from wave");
                        if ui.add(egui::DragValue::new(&mut w).range(1..=999)).changed() {
                            ch["from_wave"] = Value::from(w);
                        }
                        if ui.button("Remove this set").clicked() {
                            remove = Some(i);
                        }
                    });
                    let mut text = ch
                        .get("lines")
                        .and_then(|l| l.as_array())
                        .map(|a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join("\n"))
                        .unwrap_or_default();
                    if ui.add(egui::TextEdit::multiline(&mut text).desired_rows(3).desired_width(f32::INFINITY).hint_text("one slogan a line")).changed() {
                        let lines: Vec<Value> =
                            text.lines().map(|l| Value::from(l.to_uppercase())).filter(|l| !l.as_str().unwrap_or("").trim().is_empty()).collect();
                        ch["lines"] = Value::Array(lines);
                    }
                    let bad: String = text.to_uppercase().chars().filter(|c| *c != '\n' && !ok_char(*c)).collect();
                    if !bad.is_empty() {
                        ui.colored_label(egui::Color32::from_rgb(230, 120, 90), format!("the boards cannot draw: {bad}"));
                    }
                    ui.separator();
                }
                if let Some(i) = remove {
                    chans.remove(i);
                }
                if ui.button("Add a set of slogans").clicked() {
                    let next = chans.iter().filter_map(|c| c["from_wave"].as_u64()).max().unwrap_or(0) + 10;
                    chans.push(serde_json::json!({"from_wave": next, "lines": ["A NEW SLOGAN"]}));
                }
            }
        } else {
            ui.label("config/story/beats.json has no \"wall_ads\" (or does not read).");
        }
        if ui.button("Save ads").clicked() {
            self.status = match crate::edit::save_config("config/story/beats.json", &self.root.join("config/story/beats.json"), &self.beats_json) {
                Ok(n) => format!("Saved config/story/beats.json ({n} bytes; the old file kept as .bak)"),
                Err(e) => e,
            };
        }
    }

    /// Story events: every scene that plays after a wave, and a new one in one step.
    fn events_ui(&mut self, ui: &mut egui::Ui) {
        ui.heading("Story events");
        ui.label("A story event is a scene that plays after its wave is cleared. Make one here, then write it in the Scenes tab and press Play in the game.");
        ui.horizontal(|ui| {
            ui.label("wave");
            ui.add(egui::DragValue::new(&mut self.ev_wave).range(1..=999));
            ui.label("title");
            ui.text_edit_singleline(&mut self.ev_title);
            if ui.button("New event").clicked() {
                match crate::events::create(&self.root, self.ev_wave, &self.ev_title) {
                    Ok(p) => {
                        self.status = format!("Made {} and its beat at wave {}: write it here.", p.display(), self.ev_wave);
                        self.scene_files.push(p.clone());
                        self.scene_files.sort();
                        self.ev_title.clear();
                        self.open_scene(p);
                        self.tab = Tab::Scenes;
                    }
                    Err(e) => self.status = e,
                }
            }
        });
        ui.separator();
        match crate::events::list(&self.root) {
            Err(e) => {
                ui.label(e);
            }
            Ok(list) => {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    egui::Grid::new("events").striped(true).show(ui, |ui| {
                        for e in list {
                            ui.label(format!("wave {}", e.wave));
                            ui.label(&e.title);
                            ui.label(&e.kind);
                            if e.found {
                                if ui.button("Open scene").clicked() {
                                    self.open_scene(self.root.join(&e.scene));
                                    self.tab = Tab::Scenes;
                                }
                            } else {
                                ui.colored_label(egui::Color32::from_rgb(230, 120, 90), format!("missing: {}", e.scene));
                            }
                            ui.end_row();
                        }
                    });
                });
            }
        }
    }

    fn characters_ui(&mut self, ui: &mut egui::Ui) {
        egui::Panel::left("char_list").default_size(200.0).show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt("char_list_scroll").auto_shrink([false; 2]).show(ui, |ui| {
                ui.heading("Characters");
                for id in self.chars.clone() {
                    if ui.selectable_label(self.char_sel.as_deref() == Some(&id), &id).clicked() {
                        self.open_character(id);
                    }
                }
            });
        });
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt("char_sheet_scroll").auto_shrink([false; 2]).show(ui, |ui| {
            let Some(id) = self.char_sel.clone() else {
                ui.label("Pick a character on the left.");
                return;
            };
            let Some(sheet) = self.sheet.as_mut() else {
                ui.label(format!("{id} has no motion sheet yet (how they hop when talking, squash, hum). Their look is in Characters (figures)."));
                if ui.button("Make a motion sheet").clicked() {
                    // the stage's defaults; the makers' reps are perfectly still
                    let still = id.starts_with("rep_");
                    let idle = if still { pixbots_build::character::Idle::still() } else { pixbots_build::character::Idle::default() };
                    let name: String = id.split('_').map(|w| { let mut c = w.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }).collect::<Vec<_>>().join(" ");
                    let text = serde_json::json!({"id": id, "name": name, "colour": [0.6, 0.6, 0.65], "voice": id, "idle": {"hum": idle.hum, "talk_hop": idle.talk_hop, "talk_rate": idle.talk_rate, "squash": idle.squash}}).to_string();
                    match pixbots_build::character::Sheet::parse(&text) {
                        Ok(sh) => {
                            let path = self.root.join("config/characters").join(&id).join("sheet.json");
                            self.status = match crate::save_sheet(&path, &sh) {
                                Ok(_) => format!("Made {}", path.display()),
                                Err(e) => e,
                            };
                            self.open_character(id.clone());
                        }
                        Err(e) => self.status = e,
                    }
                }
                return;
            };
            ui.heading(sheet.name.clone());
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
        let to_screen =
            |t: f32, v: f32| egui::pos2(r.left() + 10.0 + (r.width() - 20.0) * t / length, r.bottom() - 10.0 - (r.height() - 20.0) * (v - lo) / (hi - lo));
        let from_screen =
            |p: egui::Pos2| ((p.x - r.left() - 10.0) / (r.width() - 20.0) * length, lo + (r.bottom() - 10.0 - p.y) / (r.height() - 20.0) * (hi - lo));
        let zero = to_screen(0.0, 0.0).y;
        painter.line_segment([egui::pos2(r.left(), zero), egui::pos2(r.right(), zero)], (1.0, egui::Color32::from_gray(70)));
        let pts: Vec<egui::Pos2> = (0..=120)
            .filter_map(|i| {
                let t = length * i as f32 / 120.0;
                tr.eval(t).map(|v| to_screen(t, v))
            })
            .collect();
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

    /// The tree of one JSON value: leaves edited in place, arrays and objects with add and remove buttons. Returns a pending change (a path and what to do).
    fn json_node(ui: &mut egui::Ui, v: &Value, path: &mut Vec<edit::Seg>, label: &str, act: &mut Option<(Vec<edit::Seg>, JsonAct)>, new_key: &mut String) {
        match v {
            Value::Object(o) => {
                let who = o.get("name").or_else(|| o.get("id")).and_then(|n| n.as_str()).map(|n| format!("  {n}")).unwrap_or_default();
                egui::CollapsingHeader::new(format!("{label}{who}  {}", edit::summary(v))).id_salt(format!("{path:?}")).default_open(path.len() < 2).show(
                    ui,
                    |ui| {
                        for (k, child) in o {
                            path.push(edit::Seg::Key(k.clone()));
                            ui.horizontal(|ui| {
                                if ui.small_button("x").clicked() {
                                    *act = Some((path.clone(), JsonAct::Remove));
                                }
                                Self::json_node(ui, child, path, k, act, new_key);
                            });
                            path.pop();
                        }
                        ui.horizontal(|ui| {
                            ui.text_edit_singleline(new_key);
                            if ui.small_button("+ key").clicked() && !new_key.is_empty() {
                                *act = Some((path.clone(), JsonAct::AddKey(std::mem::take(new_key))));
                            }
                        });
                    },
                );
            }
            Value::Array(a) => {
                egui::CollapsingHeader::new(format!("{label}  {}", edit::summary(v))).id_salt(format!("{path:?}")).default_open(path.len() < 2).show(
                    ui,
                    |ui| {
                        for (i, child) in a.iter().enumerate() {
                            path.push(edit::Seg::Idx(i));
                            ui.horizontal(|ui| {
                                if ui.small_button("x").clicked() {
                                    *act = Some((path.clone(), JsonAct::Remove));
                                }
                                Self::json_node(ui, child, path, &format!("[{i}]"), act, new_key);
                            });
                            path.pop();
                        }
                        if ui.small_button("+ item (a copy of the last)").clicked() {
                            *act = Some((path.clone(), JsonAct::Push));
                        }
                    },
                );
            }
            Value::String(s) => {
                let mut t = s.clone();
                ui.horizontal(|ui| {
                    ui.label(label);
                    if ui.add(egui::TextEdit::singleline(&mut t).desired_width(360.0)).changed() {
                        *act = Some((path.clone(), JsonAct::Set(Value::from(t))));
                    }
                });
            }
            Value::Bool(b) => {
                let mut x = *b;
                ui.horizontal(|ui| {
                    ui.label(label);
                    if ui.checkbox(&mut x, "").changed() {
                        *act = Some((path.clone(), JsonAct::Set(Value::from(x))));
                    }
                });
            }
            Value::Number(n) => {
                let mut x = n.as_f64().unwrap_or(0.0);
                let int = n.is_i64() || n.is_u64();
                ui.horizontal(|ui| {
                    ui.label(label);
                    if ui.add(egui::DragValue::new(&mut x).speed(if int { 0.2 } else { 0.01 })).changed() {
                        let nv = if int { Value::from(x.round() as i64) } else { Value::from(x) };
                        *act = Some((path.clone(), JsonAct::Set(nv)));
                    }
                });
            }
            Value::Null => {
                ui.horizontal(|ui| {
                    ui.label(format!("{label}: null"));
                    if ui.small_button("make it 0").clicked() {
                        *act = Some((path.clone(), JsonAct::Set(Value::from(0))));
                    }
                    if ui.small_button("make it text").clicked() {
                        *act = Some((path.clone(), JsonAct::Set(Value::from(""))));
                    }
                });
            }
        }
    }

    fn files_ui(&mut self, ui: &mut egui::Ui) {
        egui::Panel::left("file_list").default_size(300.0).show(ui, |ui| {
            ui.heading("Config files");
            ui.text_edit_singleline(&mut self.file_filter);
            egui::ScrollArea::vertical().show(ui, |ui| {
                let f = self.file_filter.to_lowercase();
                for (i, (rel, _)) in self.file_list.clone().iter().enumerate() {
                    if !f.is_empty() && !rel.to_lowercase().contains(&f) {
                        continue;
                    }
                    if ui.selectable_label(self.file_sel == Some(i), rel).clicked() {
                        let p = self.file_list[i].1.clone();
                        match std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|t| serde_json::from_str::<Value>(&t).map_err(|e| e.to_string()))
                        {
                            Ok(v) => {
                                self.file_json = v;
                                self.file_sel = Some(i);
                                self.status = format!("Opened {rel}");
                            }
                            Err(e) => self.status = format!("{rel}: {e}"),
                        }
                    }
                }
            });
        });
        egui::CentralPanel::default().show(ui, |ui| {
            let Some(i) = self.file_sel else {
                ui.label("Pick any config file: tables, story beats, Frank's lines, builds, scenes. Every save is checked with the game's own parser first.");
                return;
            };
            let (rel, path) = self.file_list[i].clone();
            ui.horizontal(|ui| {
                ui.heading(&rel);
                if ui.button("Save").clicked() {
                    self.status = match edit::save_config(&rel, &path, &self.file_json) {
                        Ok(n) => format!("Saved {rel} ({n} bytes; the old file is kept as .bak)"),
                        Err(e) => e,
                    };
                }
            });
            egui::ScrollArea::vertical().show(ui, |ui| {
                let mut act = None;
                let v = self.file_json.clone();
                Self::json_node(ui, &v, &mut Vec::new(), "root", &mut act, &mut self.new_key);
                if let Some((path, a)) = act {
                    let r = match a {
                        JsonAct::Set(x) => edit::set_at(&mut self.file_json, &path, x),
                        JsonAct::Remove => edit::remove_at(&mut self.file_json, &path),
                        JsonAct::Push => edit::push_at(&mut self.file_json, &path).map(|_| ()),
                        JsonAct::AddKey(k) => edit::add_key_at(&mut self.file_json, &path, &k),
                    };
                    if let Err(e) = r {
                        self.status = e;
                    }
                }
            });
        });
    }

    fn builds_ui(&mut self, ui: &mut egui::Ui) {
        egui::Panel::left("build_list").default_size(240.0).show(ui, |ui| {
            ui.heading("Builds");
            egui::ScrollArea::vertical().show(ui, |ui| {
                for (rel, p) in self.build_list.clone() {
                    if ui.selectable_label(self.build_path.as_ref() == Some(&p), &rel).clicked() {
                        match pixbots_build::load_build(&p.to_string_lossy()) {
                            Ok(b) => {
                                self.editor = Some(Editor::new(b));
                                self.build_path = Some(p);
                                self.pick = None;
                                self.lifting = None;
                                self.status = format!("Opened {rel}");
                            }
                            Err(e) => self.status = format!("{rel}: {e}"),
                        }
                    }
                }
            });
        });
        egui::CentralPanel::default().show(ui, |ui| {
            let Some(ed) = self.editor.as_mut() else {
                ui.label("Pick a build (or an enemy design) on the left.");
                return;
            };
            ui.horizontal(|ui| {
                for (i, (_, name)) in SLOTS.iter().enumerate() {
                    if ui.selectable_label(self.slot == i, *name).clicked() {
                        self.slot = i;
                        self.pick = None;
                        self.lifting = None;
                    }
                }
                ui.separator();
                if ui.add_enabled(ed.can_undo(), egui::Button::new("Undo")).clicked() {
                    ed.undo();
                }
                if ui.add_enabled(ed.can_redo(), egui::Button::new("Redo")).clicked() {
                    ed.redo();
                }
                if ui.button("Save").clicked() {
                    if let Some(p) = self.build_path.clone() {
                        let _ = std::fs::copy(&p, p.with_extension("json.bak"));
                        self.status = match pixbots_build::save::save_build(&ed.build, &p) {
                            Ok(()) => format!("Saved {}", p.display()),
                            Err(e) => e,
                        };
                    }
                }
            });
            let (slot, _) = SLOTS[self.slot];
            let flow = ed.flow();
            let Some(part) = ed.build.part(slot).cloned() else {
                ui.label("This build has no such part.");
                return;
            };
            let weapons: f64 = flow.outputs.iter().filter(|o| o.part == slot && o.kind == pixbots_build::flow::OutputKind::Weapon).map(|o| o.magnitude).sum();
            ui.label(format!(
                "{} hexes, {} tiles, energy to weapons here {:.0} ({} total from reactors {:.0})",
                part.hexes.len(),
                part.tiles.len(),
                weapons,
                flow.outputs.len(),
                flow.generated
            ));
            let size = 22.0f32;
            let (resp, painter) = ui.allocate_painter(egui::vec2(ui.available_width(), 420.0), egui::Sense::click());
            let c = resp.rect.center();
            let at = |h: HexCoord| egui::pos2(c.x + size * 3f32.sqrt() * (h.q as f32 + h.r as f32 / 2.0), c.y + size * 1.5 * h.r as f32);
            let pal = [
                egui::Color32::from_rgb(120, 140, 160),
                egui::Color32::from_rgb(200, 160, 60),
                egui::Color32::from_rgb(90, 170, 110),
                egui::Color32::from_rgb(170, 110, 190),
                egui::Color32::from_rgb(60, 170, 190),
                egui::Color32::from_rgb(220, 90, 70),
                egui::Color32::from_rgb(230, 200, 90),
            ];
            for h in &part.hexes {
                let p = at(*h);
                let tile = part.tiles.iter().find(|t| t.coord == *h);
                let col = tile.map_or(egui::Color32::from_gray(45), |t| pal[(pixbots_build::flow::category_of(&t.tile_type) as usize) % pal.len()]);
                let pts: Vec<egui::Pos2> = (0..6)
                    .map(|k| {
                        let a = (60.0 * k as f32 - 30.0).to_radians();
                        egui::pos2(p.x + size * 0.95 * a.cos(), p.y + size * 0.95 * a.sin())
                    })
                    .collect();
                painter.add(egui::Shape::convex_polygon(
                    pts,
                    col,
                    egui::Stroke::new(
                        if Some(*h) == self.pick { 3.0 } else { 1.0 },
                        if Some(*h) == self.pick { egui::Color32::WHITE } else { egui::Color32::BLACK },
                    ),
                ));
                if let Some(t) = tile {
                    painter.text(
                        p,
                        egui::Align2::CENTER_CENTER,
                        t.tile_type.chars().filter(|c| c.is_uppercase()).collect::<String>(),
                        egui::FontId::monospace(11.0),
                        egui::Color32::BLACK,
                    );
                }
            }
            if resp.clicked() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    self.pick =
                        part.hexes.iter().copied().min_by(|a, b| at(*a).distance(pos).total_cmp(&at(*b).distance(pos))).filter(|h| at(*h).distance(pos) < size);
                    if let (Some(from), Some(to)) = (self.lifting.take(), self.pick) {
                        let link = part.tiles.iter().any(|t| t.coord == from && pixbots_build::flow::is_link(&t.tile_type));
                        let r = if link { ed.move_link(slot, from, to) } else { ed.move_tile(slot, from, to) };
                        if let Err(e) = r {
                            self.status = e.say().to_string();
                            self.pick = Some(from);
                        }
                    }
                }
            }
            if let Some(h) = self.pick {
                let tile = part.tiles.iter().find(|t| t.coord == h).cloned();
                ui.horizontal(|ui| {
                    ui.label(format!(
                        "hex {},{}: {}",
                        h.q,
                        h.r,
                        tile.as_ref().map_or("empty".to_string(), |t| format!("{} (rarity {}, level {})", t.tile_type, t.rarity, t.level))
                    ));
                    if tile.is_some() {
                        if ui.button("Remove").clicked() {
                            if let Err(e) = ed.remove(slot, h) {
                                self.status = e.say().to_string();
                            }
                        }
                        if ui.button("Rotate").clicked() {
                            let _ = ed.rotate(slot, h);
                        }
                        if ui.button("Element").clicked() {
                            let _ = ed.cycle_element(slot, h);
                        }
                        if ui.button("Level up").clicked() {
                            let _ = ed.upgrade(slot, h, 10);
                        }
                        if ui
                            .selectable_label(self.lifting == Some(h), "Move")
                            .on_hover_text("Then click the hex it goes to. Links and intakes move too.")
                            .clicked()
                        {
                            self.lifting = if self.lifting == Some(h) { None } else { Some(h) };
                        }
                    }
                });
                if let Some(t) = tile.as_ref().filter(|t| ["Weapon Mount", "Missile Rack"].contains(&t.tile_type.as_str())) {
                    ui.horizontal(|ui| {
                        let mut said = None;
                        if ui.button(format!("Charge x{}", t.charge)).on_hover_text("What it may be set to depends on the Accumulators beside it").clicked() {
                            said = ed.cycle_charge(slot, h).err();
                        }
                        if t.tile_type == "Weapon Mount" && ui.button(format!("Pattern: {}", PATTERNS.get(t.pattern as usize).unwrap_or(&"?"))).clicked() {
                            said = ed.cycle_pattern(slot, h).err();
                        }
                        if t.tile_type == "Missile Rack" && ui.button(if t.mode == 0 { "Warhead: seeking" } else { "Warhead: area" }).clicked() {
                            said = ed.set_mode(slot, h, 1 - t.mode.min(1)).err();
                        }
                        ui.label("groups");
                        for g in 0..6u8 {
                            if ui.selectable_label(t.groups & (1 << g) != 0, format!("{}", g + 1)).clicked() {
                                said = ed.toggle_group(slot, h, g).err();
                            }
                        }
                        if let Some(e) = said {
                            self.status = e.say().to_string();
                        }
                    });
                }
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("tt").selected_text(pixbots_sim::loot::TILE_TYPES[self.tile_type]).show_ui(ui, |ui| {
                        for (i, t) in pixbots_sim::loot::TILE_TYPES.iter().enumerate() {
                            ui.selectable_value(&mut self.tile_type, i, *t);
                        }
                    });
                    ui.add(egui::Slider::new(&mut self.tile_rarity, 0..=4).text("rarity"));
                    if ui.button("Place here").clicked() {
                        let t = pixbots_build::Tile::fresh(pixbots_sim::loot::TILE_TYPES[self.tile_type], self.tile_rarity);
                        if let Err(e) = ed.place(slot, h, t) {
                            self.status = e.say().to_string();
                        }
                    }
                });
            }
        });
    }

    fn mods_ui(&mut self, ui: &mut egui::Ui) {
        ui.heading("Mods");
        let mods_dir = self.root.join("mods");
        ui.label(format!("Mods live in {} (each a folder with a mod.json, laid out like config/).", mods_dir.display()));
        ui.horizontal(|ui| {
            ui.text_edit_singleline(&mut self.new_mod);
            if ui.button("New mod").clicked() && !self.new_mod.trim().is_empty() {
                let name = self.new_mod.trim();
                // a plain folder name: no separators, so a new mod cannot be made anywhere else
                if name.chars().all(|c| c.is_alphanumeric() || " _-".contains(c)) {
                    let dir = mods_dir.join(name);
                    let _ = std::fs::create_dir_all(dir.join("config"));
                    let manifest = serde_json::json!({ "name": name, "version": "1", "description": "" });
                    let _ = std::fs::write(dir.join("mod.json"), format!("{manifest:#}\n"));
                    self.status = format!("Made {}", dir.display());
                    self.new_mod.clear();
                } else {
                    self.status = "A mod's name may hold letters, numbers, spaces, _ and -".into();
                }
            }
            if ui.button("Check every mod").clicked() {
                self.mod_report.clear();
                for (dir, m) in pixbots_build::modfs::discover(&mods_dir) {
                    let problems = crate::check_mod(&dir);
                    self.mod_report.push(format!(
                        "{} {}: {} problem(s)",
                        dir.display(),
                        m.as_ref().map_or(String::new(), |m| format!("{} {}", m.name, m.version)),
                        problems.len()
                    ));
                    self.mod_report.extend(problems.into_iter().map(|p| format!("    {p}")));
                }
            }
        });
        for (dir, _) in pixbots_build::modfs::discover(&mods_dir) {
            ui.horizontal(|ui| {
                ui.label(dir.display().to_string());
                if ui.button("Pack to zip").clicked() {
                    let out = dir.with_extension("zip");
                    self.status = match crate::pack::pack_mod(&dir, &out) {
                        Ok(n) => format!("Packed {n} files into {}", out.display()),
                        Err(e) => e,
                    };
                }
            });
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            for l in &self.mod_report {
                ui.label(l);
            }
        });
    }

    /// Run the game headless on `args` and load the screenshot it writes (a P6 PPM), cropped to `crop` (x, y, w, h) if given.
    fn render_game(&self, ctx: &egui::Context, args: &[String], crop: Option<(usize, usize, usize, usize)>) -> Result<egui::TextureHandle, String> {
        let exe = game_exe(&self.root).ok_or("the game is not here: the modtools belong in the game's folder")?;
        let out = std::env::temp_dir().join(format!("pixbots_tools_preview_{}.ppm", std::process::id()));
        let _ = std::fs::remove_file(&out);
        let status = std::process::Command::new(exe)
            .current_dir(&self.root)
            .args(args)
            .arg("--shot")
            .arg(&out)
            .args(["--warmup", "8", "--seconds", "2", "--mute"])
            .output()
            .map_err(|e| e.to_string())?;
        if !out.exists() {
            return Err(format!("the game made no picture: {}", String::from_utf8_lossy(&status.stderr).lines().last().unwrap_or("")));
        }
        let bytes = std::fs::read(&out).map_err(|e| e.to_string())?;
        let _ = std::fs::remove_file(&out);
        let (w, h, data) = parse_ppm(&bytes)?;
        let (x0, y0, cw, ch) = crop.unwrap_or((0, 0, w, h));
        let (cw, ch) = (cw.min(w - x0.min(w)), ch.min(h - y0.min(h)));
        let mut rgba = Vec::with_capacity(cw * ch * 4);
        for y in y0..y0 + ch {
            for x in x0..x0 + cw {
                let i = (y * w + x) * 3;
                rgba.extend_from_slice(&[data[i], data[i + 1], data[i + 2], 255]);
            }
        }
        Ok(ctx.load_texture("preview", egui::ColorImage::from_rgba_unmultiplied([cw, ch], &rgba), Default::default()))
    }

    fn figures_ui(&mut self, ui: &mut egui::Ui) {
        egui::Panel::left("fig_list").default_size(200.0).show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt("fig_list_scroll").auto_shrink([false; 2]).show(ui, |ui| {
                ui.heading("Characters");
                for id in self.fig_ids.clone() {
                    if ui.selectable_label(self.fig_id.as_deref() == Some(&id), &id).clicked() {
                        match pixbots_build::figure::load(&id) {
                            Ok(f) => {
                                self.fig = Some(f);
                                self.fig_id = Some(id);
                                self.fig_sel = 0;
                            }
                            Err(e) => self.status = e,
                        }
                    }
                }
                ui.separator();
                ui.text_edit_singleline(&mut self.new_fig);
                if ui.button("New character").clicked() && !self.new_fig.trim().is_empty() {
                    let id = self.new_fig.trim().to_lowercase().replace(' ', "_");
                    self.fig = Some(pixbots_build::figure::Figure::starter(&self.new_fig, [0.30, 0.55, 0.83]));
                    if !self.fig_ids.contains(&id) {
                        self.fig_ids.push(id.clone());
                    }
                    self.fig_id = Some(id);
                    self.new_fig.clear();
                    self.fig_sel = 0;
                }
            });
        });
        let ctx = ui.ctx().clone();
        egui::CentralPanel::default().show(ui, |ui| {
            let (Some(id), Some(fig)) = (self.fig_id.clone(), self.fig.as_mut()) else {
                ui.label("Pick a character, or make a new one: a figure is boxes and tapered boxes with a colour each, about 45 units tall, its front toward +z.");
                return;
            };
            let mut render = false;
            ui.horizontal(|ui| {
                ui.heading(&id);
                ui.text_edit_singleline(&mut fig.name);
                if ui.button("Save").clicked() {
                    let p = self.root.join(format!("config/characters/{id}/figure.json"));
                    self.status = match save_figure(&p, fig) {
                        Ok(()) => format!("Saved {}", p.display()),
                        Err(e) => e,
                    };
                }
                if ui.button("Render in the game").clicked() {
                    render = true;
                }
            });
            // where this figure stands against the game's own drawing (the _from_code stamp, 2026-11-29)
            let stamped = pixbots_build::figure::load_stamped(&id).ok().and_then(|(file, stamp)| stamp.map(|s| file.fingerprint() == s));
            ui.horizontal(|ui| {
                match stamped {
                    Some(true) => {
                        ui.label("An unedited export of the game's drawing: a newer drawing in the game wins until you edit and save this.");
                        if ui.button("Refresh from the game").clicked() {
                            self.status = refresh_figure(&self.root, &id);
                            if let Ok(f) = pixbots_build::figure::load(&id) {
                                *fig = f;
                            }
                        }
                    }
                    Some(false) => {
                        ui.label("Edited: this file is what the game draws, whatever the game's own drawing does.");
                    }
                    None => {
                        ui.label("Saved here (or made here): this file is what the game draws.");
                    }
                }
            });
            ui.horizontal(|ui| {
                if ui.button("+ box").clicked() {
                    fig.parts.push(pixbots_build::figure::Prim::new_box("part", [0.0, 20.0, 0.0], [8.0, 8.0, 8.0], [0.8, 0.8, 0.8]));
                    self.fig_sel = fig.parts.len() - 1;
                }
                if ui.button("+ tapered box").clicked() {
                    let mut p = pixbots_build::figure::Prim::new_box("part", [0.0, 0.0, 0.0], [10.0, 10.0, 10.0], [0.8, 0.8, 0.8]);
                    p.shape = pixbots_build::figure::Shape::Frustum;
                    p.top = [6.0, 6.0];
                    fig.parts.push(p);
                    self.fig_sel = fig.parts.len() - 1;
                }
                if ui.button("Duplicate").clicked() && self.fig_sel < fig.parts.len() {
                    fig.parts.push(fig.parts[self.fig_sel].clone());
                    self.fig_sel = fig.parts.len() - 1;
                }
                if ui.button("Mirror copy").clicked() && self.fig_sel < fig.parts.len() {
                    fig.parts.push(fig.parts[self.fig_sel].mirrored());
                    self.fig_sel = fig.parts.len() - 1;
                }
                if ui.button("Delete").clicked() && self.fig_sel < fig.parts.len() {
                    fig.parts.remove(self.fig_sel);
                    self.fig_sel = self.fig_sel.saturating_sub(1);
                }
            });
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(210.0);
                    egui::ScrollArea::vertical().id_salt("figparts").min_scrolled_height(180.0).max_height(300.0).auto_shrink([false, false]).show(ui, |ui| {
                        for (i, p) in fig.parts.iter().enumerate() {
                            if ui.selectable_label(self.fig_sel == i, format!("{:>2} {} ({})", i + 1, p.label, p.shape.name())).clicked() {
                                self.fig_sel = i;
                            }
                        }
                    });
                    if let Some(p) = fig.parts.get_mut(self.fig_sel) {
                        ui.separator();
                        ui.text_edit_singleline(&mut p.label);
                        let mut frustum = p.shape == pixbots_build::figure::Shape::Frustum;
                        if ui.checkbox(&mut frustum, "tapered").changed() {
                            p.shape = if frustum { pixbots_build::figure::Shape::Frustum } else { pixbots_build::figure::Shape::Box };
                        }
                        for (name, v) in [("x", 0usize), ("y", 1), ("z", 2)] {
                            ui.horizontal(|ui| {
                                ui.label(format!("pos {name}"));
                                ui.add(egui::DragValue::new(&mut p.pos[v]).speed(0.25));
                                ui.label("size");
                                ui.add(egui::DragValue::new(&mut p.size[v]).speed(0.25).range(0.1..=200.0));
                            });
                        }
                        if frustum {
                            ui.horizontal(|ui| {
                                ui.label("top width, depth");
                                ui.add(egui::DragValue::new(&mut p.top[0]).speed(0.25).range(0.0..=200.0));
                                ui.add(egui::DragValue::new(&mut p.top[1]).speed(0.25).range(0.0..=200.0));
                            });
                        }
                        ui.add(egui::Slider::new(&mut p.yaw, -3.14..=3.14).text("turn"));
                        ui.color_edit_button_rgb(&mut p.colour);
                    }
                });
                // the three views, drawn to the same scale
                let (lo, hi) = fig.bounds();
                let ext = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(hi[2] - lo[2]).max(20.0);
                let scale = 220.0 / ext;
                for (title, ax, ay, flip) in [("front", 0usize, 1usize, false), ("side", 2, 1, false), ("top", 0, 2, true)] {
                    ui.vertical(|ui| {
                        ui.label(title);
                        let (resp, painter) = ui.allocate_painter(egui::vec2(240.0, 260.0), egui::Sense::hover());
                        let r = resp.rect;
                        painter.rect_filled(r, 2.0, egui::Color32::from_gray(28));
                        let to = |a: f32, b: f32| {
                            let x = r.center().x + (a - (lo[ax] + hi[ax]) / 2.0) * scale;
                            let y = if flip { r.center().y + (b - (lo[ay] + hi[ay]) / 2.0) * scale } else { r.center().y - (b - (lo[ay] + hi[ay]) / 2.0) * scale };
                            egui::pos2(x, y)
                        };
                        // each part's true outline (turned, tilted, tapered, as the game draws it), back to front for this view
                        let depth_axis = 3 - ax - ay;
                        // (front is +z, the side view looks from +x, the top from +y: nearer means a larger coordinate, drawn later)
                        let mut order: Vec<(f32, usize)> = fig.parts.iter().enumerate().map(|(i, p)| (p.corners().iter().map(|c| c[depth_axis]).sum::<f32>() / 8.0, i)).collect();
                        order.sort_by(|a, b| a.0.total_cmp(&b.0));
                        for (_, i) in order {
                            let p = &fig.parts[i];
                            let pts: Vec<egui::Pos2> = p.corners().iter().map(|c| to(c[ax], c[ay])).collect();
                            let col = egui::Color32::from_rgb((p.colour[0].min(1.0) * 255.0) as u8, (p.colour[1].min(1.0) * 255.0) as u8, (p.colour[2].min(1.0) * 255.0) as u8);
                            let stroke = egui::Stroke::new(if i == self.fig_sel { 2.0 } else { 0.5 }, if i == self.fig_sel { egui::Color32::WHITE } else { egui::Color32::BLACK });
                            painter.add(egui::Shape::convex_polygon(hull(&pts), col, stroke));
                        }
                    });
                }
            });
            if render {
                let p = self.root.join(format!("config/characters/{id}/figure.json"));
                if let Err(e) = save_figure(&p, fig) {
                    self.status = e;
                } else {
                    let scene = serde_json::json!({"background": {"scene": "shop"}, "actors": {"c": {"scale": 5, "figure": format!("fig:{id}")}}, "steps": [{"cmd": "shot", "name": "close"}, {"cmd": "enter", "actor": "c", "from": [0.5, 0.62], "to": [0.5, 0.62], "duration": 0.1}, {"cmd": "wait", "duration": 3}]});
                    let sp = std::env::temp_dir().join(format!("pixbots_tools_scene_{}.json", std::process::id()));
                    let _ = std::fs::write(&sp, scene.to_string());
                    let args = vec!["--cutscene".to_string(), sp.to_string_lossy().to_string(), "--cutscene-at".into(), "1.0".into()];
                    match self.render_game(&ctx, &args, None) {
                        Ok(t) => self.preview = Some(t),
                        Err(e) => self.status = e,
                    }
                }
            }
            if let Some(t) = &self.preview {
                ui.separator();
                ui.add(egui::Image::new(t).max_width(640.0));
            }
        });
    }

    fn terrain_ui(&mut self, ui: &mut egui::Ui) {
        use pixbots_sim::recipes::ART;
        egui::Panel::left("terr_list").default_size(220.0).show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt("terr_list_scroll").auto_shrink([false; 2]).show(ui, |ui| {
                ui.heading("Tables");
                for p in self.terr_list.clone() {
                    let n = p.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    if ui.selectable_label(self.terr_path.as_ref() == Some(&p), &n).clicked() {
                        match std::fs::read_to_string(&p)
                            .map_err(|e| e.to_string())
                            .and_then(|t| pixbots_build::terrainfile::TerrainFile::parse(&t, pixbots_build::terrainfile::default_extents()))
                        {
                            Ok(t) => {
                                self.terr = t;
                                self.terr_path = Some(p);
                                self.terr_sel = None;
                            }
                            Err(e) => self.status = e,
                        }
                    }
                }
                ui.separator();
                // the game's own tables are not files: each is made by its family's recipe from a seed. Generate one to look at it; Save keeps an
                // editable copy in config/terrain (play it with --terrain-file).
                ui.heading("Built-in tables");
                ui.horizontal(|ui| {
                    ui.label("seed");
                    ui.add(egui::DragValue::new(&mut self.terr_seed).range(1..=9999));
                });
                for family in pixbots_sim::recipes::Family::ALL {
                    if family == pixbots_sim::recipes::Family::Mat {
                        continue; // the plain shop table is the pillar lattice, not pieces
                    }
                    if ui.selectable_label(false, format!("{} (generated)", family.id())).on_hover_text(family.g_maps()).clicked() {
                        let pieces = pixbots_sim::recipes::build(family, &pixbots_sim::MapLayout::single(), self.terr_seed, 1);
                        let placed: Vec<pixbots_build::terrainfile::Placed> = pieces
                            .iter()
                            .filter(|p| pixbots_sim::recipes::art_info(p.art).is_some())
                            .map(|p| pixbots_build::terrainfile::Placed { art: p.art, x: p.centre[0], z: p.centre[2], turned: false })
                            .collect();
                        let n = format!("{}_seed{}", family.id(), self.terr_seed);
                        self.terr = pixbots_build::terrainfile::TerrainFile { name: format!("{} (seed {})", family.id(), self.terr_seed), pieces: placed };
                        self.terr_path = Some(self.root.join(format!("config/terrain/{n}.json")));
                        self.terr_sel = None;
                        self.status = format!(
                            "{}: generated with seed {} ({} pieces). Save keeps an editable copy in config/terrain.",
                            family.id(),
                            self.terr_seed,
                            self.terr.pieces.len()
                        );
                    }
                }
                ui.separator();
                ui.text_edit_singleline(&mut self.new_terr);
                if ui.button("New table").clicked() && !self.new_terr.trim().is_empty() {
                    let n = self.new_terr.trim().to_lowercase().replace(' ', "_");
                    let p = self.root.join(format!("config/terrain/{n}.json"));
                    self.terr = pixbots_build::terrainfile::TerrainFile { name: self.new_terr.trim().to_string(), pieces: Vec::new() };
                    self.terr_path = Some(p.clone());
                    self.terr_list.push(p);
                    self.terr_sel = None;
                    self.new_terr.clear();
                }
            });
        });
        let ctx = ui.ctx().clone();
        egui::CentralPanel::default().show(ui, |ui| {
            let Some(path) = self.terr_path.clone() else {
                ui.label("Pick a table on the left or make a new one. Click the map to place the chosen piece; click a piece to select it.");
                return;
            };
            let mut render = false;
            ui.horizontal(|ui| {
                ui.text_edit_singleline(&mut self.terr.name);
                if ui.button("Save").clicked() {
                    let text = serde_json::to_string_pretty(&self.terr.to_json()).unwrap_or_default();
                    self.status = match pixbots_build::terrainfile::TerrainFile::parse(&text, pixbots_build::terrainfile::default_extents()) {
                        Ok(_) => {
                            if path.exists() {
                                let _ = std::fs::copy(&path, path.with_extension("json.bak"));
                            }
                            let _ = std::fs::create_dir_all(path.parent().unwrap_or(Path::new(".")));
                            match std::fs::write(&path, format!("{text}\n")) {
                                Ok(()) => format!("Saved {}", path.display()),
                                Err(e) => e.to_string(),
                            }
                        }
                        Err(e) => format!("refusing to save: {e}"),
                    };
                }
                if ui.button("Render in the game").clicked() {
                    render = true;
                }
                egui::ComboBox::from_id_salt("terrart").selected_text(ART[self.terr_art].name).show_ui(ui, |ui| {
                    for (i, a) in ART.iter().enumerate() {
                        ui.selectable_value(&mut self.terr_art, i, a.name);
                    }
                });
            });
            let ext = pixbots_build::terrainfile::default_extents();
            let (resp, painter) = ui.allocate_painter(egui::vec2(ui.available_width().min(900.0), 430.0), egui::Sense::click());
            let r = resp.rect;
            let scale = (r.width() / (ext[0] * 2.0)).min(r.height() / (ext[1] * 2.0));
            let to = |x: f32, z: f32| egui::pos2(r.center().x + x * scale, r.center().y + z * scale);
            let from = |p: egui::Pos2| ((p.x - r.center().x) / scale, (p.y - r.center().y) / scale);
            painter.rect_filled(egui::Rect::from_two_pos(to(-ext[0], -ext[1]), to(ext[0], ext[1])), 2.0, egui::Color32::from_rgb(70, 85, 90));
            let class_col = |c: pixbots_sim::terrain::Class| match c {
                pixbots_sim::terrain::Class::Blocker => egui::Color32::from_rgb(130, 110, 90),
                pixbots_sim::terrain::Class::Cover => egui::Color32::from_rgb(110, 140, 100),
                pixbots_sim::terrain::Class::Rough => egui::Color32::from_rgb(100, 90, 70),
                pixbots_sim::terrain::Class::Hazard => egui::Color32::from_rgb(190, 80, 60),
                pixbots_sim::terrain::Class::Spawner => egui::Color32::from_rgb(170, 60, 170),
                pixbots_sim::terrain::Class::Destructible => egui::Color32::from_rgb(190, 160, 70),
                pixbots_sim::terrain::Class::Water => egui::Color32::from_rgb(40, 110, 190),
            };
            for (i, p) in self.terr.pieces.iter().enumerate() {
                let Some(a) = pixbots_sim::recipes::art_info(p.art) else { continue };
                let (hx, hz) = if p.turned { (a.half[2], a.half[0]) } else { (a.half[0], a.half[2]) };
                let rect = egui::Rect::from_two_pos(to(p.x - hx, p.z - hz), to(p.x + hx, p.z + hz));
                painter.rect_filled(rect, 1.0, class_col(a.class));
                painter.rect_stroke(
                    rect,
                    1.0,
                    egui::Stroke::new(
                        if Some(i) == self.terr_sel { 2.5 } else { 0.5 },
                        if Some(i) == self.terr_sel { egui::Color32::WHITE } else { egui::Color32::BLACK },
                    ),
                    egui::StrokeKind::Inside,
                );
            }
            if resp.clicked() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    let (x, z) = from(pos);
                    let hit = self.terr.pieces.iter().position(|p| {
                        let Some(a) = pixbots_sim::recipes::art_info(p.art) else { return false };
                        let (hx, hz) = if p.turned { (a.half[2], a.half[0]) } else { (a.half[0], a.half[2]) };
                        (x - p.x).abs() <= hx && (z - p.z).abs() <= hz
                    });
                    match hit {
                        Some(i) => self.terr_sel = Some(i),
                        None => {
                            let snap = |v: f32| (v / 5.0).round() * 5.0;
                            self.terr.pieces.push(pixbots_build::terrainfile::Placed {
                                art: ART[self.terr_art].id,
                                x: snap(x).clamp(-ext[0], ext[0]),
                                z: snap(z).clamp(-ext[1], ext[1]),
                                turned: false,
                            });
                            self.terr_sel = Some(self.terr.pieces.len() - 1);
                        }
                    }
                }
            }
            if let Some(i) = self.terr_sel.filter(|i| *i < self.terr.pieces.len()) {
                let mut delete = false;
                let p = &mut self.terr.pieces[i];
                ui.horizontal(|ui| {
                    ui.label(pixbots_sim::recipes::art_info(p.art).map_or("?", |a| a.name));
                    ui.label("x");
                    ui.add(egui::DragValue::new(&mut p.x).speed(1.0).range(-ext[0]..=ext[0]));
                    ui.label("z");
                    ui.add(egui::DragValue::new(&mut p.z).speed(1.0).range(-ext[1]..=ext[1]));
                    ui.checkbox(&mut p.turned, "quarter turn");
                    if ui.button("Delete").clicked() {
                        delete = true;
                    }
                });
                if delete {
                    self.terr.pieces.remove(i);
                    self.terr_sel = None;
                }
            }
            ui.label(format!("{} pieces", self.terr.pieces.len()));
            if render {
                let text = serde_json::to_string_pretty(&self.terr.to_json()).unwrap_or_default();
                let tmp = self.root.join("config/terrain/_preview.json");
                let _ = std::fs::create_dir_all(self.root.join("config/terrain"));
                if std::fs::write(&tmp, text).is_ok() {
                    let args = vec!["--terrain-file".to_string(), "config/terrain/_preview.json".into(), "--build".into(), "starter".into(), "--zoomed".into()];
                    match self.render_game(&ctx, &args, None) {
                        Ok(t) => self.preview = Some(t),
                        Err(e) => self.status = e,
                    }
                    let _ = std::fs::remove_file(&tmp);
                }
            }
            if let Some(t) = &self.preview {
                ui.add(egui::Image::new(t).max_width(560.0));
            }
        });
    }

    fn cameras_ui(&mut self, ui: &mut egui::Ui) {
        ui.heading("Cutscene cameras");
        ui.label(
            "A scene step {\"cmd\": \"shot\", \"name\": ...} cuts to one of these. Move the eye and the target, change the lens, and look at it in the game.",
        );
        let ctx = ui.ctx().clone();
        let names: Vec<String> = self
            .cam_json
            .get("shots")
            .and_then(|s| s.as_array())
            .map(|a| a.iter().filter_map(|s| s.get("name").and_then(|n| n.as_str()).map(String::from)).collect())
            .unwrap_or_default();
        ui.horizontal(|ui| {
            for (i, n) in names.iter().enumerate() {
                if ui.selectable_label(self.cam_sel == i, n).clicked() {
                    self.cam_sel = i;
                }
            }
            if ui.button("+ shot").clicked() {
                if let Some(a) = self.cam_json.get_mut("shots").and_then(|s| s.as_array_mut()) {
                    let n = a.len() + 1;
                    a.push(serde_json::json!({"name": format!("shot{n}"), "eye": [-8, 40, 74], "target": [-16, 37, -40], "fov": 36, "push_in": true}));
                    self.cam_sel = a.len() - 1;
                }
            }
        });
        let sel = self.cam_sel;
        let mut render = None;
        if let Some(shot) = self.cam_json.get_mut("shots").and_then(|s| s.as_array_mut()).and_then(|a| a.get_mut(sel)) {
            let mut name = shot["name"].as_str().unwrap_or("").to_string();
            let mut fov = shot["fov"].as_f64().unwrap_or(36.0);
            let mut push = shot["push_in"].as_bool().unwrap_or(true);
            let mut eye = [0.0f64; 3];
            let mut tgt = [0.0f64; 3];
            for k in 0..3 {
                eye[k] = shot["eye"][k].as_f64().unwrap_or(0.0);
                tgt[k] = shot["target"][k].as_f64().unwrap_or(0.0);
            }
            ui.horizontal(|ui| {
                ui.label("name");
                ui.text_edit_singleline(&mut name);
            });
            ui.horizontal(|ui| {
                ui.label("eye");
                for v in eye.iter_mut() {
                    ui.add(egui::DragValue::new(v).speed(0.5));
                }
                ui.label("target");
                for v in tgt.iter_mut() {
                    ui.add(egui::DragValue::new(v).speed(0.5));
                }
            });
            ui.horizontal(|ui| {
                ui.add(egui::Slider::new(&mut fov, 5.0..=120.0).text("field of view"));
                ui.checkbox(&mut push, "slow push-in");
            });
            shot["name"] = Value::from(name.clone());
            shot["fov"] = Value::from(fov);
            shot["push_in"] = Value::from(push);
            shot["eye"] = serde_json::json!(eye);
            shot["target"] = serde_json::json!(tgt);
            if ui.button("Render in the game").clicked() {
                render = Some(name);
            }
        }
        if ui.button("Save cameras").clicked() {
            let p = self.root.join("config/tables/cameras.json");
            self.status = match edit::save_config("config/tables/cameras.json", &p, &self.cam_json) {
                Ok(_) => format!("Saved {}", p.display()),
                Err(e) => e,
            };
        }
        if let Some(name) = render {
            // the game reads the table from disk: save first, then show a scene that cuts to the shot
            let p = self.root.join("config/tables/cameras.json");
            match edit::save_config("config/tables/cameras.json", &p, &self.cam_json) {
                Err(e) => self.status = e,
                Ok(_) => {
                    let scene = serde_json::json!({"background": {"scene": "shop"}, "actors": {"frank": {"scale": 5}}, "steps": [{"cmd": "shot", "name": name}, {"cmd": "enter", "actor": "frank", "from": [0.3, 0.62], "to": [0.3, 0.62], "duration": 0.1}, {"cmd": "wait", "duration": 3}]});
                    let sp = std::env::temp_dir().join(format!("pixbots_tools_cam_{}.json", std::process::id()));
                    let _ = std::fs::write(&sp, scene.to_string());
                    let args = vec!["--cutscene".to_string(), sp.to_string_lossy().to_string(), "--cutscene-at".into(), "0.5".into()];
                    match self.render_game(&ctx, &args, None) {
                        Ok(t) => self.preview = Some(t),
                        Err(e) => self.status = e,
                    }
                }
            }
        }
        if let Some(t) = &self.preview {
            ui.add(egui::Image::new(t).max_width(640.0));
        }
    }

    fn kits_ui(&mut self, ui: &mut egui::Ui) {
        let makers = ["farsight", "aegis", "shadow", "velocity", "keeneye", "prime", "gridwork", "heartwood"];
        ui.heading("Kit designer");
        ui.label("Look at a maker's body kit at a tier, in a paint scheme, rendered by the real game. The accent colours and tier names are in Files: config/tables/kit_tiers.json.");
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("kitmaker").selected_text(makers[self.kit_id]).show_ui(ui, |ui| {
                for (i, m) in makers.iter().enumerate() {
                    ui.selectable_value(&mut self.kit_id, i, *m);
                }
            });
            egui::ComboBox::from_id_salt("kittier").selected_text(pixbots_build::kit_tier::tier_name(self.kit_tier)).show_ui(ui, |ui| {
                for t in 0..=pixbots_build::kit_tier::MAX_TIER {
                    ui.selectable_value(&mut self.kit_tier, t, pixbots_build::kit_tier::tier_name(t));
                }
            });
        });
        ui.horizontal(|ui| {
            ui.label("paint pots (main, limbs, trim; blank for none):");
            for k in 0..3 {
                ui.add(egui::TextEdit::singleline(&mut self.kit_pots[k]).desired_width(70.0));
            }
        });
        let ctx = ui.ctx().clone();
        if ui.button("Render in the game").clicked() {
            let mut args: Vec<String> = vec![
                "--kit".into(),
                format!("{}@{}", makers[self.kit_id], self.kit_tier),
                "--garage".into(),
                "--garage-u".into(),
                "0".into(),
                "--orbit".into(),
                "3.7".into(),
            ];
            if self.kit_pots.iter().any(|p| !p.trim().is_empty()) {
                let pots: Vec<String> = self.kit_pots.iter().map(|p| if p.trim().is_empty() { "-".to_string() } else { p.trim().to_string() }).collect();
                args.push("--paint".into());
                args.push(format!("money 9999\nscheme {}", pots.join(",")));
            }
            match self.render_game(&ctx, &args, Some((520, 200, 240, 330))) {
                Ok(t) => self.preview = Some(t),
                Err(e) => self.status = e,
            }
        }
        if let Some(t) = &self.preview {
            ui.add(egui::Image::new(t).max_width(480.0));
        }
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
        egui::Panel::top("tabs").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.tab, Tab::Events, "Events");
                ui.selectable_value(&mut self.tab, Tab::Tables, "Tables & ads");
                ui.selectable_value(&mut self.tab, Tab::Scenes, "Scenes");
                ui.selectable_value(&mut self.tab, Tab::Characters, "Characters");
                ui.selectable_value(&mut self.tab, Tab::Animation, "Animation");
                ui.selectable_value(&mut self.tab, Tab::Figures, "Characters (figures)");
                ui.selectable_value(&mut self.tab, Tab::Kits, "Kits");
                ui.selectable_value(&mut self.tab, Tab::KitEditor, "Kit editor");
                ui.selectable_value(&mut self.tab, Tab::Terrain, "Terrain");
                ui.selectable_value(&mut self.tab, Tab::Cameras, "Cameras");
                ui.selectable_value(&mut self.tab, Tab::Files, "Files");
                ui.selectable_value(&mut self.tab, Tab::Builds, "Builds");
                ui.selectable_value(&mut self.tab, Tab::Modes, "Game modes");
                ui.selectable_value(&mut self.tab, Tab::Language, "Language");
                ui.selectable_value(&mut self.tab, Tab::Sound, "Sound import");
                ui.selectable_value(&mut self.tab, Tab::Mods, "Mods");
                ui.selectable_value(&mut self.tab, Tab::Check, "Check");
                ui.separator();
                if ui
                    .button("Reload files")
                    .on_hover_text("Read every file again from disk (after editing them elsewhere). Keeps what you have open.")
                    .clicked()
                {
                    self.reload();
                }
                ui.label(&self.status);
            });
        });
        match self.tab {
            Tab::Modes => {
                egui::CentralPanel::default()
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical().id_salt("modes_page").auto_shrink([false; 2]).show(ui, |ui| self.pages.modes_ui(&self.root, ui)).inner
                    })
                    .inner
            }
            Tab::Language => egui::CentralPanel::default().show(ui, |ui| self.pages.language_ui(&self.root, ui)).inner,
            Tab::Sound => {
                egui::CentralPanel::default()
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical().id_salt("sound_page").auto_shrink([false; 2]).show(ui, |ui| self.pages.sound_ui(&self.root, ui)).inner
                    })
                    .inner
            }
            Tab::Events => egui::CentralPanel::default().show(ui, |ui| self.events_ui(ui)).inner,
            Tab::Tables => {
                egui::CentralPanel::default()
                    .show(ui, |ui| egui::ScrollArea::vertical().id_salt("tables_page").auto_shrink([false; 2]).show(ui, |ui| self.tables_ui(ui)).inner)
                    .inner
            }
            Tab::Scenes => self.scenes_ui(ui),
            Tab::Characters => self.characters_ui(ui),
            Tab::Animation => egui::CentralPanel::default().show(ui, |ui| self.animation_ui(ui)).inner,
            Tab::Figures => self.figures_ui(ui),
            Tab::Kits => {
                egui::CentralPanel::default()
                    .show(ui, |ui| egui::ScrollArea::vertical().id_salt("kits_ui_page").auto_shrink([false; 2]).show(ui, |ui| self.kits_ui(ui)).inner)
                    .inner
            }
            Tab::KitEditor => self.kit_page.ui(&self.root, ui),
            Tab::Terrain => self.terrain_ui(ui),
            Tab::Cameras => {
                egui::CentralPanel::default()
                    .show(ui, |ui| egui::ScrollArea::vertical().id_salt("cameras_ui_page").auto_shrink([false; 2]).show(ui, |ui| self.cameras_ui(ui)).inner)
                    .inner
            }
            Tab::Files => self.files_ui(ui),
            Tab::Builds => self.builds_ui(ui),
            Tab::Mods => {
                egui::CentralPanel::default()
                    .show(ui, |ui| egui::ScrollArea::vertical().id_salt("mods_ui_page").auto_shrink([false; 2]).show(ui, |ui| self.mods_ui(ui)).inner)
                    .inner
            }
            Tab::Check => {
                egui::CentralPanel::default()
                    .show(ui, |ui| egui::ScrollArea::vertical().id_salt("check_ui_page").auto_shrink([false; 2]).show(ui, |ui| self.check_ui(ui)).inner)
                    .inner
            }
        }
    }
}

#[path = "gui/kitedit.rs"]
mod kitedit;
#[path = "gui/modpages.rs"]
mod modpages;

enum BootMsg {
    Progress(f32, &'static str),
    Done(App),
}

struct BootApp {
    rx: std::sync::mpsc::Receiver<BootMsg>,
    pct: f32,
    msg: &'static str,
    app: Option<App>,
}

impl BootApp {
    fn start(root: PathBuf) -> Self {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let app = App::new_with_progress(root, |p, m| {
                let _ = tx.send(BootMsg::Progress(p, m));
            })
            .start_at();
            let _ = tx.send(BootMsg::Done(app));
        });
        Self { rx, pct: 0.05, msg: "Starting Pixbots modtools...", app: None }
    }
}

impl eframe::App for BootApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        if self.app.is_none() {
            while let Ok(m) = self.rx.try_recv() {
                match m {
                    BootMsg::Progress(p, s) => {
                        self.pct = p;
                        self.msg = s;
                    }
                    BootMsg::Done(a) => {
                        self.app = Some(a);
                        break;
                    }
                }
            }
        }
        if let Some(app) = self.app.as_mut() {
            app.ui(ui, frame);
            return;
        }
        ui.ctx().request_repaint();
        egui::CentralPanel::default().show(ui, |ui| {
            ui.centered_and_justified(|ui| {
                ui.vertical_centered(|ui| {
                    ui.heading("Starting Pixbots modtools...");
                    ui.add_space(12.0);
                    ui.add(egui::ProgressBar::new(self.pct).desired_width(340.0).text(self.msg));
                });
            });
        });
    }
}

/// Open the window on the game's folder.
pub fn run(root: PathBuf) -> Result<(), String> {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1100.0, 720.0]).with_title("Pixbots modtools"),
        ..Default::default()
    };
    eframe::run_native("Pixbots modtools", opts, Box::new(move |_cc| Ok(Box::new(BootApp::start(root))))).map_err(|e| e.to_string())
}

/// The convex outline of some points, anticlockwise (for drawing a part seen from one side).
fn hull(pts: &[egui::Pos2]) -> Vec<egui::Pos2> {
    let mut p: Vec<egui::Pos2> = pts.to_vec();
    p.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    p.dedup_by(|a, b| (a.x - b.x).abs() < 1e-3 && (a.y - b.y).abs() < 1e-3);
    if p.len() < 3 {
        return p;
    }
    let cross = |o: egui::Pos2, a: egui::Pos2, b: egui::Pos2| (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x);
    let mut lower: Vec<egui::Pos2> = Vec::new();
    for &q in &p {
        while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], q) <= 0.0 {
            lower.pop();
        }
        lower.push(q);
    }
    let mut upper: Vec<egui::Pos2> = Vec::new();
    for &q in p.iter().rev() {
        while upper.len() >= 2 && cross(upper[upper.len() - 2], upper[upper.len() - 1], q) <= 0.0 {
            upper.pop();
        }
        upper.push(q);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pages drawn once with no window, a weapon picked and a tile lifted on the Builds page.
    #[test]
    fn the_builds_and_kits_pages_draw() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut app = App::new(root.clone());
        let b = pixbots_build::load_build(&root.join("config/builds/starter.json").to_string_lossy()).unwrap();
        let (slot, at) =
            (b.parts.iter()).find_map(|p| p.tiles.iter().find(|t| t.tile_type == "Weapon Mount").map(|t| (p.slot, t.coord))).expect("the starter has a gun");
        app.slot = SLOTS.iter().position(|s| s.0 == slot).unwrap();
        app.editor = Some(Editor::new(b));
        (app.pick, app.lifting) = (Some(at), Some(at));
        egui::__run_test_ui(|ui| app.builds_ui(ui));
        app.kit_tier = pixbots_build::kit_tier::MAX_TIER;
        egui::__run_test_ui(|ui| app.kits_ui(ui));
    }

    #[test]
    fn a_ppm_is_read_and_a_cut_short_one_is_refused() {
        let mut b = b"P6\n2 1\n255\n".to_vec();
        b.extend_from_slice(&[1, 2, 3, 4, 5, 6]);
        let (w, h, d) = parse_ppm(&b).unwrap();
        assert_eq!((w, h, d), (2, 1, vec![1, 2, 3, 4, 5, 6]));
        assert!(parse_ppm(&b[..b.len() - 2]).is_err());
        assert!(parse_ppm(b"P5\n1 1\n255\n\0").is_err());
    }
}
