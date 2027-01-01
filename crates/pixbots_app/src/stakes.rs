//! What a loss costs (the owner, 2026-12-31: "Loss can cost me tiles from my haul/inventory"): a few loose tiles, named on the screen. Only ever from the
//! haul: never off the bot, never a maker's own tile, never the last of what a working bot cannot do without.

use pixbots_sim::{Difficulty, Haul, LootTile};

/// Tiles a lost run costs, by difficulty (`Difficulty::ALL`): fewer on the easy one.
pub const LOST_TILES: [u32; 6] = [1, 3, 3, 3, 3, 3];
/// A loss this early costs nothing.
pub const FREE_WAVES: u32 = 5;
/// A bot needs one of each of these to work: the haul's last one stays.
const NEEDED: [&str; 3] = ["Weapon Mount", "Missile Rack", "Microcore"];

/// How many tiles a loss on `wave` takes.
pub fn cost(d: Difficulty, wave: u32) -> u32 {
    if wave <= FREE_WAVES {
        return 0;
    }
    LOST_TILES[Difficulty::ALL.iter().position(|x| *x == d).unwrap_or(1)]
}

/// Whether a loss may take one of these from the haul. `own` is the tile the player's maker gives at the start of a run.
pub fn may_lose(haul: &Haul, t: &LootTile, own: Option<&str>) -> bool {
    let kind = t.tile_type.as_str();
    let makers = kind == "Heartwood Beacon" || (own == Some(kind) && t.rarity == pixbots_sim::loot::LEGENDARY);
    let count = || haul.tiles.iter().filter(|(x, _)| x.tile_type == kind).map(|(_, n)| *n).sum::<u32>();
    !makers && !pixbots_sim::loot::is_structural(kind) && !(NEEDED.contains(&kind) && count() <= 1)
}

/// Take `n` tiles out of the haul, each as likely as any other, and say which. The same run, wave and haul lose the same ones, so loading again changes nothing.
pub fn take(haul: &mut Haul, n: u32, seed: u64, own: Option<&str>) -> Vec<LootTile> {
    let mut lost = Vec::new();
    let mut h = seed ^ 0xA5A5_1F2E_3D4C_5B6A;
    for _ in 0..n {
        let open: Vec<(LootTile, u32)> = haul.tiles.iter().filter(|(t, n)| *n > 0 && may_lose(haul, t, own)).cloned().collect();
        let all: u64 = open.iter().map(|t| t.1 as u64).sum();
        if all == 0 {
            break;
        }
        h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        h ^= h >> 31;
        let mut at = h % all;
        let Some(t) = open.iter().find(|t| {
            let here = at < t.1 as u64;
            at = at.saturating_sub(t.1 as u64);
            here
        }) else {
            break;
        };
        if haul.take(&t.0) {
            lost.push(t.0.clone());
        }
    }
    lost
}

/// Tiles put up before a tournament to play for the champion kit (the owner, 2026-12-31: "I can even ante at the beginning of the tournament").
pub const ANTE: usize = 3;

/// The tiles the haul would put up: of the league's rarity or better, the plainest and most plentiful first. None when it has not got enough.
pub fn ante(haul: &Haul, league: u8, own: Option<&str>) -> Option<Vec<LootTile>> {
    let mut left = Haul { tiles: haul.tiles.clone(), ..Default::default() };
    let mut out = Vec::new();
    while out.len() < ANTE {
        let good = left.tiles.iter().filter(|(t, n)| *n > 0 && t.rarity >= league.min(4) && may_lose(&left, t, own));
        let t = good.min_by_key(|(t, n)| (t.rarity, t.level, std::cmp::Reverse(*n), t.tile_type.clone()))?.0.clone();
        left.take(&t);
        out.push(t);
    }
    Some(out)
}

/// A tile as the loss screen names it.
pub fn name(t: &LootTile) -> String {
    format!("{} {}", pixbots_sim::loot::RARITY_NAMES[t.rarity.min(4) as usize], t.tile_type).to_uppercase()
}

/// Several tiles in one line, the same ones counted: "2 RARE AMPLIFIER, 1 COMMON SPLITTER".
pub fn list(tiles: &[LootTile]) -> String {
    let mut seen: Vec<(String, u32)> = Vec::new();
    for t in tiles.iter().map(name) {
        match seen.iter_mut().find(|s| s.0 == t) {
            Some(s) => s.1 += 1,
            None => seen.push((t, 1)),
        }
    }
    seen.iter().map(|(t, n)| format!("{n} {t}")).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn haul() -> Haul {
        let mut h = Haul::default();
        for (kind, rarity, n) in [("Amplifier", 1, 6), ("Splitter", 0, 2), ("Weapon Mount", 2, 1), ("Cloak Generator", 3, 1), ("Heartwood Beacon", 3, 1)] {
            for _ in 0..n {
                h.give(LootTile::new(kind, rarity));
            }
        }
        h
    }

    #[test]
    fn a_loss_costs_a_few_tiles_fewer_on_easy_and_none_in_the_first_waves() {
        assert_eq!(Difficulty::ALL.map(|d| cost(d, FREE_WAVES)), [0; 6]);
        assert_eq!(cost(Difficulty::Easy, 6), 1);
        assert_eq!(cost(Difficulty::Medium, 6), 3);
    }

    #[test]
    fn what_is_taken_leaves_the_haul_and_nothing_else_does() {
        let (mut a, mut b) = (haul(), haul());
        let lost = take(&mut a, 3, 77, Some("Cloak Generator"));
        assert_eq!(lost.len(), 3);
        assert_eq!(a.tile_total(), haul().tile_total() - 3);
        assert_eq!(lost, take(&mut b, 3, 77, Some("Cloak Generator")), "a loaded run loses the same ones");
    }

    #[test]
    fn the_ante_is_of_the_leagues_rarity_or_better_and_never_what_a_bot_needs() {
        let h = haul();
        let names = |l: u8| ante(&h, l, Some("Cloak Generator")).map(|a| a.iter().map(name).collect::<Vec<_>>());
        assert_eq!(names(0).unwrap(), ["COMMON SPLITTER", "COMMON SPLITTER", "UNCOMMON AMPLIFIER"], "the plainest first");
        assert_eq!(list(&ante(&h, 0, Some("Cloak Generator")).unwrap()), "2 COMMON SPLITTER, 1 UNCOMMON AMPLIFIER");
        assert_eq!(names(1).unwrap(), ["UNCOMMON AMPLIFIER"; 3]);
        assert_eq!(names(2), None, "one rare gun, and it is the last one");
        assert_eq!(h, haul(), "asking takes nothing");
    }

    #[test]
    fn a_makers_tile_and_the_last_gun_are_never_taken() {
        for seed in 0..40 {
            let mut h = haul();
            let lost = take(&mut h, 99, seed, Some("Cloak Generator"));
            assert_eq!(lost.len(), 8, "only the amplifiers and splitters can go: {lost:?}");
            for kept in [("Weapon Mount", 2), ("Cloak Generator", 3), ("Heartwood Beacon", 3)] {
                assert!(h.count(&LootTile::new(kept.0, kept.1)) > 0, "{kept:?}");
            }
        }
        assert!(take(&mut Haul::default(), 3, 1, None).is_empty(), "an empty haul loses nothing");
    }
}
