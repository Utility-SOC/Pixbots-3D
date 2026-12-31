//! Procedural enemy designs (the user, 2026-11-25: "ideally all enemy templates are procedural"). A *role* is a short recipe (which maker's chassis, how many
//! mounts, how much routing stock, the element it favours); `design_for(role, seed)` makes its bot: seven generated Common parts (`partgen`) with weapon
//! mounts, reflectors and amplifiers laid by the player's own auto-fill (`autofill::fill_build`) and judged by the real flow simulator. The same (role, seed)
//! is always the same bot. Only the recipes below are hand-written enemy knowledge.

use crate::autofill::{fill_build, StockItem};
use crate::model::{BodySlot, Build};
use crate::partgen::generate;

/// The roles with a recipe, in roster order (`config/tables/enemy_roles.json`).
pub fn role_names() -> Vec<&'static str> {
    crate::tables::roles().iter().map(|r| r.name.as_str()).collect()
}

/// What a role is made of.
#[derive(Clone, Debug)]
pub struct Recipe {
    /// The maker whose chassis shapes it (an index into `partgen::MAKER_NAMES`).
    pub maker: usize,
    /// Weapon mounts it is given (the auto-fill puts them where the energy reaches).
    pub mounts: u32,
    pub reflectors: u32,
    pub amplifiers: u32,
    /// The element its infusers favour (G's numbering), if any.
    pub elem: Option<u8>,
}

/// The recipe of a role (an unknown role gets the gunner's), from the role table.
pub fn recipe(role: &str) -> Recipe {
    let r = crate::tables::role(role).or_else(|| crate::tables::role("gunner")).expect("the role table has a gunner").recipe;
    Recipe { maker: r.maker, mounts: r.mounts, reflectors: r.reflectors, amplifiers: r.amplifiers, elem: r.elem }
}

/// The bot of `role` from `seed`: every part Common, never fewer than one powered mount.
pub fn design_for(role: &str, seed: u32) -> Option<Build> {
    let r = recipe(role);
    let stock = vec![StockItem::new("Weapon Mount", 0, r.mounts), StockItem::new("Reflector", 0, r.reflectors), StockItem::new("Amplifier", 0, r.amplifiers)];
    assemble(&format!("{role} {seed}"), 0, r.maker, seed, |_| 0, &stock, r.elem)
}

/// The seven parts a design is made of, in order.
const SLOTS: [BodySlot; 7] =
    [BodySlot::Torso, BodySlot::Head, BodySlot::LeftArm, BodySlot::RightArm, BodySlot::LeftLeg, BodySlot::RightLeg, BodySlot::Backpack];

/// Build a bot the way every generated design is built: seven generated parts at `tier` by `maker` (each grown by `grow(slot)` extra hexes),
/// only the torso's energy intake left open and the core reactor facing every way, then the player's auto-fill routes `stock` through it.
fn assemble(name: &str, tier: u8, maker: usize, seed: u32, grow: impl Fn(BodySlot) -> usize, stock: &[StockItem], elem: Option<u8>) -> Option<Build> {
    let mut parts = Vec::new();
    for (i, s) in SLOTS.iter().enumerate() {
        let part = generate(*s, tier, maker, seed.wrapping_mul(31).wrapping_add(i as u32 * 7 + 1))?;
        let extra = grow(*s);
        parts.push(if extra > 0 { crate::partgen::enlarge(&part, extra, maker, seed.wrapping_add(i as u32)) } else { part });
    }
    for p in parts.iter_mut().filter(|p| p.slot != BodySlot::Torso) {
        for t in p.tiles.iter_mut().filter(|t| t.tile_type == "Energy Intake") {
            t.faces.clear();
        }
    }
    if let Some(core) = parts.iter_mut().flat_map(|p| p.tiles.iter_mut()).find(|t| t.tile_type == "Core Reactor") {
        core.faces = vec![0, 3, 5, 2, 1, 4];
        core.full_faces = true;
    }
    Some(fill_build(&Build { name: name.to_string(), parts }, stock, elem).build)
}

pub fn boss_scale(wave: u32) -> f32 {
    (1.0 + wave as f32 / 25.0).min(7.0)
}

/// How many times tougher a boss's cubes are than an ordinary enemy's. The bosses before the first tournament start gently (the owner, 2026-12-31:
/// "the first boss is WAY too durable"): 2.5 at wave 5 (it was 4.5), up to the later bosses' own line at wave 25.
pub fn boss_hp(wave: u32) -> f32 {
    let w = wave as f32;
    (1.5 + w / 5.0).min(4.0 + w / 10.0)
}

