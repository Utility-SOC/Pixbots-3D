//! The host's window: a card per server, start and stop, and what they are saying.

use eframe::egui;
use pixbots_net::host::{self, Host, HostFile};
use pixbots_net::msg::{GameType, Settings};
use std::path::PathBuf;

const RARITY: [&str; 5] = ["Common", "Uncommon", "Rare", "Legendary", "Mythic"];
const PLAIN: [(&str, GameType); 4] = [("Free for all", GameType::Ffa), ("Two teams", GameType::Teams), ("Co-op waves (classic)", GameType::Coop), ("Carrier battle", GameType::Carrier)];

struct Card {
    settings: Settings,
    running: Option<u64>,
    said: String,
}

struct App {
    path: PathBuf,
    cards: Vec<Card>,
    host: Host,
    /// (slug, name) of every mode, the player's own included.
    modes: Vec<(String, String)>,
    said: String,
}

fn modes() -> Vec<(String, String)> {
    let built_in = pixbots_modes::all_metadata().into_iter().map(|m| (m.id.slug().to_string(), m.name.to_string()));
    built_in.chain(pixbots_build::custommode::all().into_iter().map(|(s, d)| (s, format!("{} (your own)", d.name)))).collect()
}

impl App {
    fn new(path: PathBuf) -> App {
        let (file, said) = if path.exists() {
            match crate::read_file(&path) {
                Ok(f) => (f, String::new()),
                Err(e) => (HostFile::default(), e),
            }
        } else {
            (HostFile { servers: vec![Settings { name: "Pixbots server 1".into(), port: 0, ..Default::default() }] }, String::new())
        };
        let cards = file.servers.into_iter().map(|settings| Card { settings, running: None, said: String::new() }).collect();
        App { path, cards, host: Host::new(Some(pixbots_net::DISCOVERY_PORT), crate::log), modes: modes(), said }
    }

    fn save(&mut self) {
        let file = HostFile { servers: self.cards.iter().map(|c| c.settings.clone()).collect() };
        self.said = std::fs::write(&self.path, host::write(&file)).map_or_else(|e| format!("{}: {e}", self.path.display()), |_| format!("Saved {}", self.path.display()));
    }

    fn draw(&mut self, ui: &mut egui::Ui) {
        ui.heading("Pixbots host");
        if !self.host.discoverable {
            ui.colored_label(egui::Color32::YELLOW, "Another program on this machine already answers the LAN browser (the game hosting, or a second host). Close it and reopen this, or players must join by address.");
        }
        ui.horizontal(|ui| {
            if ui.add_enabled(self.cards.len() < host::MAX_SERVERS, egui::Button::new("Add a server")).clicked() {
                let settings = Settings { name: format!("Pixbots server {}", self.cards.len() + 1), port: 0, ..Default::default() };
                self.cards.push(Card { settings, running: None, said: String::new() });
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
            ui.label(&self.said);
        });
        let mut remove = None;
        egui::ScrollArea::vertical().id_salt("cards").max_height((ui.available_height() - 180.0).max(120.0)).auto_shrink([false, true]).show(ui, |ui| {
            for (i, c) in self.cards.iter_mut().enumerate() {
                ui.group(|ui| {
                    ui.add_enabled_ui(c.running.is_none(), |ui| {
                        let s = &mut c.settings;
                        ui.horizontal(|ui| {
                            ui.label("Name");
                            ui.add(egui::TextEdit::singleline(&mut s.name).char_limit(32).desired_width(220.0));
                            let chosen = if s.mode.is_empty() { PLAIN.iter().find(|p| p.1 == s.game_type).map_or("", |p| p.0).to_string() } else { self.modes.iter().find(|m| m.0 == s.mode).map_or_else(|| s.mode.clone(), |m| m.1.clone()) };
                            egui::ComboBox::from_id_salt(("mode", i)).selected_text(chosen).width(220.0).show_ui(ui, |ui| {
                                for (label, t) in PLAIN {
                                    if ui.selectable_label(s.mode.is_empty() && s.game_type == t, label).clicked() {
                                        (s.mode, s.game_type) = (String::new(), t);
                                        s.rules.clear();
                                    }
                                }
                                for (slug, name) in &self.modes {
                                    if ui.selectable_label(s.mode == *slug, name).clicked() {
                                        s.mode = slug.clone();
                                        s.rules.clear();
                                    }
                                }
                            });
                        });
                        ui.horizontal(|ui| {
                            ui.label("Players");
                            ui.add(egui::DragValue::new(&mut s.max_players).range(2..=16));
                            ui.label("Start at");
                            ui.add(egui::DragValue::new(&mut s.min_players).range(1..=16));
                            ui.label("League");
                            egui::ComboBox::from_id_salt(("league", i)).selected_text(RARITY[s.league.min(4) as usize]).show_ui(ui, |ui| {
                                for (n, name) in RARITY.iter().enumerate() {
                                    ui.selectable_value(&mut s.league, n as u8, *name);
                                }
                            });
                            ui.label("Table");
                            egui::ComboBox::from_id_salt(("map", i)).selected_text(if s.map_type.is_empty() { "bare" } else { s.map_type.as_str() }).show_ui(ui, |ui| {
                                ui.selectable_value(&mut s.map_type, String::new(), "bare");
                                for m in pixbots_build::custommode::pixbots_map_ids() {
                                    ui.selectable_value(&mut s.map_type, m.to_string(), m);
                                }
                            });
                            ui.label("Port (0: automatic)");
                            ui.add(egui::DragValue::new(&mut s.port));
                        });
                    });
                    ui.horizontal(|ui| {
                        match c.running {
                            None => {
                                if ui.button("Start").clicked() {
                                    match self.host.start(c.settings.clone()) {
                                        Ok(id) => (c.running, c.said) = (Some(id), String::new()),
                                        Err(e) => c.said = e,
                                    }
                                }
                                if ui.button("Remove").clicked() {
                                    remove = Some(i);
                                }
                            }
                            Some(id) => {
                                if ui.button("Stop").clicked() {
                                    self.host.stop(id);
                                    c.running = None;
                                }
                                if let Some((port, s)) = self.host.status(id) {
                                    ui.label(format!("port {port}: {}/{} seated, {}{}", s.seated, s.info.max_players, if s.playing { "playing" } else { "waiting" }, s.last_winner.map_or(String::new(), |w| format!(", last winner {w}"))));
                                }
                            }
                        }
                        ui.colored_label(egui::Color32::RED, &c.said);
                    });
                });
            }
        });
        if let Some(i) = remove {
            self.cards.remove(i);
        }
        ui.separator();
        egui::ScrollArea::vertical().id_salt("log").stick_to_bottom(true).auto_shrink([false; 2]).show(ui, |ui| {
            if let Ok(log) = crate::LOG.lock() {
                for line in log.iter() {
                    ui.monospace(line);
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
    let options = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([900.0, 700.0]), ..Default::default() };
    eframe::run_native("Pixbots host", options, Box::new(|_| Ok(Box::new(App::new(path))))).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_draws_without_a_screen() {
        let mut app = App::new(PathBuf::from("/nonexistent/hosting.json"));
        egui::__run_test_ui(|ui| app.draw(ui));
    }
}
