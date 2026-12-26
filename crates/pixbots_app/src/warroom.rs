//! The War Room: what the director has learned about you, and the controls over it. Behind `--learn` (the default game keeps its random waves).
//! Open it from the garage with `V`. It shows the threat board (which squads have worked against you, with how sure the director is), the doctrines
//! (AI profiles you can swap, export and import), and the pressure forecast (what it believes about your style and how to ease it).
//!
//! Everything here is local: `learned.json` and the doctrine files stay on this machine. The "makers collect telemetry" line is story, not a feature.
//! There is no clipboard in the window layer, so doctrines export to and import from files in `<data>/doctrines/`.

use pixbots_director::{style_name, Director, Evidence, TemplateInfo, WaveContext, WavePlan, WaveTelemetry, TACTICS};
use std::path::{Path, PathBuf};
use winit::keyboard::KeyCode;

pub const TABS: [&str; 3] = ["THREAT BOARD", "DOCTRINES", "PRESSURE"];

/// What the HUD draws for the open War Room.
#[derive(Clone, Debug, Default)]
pub struct WarRoomHud {
    pub tab: usize,
    /// (text, tone, selected): tone 0 normal, 1 good, 2 warning, 3 dim.
    pub rows: Vec<(String, u8, bool)>,
    pub detail: Vec<String>,
    pub hints: String,
    pub message: Option<String>,
}

pub struct WarRoom {
    pub director: Director,
    pub path: Option<PathBuf>,
    pub open: bool,
    pub tab: usize,
    pub sel: usize,
    pub message: Option<(String, f32)>,
    /// Set when `learned.json` existed but could not be read: it is left alone (renamed aside) and a fresh director starts.
    pub load_note: Option<String>,
    pub seed: u64,
    /// Field and breed the squads' genomes (`--evolve`, a game system).
    pub evolve: bool,
}

/// `<data>/` for exports: `$PIXBOTS3D_DATA` or `~/.local/share/pixbots3d`.
pub fn data_dir() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("PIXBOTS3D_DATA") {
        return Some(PathBuf::from(d));
    }
    // Windows has no HOME: the save goes where Windows programs keep theirs (%APPDATA%\Pixbots)
    if cfg!(windows) {
        return std::env::var_os("APPDATA").map(|a| Path::new(&a).join("Pixbots"));
    }
    std::env::var_os("HOME").map(|h| Path::new(&h).join(".local/share/pixbots3d"))
}

impl WarRoom {
    pub fn new(path: Option<PathBuf>, seed: u64) -> Self {
        let (director, load_note) = match path.as_deref().map(Director::load) {
            Some(Ok(d)) => (d, None),
            Some(Err(e)) => {
                // never overwrite a file we could not understand: move it aside so the player's data is not lost
                let note = match path.as_deref().map(|p| (p, p.with_extension("json.bad"))) {
                    Some((p, bad)) if p.exists() => {
                        let _ = std::fs::rename(p, &bad);
                        format!("learned.json could not be read ({e}); kept as {}", bad.display())
                    }
                    _ => e,
                };
                (Director::default(), Some(note))
            }
            None => (Director::default(), None),
        };
        Self { director, path, open: false, tab: 0, sel: 0, message: None, load_note, seed, evolve: false }
    }

    fn say(&mut self, s: impl Into<String>) {
        self.message = Some((s.into(), 0.0));
    }

    pub fn tick(&mut self, dt: f32) {
        if let Some((_, a)) = self.message.as_mut() {
            *a += dt;
        }
        if self.message.as_ref().is_some_and(|(_, a)| *a > 5.0) {
            self.message = None;
        }
    }

    /// The plan for `wave` (the wave about to be played).
    /// `exploit`: how hard it leans on what has worked against you (`pixbots_director::exploit_for` the difficulty).
    pub fn plan_for(&mut self, wave: u32, base_count: usize, max_count: usize, templates: &[pixbots_sim::EnemyTemplate], exploit: f32) -> WavePlan {
        let infos: Vec<TemplateInfo> = templates.iter().map(|t| TemplateInfo { boss: t.boss }).collect();
        self.director.next_wave(&WaveContext { wave, base_count, max_count, templates: &infos, seed: self.seed, exploit, evolve: self.evolve })
    }

    /// A wave ended: learn from it (between waves, never in the tick) and save. Returns a line for the log.
    pub fn after_wave(&mut self, tel: &WaveTelemetry) -> String {
        let r = self.director.end_wave(tel);
        if let Some(p) = &self.path {
            if let Err(e) = self.director.save(p) {
                eprintln!("[warroom] {e}");
            }
        }
        format!(
            "[warroom] wave {} learned: dominance {:.2}, pressure {:.2}{}",
            r.wave,
            r.dominance,
            r.pressure,
            if r.shifted { ", you changed style" } else { "" }
        )
    }

