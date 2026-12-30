//! Abstract input actions and a remappable binding table. The game only ever asks "is Action X held?"; which key (or, later,
//! which gamepad button) is bound is data. The Keys settings page edits this table (egui UI lands in P1).

use winit::keyboard::KeyCode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Forward,
    Back,
    StrafeLeft,
    StrafeRight,
    TurnLegsLeft,
    TurnLegsRight,
    Fire1,
    Fire2,
    GroupPrev,
    GroupNext,
    FireMode,
    Jumpjet,
    Brake,
    CameraNext,
    ToggleGarage,
    FreeCam,
    TorsoLock,
    SensDown,
    SensUp,
    CycleBlockStyle,
    ToggleHud,
    HudColor,
    ThrottleMode,
    /// (was `AimMode`, on V: a new name, so that the V in an older keys.txt is not read back)
    FreeCursor,
    MouseCapture,
    Confirm,
    HealPulse,
    Cloak,
    Smoke,
    DroneOrders,
    UsePower,
    NextPower,
    CycleOptics,
    ToggleStats,
    Quit,
    Weapon1,
    Weapon2,
    Weapon3,
    Weapon4,
    TipJar,
    Stamp,
    PhotoMode,
    DebugLoot,
    DebugUp,
    DebugDown,
    DebugLeft,
    DebugRight,
    DebugGrantTile,
    DebugGrantPart,
    DebugMakerPrev,
    DebugMakerNext,
    DebugSlotPrev,
    DebugSlotNext,
}

pub const ALL_ACTIONS: [Action; 53] = [
    Action::Forward,
    Action::Back,
    Action::StrafeLeft,
    Action::StrafeRight,
    Action::TurnLegsLeft,
    Action::TurnLegsRight,
    Action::Fire1,
    Action::Fire2,
    Action::GroupPrev,
    Action::GroupNext,
    Action::FireMode,
    Action::Jumpjet,
    Action::Brake,
    Action::CameraNext,
    Action::ToggleGarage,
    Action::FreeCam,
    Action::TorsoLock,
    Action::SensDown,
    Action::SensUp,
    Action::CycleBlockStyle,
    Action::ToggleHud,
    Action::HudColor,
    Action::ThrottleMode,
    Action::FreeCursor,
    Action::MouseCapture,
    Action::Confirm,
    Action::HealPulse,
    Action::Cloak,
    Action::Smoke,
    Action::DroneOrders,
    Action::UsePower,
    Action::NextPower,
    Action::CycleOptics,
    Action::ToggleStats,
    Action::Quit,
    Action::Weapon1,
    Action::Weapon2,
    Action::Weapon3,
    Action::Weapon4,
    Action::TipJar,
    Action::Stamp,
    Action::PhotoMode,
    Action::DebugLoot,
    Action::DebugUp,
    Action::DebugDown,
    Action::DebugLeft,
    Action::DebugRight,
    Action::DebugGrantTile,
    Action::DebugGrantPart,
    Action::DebugMakerPrev,
    Action::DebugMakerNext,
    Action::DebugSlotPrev,
    Action::DebugSlotNext,
];

impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Action::Forward => "Throttle forward",
            Action::Back => "Throttle back",
            Action::StrafeLeft => "Strafe left",
            Action::StrafeRight => "Strafe right",
            Action::TurnLegsLeft => "Turn legs left",
            Action::TurnLegsRight => "Turn legs right",
            Action::Fire1 => "Fire (active group)",
            Action::Fire2 => "Alpha strike (every weapon)",
            Action::GroupPrev => "Previous fire group",
            Action::GroupNext => "Next fire group",
            Action::FireMode => "Single / chain / group fire",
            Action::Jumpjet => "Jumpjet",
            Action::Brake => "Brake",
            Action::CameraNext => "Next camera",
            Action::ToggleGarage => "Garage / drive view",
            Action::FreeCam => "Free camera (mouse orbits, torso stops)",
            Action::TorsoLock => "Torso lock (A/D turn, Q/E strafe)",
            Action::SensDown => "Mouse sensitivity down",
            Action::SensUp => "Mouse sensitivity up",
            Action::CycleBlockStyle => "Cycle block style (cubes / hex slabs)",
            Action::ToggleHud => "Toggle HUD",
            Action::HudColor => "HUD colour (amber / green)",
            Action::ThrottleMode => "Throttle mode (engine power / direct)",
            Action::FreeCursor => "Free cursor aiming on / off (the torso keeps turning)",
            Action::MouseCapture => "Capture / release the mouse",
            Action::Confirm => "Confirm (start the next wave / restart)",
            Action::HealPulse => "Heal pulse (needs a Heal Beacon)",
            Action::Cloak => "Cloak on / off (needs a Cloak Generator)",
            Action::Smoke => "Drop smoke (needs a Smoke Grenade)",
            Action::DroneOrders => "Drone orders: follow, guard here, attack",
            Action::UsePower => "Use the selected power-up",
            Action::NextPower => "Select the next power-up",
            Action::CycleOptics => "Cycle optics tier (debug until optics are a garage module)",
            Action::ToggleStats => "Toggle stats overlay",
            Action::Quit => "Quit",
            Action::Weapon1 => "Weapon 1: kinetic",
            Action::Weapon2 => "Weapon 2: vortex",
            Action::Weapon3 => "Weapon 3: explosive",
            Action::Weapon4 => "Weapon 4: nuclear",
            Action::TipJar => "Tip jar: ask Frank for a tip",
            Action::Stamp => "\"I know this\" stamp: silence the last tip's topic",
            Action::PhotoMode => "Photo mode (the game pauses; Enter saves a picture)",
            Action::DebugLoot => "Debug loot panel (grant tiles and parts)",
            Action::DebugUp => "Debug panel: previous tile type",
            Action::DebugDown => "Debug panel: next tile type",
            Action::DebugLeft => "Debug panel: lower rarity",
            Action::DebugRight => "Debug panel: higher rarity",
            Action::DebugGrantTile => "Debug panel: grant the selected tile",
            Action::DebugGrantPart => "Debug panel: grant a part of the selected rarity, maker and slot",
            Action::DebugMakerPrev => "Debug panel: previous maker for parts (any, or one of the eight)",
            Action::DebugMakerNext => "Debug panel: next maker for parts",
            Action::DebugSlotPrev => "Debug panel: previous slot for parts (any, or one)",
            Action::DebugSlotNext => "Debug panel: next slot for parts",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Bindings {
    /// One key per action (a second slot per action comes with the Keys page).
    keys: Vec<(Action, KeyCode)>,
}

