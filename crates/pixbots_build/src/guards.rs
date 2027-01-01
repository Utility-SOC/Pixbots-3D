//! Status guards: Freeze Guard, Shock Guard, Stun Guard and Status Resist tiles make the bot shrug off elemental statuses.
//!
//! A guard works on the energy the flow carries into it, like a Drone Bay's link: more energy, stronger protection, with a ceiling by rarity.
//! - **Freeze Guard** cuts how long ice holds the bot (and so how long it is slowed).
//! - **Shock Guard** and **Stun Guard** cut how long lightning locks the bot.
//! - **Status Resist** cuts burning and poison, in both duration and damage per second, and the others a little.
//!
//! Several tiles combine as independent chances: two 50% guards leave 25% of the effect.

use crate::flow::BuildFlow;
use crate::model::Build;
use pixbots_sim::status::Resists;

/// Energy into a guard at which it reaches half of its ceiling.
pub const HALF_ENERGY: f64 = 40.0;
/// The most a guard of this rarity (common..mythic) can cut.
pub const CEILING: [f32; 5] = [0.40, 0.50, 0.60, 0.75, 0.90];
/// Status Resist works on burn and poison fully, and on freeze and paralysis at this share.
pub const RESIST_SPREAD: f32 = 0.5;

fn strength(energy: f64, rarity: u8) -> f32 {
    CEILING[rarity.min(4) as usize] * (energy / (energy + HALF_ENERGY)) as f32
}

fn stack(a: f32, b: f32) -> f32 {
    1.0 - (1.0 - a) * (1.0 - b)
}

/// What the build's guard tiles cut, from the energy the flow carries into each.
pub fn resists(build: &Build, flow: &BuildFlow) -> Resists {
    let mut out = Resists::default();
    for part in &build.parts {
        for t in &part.tiles {
            let arrived = flow
                .parts
                .iter()
                .find(|f| f.slot == Some(part.slot))
                .and_then(|f| f.cells.iter().find(|c| c.coord == (t.coord.q, t.coord.r)))
                .map_or(0.0, |c| c.energy);
            let s = strength(arrived, t.rarity);
            match t.tile_type.as_str() {
                "Freeze Guard" => out.freeze = stack(out.freeze, s),
                "Shock Guard" | "Stun Guard" => out.paralyse = stack(out.paralyse, s),
                // the Mythic all-rounder (G's `RemediationMatrixTile`): every status, but it needs six times the energy and tops out at 70%
                "Remediation Matrix" => {
                    let s = 0.70 * (arrived / (arrived + HALF_ENERGY * 6.0)) as f32;
                    out.burn = stack(out.burn, s);
                    out.poison = stack(out.poison, s);
                    out.freeze = stack(out.freeze, s);
                    out.paralyse = stack(out.paralyse, s);
                }
                "Status Resist" => {
                    out.burn = stack(out.burn, s);
                    out.poison = stack(out.poison, s);
                    out.freeze = stack(out.freeze, s * RESIST_SPREAD);
                    out.paralyse = stack(out.paralyse, s * RESIST_SPREAD);
                }
                _ => {}
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{BodySlot, Part, Tile};
    use pixbots_core::hex::HexCoord;

    fn build_with(guards: &[(&str, u8)]) -> Build {
        let mut core = Tile::fresh("Core Reactor", 3);
        core.coord = HexCoord::new(0, 0);
        core.faces = vec![0];
        let mut tiles = vec![core];
        for (i, (name, rarity)) in guards.iter().enumerate() {
            let mut t = Tile::fresh(name, *rarity);
            t.coord = HexCoord::new(1 + i as i32, 0);
            tiles.push(t);
        }
        let hexes: Vec<HexCoord> = (0..8).map(|q| HexCoord::new(q, 0)).collect();
        Build {
            name: "b".into(),
            parts: vec![Part { slot: BodySlot::Torso, rarity: 3, name: "torso".into(), hexes, fixed_sinks: vec![], tiles, blocks: None, grown: None }],
        }
    }

    #[test]
    fn each_guard_cuts_its_own_status_and_none_means_no_protection() {
        let none = build_with(&[]);
        assert_eq!(resists(&none, &crate::flow::simulate_build(&none)), Resists::default());
        let b = build_with(&[("Freeze Guard", 4)]);
        let r = resists(&b, &crate::flow::simulate_build(&b));
        assert!(r.freeze > 0.0 && r.paralyse == 0.0 && r.burn == 0.0, "{r:?}");
        let b = build_with(&[("Shock Guard", 4)]);
        let r = resists(&b, &crate::flow::simulate_build(&b));
        assert!(r.paralyse > 0.0 && r.freeze == 0.0, "{r:?}");
        let b = build_with(&[("Status Resist", 4)]);
        let r = resists(&b, &crate::flow::simulate_build(&b));
        assert!(r.burn > 0.0 && r.poison > 0.0 && r.freeze > 0.0 && r.freeze < r.burn, "{r:?}");
    }

    #[test]
    fn rarity_raises_the_ceiling_and_guards_stack_without_reaching_total_immunity() {
        let lo = build_with(&[("Freeze Guard", 0)]);
        let hi = build_with(&[("Freeze Guard", 4)]);
        let f = |b: &Build| resists(b, &crate::flow::simulate_build(b)).freeze;
        assert!(f(&hi) > f(&lo));
        let both = stack(f(&hi), f(&hi));
        assert!(both > f(&hi) && both < 1.0, "two guards cut more but never everything");
    }
}
