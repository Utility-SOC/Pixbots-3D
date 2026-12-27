//! The pause menu: resume, settings (mouse sensitivity and the three volumes) and the Keys page where every action's key can be rebound.
//!
//! Keyboard driven (Up and Down choose, Enter picks, Left and Right adjust, Esc goes back), so it needs no cursor and works whether or not the mouse is
//! captured. The game stops ticking while it is open. This file is the logic and the rows; `hud.rs` draws them and `main.rs` feeds it keys and saves the
//! bindings when it says they changed.

use crate::actions::{Action, Bindings, ALL_ACTIONS};
use winit::keyboard::KeyCode;

/// How many rows the Keys page shows at once.
pub const WINDOW: usize = 13;
/// Mouse sensitivity limits and the step a press moves it by.
pub const SENS_MIN: f32 = 0.1;
pub const SENS_MAX: f32 = 10.0;
pub const SENS_STEP: f32 = 0.1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Pause,
    Settings,
    Keys,
    /// The saved runs, newest first (`Menu::saves`).
    Load,
}

/// What a key press did that the game has to act on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Nothing,
    Resume,
    MainMenu,
    Quit,
    /// Save the run now (`runsave`).
    Save,
    /// Copy the current session JSONL to a feedback folder for testers to share.
    SaveFeedback,
    /// Load saved run number N of `Menu::saves`.
    LoadSlot(usize),
    /// Delete saved run number N of `Menu::saves`.
    DeleteSlot(usize),
    /// The key table changed: save it.
    KeysChanged,
    /// A volume slider moved (`Menu::volumes`: master, music, effects): apply and save it.
    VolumesChanged,
    /// A feel switch changed (`Menu::feel`): apply and save it.
    FeelChanged,
}

/// The feel switches (P3.7: every one has an off switch in Settings).
/// The feel switches (settings): the first two from P3.7, the last three from the research report's polish pass (2026-11-26), so a slow machine
/// or a player who dislikes them can turn the shake, the numbers or the post-processing off.
/// The last three (2026-11-28, the user): the miniature bases under your bot, under enemy bots and under vehicles, each on its own.
pub const FEEL: usize = 13;
/// Every switch's setting before the player touches it: the feel ones on, the last two (all garage buttons, the damage cap) off.
pub const FEEL_DEFAULTS: [bool; FEEL] = [true, true, true, true, true, true, true, true, false, false, false, false, true];
/// Show every garage button from the start, not each as it becomes useful.
pub const ALL_BUTTONS: usize = 8;
/// Cap late-wave damage at five times what the enemies are scaled to soak (the user, 2026-12-13).
pub const DAMAGE_CAP: usize = 9;
/// Rarity and element colours that stay apart for colour-blind eyes (the Okabe-Ito set).
pub const COLOUR_BLIND: usize = 10;
/// Draw the scene at several samples a pixel, so small bright details do not sparkle as the camera moves (off to begin with: on an Intel HD 4000 it doubles the frame, 10 to 22 ms).
pub const SMOOTH: usize = 11;
/// The view turns with the hand at once and the torso catches up in it. Off: the view is fixed to the torso, and keeps swinging after the hand stops.
pub const HAND_VIEW: usize = 12;
pub const FEEL_NAMES: [&str; FEEL] = [
    "HIT MARKER",
    "KILL CONFIRM SOUND",
    "SCREEN SHAKE",
    "DAMAGE NUMBERS",
    "BLOOM AND TILT-SHIFT",
    "BASE UNDER YOUR BOT",
    "BASES UNDER ENEMY BOTS",
    "BASES UNDER VEHICLES",
    "ALL GARAGE BUTTONS",
    "CAP LATE-WAVE DAMAGE",
    "COLOUR VISION",
    "SMOOTH EDGES",
    "VIEW FOLLOWS THE MOUSE",
];

/// A volume slider's step (a tenth of full).
pub const VOLUME_STEP: f32 = 0.1;
pub const VOLUME_NAMES: [&str; 3] = ["MASTER VOLUME", "MUSIC VOLUME", "EFFECTS VOLUME"];

