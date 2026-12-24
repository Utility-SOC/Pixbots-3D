//! The drive camera's zoom: the wheel, or the middle button held and slid (up is closer), brings the outside cameras nearer or takes them further off.
//! A quick tap of the middle button that does not slide is an alpha strike instead (the user, 2026-12-24).

use std::time::{Duration, Instant};

pub const NEAREST: f32 = 0.45;
pub const FURTHEST: f32 = 2.0;
/// A press shorter than this that moved less than `SLIDE_PX` is a tap.
const TAP: Duration = Duration::from_millis(200);
const SLIDE_PX: f32 = 6.0;

#[derive(Clone, Copy, Debug)]
struct Press {
    at: Instant,
    moved: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct DriveZoom {
    /// The camera's distance as a multiple of the standard one, this frame.
    pub now: f32,
    target: f32,
    press: Option<Press>,
    /// Changed by hand since it was last saved.
    unsaved: bool,
}

impl DriveZoom {
    pub fn new(zoom: f32) -> DriveZoom {
        let z = if zoom.is_finite() { zoom.clamp(NEAREST, FURTHEST) } else { 1.0 };
        DriveZoom { now: z, target: z, press: None, unsaved: false }
    }

    fn scale(&mut self, k: f32) {
        self.target = (self.target * k).clamp(NEAREST, FURTHEST);
        self.unsaved = true;
    }

    /// The wheel: up is closer.
    pub fn wheel(&mut self, lines: f32) {
        self.scale((-lines * 0.1).clamp(-0.7, 0.7).exp());
    }

    pub fn press(&mut self, at: Instant) {
        self.press = Some(Press { at, moved: 0.0 });
    }

    /// The mouse moved. While the button is down the movement is the zoom's (true) and must not turn the aim.
    pub fn motion(&mut self, dx: f32, dy: f32) -> bool {
        let Some(p) = self.press.as_mut() else { return false };
        let was = p.moved;
        p.moved += dx.abs() + dy.abs();
        if was > SLIDE_PX {
            self.scale((dy * 0.005).exp());
        }
        true
    }

    /// The button went up: true for a tap (fire everything once).
    pub fn release(&mut self, at: Instant) -> bool {
        self.press.take().is_some_and(|p| p.moved <= SLIDE_PX && at.saturating_duration_since(p.at) < TAP)
    }

    /// The window lost the mouse: no tap comes of it.
    pub fn cancel(&mut self) {
        self.press = None;
    }

    /// Ease toward the wanted distance. Returns the zoom to save, once it has settled after a change.
    pub fn step(&mut self, dt: f32) -> Option<f32> {
        self.now += (self.target - self.now) * (1.0 - (-12.0 * dt.max(0.0)).exp());
        if (self.now - self.target).abs() > 0.002 || self.press.is_some() {
            return None;
        }
        self.now = self.target;
        std::mem::take(&mut self.unsaved).then_some(self.target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quick_still_press_is_a_tap_and_a_slide_or_a_long_press_is_not() {
        let t = Instant::now();
        let tap = |moved: f32, ms: u64| {
            let mut z = DriveZoom::new(1.0);
            z.press(t);
            assert!(z.motion(moved, 0.0), "the button is down: the mouse does not turn the aim");
            z.release(t + Duration::from_millis(ms))
        };
        assert!(tap(0.0, 90) && tap(4.0, 190));
        assert!(!tap(30.0, 90) && !tap(0.0, 260));
        let mut z = DriveZoom::new(1.0);
        assert!(!z.motion(50.0, 50.0) && !z.release(t), "nothing pressed: the mouse aims, and there is no tap");
        z.press(t);
        z.cancel();
        assert!(!z.release(t));
    }

    #[test]
    fn sliding_up_and_rolling_up_come_closer_within_the_limits_and_the_result_is_saved_once() {
        let mut z = DriveZoom::new(1.0);
        z.press(Instant::now());
        z.motion(0.0, -10.0);
        for _ in 0..20 {
            z.motion(0.0, -5.0);
        }
        assert_eq!(z.step(0.1), None, "not while it is still sliding");
        z.release(Instant::now());
        let mut saved = Vec::new();
        for _ in 0..120 {
            saved.extend(z.step(1.0 / 60.0));
        }
        assert!(z.now < 0.75 && saved == [z.now], "{z:?} {saved:?}");
        for _ in 0..100 {
            z.wheel(1.0);
        }
        z.step(10.0);
        assert_eq!(z.now, NEAREST);
        for _ in 0..100 {
            z.wheel(-1.0);
        }
        z.step(10.0);
        assert_eq!(z.now, FURTHEST);
        assert_eq!(DriveZoom::new(f32::NAN).now, 1.0);
    }

    #[test]
    fn it_eases_instead_of_jumping() {
        let mut z = DriveZoom::new(1.0);
        z.wheel(-3.0);
        z.step(1.0 / 60.0);
        assert!(z.now > 1.0 && z.now < 1.2, "{}", z.now);
    }
}
