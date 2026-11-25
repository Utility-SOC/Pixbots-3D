//! Procedural enemy designs (the user, 2026-11-25: "ideally all enemy templates are procedural"). A *role* is a short recipe (which maker's chassis, how many
//! mounts, how much routing stock, the element it favours); `design_for(role, seed)` makes its bot: seven generated Common parts (`partgen`) with weapon
//! mounts, reflectors and amplifiers laid by the player's own auto-fill (`autofill::fill_build`) and judged by the real flow simulator. The same (role, seed)
//! is always the same bot. Only the recipes below are hand-written enemy knowledge.

use crate::autofill::{fill_build, StockItem};
use crate::model::{BodySlot, Build};
use crate::partgen::generate;

/// The roles with a recipe, in roster order.
pub const ROLES: [&str; 9] = ["assassin", "gunner", "pyro", "ranger", "warden", "scout", "brute", "support", "jammer"];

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

/// The recipe of a role (an unknown role gets the gunner's).
pub fn recipe(role: &str) -> Recipe {
    match role {
        // quick and fragile: a Velocity chassis and a few light guns
        "assassin" => Recipe { maker: 3, mounts: 3, reflectors: 6, amplifiers: 2, elem: Some(8) },
        // a Prime brute: many mounts, steady fire
        "pyro" => Recipe { maker: 5, mounts: 4, reflectors: 8, amplifiers: 3, elem: Some(2) },
        // Farsight: one long gun fed by the best chain it can wind
        "ranger" => Recipe { maker: 0, mounts: 1, reflectors: 10, amplifiers: 6, elem: None },
        // Heartwood: tough, with guns enough to hold ground
        "warden" => Recipe { maker: 7, mounts: 3, reflectors: 8, amplifiers: 3, elem: None },
        // a scout: Velocity quickness, two light guns, little routing
        "scout" => Recipe { maker: 3, mounts: 2, reflectors: 4, amplifiers: 0, elem: Some(8) },
        // a brute: Aegis plating and five guns fed by a long chain, to wade in with
        "brute" => Recipe { maker: 1, mounts: 5, reflectors: 10, amplifiers: 5, elem: None },
        // a support: Heartwood, two light guns, built round the healing it does for the others (its systems come from `enemies::role_systems`)
        "support" => Recipe { maker: 7, mounts: 2, reflectors: 6, amplifiers: 2, elem: None },
        // a jammer: Shadow, two guns, fouls the player's aim from range
        "jammer" => Recipe { maker: 2, mounts: 2, reflectors: 6, amplifiers: 2, elem: Some(3) },
        // Aegis gunner
        _ => Recipe { maker: 1, mounts: 4, reflectors: 8, amplifiers: 4, elem: None },
    }
}

/// The bot of `role` from `seed`: every part Common, never fewer than one powered mount.
pub fn design_for(role: &str, seed: u32) -> Option<Build> {
    let r = recipe(role);
    let slots = [BodySlot::Torso, BodySlot::Head, BodySlot::LeftArm, BodySlot::RightArm, BodySlot::LeftLeg, BodySlot::RightLeg, BodySlot::Backpack];
    let mut parts = Vec::new();
    for (i, s) in slots.iter().enumerate() {
        parts.push(generate(*s, 0, r.maker, seed.wrapping_mul(31).wrapping_add(i as u32 * 7 + 1))?);
    }
    // a limb's intake passes what the link hands it straight on (as in the authored designs); the generator's faces on it would make it a sink
    for p in parts.iter_mut().filter(|p| p.slot != BodySlot::Torso) {
        for t in p.tiles.iter_mut().filter(|t| t.tile_type == "Energy Intake") {
            t.faces.clear();
        }
    }
    // the reactor names every face it could use (right arm, left arm, then the rest): a Common core uses the first, and each rarity the grading gives it opens another
    if let Some(core) = parts.iter_mut().flat_map(|p| p.tiles.iter_mut()).find(|t| t.tile_type == "Core Reactor") {
        core.faces = vec![0, 3, 5, 2, 1, 4];
    }
    let build = Build { name: format!("{role} {seed}"), parts };
    let stock = vec![StockItem::new("Weapon Mount", 0, r.mounts), StockItem::new("Reflector", 0, r.reflectors), StockItem::new("Amplifier", 0, r.amplifiers)];
    Some(fill_build(&build, &stock, r.elem).build)
}