#[derive(Clone, Debug)]
pub struct Menu {
    pub page: Page,
    pub sel: usize,
    /// Waiting for the next key to bind to this action.
    pub rebinding: Option<Action>,
    pub note: String,
    /// Master, music and effects volume, 0 to 1 (the game sets it when it opens the menu and reads it back on `Outcome::VolumesChanged`).
    pub volumes: [f32; 3],
    /// The feel switches, on by default.
    pub feel: [bool; FEEL],
    /// Opened from the main menu on its Settings page: Esc there closes it instead of stepping back to the pause page.
    pub from_title: bool,
    /// The saved runs for the Load page: (slot name, label), newest first (the game fills it when it opens the menu).
    pub saves: Vec<(String, String)>,
    /// The slot name the last DELETE took off the list (the game deletes its files).
    pub deleted: Option<String>,
}

/// What the HUD draws.
#[derive(Clone, Debug, Default)]
pub struct MenuView {
    pub title: String,
    /// (label, value, selected)
    pub rows: Vec<(String, String, bool)>,
    pub hint: String,
    pub note: String,
    /// Seconds since this page opened, and since the selection last moved (the UI motion: `MenuAnim`).
    pub age: f32,
    pub sel_age: f32,
    /// The title screen's layout: the logo big, the menu down the left third, the scene left clear (no veil over the bot), no HUD.
    pub splash: bool,
}

/// UI motion for menus (the research report, item 22): a page eases in over a quarter of a second, a new selection pops from 0.95 to full size
/// in 60 ms, and one diagonal wipe of light crosses the screen as a page opens. The menus themselves stay stateless about time: the game keeps
/// one of these and stamps each frame's view.
#[derive(Clone, Debug, Default)]
pub struct MenuAnim {
    title: String,
    sel: Option<usize>,
    age: f32,
    sel_age: f32,
}

impl MenuAnim {
    pub fn stamp(&mut self, v: &mut MenuView, dt: f32) {
        self.age += dt;
        self.sel_age += dt;
        if v.title != self.title {
            self.title = v.title.clone();
            self.age = 0.0;
            self.sel_age = 1.0;
            self.sel = None;
        }
        let sel = v.rows.iter().position(|r| r.2);
        if sel != self.sel {
            if self.sel.is_some() {
                self.sel_age = 0.0;
            }
            self.sel = sel;
        }
        v.age = self.age;
        v.sel_age = self.sel_age;
    }

    /// The menu closed: the next one to open eases in again.
    pub fn reset(&mut self) {
        self.title.clear();
    }
}

/// A key as a short readable name: `KeyW` -> "W", `ShiftLeft` -> "SHIFT L".
pub fn key_name(k: KeyCode) -> String {
    let d = format!("{k:?}");
    let s = if let Some(l) = d.strip_prefix("Key") {
        l.to_string()
    } else if let Some(n) = d.strip_prefix("Digit") {
        n.to_string()
    } else if let Some(n) = d.strip_prefix("Numpad") {
        format!("PAD {n}")
    } else if let Some(side) = d.strip_suffix("Left") {
        if side.is_empty() {
            "LEFT".to_string()
        } else {
            format!("{side} L")
        }
    } else if let Some(side) = d.strip_suffix("Right") {
        if side.is_empty() {
            "RIGHT".to_string()
        } else {
            format!("{side} R")
        }
    } else {
        d
    };
    s.to_uppercase()
}

/// The actions shown on the Keys page (the debug keys stay off it).
pub fn rebindable() -> Vec<Action> {
    ALL_ACTIONS.iter().copied().filter(|a| !format!("{a:?}").starts_with("Debug")).collect()
}

impl Menu {
    pub fn new() -> Menu {
        Menu {
            page: Page::Pause,
            sel: 0,
            rebinding: None,
            note: String::new(),
            volumes: [1.0; 3],
            feel: FEEL_DEFAULTS,
            from_title: false,
            saves: Vec::new(),
            deleted: None,
        }
    }

    /// The saved runs on their own, for the main menu's LOAD (Esc and BACK close it).
    pub fn load_only(saves: Vec<(String, String)>) -> Menu {
        Menu { page: Page::Load, from_title: true, saves, ..Menu::new() }
    }

    /// The settings page on its own, for the main menu (Esc closes it).
    pub fn settings_only() -> Menu {
        Menu { page: Page::Settings, from_title: true, ..Menu::new() }
    }

    /// Turn a switch over; the colour-vision row steps through its profiles.
    fn switch(&mut self, i: usize, forward: bool) {
        if i == COLOUR_BLIND {
            let n = (crate::hud::vision() + if forward { 1 } else { 3 }) % 4;
            crate::hud::VISION.store(n, std::sync::atomic::Ordering::Relaxed);
            self.feel[i] = n != 0;
        } else {
            self.feel[i] = !self.feel[i];
        }
    }

