//! Extraction waves (G's `ExtractionMarker`, added here as a wave type next to "kill everything").
//!
//! On an extraction wave a countdown runs; when it ends a marker appears somewhere else on the table, and walking the bot into it ends the
//! wave. Killing every enemy still ends the wave early, as on any other. Everything is a pure function of the seeded "extract" stream and the
//! player's position, and nothing here is hashed unless an extraction is in play, so the default hashes do not move.

use pixbots_dmath::Det as _;
use crate::map::MapLayout;
use crate::rng::Rng;
use crate::hash::StateHasher;

/// Seconds of fighting before the marker appears.
pub const COUNTDOWN_SECONDS: f32 = 45.0;
/// How close (metres) the bot's centre must get to the marker.
pub const MARKER_RADIUS: f32 = 9.0;
/// The marker is at least this far (metres) from where the player is when it appears.
pub const MIN_DISTANCE: f32 = 90.0;
/// Seconds between reinforcement squads while the extraction marker is open (P2.9).
pub const REINFORCEMENT_SECONDS: f32 = 8.0;
/// Maximum number of reinforcement squads per extraction wave (P2.9).
pub const MAX_REINFORCEMENT_SQUADS: u8 = 4;

/// Which waves are extraction waves: every fourth one from wave 3 (3, 7, 11, ...). Tunable by playtest.
pub fn is_extraction_wave(wave: u32) -> bool {
    wave >= 3 && wave % 4 == 3
}

/// A spot on the table at least `MIN_DISTANCE` from `from` (when the table has one within 24 tries).
pub fn pick_marker(layout: &MapLayout, rng: &mut Rng, from: [f32; 2]) -> [f32; 2] {
    let mut best = layout.random_spot(rng);
    for _ in 0..24 {
        if (best[0] - from[0]).dhypot(best[1] - from[1]) >= MIN_DISTANCE {
            break;
        }
        best = layout.random_spot(rng);
    }
    best
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Extraction {
    /// Seconds until the marker appears (0 once it has).
    pub left: f32,
    /// Where the marker is, once it is up.
    pub marker: Option<[f32; 2]>,
}

impl Extraction {
    pub fn new() -> Extraction {
        Extraction { left: COUNTDOWN_SECONDS, marker: None }
    }

    pub fn with_countdown(mut self, secs: Option<f32>) -> Extraction {
        if let Some(s) = secs {
            self.left = s;
        }
        self
    }

    /// Count down; when the time is up pick the marker's spot (far enough from `from`, on the table).
    pub fn step(&mut self, dt: f32, layout: &MapLayout, rng: &mut Rng, from: [f32; 2]) {
        if self.marker.is_some() {
            return;
        }
        self.left = (self.left - dt).max(0.0);
        if self.left > 0.0 {
            return;
        }
        self.marker = Some(pick_marker(layout, rng, from));
    }

    /// The bot at `at` is inside the marker.
    pub fn reached(&self, at: [f32; 2]) -> bool {
        self.marker.map_or(false, |m| (at[0] - m[0]).dhypot(at[1] - m[1]) <= MARKER_RADIUS)
    }

    pub fn hash_into(&self, h: &mut StateHasher) {
        h.f32(self.left);
        if let Some(m) = self.marker {
            h.f32(m[0]);
            h.f32(m[1]);
        }
    }
}

impl Default for Extraction {
    fn default() -> Self {
        Extraction::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::SimRng;

    #[test]
    fn every_fourth_wave_from_three_is_an_extraction_wave() {
        let hits: Vec<u32> = (1..=16).filter(|w| is_extraction_wave(*w)).collect();
        assert_eq!(hits, vec![3, 7, 11, 15]);
    }

    #[test]
    fn the_marker_appears_when_the_countdown_ends_far_from_the_player_and_can_be_reached() {
        let layout = MapLayout::grid(2, 2);
        let mut rng = SimRng::new(5);
        let mut e = Extraction::new();
        let mut t = 0.0;
        while e.marker.is_none() {
            e.step(1.0 / 60.0, &layout, rng.stream("extract"), [0.0, 0.0]);
            t += 1.0 / 60.0;
            assert!(t < COUNTDOWN_SECONDS + 1.0, "it must appear");
        }
        assert!((t - COUNTDOWN_SECONDS).abs() < 0.1, "after the countdown");
        let m = e.marker.unwrap();
        assert!(m[0].dhypot(m[1]) >= MIN_DISTANCE, "away from the start");
        assert!(!e.reached([0.0, 0.0]) && e.reached(m));
    }
}