/// How tall a boss stands against the standard bot at `wave` (P3.2, the user 2026-11-25: at 150 a boss should *tower* over even a full-Mythic player).
pub fn boss_scale(wave: u32) -> f32 {
    (1.0 + wave as f32 / 25.0).min(7.0)
}

/// How much tougher a boss's armour is than a regular enemy's at `wave`.
pub fn boss_hp(wave: u32) -> f32 {
    4.0 + wave as f32 / 10.0
}

/// A boss design for `wave` (the user's answers 2026-11-25: more of everything, scaling past Mythic with enormous hex grids): every part at the wave's rarity
/// tier (one step up per 25 waves, Mythic from wave 125) and then grown by hexes without limit of tier, so past Mythic a boss is only bigger: more room for
/// amplifiers, more mounts, longer routes. Its parts are made by `maker` of the wave (one vendor after another) and it never drops its components.
pub fn boss_for(wave: u32, seed: u32) -> Option<Build> {
    let tier = (wave / 25).saturating_sub(1).min(4) as u8;
    let maker = ((wave / 25) as usize + seed as usize) % crate::partgen::MAKER_NAMES.len();
    let slots = [BodySlot::Torso, BodySlot::Head, BodySlot::LeftArm, BodySlot::RightArm, BodySlot::LeftLeg, BodySlot::RightLeg, BodySlot::Backpack];
    let mut parts = Vec::new();
    for (i, s) in slots.iter().enumerate() {
        let part = generate(*s, tier, maker, seed.wrapping_mul(31).wrapping_add(i as u32 * 7 + 1))?;
        let extra = if *s == BodySlot::Torso { 8 + wave as usize / 4 } else { 4 + wave as usize / 5 };
        parts.push(crate::partgen::enlarge(&part, extra, maker, seed.wrapping_add(i as u32)));
    }
    for p in parts.iter_mut().filter(|p| p.slot != BodySlot::Torso) {
        for t in p.tiles.iter_mut().filter(|t| t.tile_type == "Energy Intake") {
            t.faces.clear();
        }
    }
    if let Some(core) = parts.iter_mut().flat_map(|p| p.tiles.iter_mut()).find(|t| t.tile_type == "Core Reactor") {
        core.faces = vec![0, 3, 5, 2, 1, 4];
    }
    let build = Build { name: format!("boss {wave}"), parts };
    let w = wave as u32;
    let stock = vec![StockItem::new("Weapon Mount", tier, 3 + w / 25), StockItem::new("Reflector", 0, 8 + w / 10), StockItem::new("Amplifier", tier, 4 + w / 10)];
    Some(fill_build(&build, &stock, None).build)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flow::simulate_build;

    fn mounts(b: &Build) -> usize {
        b.parts.iter().flat_map(|p| p.tiles.iter()).filter(|t| t.tile_type == "Weapon Mount").count()
    }

    #[test]
    fn every_role_makes_a_legal_bot_with_a_powered_mount() {
        for role in ROLES {
            for seed in [1u32, 2, 3] {
                let b = design_for(role, seed).unwrap_or_else(|| panic!("{role} {seed}"));
                assert_eq!(b.parts.len(), 7, "{role}");
                assert!(b.parts.iter().all(|p| p.rarity == 0));
                assert!(mounts(&b) >= 1, "{role} {seed}: a mount");
                let chassis = crate::Chassis::standard();
                let specs = crate::shots::mount_specs(&b, &chassis, &simulate_build(&b));
                assert!(specs.iter().any(|m| m.damage > 0.0), "{role} {seed}: a mount that fires ({} mounts, {} specs)", mounts(&b), specs.len());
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
}
