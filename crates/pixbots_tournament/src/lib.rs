//! The championships, as pure data and rules (`docs/CHAMPIONSHIPS.md`). Nothing here knows about the sim, the renderer or the clock: the game asks for a round,
//! plays the player's match as a wave, and tells the tournament who won.

pub mod bracket;
pub mod prizes;
pub mod roster;
pub mod schedule;

pub use bracket::{Entry, Pairing, Round, Tournament};
pub use prizes::{award_for, Award, Fill, Prize, Slot, TileAward};
pub use roster::{roster_for, Competitor, PLAYER_ID};
pub use schedule::{info, tournament_after_wave, TournamentInfo, BRANDS, WAVES_PER_TOURNAMENT};

/// A small seeded generator (splitmix64), so a tournament is a pure function of its seed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed ^ 0xA5A5_5A5A_1234_5678)
    }
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// Uniform in [0, 1).
    pub fn f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / 16_777_216.0
    }
    /// Uniform integer in [0, n).
    pub fn below(&mut self, n: usize) -> usize {
        ((self.next_u64() >> 32) as usize * n) >> 32
    }
}
