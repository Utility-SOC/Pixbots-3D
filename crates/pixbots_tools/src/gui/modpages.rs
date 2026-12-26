//! The pages for the game modes' rules, translations and brought music. Each saves into the game's own `config/` or into a mod.

use eframe::egui;
use pixbots_build::custommode::{self, Action, Machine, Place, Sides, Skill, TimeUp, When};
use pixbots_build::{lang, moderules};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;

#[derive(Default)]
pub struct Pages {
    /// The mod being edited ("" = the game's own config).
    into: String,
    said: String,
    // game modes
    own: bool,
    file: String,
    def: Option<custommode::Def>,
    trying: Option<Receiver<String>>,
    mode: usize,
    rules: Option<(String, moderules::Rules)>,
    // language
    code: String,
    table: Option<(String, lang::Table)>,
    filter: String,
    new_line: String,
    // sound
    tools: Option<crate::sound::Prereqs>,
    recording: String,
    mood: usize,
    working: Option<Receiver<Result<String, String>>>,
}

const MOODS: [&str; 3] = ["garage", "combat", "boss"];

fn title(slug: &str) -> String {
    slug.split('_').map(|w| w[..1].to_uppercase() + &w[1..]).collect::<Vec<_>>().join(" ")
}

impl Pages {
    /// Where this page's files go.
    fn base(&self, root: &Path) -> PathBuf {
        if self.into.is_empty() {
            root.to_path_buf()
        } else {
            root.join("mods").join(&self.into)
        }
    }