impl Default for Bindings {
    fn default() -> Self {
        Self {
            keys: vec![
                (Action::Forward, KeyCode::KeyW),
                (Action::Back, KeyCode::KeyS),
                (Action::StrafeLeft, KeyCode::KeyA),
                (Action::StrafeRight, KeyCode::KeyD),
                (Action::TurnLegsLeft, KeyCode::KeyQ),
                (Action::TurnLegsRight, KeyCode::KeyE),
                (Action::Fire1, KeyCode::Space),
                (Action::Fire2, KeyCode::KeyF),
                (Action::GroupPrev, KeyCode::BracketLeft),
                (Action::GroupNext, KeyCode::BracketRight),
                (Action::FireMode, KeyCode::Backslash),
                (Action::Jumpjet, KeyCode::ShiftLeft),
                (Action::Brake, KeyCode::KeyX),
                (Action::CameraNext, KeyCode::KeyK),
                (Action::ToggleGarage, KeyCode::Tab),
                (Action::FreeCam, KeyCode::F1),
                (Action::TorsoLock, KeyCode::KeyT),
                (Action::SensDown, KeyCode::Minus),
                (Action::SensUp, KeyCode::Equal),
                (Action::CycleBlockStyle, KeyCode::KeyM),
                (Action::ToggleHud, KeyCode::KeyH),
                (Action::HudColor, KeyCode::KeyC),
                (Action::ThrottleMode, KeyCode::KeyR),
                (Action::MouseCapture, KeyCode::F2),
                (Action::Confirm, KeyCode::Enter),
                (Action::HealPulse, KeyCode::KeyZ),
                (Action::Cloak, KeyCode::KeyB),
                (Action::Smoke, KeyCode::ControlLeft),
                (Action::DroneOrders, KeyCode::KeyN),
                (Action::UsePower, KeyCode::KeyG),
                (Action::NextPower, KeyCode::Digit5),
                (Action::CycleOptics, KeyCode::KeyO),
                (Action::ToggleStats, KeyCode::F3),
                (Action::Quit, KeyCode::Escape),
                (Action::Weapon1, KeyCode::Digit1),
                (Action::Weapon2, KeyCode::Digit2),
                (Action::Weapon3, KeyCode::Digit3),
                (Action::Weapon4, KeyCode::Digit4),
                (Action::TipJar, KeyCode::KeyY),
                (Action::Stamp, KeyCode::KeyU),
                (Action::PhotoMode, KeyCode::F9),
                (Action::DebugLoot, KeyCode::F4),
                (Action::DebugUp, KeyCode::ArrowUp),
                (Action::DebugDown, KeyCode::ArrowDown),
                (Action::DebugLeft, KeyCode::ArrowLeft),
                (Action::DebugRight, KeyCode::ArrowRight),
                (Action::DebugGrantTile, KeyCode::Insert),
                (Action::DebugGrantPart, KeyCode::Backspace),
                (Action::DebugMakerPrev, KeyCode::PageUp),
                (Action::DebugMakerNext, KeyCode::PageDown),
                (Action::DebugSlotPrev, KeyCode::Home),
                (Action::DebugSlotNext, KeyCode::End),
            ],
        }
    }
}

impl Bindings {
    pub fn key_for(&self, a: Action) -> Option<KeyCode> {
        self.keys.iter().find(|(x, _)| *x == a).map(|(_, k)| *k)
    }

    pub fn action_for(&self, k: KeyCode) -> Option<Action> {
        self.keys.iter().find(|(_, x)| *x == k).map(|(a, _)| *a)
    }

    /// Bind `key` to `action`. Returns `Err(other)` if the key is already used by a different action (nothing changes).
    pub fn bind(&mut self, action: Action, key: KeyCode) -> Result<(), Action> {
        if let Some(other) = self.action_for(key) {
            if other != action {
                return Err(other);
            }
        }
        match self.keys.iter_mut().find(|(a, _)| *a == action) {
            Some(slot) => slot.1 = key,
            None => self.keys.push((action, key)),
        }
        Ok(())
    }

    /// Swap two actions' keys: the Keys page offers this when a conflict is reported.
    pub fn swap(&mut self, a: Action, b: Action) {
        let (ka, kb) = (self.key_for(a), self.key_for(b));
        for slot in self.keys.iter_mut() {
            if slot.0 == a {
                if let Some(k) = kb {
                    slot.1 = k;
                }
            } else if slot.0 == b {
                if let Some(k) = ka {
                    slot.1 = k;
                }
            }
        }
    }
}

