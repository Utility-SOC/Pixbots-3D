//! A tournament's displacement budget (the user, 2026-11-28 and 29). Displacement is a bot's physical volume: the cubes its parts are
//! laid out in (`part_volumes`). A league's budget is the largest part the generator makes at the league's rarity for every slot, plus
//! the extra room of the largest torso one rarity up ("it should be able to be the largest uncommon"); a player whose parts are more
//! compact than the largest has room to spare elsewhere (a bigger head and arm instead of a bigger backpack). A generated full-Mythic
//! bot is never under the first league's budget (the user: Mythic displacement is always above the starter's Common).

use crate::model::{BodySlot, Build};

/// The seven body slots a bot is made of.
pub const SLOTS: [BodySlot; 7] =
    [BodySlot::Torso, BodySlot::LeftArm, BodySlot::RightArm, BodySlot::LeftLeg, BodySlot::RightLeg, BodySlot::Head, BodySlot::Backpack];

fn slot_index(s: BodySlot) -> usize {
    SLOTS.iter().position(|x| *x == s).unwrap_or(0)
}

/// A bot's displacement: the cubes of its parts (drones do not count), laid out on the standard chassis.
pub fn of(build: &Build) -> u32 {
    // each part measured the way the size table is (`partgen::volume_of`: a limb on the stock torso), so the budget compares like with like
    build.parts.iter().filter(|p| p.slot != BodySlot::Drone).map(|p| crate::partgen::volume_of(p) as u32).sum()
}

/// (smallest, largest) volume of each slot (torso, arms, legs, head, backpack) at each rarity: the generator's parts over every maker and
/// eight seeds, the stock (starter) parts counted at Common, and each largest above the rarity below's. Worked out once by
/// `measure_table` (run `cargo test -p pixbots_build --release -- --ignored measure_table` after a change to the generator and paste its
/// output here): measuring at a tournament's start took seconds.
const TABLE: [[(u32, u32); 5]; 7] = TABLE_DATA;

/// Measure the table (slow: over a thousand part layouts).
pub fn measure_table(seeds: u32) -> [[(u32, u32); 5]; 7] {
    let mut t = [[(u32::MAX, 0u32); 5]; 7];
    let vol = |p: crate::model::Part| crate::partgen::volume_of(&p) as u32;
    for (si, s) in SLOTS.iter().enumerate() {
        for r in 0u8..=4 {
            for maker in 0..crate::partgen::MAKER_NAMES.len() {
                for seed in 0..seeds {
                    let Some(p) = crate::partgen::generate(*s, r, maker, seed) else { continue };
                    let n = vol(p);
                    let e = &mut t[si][r as usize];
                    e.0 = e.0.min(n);
                    e.1 = e.1.max(n);
                }
            }
        }
    }
    // the stock parts (the starter's) are Common parts too
    if let Ok(starter) = crate::load::parse_build(include_str!("../../../config/builds/starter.json")) {
        for (slot, n) in starter.parts.iter().map(|p| (p.slot, crate::partgen::volume_of(p))) {
            if let Some(si) = SLOTS.iter().position(|x| *x == slot) {
                let e = &mut t[si][0];
                e.0 = e.0.min(n as u32);
                e.1 = e.1.max(n as u32);
            }
        }
    }
    for row in t.iter_mut() {
        for r in 1..5 {
            // (always a little more room than the rarity below: a built part's rarity is read from its size)
            row[r].1 = row[r].1.max(row[r - 1].1 + row[r - 1].1 / 16 + 1);
        }
    }
    t
}

fn table() -> &'static [[(u32, u32); 5]; 7] {
    &TABLE
}

/// The largest part of `slot` at `rarity`.
pub fn largest(slot: BodySlot, rarity: u8) -> u32 {
    table()[slot_index(slot)][rarity.min(4) as usize].1
}

/// The smallest part of `slot` at `rarity`.
pub fn smallest(slot: BodySlot, rarity: u8) -> u32 {
    table()[slot_index(slot)][rarity.min(4) as usize].0
}

/// A league's budget: the largest part of every slot at its rarity, and the room of the largest torso a step up.
pub fn budget(league_rarity: u8) -> u32 {
    let r = league_rarity.min(4);
    let all: u32 = SLOTS.iter().map(|s| largest(*s, r)).sum();
    all + largest(BodySlot::Torso, (r + 1).min(4)).saturating_sub(largest(BodySlot::Torso, r))
}

pub fn fits(build: &Build, league_rarity: u8) -> bool {
    of(build) <= budget(league_rarity)
}