    fn rows_len(&self) -> usize {
        match self.tab {
            0 => self.director.pool.entries.len(),
            1 => self.director.doctrines().len(),
            _ => 0,
        }
    }

    /// Handle a key while the War Room is open. Returns true if it was ours (it swallows every key it uses, plus Escape).
    pub fn key(&mut self, code: KeyCode, names: &[String]) -> bool {
        let _ = names;
        match code {
            KeyCode::KeyV | KeyCode::Escape => self.open = false,
            KeyCode::Digit1 => self.set_tab(0),
            KeyCode::Digit2 => self.set_tab(1),
            KeyCode::Digit3 => self.set_tab(2),
            KeyCode::ArrowUp => self.sel = self.sel.saturating_sub(1),
            KeyCode::ArrowDown => self.sel = (self.sel + 1).min(self.rows_len().saturating_sub(1)),
            KeyCode::Space if self.tab == 1 => {
                if self.director.set_active(self.sel) {
                    let n = self.director.active.clone();
                    self.say(format!("doctrine: {n} (from the next wave plan)"));
                    if let Some(p) = &self.path {
                        let _ = self.director.save(p);
                    }
                }
            }
            KeyCode::KeyE if self.tab == 1 => match data_dir() {
                Some(d) => self.export_selected(&d.join("doctrines")),
                None => self.say("no home folder to export into"),
            },
            KeyCode::KeyI if self.tab == 1 => match data_dir() {
                Some(d) => self.import_dir(&d.join("doctrines")),
                None => self.say("no home folder to import from"),
            },
            KeyCode::KeyX if self.tab == 1 => {
                if self.director.remove_doctrine(self.sel) {
                    self.sel = self.sel.min(self.rows_len().saturating_sub(1));
                    self.say("doctrine removed");
                } else {
                    self.say("built-in doctrines stay");
                }
            }
            _ => return self.swallows(code),
        }
        true
    }

    /// Keys the War Room swallows without acting on (so the garage editor and the drive bindings stay quiet while it is open).
    fn swallows(&self, code: KeyCode) -> bool {
        !matches!(code, KeyCode::Tab | KeyCode::Enter | KeyCode::KeyA | KeyCode::KeyD)
    }

    fn set_tab(&mut self, t: usize) {
        self.tab = t;
        self.sel = 0;
    }

    pub fn export_selected(&mut self, dir: &Path) {
        let docs = self.director.doctrines();
        let Some(d) = docs.get(self.sel) else { return self.say("pick a doctrine first") };
        let file: String = d.name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
        if let Err(e) = std::fs::create_dir_all(dir).and_then(|_| std::fs::write(dir.join(format!("{file}.json")), d.export())) {
            eprintln!("[warroom] {e}");
            return self.say("could not write the file (see the console)");
        }
        self.say(format!("exported to {}/{file}.json", dir.display()));
    }

