//! Per-bot boosts and abilities for the game modes: what bought upgrades add, and four abilities any bot can use (the single-player
//! power-ups belong to bot 0 alone). Nothing here runs or changes anything until a boost is set or an ability used.

/// What a bot's upgrades give it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Boost {
    /// Damage dealt, as a multiplier.
    pub damage: f32,
    /// Damage taken, as a multiplier (armour).
    pub taken: f32,
    /// The chance a hit misses altogether, 0 to 1.
    pub evasion: f32,
    /// A shield that soaks damage first and refills after three quiet seconds.
    pub shield: f32,
}

impl Default for Boost {
    fn default() -> Self {
        Boost { damage: 1.0, taken: 1.0, evasion: 0.0, shield: 0.0 }
    }
}

/// The abilities a class can carry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ability {
    /// Three bombers carpet the line you aim along.
    AirStrike,
    /// More damage for a while.
    Overdrive,
    /// No damage taken for a few seconds.
    Bubble,
    /// Mends half of you and of every team mate close by.
    Repair,
}

/// Overdrive's and the bubble's lengths, and how close a team mate must be for a repair to reach.
pub const OVERDRIVE_TICKS: u32 = 8 * 60;
pub const BUBBLE_TICKS: u32 = 4 * 60;
pub const REPAIR_REACH: f32 = 40.0;

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Boosted {
    pub set: Boost,
    pub shield_now: f32,
    pub quiet: u32,
    pub overdrive: u32,
    pub bubble: u32,
}
