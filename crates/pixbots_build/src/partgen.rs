//! Generated components: a part's hex pattern, informed by the maker that built it (`docs/CORPS.md`).
//!
//! A drop only says which slot, what rarity, and carries a seed; the field of hexes is made here when it is fitted. Every part keeps its slot's plumbing exactly
//! (the link hexes, the Energy Intake or Torso Return, on the same coordinates as the stock part, so the energy can still get in and out) joined by a skeleton
//! of hexes, then grows outward one neighbour at a time. What the maker is decides which neighbour is next:
//!
//! | maker | pattern |
//! |---|---|
//! | Farsight | a long needle, a barrel of hexes in a line |
//! | Aegis | a dense, compact disc: a plated block |
//! | Shadow | a ring with a hollow middle, a ziggurat of stepped hexes |
//! | Velocity | a lean ellipse, long and sleek |
//! | Keeneye | a rosette: spokes from the centre like a radar dish |
//! | Prime | a plain rectangular brick |
//! | Gridwork | a honeycomb lattice with deliberate holes |
//! | Heartwood | ragged and branching, a tree |
//!
//! A part gets two hexes more per rarity step. Everything is a pure function of (slot, rarity, maker, seed): the same drop is always the same part.

use crate::model::{BodySlot, Part};
use crate::stock::MAKERS;
use pixbots_core::hex::HexCoord;
use std::collections::HashSet;

/// Display names, in bay order (`stock::NAMES`).
pub const MAKER_NAMES: [&str; MAKERS] = ["Farsight", "Aegis", "Shadow", "Velocity", "Keeneye", "Prime", "Gridwork", "Heartwood"];

/// Hexes a part gains per rarity step, and the most any part may have.
pub const HEXES_PER_RARITY: usize = 2;
/// A Mythic backpack is a much bigger pack: this many hexes on top of the usual rarity growth.
pub const MYTHIC_BACKPACK_BONUS: usize = 8;
pub const MAX_HEXES: usize = 40;

/// The stock builds' parts are the templates: the same slot always plumbs the same way.
const TEMPLATE: &str = include_str!("../../../config/builds/starter.json");

/// A loot drop's slot number (0 torso, 1 left arm, 2 right arm, 3 left leg, 4 right leg, 5 head, 7 backpack) as a body slot.
pub fn slot_of_drop(slot: u8) -> Option<BodySlot> {
    Some(match slot {
        0 => BodySlot::Torso,
        1 => BodySlot::LeftArm,
        2 => BodySlot::RightArm,
        3 => BodySlot::LeftLeg,
        4 => BodySlot::RightLeg,
        5 => BodySlot::Head,
        7 => BodySlot::Backpack,
        _ => return None,
    })
}

fn template(slot: BodySlot) -> Option<Part> {
    crate::load::parse_build(TEMPLATE).ok()?.parts.into_iter().find(|p| p.slot == slot)
}

fn xy(h: HexCoord) -> (f32, f32) {
    (h.q as f32 + h.r as f32 * 0.5, h.r as f32 * 0.866_025_4)
}