    fn next_language(&mut self, forward: bool) {
        let all = pixbots_build::lang::available();
        let at = all.iter().position(|l| l.0 == pixbots_build::lang::current()).unwrap_or(0);
        let n = (at + if forward { 1 } else { all.len() - 1 }) % all.len();
        if let Err(e) = pixbots_build::lang::set(&all[n].0) {
            self.note = e.to_uppercase();
        }
    }

    fn rows(&self) -> usize {
        match self.page {
            Page::Pause => 8,
            Page::Settings => 4 + FEEL + 2,       // sensitivity, three volumes, the feel switches, language, back
            Page::Keys => rebindable().len() + 2, // + reset, back
            Page::Load => self.saves.len() + 1,   // + back
        }
    }

    /// What to draw now.
    pub fn view(&self, b: &Bindings, sens: f32) -> MenuView {
        let mut v = MenuView { note: self.note.clone(), ..Default::default() };
        match self.page {
            Page::Pause => {
                v.title = "PAUSED".into();
                for (i, l) in ["RESUME", "SAVE", "LOAD", "SETTINGS", "KEYS", "MAIN MENU", "SAVE SESSION FOR FEEDBACK", "QUIT GAME"].iter().enumerate() {
                    v.rows.push((l.to_string(), String::new(), i == self.sel));
                }
                v.hint = "UP DOWN CHOOSE   ENTER PICK   ESC RESUME".into();
            }
            Page::Load => {
                v.title = "LOAD A SAVED RUN".into();
                for (i, (_, label)) in self.saves.iter().enumerate() {
                    v.rows.push((label.clone(), String::new(), i == self.sel));
                }
                v.rows.push(("BACK".into(), String::new(), self.sel == self.saves.len()));
                if self.saves.is_empty() {
                    v.note = "NO SAVED RUNS YET: SAVE FROM THIS MENU, OR CLEAR A WAVE".into();
                }
                v.hint = "UP DOWN CHOOSE   ENTER LOAD   DELETE REMOVE   ESC BACK".into();
            }
            Page::Settings => {
                v.title = "SETTINGS".into();
                v.rows.push(("MOUSE SENSITIVITY".into(), format!("{sens:.2}"), self.sel == 0));
                for (i, n) in VOLUME_NAMES.iter().enumerate() {
                    v.rows.push((n.to_string(), format!("{:.0}%", self.volumes[i] * 100.0), self.sel == 1 + i));
                }
                for (i, n) in FEEL_NAMES.iter().enumerate() {
                    let value = if i == COLOUR_BLIND {
                        crate::hud::VISION_NAMES[(crate::hud::vision() as usize).min(3)].to_string()
                    } else if self.feel[i] {
                        "ON".into()
                    } else {
                        "OFF".into()
                    };
                    v.rows.push((n.to_string(), value, self.sel == 4 + i));
                }
                let code = pixbots_build::lang::current();
                let language = pixbots_build::lang::available().into_iter().find(|l| l.0 == code).map_or(code, |l| l.1);
                v.rows.push(("LANGUAGE".into(), language, self.sel == 4 + FEEL));
                v.rows.push(("BACK".into(), String::new(), self.sel == 5 + FEEL));
                v.hint = "LEFT RIGHT CHANGE   ESC BACK".into();
            }
            Page::Keys => {
                v.title = "KEYS".into();
                let acts = rebindable();
                let first = self.sel.saturating_sub(WINDOW - 1).min((acts.len() + 2).saturating_sub(WINDOW));
                for i in first..(acts.len() + 2).min(first + WINDOW) {
                    let row = if i < acts.len() {
                        let a = acts[i];
                        let key = if self.rebinding == Some(a) { "PRESS A KEY".to_string() } else { b.key_for(a).map_or("-".to_string(), key_name) };
                        (a.label().to_uppercase(), key, i == self.sel)
                    } else if i == acts.len() {
                        ("RESET ALL TO DEFAULT".to_string(), String::new(), i == self.sel)
                    } else {
                        ("BACK".to_string(), String::new(), i == self.sel)
                    };
                    v.rows.push(row);
                }
                v.hint = if self.rebinding.is_some() { "PRESS THE NEW KEY   ESC CANCEL".into() } else { "ENTER REBIND   ESC BACK".into() };
            }
        }
        v
    }