pub fn boss_for(wave: u32, seed: u32) -> Option<Build> {
    let tier = (wave / 25).saturating_sub(1).min(4) as u8;
    let maker = ((wave / 25) as usize + seed as usize) % crate::partgen::MAKER_NAMES.len();
    let stock = vec![
        StockItem::new("Weapon Mount", tier, 3 + wave / 25),
        StockItem::new("Reflector", 0, 8 + wave / 10),
        StockItem::new("Amplifier", tier, 4 + wave / 10),
    ];
    assemble(&format!("boss {wave}"), tier, maker, seed, |s| if s == BodySlot::Torso { 8 + wave as usize / 4 } else { 4 + wave as usize / 5 }, &stock, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flow::simulate_build;

    fn mounts(b: &Build) -> usize {
        b.parts.iter().flat_map(|p| p.tiles.iter()).filter(|t| t.tile_type == "Weapon Mount").count()
    }

    #[test]
    fn every_role_makes_a_legal_bot_whose_every_gun_fires_at_every_grade() {
        use crate::enemygen::{graded, to_common};
        let chassis = crate::Chassis::standard();
        for role in role_names() {
            for seed in [1u32, 2, 3] {
                let b = design_for(role, seed).unwrap_or_else(|| panic!("{role} {seed}"));
                assert_eq!(b.parts.len(), 7, "{role}");
                assert!(b.parts.iter().all(|p| p.rarity == 0));
                // the game grades a design up with the waves (Common at wave 1, Mythic later): every grade must fire every gun it has
                for tier in 0..=4u8 {
                    let g = if tier == 0 { to_common(&b) } else { graded(&to_common(&b), &SLOTS, tier) };
                    let n = mounts(&g);
                    assert!(n >= 1, "{role} {seed} grade {tier}: a mount");
                    let specs = crate::shots::mount_specs(&g, &chassis, &simulate_build(&g));
                    let firing = specs.iter().filter(|m| m.damage > 0.0).count();
                    assert_eq!(firing, n, "{role} {seed} grade {tier}: {firing} of {n} guns fire");
                }
            }
        }
    }

    #[test]
    fn a_graded_design_fires_more_guns() {
        use crate::enemygen::{graded, to_common};
        let b = design_for("gunner", 2).unwrap();
        let chassis = crate::Chassis::standard();
        let fired = |b: &Build| crate::shots::mount_specs(b, &chassis, &simulate_build(b)).len();
        let all = [BodySlot::Torso, BodySlot::Head, BodySlot::LeftArm, BodySlot::RightArm, BodySlot::LeftLeg, BodySlot::RightLeg, BodySlot::Backpack];
        let common = fired(&to_common(&b));
        let mythic = fired(&graded(&to_common(&b), &all, 4));
        assert!(mythic >= common && mythic >= 2, "Common fires {common}, Mythic {mythic}");
    }

    #[test]
    fn a_boss_grows_with_the_wave_and_fires() {
        let t0 = std::time::Instant::now();
        let small = boss_for(25, 1).unwrap();
        let big = boss_for(150, 1).unwrap();
        let hexes = |b: &Build| b.parts.iter().map(|p| p.hexes.len()).sum::<usize>();
        assert!(hexes(&big) > hexes(&small) + 40, "{} against {}", hexes(&big), hexes(&small));
        assert!(boss_scale(150) > boss_scale(25) * 2.0 && boss_scale(1000) <= 7.0);
        assert!(boss_hp(150) > boss_hp(25));
        assert_eq!([5, 25, 50].map(boss_hp), [2.5, 6.5, 9.0], "the first boss is the gentlest; from wave 25 they are as they were");
        let chassis = crate::Chassis::standard();
        for b in [&small, &big] {
            let specs = crate::shots::mount_specs(b, &chassis, &simulate_build(b));
            assert!(!specs.is_empty() && specs.iter().any(|m| m.damage > 0.0), "{} fires", b.name);
        }
        println!("boss designs took {:?}", t0.elapsed());
    }

    #[test]
    fn the_same_role_and_seed_is_the_same_bot_and_a_new_seed_is_a_new_one() {
        let a = design_for("gunner", 5).unwrap();
        assert_eq!(a.parts, design_for("gunner", 5).unwrap().parts);
        assert_ne!(a.parts, design_for("gunner", 6).unwrap().parts);
        assert_ne!(design_for("ranger", 5).unwrap().parts, a.parts);
    }

    #[test]
    fn a_role_table_with_absurd_values_is_refused_or_makes_its_bots() {
        let whole: serde_json::Value = serde_json::from_str(include_str!("../../../config/tables/enemy_roles.json")).unwrap();
        let (mut seed, mut made) = (23u64, 0);
        for n in 0..80 {
            // damage the recipes only: a design is made from nothing else in the table
            let mut v: serde_json::Value = whole.clone();
            let list = v["roles"].as_array_mut().unwrap();
            let k = n % list.len();
            list[k]["recipe"] = crate::mangle::mangled(&list[k]["recipe"], &[""], &mut seed);
            let Ok(roles) = crate::tables::parse_roles(&v) else { continue };
            let r = &roles[k].recipe;
            let stock = [("Weapon Mount", r.mounts), ("Reflector", r.reflectors), ("Amplifier", r.amplifiers)].map(|(t, n)| StockItem::new(t, 0, n));
            made += assemble("damaged", 0, r.maker, n as u32, |_| 0, &stock, r.elem).is_some() as u32;
        }
        assert!(made > 15, "only {made} damaged roles were still used");
    }
}
