//! The garage's coach: a few plain sentences about what is wrong with the bot on the grid, or what to try next, worked out from the real energy flow.
//!
//! The user, 2026-12-04: two outside playtesters could not tell why their builds were weak and could not optimise them. The research on approachable
//! complex games (reports/Making complex games approachable.md) says to show the reason in the build itself, at the moment it matters, rather than send
//! the player to a manual. So this reads the same simulation the garage's numbers come from and names the weakest link, most urgent first.
//! Pure and cheap: it takes a build and its flow and returns text, so it can be tested without a window.

use crate::flow::{BuildFlow, OutputKind};
use crate::model::Build;

/// The most lines the coach ever gives: more than that is a wall, and a wall is not read.
pub const MAX_LINES: usize = 3;

fn is_gun(t: &str) -> bool {
    matches!(t, "Weapon Mount" | "Missile Rack")
}

fn part_word(s: crate::model::BodySlot) -> &'static str {
    match s {
        crate::model::BodySlot::Head => "HEAD",
        crate::model::BodySlot::Torso => "TORSO",
        crate::model::BodySlot::LeftArm => "LEFT ARM",
        crate::model::BodySlot::RightArm => "RIGHT ARM",
        crate::model::BodySlot::LeftLeg => "LEFT LEG",
        crate::model::BodySlot::RightLeg => "RIGHT LEG",
        crate::model::BodySlot::Backpack => "BACKPACK",
        crate::model::BodySlot::Drone => "DRONE",
    }
}

/// What the haul holds that is worth laying on the grid: (tile name, count). Reflectors, amplifiers, splitters, infusers and mounts.
pub type Spare = (String, u32);

/// Where each silent gun's supply stops: the hex to look at, for the garage to ring. It is the hex next to the nearest powered tile, on the
/// shortest way (within the gun's own part) from there to the gun; a part with no energy at all gets the gun itself (the break is upstream).
pub fn breaks(build: &Build, flow: &BuildFlow) -> Vec<(crate::model::BodySlot, (i32, i32))> {
    let mut out = Vec::new();
    for p in &build.parts {
        let fed = |h: crate::HexCoord| flow.parts.iter().filter(|f| f.slot == Some(p.slot)).any(|f| f.cell((h.q, h.r)).is_some_and(|c| c.energy > 1e-9));
        for gun in p.tiles.iter().filter(|t| is_gun(&t.tile_type)) {
            if flow
                .outputs
                .iter()
                .any(|o| o.part == p.slot && o.coord == (gun.coord.q, gun.coord.r) && matches!(o.kind, OutputKind::Weapon) && o.magnitude > 1e-9)
            {
                continue;
            }
            // walk out from the gun until a fed hex turns up, remembering the way back
            let mut seen = vec![(gun.coord, usize::MAX)];
            let mut at = 0;
            let mut found = None;
            while at < seen.len() && found.is_none() {
                let here = seen[at].0;
                for d in 0..6 {
                    let n = here.neighbor(d);
                    if !p.hexes.contains(&n) || seen.iter().any(|s| s.0 == n) {
                        continue;
                    }
                    seen.push((n, at));
                    if fed(n) {
                        found = Some(at);
                        break;
                    }
                }
                at += 1;
            }
            let hex = found.map_or(gun.coord, |i| seen[i].0);
            let mark = (p.slot, (hex.q, hex.r));
            if !out.contains(&mark) {
                out.push(mark);
            }
        }
    }
    out
}

