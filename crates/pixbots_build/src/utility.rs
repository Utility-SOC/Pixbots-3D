//! The utility tiles' effects in a fight (ported from G, 2026-11-28; the user: "get the rest of the tiles fully implemented"). Each reads the
//! energy the flow carries into its tiles; as with every accessory, more energy in makes it better (`k = e / (e + HALF_ENERGY)`).
//! - **Maneuvering Thruster** (G's `thruster_accel_bonus`): quicker to speed up, slow down and turn: up to `THRUSTER_ACCEL` more pick-up.
//! - **Actuator** (G's speed bonus by energy): a higher top speed: `ACTUATOR_POWERED` by its rarity as soon as energy reaches it (the owner,
//!   2026-12-31: a starting bot's few points of energy made it 1.6% faster, which nobody can feel), and up to `ACTUATOR_SPEED` more with energy. (G's Mythic ramming schools need ramming.)
//!   Velocity's own one gives `VELOCITY_OWN` times that bonus (the owner, 2026-12-31: "velocity's actuator should have a better speed enhancement").
//! - **Anchor** (G's `AnchorTile`): shrugs off an enemy vortex's pull and some of its wringing: `ANCHOR_MAX` at full power.
//! - **Reactive Plating** (G's counter-hit; no energy needed): a hit from an enemy within `REACTIVE_RANGE` metres (at full bot scale) sends a
//!   share of the damage back into it, by the best plate's rarity.
//! - **Phase Shifter** (Mythic, and only when fed): walk through the table's pieces (not water or the edge), with weapons drained while inside.
use crate::flow::BuildFlow;
use crate::model::Build;

pub const HALF_ENERGY: f64 = 60.0;
pub const THRUSTER_ACCEL: f32 = 0.8;
pub const THRUSTER_TURN: f32 = 0.4;
pub const ACTUATOR_SPEED: f32 = 0.3;
/// What the best powered Actuator adds to the top speed by rarity, however little energy reaches it.
pub const ACTUATOR_POWERED: [f32; 5] = [0.10, 0.13, 0.16, 0.20, 0.25];
/// Velocity's own Actuator, with energy: the whole speed bonus times this.
pub const VELOCITY_OWN: f32 = 2.5;
pub const ANCHOR_MAX: f32 = 0.8;
pub const REACTIVE_SHARE: [f32; 5] = [0.3, 0.4, 0.5, 0.65, 0.8];
pub const REACTIVE_RANGE: f32 = 30.0;

/// Energy into every tile of `kind`, and how many there are.
fn fed(build: &Build, flow: &BuildFlow, kind: &str) -> (f64, usize, u8) {
    let (mut e, mut n, mut best) = (0.0, 0, 0u8);
    for part in &build.parts {
        for t in part.tiles.iter().filter(|t| t.tile_type == kind) {
            n += 1;
            best = best.max(t.rarity);
            e += flow
                .parts
                .iter()
                .find(|f| f.slot == Some(part.slot))
                .and_then(|f| f.cells.iter().find(|c| c.coord == (t.coord.q, t.coord.r)))
                .map_or(0.0, |c| c.energy);
        }
    }
    (e, n, best)
}

/// Of the tiles of `kind` that energy reaches: the best rarity, and whether a maker's own is among them.
fn best_fed(build: &Build, flow: &BuildFlow, kind: &str) -> Option<(u8, bool)> {
    let reached = |slot, t: &crate::model::Tile| {
        flow.parts.iter().find(|f| f.slot == Some(slot)).and_then(|f| f.cell((t.coord.q, t.coord.r))).is_some_and(|c| c.energy > 0.0)
    };
    let live = build.parts.iter().flat_map(|p| p.tiles.iter().filter(|t| t.tile_type == kind && reached(p.slot, t)));
    live.fold(None, |best, t| Some(best.map_or((t.rarity, t.makers), |(r, own): (u8, bool)| (r.max(t.rarity), own || t.makers))))
}

fn k(e: f64) -> f32 {
    (e / (e + HALF_ENERGY)) as f32
}

/// Movement multipliers: (acceleration, turning, top speed). 1, 1, 1 with none of these tiles.
pub fn agility(build: &Build, flow: &BuildFlow) -> (f32, f32, f32) {
    let (te, tn, _) = fed(build, flow, "Maneuvering Thruster");
    let (ae, _, _) = fed(build, flow, "Actuator");
    let (powered, own) =
        best_fed(build, flow, "Actuator").map_or((0.0, 1.0), |(r, own)| (ACTUATOR_POWERED[r.min(4) as usize], if own { VELOCITY_OWN } else { 1.0 }));
    let kt = if tn > 0 { k(te) } else { 0.0 };
    let ka = k(ae);
    // a Mythic Actuator's style: VELOCITY runs faster, EMBER slower
    let school = build.parts.iter().flat_map(|p| p.tiles.iter()).find(|t| t.tile_type == "Actuator" && t.rarity >= 4).map(|t| t.mode % 3);
    let style = match school {
        Some(0) => 1.15,
        Some(1) => 0.9,
        _ => 1.0,
    };
    (1.0 + THRUSTER_ACCEL * kt, 1.0 + THRUSTER_TURN * kt, (1.0 + (powered + ACTUATOR_SPEED * ka) * own) * style)
}

