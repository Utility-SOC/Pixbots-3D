//! The stake before a tournament: tiles from the haul, put up by choice, to win more (the owner, 2027-01-01: "that is for tournaments, and optional (If you
//! ante you win more)"). A lost wave or run costs nothing. Never off the bot, never a maker's own tile, never the last of what a working bot cannot do without.

use pixbots_sim::{Haul, LootTile};

/// A bot needs one of each of these to work: the haul's last one stays.
const NEEDED: [&str; 3] = ["Weapon Mount", "Missile Rack", "Microcore"];

/// Whether one of these may be put up. `own` is the tile the player's maker gives at the start of a run.
pub fn may_stake(haul: &Haul, t: &LootTile, own: Option<&str>) -> bool {
    let kind = t.tile_type.as_str();
    let makers = t.makers || kind == "Heartwood Beacon" || (own == Some(kind) && t.rarity == pixbots_sim::loot::LEGENDARY);
    let count = || haul.tiles.iter().filter(|(x, _)| x.tile_type == kind).map(|(_, n)| *n).sum::<u32>();
    !makers && !pixbots_sim::loot::is_structural(kind) && !(NEEDED.contains(&kind) && count() <= 1)
}

/// Tiles put up before a tournament to play for the champion kit (the owner, 2026-12-31: "I can even ante at the beginning of the tournament").
pub const ANTE: usize = 3;
/// The worst place that still pays the stake back, with the extra tiles.
pub const PAID_PLACE: usize = 4;

/// What a stake brings at the end besides the tournament's own prizes: for the first four places the tiles back and as many again, one rarity above the
/// league's (Mythic at most); nothing below that, and the stake is gone.
pub fn winnings(stake: &[LootTile], place: usize, league: u8, seed: u32) -> Vec<LootTile> {
    if place > PAID_PLACE {
        return Vec::new();
    }
    const POOL: [&str; 6] = ["Weapon Mount", "Amplifier", "Accumulator", "Shield Generator", "Splitter", "Reflector"];
    let more = (0..stake.len()).map(|k| LootTile::new(POOL[(seed as usize % POOL.len() + k) % POOL.len()], (league + 1).min(4)));
    stake.iter().cloned().chain(more).collect()
}

/// The tiles the haul would put up: of the league's rarity or better, the plainest and most plentiful first. None when it has not got enough.
pub fn ante(haul: &Haul, league: u8, own: Option<&str>) -> Option<Vec<LootTile>> {
    let mut left = Haul { tiles: haul.tiles.clone(), ..Default::default() };
    let mut out = Vec::new();
    while out.len() < ANTE {
        let good = left.tiles.iter().filter(|(t, n)| *n > 0 && t.rarity >= league.min(4) && may_stake(&left, t, own));
        let t = good.min_by_key(|(t, n)| (t.rarity, t.level, std::cmp::Reverse(*n), t.tile_type.clone()))?.0.clone();
        left.take(&t);
        out.push(t);
    }
    Some(out)
}

/// A tile as the screens name it.
pub fn name(t: &LootTile) -> String {
    format!("{} {}", pixbots_sim::loot::RARITY_NAMES[t.rarity.min(4) as usize], t.name()).to_uppercase()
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

/// What the card that puts the tiles up says.
pub fn card_text(t: &[LootTile]) -> String {
    format!("TOP {PAID_PLACE}: THEY COME BACK WITH {ANTE} BETTER ONES. 1ST: THE KIT TOO. ELSE THEY ARE GONE: {}", list(t))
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
    fn a_stake_wins_more_in_the_first_four_places_and_is_gone_below() {
        let stake = vec![LootTile::new("Amplifier", 1); ANTE];
        for place in 1..=PAID_PLACE {
            let w = winnings(&stake, place, 1, 9);
            assert_eq!(w[..ANTE], stake[..], "place {place}: the stake comes back");
            assert_eq!(w.len(), 2 * ANTE);
            assert!(w[ANTE..].iter().all(|t| t.rarity == 2), "the extra ones are one rarity better");
        }
        assert!(winnings(&stake, PAID_PLACE + 1, 1, 9).is_empty());
        assert!(winnings(&[], 1, 1, 9).is_empty(), "nothing up, nothing more");
        assert!(winnings(&stake, 1, 4, u32::MAX)[ANTE..].iter().all(|t| t.rarity == 4), "Mythic is the top");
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
    fn a_makers_tile_and_the_last_gun_are_never_put_up() {
        let h = haul();
        let open: Vec<&str> = h.tiles.iter().filter(|(t, _)| may_stake(&h, t, Some("Cloak Generator"))).map(|(t, _)| t.tile_type.as_str()).collect();
        assert_eq!(open.len(), 2, "{open:?}");
        assert!(open.contains(&"Amplifier") && open.contains(&"Splitter"));
        assert_eq!(ante(&Haul::default(), 0, None), None, "an empty haul has nothing to put up");
    }
}