/// Could the player make the bot fit from what they own? Each slot at the smaller of its fitted part and the smallest found part of that
/// slot (a found part's exact shape is not known until fitted: its rarity's smallest is taken). `owned` is (slot, rarity) of found parts.
pub fn can_fit(build: &Build, owned: &[(BodySlot, u8)], league_rarity: u8) -> bool {
    let least: u32 = SLOTS
        .iter()
        .map(|s| {
            let fitted = build.part(*s).map(|p| crate::partgen::volume_of(p) as u32);
            let found = owned.iter().filter(|(o, _)| o == s).map(|(_, r)| smallest(*s, *r)).min();
            match (fitted, found) {
                (Some(a), Some(b)) => a.min(b),
                (Some(a), None) | (None, Some(a)) => a,
                (None, None) => 0,
            }
        })
        .sum();
    least <= budget(league_rarity)
}

/// "Saddled with the spares" (the user, 2026-11-29): bare components from different makers, every part at the league's rarity and the
/// torso a step up (it fits by construction). The player builds them out with their own tiles and gets their own bot back after.
pub fn spares(league_rarity: u8, seed: u32) -> Build {
    let r = league_rarity.min(4);
    let mut h = seed.wrapping_mul(2_654_435_761) ^ 0x9E37_79B9;
    let parts = SLOTS
        .iter()
        .filter_map(|s| {
            h ^= h << 13;
            h ^= h >> 17;
            h ^= h << 5;
            let maker = (h % crate::partgen::MAKER_NAMES.len() as u32) as usize;
            let rarity = if *s == BodySlot::Torso { (r + 1).min(4) } else { r };
            crate::partgen::generate(*s, rarity, maker, seed ^ (*s as u32 * 7919))
        })
        .collect();
    Build { name: "The spares".into(), parts }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Prints the table to paste into `TABLE_DATA` (slow; run by hand in release after changing the generator).
    #[test]
    #[ignore]
    fn measure_table_and_compare() {
        let t = measure_table(8);
        println!("const TABLE_DATA: [[(u32, u32); 5]; 7] = {:?};", t);
        assert_eq!(t, TABLE, "the stored table is out of date: paste the line above");
    }

    #[test]
    fn the_starter_enters_the_first_league_full_mythic_never_does_and_the_spares_always_fit() {
        let starter = crate::load::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap();
        assert!(fits(&starter, 0), "the starter: {} of {}", of(&starter), budget(0));
        for l in 0..4u8 {
            assert!(budget(l + 1) > budget(l), "budgets climb");
        }
        // every generated full-Mythic bot is over the first league's budget, and every full-Common one under it
        for maker in 0..crate::partgen::MAKER_NAMES.len() {
            {
                let seed = 3u32;
                let at = |r: u8| Build { name: "b".into(), parts: SLOTS.iter().filter_map(|s| crate::partgen::generate(*s, r, maker, seed)).collect() };
                assert!(!fits(&at(4), 0), "maker {maker} seed {seed}: full Mythic {} under {}", of(&at(4)), budget(0));
                assert!(fits(&at(0), 0), "maker {maker} seed {seed}: full Common {} over {}", of(&at(0)), budget(0));
            }
        }
        for l in 0u8..=4 {
            let s = spares(l, 42);
            assert_eq!(s.parts.len(), 7, "a whole bot");
            assert!(fits(&s, l), "league {l}: the spares fit ({} of {})", of(&s), budget(l));
        }
    }
}

const TABLE_DATA: [[(u32, u32); 5]; 7] = [
    [(41, 80), (42, 125), (43, 145), (44, 155), (59, 165)],
    [(10, 30), (22, 45), (26, 63), (27, 71), (31, 76)],
    [(12, 30), (17, 45), (20, 54), (27, 63), (31, 72)],
    [(22, 38), (26, 47), (32, 53), (35, 57), (39, 68)],
    [(22, 39), (26, 47), (32, 53), (35, 57), (39, 72)],
    [(4, 4), (5, 12), (8, 18), (17, 25), (18, 33)],
    [(9, 38), (19, 41), (20, 44), (25, 58), (43, 92)],
];

#[cfg(test)]
mod per_maker {
    use super::*;
    /// The user (2026-11-29): a maker's rarer part is always bigger than that maker's part a rarity below (per maker, not across makers).
    /// Slow (every slot, maker and seed laid out): run by hand in release after changing the generator.
    #[test]
    #[ignore]
    fn every_makers_rarer_part_is_bigger() {
        let vol = |p: crate::model::Part| crate::partgen::volume_of(&p);
        let mut bad = 0;
        for s in SLOTS {
            for maker in 0..crate::partgen::MAKER_NAMES.len() {
                for seed in 0..6u32 {
                    let v: Vec<usize> = (0u8..=4).map(|r| crate::partgen::generate(s, r, maker, seed).map_or(0, vol)).collect();
                    if v.windows(2).any(|w| w[1] <= w[0]) {
                        bad += 1;
                        println!("NOT GROWING {:?} maker {maker} seed {seed}: {:?}", s, v);
                    }
                }
            }
        }
        assert_eq!(bad, 0, "parts that did not grow");
    }
}
