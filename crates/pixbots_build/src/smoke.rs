//! Smoke Grenade (G's `SmokeGrenadeTile`): the tile stores the energy the flow carries into it. Its **rarity** sets the base numbers (G's
//! tables: refill 10, 8.5, 7, 5.5, 4 seconds; the cloud lingers 4, 5, 6, 7.5, 9 seconds; its radius, scaled to the 3D table) and, like every
//! accessory (the user, 2026-11-27: more power in, a better accessory), the **energy** reaching it improves all three through one power
//! factor `k = e / (e + HALF_ENERGY)`: up to twice as fast a refill, and up to half again the radius and the time it lingers.
//! Several grenades: the best tile counts, with all their energy.
use crate::flow::BuildFlow;
use crate::model::Build;
use pixbots_sim::smoke::SmokeSpec;

pub const RECHARGE: [f32; 5] = [10.0, 8.5, 7.0, 5.5, 4.0];
pub const DURATION: [f32; 5] = [4.0, 5.0, 6.0, 7.5, 9.0];
pub const RADIUS: [f32; 5] = [26.0, 31.0, 36.0, 42.0, 50.0];
pub const HALF_ENERGY: f64 = 60.0;

pub fn smoke(build: &Build, flow: &BuildFlow) -> Option<SmokeSpec> {
    let mut best: Option<u8> = None;
    let mut power = 0.0f64;
    for part in &build.parts {
        for t in part.tiles.iter().filter(|t| t.tile_type == "Smoke Grenade") {
            best = Some(best.map_or(t.rarity, |b| b.max(t.rarity)));
            power += flow
                .parts
                .iter()
                .find(|f| f.slot == Some(part.slot))
                .and_then(|f| f.cells.iter().find(|c| c.coord == (t.coord.q, t.coord.r)))
                .map_or(0.0, |c| c.energy);
        }
    }
    let r = best?.min(4) as usize;
    let k = (power / (power + HALF_ENERGY)) as f32;
    Some(SmokeSpec { recharge: RECHARGE[r] / (1.0 + k), radius: RADIUS[r] * (1.0 + 0.5 * k), duration: DURATION[r] * (1.0 + 0.5 * k) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{BodySlot, Part, Tile};
    use pixbots_core::hex::HexCoord;

    fn rig(amps: usize, grenade: Option<u8>) -> Build {
        let mut core = Tile::fresh("Core Reactor", 2);
        core.coord = HexCoord::new(0, 0);
        core.faces = vec![0];
        let mut tiles = vec![core];
        for k in 0..amps {
            let mut a = Tile::fresh("Amplifier", 1);
            a.coord = HexCoord::new(k as i32 + 1, 0);
            tiles.push(a);
        }
        if let Some(r) = grenade {
            let mut g = Tile::fresh("Smoke Grenade", r);
            g.coord = HexCoord::new(amps as i32 + 1, 0);
            tiles.push(g);
        }
        let hexes: Vec<HexCoord> = (0..10).map(|q| HexCoord::new(q, 0)).collect();
        Build {
            name: "b".into(),
            parts: vec![Part { slot: BodySlot::Torso, rarity: 3, name: "t".into(), hexes, fixed_sinks: vec![], tiles, blocks: None, grown: None }],
        }
    }

    fn of(b: &Build) -> Option<SmokeSpec> {
        smoke(b, &crate::flow::simulate_build(b))
    }

    #[test]
    fn rarity_sets_the_grenade_and_power_makes_it_better() {
        assert!(of(&rig(0, None)).is_none(), "no tile, no grenade");
        let (low, high) = (of(&rig(0, Some(0))).unwrap(), of(&rig(0, Some(4))).unwrap());
        assert!(high.recharge < low.recharge && high.radius > low.radius && high.duration > low.duration);
        let fed = of(&rig(6, Some(0))).unwrap();
        assert!(fed.recharge < low.recharge && fed.radius > low.radius && fed.duration > low.duration, "more energy in: {fed:?} vs {low:?}");
    }
}
