//! Prefilled components (P3.10, the user 2026-11-25: tournament prizes of "kitted" and "less kitted" arms, legs and heads, and a fully built, partly built or empty
//! backpack; "kitted components have aggressive loops"). `part_for` is the one place a component drop becomes a part: kit 0 is the plain generated part, kit 1 the
//! less kitted one, kit 2 the fully kitted one.
//! - **Arms**: the testbed's looping ring (`testbed::looped_arm`): reflectors turn the packet round, amplifiers act on the same energy lap after lap, a splitter
//!   leaks each lap to the mounts. Kitted adds the infuser, catalyst and prime circuit; less kitted has the loop without them.
//! - **Legs and head**: shield generators on the intake's faces (three, or one).
//! - **Backpack**: one of the shop's backpack kits (a heal beacon, hangar, shield wall or cloak, by the seed), whole when fully built and with every other system
//!   taken out when partly built; an empty one is the plain generated backpack.

use crate::catalog::{self, Kind};
use crate::model::{BodySlot, Part, Tile};
use crate::partgen::generate;
use pixbots_core::hex::HexCoord;

/// The element a maker's kitted arms are infused with (G's synergy order), from the kit tier table: Farsight pierce, Aegis kinetic, Shadow vampiric, Velocity
/// lightning, Keeneye pierce, Prime fire, Gridwork lightning, Heartwood poison.
pub fn arm_element(maker: usize) -> u8 {
    crate::tables::kit_tiers().makers.get(maker % 8).map_or(7, |m| m.2)
}

/// The system tiles of a backpack kit (what "partly built" takes half of).
const SYSTEMS: [&str; 5] = ["Heal Beacon", "Jammer Module", "Drone Bay", "Shield Generator", "Cloak Generator"];

/// The component of `slot` at `rarity` from `maker` and `seed`, kitted to `kit` (0 empty, 1 less kitted or partly built, 2 kitted or fully built).
pub fn part_for(slot: BodySlot, rarity: u8, maker: usize, seed: u32, kit: u8) -> Option<Part> {
    let kit = kit.min(2);
    match slot {
        BodySlot::LeftArm | BodySlot::RightArm if kit > 0 => crate::testbed::looped_arm(slot, arm_element(maker), maker, rarity, seed, kit == 2),
        BodySlot::Backpack if kit > 0 => backpack_kit(seed, kit).or_else(|| generate(slot, rarity, maker, seed)),
        BodySlot::Head | BodySlot::LeftLeg | BodySlot::RightLeg if kit > 0 => shielded(slot, rarity, maker, seed, if kit == 2 { 3 } else { 1 }),
        _ => generate(slot, rarity, maker, seed),
    }
}

fn shielded(slot: BodySlot, rarity: u8, maker: usize, seed: u32, gens: usize) -> Option<Part> {
    let mut p = generate(slot, rarity, maker, seed)?;
    for t in p.tiles.iter_mut().filter(|t| t.tile_type == "Energy Intake") {
        t.faces = vec![0, 1, 5];
    }
    for d in [0usize, 1, 5].into_iter().take(gens) {
        let c: HexCoord = HexCoord::new(0, 0).neighbor(d);
        if !p.hexes.contains(&c) {
            p.hexes.push(c);
        }
        if p.tiles.iter().any(|t| t.coord == c) {
            continue;
        }
        let mut t = Tile::fresh("Shield Generator", rarity);
        t.coord = c;
        p.tiles.push(t);
    }
    p.hexes.sort_by_key(|c| (c.r, c.q));
    p.hexes.dedup();
    Some(p)
}