    fn go(&mut self, page: Page) {
        self.page = page;
        self.sel = 0;
        self.note.clear();
    }

    /// A key went down while the menu is open.
    pub fn key(&mut self, code: KeyCode, b: &mut Bindings, sens: &mut f32) -> Outcome {
        use KeyCode::*;
        if let Some(a) = self.rebinding {
            self.rebinding = None;
            if code == Escape {
                self.note = "cancelled".into();
                return Outcome::Nothing;
            }
            return match b.bind(a, code) {
                Ok(()) => {
                    self.note = format!("{} is now {}", a.label().to_lowercase(), key_name(code));
                    Outcome::KeysChanged
                }
                Err(other) => {
                    b.swap(a, other);
                    self.note = format!("{} was {}'s: they swapped", key_name(code), other.label().to_lowercase());
                    Outcome::KeysChanged
                }
            };
        }
        let n = self.rows();
        match code {
            ArrowUp => self.sel = (self.sel + n - 1) % n,
            ArrowDown => self.sel = (self.sel + 1) % n,
            ArrowLeft | ArrowRight if self.page == Page::Settings && self.sel == 0 => {
                let d = if code == ArrowLeft { -SENS_STEP } else { SENS_STEP };
                *sens = (*sens + d).clamp(SENS_MIN, SENS_MAX);
            }
            ArrowLeft | ArrowRight if self.page == Page::Settings && (1..=3).contains(&self.sel) => {
                let d = if code == ArrowLeft { -VOLUME_STEP } else { VOLUME_STEP };
                let v = &mut self.volumes[self.sel - 1];
                *v = ((*v + d) * 10.0).round() / 10.0;
                *v = v.clamp(0.0, 1.0);
                return Outcome::VolumesChanged;
            }
            ArrowLeft | ArrowRight if self.page == Page::Settings && self.sel == 4 + FEEL => {
                self.next_language(code == ArrowRight);
                return Outcome::FeelChanged;
            }
            ArrowLeft | ArrowRight if self.page == Page::Settings && (4..4 + FEEL).contains(&self.sel) => {
                self.switch(self.sel - 4, code == ArrowRight);
                return Outcome::FeelChanged;
            }
            Delete | Backspace if self.page == Page::Load && self.sel < self.saves.len() => {
                let i = self.sel;
                self.deleted = Some(self.saves.remove(i).0);
                self.sel = self.sel.min(self.saves.len());
                return Outcome::DeleteSlot(i);
            }
            Escape => match self.page {
                Page::Pause => return Outcome::Resume,
                Page::Settings | Page::Load if self.from_title => return Outcome::Resume,
                Page::Keys if self.from_title => self.go(Page::Settings),
                _ => self.go(Page::Pause),
            },
            Enter | Space => match (self.page, self.sel) {
                (Page::Pause, 0) => return Outcome::Resume,
                (Page::Pause, 1) => return Outcome::Save,
                (Page::Pause, 2) => self.go(Page::Load),
                (Page::Load, i) if i < self.saves.len() => return Outcome::LoadSlot(i),
                (Page::Load, _) if self.from_title => return Outcome::Resume,
                (Page::Load, _) => self.go(Page::Pause),
                (Page::Pause, 3) => self.go(Page::Settings),
                (Page::Pause, 4) => self.go(Page::Keys),
                (Page::Pause, 5) => return Outcome::MainMenu,
                (Page::Pause, 6) => return Outcome::SaveFeedback,
                (Page::Pause, _) => return Outcome::Quit,
                (Page::Settings, i) if i == 4 + FEEL => {
                    self.next_language(true);
                    return Outcome::FeelChanged;
                }
                (Page::Settings, i) if (4..4 + FEEL).contains(&i) => {
                    self.switch(i - 4, true);
                    return Outcome::FeelChanged;
                }
                (Page::Settings, i) if i == 5 + FEEL && self.from_title => return Outcome::Resume,
                (Page::Settings, i) if i == 5 + FEEL => self.go(Page::Pause),
                (Page::Settings, _) => {}
                (Page::Keys, i) => {
                    let acts = rebindable();
                    if i < acts.len() {
                        self.rebinding = Some(acts[i]);
                        self.note.clear();
                    } else if i == acts.len() {
                        *b = Bindings::default();
                        self.note = "every key is back to its default".into();
                        return Outcome::KeysChanged;
                    } else {
                        self.go(Page::Pause);
                    }
                }
            },
            _ => {}
        }
        Outcome::Nothing
    }

