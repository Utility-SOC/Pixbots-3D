//! Enemy bots built from real hex grids. The roster is G's demo builds (assassin, gunner, pyro, ranger, warden); as the waves climb, each one is
//! handed a growing stock of amplifiers and reflectors and its routing is rebuilt by the same auto-fill the player uses (`autofill::rebuild`), so
//! a late-wave enemy is the same design with better-routed, better-amplified weapons, never a different bot or a bigger number on a stat sheet.
//! Everything here is a pure function of (build, wave): no randomness, so it replays exactly.

use crate::autofill::{rebuild, StockItem};
use crate::model::Build;

/// The first wave whose enemies are routed with extra stock (before it they are exactly the designs as authored).
pub const FIRST_WAVE: u32 = 10;
/// Waves per step of the stock: the same enemies are reused inside a band, so the work is done once per band.
pub const BAND: u32 = 5;

/// The band a wave falls in (0 below `FIRST_WAVE`).
pub fn band_of(wave: u32) -> u32 {
    if wave < FIRST_WAVE { 0 } else { (wave - FIRST_WAVE) / BAND + 1 }
}

/// The stock an enemy is given in a band: amplifiers grow one per band to a ceiling, their rarity steps up through the game, reflectors come in
/// a few at a time (they are what lets a route wind and so pass more amplifiers).
pub fn stock_for_band(band: u32) -> Vec<StockItem> {
    if band == 0 {
        return Vec::new();
    }
    let amps = band.min(30);
    let rarity = ((band - 1) / 6).min(4) as u8;
    let reflectors = (1 + band / 3).min(10);
    vec![StockItem::new("Amplifier", rarity, amps), StockItem::new("Reflector", 0, reflectors)]
}

/// The enemy `base` as it appears in `wave`: below `FIRST_WAVE` it is untouched; after, its routing is rebuilt from scratch with the band's stock
/// (and it is kept as it was if the rebuild would not make its weapons stronger).
pub fn enemy_for_wave(base: &Build, wave: u32) -> Build {
    let band = band_of(wave);
    if band == 0 {
        return base.clone();
    }
    rebuild(base, None, &stock_for_band(band), None).build
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{flow, shots, Chassis};

    fn roster() -> Vec<(String, Build)> {
        let Ok(home) = std::env::var("HOME") else { return Vec::new() };
        ["assassin", "gunner", "pyro", "ranger", "warden"]
            .iter()
            .filter_map(|n| crate::load_build(&format!("{home}/pixbots/Pixbots-G/config/demo_builds/{n}.json")).ok().map(|b| (n.to_string(), b)))
            .collect()
    }

    fn volley(b: &Build) -> f32 {
        shots::mount_specs(b, &Chassis::standard(), &flow::simulate_build(b)).iter().map(|m| m.damage).sum()
    }

    #[test]
    fn bands_and_stock_grow_and_early_waves_are_untouched() {
        assert_eq!(band_of(1), 0);
        assert_eq!(band_of(9), 0);
        assert_eq!(band_of(10), 1);
        assert_eq!(band_of(14), 1);
        assert_eq!(band_of(15), 2);
        assert!(stock_for_band(0).is_empty());
        let count = |b: u32| stock_for_band(b).iter().map(|s| s.count).sum::<u32>();
        assert!(count(1) < count(5) && count(5) < count(20));
        assert!(stock_for_band(40).iter().all(|s| s.count <= 30), "ceilings hold");
        for (_, b) in roster() {
            assert_eq!(enemy_for_wave(&b, 5), b, "wave 5 is the design as authored");
        }
    }

    #[test]
    fn late_enemies_are_the_same_design_with_stronger_better_routed_weapons_and_it_is_deterministic() {
        let r = roster();
        if r.is_empty() {
            return; // G's demo builds are not on this machine
        }
        for (name, b) in &r {
            let t = std::time::Instant::now();
            let late = enemy_for_wave(b, 60);
            let ms = t.elapsed().as_millis();
            println!("{name}: volley {:.0} -> {:.0} at wave 60 ({ms} ms)", volley(b), volley(&late));
            assert!(volley(&late) >= volley(b) * 0.999, "{name} is never weaker");
            assert_eq!(late.parts.len(), b.parts.len());
            assert!(late.parts.iter().zip(&b.parts).all(|(l, o)| l.hexes == o.hexes && l.slot == o.slot), "same body");
            assert_eq!(late, enemy_for_wave(b, 60), "deterministic");
            assert!(ms < 20_000, "{name} took {ms} ms");
        }
    }
}