/// Every key a player can bind, for reading a saved table back (winit's key codes have no list or parser of their own).
const BINDABLE: &[KeyCode] = &[
    KeyCode::KeyA,
    KeyCode::KeyB,
    KeyCode::KeyC,
    KeyCode::KeyD,
    KeyCode::KeyE,
    KeyCode::KeyF,
    KeyCode::KeyG,
    KeyCode::KeyH,
    KeyCode::KeyI,
    KeyCode::KeyJ,
    KeyCode::KeyK,
    KeyCode::KeyL,
    KeyCode::KeyM,
    KeyCode::KeyN,
    KeyCode::KeyO,
    KeyCode::KeyP,
    KeyCode::KeyQ,
    KeyCode::KeyR,
    KeyCode::KeyS,
    KeyCode::KeyT,
    KeyCode::KeyU,
    KeyCode::KeyV,
    KeyCode::KeyW,
    KeyCode::KeyX,
    KeyCode::KeyY,
    KeyCode::KeyZ,
    KeyCode::Digit0,
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
    KeyCode::F1,
    KeyCode::F2,
    KeyCode::F3,
    KeyCode::F4,
    KeyCode::F5,
    KeyCode::F6,
    KeyCode::F7,
    KeyCode::F8,
    KeyCode::F9,
    KeyCode::F10,
    KeyCode::F11,
    KeyCode::F12,
    KeyCode::ArrowUp,
    KeyCode::ArrowDown,
    KeyCode::ArrowLeft,
    KeyCode::ArrowRight,
    KeyCode::Space,
    KeyCode::Enter,
    KeyCode::Tab,
    KeyCode::Escape,
    KeyCode::Backspace,
    KeyCode::CapsLock,
    KeyCode::ShiftLeft,
    KeyCode::ShiftRight,
    KeyCode::ControlLeft,
    KeyCode::ControlRight,
    KeyCode::AltLeft,
    KeyCode::AltRight,
    KeyCode::Backquote,
    KeyCode::Minus,
    KeyCode::Equal,
    KeyCode::BracketLeft,
    KeyCode::BracketRight,
    KeyCode::Semicolon,
    KeyCode::Quote,
    KeyCode::Comma,
    KeyCode::Period,
    KeyCode::Slash,
    KeyCode::Backslash,
    KeyCode::Insert,
    KeyCode::Delete,
    KeyCode::Home,
    KeyCode::End,
    KeyCode::PageUp,
    KeyCode::PageDown,
    KeyCode::Numpad0,
    KeyCode::Numpad1,
    KeyCode::Numpad2,
    KeyCode::Numpad3,
    KeyCode::Numpad4,
    KeyCode::Numpad5,
    KeyCode::Numpad6,
    KeyCode::Numpad7,
    KeyCode::Numpad8,
    KeyCode::Numpad9,
    KeyCode::NumpadAdd,
    KeyCode::NumpadSubtract,
    KeyCode::NumpadMultiply,
    KeyCode::NumpadDivide,
    KeyCode::NumpadEnter,
    KeyCode::NumpadDecimal,
];

/// A key from the name it is saved under (its `Debug` name: `KeyW`, `ShiftLeft`).
pub fn key_from_name(name: &str) -> Option<KeyCode> {
    BINDABLE.iter().copied().find(|k| format!("{k:?}") == name)
}

impl Bindings {
    /// The table as text, one `Action=Key` line each, for `<data>/keys.txt`.
    pub fn encode(&self) -> String {
        self.keys.iter().map(|(a, k)| format!("{a:?}={k:?}\n")).collect()
    }

    /// Read a saved table over this one: unknown actions, unknown keys and keys already taken by another action are skipped, so a damaged file
    /// cannot leave the game without its controls.
    pub fn apply_text(&mut self, text: &str) {
        for line in text.lines() {
            let Some((a, k)) = line.split_once('=') else { continue };
            let (Some(action), Some(key)) = (ALL_ACTIONS.iter().copied().find(|x| format!("{x:?}") == a.trim()), key_from_name(k.trim())) else { continue };
            let _ = self.bind(action, key);
        }
    }
}

/// Which actions are held right now.
#[derive(Default, Clone, Copy)]
pub struct HeldActions(u64);

