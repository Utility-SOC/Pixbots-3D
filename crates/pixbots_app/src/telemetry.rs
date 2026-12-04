//! P1.1 Session log: local-only JSON lines in `<data>/sessions/<unix-seconds>.jsonl`. Nothing is ever sent anywhere.
//!
//! `Tracker` is pure: it is fed one `Frame` per rendered frame (plus the screen the player is on) and produces lines, so tests
//! need no window. `Frame::from_snapshot` is the only part that knows the sim's types.

use std::io::Write;
use std::path::{Path, PathBuf};

/// Where the player is, for the "time in menus" measure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Garage,
    Fight,
    Menu,
    Cutscene,
    NewGame,
    WarRoom,
}

impl Screen {
    pub fn name(self) -> &'static str {
        match self {
            Screen::Garage => "garage",
            Screen::Fight => "fight",
            Screen::Menu => "menu",
            Screen::Cutscene => "cutscene",
            Screen::NewGame => "newgame",
            Screen::WarRoom => "warroom",
        }
    }
}

/// The app state that decides the screen (one flag per thing that can cover the table).
#[derive(Clone, Copy, Debug, Default)]
pub struct ScreenFlags {
    pub cutscene: bool,
    pub menu: bool,
    pub newgame: bool,
    pub warroom: bool,
    pub garage: bool,
}

/// The one place that decides the screen. Whatever covers the most wins: a cutscene over a menu over the new-game screens over the
/// War Room over the garage; otherwise the player is fighting on the table.
pub fn current_screen(f: ScreenFlags) -> Screen {
    if f.cutscene {
        Screen::Cutscene
    } else if f.menu {
        Screen::Menu
    } else if f.newgame {
        Screen::NewGame
    } else if f.warroom {
        Screen::WarRoom
    } else if f.garage {
        Screen::Garage
    } else {
        Screen::Fight
    }
}

/// What the tracker needs from one frame, as plain numbers.
#[derive(Clone, Debug, Default)]
pub struct Frame {
    pub tick: u32,
    pub wave: u32,
    pub fighting: bool,
    pub enemies_left: u32,
    pub kills: u32,
    /// Player body integrity (0..1) and shield fraction (0..1, 0 with no shield).
    pub player_integrity: f32,
    pub player_shield: f32,
    pub player_dead: bool,
    /// Integrity of every enemy (team 1) in mech order.
    pub enemy_integrity: Vec<f32>,
    pub player_fired: bool,
    /// Who hit the player this frame: (element, owner's template kind), if anything did.
    pub player_hit_by: Option<(u8, u16)>,
}

impl Frame {
    pub fn from_snapshot(s: &pixbots_sim::Snapshot) -> Frame {
        let p = s.mechs.first();
        let player_hit_by = p.and_then(|p| {
            // a hit event on the player this frame: the nearest hostile shot to the hit is the cause
            let h = s.hits.iter().find(|h| h.mech == 0)?;
            let d2 = |a: [f32; 3]| (a[0] - h.pos[0]).powi(2) + (a[1] - h.pos[1]).powi(2) + (a[2] - h.pos[2]).powi(2);
            let _ = p;
            s.shots
                .iter()
                .filter(|sh| sh.owner != 0 && s.mechs.get(sh.owner as usize).is_some_and(|m| m.team == 1))
                .min_by(|a, b| d2(a.pos).total_cmp(&d2(b.pos)))
                .map(|sh| (sh.elem, s.mechs[sh.owner as usize].kind))
        });
        Frame {
            tick: s.tick,
            wave: s.game.wave,
            fighting: s.game.phase == pixbots_sim::Phase::Fighting,
            enemies_left: s.game.enemies_left,
            kills: s.game.kills,
            player_integrity: p.map_or(1.0, |m| m.integrity),
            player_shield: s.game.shield.map_or(0.0, |(l, f)| if f == 0 { 0.0 } else { l as f32 / f as f32 }),
            player_dead: p.is_some_and(|m| m.dead),
            enemy_integrity: s.mechs.iter().filter(|m| m.team == 1).map(|m| m.integrity).collect(),
            player_fired: s.fired.iter().any(|f| f.owner == 0),
            player_hit_by,
        }
    }
}

/// Escape a string for a JSON value.
fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o
}

pub struct Tracker {
    file: Option<std::fs::File>,
    path: Option<PathBuf>,
    /// Lines written so far (also the test hook: with no file they are only kept here).
    pub lines: Vec<String>,
    keep_lines: bool,
    screen: Option<Screen>,
    started_shooting: bool,
    t_new_game_anchor: Option<f32>,
    // wave bookkeeping
    in_wave: bool,
    wave: u32,
    wave_t0: f32,
    dealt: f32,
    taken: f32,
    shield_lost: f32,
    kills0: u32,
    deaths: u32,
    /// Seconds into the wave of the first damage either way (P1.7), if any yet.
    contact: Option<f32>,
    last: Option<Frame>,
    last_cause: Option<(u8, u16)>,
    tiles: Option<usize>,
}