    /// Activate a menu row clicked by the mouse (`x_frac` in `0.0..=1.0` across the row).
    pub fn click(&mut self, row: usize, x_frac: f32, b: &mut Bindings, sens: &mut f32) -> Outcome {
        let n = self.rows();
        if row >= n {
            return Outcome::Nothing;
        }
        self.sel = row;
        if self.page == Page::Settings && row <= 3 {
            let code = if x_frac < 0.5 { KeyCode::ArrowLeft } else { KeyCode::ArrowRight };
            return self.key(code, b, sens);
        }
        self.key(KeyCode::Enter, b, sens)
    }
}

impl Default for Menu {
    fn default() -> Self {
        Menu::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use KeyCode::*;

    fn press(m: &mut Menu, b: &mut Bindings, s: &mut f32, keys: &[KeyCode]) -> Outcome {
        let mut last = Outcome::Nothing;
        for k in keys {
            last = m.key(*k, b, s);
        }
        last
    }

    #[test]
    fn the_pause_page_resumes_quits_and_opens_the_others_and_esc_steps_back() {
        let (mut m, mut b, mut s) = (Menu::new(), Bindings::default(), 5.0);
        assert_eq!(press(&mut m, &mut b, &mut s, &[Enter]), Outcome::Resume, "the first row is resume");
        assert_eq!(press(&mut m, &mut b, &mut s, &[Escape]), Outcome::Resume);
        assert_eq!(press(&mut m, &mut b, &mut s, &[ArrowDown, Enter]), Outcome::Save, "the second row saves");
        assert_eq!(press(&mut m, &mut b, &mut s, &[ArrowDown, Enter]), Outcome::Nothing, "the third opens the saves");
        assert_eq!(m.page, Page::Load);
        assert_eq!(press(&mut m, &mut b, &mut s, &[Enter]), Outcome::Nothing, "with no saves only BACK is there");
        assert_eq!(m.page, Page::Pause);
        m.saves = vec![("auto".into(), "AUTOSAVE".into()), ("save-1".into(), "SAVE".into())];
        assert_eq!(press(&mut m, &mut b, &mut s, &[ArrowDown, ArrowDown, Enter, ArrowDown, Enter]), Outcome::LoadSlot(1));
        assert_eq!(press(&mut m, &mut b, &mut s, &[Delete]), Outcome::DeleteSlot(1));
        assert_eq!(m.saves.len(), 1);
        press(&mut m, &mut b, &mut s, &[Escape]);
        assert_eq!(press(&mut m, &mut b, &mut s, &[ArrowDown, ArrowDown, ArrowDown, Enter]), Outcome::Nothing);
        assert_eq!(m.page, Page::Settings);
        assert_eq!(press(&mut m, &mut b, &mut s, &[Escape]), Outcome::Nothing);
        assert_eq!(m.page, Page::Pause);
        assert_eq!(press(&mut m, &mut b, &mut s, &[ArrowUp, Enter]), Outcome::Quit, "up from the top wraps to quit");
        // the settings page opened from the main menu closes on Esc instead of showing the pause page
        let mut t = Menu::settings_only();
        assert_eq!(press(&mut t, &mut b, &mut s, &[Escape]), Outcome::Resume);
    }

    #[test]
    fn sensitivity_steps_and_stops_at_its_limits() {
        let (mut m, mut b, mut s) = (Menu::new(), Bindings::default(), 1.5);
        press(&mut m, &mut b, &mut s, &[ArrowDown, ArrowDown, ArrowDown, Enter, ArrowRight]); // past save and load to settings
        assert!((s - 1.6).abs() < 1e-5, "{s}");
        for _ in 0..100 {
            press(&mut m, &mut b, &mut s, &[ArrowRight]);
        }
        assert_eq!(s, SENS_MAX);
        for _ in 0..100 {
            press(&mut m, &mut b, &mut s, &[ArrowLeft]);
        }
        assert_eq!(s, SENS_MIN);
    }

    #[test]
    fn the_volume_sliders_step_clamp_and_report() {
        let (mut m, mut b, mut s) = (Menu::new(), Bindings::default(), 1.5);
        m.volumes = [0.5, 1.0, 1.0];
        press(&mut m, &mut b, &mut s, &[ArrowDown, ArrowDown, ArrowDown, Enter, ArrowDown]); // settings, the master slider
        assert_eq!(press(&mut m, &mut b, &mut s, &[ArrowLeft]), Outcome::VolumesChanged);
        assert!((m.volumes[0] - 0.4).abs() < 1e-5, "{:?}", m.volumes);
        for _ in 0..20 {
            press(&mut m, &mut b, &mut s, &[ArrowLeft]);
        }
        assert_eq!(m.volumes[0], 0.0);
        press(&mut m, &mut b, &mut s, &[ArrowDown, ArrowRight]);
        assert_eq!(m.volumes[1], 1.0, "music stays at full");
        assert_eq!(m.volumes[2], 1.0);
        let v = m.view(&b, s);
        assert!(v.rows.iter().any(|r| r.0 == "MASTER VOLUME" && r.1 == "0%"));
        assert_eq!(v.rows.len(), 4 + FEEL + 2);
        assert!((s - 1.5).abs() < 1e-5, "the sensitivity is untouched");
        // the feel switches toggle with Left, Right or Enter
        press(&mut m, &mut b, &mut s, &[ArrowDown]); // the effects slider, then the first feel switch
        assert_eq!(press(&mut m, &mut b, &mut s, &[ArrowDown, ArrowRight]), Outcome::FeelChanged);
        let mut first_off = FEEL_DEFAULTS;
        first_off[0] = false;
        assert_eq!(m.feel, first_off);
        assert_eq!(press(&mut m, &mut b, &mut s, &[Enter]), Outcome::FeelChanged);
        assert_eq!(m.feel, FEEL_DEFAULTS);
        let mut keys = vec![ArrowDown; FEEL + 1];
        keys.push(Enter);
        press(&mut m, &mut b, &mut s, &keys);
        assert_eq!(m.page, Page::Pause, "BACK is the last row");
    }

    #[test]
    fn rebinding_takes_the_next_key_swaps_on_a_conflict_cancels_on_escape_and_resets() {
        let (mut m, mut b, mut s) = (Menu::new(), Bindings::default(), 5.0);
        press(&mut m, &mut b, &mut s, &[ArrowDown, ArrowDown, ArrowDown, ArrowDown, Enter]);
        assert_eq!(m.page, Page::Keys);
        let first = rebindable()[0];
        assert_eq!(first, Action::Forward);
        assert_eq!(press(&mut m, &mut b, &mut s, &[Enter, KeyP]), Outcome::KeysChanged);
        assert_eq!(b.key_for(Action::Forward), Some(KeyP));
        // the second action (Back) takes Forward's new key: they swap
        let second = rebindable()[1];
        let before = b.key_for(second);
        assert_eq!(press(&mut m, &mut b, &mut s, &[ArrowDown, Enter, KeyP]), Outcome::KeysChanged);
        assert_eq!(b.key_for(second), Some(KeyP));
        assert_eq!(b.key_for(Action::Forward), before, "Forward got Back's old key");
        assert_eq!(press(&mut m, &mut b, &mut s, &[Enter, Escape]), Outcome::Nothing);
        assert_eq!(b.key_for(second), Some(KeyP), "escape leaves it alone");
        // jump to RESET (second last) and press it
        let n = rebindable().len();
        m.sel = n;
        assert_eq!(press(&mut m, &mut b, &mut s, &[Enter]), Outcome::KeysChanged);
        assert_eq!(b.key_for(Action::Forward), Some(KeyW));
    }

    #[test]
    fn keys_read_as_short_names_and_the_page_scrolls_to_the_selection() {
        assert_eq!([KeyW, ShiftLeft, Digit3, F1, Space].map(key_name), ["W", "SHIFT L", "3", "F1", "SPACE"]);
        let (mut m, b) = (Menu::new(), Bindings::default());
        m.page = Page::Keys;
        m.sel = rebindable().len() + 1;
        let v = m.view(&b, 5.0);
        assert_eq!(v.rows.len(), WINDOW);
        assert!(v.rows.last().unwrap().2 && v.rows.last().unwrap().0 == "BACK", "the window follows the selection to the end");
        assert!(rebindable().iter().all(|a| !format!("{a:?}").starts_with("Debug")));
    }
}
