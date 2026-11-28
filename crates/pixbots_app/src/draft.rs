//! The per-run draft (EXEC_PLAN P4.3): after each wave cleared, three tiles are offered and the player keeps one (1, 2 or 3 on the table
//! while the wave is cleared). An offer nobody picked waits for the next breather instead of being replaced. The offer comes from the run's
//! seed and the wave, so a reload shows the same three.

use pixbots_sim::loot::{boosted_rarity, is_structural, MYTHIC, RARITY_NAMES, TILE_TYPES};
use pixbots_sim::LootTile;

/// The three tiles on offer after `wave` in the run with `seed`: three different kinds, no plumbing, at the wave's rarity band with the
/// usual chance of a step up. A Tractor Beam is only ever Mythic (the user, 2026-11-28), so below that it is passed over.
pub fn offer(seed: u64, wave: u32) -> [LootTile; 3] {
    let mut h = seed ^ (wave as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03;
    let mut next = || {
        h ^= h >> 33;
        h = h.wrapping_mul(0xFF51_AFD7_ED55_8CCD);
        h ^= h >> 33;
        h = h.wrapping_mul(0xC4CE_B9FE_1A85_EC53);
        h ^= h >> 33;
        (h >> 11) as f32 / (1u64 << 53) as f32
    };
    let base = band(wave);
    let mut out: Vec<LootTile> = Vec::new();
    let pool: Vec<&str> = TILE_TYPES.iter().copied().filter(|t| !is_structural(t)).collect();
    let mut guard = 0;
    while out.len() < 3 && guard < 200 {
        guard += 1;
        let kind = pool[((next() * pool.len() as f32) as usize).min(pool.len() - 1)];
        if out.iter().any(|t| t.tile_type == kind) {
            continue;
        }
        let rarity = boosted_rarity(base, wave, next(), next());
        if kind == "Tractor Beam" && rarity < MYTHIC {
            continue;
        }
        out.push(LootTile::new(kind, rarity));
    }
    while out.len() < 3 {
        out.push(LootTile::new("Amplifier", base));
    }
    [out[0].clone(), out[1].clone(), out[2].clone()]
}

/// The rarity a draft starts from on `wave` (the Splitter bands: Uncommon from 20, Rare from 50, Legendary from 100, Mythic from 150).
fn band(wave: u32) -> u8 {
    match wave {
        0..=19 => 0,
        20..=49 => 1,
        50..=99 => 2,
        100..=149 => 3,
        _ => MYTHIC,
    }
}

/// The card lines for the HUD: "1  RARE AMPLIFIER".
pub fn lines(tiles: &[LootTile; 3]) -> Vec<(String, u8)> {
    tiles.iter().enumerate().map(|(i, t)| (format!("{}  {} {}", i + 1, RARITY_NAMES[t.rarity.min(4) as usize], t.tile_type).to_uppercase(), t.rarity)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_offer_is_three_different_real_tiles_the_same_on_reload_and_better_later() {
        let a = offer(7, 3);
        assert_eq!(a, offer(7, 3), "the same seed and wave: the same offer");
        assert_ne!(a, offer(7, 4));
        assert!(a[0].tile_type != a[1].tile_type && a[1].tile_type != a[2].tile_type && a[0].tile_type != a[2].tile_type);
        for w in 1..200 {
            for t in offer(11, w) {
                assert!(!is_structural(&t.tile_type), "no plumbing");
                assert!(t.tile_type != "Tractor Beam" || t.rarity == MYTHIC, "a Tractor Beam is Mythic only");
                assert!(t.rarity >= band(w), "never below the wave's band");
            }
        }
        assert!(offer(3, 160).iter().all(|t| t.rarity == MYTHIC));
        assert_eq!(lines(&a).len(), 3);
    }
}
