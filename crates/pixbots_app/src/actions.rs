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
    Fire3,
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
    AimMode,
    MouseCapture,
    Confirm,
    HealPulse,
    Cloak,
    CycleOptics,
    ToggleStats,
    Quit,
    Weapon1,
    Weapon2,
    Weapon3,
    Weapon4,
    TipJar,
    Stamp,
    DebugLoot,
    DebugUp,
    DebugDown,
    DebugLeft,
    DebugRight,
    DebugGrantTile,
    DebugGrantPart,
}

pub const ALL_ACTIONS: [Action; 42] = [
    Action::Forward,
    Action::Back,
    Action::StrafeLeft,
    Action::StrafeRight,
    Action::TurnLegsLeft,
    Action::TurnLegsRight,
    Action::Fire1,
    Action::Fire2,
    Action::Fire3,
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
    Action::AimMode,
    Action::MouseCapture,
    Action::Confirm,
    Action::HealPulse,
    Action::Cloak,
    Action::CycleOptics,
    Action::ToggleStats,
    Action::Quit,
    Action::Weapon1,
    Action::Weapon2,
    Action::Weapon3,
    Action::Weapon4,
    Action::TipJar,
    Action::Stamp,
    Action::DebugLoot,
    Action::DebugUp,
    Action::DebugDown,
    Action::DebugLeft,
    Action::DebugRight,
    Action::DebugGrantTile,
    Action::DebugGrantPart,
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
            Action::Fire1 => "Fire group 1",
            Action::Fire2 => "Fire group 2",
            Action::Fire3 => "Fire group 3",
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
            Action::AimMode => "Aim mode (free cursor / aim point)",
            Action::MouseCapture => "Capture / release the mouse",
            Action::Confirm => "Confirm (start the next wave / restart)",
            Action::HealPulse => "Heal pulse (needs a Heal Beacon)",
            Action::Cloak => "Cloak on / off (needs a Cloak Generator)",
            Action::CycleOptics => "Cycle optics tier (debug until optics are a garage module)",
            Action::ToggleStats => "Toggle stats overlay",
            Action::Quit => "Quit",
            Action::Weapon1 => "Weapon 1: kinetic",
            Action::Weapon2 => "Weapon 2: vortex",
            Action::Weapon3 => "Weapon 3: explosive",
            Action::Weapon4 => "Weapon 4: nuclear",
            Action::TipJar => "Tip jar: ask Frank for a tip",
            Action::Stamp => "\"I know this\" stamp: silence the last tip's topic",
            Action::DebugLoot => "Debug loot panel (grant tiles and parts)",
            Action::DebugUp => "Debug panel: previous tile type",
            Action::DebugDown => "Debug panel: next tile type",
            Action::DebugLeft => "Debug panel: lower rarity",
            Action::DebugRight => "Debug panel: higher rarity",
            Action::DebugGrantTile => "Debug panel: grant the selected tile",
            Action::DebugGrantPart => "Debug panel: grant a part of the selected rarity",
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
                (Action::Fire3, KeyCode::KeyG),
                (Action::Jumpjet, KeyCode::ShiftLeft),
                (Action::Brake, KeyCode::KeyX),
                (Action::CameraNext, KeyCode::KeyK),
                (Action::ToggleGarage, KeyCode::Tab),
                (Action::FreeCam, KeyCode::F1),
                (Action::TorsoLock, KeyCode::KeyT),
                (Action::SensDown, KeyCode::BracketLeft),
                (Action::SensUp, KeyCode::BracketRight),
                (Action::CycleBlockStyle, KeyCode::KeyM),
                (Action::ToggleHud, KeyCode::KeyH),
                (Action::HudColor, KeyCode::KeyC),
                (Action::ThrottleMode, KeyCode::KeyR),
                (Action::AimMode, KeyCode::KeyV),
                (Action::MouseCapture, KeyCode::F2),
                (Action::Confirm, KeyCode::Enter),
                (Action::HealPulse, KeyCode::KeyZ),
                (Action::Cloak, KeyCode::KeyB),
                (Action::CycleOptics, KeyCode::KeyO),
                (Action::ToggleStats, KeyCode::F3),
                (Action::Quit, KeyCode::Escape),
                (Action::Weapon1, KeyCode::Digit1),
                (Action::Weapon2, KeyCode::Digit2),
                (Action::Weapon3, KeyCode::Digit3),
                (Action::Weapon4, KeyCode::Digit4),
                (Action::TipJar, KeyCode::KeyY),
                (Action::Stamp, KeyCode::KeyU),
                (Action::DebugLoot, KeyCode::F4),
                (Action::DebugUp, KeyCode::ArrowUp),
                (Action::DebugDown, KeyCode::ArrowDown),
                (Action::DebugLeft, KeyCode::ArrowLeft),
                (Action::DebugRight, KeyCode::ArrowRight),
                (Action::DebugGrantTile, KeyCode::Insert),
                (Action::DebugGrantPart, KeyCode::Backspace),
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
    fn every_action_has_a_default_key_and_no_two_share() {
        let b = Bindings::default();
        let mut seen: Vec<KeyCode> = Vec::new();
        for a in ALL_ACTIONS {
            let k = b.key_for(a).unwrap_or_else(|| panic!("{:?} unbound", a));
            assert!(!seen.contains(&k), "{:?} shares a key", a);
            seen.push(k);
        }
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
        assert_eq!(b.bind(Action::Jumpjet, KeyCode::KeyJ), Ok(()));
        assert_eq!(b.action_for(KeyCode::KeyJ), Some(Action::Jumpjet));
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
}
