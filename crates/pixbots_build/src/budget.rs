//! The point buy (the user, 2026-11-28: "add point buy for masochism"): on the masochism step ON A BUDGET every tile on the bot costs
//! points by rarity, and the bot may carry only so many, a budget that grows with the waves. The chassis' own plumbing is free.

use crate::model::Build;

/// What a tile costs by rarity: Common 1, Uncommon 2, Rare 4, Legendary 8, Mythic 16.
pub const COST: [u32; 5] = [1, 2, 4, 8, 16];

/// The points a build carries.
pub fn points(build: &Build) -> u32 {
    build
        .parts
        .iter()
        .flat_map(|p| p.tiles.iter().filter(move |t| !p.fixed_sinks.contains(&t.coord)))
        .filter(|t| !pixbots_sim::loot::is_structural(&t.tile_type))
        .map(|t| COST[(t.rarity as usize).min(4)])
        .sum()
}

/// The budget on `wave`: `BASE` points, and `PER_WAVE` more every wave.
pub const BASE: u32 = 30;
pub const PER_WAVE: u32 = 2;

pub fn budget(wave: u32) -> u32 {
    BASE + PER_WAVE * wave.saturating_sub(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_starter_fits_wave_one_and_a_full_mythic_bot_waits_till_about_wave_one_hundred() {
        let b = |f: &str| crate::load::load_build(&format!("../../config/builds/{f}.json")).unwrap();
        assert!(points(&b("starter")) <= budget(1), "{}", points(&b("starter")));
        let mythic = points(&b("mythic"));
        assert!(mythic > budget(25) && mythic > budget(75) && mythic <= budget(110), "{mythic}");
    }
}