    /// Import every doctrine file in `dir` that is not already known. Files are untrusted: size-capped, sanitised, and on probation.
    pub fn import_dir(&mut self, dir: &Path) {
        let Ok(rd) = std::fs::read_dir(dir) else { return self.say("no doctrines folder yet (E exports one)") };
        let mut files: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().and_then(|x| x.to_str()) == Some("json")).collect();
        files.sort();
        let (mut added, mut skipped) = (0, 0);
        let mut last_err = None;
        for f in files.into_iter().take(32) {
            let text = match std::fs::metadata(&f) {
                Ok(m) if m.len() as usize <= pixbots_director::doctrine::MAX_IMPORT_BYTES => std::fs::read_to_string(&f).unwrap_or_default(),
                _ => {
                    skipped += 1;
                    continue;
                }
            };
            match self.director.import_doctrine(&text) {
                Ok(_) => added += 1,
                Err(e) => {
                    skipped += 1;
                    last_err = Some(e);
                }
            }
        }
        if added > 0 {
            if let Some(p) = &self.path {
                let _ = self.director.save(p);
            }
        }
        self.say(match (added, skipped, last_err) {
            (0, 0, _) => "nothing to import".to_string(),
            (a, 0, _) => format!("imported {a} (on probation for {} waves)", pixbots_director::doctrine::PROBATION_WAVES),
            (a, s, Some(e)) => format!("imported {a}, skipped {s}: {e}"),
            (a, s, None) => format!("imported {a}, skipped {s}"),
        });
    }

    pub fn hud(&self, names: &[String]) -> WarRoomHud {
        let tname = |t: u16| names.get(t as usize).map(|s| s.to_uppercase()).filter(|s| !s.is_empty()).unwrap_or_else(|| format!("TYPE {}", t + 1));
        let mut rows = Vec::new();
        let mut detail = Vec::new();
        match self.tab {
            0 => {
                let mut es: Vec<&pixbots_director::Entry> = self.director.pool.entries.iter().collect();
                es.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
                // `sel` indexes the sorted list; keep the highlight on the same entry
                for (i, e) in es.iter().enumerate() {
                    let tone = match e.evidence() {
                        Evidence::AtRisk => 2,
                        Evidence::Proven => 1,
                        Evidence::Unproven => 3,
                        Evidence::Trial => 0,
                    };
                    rows.push((
                        format!(
                            "{:<14} {:<10} {:>4.0}  {:>3} TRIALS  {}",
                            tname(e.template),
                            pixbots_director::Tactic::from_index(e.tactic).name().split(' ').next().unwrap_or(""),
                            e.score,
                            e.trials,
                            e.evidence().name()
                        ),
                        tone,
                        i == self.sel,
                    ));
                }
                if rows.is_empty() {
                    rows.push(("NOTHING LEARNED YET - CLEAR A WAVE".to_string(), 3, false));
                }
                detail.push("COLUMNS: ENEMY TYPE, TACTIC, SCORE, TRIALS, HOW SURE IT IS".to_string());
                detail.push("SCORE 100 IS A TYPICAL SQUAD. HIGHER HURT YOU MORE PER SECOND.".to_string());
                detail.push(format!("PAR {:.1} DAMAGE PER SECOND PER BOT   WAVES SEEN {}", self.director.pool.par, self.director.waves_seen));
            }
            1 => {
                for (i, d) in self.director.doctrines().iter().enumerate() {
                    let active = d.name == self.director.active;
                    let tag = if d.builtin {
                        "BUILT IN"
                    } else if d.probation > 0 {
                        "ON PROBATION"
                    } else {
                        "IMPORTED"
                    };
                    let w = d.effective_weights();
                    rows.push((
                        format!("{} {:<20} SW {:.1} PI {:.1} SS {:.1}  {}", if active { ">" } else { " " }, d.name.to_uppercase(), w[0], w[1], w[2], tag),
                        if active { 1 } else { 0 },
                        i == self.sel,
                    ));
                }
                if let Some(d) = self.director.doctrines().get(self.sel) {
                    detail.push(format!("EXPLORES {:.0} PERCENT   WAVE SIZE X{:.2}   UP TO {} SQUADS", d.explore * 100.0, d.count_bias, d.max_squads));
                    detail.push("SW SWARM  PI PINCER  SS SYNCHRONIZED STRIKE   A DOCTRINE ONLY BIASES, IT NEVER RAISES ENEMY STATS".to_string());
                }
            }
            _ => {
                for l in self.director.forecast() {
                    rows.push((l, 0, false));
                }
                if let Some(r) = &self.director.last_review {
                    detail.push(format!(
                        "LAST WAVE {}: YOU TOOK {:.0} PERCENT LESS THAN YOUR BOT CAN STAND{}",
                        r.wave,
                        r.dominance * 100.0,
                        if r.shifted { "  - YOU CHANGED STYLE" } else { "" }
                    ));
                    let best = r.fielded.iter().max_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal));
                    if let Some((t, tac, f)) = best {
                        detail.push(format!("BEST SQUAD LAST WAVE {} {} ({:.0})", tname(*t), tac.name(), f));
                    }
                }
                let m = &self.director.model;
                let total: f64 = m.recent_damage.iter().sum();
                if total > 0.0 {
                    let parts: Vec<String> = (0..pixbots_director::STYLE_KEYS)
                        .filter(|k| m.recent_damage[*k] > 0.0)
                        .map(|k| format!("{} {:.0}", style_name(k), 100.0 * m.recent_damage[k] / total))
                        .collect();
                    detail.push(format!("RECENT DAMAGE BY ELEMENT PERCENT: {}", parts.join("  ")));
                }
                let tactics: Vec<String> =
                    TACTICS.iter().map(|t| format!("{} AT PRESSURE {:.1}", t.name().split(' ').next().unwrap_or(""), t.unlock_pressure())).collect();
                detail.push(tactics.join("   "));
            }
        }
        let hints = match self.tab {
            1 => "SPACE USE   E EXPORT   I IMPORT FILES   X REMOVE   1-3 TABS   V CLOSE".to_string(),
            _ => "UP DOWN SELECT   1-3 TABS   V CLOSE".to_string(),
        };
        let message = self.message.as_ref().map(|(m, _)| m.to_uppercase()).or_else(|| self.load_note.clone().map(|n| n.to_uppercase()));
        WarRoomHud { tab: self.tab, rows, detail, hints, message }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pixbots_director::EnemyRecord;

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("pixbots3d_warroom_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn wave(n: u32) -> WaveTelemetry {
        WaveTelemetry {
            wave: n,
            dmg_by_weapon: {
                let mut a = [0.0; pixbots_director::STYLE_KEYS];
                a[7] = 100.0;
                a
            },
            kills_by_weapon: {
                let mut a = [0; pixbots_director::STYLE_KEYS];
                a[7] = 3;
                a
            },
            taken: 50.0,
            player_ehp: 1000.0,
            enemies: vec![EnemyRecord { template: 1, dealt: 30.0, alive_ticks: 600, hp: 100.0, ..Default::default() }],
            ..Default::default()
        }
    }

    #[test]
    fn a_wave_is_learned_saved_and_comes_back_on_the_next_launch() {
        let dir = tmp("save");
        let path = dir.join("learned.json");
        let mut w = WarRoom::new(Some(path.clone()), 1);
        assert!(w.load_note.is_none(), "a missing file is a fresh start, not an error");
        w.after_wave(&wave(1));
        assert!(path.exists());
        let again = WarRoom::new(Some(path), 1);
        assert_eq!(again.director.waves_seen, 1);
        assert_eq!(again.director.pool.entries.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_broken_learned_file_is_set_aside_not_overwritten() {
        let dir = tmp("bad");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("learned.json");
        std::fs::write(&path, "this is not json").unwrap();
        let w = WarRoom::new(Some(path.clone()), 1);
        assert!(w.load_note.as_ref().unwrap().contains("could not be read"));
        assert!(!path.exists() && path.with_extension("json.bad").exists(), "kept aside");
        assert_eq!(w.director.waves_seen, 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn doctrines_swap_export_and_import_through_files_untrusted() {
        let dir = tmp("doc");
        let mut w = WarRoom::new(None, 1);
        w.tab = 1;
        w.sel = 3; // alpha strike
        w.export_selected(&dir);
        assert!(dir.join("Alpha_strike.json").exists());
        // a hostile file next to it
        std::fs::write(dir.join("evil.json"), "x".repeat(5000)).unwrap();
        std::fs::write(dir.join("junk.json"), "[1,2").unwrap();
        std::fs::write(dir.join("fine.json"), r#"{"name":"Fine one","tactic_weight":[9,9,9]}"#).unwrap();
        w.import_dir(&dir);
        let docs = w.director.doctrines();
        // alpha strike already exists as a built-in: refused; fine one comes in clamped and on probation
        assert!(docs.iter().any(|d| d.name == "Fine one" && d.probation > 0 && d.tactic_weight == [4.0, 4.0, 4.0]));
        assert_eq!(docs.len(), 5, "only the good, new file was added");
        assert!(w.message.as_ref().unwrap().0.contains("skipped"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn keys_switch_tabs_select_activate_and_close_and_leave_the_wave_start_alone() {
        let mut w = WarRoom::new(None, 1);
        w.open = true;
        assert!(w.key(KeyCode::Digit2, &[]));
        assert_eq!((w.tab, w.sel), (1, 0));
        assert!(w.key(KeyCode::ArrowDown, &[]));
        assert!(w.key(KeyCode::Space, &[]));
        assert_eq!(w.director.active, "Swarmers");
        assert!(w.key(KeyCode::KeyX, &[]), "removing a built-in is refused but handled");
        assert_eq!(w.director.doctrines().len(), 4);
        assert!(!w.key(KeyCode::Enter, &[]), "Enter still starts the wave");
        assert!(!w.key(KeyCode::Tab, &[]), "Tab still leaves the garage");
        assert!(w.key(KeyCode::KeyR, &[]), "other keys are swallowed while it is open");
        assert!(w.key(KeyCode::KeyV, &[]));
        assert!(!w.open);
    }

    #[test]
    fn every_tab_composes_something_readable() {
        let mut w = WarRoom::new(None, 1);
        let names = vec!["assassin".to_string(), "gunner".to_string()];
        for tab in 0..3 {
            w.tab = tab;
            let h = w.hud(&names);
            assert!(!h.rows.is_empty() && !h.hints.is_empty(), "tab {tab}");
        }
        for n in 1..=4 {
            w.after_wave(&wave(n));
        }
        w.tab = 0;
        let h = w.hud(&names);
        assert!(h.rows.iter().any(|r| r.0.contains("GUNNER")), "{:?}", h.rows);
        w.tab = 2;
        let h = w.hud(&names);
        assert!(h.detail.iter().any(|l| l.contains("LAST WAVE 4")), "{:?}", h.detail);
        assert!(h.rows.iter().any(|r| r.0.starts_with("PRESSURE")));
    }
}