    /// The "save into" row; true when the choice changed.
    fn target(&mut self, root: &Path, ui: &mut egui::Ui) -> bool {
        let was = self.into.clone();
        ui.horizontal(|ui| {
            ui.label("Save into");
            let shown = if self.into.is_empty() { "the game's config" } else { self.into.as_str() };
            egui::ComboBox::from_id_salt("into").selected_text(shown).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.into, String::new(), "the game's config");
                for (dir, _) in pixbots_build::modfs::discover(&root.join("mods")) {
                    let name = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    ui.selectable_value(&mut self.into, name.clone(), name);
                }
            });
            ui.label("(make a mod on the Mods page)");
        });
        was != self.into
    }

    fn write(&mut self, path: &Path, text: &str) {
        let made = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(path, text));
        self.said = match made {
            Ok(()) => format!("Saved {}", path.display()),
            Err(e) => format!("{}: {e}", path.display()),
        };
    }

    pub fn modes_ui(&mut self, root: &Path, ui: &mut egui::Ui) {
        ui.heading("Game modes");
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.own, false, "Change a built-in mode");
            ui.selectable_value(&mut self.own, true, "Make your own");
        });
        if self.own {
            self.own_ui(root, ui);
            return;
        }
        ui.label("The numbers each multiplayer mode is played by. A rules file holds numbers only, each inside the range shown here: it cannot run anything, and the game ignores a file that breaks the rules. When you host, your rules are sent to everyone who joins.");
        let mut changed = self.target(root, ui);
        egui::ComboBox::from_label("mode").selected_text(title(moderules::MODES[self.mode])).show_ui(ui, |ui| {
            for (i, m) in moderules::MODES.iter().enumerate() {
                changed |= ui.selectable_value(&mut self.mode, i, title(m)).changed();
            }
        });
        let slug = moderules::MODES[self.mode];
        let path = self.base(root).join(format!("config/modes/{slug}.json"));
        if changed || self.rules.as_ref().is_none_or(|r| r.0 != slug) {
            self.said.clear();
            let rules = match std::fs::read_to_string(&path) {
                Ok(t) => moderules::parse(slug, &t).unwrap_or_else(|e| {
                    self.said = format!("{}: {e} (showing the built-in rules)", path.display());
                    moderules::Rules::defaults(slug)
                }),
                Err(_) => moderules::Rules::defaults(slug),
            };
            self.rules = Some((slug.to_string(), rules));
        }
        let Some((_, rules)) = self.rules.as_ref() else { return };
        let mut values = rules.values().clone();
        egui::Grid::new("knobs").striped(true).show(ui, |ui| {
            for k in moderules::knobs(slug) {
                ui.label(k.label);
                let v = values.entry(k.key.to_string()).or_insert(k.default);
                ui.add(egui::DragValue::new(v).range(k.min..=k.max));
                ui.weak(format!("{} to {}, built in {}", k.min, k.max, k.default));
                ui.end_row();
            }
        });
        match moderules::Rules::with(slug, &values) {
            Ok(r) => self.rules = Some((slug.to_string(), r)),
            Err(e) => self.said = e,
        }
        ui.horizontal(|ui| {
            if ui.button("Save").clicked() {
                if let Some((_, r)) = &self.rules {
                    let text = moderules::write(slug, r);
                    self.write(&path, &text);
                }
            }
            if ui.button("Back to built-in").on_hover_text("Shows the built-in numbers; Save to keep them.").clicked() {
                self.rules = Some((slug.to_string(), moderules::Rules::defaults(slug)));
            }
        });
        ui.label(&self.said);
    }

    fn own_ui(&mut self, root: &Path, ui: &mut egui::Ui) {
        ui.label("A mode is a table, one side or two, and a list of \"when this happens, do that\". It is data only: the game refuses a file with anything else in it. It appears under Game Modes in the multiplayer menu, and the host program lists it too. Players who join you are sent it.");
        self.target(root, ui);
        let folder = self.base(root).join(custommode::FOLDER);
        ui.horizontal(|ui| {
            let mut open = None;
            egui::ComboBox::from_id_salt("open_mode").selected_text("Open...").show_ui(ui, |ui| {
                let mut names: Vec<String> = std::fs::read_dir(&folder)
                    .into_iter()
                    .flatten()
                    .flatten()
                    .filter_map(|e| e.file_name().to_string_lossy().strip_suffix(".json").map(str::to_string))
                    .collect();
                names.sort();
                for n in names {
                    if ui.selectable_label(n == self.file, &n).clicked() {
                        open = Some(n);
                    }
                }
            });
            if let Some(n) = open {
                let path = folder.join(format!("{n}.json"));
                match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| custommode::parse(&t)) {
                    Ok(d) => (self.def, self.file, self.said) = (Some(d), n, String::new()),
                    Err(e) => self.said = format!("{}: {e}", path.display()),
                }
            }
            egui::ComboBox::from_id_salt("new_mode").selected_text("New from...").show_ui(ui, |ui| {
                for (label, d) in custommode::templates() {
                    if ui.selectable_label(false, label).clicked() {
                        (self.def, self.file, self.said) = (Some(d), "my_mode".into(), String::new());
                    }
                }
            });
            ui.label("File name (small letters, numbers, _)");
            ui.add(egui::TextEdit::singleline(&mut self.file).char_limit(32).desired_width(160.0));
        });
        let Some(mut def) = self.def.take() else {
            ui.label("Start from one of the four patterns under \"New from\", or open one of yours.");
            ui.label(&self.said);
            return;
        };
        edit_def(ui, &mut def);
        let problem = def.check().err();
        if let Some(p) = &problem {
            ui.colored_label(egui::Color32::RED, p);
        }
        ui.horizontal(|ui| {
            if ui.add_enabled(problem.is_none() && custommode::good_slug(&self.file), egui::Button::new("Save")).clicked() {
                self.write(&folder.join(format!("{}.json", self.file)), &custommode::write(&def));
            }
            if let Some(rx) = &self.trying {
                match rx.try_recv() {
                    Ok(done) => (self.said, self.trying) = (done, None),
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => self.trying = None,
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        ui.spinner();
                        ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
                    }
                }
            } else if ui
                .add_enabled(problem.is_none(), egui::Button::new("Try it with bots only"))
                .on_hover_text("Plays the whole match unseen and says how it ended.")
                .clicked()
            {
                let (tx, rx) = std::sync::mpsc::channel();
                let text = custommode::write(&def);
                std::thread::spawn(move || {
                    let _ = tx.send(try_out(&text));
                });
                self.trying = Some(rx);
                self.said = "Playing...".into();
            }
        });
        ui.label(&self.said);
        self.def = Some(def);
    }

    pub fn language_ui(&mut self, root: &Path, ui: &mut egui::Ui) {
        ui.heading("Language");
        ui.label("The game's English text on the left, yours on the right; an empty box stays English. Numbers are written #. Play with `pixbots --lang-collect` to have every untranslated line you come across added to lang_missing.txt. The game draws Latin, Cyrillic, Greek, Hebrew, Arabic, Thai, Chinese, Japanese, Korean and other scripts set letter by letter; Indic, Khmer, Myanmar and Tibetan scripts are not supported.");
        let mut changed = self.target(root, ui);
        ui.horizontal(|ui| {
            ui.label("Language code (de, fr, pt_br)");
            ui.add(egui::TextEdit::singleline(&mut self.code).desired_width(80.0));
            changed |= ui.button("Open").clicked();
        });
        if !lang::good_code(&self.code) || self.code == "en" {
            ui.label("Type a code and press Open.");
            return;
        }
        let path = self.base(root).join(format!("config/lang/{}.json", self.code));
        if changed {
            let read = |p: PathBuf| std::fs::read_to_string(p).ok().and_then(|t| lang::parse(&t).ok());
            let mut table = read(path.clone()).unwrap_or_else(|| lang::Table { name: self.code.clone(), ..Default::default() });
            // every line the game is known to show, ready to fill in
            for k in read(root.join("config/lang/template.json")).map(|t| t.strings).unwrap_or_default().into_keys() {
                table.strings.entry(k).or_default();
            }
            self.table = Some((self.code.clone(), table));
            self.said.clear();
        }
        let Some((code, mut table)) = self.table.take() else { return };
        if code != self.code {
            self.table = Some((code, table));
            ui.label("Press Open.");
            return;
        }
        let done = table.strings.values().filter(|v| !v.is_empty()).count();
        ui.horizontal(|ui| {
            ui.label("Its own name");
            ui.text_edit_singleline(&mut table.name);
            ui.label(format!("{done} of {} translated", table.strings.len()));
        });
        ui.horizontal(|ui| {
            ui.label("Find");
            ui.text_edit_singleline(&mut self.filter);
            ui.separator();
            ui.text_edit_singleline(&mut self.new_line);
            if ui.button("Add line").clicked() && !self.new_line.trim().is_empty() {
                table.strings.entry(lang::pattern(&self.new_line.trim().to_uppercase()).0).or_default();
                self.new_line.clear();
            }
            if ui.button("Add collected lines").clicked() {
                let found = std::fs::read_to_string(root.join("lang_missing.txt")).unwrap_or_default();
                let before = table.strings.len();
                for l in found.lines().filter(|l| !l.is_empty() && l.chars().count() <= lang::MAX_CHARS) {
                    table.strings.entry(l.to_string()).or_default();
                }
                self.said = format!("{} new line(s)", table.strings.len() - before);
            }
            if ui.button("Save").clicked() {
                let mut kept = table.clone();
                kept.strings.retain(|_, v| !v.is_empty());
                let text = lang::write(&kept);
                match lang::parse(&text) {
                    Ok(_) => self.write(&path, &text),
                    Err(e) => self.said = e,
                }
            }
        });
        ui.label(&self.said);
        let find = self.filter.to_uppercase();
        let keys: Vec<String> = table.strings.keys().filter(|k| find.is_empty() || k.contains(&find)).cloned().collect();
        egui::ScrollArea::vertical().auto_shrink([false; 2]).show_rows(ui, 22.0, keys.len(), |ui, rows| {
            for k in &keys[rows] {
                ui.horizontal(|ui| {
                    ui.add_sized([380.0, 20.0], egui::Label::new(k).truncate());
                    if let Some(v) = table.strings.get_mut(k) {
                        ui.add(egui::TextEdit::singleline(v).desired_width(380.0));
                        if !v.chars().all(lang::drawable) {
                            ui.colored_label(egui::Color32::RED, "has letters the game cannot draw");
                        } else if !v.is_empty() && lang::slots(v) != lang::slots(k) {
                            ui.colored_label(egui::Color32::YELLOW, "the # count differs");
                        }
                    }
                });
            }
        });
        self.table = Some((code, table));
    }

    pub fn sound_ui(&mut self, root: &Path, ui: &mut egui::Ui) {
        ui.heading("Sound import");
        let tools = self.tools.get_or_insert_with(crate::sound::prereqs).clone();
        if !tools.ready() {
            ui.label("This page turns a recording into music the game plays. It needs two free tools that are not shipped with the game. Install them, then press Check again.");
            for ((name, url, how), found) in crate::sound::HOW_TO.iter().zip([tools.ffmpeg.is_some(), tools.basic_pitch.is_some()]) {
                ui.separator();
                ui.strong(format!("{name}: {}", if found { "found" } else { "not found" }));
                ui.hyperlink(*url);
                ui.label(*how);
            }
            ui.separator();
            if ui.button("Check again").on_hover_text("If you have just installed them, you may need to close and reopen the modtools.").clicked() {
                self.tools = None;
            }
            return;
        }
        ui.label("The notes of a recording are written down, and instruments (low, middle and high) are made after how it sounds, so it takes after the original loosely; a clear tune with few instruments comes through best. Delete the .instruments.json to hear it on the game's own instruments, or change its numbers on the Files page. Use only music you have the right to use.");
        self.target(root, ui);
        ui.horizontal(|ui| {
            ui.label("Recording (type the path, or drop a file on the window)");
            ui.add(egui::TextEdit::singleline(&mut self.recording).desired_width(420.0));
        });
        if let Some(p) = ui.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf())).filter(|p| !p.as_os_str().is_empty()) {
            self.recording = p.display().to_string();
        }
        egui::ComboBox::from_label("plays during").selected_text(MOODS[self.mood]).show_ui(ui, |ui| {
            for (i, m) in MOODS.iter().enumerate() {
                ui.selectable_value(&mut self.mood, i, *m);
            }
        });
        let out = self.base(root).join(format!("config/music/{}.mid", MOODS[self.mood]));
        if let Some(rx) = &self.working {
            match rx.try_recv() {
                Ok(done) => {
                    self.said = done.unwrap_or_else(|e| e);
                    self.working = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.working = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ui.spinner();
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
                }
            }
        } else {
            ui.horizontal(|ui| {
                if ui.button("Convert").clicked() && !self.recording.trim().is_empty() {
                    let (tx, rx) = std::sync::mpsc::channel();
                    let (input, out) = (PathBuf::from(self.recording.trim()), out.clone());
                    std::thread::spawn(move || {
                        let _ = tx.send(crate::sound::convert(&tools, &input, &out));
                    });
                    self.said = "Working (the first run can take a minute)...".into();
                    self.working = Some(rx);
                }
                if out.exists() && ui.button("Remove this music").on_hover_text("The game goes back to composing its own.").clicked() {
                    let _ = std::fs::remove_file(out.with_extension("instruments.json"));
                    self.said = std::fs::remove_file(&out).map(|_| format!("Removed {}", out.display())).unwrap_or_else(|e| e.to_string());
                }
            });
        }
        ui.label(&self.said);
    }
}