impl HeldActions {
    fn bit(a: Action) -> u64 {
        1 << (a as u32)
    }
    pub fn set(&mut self, a: Action, down: bool) {
        if down {
            self.0 |= Self::bit(a);
        } else {
            self.0 &= !Self::bit(a);
        }
    }
    pub fn held(&self, a: Action) -> bool {
        self.0 & Self::bit(a) != 0
    }
    /// -127, 0 or 127 from a negative and a positive action.
    pub fn axis(&self, neg: Action, pos: Action) -> i8 {
        (self.held(pos) as i8 - self.held(neg) as i8) * 127
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_action_but_the_free_cursor_has_a_default_key_and_no_two_share() {
        let b = Bindings::default();
        let mut seen: Vec<KeyCode> = Vec::new();
        assert_eq!(b.key_for(Action::FreeCursor), None, "pressed by accident it feels like a broken mouse");
        for a in ALL_ACTIONS.into_iter().filter(|a| *a != Action::FreeCursor) {
            let k = b.key_for(a).unwrap_or_else(|| panic!("{:?} unbound", a));
            assert!(!seen.contains(&k), "{:?} shares a key", a);
            seen.push(k);
        }
    }

    #[test]
    fn an_older_key_file_does_not_bring_the_free_cursor_back_but_a_chosen_key_is_kept() {
        let mut b = Bindings::default();
        b.apply_text("AimMode=KeyV\nForward=KeyW\n");
        assert_eq!(b.action_for(KeyCode::KeyV), None);
        b.bind(Action::FreeCursor, KeyCode::KeyV).unwrap();
        let mut c = Bindings::default();
        c.apply_text(&b.encode());
        assert_eq!(c.key_for(Action::FreeCursor), Some(KeyCode::KeyV));
    }

    #[test]
    fn conflicting_bind_is_rejected_and_changes_nothing() {
        let mut b = Bindings::default();
        assert_eq!(b.bind(Action::Fire2, KeyCode::KeyW), Err(Action::Forward));
        assert_eq!(b.key_for(Action::Fire2), Some(KeyCode::KeyF));
    }

    #[test]
    fn rebinding_works_and_swap_exchanges_keys() {
        let mut b = Bindings::default();
        assert_eq!(b.bind(Action::Jumpjet, KeyCode::KeyL), Ok(()));
        assert_eq!(b.action_for(KeyCode::KeyL), Some(Action::Jumpjet));
        b.swap(Action::Forward, Action::Back);
        assert_eq!(b.key_for(Action::Forward), Some(KeyCode::KeyS));
        assert_eq!(b.key_for(Action::Back), Some(KeyCode::KeyW));
    }

    #[test]
    fn held_axis() {
        let mut h = HeldActions::default();
        h.set(Action::Forward, true);
        assert_eq!(h.axis(Action::Back, Action::Forward), 127);
        h.set(Action::Back, true);
        assert_eq!(h.axis(Action::Back, Action::Forward), 0);
    }

    #[test]
    fn a_saved_table_reads_back_and_a_damaged_one_changes_nothing_it_should_not() {
        let mut b = Bindings::default();
        b.bind(Action::Forward, KeyCode::KeyP).unwrap();
        let text = b.encode();
        let mut c = Bindings::default();
        c.apply_text(&text);
        assert_eq!(c.key_for(Action::Forward), Some(KeyCode::KeyP));
        assert_eq!(c.key_for(Action::Back), Some(KeyCode::KeyS), "untouched actions keep their keys");
        let mut d = Bindings::default();
        d.apply_text("Nonsense=KeyA\nForward=NoSuchKey\nno equals sign\nBack=KeyW\n");
        assert_eq!(d.key_for(Action::Forward), Some(KeyCode::KeyW), "a conflicting line is skipped");
        assert_eq!(d.key_for(Action::Back), Some(KeyCode::KeyS));
        assert!(BINDABLE.iter().all(|k| key_from_name(&format!("{k:?}")) == Some(*k)), "every bindable key round-trips");
    }
}
