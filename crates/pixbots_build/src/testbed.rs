//! The Heartwood testbed: an all-Mythic bot built to push the engine, for working from.
//!
//! Everything is Mythic (parts and tiles), on Heartwood Biologics' hex shapes (`partgen`, maker 7). It deliberately **loops**: each arm has a ring of twelve
//! hexes, corners of Reflectors turning the packet round, between them Amplifiers, an Infuser, a Catalyst and a Prime Circuit, and one Splitter that both lets
//! the arm's energy in and leaks part of every lap out to the mounts. The rest of each lap goes round again, so the amplifiers act on the same energy lap
//! after lap until the simulator's step limit stops it (the build shows as looping; that is the point).
//!
//! - **Left arm**: lightning. **Right arm**: nuclear. Two Weapon Mounts per arm.
//! - **Fire groups**: left arm group 1, right arm group 2, the fire missiles group 3, the ice missiles group 4 (so four buttons, four kinds of fire).
//! - **Backpack**: a Microcore and four Missile Racks, two fire and two ice, each behind an Infuser and an Amplifier.
//! - **Torso**: a Mythic Core Reactor (all six faces) with amplifiers on the lines to the links.
//! - **Legs and head**: Shield Generators (nine in all) on their intakes' faces: a very large shield.

use crate::model::{BodySlot, Build, Part, Tile};
use crate::partgen::generate;
use pixbots_core::hex::HexCoord;

const HEARTWOOD: usize = 7;
const MYTHIC: u8 = 4;

fn h(q: i32, r: i32) -> HexCoord {
    HexCoord::new(q, r)
}

/// Mirror a hex left to right (x to -x): (q, r) becomes (-q - r, r).
fn mirror(c: HexCoord) -> HexCoord {
    h(-c.q - c.r, c.r)
}

/// Mirror a direction (0 east, 1 south-east, 2 south-west, 3 west, 4 north-west, 5 north-east).
fn mirror_dir(d: u8) -> u8 {
    [3, 2, 1, 0, 5, 4][d as usize % 6]
}

/// Add a hex to the part's field if it is not there.
fn ensure(p: &mut Part, c: HexCoord) {
    if !p.hexes.contains(&c) {
        p.hexes.push(c);
    }
}

/// Put a Mythic tile of `kind` on `c` (the hex is added to the field if needed), set up by `f`.
fn put(p: &mut Part, kind: &str, c: HexCoord, f: impl FnOnce(&mut Tile)) {
    ensure(p, c);
    assert!(!p.tiles.iter().any(|t| t.coord == c), "{:?}: {kind} on an occupied hex {c:?}", p.slot);
    let mut t = Tile::fresh(kind, MYTHIC);
    t.coord = c;
    f(&mut t);
    p.tiles.push(t);
}

fn all_mythic(p: &mut Part) {
    all_at(p, MYTHIC);
}

fn all_at(p: &mut Part, rarity: u8) {
    p.rarity = rarity;
    for t in p.tiles.iter_mut() {
        t.rarity = rarity;
    }
    p.hexes.sort_by_key(|c| (c.r, c.q));
    p.hexes.dedup();
}

/// An arm: the intake sends its energy east (or west, mirrored), through one amplifier, into a ring of twelve hexes round (4, 0) with a splitter on its west
/// corner. `element` is the infuser's and catalyst's element. The ring's corners are Reflectors turning the packet 60 degrees each, so it circulates.
fn arm(slot: BodySlot, element: u8) -> Part {
    looped_arm(slot, element, HEARTWOOD, MYTHIC, 11, true).expect("arm template")
}