/// A whole match with bots in every seat, and how it went.
pub fn try_out(text: &str) -> String {
    let (plugin, rules) = match pixbots_modes::plugin_for("custom:try", text, &Default::default()) {
        Ok(x) => x,
        Err(e) => return e,
    };
    let seats = pixbots_modes::cpu_bots::solo_seats_for(plugin.as_ref(), None, pixbots_modes::BotSkill::Normal);
    let mut run = pixbots_modes::runner::ModeRunner::with_rules(plugin, seats, 11, rules);
    let mut ticks = 0;
    while run.outcome.is_none() && ticks < 3602 * pixbots_sim::TICK_HZ {
        run.step_solo_autopilot();
        ticks += 1;
    }
    let seconds = ticks / pixbots_sim::TICK_HZ;
    match &run.outcome {
        Some(o) => format!("Ended after {}:{:02}: {}", seconds / 60, seconds % 60, o.reason),
        None => "It did not end within an hour.".into(),
    }
}

fn pick<T: PartialEq + Copy>(ui: &mut egui::Ui, id: &str, value: &mut T, all: &[(T, &str)]) {
    let shown = all.iter().find(|a| a.0 == *value).map_or("", |a| a.1);
    egui::ComboBox::from_id_salt(id).selected_text(shown).show_ui(ui, |ui| {
        for (v, name) in all {
            ui.selectable_value(value, *v, *name);
        }
    });
}

