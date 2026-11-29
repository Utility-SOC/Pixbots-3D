//! A tournament's displacement budget (the user, 2026-11-28 and 29): it keeps full Mythic bots out of the early tournaments. The rule: a
//! league's budget fits a bot whose every part is the league's rarity, with one part (the torso, typically) one rarity higher. Physical
//! volume barely follows rarity (the all-Mythic testbed is 178 cubes, the plain starter 183), so displacement is a class per part that
//! doubles with each rarity; the doubling means the only way to fit is exactly one part a step up, never one two steps up.

use crate::model::{BodySlot, Build};

/// A part's displacement class by rarity: Common 1, Uncommon 2, Rare 4, Legendary 8, Mythic 16.
pub fn class(rarity: u8) -> u32 {
    1 << rarity.min(4)
}

/// A bot's displacement: its parts' classes (drones do not count).
pub fn of(build: &Build) -> u32 {
    build.parts.iter().filter(|p| p.slot != BodySlot::Drone).map(|p| class(p.rarity)).sum()
}

/// A league's budget: six parts at its rarity and one a rarity higher (a Mythic league: all seven Mythic).
pub fn budget(league_rarity: u8) -> u32 {
    let r = league_rarity.min(4);
    if r >= 4 {
        7 * class(4)
    } else {
        6 * class(r) + class(r + 1)
    }
}

pub fn fits(build: &Build, league_rarity: u8) -> bool {
    of(build) <= budget(league_rarity)
}

/// The seven body slots a bot is made of.
pub const SLOTS: [BodySlot; 7] = [BodySlot::Torso, BodySlot::LeftArm, BodySlot::RightArm, BodySlot::LeftLeg, BodySlot::RightLeg, BodySlot::Head, BodySlot::Backpack];

/// Could the player make the bot fit from what they own? For each slot the lowest rarity they have (the fitted part or a found one);
/// it fits if those lowest classes are within the budget. `owned` is (slot, rarity) of the found parts.
pub fn can_fit(build: &Build, owned: &[(BodySlot, u8)], league_rarity: u8) -> bool {
    let lowest: u32 = SLOTS
        .iter()
        .map(|s| {
            let fitted = build.part(*s).map(|p| p.rarity);
            let found = owned.iter().filter(|(o, _)| o == s).map(|(_, r)| *r).min();
            class(match (fitted, found) {
                (Some(a), Some(b)) => a.min(b),
                (Some(a), None) | (None, Some(a)) => a,
                (None, None) => 0,
            })
        })
        .sum();
    lowest <= budget(league_rarity)
}

/// "Saddled with the spares" (the user, 2026-11-29): a bot that cannot be made to fit plays the tournament on a random set of components
/// from different makers, every part at the league's rarity and the torso a step up (a fitting bot by construction).
pub fn spares(league_rarity: u8, seed: u32) -> Build {
    let r = league_rarity.min(4);
    let mut h = seed.wrapping_mul(2_654_435_761) ^ 0x9E37_79B9;
    let parts = SLOTS
        .iter()
        .filter_map(|s| {
            h ^= h << 13;
            h ^= h >> 17;
            h ^= h << 5;
            let maker = (h % 8) as usize;
            let rarity = if *s == BodySlot::Torso { (r + 1).min(4) } else { r };
            // armed arms, shielded legs and head, a bare backpack (the backpack kits come at their own rarity), each pinned to its rarity
            let kit = if *s == BodySlot::Backpack { 0 } else { 1 };
            crate::kitted::part_for(*s, rarity, maker, seed ^ (*s as u32 * 7919), kit).map(|mut p| {
                p.rarity = rarity;
                p
            })
        })
        .collect();
    Build { name: "The spares".into(), parts }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Part;

    fn bot(rarities: [u8; 7]) -> Build {
        let slots = [BodySlot::Torso, BodySlot::LeftArm, BodySlot::RightArm, BodySlot::LeftLeg, BodySlot::RightLeg, BodySlot::Head, BodySlot::Backpack];
        Build { name: "b".into(), parts: slots.iter().zip(rarities).map(|(s, r)| Part { slot: *s, rarity: r, name: "p".into(), hexes: vec![], fixed_sinks: vec![], tiles: vec![] }).collect() }
    }

    #[test]
    fn each_league_fits_its_rarity_and_one_part_a_step_up_and_nothing_more() {
        for l in 0u8..4 {
            assert!(fits(&bot([l + 1, l, l, l, l, l, l]), l), "league {l}: all {l} with the torso one up");
            assert!(fits(&bot([l, l, l, l, l, l, l + 1]), l), "or any one part one up");
            assert!(!fits(&bot([l + 1, l + 1, l, l, l, l, l]), l), "two parts up: no");
            if l + 2 <= 4 {
                assert!(!fits(&bot([l + 2, l, l, l, l, l, l]), l), "one part two up: no");
            }
        }
        assert!(fits(&bot([4; 7]), 4), "the Mythic leagues take full Mythic");
        assert!(!fits(&bot([4; 7]), 0) && !fits(&bot([4; 7]), 3), "and no earlier league does");
        // the spares always fit, and come from more than one maker
        for l in 0u8..=4 {
            let s = spares(l, 42);
            assert_eq!(s.parts.len(), 7, "a whole bot");
            assert!(fits(&s, l), "league {l}: the spares fit ({} of {})", of(&s), budget(l));
        }
        let mythic_bot = bot([4; 7]);
        assert!(!can_fit(&mythic_bot, &[], 0), "nothing lower owned: it cannot fit");
        let lower: Vec<(BodySlot, u8)> = SLOTS.iter().map(|s| (*s, 0)).collect();
        assert!(can_fit(&mythic_bot, &lower, 0), "a Common part for every slot: it can");
        let starter = crate::load::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap();
        assert!(fits(&starter, 0), "the starter enters the first tournament ({} of {})", of(&starter), budget(0));
    }
}
