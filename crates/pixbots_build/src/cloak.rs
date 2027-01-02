//! Cloak Generator: a toggled stealth with a limited charge (G's `CloakTile` and `CloakSystem`).
//!
//! The tile's **rarity** sets how long a full charge lasts (G's `cloak_duration_by_rarity`: 2.5, 3.5, 4.5, 6, 8 seconds). The **energy** the flow
//! carries into it (2026-11-27, the user: "six amplifiers between the reactor and the cloak... should be doing a bit better") makes it better in
//! three ways, all following one power factor `k = e / (e + HALF_ENERGY)`: a full charge lasts up to 2.5 times as long, it refills up to three
//! times as fast, and a foe has to come up to 60% closer to see through it. (A Rare reactor straight into the cloak gives about 20 energy, k 0.25;
//! six amplifiers about 180, k 0.75.) While cloaked, enemies only notice the bot close up; firing or taking a hit breaks it, and the first
//! 0.25 s after it breaks every shot does 2.5x damage (G's ambush). The charge refills after a pause. Several generators add their durations.

//!
//! Shadow's own (the owner, 2026-12-31: "the shadow specialized cloak should allow shooting while cloaked, general cloaks should not"): firing does not
//! break it, the charge drains `FIRING_DRAIN` times as fast while the trigger is held. A hit breaks it like any other, and there is no ambush once
//! the bot has fired from under it.

use crate::flow::BuildFlow;
use crate::model::Build;

/// G's `cloak_duration_by_rarity`, in seconds of full charge.
pub const DURATION: [f32; 5] = [2.5, 3.5, 4.5, 6.0, 8.0];
/// Energy at which the power factor is one half.
pub const HALF_ENERGY: f64 = 60.0;
/// At full power: the duration multiplier's bonus, the refill's bonus and the cut in the range a foe sees through it.
pub const DURATION_BONUS: f32 = 1.5;
pub const RECHARGE_BONUS: f32 = 2.0;
pub const DETECT_CUT: f32 = 0.6;
/// How many times as fast Shadow's own cloak drains while the bot fires from under it.
pub const FIRING_DRAIN: f32 = 3.0;
/// The standard range a foe sees a cloaked bot from (`pixbots_sim::ai::CLOAK_DETECT`).
pub const DETECT: f32 = 30.0;

/// What the build's cloak generators give together.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cloak {
    /// Seconds of cloak a full charge holds.
    pub seconds: f32,
    /// How fast it refills (1 the standard), and how close a foe must come to notice the cloaked bot (metres).
    pub recharge: f32,
    pub detect: f32,
    /// Shadow's own is among them: how many times as fast the charge drains while firing. None: firing breaks it.
    pub firing: Option<f32>,
}

pub fn cloak(build: &Build, flow: &BuildFlow) -> Option<Cloak> {
    let mut seconds = 0.0f32;
    let mut power = 0.0f64;
    let mut any = false;
    let mut own = false;
    for part in &build.parts {
        for t in part.tiles.iter().filter(|t| t.tile_type == "Cloak Generator") {
            let arrived = flow
                .parts
                .iter()
                .find(|f| f.slot == Some(part.slot))
                .and_then(|f| f.cells.iter().find(|c| c.coord == (t.coord.q, t.coord.r)))
                .map_or(0.0, |c| c.energy);
            seconds += DURATION[t.rarity.min(4) as usize];
            power += arrived;
            any = true;
            own |= t.makers;
        }
    }
    let k = (power / (power + HALF_ENERGY)) as f32;
    any.then_some(Cloak {
        seconds: seconds * (1.0 + DURATION_BONUS * k),
        recharge: 1.0 + RECHARGE_BONUS * k,
        detect: DETECT * (1.0 - DETECT_CUT * k),
        firing: own.then_some(FIRING_DRAIN),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{BodySlot, Part, Tile};
    use pixbots_core::hex::HexCoord;

    fn build_with(rarity: Option<u8>) -> Build {
        let mut core = Tile::fresh("Core Reactor", 3);
        core.coord = HexCoord::new(0, 0);
        core.faces = vec![0];
        let mut tiles = vec![core];
        if let Some(r) = rarity {
            let mut t = Tile::fresh("Cloak Generator", r);
            t.coord = HexCoord::new(1, 0);
            tiles.push(t);
        }
        let hexes: Vec<HexCoord> = (0..8).map(|q| HexCoord::new(q, 0)).collect();
        Build {
            name: "b".into(),
            parts: vec![Part { slot: BodySlot::Torso, rarity: 3, name: "torso".into(), hexes, fixed_sinks: vec![], tiles, blocks: None, grown: None }],
        }
    }

    #[test]
    fn rarity_sets_the_duration_energy_stretches_it_and_no_generator_means_no_cloak() {
        let c = |r: Option<u8>| {
            let b = build_with(r);
            cloak(&b, &crate::flow::simulate_build(&b))
        };
        assert!(c(None).is_none());
        let (lo, hi) = (c(Some(0)).unwrap().seconds, c(Some(4)).unwrap().seconds);
        let max = 1.0 + DURATION_BONUS;
        assert!(lo >= DURATION[0] && lo <= DURATION[0] * max && hi >= DURATION[4] && hi <= DURATION[4] * max && hi > lo);
        let k = c(Some(1)).unwrap();
        assert!(k.firing.is_none(), "firing breaks an ordinary one");
        let mut b = build_with(Some(1));
        b.parts[0].tiles[1].makers = true;
        let own = cloak(&b, &crate::flow::simulate_build(&b)).unwrap();
        assert_eq!(own, Cloak { firing: Some(FIRING_DRAIN), ..k }, "Shadow's own is the same cloak, and may fire");
        let back = crate::load::parse_build(&crate::save::to_json(&b)).unwrap();
        assert!(back.parts[0].tiles.iter().any(|t| t.makers && t.name() == "Shadow Cloak"), "saved and read back");
        assert!(back.parts[0].clone().without_makers_own().tiles.iter().all(|t| !t.makers));
        assert!(k.recharge > 1.0 && k.detect < DETECT, "power also speeds the refill and hides it closer in: {k:?}");
    }
}