fn number<T: egui::emath::Numeric>(ui: &mut egui::Ui, label: &str, v: &mut T, range: std::ops::RangeInclusive<T>) {
    ui.label(label);
    ui.add(egui::DragValue::new(v).range(range));
}

const PLACES: [(Place, &str); 6] = [
    (Place::Edges, "round the edges"),
    (Place::North, "north"),
    (Place::South, "south"),
    (Place::East, "east"),
    (Place::West, "west"),
    (Place::Centre, "centre"),
];

fn when_kind(w: &When) -> usize {
    match w {
        When::Start => 0,
        When::AtSecond(_) => 1,
        When::EverySeconds(_) => 2,
        When::SideCleared(_) => 3,
        When::Kills { .. } => 4,
        When::ZoneHeld { .. } => 5,
    }
}

const WHENS: [(&str, When); 6] = [
    ("the match starts", When::Start),
    ("at second", When::AtSecond(60)),
    ("every so many seconds", When::EverySeconds(30)),
    ("a side is wiped out", When::SideCleared(1)),
    ("a side has downed", When::Kills { side: 0, count: 10 }),
    ("a side has held the ring", When::ZoneHeld { side: 0, seconds: 30 }),
];

fn action_kind(a: &Action) -> usize {
    match a {
        Action::Spawn { .. } => 0,
        Action::Vehicle { .. } => 1,
        Action::Say(_) => 2,
        Action::NextZone => 3,
        Action::Win(_) => 4,
    }
}