/// The coach's lines for `build` (with its `flow`) and the tiles spare in the haul, most urgent first, at most `MAX_LINES`.
pub fn advise(build: &Build, flow: &BuildFlow, spare: &[Spare]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let guns: Vec<(crate::model::BodySlot, (i32, i32))> =
        build.parts.iter().flat_map(|p| p.tiles.iter().filter(|t| is_gun(&t.tile_type)).map(move |t| (p.slot, (t.coord.q, t.coord.r)))).collect();
    if guns.is_empty() {
        out.push("NO GUN. PLACE A WEAPON MOUNT FROM THE HAUL ON AN ARM TO FIRE.".into());
        return out;
    }
    let fed =
        |slot, coord: (i32, i32)| flow.outputs.iter().any(|o| o.part == slot && o.coord == coord && matches!(o.kind, OutputKind::Weapon) && o.magnitude > 1e-9);
    let silent: Vec<&(crate::model::BodySlot, (i32, i32))> = guns.iter().filter(|(s, c)| !fed(*s, *c)).collect();
    if !silent.is_empty() {
        let names: Vec<&'static str> = silent.iter().map(|(s, _)| part_word(*s)).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
        out.push(format!("{} OF {} GUNS GET NO ENERGY ({}). SEE THE RED RING, OR PRESS FIX ROUTING.", silent.len(), guns.len(), names.join(", ")));
    }
    let useful: u32 = spare
        .iter()
        .filter(|(n, _)| matches!(n.as_str(), "Amplifier" | "Reflector" | "Splitter" | "Elemental Infuser" | "Weapon Mount"))
        .map(|(_, c)| *c)
        .sum();
    if useful > 0 {
        out.push(format!("{useful} SPARE TILES IN HAUL. PRESS J TO PLACE THEM, OR DRAG TO A HEX."));
    }
    if flow.generated > 1e-9 {
        let lost = flow.lost() / flow.generated;
        if lost > 0.25 && silent.is_empty() {
            out.push(format!("{:.0}% REACTOR ENERGY LOST ON EMPTY HEXES. FILL GAPS OR PRESS FIX ROUTING.", lost * 100.0));
        }
    }
    let looping = flow.parts.iter().any(|p| p.saturated || p.cells.iter().any(|c| c.looping));
    if looping {
        out.push("ENERGY LOOP DETECTED. TURN OR REMOVE A REFLECTOR TO LET IT OUT.".into());
    }
    if flow.parts.iter().any(|p| p.cells.iter().any(|c| c.overload)) {
        out.push("A TILE IS OVERLOADED. SPLIT THE FLOW WITH A SPLITTER OR USE A RARER TILE.".into());
    }
    // every mount fires plain kinetic: no infuser in the build at all
    let has_infuser = build.parts.iter().any(|p| p.tiles.iter().any(|t| t.tile_type == "Elemental Infuser"));
    if !has_infuser && silent.is_empty() {
        out.push("GUNS FIRE PLAIN SHOTS. ADD AN ELEMENTAL INFUSER FOR FIRE, ICE OR SHOCK.".into());
    }
    if out.is_empty() {
        out.push("ALL GUNS FED. ADD AN AMPLIFIER IN FRONT OF A GUN TO BOOST DPS.".into());
    }
    out.truncate(MAX_LINES);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{BodySlot, Tile};

    fn starter() -> Build {
        crate::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap()
    }

    fn lines(b: &Build, spare: &[Spare]) -> Vec<String> {
        advise(b, &crate::flow::simulate_build(b), spare)
    }

    #[test]
    fn a_healthy_starter_gets_a_next_step_and_no_alarm() {
        let l = lines(&starter(), &[]);
        assert!(!l.is_empty() && l.len() <= MAX_LINES);
        assert!(!l.iter().any(|x| x.contains("GET NO ENERGY") || x.contains("NO GUN")), "{l:?}");
    }

    #[test]
    fn a_bot_with_no_gun_is_told_to_place_one_first() {
        let mut b = starter();
        for p in &mut b.parts {
            p.tiles.retain(|t| !is_gun(&t.tile_type));
        }
        let l = lines(&b, &[]);
        assert_eq!(l.len(), 1);
        assert!(l[0].contains("NO GUN"));
    }

    #[test]
    fn a_gun_the_energy_cannot_reach_is_named_by_part_and_count() {
        let mut b = starter();
        // the reactor stops feeding west: nothing reaches the left arm
        let core = b.parts.iter_mut().find(|p| p.slot == BodySlot::Torso).and_then(|p| p.tiles.iter_mut().find(|t| t.tile_type == "Core Reactor")).unwrap();
        core.faces = vec![0];
        let l = lines(&b, &[]);
        assert!(l[0].contains("GET NO ENERGY") && l[0].contains("LEFT ARM") && l[0].contains("FIX ROUTING"), "{l:?}");
    }

    #[test]
    fn a_silent_gun_is_ringed_and_a_fed_bot_has_no_rings() {
        let b = starter();
        assert!(breaks(&b, &crate::flow::simulate_build(&b)).is_empty(), "a fed bot has none");
        let mut b = starter();
        let core = b.parts.iter_mut().find(|p| p.slot == BodySlot::Torso).and_then(|p| p.tiles.iter_mut().find(|t| t.tile_type == "Core Reactor")).unwrap();
        core.faces = vec![0];
        let marks = breaks(&b, &crate::flow::simulate_build(&b));
        let arm = b.part(BodySlot::LeftArm).unwrap();
        assert!(marks.iter().any(|m| m.0 == BodySlot::LeftArm && arm.hexes.contains(&crate::HexCoord::new(m.1 .0, m.1 .1))), "{marks:?}");
    }

    #[test]
    fn spare_tiles_are_pointed_at_and_useless_ones_are_not() {
        let b = starter();
        let some = lines(&b, &[("Amplifier".into(), 3), ("Splitter".into(), 1)]);
        assert!(some.iter().any(|x| x.contains("4 SPARE TILES")), "{some:?}");
        let none = lines(&b, &[("Scrap Plate".into(), 9)]);
        assert!(!none.iter().any(|x| x.contains("SPARE")), "{none:?}");
        let _ = Tile::fresh("Amplifier", 0);
    }

    #[test]
    fn the_coach_never_gives_more_than_its_cap_and_every_line_fits_a_banner() {
        let mut b = starter();
        let core = b.parts.iter_mut().find(|p| p.slot == BodySlot::Torso).and_then(|p| p.tiles.iter_mut().find(|t| t.tile_type == "Core Reactor")).unwrap();
        core.faces = vec![1];
        let l = lines(&b, &[("Amplifier".into(), 2)]);
        assert!(l.len() <= MAX_LINES);
        assert!(l.iter().all(|x| x.len() <= 100), "{l:?}");
    }
}