/// The testbed's looping arm for any maker and rarity (the tournament's kitted arms, P3.10: "kitted components have aggressive loops"). `full` keeps the infuser,
/// catalyst and prime circuit on the ring; without it the ring is only reflectors, amplifiers and the splitter (a less kitted arm).
pub fn looped_arm(slot: BodySlot, element: u8, maker: usize, rarity: u8, seed: u32, full: bool) -> Option<Part> {
    let left = slot == BodySlot::LeftArm;
    let mut p = generate(slot, rarity, maker, seed)?;
    let m = |c: HexCoord| if left { mirror(c) } else { c };
    let md = |d: u8| if left { mirror_dir(d) } else { d };
    let rot = if left { 5 } else { 1 };
    // the generated mount sits at the end of the ray: it goes (two mounts of our own are placed), and the ring's hexes are made sure of
    p.tiles.retain(|t| t.tile_type != "Weapon Mount");
    for c in
        [h(2, 0), h(3, -1), h(4, -2), h(5, -2), h(6, -2), h(6, -1), h(6, 0), h(5, 1), h(4, 2), h(3, 2), h(2, 2), h(2, 1), h(3, 0), h(2, -1), h(1, 0), h(4, 0)]
    {
        ensure(&mut p, m(c));
    }
    for t in p.tiles.iter_mut().filter(|t| t.tile_type == "Energy Intake") {
        t.faces = vec![md(0)];
    }
    put(&mut p, "Amplifier", m(h(1, 0)), |_| {});
    put(&mut p, "Splitter", m(h(2, 0)), |t| t.faces = vec![md(5), md(0), md(4)]);
    for c in [h(4, -2), h(6, -2), h(6, 0), h(4, 2), h(2, 2)] {
        put(&mut p, "Reflector", m(c), |t| t.rotation = rot);
    }
    put(&mut p, "Amplifier", m(h(3, -1)), |_| {});
    if full {
        put(&mut p, "Prime Circuit", m(h(5, -2)), |t| t.syn = Some(element));
    }
    put(&mut p, "Amplifier", m(h(6, -1)), |_| {});
    if full {
        put(&mut p, "Catalyst", m(h(5, 1)), |t| t.syn = Some(element));
    }
    put(&mut p, "Amplifier", m(h(3, 2)), |_| {});
    if full {
        put(&mut p, "Elemental Infuser", m(h(2, 1)), |t| t.syn = Some(element));
    }
    // two weapon mounts: one inside the ring beside the splitter, one just outside it
    // fire groups: the left arm (lightning) is group 1, the right arm (nuclear) group 2
    let group: u8 = if left { 0b00001 } else { 0b00010 } | 0b10000; // group 5 is everything
    put(&mut p, "Weapon Mount", m(h(3, 0)), |t| t.groups = group);
    put(&mut p, "Weapon Mount", m(h(2, -1)), |t| t.groups = group);
    all_at(&mut p, rarity);
    Some(p)
}

/// The backpack: a Microcore in the middle with four lines out, each a Nuclear Infuser, an Amplifier and a SEEKING Missile Rack pointed out at 0, 90, 180 and 270
/// degrees (the user, 2026-11-25: seeking nuclear missiles shooting out in all four directions).
fn pack() -> Part {
    let mut p = generate(BodySlot::Backpack, MYTHIC, HEARTWOOD, 12).expect("pack template");
    let lines: [(u8, u8); 4] = [(0, 10), (3, 10), (1, 10), (4, 10)]; // (direction on the field, element): nuclear on all four
    ensure(&mut p, h(0, 0));
    for (d, _) in lines {
        let mut c = h(0, 0);
        for _ in 0..3 {
            c = c.neighbor(d as usize);
            ensure(&mut p, c);
        }
    }
    put(&mut p, "Microcore", h(0, 0), |t| {
        t.syn = Some(0);
        t.faces = lines.iter().map(|l| l.0).collect();
    });
    for (k, (d, element)) in lines.into_iter().enumerate() {
        let a = h(0, 0).neighbor(d as usize);
        let b = a.neighbor(d as usize);
        let c = b.neighbor(d as usize);
        put(&mut p, "Elemental Infuser", a, |t| t.syn = Some(element));
        put(&mut p, "Amplifier", b, |_| {});
        // all four racks are group 3 (and group 5, everything); each seeks, and leaves the bot at 0, 90, 180 or 270 degrees
        put(&mut p, "Missile Rack", c, |t| {
            t.groups = 0b00100 | 0b10000;
            t.mode = 0;
            t.heading = Some([0u8, 6, 12, 18][k]);
        });
    }
    all_mythic(&mut p);
    p
}

