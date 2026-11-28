//! Gamepads (gilrs; from the road map, 2026-11-28). The first pad connected drives the same actions as the keyboard: its buttons and sticks
//! turn into held actions, the right stick into look movement like the mouse's, and Back into the garage switch. Keyboard and pad work at once.
//!
//! | pad | does |
//! |---|---|
//! | left stick | throttle (up, down) and strafe |
//! | right stick | aim the torso |
//! | right trigger / left trigger | fire / alpha strike |
//! | right / left bumper | next / previous fire group |
//! | A / B / X / Y | jumpjets / brake / heal / cloak |
//! | left / right stick click | smoke / use the power-up |
//! | d-pad left, right / up / down | turn the legs / next power-up / drone orders |
//! | Start / Back | start the wave / the garage |
use crate::actions::Action;
use gilrs::{Axis, Button, Gilrs};

/// Stick travel below this is ignored; past `PRESS` a stick counts as a held direction.
pub const DEAD: f32 = 0.15;
pub const PRESS: f32 = 0.45;
/// Look speed: pixels of mouse movement per frame at full right-stick travel.
pub const LOOK: f32 = 16.0;

/// What the pad wants this frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PadFrame {
    pub held: Vec<Action>,
    pub look: (f32, f32),
    /// Back was pressed this frame (the garage switch).
    pub garage: bool,
}

pub struct Pad {
    gilrs: Option<Gilrs>,
    back_was: bool,
}

/// The actions a pad state holds, and the look it gives (pure: the mapping, tested without a pad).
pub fn map(pressed: &dyn Fn(Button) -> bool, axis: &dyn Fn(Axis) -> f32) -> (Vec<Action>, (f32, f32)) {
    let mut held = Vec::new();
    let (lx, ly) = (axis(Axis::LeftStickX), axis(Axis::LeftStickY));
    if ly > PRESS {
        held.push(Action::Forward);
    }
    if ly < -PRESS {
        held.push(Action::Back);
    }
    if lx > PRESS {
        held.push(Action::StrafeRight);
    }
    if lx < -PRESS {
        held.push(Action::StrafeLeft);
    }
    for (b, a) in [
        (Button::RightTrigger2, Action::Fire1),
        (Button::LeftTrigger2, Action::Fire2),
        (Button::RightTrigger, Action::GroupNext),
        (Button::LeftTrigger, Action::GroupPrev),
        (Button::South, Action::Jumpjet),
        (Button::East, Action::Brake),
        (Button::West, Action::HealPulse),
        (Button::North, Action::Cloak),
        (Button::LeftThumb, Action::Smoke),
        (Button::RightThumb, Action::UsePower),
        (Button::DPadLeft, Action::TurnLegsLeft),
        (Button::DPadRight, Action::TurnLegsRight),
        (Button::DPadUp, Action::NextPower),
        (Button::DPadDown, Action::DroneOrders),
        (Button::Start, Action::Confirm),
    ] {
        if pressed(b) {
            held.push(a);
        }
    }
    let dz = |v: f32| if v.abs() < DEAD { 0.0 } else { (v.abs() - DEAD) / (1.0 - DEAD) * v.signum() };
    let look = (dz(axis(Axis::RightStickX)) * LOOK, -dz(axis(Axis::RightStickY)) * LOOK);
    (held, look)
}

impl Pad {
    pub fn new() -> Pad {
        Pad { gilrs: Gilrs::new().ok(), back_was: false }
    }

    /// Drain the pad's events and read the first connected pad (nothing when there is none).
    pub fn poll(&mut self) -> PadFrame {
        let Some(g) = self.gilrs.as_mut() else { return PadFrame::default() };
        while g.next_event().is_some() {}
        let Some((_, pad)) = g.gamepads().find(|(_, p)| p.is_connected()) else { return PadFrame::default() };
        let (held, look) = map(&|b| pad.is_pressed(b), &|a| pad.value(a));
        let back = pad.is_pressed(Button::Select);
        let garage = back && !self.back_was;
        self.back_was = back;
        PadFrame { held, look, garage }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pad_maps_onto_the_keyboards_actions() {
        let (held, look) = map(&|b| matches!(b, Button::RightTrigger2 | Button::South), &|a| match a {
            Axis::LeftStickY => 0.9,
            Axis::RightStickX => 1.0,
            _ => 0.0,
        });
        assert!(held.contains(&Action::Forward) && held.contains(&Action::Fire1) && held.contains(&Action::Jumpjet));
        assert!(!held.contains(&Action::Back));
        assert!((look.0 - LOOK).abs() < 1e-4 && look.1 == 0.0, "full right stick: full look speed");
        let (idle, still) = map(&|_| false, &|_| 0.1);
        assert!(idle.is_empty() && still == (0.0, 0.0), "inside the dead zone nothing happens");
    }
}
