//! From the hand to the aim: mouse (and pad) movement into the whole milliradians a command carries.

/// What the last ticks could not send: a command holds whole milliradians, and a slow hand moves less than one a tick.
#[derive(Default)]
pub(crate) struct HandTurn {
    rest: [f32; 2],
    mode: AimState,
}

/// What the hand is steering. When it changes, a left-over from before means nothing any more.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct AimState {
    pub(crate) free_camera: bool,
    pub(crate) torso_locked: bool,
    pub(crate) free_cursor: bool,
    pub(crate) garage: bool,
    pub(crate) captured: bool,
}

impl HandTurn {
    /// Told every tick what the hand steers now: a change drops the left-over.
    pub(crate) fn steering(&mut self, now: AimState) {
        if self.mode != now {
            *self = HandTurn { rest: [0.0; 2], mode: now };
        }
    }

    /// Mouse counts to milliradians of turn, right and up. The fraction waits for the next tick.
    pub(crate) fn turn(&mut self, moved: [f32; 2], sens: f32) -> [i16; 2] {
        let mut out = [0i16; 2];
        for k in 0..2 {
            let whole = moved[k] * sens + self.rest[k];
            let sent = whole.clamp(-30_000.0, 30_000.0).trunc();
            self.rest[k] = if whole.abs() < 30_000.0 { whole - sent } else { 0.0 };
            out[k] = sent as i16;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slow_hand_turns_as_far_as_its_counts_say() {
        for (count, want) in [(1.0, 50), (-1.0, -50), (3.0, 150)] {
            let mut h = HandTurn::default();
            let sum = (0..100).fold([0i32; 2], |s, _| {
                let t = h.turn([count, -count], 0.5);
                [s[0] + t[0] as i32, s[1] + t[1] as i32]
            });
            assert_eq!(sum, [want, -want], "100 ticks of {count} at 0.5");
        }
        // with the zoom held the setting is lower still, and nothing is lost there either
        let mut h = HandTurn::default();
        let sum: i32 = (0..1000).map(|_| h.turn([1.0, 0.0], 0.3)[0] as i32).sum();
        assert!((299..=300).contains(&sum), "{sum}");
    }

    #[test]
    fn a_left_over_is_dropped_when_the_hand_steers_something_else() {
        let on = AimState { captured: true, ..Default::default() };
        for other in [
            AimState { free_camera: true, ..on },
            AimState { torso_locked: true, ..on },
            AimState { free_cursor: true, ..on },
            AimState { garage: true, ..on },
            AimState { captured: false, ..on },
        ] {
            let mut h = HandTurn::default();
            h.steering(on);
            assert_eq!(h.turn([1.0, 1.0], 0.5), [0, 0]);
            h.steering(on);
            assert_eq!(h.rest, [0.5, 0.5], "the same steering keeps it");
            h.steering(other);
            assert_eq!(h.rest, [0.0, 0.0]);
        }
    }

    #[test]
    fn a_higher_sensitivity_turns_more_and_a_huge_movement_is_clamped() {
        let turn = |dx: f32, sens: f32| HandTurn::default().turn([dx, 0.0], sens)[0];
        assert_eq!((turn(100.0, 5.0), turn(-100.0, 5.0), turn(100.0, 2.0)), (500, -500, 200));
        let mut h = HandTurn::default();
        assert_eq!(h.turn([1e9, -1e9], 5.0), [30_000, -30_000]);
        assert_eq!(h.turn([0.0, 0.0], 5.0), [0, 0], "what did not fit is not sent later");
    }
}
