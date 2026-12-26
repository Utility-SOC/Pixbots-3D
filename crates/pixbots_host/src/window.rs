//! The host's window: multi-server manager with in-depth configuration for game modes,
//! CPU players, mode rule knobs, network settings, and live logs.

use eframe::egui;
use pixbots_net::host::{self, Host, HostFile};
use pixbots_net::msg::{GameType, Settings};
use std::path::PathBuf;

const RARITY: [&str; 5] = ["Common", "Uncommon", "Rare", "Legendary", "Mythic"];
const PLAIN: [(&str, GameType, &str); 4] = [
    ("Free for all", GameType::Ffa, "Every bot for itself around the table."),
    ("Two teams", GameType::Teams, "Two sides face off; optionally enable friendly fire."),
    ("Co-op waves (classic)", GameType::Coop, "Players team up against escalating waves or Boss Run."),
    ("Carrier battle", GameType::Carrier, "Each side commands a Carrier and escorts."),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum ConfigTab {
    General,
    Players,
    Rules,
    Network,
}

struct Card {
    settings: Settings,
    running: Option<u64>,
    said: String,
}

struct App {
    path: PathBuf,
    cards: Vec<Card>,
    selected: usize,
    tab: ConfigTab,
    host: Host,
    /// (slug, name, description) of every mode, the player's own included.
    modes: Vec<(String, String, String)>,
    terrain_files: Vec<String>,
    log_filter: String,
    said: String,
}

fn modes() -> Vec<(String, String, String)> {
    let built_in = pixbots_modes::all_metadata().into_iter().map(|m| (m.id.slug().to_string(), m.name.to_string(), m.summary.to_string()));
    let custom = pixbots_build::custommode::all().into_iter().map(|(s, d)| (s, format!("{} (custom)", d.name), d.summary));
    built_in.chain(custom).collect()
}

fn terrain_files() -> Vec<String> {
    pixbots_build::modfs::list("config/terrain")
        .into_iter()
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .filter_map(|p| p.file_stem().map(|s| format!("file:{}", s.to_string_lossy())))
        .collect()
}

impl App {
    fn new(path: PathBuf) -> App {
        let (file, said) = if path.exists() {
            match crate::read_file(&path) {
                Ok(f) => (f, String::new()),
                Err(e) => (HostFile::default(), e),
            }
        } else {
            (
                HostFile { servers: vec![Settings { name: "Pixbots server 1".into(), port: 0, cpu_bots: 3, min_players: 1, ..Default::default() }] },
                String::new(),
            )
        };
        let cards = file.servers.into_iter().map(|settings| Card { settings, running: None, said: String::new() }).collect();
        App {
            path,
            cards,
            selected: 0,
            tab: ConfigTab::General,
            host: Host::new(Some(pixbots_net::DISCOVERY_PORT), crate::log),
            modes: modes(),
            terrain_files: terrain_files(),
            log_filter: String::new(),
            said,
        }
    }

    fn save(&mut self) {
        let file = HostFile { servers: self.cards.iter().map(|c| c.settings.clone()).collect() };
        self.said = std::fs::write(&self.path, host::write(&file))
            .map_or_else(|e| format!("{}: {e}", self.path.display()), |_| format!("Saved {}", self.path.display()));
    }

    fn reload(&mut self) {
        match crate::read_file(&self.path) {
            Ok(f) => {
                for c in &mut self.cards {
                    if let Some(id) = c.running.take() {
                        self.host.stop(id);
                    }
                }
                self.cards = f.servers.into_iter().map(|settings| Card { settings, running: None, said: String::new() }).collect();
                self.selected = 0;
                self.said = format!("Loaded {}", self.path.display());
            }
            Err(e) => self.said = e,
        }
    }

    fn mode_label(&self, s: &Settings) -> String {
        if s.mode.is_empty() {
            PLAIN.iter().find(|p| p.1 == s.game_type).map_or("Free for all", |p| p.0).to_string()
        } else {
            self.modes.iter().find(|m| m.0 == s.mode).map_or_else(|| s.mode.clone(), |m| m.1.clone())
        }
    }

    fn draw(&mut self, ui: &mut egui::Ui) {
        // Top toolbar
        ui.horizontal(|ui| {
            ui.heading("Pixbots Server Host");
            ui.separator();
            if self.host.discoverable {
                ui.colored_label(egui::Color32::from_rgb(110, 220, 140), format!("LAN Discovery: Active (UDP {})", pixbots_net::DISCOVERY_PORT));
            } else {
                ui.colored_label(egui::Color32::YELLOW, "LAN Discovery: Port occupied (address-only)");
            }
        });
        ui.horizontal(|ui| {
            if ui.add_enabled(self.cards.len() < host::MAX_SERVERS, egui::Button::new("+ Add server")).clicked() {
                let settings =
                    Settings { name: format!("Pixbots server {}", self.cards.len() + 1), port: 0, cpu_bots: 3, min_players: 1, ..Default::default() };
                self.cards.push(Card { settings, running: None, said: String::new() });
                self.selected = self.cards.len() - 1;
            }
            if ui.add_enabled(!self.cards.is_empty() && self.cards.len() < host::MAX_SERVERS, egui::Button::new("Clone selected")).clicked() {
                if let Some(cur) = self.cards.get(self.selected) {
                    let mut s = cur.settings.clone();
                    s.name = format!("{} copy", s.name);
                    s.port = 0;
                    self.cards.push(Card { settings: s, running: None, said: String::new() });
                    self.selected = self.cards.len() - 1;
                }
            }
            if ui.button("Start all").clicked() {
                for c in self.cards.iter_mut().filter(|c| c.running.is_none()) {
                    match self.host.start(c.settings.clone()) {
                        Ok(id) => (c.running, c.said) = (Some(id), String::new()),
                        Err(e) => c.said = e,
                    }
                }
            }
            if ui.button("Stop all").clicked() {
                for c in &mut self.cards {
                    if let Some(id) = c.running.take() {
                        self.host.stop(id);
                    }
                }
            }
            if ui.button("Save list").clicked() {
                self.save();
            }
            if self.path.exists() && ui.button("Reload").clicked() {
                self.reload();
            }
            ui.label(&self.said);
        });
        ui.separator();

        if self.selected >= self.cards.len() && !self.cards.is_empty() {
            self.selected = self.cards.len() - 1;
        }

        // Main split: left = server instances list, right = in-depth inspector
        let body_h = (ui.available_height() - 170.0).max(240.0);
        let mut remove_idx = None;
        ui.allocate_ui(egui::vec2(ui.available_width(), body_h), |ui| {
            ui.horizontal_top(|ui| {
                // Left column: server instances
                ui.vertical(|ui| {
                    ui.set_width(270.0);
                    ui.strong(format!("Servers ({}/{})", self.cards.len(), host::MAX_SERVERS));
                    egui::ScrollArea::vertical().id_salt("server_list").max_height(body_h - 24.0).show(ui, |ui| {
                        for i in 0..self.cards.len() {
                            let running_id = self.cards[i].running;
                            let name = self.cards[i].settings.name.clone();
                            let mode = self.mode_label(&self.cards[i].settings);
                            let cpu = self.cards[i].settings.cpu_bots;
                            let status_line = if let Some(id) = running_id {
                                if let Some((port, st)) = self.host.status(id) {
                                    format!(
                                        "LIVE :{port}  {}/{} (+{cpu} CPU)  {}",
                                        st.seated,
                                        st.info.max_players,
                                        if st.playing { "playing" } else { "waiting" }
                                    )
                                } else {
                                    "LIVE".to_string()
                                }
                            } else {
                                format!("STOPPED  (+{cpu} CPU)")
                            };
                            let selected = self.selected == i;
                            ui.group(|ui| {
                                let resp = ui.selectable_label(selected, format!("{name}\n{mode}\n{status_line}"));
                                if resp.clicked() {
                                    self.selected = i;
                                }
                            });
                        }
                    });
                });

                ui.separator();

                // Right column: selected server details & config
                ui.vertical(|ui| {
                    let Some(c) = self.cards.get_mut(self.selected) else {
                        ui.label("No server selected. Click '+ Add server' above.");
                        return;
                    };
                    let idx = self.selected;
                    // Action bar for selected server
                    ui.horizontal(|ui| {
                        match c.running {
                            None => {
                                if ui.button("Start server").clicked() {
                                    match self.host.start(c.settings.clone()) {
                                        Ok(id) => (c.running, c.said) = (Some(id), String::new()),
                                        Err(e) => c.said = e,
                                    }
                                }
                                if ui.button("Remove").clicked() {
                                    remove_idx = Some(idx);
                                }
                            }
                            Some(id) => {
                                if ui.button("Stop server").clicked() {
                                    self.host.stop(id);
                                    c.running = None;
                                }
                                if ui.button("Restart").clicked() {
                                    self.host.stop(id);
                                    match self.host.start(c.settings.clone()) {
                                        Ok(new_id) => (c.running, c.said) = (Some(new_id), String::new()),
                                        Err(e) => (c.running, c.said) = (None, e),
                                    }
                                }
                                if let Some((port, st)) = self.host.status(id) {
                                    ui.label(format!(
                                        "Port {port}  |  {}/{} seated  |  {}{}",
                                        st.seated,
                                        st.info.max_players,
                                        if st.playing { "Playing" } else { "Waiting" },
                                        st.last_winner.map_or(String::new(), |w| format!("  |  Last winner: seat {w}"))
                                    ));
                                }
                            }
                        }
                        if !c.said.is_empty() {
                            ui.colored_label(egui::Color32::RED, &c.said);
                        }
                    });

                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut self.tab, ConfigTab::General, "General & Mode");
                        ui.selectable_value(&mut self.tab, ConfigTab::Players, "Players & CPU");
                        ui.selectable_value(&mut self.tab, ConfigTab::Rules, "Mode Rules");
                        ui.selectable_value(&mut self.tab, ConfigTab::Network, "Network & Mods");
                    });
                    ui.separator();

                    let editable = c.running.is_none();
                    if !editable {
                        ui.small("Stop the server to edit its configuration.");
                    }
                    egui::ScrollArea::vertical().id_salt("inspector").max_height(body_h - 80.0).show(ui, |ui| {
                        ui.add_enabled_ui(editable, |ui| {
                            let s = &mut c.settings;
                            match self.tab {
                                ConfigTab::General => {
                                    egui::Grid::new(("gen", idx)).num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
                                        ui.label("Server Name");
                                        ui.add(egui::TextEdit::singleline(&mut s.name).char_limit(32).desired_width(260.0));
                                        ui.end_row();

                                        ui.label("Game Mode");
                                        let chosen = if s.mode.is_empty() {
                                            PLAIN.iter().find(|p| p.1 == s.game_type).map_or("", |p| p.0).to_string()
                                        } else {
                                            self.modes.iter().find(|m| m.0 == s.mode).map_or_else(|| s.mode.clone(), |m| m.1.clone())
                                        };
                                        egui::ComboBox::from_id_salt(("mode_sel", idx)).selected_text(chosen).width(260.0).show_ui(ui, |ui| {
                                            for (label, t, _) in PLAIN {
                                                if ui.selectable_label(s.mode.is_empty() && s.game_type == t, label).clicked() {
                                                    (s.mode, s.game_type) = (String::new(), t);
                                                    s.rules.clear();
                                                }
                                            }
                                            ui.separator();
                                            for (slug, name, _) in &self.modes {
                                                if ui.selectable_label(s.mode == *slug, name).clicked() {
                                                    s.mode = slug.clone();
                                                    s.rules.clear();
                                                }
                                            }
                                        });
                                        ui.end_row();

                                        let desc = if s.mode.is_empty() {
                                            PLAIN.iter().find(|p| p.1 == s.game_type).map_or("", |p| p.2).to_string()
                                        } else {
                                            self.modes.iter().find(|m| m.0 == s.mode).map_or_else(String::new, |m| m.2.clone())
                                        };
                                        if !desc.is_empty() {
                                            ui.label("");
                                            ui.small(desc);
                                            ui.end_row();
                                        }

                                        ui.label("Table / Map");
                                        egui::ComboBox::from_id_salt(("map_sel", idx))
                                            .selected_text(if s.map_type.is_empty() { "bare" } else { s.map_type.as_str() })
                                            .width(260.0)
                                            .show_ui(ui, |ui| {
                                                ui.selectable_value(&mut s.map_type, String::new(), "bare");
                                                for m in pixbots_build::custommode::pixbots_map_ids() {
                                                    ui.selectable_value(&mut s.map_type, m.to_string(), m);
                                                }
                                                if !self.terrain_files.is_empty() {
                                                    ui.separator();
                                                    for tf in &self.terrain_files {
                                                        ui.selectable_value(&mut s.map_type, tf.clone(), tf.as_str());
                                                    }
                                                }
                                            });
                                        ui.end_row();

                                        ui.label("League (Part Rarity)");
                                        egui::ComboBox::from_id_salt(("league_sel", idx)).selected_text(RARITY[s.league.min(4) as usize]).show_ui(ui, |ui| {
                                            for (n, name) in RARITY.iter().enumerate() {
                                                ui.selectable_value(&mut s.league, n as u8, *name);
                                            }
                                        });
                                        ui.end_row();

                                        ui.label("Tile Rarity Cap");
                                        let cap_label = s.tile_cap.map_or("No cap", |c| RARITY[c.min(4) as usize]);
                                        egui::ComboBox::from_id_salt(("tile_cap_sel", idx)).selected_text(cap_label).show_ui(ui, |ui| {
                                            ui.selectable_value(&mut s.tile_cap, None, "No cap");
                                            for (n, name) in RARITY.iter().enumerate() {
                                                ui.selectable_value(&mut s.tile_cap, Some(n as u8), *name);
                                            }
                                        });
                                        ui.end_row();

                                        ui.label("Displacement Budget (0 = league)");
                                        ui.add(egui::DragValue::new(&mut s.budget).range(0..=50_000).speed(10));
                                        ui.end_row();
                                    });
                                }
                                ConfigTab::Players => {
                                    egui::Grid::new(("ply", idx)).num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
                                        ui.label("Max Human Players");
                                        ui.add(egui::DragValue::new(&mut s.max_players).range(2..=16));
                                        ui.end_row();

                                        ui.label("Min Players to Start");
                                        ui.add(egui::DragValue::new(&mut s.min_players).range(1..=16));
                                        ui.end_row();

                                        ui.label("CPU Bots (plain modes)");
                                        ui.add(egui::DragValue::new(&mut s.cpu_bots).range(0..=15));
                                        ui.end_row();

                                        ui.label("Match Time Limit (seconds, 0 = none)");
                                        ui.add(egui::DragValue::new(&mut s.time_limit).range(0..=3600).speed(5));
                                        ui.end_row();

                                        if s.mode.is_empty() && s.game_type == GameType::Teams {
                                            ui.label("Friendly Fire");
                                            ui.checkbox(&mut s.friendly_fire, "Teammates can damage each other");
                                            ui.end_row();
                                        }
                                        if s.mode.is_empty() && s.game_type == GameType::Coop {
                                            ui.label("Co-op Boss Run");
                                            ui.checkbox(&mut s.boss_run, "Bosses and carriers");
                                            ui.end_row();
                                            ui.label("Major Tom");
                                            ui.checkbox(&mut s.major_tom, "Allow Major Tom to visit the table");
                                            ui.end_row();
                                        }
                                    });
                                    if !s.mode.is_empty() {
                                        ui.add_space(6.0);
                                        ui.small("Note: Game modes in pixbots_modes automatically fill remaining seats with CPU bots.");
                                    }
                                }
                                ConfigTab::Rules => {
                                    if s.mode.is_empty() {
                                        ui.label("Plain modes use the settings on the General and Players tabs.");
                                    } else if s.mode.starts_with(pixbots_build::custommode::PREFIX) {
                                        ui.label("Custom modes load their rules from config/modes/custom/.");
                                    } else {
                                        let knobs = pixbots_build::moderules::knobs(&s.mode);
                                        if knobs.is_empty() {
                                            ui.label("No tunable rule knobs for this mode.");
                                        } else {
                                            if ui.button("Reset rules to defaults").clicked() {
                                                s.rules.clear();
                                            }
                                            ui.add_space(6.0);
                                            egui::Grid::new(("rules", idx)).num_columns(3).spacing([12.0, 6.0]).show(ui, |ui| {
                                                for k in knobs {
                                                    let mut val = s.rules.get(k.key).copied().unwrap_or(k.default);
                                                    ui.label(k.label);
                                                    if ui.add(egui::DragValue::new(&mut val).range(k.min..=k.max)).changed() {
                                                        if val == k.default {
                                                            s.rules.remove(k.key);
                                                        } else {
                                                            s.rules.insert(k.key.to_string(), val);
                                                        }
                                                    }
                                                    ui.small(format!("default {}", k.default));
                                                    ui.end_row();
                                                }
                                            });
                                        }
                                    }
                                }
                                ConfigTab::Network => {
                                    egui::Grid::new(("net", idx)).num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
                                        ui.label("Port (0 = automatic)");
                                        ui.add(egui::DragValue::new(&mut s.port));
                                        ui.end_row();

                                        ui.label("Lobby Server (host:port)");
                                        let mut lobby = s.lobby.clone().unwrap_or_default();
                                        if ui.add(egui::TextEdit::singleline(&mut lobby).desired_width(240.0)).changed() {
                                            s.lobby = (!lobby.trim().is_empty()).then(|| lobby.trim().to_string());
                                        }
                                        ui.end_row();

                                        ui.label("Story-only Mods");
                                        ui.checkbox(&mut s.allow_story_mods, "Allow clients with story-only mods");
                                        ui.end_row();

                                        ui.label("Visual Mods");
                                        ui.checkbox(&mut s.allow_visual_mods, "Allow clients with visual mods");
                                        ui.end_row();
                                    });
                                }
                            }
                        });
                    });
                });
            });
        });

        if let Some(i) = remove_idx {
            self.cards.remove(i);
            if self.selected >= self.cards.len() && !self.cards.is_empty() {
                self.selected = self.cards.len() - 1;
            }
        }

        ui.separator();
        ui.horizontal(|ui| {
            ui.strong("Server Log");
            ui.label("Filter:");
            ui.add(egui::TextEdit::singleline(&mut self.log_filter).desired_width(180.0));
            if ui.button("Clear").clicked() {
                if let Ok(mut log) = crate::LOG.lock() {
                    log.clear();
                }
            }
        });
        egui::ScrollArea::vertical().id_salt("log").stick_to_bottom(true).auto_shrink([false; 2]).show(ui, |ui| {
            if let Ok(log) = crate::LOG.lock() {
                let f = self.log_filter.to_ascii_lowercase();
                for line in log.iter() {
                    if f.is_empty() || line.to_ascii_lowercase().contains(&f) {
                        ui.monospace(line);
                    }
                }
            }
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
        egui::CentralPanel::default().show_inside(ui, |ui| self.draw(ui));
    }
}

pub fn run(path: PathBuf) -> Result<(), String> {
    let options = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([1020.0, 740.0]), ..Default::default() };
    eframe::run_native("Pixbots host", options, Box::new(|_| Ok(Box::new(App::new(path))))).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_draws_all_tabs_without_a_screen() {
        let mut app = App::new(PathBuf::from("/nonexistent/hosting.json"));
        for tab in [ConfigTab::General, ConfigTab::Players, ConfigTab::Rules, ConfigTab::Network] {
            app.tab = tab;
            egui::__run_test_ui(|ui| app.draw(ui));
        }
    }
}