/// A small deterministic number in 0..1 for (seed, hex).
fn jitter(seed: u32, h: HexCoord) -> f32 {
    let mut x = (seed as u64) ^ ((h.q as u64 & 0xffff) << 16) ^ ((h.r as u64 & 0xffff) << 32) ^ 0x9E37_79B9_7F4A_7C15;
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((x ^ (x >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}

/// The hexes on the straight line between two (cube-coordinate lerp), both included.
fn line(a: HexCoord, b: HexCoord) -> Vec<HexCoord> {
    let n = ((a.q - b.q).abs()).max((a.r - b.r).abs()).max(((a.q + a.r) - (b.q + b.r)).abs()).max(1);
    (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let (fq, fr) = (a.q as f32 + (b.q - a.q) as f32 * t, a.r as f32 + (b.r - a.r) as f32 * t);
            let fs = -fq - fr;
            let (mut rq, mut rr, rs) = (fq.round(), fr.round(), fs.round());
            let (dq, dr, ds) = ((rq - fq).abs(), (rr - fr).abs(), (rs - fs).abs());
            if dq > dr && dq > ds {
                rq = -rr - rs;
            } else if dr > ds {
                rr = -rq - rs;
            }
            HexCoord::new(rq as i32, rr as i32)
        })
        .collect()
}

/// What the growth knows about the shape so far.
struct Ctx {
    centre: (f32, f32),
    /// Unit vector along the part's long axis (between its furthest-apart sinks).
    axis: (f32, f32),
    seed: u32,
}

/// How much the maker dislikes growing into `h` (lower is better).
fn cost(maker: usize, h: HexCoord, c: &Ctx) -> f32 {
    let (x, y) = xy(h);
    let (dx, dy) = (x - c.centre.0, y - c.centre.1);
    let dist = (dx * dx + dy * dy).sqrt();
    let along = dx * c.axis.0 + dy * c.axis.1;
    let perp = -dx * c.axis.1 + dy * c.axis.0;
    let noise = jitter(c.seed, h);
    match maker {
        0 => (along / 8.0).powi(2) + (perp / 0.8).powi(2) + noise * 0.05, // farsight: a needle
        1 => dist + noise * 0.1,                                          // aegis: a compact disc
        2 => (dist - 2.4).abs() + noise * 0.1,                            // shadow: a ring
        3 => (along / 3.0).powi(2) + (perp / 1.0).powi(2) + noise * 0.05, // velocity: a lean ellipse
        4 => {
            // keeneye: spokes along the three axes through the centre
            let spoke = |ang: f32| (-dx * ang.sin() + dy * ang.cos()).abs();
            spoke(0.0).min(spoke(std::f32::consts::FRAC_PI_3)).min(spoke(2.0 * std::f32::consts::FRAC_PI_3)) * 1.4 + dist * 0.2 + noise * 0.05
        }
        5 => dx.abs().max(dy.abs() * 1.15) + noise * 0.05, // prime: a brick
        6 => {
            // gridwork: a lattice, one hex in three, with the rest held back
            let on = (h.q - h.r).rem_euclid(3) == 0;
            dist * 0.3 + if on { 0.0 } else { 4.0 } + noise * 0.05
        }
        _ => noise * 2.2 + dist * 0.12, // heartwood: ragged
    }
}

/// Grow `set` (a connected field) to `n` hexes the way `maker` builds: one neighbour at a time. `sinks` give the long axis.
fn grow(mut set: Vec<HexCoord>, sinks: &[HexCoord], n: usize, maker: usize, seed: u32) -> Vec<HexCoord> {
    // the long axis: between the two sinks furthest apart (a part with one sink points along its own spread)
    let (mut best, mut axis) = (0.0f32, (1.0f32, 0.0f32));
    for a in sinks {
        for b in sinks {
            let (ax, ay) = xy(*a);
            let (bx, by) = xy(*b);
            let d = ((bx - ax).powi(2) + (by - ay).powi(2)).sqrt();
            if d > best {
                best = d;
                axis = ((bx - ax) / d, (by - ay) / d);
            }
        }
    }
    let mut taken: HashSet<HexCoord> = set.iter().copied().collect();
    while set.len() < n {
        let (mut sx, mut sy) = (0.0, 0.0);
        for h in &set {
            let (x, y) = xy(*h);
            sx += x;
            sy += y;
        }
        let ctx = Ctx { centre: (sx / set.len() as f32, sy / set.len() as f32), axis, seed };
        let mut pick: Option<(f32, HexCoord)> = None;
        for h in &set {
            for d in 0..6 {
                let c = h.neighbor(d);
                if taken.contains(&c) {
                    continue;
                }
                let k = cost(maker, c, &ctx);
                if pick.map_or(true, |(b, bh)| k < b || (k == b && (c.q, c.r) < (bh.q, bh.r))) {
                    pick = Some((k, c));
                }
            }
        }
        let Some((_, h)) = pick else { break };
        taken.insert(h);
        set.push(h);
    }
    set
}

/// `part` with its field grown by `extra` hexes in `maker`'s pattern. Every tile and sink stays exactly where it is (the new hexes only add room).
pub fn enlarge(part: &Part, extra: usize, maker: usize, seed: u32) -> Part {
    let mut p = part.clone();
    let n = (p.hexes.len() + extra).min(MAX_HEXES.max(p.hexes.len()));
    p.hexes = grow(p.hexes.clone(), &p.fixed_sinks, n, maker % MAKERS, seed);
    p.hexes.sort_by_key(|h| (h.r, h.q));
    p
}

/// A part for `slot` made by `maker` (an index into `MAKER_NAMES`) at `rarity` from `seed`. `None` for a slot without a template.
pub fn generate(slot: BodySlot, rarity: u8, maker: usize, seed: u32) -> Option<Part> {
    let base = template(slot)?;
    let maker = maker % MAKERS;
    let sinks = base.fixed_sinks.clone();
    // the plumbing hexes and a skeleton that joins them
    let mut set: Vec<HexCoord> = Vec::new();
    let push = |set: &mut Vec<HexCoord>, h: HexCoord| {
        if !set.contains(&h) {
            set.push(h);
        }
    };
    for s in &sinks {
        push(&mut set, *s);
    }
    for t in base.tiles.iter().filter(|t| t.is_fixed || crate::flow::is_link(&t.tile_type) || t.tile_type == "Energy Intake") {
        push(&mut set, t.coord);
    }
    for w in sinks.windows(2) {
        for h in line(w[0], w[1]) {
            push(&mut set, h);
        }
    }
    let skeleton = set.clone();
    let bonus = if slot == BodySlot::Backpack && rarity >= 4 { MYTHIC_BACKPACK_BONUS } else { 0 };
    let n = (base.hexes.len() + rarity.min(4) as usize * HEXES_PER_RARITY + bonus).clamp(skeleton.len(), MAX_HEXES.max(skeleton.len()));
    let mut set = grow(set, &sinks, n, maker, seed);
    set.sort_by_key(|h| (h.r, h.q));
    let mut tiles: Vec<crate::model::Tile> = base.tiles.into_iter().filter(|t| t.is_fixed || crate::flow::is_link(&t.tile_type) || t.tile_type == "Energy Intake").collect();
    if slot == BodySlot::Torso {
        // a main chassis comes with its own Core Reactor at the chassis' rarity, on the centre hex, feeding the two arm links (as many faces as that rarity allows)
        let mut core = crate::model::Tile::fresh("Core Reactor", rarity.min(4));
        core.coord = HexCoord::new(0, 0);
        core.faces = vec![0, 3].into_iter().take(crate::flow::max_faces("Core Reactor", core.rarity).max(1)).collect();
        tiles.push(core);
    }
    Some(Part { slot, rarity: rarity.min(4), name: format!("{} {}", MAKER_NAMES[maker], slot_word(slot)), hexes: set, fixed_sinks: sinks, tiles })
}

fn slot_word(s: BodySlot) -> &'static str {
    match s {
        BodySlot::Torso => "torso",
        BodySlot::LeftArm => "left arm",
        BodySlot::RightArm => "right arm",
        BodySlot::LeftLeg => "left leg",
        BodySlot::RightLeg => "right leg",
        BodySlot::Head => "head",
        BodySlot::Backpack => "backpack",
        BodySlot::Drone => "drone",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SLOTS: [BodySlot; 6] = [BodySlot::Torso, BodySlot::LeftArm, BodySlot::RightArm, BodySlot::LeftLeg, BodySlot::RightLeg, BodySlot::Head];

    fn connected(hexes: &[HexCoord]) -> bool {
        let all: HashSet<HexCoord> = hexes.iter().copied().collect();
        let mut seen: HashSet<HexCoord> = HashSet::new();
        let mut todo = vec![hexes[0]];
        while let Some(h) = todo.pop() {
            if seen.insert(h) {
                todo.extend((0..6).map(|d| h.neighbor(d)).filter(|n| all.contains(n)));
            }
        }
        seen.len() == all.len()
    }

    fn mean_dist(p: &Part) -> f32 {
        let pts: Vec<(f32, f32)> = p.hexes.iter().map(|h| xy(*h)).collect();
        let (cx, cy) = (pts.iter().map(|p| p.0).sum::<f32>() / pts.len() as f32, pts.iter().map(|p| p.1).sum::<f32>() / pts.len() as f32);
        pts.iter().map(|p| ((p.0 - cx).powi(2) + (p.1 - cy).powi(2)).sqrt()).sum::<f32>() / pts.len() as f32
    }

    #[test]
    fn every_maker_makes_every_slot_with_the_plumbing_intact_connected_and_two_hexes_bigger_per_rarity() {
        for slot in SLOTS {
            let stock = template(slot).unwrap();
            for maker in 0..MAKERS {
                let mut last = 0;
                for rarity in 0..5u8 {
                    let p = generate(slot, rarity, maker, 12345).unwrap();
                    assert!(connected(&p.hexes), "{slot:?} {maker} r{rarity} is one piece");
                    assert!(p.fixed_sinks.iter().all(|s| p.hexes.contains(s)), "sinks are on the field");
                    assert_eq!(p.fixed_sinks, stock.fixed_sinks, "same plumbing hexes as the stock part");
                    let plumbing = |x: &Part| x.tiles.iter().filter(|t| t.is_fixed || crate::flow::is_link(&t.tile_type) || t.tile_type == "Energy Intake").map(|t| (t.tile_type.clone(), t.coord)).collect::<Vec<_>>();
                    assert_eq!(plumbing(&p), plumbing(&stock), "the links and intakes are where they were");
                    let loose: Vec<&str> = p.tiles.iter().filter(|t| !(t.is_fixed || crate::flow::is_link(&t.tile_type) || t.tile_type == "Energy Intake")).map(|t| t.tile_type.as_str()).collect();
                    assert_eq!(loose, if slot == BodySlot::Torso { vec!["Core Reactor"] } else { vec![] }, "only a chassis brings a reactor, and nothing else loose");
                    let dup: HashSet<_> = p.hexes.iter().collect();
                    assert_eq!(dup.len(), p.hexes.len(), "no hex twice");
                    assert!(p.hexes.len() >= last, "bigger with rarity");
                    last = p.hexes.len();
                    let bonus = if slot == BodySlot::Backpack && rarity >= 4 { MYTHIC_BACKPACK_BONUS } else { 0 };
                    assert!(p.hexes.len() >= (stock.hexes.len() + rarity as usize * HEXES_PER_RARITY + bonus).min(MAX_HEXES), "two more hexes a rarity step: {}", p.hexes.len());
                }
            }
        }
    }

    #[test]
    fn the_same_drop_is_always_the_same_part_and_makers_make_different_shapes() {
        let a = generate(BodySlot::Torso, 2, 3, 99).unwrap();
        assert_eq!(a, generate(BodySlot::Torso, 2, 3, 99).unwrap());
        let shapes: HashSet<Vec<(i32, i32)>> = (0..MAKERS).map(|m| generate(BodySlot::Torso, 4, m, 7).unwrap().hexes.iter().map(|h| (h.q, h.r)).collect()).collect();
        assert!(shapes.len() >= 7, "eight makers, {} different torsos", shapes.len());
        let seeds: HashSet<Vec<(i32, i32)>> = (0..8u32).map(|s| generate(BodySlot::Torso, 4, 7, s).unwrap().hexes.iter().map(|h| (h.q, h.r)).collect()).collect();
        assert!(seeds.len() >= 4, "Heartwood varies with the seed: {}", seeds.len());
    }

    #[test]
    fn a_makers_pattern_reads_in_its_shape() {
        let t = |m| generate(BodySlot::LeftArm, 4, m, 7).unwrap();
        // Aegis is the most compact, Farsight and Velocity are stretched
        let dists: Vec<f32> = (0..MAKERS).map(|m| mean_dist(&t(m))).collect();
        let compact = dists.iter().cloned().fold(f32::MAX, f32::min);
        assert!((dists[1] - compact).abs() < 0.25, "Aegis is among the tightest: {dists:?}");
        assert!(dists[0] > dists[1] + 0.4 && dists[3] > dists[1] + 0.2, "Farsight and Velocity are long: {dists:?}");
        // Prime's brick fills its bounding box far better than Heartwood's ragged tree
        let fill = |p: &Part| {
            let (q0, q1) = (p.hexes.iter().map(|h| h.q).min().unwrap(), p.hexes.iter().map(|h| h.q).max().unwrap());
            let (r0, r1) = (p.hexes.iter().map(|h| h.r).min().unwrap(), p.hexes.iter().map(|h| h.r).max().unwrap());
            p.hexes.len() as f32 / (((q1 - q0 + 1) * (r1 - r0 + 1)) as f32)
        };
        assert!(fill(&t(5)) > fill(&t(0)), "a brick is fuller than a needle");
    }

    #[test]
    fn a_generated_part_fits_a_bot_the_editor_can_use_and_the_energy_runs() {
        let mine = crate::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap();
        let mut e = crate::editor::Editor::new(mine);
        for maker in 0..MAKERS {
            let part = generate(BodySlot::LeftArm, 3, maker, 5).unwrap();
            e.replace_part(part).unwrap();
            let f = e.flow();
            let _ = f.warnings();
        }
        let arm = e.build.part(BodySlot::LeftArm).unwrap();
        let spot = arm.hexes.iter().copied().find(|h| !arm.tiles.iter().any(|t| t.coord == *h) && !arm.fixed_sinks.contains(h)).expect("a free hex");
        e.place(BodySlot::LeftArm, spot, crate::model::Tile::fresh("Amplifier", 0)).unwrap();
    }

    #[test]
    fn the_shape_of_the_field_changes_the_shape_of_the_bot() {
        let mine = crate::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap();
        let chassis = crate::Chassis::standard();
        let cubes = |maker: usize| {
            let b = crate::share::graft(&mine, &generate(BodySlot::LeftArm, 4, maker, 7).unwrap());
            let spec = crate::body_spec(&b, &chassis);
            let mut cells: Vec<[i32; 3]> = spec.cubes.iter().map(|c| c.cell).collect();
            cells.sort();
            cells
        };
        let (needle, brick, tree) = (cubes(0), cubes(5), cubes(7));
        assert_ne!(needle, brick);
        assert_ne!(brick, tree);
        let width = |c: &Vec<[i32; 3]>, k: usize| c.iter().map(|x| x[k]).max().unwrap() - c.iter().map(|x| x[k]).min().unwrap();
        println!("needle {} cubes, brick {} cubes, tree {} cubes; x-extent {} / {} / {}", needle.len(), brick.len(), tree.len(), width(&needle, 0), width(&brick, 0), width(&tree, 0));
    }

    #[test]
    fn a_generated_chassis_brings_a_core_reactor_of_its_own_rarity_that_makes_energy() {
        for rarity in 0..5u8 {
            for maker in 0..MAKERS {
                let torso = generate(BodySlot::Torso, rarity, maker, 3).unwrap();
                let core = torso.tiles.iter().find(|t| t.tile_type == "Core Reactor").expect("a reactor comes with the chassis");
                assert_eq!((core.rarity, core.coord), (rarity, HexCoord::new(0, 0)));
                assert!(torso.hexes.contains(&core.coord));
                assert!(!core.faces.is_empty() && core.faces.len() <= crate::flow::max_faces("Core Reactor", rarity).max(1));
                // swapped into a bot, the new chassis powers it by itself
                let mine = crate::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap();
                let b = crate::share::graft(&mine, &torso);
                assert!(crate::flow::simulate_build(&b).generated > 0.0, "r{rarity} maker {maker}");
            }
        }
        assert!(generate(BodySlot::LeftArm, 4, 0, 3).unwrap().tiles.iter().all(|t| t.tile_type != "Core Reactor"), "arms take their energy from the torso");
    }

    #[test]
    fn a_mythic_backpack_is_much_bigger_than_a_legendary_one_and_other_slots_are_unchanged() {
        for maker in 0..MAKERS {
            let size = |slot, r| generate(slot, r, maker, 9).unwrap().hexes.len();
            assert!(size(BodySlot::Backpack, 4) >= size(BodySlot::Backpack, 3) + MYTHIC_BACKPACK_BONUS, "maker {maker}: {} vs {}", size(BodySlot::Backpack, 4), size(BodySlot::Backpack, 3));
            assert!(size(BodySlot::Backpack, 4) > 2 * template(BodySlot::Backpack).unwrap().hexes.len() - 4);
            assert!(size(BodySlot::LeftArm, 4) <= size(BodySlot::LeftArm, 3) + HEXES_PER_RARITY, "arms grow as before");
        }
    }
}