/// How much of an enemy vortex's pull the bot ignores (half of that comes off its wringing too); 0 with no Anchor.
pub fn anchor(build: &Build, flow: &BuildFlow) -> f32 {
    let (e, n, _) = fed(build, flow, "Anchor");
    if n == 0 {
        0.0
    } else {
        ANCHOR_MAX * k(e)
    }
}

/// Reactive Plating: the share of a close hit sent back, if the bot wears any.
pub fn reactive(build: &Build) -> Option<f32> {
    let best = build.parts.iter().flat_map(|p| p.tiles.iter()).filter(|t| t.tile_type == "Reactive Plating").map(|t| t.rarity).max()?;
    Some(REACTIVE_SHARE[best.min(4) as usize])
}

/// A Mythic Phase Shifter with energy reaching it.
pub fn phase(build: &Build, flow: &BuildFlow) -> bool {
    build.parts.iter().any(|part| {
        part.tiles.iter().filter(|t| t.tile_type == "Phase Shifter" && t.rarity >= 4).any(|t| {
            flow.parts
                .iter()
                .find(|f| f.slot == Some(part.slot))
                .and_then(|f| f.cells.iter().find(|c| c.coord == (t.coord.q, t.coord.r)))
                .is_some_and(|c| c.energy > 0.0)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{BodySlot, Part, Tile};
    use pixbots_core::hex::HexCoord;

    fn rig(amps: usize, tile: &str, rarity: u8) -> Build {
        let mut core = Tile::fresh("Core Reactor", 2);
        core.coord = HexCoord::new(0, 0);
        core.faces = vec![0];
        let mut tiles = vec![core];
        for q in 0..amps {
            let mut a = Tile::fresh("Amplifier", 1);
            a.coord = HexCoord::new(q as i32 + 1, 0);
            tiles.push(a);
        }
        let mut t = Tile::fresh(tile, rarity);
        t.coord = HexCoord::new(amps as i32 + 1, 0);
        tiles.push(t);
        let hexes: Vec<HexCoord> = (0..10).map(|q| HexCoord::new(q, 0)).collect();
        Build {
            name: "b".into(),
            parts: vec![Part { slot: BodySlot::Torso, rarity: 3, name: "t".into(), hexes, fixed_sinks: vec![], tiles, blocks: None, grown: None }],
        }
    }

    fn of<T>(b: &Build, f: impl Fn(&Build, &BuildFlow) -> T) -> T {
        f(b, &crate::flow::simulate_build(b))
    }

    #[test]
    fn each_utility_tile_does_its_job_and_more_energy_does_it_better() {
        let (a0, t0, _) = of(&rig(0, "Maneuvering Thruster", 1), agility);
        let (a6, t6, s6) = of(&rig(6, "Maneuvering Thruster", 1), agility);
        assert!(a0 > 1.0 && a6 > a0 && t6 > t0 && s6 == 1.0, "thrusters: pick-up and turning, more with more energy");
        let (_, _, s) = of(&rig(3, "Actuator", 1), agility);
        assert!(s > 1.0, "an actuator raises the top speed");
        for (rarity, least) in ACTUATOR_POWERED.iter().enumerate().take(4) {
            let (_, _, s) = of(&rig(0, "Actuator", rarity as u8), agility);
            assert!(s >= 1.0 + least, "a powered actuator of rarity {rarity} is felt: {s}");
        }
        for rarity in 0..4 {
            let plain = rig(3, "Actuator", rarity);
            let mut own = plain.clone();
            own.parts[0].tiles.last_mut().unwrap().makers = true;
            let (p, o) = (of(&plain, agility), of(&own, agility));
            assert!(((o.2 - 1.0) / (p.2 - 1.0) - VELOCITY_OWN).abs() < 1e-3, "Velocity's own: {} against {}", o.2, p.2);
            assert_eq!((o.0, o.1), (p.0, p.1), "the rest is the same");
            own.parts[0].tiles.remove(0);
            assert_eq!(of(&own, agility).2, 1.0, "and it needs energy like any other");
        }
        let mut dark = rig(0, "Actuator", 3);
        dark.parts[0].tiles.remove(0); // no reactor
        assert_eq!(of(&dark, agility).2, 1.0, "with no energy it does nothing");
        assert!(of(&rig(6, "Anchor", 1), anchor) > of(&rig(0, "Anchor", 1), anchor), "an anchor holds harder with more energy");
        assert_eq!(of(&rig(0, "Amplifier", 1), anchor), 0.0);
        assert_eq!(reactive(&rig(0, "Reactive Plating", 4)), Some(REACTIVE_SHARE[4]));
        assert!(of(&rig(2, "Phase Shifter", 4), phase), "a fed Mythic shifter works");
        assert!(!of(&rig(2, "Phase Shifter", 3), phase), "below Mythic it does nothing");
    }
}