/// A part whose intake feeds shield generators on three of its faces.
fn shielded(slot: BodySlot, seed: u32) -> Part {
    let mut p = generate(slot, MYTHIC, HEARTWOOD, seed).expect("template");
    for t in p.tiles.iter_mut().filter(|t| t.tile_type == "Energy Intake") {
        t.faces = vec![0, 1, 5];
    }
    for d in [0usize, 1, 5] {
        put(&mut p, "Shield Generator", h(0, 0).neighbor(d), |_| {});
    }
    all_mythic(&mut p);
    p
}

/// The chassis: a Mythic Core Reactor (raw, so the infusers have something to convert) with an amplifier or two on each line out to a link.
fn torso() -> Part {
    let mut p = generate(BodySlot::Torso, MYTHIC, HEARTWOOD, 10).expect("torso template");
    for t in p.tiles.iter_mut().filter(|t| t.tile_type == "Core Reactor") {
        t.syn = Some(0);
    }
    let links: Vec<(String, HexCoord)> = p.tiles.iter().filter(|t| crate::flow::is_link(&t.tile_type)).map(|t| (t.tile_type.clone(), t.coord)).collect();
    for (name, at) in links {
        let dist = at.q.abs().max(at.r.abs()).max((at.q + at.r).abs());
        let dir = (0..6).find(|d| {
            let mut c = h(0, 0);
            for _ in 0..dist {
                c = c.neighbor(*d);
            }
            c == at
        });
        let Some(dir) = dir else { continue };
        let amps = if name.contains("Arm") && dist >= 3 { 2 } else { 1.min(dist - 1) };
        let mut c = h(0, 0);
        for _ in 0..amps {
            c = c.neighbor(dir);
            put(&mut p, "Amplifier", c, |_| {});
        }
    }
    all_mythic(&mut p);
    p
}