/// One of the shop's backpack kits, chosen by the seed; `kit` 1 takes out every other system.
fn backpack_kit(seed: u32, kit: u8) -> Option<Part> {
    let packs: Vec<catalog::Item> = catalog::all().into_iter().filter(|i| i.kind == Kind::Backpack).collect();
    if packs.is_empty() {
        return None;
    }
    let mut part = packs[(seed as usize) % packs.len()].parts.first()?.clone();
    if kit == 1 {
        let mut n = 0;
        part.tiles.retain(|t| {
            if SYSTEMS.contains(&t.tile_type.as_str()) {
                n += 1;
                n % 2 == 1
            } else {
                true
            }
        });
        // a pack with a single system keeps it: "partly built" is never "empty"
    }
    Some(part)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flow::simulate_build;
    use crate::model::Build;

    fn count(p: &Part, kinds: &[&str]) -> usize {
        p.tiles.iter().filter(|t| kinds.contains(&t.tile_type.as_str())).count()
    }

    #[test]
    fn kit_zero_is_the_plain_part_and_kitted_arms_loop_harder_than_less_kitted_ones() {
        for slot in [BodySlot::LeftArm, BodySlot::RightArm, BodySlot::LeftLeg, BodySlot::Head, BodySlot::Backpack, BodySlot::RightLeg] {
            assert_eq!(part_for(slot, 2, 3, 77, 0), generate(slot, 2, 3, 77), "{slot:?}: kit 0 is the generated part");
        }
        let full = part_for(BodySlot::RightArm, 3, 5, 9, 2).unwrap();
        let less = part_for(BodySlot::RightArm, 3, 5, 9, 1).unwrap();
        assert!(full.tiles.len() > less.tiles.len() && less.tiles.len() > generate(BodySlot::RightArm, 3, 5, 9).unwrap().tiles.len());
        assert!(
            count(&full, &["Elemental Infuser", "Catalyst", "Prime Circuit"]) == 3 && count(&less, &["Elemental Infuser", "Catalyst", "Prime Circuit"]) == 0
        );
        assert!(count(&full, &["Reflector"]) >= 4 && count(&full, &["Splitter"]) == 1, "a ring of reflectors round a splitter: a loop");
        for p in [&full, &less] {
            assert!(p.tiles.iter().all(|t| p.hexes.contains(&t.coord)), "every tile is on the field");
            assert!(p.tiles.iter().all(|t| t.rarity == 3), "at the league's rarity");
        }
    }

    #[test]
    fn a_kitted_arm_on_a_real_torso_actually_loops_and_fires() {
        let torso = {
            let mut t = generate(BodySlot::Torso, 4, 7, 10).unwrap();
            for c in t.tiles.iter_mut().filter(|c| c.tile_type == "Core Reactor") {
                c.syn = Some(0);
            }
            t
        };
        for kit in [1u8, 2] {
            let arm = part_for(BodySlot::RightArm, 4, 7, 9, kit).unwrap();
            let b = Build { name: "t".into(), parts: vec![torso.clone(), arm] };
            let f = simulate_build(&b);
            let specs = crate::shots::mount_specs(&b, &crate::Chassis::standard(), &f);
            assert!(specs.iter().any(|m| m.damage > 0.0), "kit {kit}: the kitted arm fires");
        }
    }

    #[test]
    fn legs_and_heads_get_shields_and_backpacks_are_the_shops_kits() {
        let leg2 = part_for(BodySlot::LeftLeg, 2, 1, 5, 2).unwrap();
        let leg1 = part_for(BodySlot::LeftLeg, 2, 1, 5, 1).unwrap();
        assert_eq!((count(&leg2, &["Shield Generator"]), count(&leg1, &["Shield Generator"])), (3, 1));
        let full = part_for(BodySlot::Backpack, 3, 0, 0, 2).unwrap();
        let partly = part_for(BodySlot::Backpack, 3, 0, 0, 1).unwrap();
        let empty = part_for(BodySlot::Backpack, 3, 0, 0, 0).unwrap();
        let sys = |p: &Part| count(p, &SYSTEMS);
        assert!(sys(&full) >= 1 && sys(&empty) == 0, "a kit has systems, the empty pack none");
        assert!(sys(&partly) >= 1 && sys(&partly) <= sys(&full), "partly built keeps some");
        // every seed picks a kit and different seeds reach different ones
        let names: std::collections::HashSet<String> = (0..8).filter_map(|s| part_for(BodySlot::Backpack, 3, 0, s, 2)).map(|p| p.name).collect();
        assert!(names.len() >= 2, "{names:?}");
    }
}