fn actions() -> [(&'static str, Action); 5] {
    [
        ("bring in bots", Action::Spawn { side: 1, count: 3, skill: Skill::Normal, place: Place::Edges }),
        ("bring in a vehicle", Action::Vehicle { side: 1, kind: Machine::Tank, place: Place::North }),
        ("say", Action::Say("LOOK OUT".into())),
        ("move the ring", Action::NextZone),
        ("a side wins", Action::Win(0)),
    ]
}

fn edit_def(ui: &mut egui::Ui, def: &mut custommode::Def) {
    let side_names: [(u8, &str); 2] = match def.sides {
        Sides::Coop => [(0, "the players"), (1, "the table")],
        Sides::Teams => [(0, "blue"), (1, "red")],
    };
    ui.horizontal(|ui| {
        ui.label("Name");
        ui.add(egui::TextEdit::singleline(&mut def.name).char_limit(32).desired_width(200.0));
        ui.label("One line about it");
        ui.add(egui::TextEdit::singleline(&mut def.summary).char_limit(120).desired_width(360.0));
    });
    ui.horizontal(|ui| {
        pick(ui, "sides", &mut def.sides, &[(Sides::Coop, "players together"), (Sides::Teams, "two sides")]);
        number(ui, "seats", &mut def.seats, 1..=8);
        ui.label("table");
        egui::ComboBox::from_id_salt("map").selected_text(if def.map.is_empty() { "bare" } else { def.map.as_str() }).show_ui(ui, |ui| {
            ui.selectable_value(&mut def.map, String::new(), "bare");
            for m in custommode::pixbots_map_ids() {
                ui.selectable_value(&mut def.map, m.to_string(), m);
            }
        });
        ui.checkbox(&mut def.big_table, "double table");
        ui.checkbox(&mut def.cover, "cover");
        ui.checkbox(&mut def.classes, "classes and shop");
    });
    ui.horizontal(|ui| {
        number(ui, "seconds to come back (0: never)", &mut def.respawn_seconds, 0..=60);
        number(ui, "shared lives (0: no limit)", &mut def.lives, 0..=100);
        number(ui, "match seconds", &mut def.time_limit_seconds, 30..=3600);
        ui.label("when time is up");
        pick(
            ui,
            "time_up",
            &mut def.on_time_up,
            &[(TimeUp::Draw, "a draw"), (TimeUp::Players, side_names[0].1), (TimeUp::Others, side_names[1].1), (TimeUp::MostKills, "most downed wins")],
        );
    });
    egui::CollapsingHeader::new("Gold, prices and cooldowns").show(ui, |ui| {
        for k in moderules::common_knobs() {
            let mut v = def.rules.get(k.key).copied().unwrap_or(k.default);
            ui.horizontal(|ui| number(ui, k.label, &mut v, k.min..=k.max));
            if v == k.default {
                def.rules.remove(k.key);
            } else {
                def.rules.insert(k.key.to_string(), v);
            }
        }
    });
    ui.separator();
    ui.strong("Capture rings (x and z: percent from the middle to the edge)");
    let mut gone = None;
    for (i, z) in def.zones.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            number(ui, "x", &mut z.x, -90..=90);
            number(ui, "z", &mut z.z, -90..=90);
            number(ui, "radius", &mut z.radius, 10..=80);
            if ui.button("remove").clicked() {
                gone = Some(i);
            }
        });
    }
    if let Some(i) = gone {
        def.zones.remove(i);
    }
    if def.zones.len() < custommode::MAX_ZONES && ui.button("Add a ring").clicked() {
        def.zones.push(custommode::Zone { x: 0, z: 0, radius: 36 });
    }
    ui.separator();
    ui.strong("When this happens, do that");
    let mut gone = None;
    for (i, t) in def.triggers.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.label("When");
                    let mut kind = when_kind(&t.when);
                    pick(ui, "when", &mut kind, &std::array::from_fn::<_, 6, _>(|k| (k, WHENS[k].0)));
                    if kind != when_kind(&t.when) {
                        t.when = WHENS[kind].1;
                    }
                    match &mut t.when {
                        When::Start => {}
                        When::AtSecond(s) => number(ui, "", s, 0..=3600),
                        When::EverySeconds(s) => number(ui, "", s, 5..=3600),
                        When::SideCleared(s) => pick(ui, "side", s, &side_names),
                        When::Kills { side, count } => {
                            pick(ui, "side", side, &side_names);
                            number(ui, "bots", count, 1..=1000);
                        }
                        When::ZoneHeld { side, seconds } => {
                            pick(ui, "side", side, &side_names);
                            number(ui, "seconds", seconds, 1..=3600);
                        }
                    }
                    number(ui, "times (0: every time)", &mut t.times, 0..=1000);
                    if ui.button("remove").clicked() {
                        gone = Some(i);
                    }
                });
                let mut drop = None;
                for (j, a) in t.then.iter_mut().enumerate() {
                    ui.push_id(j, |ui| {
                        ui.horizontal(|ui| {
                            ui.label("then");
                            let mut kind = action_kind(a);
                            pick(ui, "what", &mut kind, &std::array::from_fn::<_, 5, _>(|k| (k, actions()[k].0)));
                            if kind != action_kind(a) {
                                *a = actions()[kind].1.clone();
                            }
                            match a {
                                Action::Spawn { side, count, skill, place } => {
                                    number(ui, "", count, 1..=custommode::MAX_SPAWN);
                                    pick(
                                        ui,
                                        "skill",
                                        skill,
                                        &[(Skill::Novice, "novice"), (Skill::Normal, "normal"), (Skill::Hard, "hard"), (Skill::Ace, "ace")],
                                    );
                                    ui.label("for");
                                    pick(ui, "side", side, &side_names);
                                    pick(ui, "place", place, &PLACES);
                                }
                                Action::Vehicle { side, kind, place } => {
                                    pick(ui, "kind", kind, &[(Machine::Tank, "tank"), (Machine::Helicopter, "helicopter"), (Machine::Bomber, "bomber")]);
                                    ui.label("for");
                                    pick(ui, "side", side, &side_names);
                                    pick(ui, "place", place, &PLACES);
                                }
                                Action::Say(text) => {
                                    ui.add(egui::TextEdit::singleline(text).char_limit(80).desired_width(360.0));
                                }
                                Action::NextZone => {}
                                Action::Win(side) => pick(ui, "side", side, &side_names),
                            }
                            if ui.button("x").clicked() {
                                drop = Some(j);
                            }
                        });
                    });
                }
                if let Some(j) = drop {
                    t.then.remove(j);
                }
                if t.then.len() < custommode::MAX_ACTIONS && ui.button("and also").clicked() {
                    t.then.push(actions()[2].1.clone());
                }
            });
        });
    }
    if let Some(i) = gone {
        def.triggers.remove(i);
    }
    if def.triggers.len() < custommode::MAX_TRIGGERS && ui.button("Add a rule").clicked() {
        def.triggers.push(custommode::Trigger { when: When::AtSecond(60), times: 1, then: vec![actions()[0].1.clone()] });
    }
    ui.separator();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every page drawn once with no window: nothing panics, and the sound page with no tools asks for them.
    #[test]
    fn the_pages_draw() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut p = Pages { code: "de".into(), tools: Some(Default::default()), ..Default::default() };
        for mode in 0..moderules::MODES.len() {
            p.mode = mode;
            p.rules = None;
            egui::__run_test_ui(|ui| p.modes_ui(&root, ui));
        }
        p.own = true;
        for (_, def) in custommode::templates() {
            p.def = Some(def);
            egui::__run_test_ui(|ui| p.modes_ui(&root, ui));
        }
        assert!(try_out(&custommode::write(&custommode::templates()[3].1)).starts_with("Ended after"));
        p.own = false;
        p.table = Some(("de".into(), lang::Table { name: "Deutsch".into(), strings: [("BACK".to_string(), "ZURÜCK".to_string())].into() }));
        egui::__run_test_ui(|ui| p.language_ui(&root, ui));
        egui::__run_test_ui(|ui| p.sound_ui(&root, ui));
        p.tools = Some(crate::sound::Prereqs { ffmpeg: Some("/x".into()), basic_pitch: Some("/y".into()) });
        egui::__run_test_ui(|ui| p.sound_ui(&root, ui));
    }
}