/// The testbed build.
pub fn heartwood_testbed() -> Build {
    let parts = vec![
        torso(),
        shielded(BodySlot::Head, 13),
        arm(BodySlot::LeftArm, 3),
        arm(BodySlot::RightArm, 10),
        shielded(BodySlot::LeftLeg, 14),
        shielded(BodySlot::RightLeg, 15),
        pack(),
    ];
    Build { name: "Heartwood Testbed".into(), parts }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flow::{simulate_build, OutputKind};
    use crate::shots::previews;
    use pixbots_sim::WeaponKind;

    fn count(p: &Part, kind: &str) -> usize {
        p.tiles.iter().filter(|t| t.tile_type == kind).count()
    }

    #[test]
    fn everything_in_the_testbed_is_mythic_and_the_loadout_is_what_was_asked_for() {
        let b = heartwood_testbed();
        assert!(b.parts.iter().all(|p| p.rarity == 4), "every part is Mythic");
        assert!(b.parts.iter().flat_map(|p| p.tiles.iter()).all(|t| t.rarity == 4), "every tile is Mythic");
        assert!(b.parts.iter().all(|p| crate::partgen::is_generated(p)), "all on Heartwood's generated shapes");
        for slot in [BodySlot::LeftArm, BodySlot::RightArm] {
            assert_eq!(count(b.part(slot).unwrap(), "Weapon Mount"), 2, "{slot:?}: two weapon mounts");
        }
        assert_eq!(count(b.part(BodySlot::Backpack).unwrap(), "Missile Rack"), 4, "four missile racks on the back");
        let shields: usize = b.parts.iter().map(|p| count(p, "Shield Generator")).sum();
        assert!(shields >= 9, "a lot of shield generators: {shields}");
        let core = b.part(BodySlot::Torso).unwrap().tiles.iter().find(|t| t.tile_type == "Core Reactor").unwrap();
        assert_eq!(core.faces.len(), 6, "the Mythic reactor outputs on all six sides");
        for p in &b.parts {
            assert!(p.tiles.iter().all(|t| p.hexes.contains(&t.coord)), "{:?}: every tile is on the field", p.slot);
        }
    }

    #[test]
    fn the_arms_loop_on_purpose_and_the_elements_are_what_was_asked_for() {
        let b = heartwood_testbed();
        let f = simulate_build(&b);
        for slot in [BodySlot::LeftArm, BodySlot::RightArm] {
            let part = f.parts.iter().find(|p| p.slot == Some(slot)).unwrap();
            assert!(part.saturated, "{slot:?}: the loop runs until the simulator's step limit");
            let mounts: Vec<f64> = f.outputs.iter().filter(|o| o.part == slot && o.kind == OutputKind::Weapon).map(|o| o.magnitude).collect();
            assert_eq!(mounts.len(), 2);
            assert!(mounts.iter().all(|m| *m > 1.0e5), "{slot:?}: the loop over-leverages the energy: {mounts:?}");
        }
        let shots = previews(&b, &f);
        let of = |slot: BodySlot| shots.iter().filter(|s| s.slot == slot).collect::<Vec<_>>();
        assert!(of(BodySlot::LeftArm).iter().all(|s| s.elem == 3), "the left arm is lightning");
        assert!(of(BodySlot::RightArm).iter().all(|s| s.elem == 10 && s.kind == WeaponKind::Nuclear), "the right arm is nuclear");
        let pack = of(BodySlot::Backpack);
        assert_eq!(pack.len(), 4);
        assert!(pack.iter().all(|s| s.elem == 10), "four nuclear missiles");
        let mut headings: Vec<u8> =
            b.part(BodySlot::Backpack).unwrap().tiles.iter().filter(|t| t.tile_type == "Missile Rack").map(|t| t.heading.unwrap()).collect();
        headings.sort();
        assert_eq!(headings, vec![0, 6, 12, 18], "out at 0, 90, 180 and 270 degrees");
        assert!(b.part(BodySlot::Backpack).unwrap().tiles.iter().filter(|t| t.tile_type == "Missile Rack").all(|t| t.mode == 0), "all seeking");
    }

    #[test]
    fn the_testbed_has_four_fire_groups_of_two_mounts_each_and_a_fifth_with_all_eight() {
        let b = heartwood_testbed();
        let mut n = [0usize; 6];
        for t in b.parts.iter().flat_map(|p| p.tiles.iter()).filter(|t| matches!(t.tile_type.as_str(), "Weapon Mount" | "Missile Rack")) {
            for g in 0..6 {
                n[g] += (t.groups >> g & 1) as usize;
            }
        }
        assert_eq!(n, [2, 2, 4, 0, 8, 0]);
        let shots = previews(&b, &simulate_build(&b));
        let of = |g: u8| shots.iter().filter(|s| s.groups >> g & 1 != 0).map(|s| (s.slot, s.elem)).collect::<Vec<_>>();
        assert!(of(0).iter().all(|s| s.0 == BodySlot::LeftArm && s.1 == 3), "group 1: the lightning arm");
        assert!(of(1).iter().all(|s| s.0 == BodySlot::RightArm && s.1 == 10), "group 2: the nuclear arm");
        assert!(of(2).iter().all(|s| s.0 == BodySlot::Backpack && s.1 == 10), "group 3: the nuclear missiles");
        assert!(of(3).is_empty(), "group 4 is free");
    }

    #[test]
    fn the_shields_are_chunky() {
        let b = heartwood_testbed();
        let share = crate::shield::pool_share(&b, &simulate_build(&b));
        assert!(share > 0.9, "a very large shield: {share}");
    }

    #[test]
    fn the_testbed_saves_and_loads_unchanged_and_can_be_written_for_the_game() {
        let b = heartwood_testbed();
        let path = std::env::temp_dir().join("pixbots_heartwood_testbed_roundtrip.json");
        crate::save::save_build(&b, &path).unwrap();
        let back = crate::load_build(path.to_str().unwrap()).unwrap();
        let (a, c) = (previews(&b, &simulate_build(&b)), previews(&back, &simulate_build(&back)));
        assert_eq!(a.len(), c.len());
        for (x, y) in a.iter().zip(&c) {
            assert_eq!((x.slot, x.coord, x.elem, x.kind), (y.slot, y.coord, y.elem, y.kind));
            assert!((x.damage - y.damage).abs() < 1.0);
        }
        // `PIXBOTS_WRITE_TESTBED=path cargo test -p pixbots_build write_the_testbed` writes the file the game loads (`config/builds/heartwood_testbed.json`)
        if let Some(out) = std::env::var_os("PIXBOTS_WRITE_TESTBED") {
            crate::save::save_build(&b, std::path::Path::new(&out)).unwrap();
        }
    }
}
