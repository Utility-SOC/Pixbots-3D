//! Seven tiles new in 3D (2026-11-28; the user: "add them"). Each reads the energy the flow carries into its tiles and, like every accessory,
//! gets better with more (`k = e / (e + HALF_ENERGY)`).
//! - **Ram Plate**: running into an enemy bot hurts it, harder the faster you go and the more energy the plates get. Landing on one crushes it.
//! - **Capacitor**: banks energy between waves; the first volley of each wave hits `1 + CAPACITOR_MAX * k` times as hard.
//! - **Decoy Projector**: now and then leaves a hologram of the bot where it stands; enemies chase and shoot it while it lasts.
//! - **Point-Defence Turret**: shoots down enemy shots that come near the bot, one at a time on a short cooldown.
//! - **Tractor Beam** (Mythic only, the user): pulls the enemy bot in the aim toward you. (The Magnet pulls loot.)
//! - **Overclock**: a hot amplifier (`flow::OVERCLOCK_PUSH`); with heat on, the bot runs hotter for each one.
//! - **Spotter Uplink**: the player's seeking missiles and homing shots go for a vehicle's weak spots.
use crate::flow::BuildFlow;
use crate::model::Build;
use pixbots_sim::Gadgets;

pub const HALF_ENERGY: f64 = 60.0;
pub const RAM_DAMAGE: f32 = 120.0;
/// Landing on an enemy with a Ram Plate: the share of its hit points a hard landing takes, unpowered; three times that at full power (the owner,
/// 2027-01-01: "if I have a well powered ram plate equipped and i land on an enemy it should probably destroy them").
pub const STOMP_SHARE: f32 = 0.45;
pub const CAPACITOR_MAX: f32 = 3.0;
pub const DECOY_EVERY: f32 = 14.0;
pub const DECOY_LASTS: f32 = 3.0;
pub const PD_RANGE: f32 = 40.0;
pub const PD_EVERY: f32 = 1.2;
pub const TRACTOR_RANGE: f32 = 160.0;
pub const TRACTOR_PULL: f32 = 18.0;
pub const OVERCLOCK_HEAT: f32 = 0.25;

/// Energy into every tile of `kind`, how many there are, and the best rarity.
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

fn k(e: f64) -> f32 {
    (e / (e + HALF_ENERGY)) as f32
}