impl Tracker {
    /// A tracker writing to `dir/<unix-seconds>.jsonl` (or only keeping lines in memory when `dir` is None).
    pub fn new(dir: Option<PathBuf>, unix: u64) -> Tracker {
        let path = dir.as_ref().map(|d| d.join(format!("{unix}.jsonl")));
        let file = dir.and_then(|d| {
            std::fs::create_dir_all(&d).ok()?;
            std::fs::File::create(d.join(format!("{unix}.jsonl"))).ok()
        });
        Tracker {
            keep_lines: file.is_none(),
            file,
            path,
            lines: Vec::new(),
            screen: None,
            started_shooting: false,
            t_new_game_anchor: None,
            in_wave: false,
            wave: 0,
            wave_t0: 0.0,
            dealt: 0.0,
            taken: 0.0,
            shield_lost: 0.0,
            kills0: 0,
            deaths: 0,
            contact: None,
            last: None,
            last_cause: None,
            tiles: None,
        }
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn esc_str(s: &str) -> String {
        esc(s)
    }

    pub fn dir_for(data: &Path) -> PathBuf {
        data.join("sessions")
    }

    fn emit(&mut self, t: f32, tick: u32, kind: &str, fields: &str) {
        let t_ng = self.t_new_game_anchor.map_or(String::new(), |t0| format!(",\"t_new_game\":{:.2}", (t - t0).max(0.0)));
        let line = format!("{{\"t\":{t:.2},\"tick\":{tick},\"ev\":\"{kind}\"{t_ng}{}{fields}}}", if fields.is_empty() { "" } else { "," });
        if let Some(f) = self.file.as_mut() {
            let _ = writeln!(f, "{line}");
        }
        if self.keep_lines {
            self.lines.push(line);
        }
    }

    pub fn new_game_start(&mut self, t: f32, maker: &str, difficulty: &str, first_time: bool) {
        self.t_new_game_anchor = Some(t);
        self.started_shooting = false;
        let tick = self.last.as_ref().map_or(0, |f| f.tick);
        self.emit(t, tick, "new_game_start", &format!("\"maker\":\"{}\",\"difficulty\":\"{}\",\"first_time\":{first_time}", esc(maker), esc(difficulty)));
    }

    pub fn log_event(&mut self, t: f32, ev: &str, fields: &str) {
        let tick = self.last.as_ref().map_or(0, |f| f.tick);
        self.emit(t, tick, ev, fields);
    }

    pub fn session_start(&mut self, build: &str, difficulty: &str, terrain: &str) {
        self.emit(0.0, 0, "session_start", &format!("\"build\":\"{}\",\"difficulty\":\"{}\",\"terrain\":\"{}\"", esc(build), esc(difficulty), esc(terrain)));
    }

    pub fn session_end(&mut self, t: f32) {
        // close the wave in progress so a quit mid-fight still counts
        if self.in_wave {
            let (tick, kills) = self.last.as_ref().map_or((0, 0), |f| (f.tick, f.kills));
            self.end_wave(t, tick, kills);
        }
        let tick = self.last.as_ref().map_or(0, |f| f.tick);
        self.emit(t, tick, "session_end", "");
    }

    /// The garage changed the build: log the difference in tile count as placed or removed.
    pub fn tiles_now(&mut self, t: f32, tile_count: usize) {
        let tick = self.last.as_ref().map_or(0, |f| f.tick);
        if let Some(prev) = self.tiles {
            if tile_count > prev {
                self.emit(t, tick, "tile_placed", &format!("\"n\":{}", tile_count - prev));
            } else if tile_count < prev {
                self.emit(t, tick, "tile_removed", &format!("\"n\":{}", prev - tile_count));
            }
        }
        self.tiles = Some(tile_count);
    }

    fn end_wave(&mut self, t: f32, tick: u32, kills_now: u32) {
        let kills = kills_now.saturating_sub(self.kills0);
        let f = format!(
            "\"wave\":{},\"seconds\":{:.1},\"dealt\":{:.3},\"taken\":{:.3},\"shield_lost\":{:.3},\"kills\":{},\"deaths\":{},\"first_contact\":{}",
            self.wave,
            t - self.wave_t0,
            self.dealt,
            self.taken,
            self.shield_lost,
            kills,
            self.deaths,
            self.contact.map_or("null".to_string(), |c| format!("{c:.1}"))
        );
        self.emit(t, tick, "wave_end", &f);
        self.in_wave = false;
    }

    /// Feed one frame. `t` is seconds since the session started.
    pub fn observe(&mut self, t: f32, screen: Screen, f: Frame) {
        if self.screen != Some(screen) {
            self.screen = Some(screen);
            self.emit(t, f.tick, "screen", &format!("\"enter\":\"{}\"", screen.name()));
        }
        if f.player_fired && !self.started_shooting {
            self.started_shooting = true;
            self.emit(t, f.tick, "first_shot", "");
        }
        // wave edges
        if f.fighting && !self.in_wave {
            self.in_wave = true;
            self.wave = f.wave;
            self.wave_t0 = t;
            self.dealt = 0.0;
            self.taken = 0.0;
            self.shield_lost = 0.0;
            self.kills0 = f.kills;
            self.deaths = 0;
            self.contact = None;
            self.emit(t, f.tick, "wave_start", &format!("\"wave\":{},\"enemies\":{}", f.wave, f.enemies_left));
        } else if !f.fighting && self.in_wave {
            // the last frame before the edge is the one with the final numbers
            self.end_wave(t, f.tick, f.kills);
        }
        if let (true, Some(p)) = (self.in_wave, self.last.as_ref()) {
            if p.tick != f.tick {
                // damage: integrity falling on the player is taken, falling on enemies is dealt (each enemy counts as 1.0 at full health)
                let (taken0, dealt0) = (self.taken, self.dealt);
                self.taken += (p.player_integrity - f.player_integrity).max(0.0);
                self.shield_lost += (p.player_shield - f.player_shield).max(0.0);
                if p.enemy_integrity.len() == f.enemy_integrity.len() {
                    for (a, b) in p.enemy_integrity.iter().zip(&f.enemy_integrity) {
                        self.dealt += (a - b).max(0.0);
                    }
                }
                if self.contact.is_none() && (self.taken > taken0 || self.dealt > dealt0 || f.player_hit_by.is_some()) {
                    self.contact = Some(t - self.wave_t0); // first contact: the first damage either way
                }
                if let Some(c) = f.player_hit_by {
                    self.last_cause = Some(c);
                }
                if f.player_dead && !p.player_dead {
                    self.deaths += 1;
                    let cause = match self.last_cause {
                        Some((e, k)) => format!("\"element\":{e},\"owner_kind\":{k}"),
                        None => "\"element\":null,\"owner_kind\":null".to_string(),
                    };
                    self.emit(t, f.tick, "death", &cause);
                }
            }
        }
        self.last = Some(f);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(tick: u32, fighting: bool) -> Frame {
        Frame { tick, wave: 3, fighting, enemies_left: 5, kills: 0, player_integrity: 1.0, enemy_integrity: vec![1.0, 1.0], ..Default::default() }
    }

    #[test]
    fn every_line_is_valid_json_shape() {
        let mut t = Tracker::new(None, 0);
        t.session_start("my \"build\"\n", "medium", "mat");
        t.observe(0.0, Screen::Garage, frame(0, false));
        t.observe(1.0, Screen::Fight, frame(1, true));
        t.session_end(2.0);
        for l in &t.lines {
            assert!(l.starts_with('{') && l.ends_with('}'), "{l}");
            assert_eq!(l.matches('"').count() % 2, 0, "unbalanced quotes: {l}");
            assert!(!l.contains('\n'), "a line must be one line");
        }
        assert!(t.lines[0].contains("my \\\"build\\\"\\n"), "{}", t.lines[0]);
    }

    #[test]
    fn writes_to_a_file() {
        let d = std::env::temp_dir().join(format!("pb_tel_{}", std::process::id()));
        let mut t = Tracker::new(Some(d.clone()), 42);
        t.session_start("a", "b", "c");
        t.session_end(1.0);
        let s = std::fs::read_to_string(d.join("42.jsonl")).unwrap();
        assert_eq!(s.lines().count(), 2);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn screen_mapping_covers_each_state() {
        let f = ScreenFlags::default();
        assert_eq!(current_screen(f), Screen::Fight);
        assert_eq!(current_screen(ScreenFlags { garage: true, ..f }), Screen::Garage);
        assert_eq!(current_screen(ScreenFlags { warroom: true, garage: true, ..f }), Screen::WarRoom);
        assert_eq!(current_screen(ScreenFlags { newgame: true, garage: true, ..f }), Screen::NewGame);
        assert_eq!(current_screen(ScreenFlags { menu: true, newgame: true, ..f }), Screen::Menu);
        assert_eq!(current_screen(ScreenFlags { cutscene: true, menu: true, ..f }), Screen::Cutscene);
    }

    #[test]
    fn screen_event_only_on_change() {
        let mut t = Tracker::new(None, 0);
        for i in 0..5 {
            t.observe(i as f32, Screen::Garage, frame(i, false));
        }
        t.observe(5.0, Screen::Fight, frame(5, false));
        assert_eq!(t.lines.iter().filter(|l| l.contains("\"ev\":\"screen\"")).count(), 2);
    }

    #[test]
    fn wave_start_end_damage_and_death() {
        let mut t = Tracker::new(None, 0);
        t.observe(0.0, Screen::Fight, frame(0, false));
        t.observe(1.0, Screen::Fight, frame(1, true));
        let mut f = frame(2, true);
        f.player_integrity = 0.75;
        f.enemy_integrity = vec![0.5, 1.0];
        f.player_hit_by = Some((3, 2));
        t.observe(2.0, Screen::Fight, f.clone());
        let mut d = frame(3, true);
        d.player_integrity = 0.0;
        d.player_dead = true;
        d.enemy_integrity = vec![0.5, 1.0];
        t.observe(3.0, Screen::Fight, d);
        let mut e = frame(4, false);
        e.kills = 2;
        t.observe(11.0, Screen::Garage, e);
        let start = t.lines.iter().find(|l| l.contains("wave_start")).unwrap();
        assert!(start.contains("\"wave\":3") && start.contains("\"enemies\":5"));
        let death = t.lines.iter().find(|l| l.contains("\"death\"")).unwrap();
        assert!(death.contains("\"element\":3") && death.contains("\"owner_kind\":2"), "{death}");
        let end = t.lines.iter().find(|l| l.contains("wave_end")).unwrap();
        assert!(end.contains("\"seconds\":10.0"), "{end}");
        assert!(end.contains("\"dealt\":0.500"), "{end}");
        assert!(end.contains("\"taken\":1.000"), "{end}");
        assert!(end.contains("\"kills\":2") && end.contains("\"deaths\":1"), "{end}");
    }

    #[test]
    fn first_shot_is_logged_once() {
        let mut t = Tracker::new(None, 0);
        let mut f = frame(1, true);
        f.player_fired = true;
        t.observe(4.0, Screen::Fight, f.clone());
        f.tick = 2;
        t.observe(5.0, Screen::Fight, f);
        assert_eq!(t.lines.iter().filter(|l| l.contains("first_shot")).count(), 1);
        assert!(t.lines.iter().any(|l| l.contains("first_shot") && l.contains("\"t\":4.00")));
    }

    #[test]
    fn tile_counts_become_placed_and_removed() {
        let mut t = Tracker::new(None, 0);
        t.tiles_now(0.0, 10);
        t.tiles_now(1.0, 12);
        t.tiles_now(2.0, 11);
        assert!(t.lines[0].contains("tile_placed") && t.lines[0].contains("\"n\":2"));
        assert!(t.lines[1].contains("tile_removed"));
    }

    #[test]
    fn quitting_mid_wave_still_closes_it() {
        let mut t = Tracker::new(None, 0);
        t.observe(1.0, Screen::Fight, frame(1, true));
        t.session_end(5.0);
        assert!(t.lines.iter().any(|l| l.contains("wave_end")));
        assert!(t.lines.last().unwrap().contains("session_end"));
    }

    #[test]
    fn first_contact_is_the_first_damage_either_way() {
        let mut t = Tracker::new(None, 0);
        t.observe(0.0, Screen::Fight, frame(0, false));
        t.observe(1.0, Screen::Fight, frame(1, true));
        t.observe(2.0, Screen::Fight, frame(2, true));
        let mut hurt = frame(3, true);
        hurt.enemy_integrity = vec![0.8, 1.0];
        t.observe(6.5, Screen::Fight, hurt);
        t.observe(8.0, Screen::Fight, frame(4, false));
        let end = t.lines.iter().find(|l| l.contains("wave_end")).unwrap();
        assert!(end.contains("\"first_contact\":5.5"), "{end}");
        // a wave with no contact says null
        let mut q = Tracker::new(None, 0);
        q.observe(0.0, Screen::Fight, frame(0, true));
        q.observe(3.0, Screen::Fight, frame(1, false));
        assert!(q.lines.iter().find(|l| l.contains("wave_end")).unwrap().contains("\"first_contact\":null"));
    }

    #[test]
    fn new_game_anchor_tracks_t_new_game_and_onboarding_events() {
        let mut tr = Tracker::new(None, 0);
        tr.new_game_start(10.0, "velocity", "medium", true);
        tr.log_event(12.5, "fix_routing", "\"changed\":true");
        let mut f = frame(100, true);
        f.player_fired = true;
        tr.observe(18.5, Screen::Fight, f);
        let ng = tr.lines.iter().find(|l| l.contains("\"ev\":\"new_game_start\"")).unwrap();
        assert!(ng.contains("\"t_new_game\":0.00") && ng.contains("\"maker\":\"velocity\""), "{ng}");
        let fs = tr.lines.iter().find(|l| l.contains("\"ev\":\"first_shot\"")).unwrap();
        assert!(fs.contains("\"t_new_game\":8.50"), "{fs}");
    }
}