/// What the build's new tiles give the sim (nothing set where the build has none).
pub fn gadgets(build: &Build, flow: &BuildFlow) -> Gadgets {
    let mut g = Gadgets::default();
    let (e, n, _) = fed(build, flow, "Ram Plate");
    if n > 0 {
        g.ram = Some(RAM_DAMAGE * (1.0 + 2.0 * k(e)));
        g.stomp = Some(STOMP_SHARE * (1.0 + 2.0 * k(e)));
    }
    let (e, n, _) = fed(build, flow, "Capacitor");
    if n > 0 {
        g.capacitor = Some(1.0 + CAPACITOR_MAX * k(e));
    }
    let mut fed_decoys: Vec<(crate::model::BodySlot, i32, i32, f64, Option<(crate::model::BodySlot, i32, i32)>)> = Vec::new();
    for p in &build.parts {
        for t in p.tiles.iter().filter(|t| t.tile_type == "Decoy Projector") {
            let e: f64 = flow.outputs.iter().filter(|o| o.part == p.slot && o.coord == (t.coord.q, t.coord.r)).map(|o| o.magnitude).sum();
            if e > 0.0 {
                fed_decoys.push((p.slot, t.coord.q, t.coord.r, e, t.decoy_sync));
            }
        }
    }
    if !fed_decoys.is_empty() {
        let total_e: f64 = fed_decoys.iter().map(|d| d.3).sum();
        let kk = k(total_e);
        g.decoy = Some((DECOY_EVERY / (1.0 + kk), DECOY_LASTS * (1.0 + kk)));
        // Resolve sync groups: follow decoy_sync chains (capped at len to avoid cycles)
        let mut root_of = vec![0usize; fed_decoys.len()];
        for i in 0..fed_decoys.len() {
            let mut cur = i;
            for _ in 0..fed_decoys.len() {
                let Some(target) = fed_decoys[cur].4 else { break };
                let Some(next) = fed_decoys.iter().position(|d| (d.0, d.1, d.2) == target) else { break };
                if next == i {
                    break;
                }
                cur = next;
            }
            root_of[i] = cur;
        }
        let mut distinct_roots: Vec<usize> = Vec::new();
        for &r in &root_of {
            if !distinct_roots.contains(&r) {
                distinct_roots.push(r);
            }
        }
        let n_groups = distinct_roots.len().max(1);
        for (i, d) in fed_decoys.iter().enumerate().take(8) {
            let gi = distinct_roots.iter().position(|&r| r == root_of[i]).unwrap_or(0);
            let ki = k(d.3);
            let interval = DECOY_EVERY / (1.0 + ki);
            let duration = DECOY_LASTS * (1.0 + ki);
            let phase = gi as f32 / n_groups as f32 * interval;
            g.decoy_gens[i] = Some(pixbots_sim::weapons::DecoyGenSpec { interval, duration, phase, group: gi as u8 });
        }
    }
    let (e, n, _) = fed(build, flow, "Point-Defence Turret");
    if n > 0 {
        let kk = k(e);
        g.point_defence = Some((PD_RANGE * (1.0 + 0.5 * kk), PD_EVERY / (1.0 + 1.5 * kk)));
    }
    let (e, n, best) = fed(build, flow, "Tractor Beam");
    if n > 0 && best >= 4 {
        let kk = k(e);
        g.tractor = Some((TRACTOR_RANGE * (1.0 + 0.5 * kk), TRACTOR_PULL * (1.0 + kk)));
    }
    let (_, n, _) = fed(build, flow, "Overclock");
    g.overclock_heat = 1.0 + OVERCLOCK_HEAT * n as f32;
    let (_, n, _) = fed(build, flow, "Spotter Uplink");
    g.uplink = n > 0;
    // a Mythic Actuator rams in its style (G's schools), with or without a Ram Plate
    g.ram_school = build.parts.iter().flat_map(|p| p.tiles.iter()).find(|t| t.tile_type == "Actuator" && t.rarity >= 4).map(|t| t.mode % 3);
    if let Some(school) = g.ram_school {
        let base = g.ram.unwrap_or(RAM_DAMAGE);
        g.ram = Some(base * [0.7, 1.5, 1.0][school as usize]);
    }
    g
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

    fn of(b: &Build) -> Gadgets {
        gadgets(b, &crate::flow::simulate_build(b))
    }

    #[test]
    fn a_mythic_actuator_rams_in_its_style_and_a_mythic_chopper_splits_its_mount() {
        let mut b = rig(0, "Actuator", 4);
        assert_eq!(of(&b).ram_school, Some(0), "VELOCITY by default");
        let soft = of(&b).ram.unwrap();
        for t in b.parts[0].tiles.iter_mut().filter(|t| t.tile_type == "Actuator") {
            t.mode = 1;
        }
        assert!(of(&b).ram.unwrap() > soft, "EMBER rams harder");
        assert!(of(&rig(0, "Actuator", 3)).ram.is_none(), "below Mythic: no ramming without a plate");
        let mut mount = Tile::fresh("Weapon Mount", 2);
        mount.coord = HexCoord::new(5, 5);
        let mut chop = Tile::fresh("Chopper", 4);
        chop.coord = HexCoord::new(6, 5);
        chop.mode = 2;
        let part = Part {
            slot: BodySlot::Torso,
            rarity: 3,
            name: "t".into(),
            hexes: vec![mount.coord, chop.coord],
            fixed_sinks: vec![],
            tiles: vec![mount.clone(), chop],
            blocks: None,
            grown: None,
        };
        assert_eq!(crate::shots::chopper_split(&part, &mount), 8);
    }

    #[test]
    fn each_new_tile_turns_up_and_more_energy_makes_it_better() {
        assert_eq!(of(&rig(0, "Amplifier", 1)), Gadgets { overclock_heat: 1.0, ..Default::default() }, "none of them: nothing set");
        assert!(of(&rig(6, "Ram Plate", 1)).ram > of(&rig(0, "Ram Plate", 1)).ram);
        assert!(of(&rig(6, "Ram Plate", 1)).stomp > of(&rig(0, "Ram Plate", 1)).stomp && of(&rig(0, "Ram Plate", 1)).stomp.is_some());
        assert!(of(&rig(6, "Capacitor", 1)).capacitor > of(&rig(0, "Capacitor", 1)).capacitor);
        let (slow, fast) = (of(&rig(0, "Decoy Projector", 1)).decoy.unwrap(), of(&rig(6, "Decoy Projector", 1)).decoy.unwrap());
        assert!(fast.0 < slow.0 && fast.1 > slow.1, "more often, longer");
        let (a, b) = (of(&rig(0, "Point-Defence Turret", 1)).point_defence.unwrap(), of(&rig(6, "Point-Defence Turret", 1)).point_defence.unwrap());
        assert!(b.0 > a.0 && b.1 < a.1, "further, faster");
        assert!(of(&rig(2, "Tractor Beam", 3)).tractor.is_none(), "a tractor beam works only at Mythic");
        assert!(of(&rig(2, "Tractor Beam", 4)).tractor.is_some());
        assert!(of(&rig(0, "Overclock", 1)).overclock_heat > 1.0);
        assert!(of(&rig(0, "Spotter Uplink", 1)).uplink);
    }
}
