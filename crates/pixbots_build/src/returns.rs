//! The torso's way back (G's "Accessory Return"; the owner, 2026-12-31): what the head and backpack send home comes back in here and leaves by
//! the faces switched on, so those two parts are more room to condition energy in. Every torso with a head or backpack link has one: `fit` puts it
//! on a torso that lacks it (a generated one, a found one, a bot saved before it existed), `aim` turns it once the routes are laid. The player
//! moves it as any link and sets its faces, 3 to 6 of them by rarity (`flow::max_faces`).

use crate::flow::{self, OutputKind};
use crate::model::{BodySlot, Build, Part, Tile};
use pixbots_core::hex::HexCoord;

pub const RETURN: &str = "Accessory Return";

/// How many hexes `fit` tries, nearest the reactor first (a part built block by block can have hundreds).
const TRIES: usize = 24;

/// What a torso on its own hands to each arm, each leg and its own guns; `None` if its energy never settles.
type Handed = [f64; 5];

fn handed(outs: &[flow::Output]) -> Handed {
    let mut h = [0.0; 5];
    for o in outs {
        let k = match o.kind {
            OutputKind::Link(BodySlot::LeftArm) => 0,
            OutputKind::Link(BodySlot::RightArm) => 1,
            OutputKind::Weapon => 2,
            OutputKind::Link(BodySlot::LeftLeg) => 3,
            OutputKind::Link(BodySlot::RightLeg) => 4,
            _ => continue,
        };
        // an open face of the return itself is not a gun
        if o.tile != RETURN {
            h[k] += o.magnitude;
        }
    }
    h
}

/// Where a packet sent out of `hex` by each face ends up.
fn reach(torso: &Part, hex: HexCoord) -> [Handed; 6] {
    std::array::from_fn(|d| {
        let (flow, outs) = flow::simulate_from(torso, hex, d as u8);
        if flow.saturated {
            [0.0; 5]
        } else {
            handed(&outs)
        }
    })
}

/// The faces that take the energy to the most places worth taking it: one a side for the arms and the torso's own guns, else the legs. And how
/// good that is: the places reached (an arm or a gun is worth more than both legs), then the energy.
fn faces_for(ways: &[Handed; 6], most: usize) -> (Vec<u8>, usize, f64) {
    for (sinks, worth) in [(0..3usize, 10), (3..5, 1)] {
        let (mut faces, mut sum, mut hit): (Vec<u8>, f64, usize) = (Vec::new(), 0.0, 0);
        for s in sinks {
            let Some(d) = (0..6).filter(|d| ways[*d][s] > 0.0).max_by(|a, b| ways[*a][s].total_cmp(&ways[*b][s]).then(b.cmp(a))) else { continue };
            hit += worth;
            sum += ways[d][s];
            if !faces.contains(&(d as u8)) && faces.len() < most {
                faces.push(d as u8);
            }
        }
        if !faces.is_empty() {
            return (faces, hit, sum);
        }
    }
    (vec![0], 0, 0.0)
}

/// Give a torso its way back if it has none: on a free hex that disturbs no route it already has, off the straight lines to the limbs, with its
/// faces toward the arms. A torso with no such hex gains one on its edge. Does nothing to any other part.
pub fn fit(part: &mut Part) {
    let feeds = |t: &Tile| matches!(t.tile_type.as_str(), "Head Link" | "Backpack Link");
    if part.slot != BodySlot::Torso || !part.tiles.iter().any(feeds) {
        return;
    }
    if let Some(t) = part.tiles.iter_mut().find(|t| t.tile_type == RETURN) {
        t.is_fixed = true;
        t.rarity = t.rarity.max(part.rarity);
        return;
    }
    let core = part.tiles.iter().find(|t| t.tile_type == "Core Reactor").map_or(HexCoord::new(0, 0), |t| t.coord);
    let near = |v: &mut Vec<HexCoord>| v.sort_by_key(|h| (h.distance(&core), h.r, h.q));
    let on_a_line = |h: &HexCoord| h.q == core.q || h.r == core.r || h.q + h.r == core.q + core.r;
    let mut free: Vec<HexCoord> = part.hexes.iter().copied().filter(|h| part.tile_index_at(*h).is_none() && !part.fixed_sinks.contains(h)).collect();
    near(&mut free);
    let (lined, off): (Vec<HexCoord>, Vec<HexCoord>) = free.into_iter().partition(on_a_line);
    // a part built block by block pairs every hex with a block, so it only uses the room it has
    let mut edge: Vec<HexCoord> = Vec::new();
    if part.blocks.is_none() {
        let beyond = crate::partgen::beyond_links(part);
        for n in part.hexes.iter().flat_map(|h| (0..6).map(|d| h.neighbor(d))) {
            if !part.hexes.contains(&n) && !beyond.contains(&n) && !edge.contains(&n) {
                edge.push(n);
            }
        }
        near(&mut edge);
    }
    let before = handed(&flow::simulate_part(part, Vec::new()).1);
    let most = flow::max_faces(RETURN, part.rarity);
    let mut tile = Tile::fresh(RETURN, part.rarity);
    tile.is_fixed = true;
    for spots in [off, edge, lined] {
        let mut best: Option<(usize, f64, Part)> = None;
        for h in spots.into_iter().take(TRIES) {
            let mut trial = part.clone();
            if !trial.hexes.contains(&h) {
                trial.hexes.push(h);
            }
            tile.coord = h;
            trial.tiles.push(tile.clone());
            // energy crosses empty hexes too: a route that runs over this one would be caught
            let after = handed(&flow::simulate_part(&trial, Vec::new()).1);
            if before.iter().zip(&after).any(|(b, a)| *a < b * 0.999) {
                continue;
            }
            let (faces, hit, sum) = faces_for(&reach(&trial, h), most);
            if best.as_ref().is_none_or(|(bh, bs, _)| (hit, sum) > (*bh, *bs * 1.000_001)) {
                if let Some(t) = trial.tiles.last_mut() {
                    t.faces = faces;
                }
                best = Some((hit, sum, trial));
            }
        }
        if let Some((_, _, p)) = best {
            *part = p;
            return;
        }
    }
}

/// How many guns get energy, and what they do with it: a stronger shot never pays for a gun that falls silent.
fn worth(build: &Build) -> (usize, f64) {
    let fed: std::collections::BTreeSet<(u8, (i32, i32))> = flow::simulate_build(build)
        .outputs
        .iter()
        .filter(|o| o.kind == OutputKind::Weapon && o.magnitude > 0.0 && o.tile != RETURN)
        .map(|o| (o.part as u8, o.coord))
        .collect();
    (fed.len(), crate::autofill::weapon_dps(build))
}

/// Turn the way back to the faces that give the bot's weapons the most, if the head or backpack sends anything home. True if that changed it.
pub fn aim(build: &mut Build) -> bool {
    let home = flow::simulate_build(build).delivered(OutputKind::Link(BodySlot::Torso));
    let Some(pi) = build.parts.iter().position(|p| p.slot == BodySlot::Torso) else { return false };
    let Some(ti) = build.parts[pi].tiles.iter().position(|t| t.tile_type == RETURN) else { return false };
    if home <= 0.0 {
        return false;
    }
    let most = flow::max_faces(RETURN, build.parts[pi].tiles[ti].rarity);
    let was = build.parts[pi].tiles[ti].faces.clone();
    let (mut guns, dps) = worth(build);
    let mut best = (dps, was.clone());
    let mut trial = build.clone();
    for mask in 1u8..64 {
        // one face, or two
        if mask.count_ones() as usize > most.min(2) {
            continue;
        }
        let faces: Vec<u8> = (0..6).filter(|d| mask & (1 << d) != 0).collect();
        trial.parts[pi].tiles[ti].faces = faces.clone();
        let (n, s) = worth(&trial);
        if n > guns || (n == guns && s > best.0 * (1.0 + 1e-9)) {
            guns = n;
            best = (s, faces);
        }
    }
    build.parts[pi].tiles[ti].faces = best.1;
    build.parts[pi].tiles[ti].faces != was
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::partgen::{generate, MAKER_NAMES};

    fn way_back(p: &Part) -> &Tile {
        let all: Vec<&Tile> = p.tiles.iter().filter(|t| t.tile_type == RETURN).collect();
        assert_eq!(all.len(), 1, "{}: one way back", p.name);
        all[0]
    }

    #[test]
    fn it_has_three_three_four_five_and_six_faces_by_rarity() {
        assert_eq!([0u8, 1, 2, 3, 4].map(|r| flow::max_faces(RETURN, r)), [3, 3, 4, 5, 6]);
    }

    #[test]
    fn every_made_torso_has_one_that_leads_to_an_arm_and_blocks_no_limb() {
        for maker in 0..MAKER_NAMES.len() {
            for rarity in 0..5u8 {
                for seed in [1u32, 7, 99] {
                    let p = generate(BodySlot::Torso, rarity, maker, seed).unwrap();
                    let t = way_back(&p);
                    assert!(p.hexes.contains(&t.coord) && t.rarity == rarity && t.is_fixed);
                    assert!(t.coord.q != 0 && t.coord.r != 0 && t.coord.q + t.coord.r != 0, "off the lines to the limbs");
                    let ways = reach(&p, t.coord);
                    assert!(t.faces.iter().any(|f| ways[*f as usize][0] + ways[*f as usize][1] > 0.0), "{} r{rarity} s{seed}: it feeds an arm", p.name);
                }
            }
        }
    }

    #[test]
    fn a_torso_has_the_same_cubes_with_it_as_without() {
        for maker in 0..MAKER_NAMES.len() {
            for rarity in 0..5u8 {
                let p = generate(BodySlot::Torso, rarity, maker, 3).unwrap();
                let mut bare = p.clone();
                bare.tiles.retain(|t| t.tile_type != RETURN);
                assert_eq!(crate::partgen::volume_of(&p), crate::partgen::volume_of(&bare), "{} r{rarity}", p.name);
            }
        }
    }

    #[test]
    fn every_stock_bot_and_enemy_has_one_and_reading_it_again_changes_nothing() {
        for dir in ["builds", "enemies"] {
            for f in std::fs::read_dir(format!("{}/../../config/{dir}", env!("CARGO_MANIFEST_DIR"))).unwrap() {
                let path = f.unwrap().path();
                if path.extension().is_none_or(|x| x != "json") {
                    continue;
                }
                let b = crate::load_build(path.to_str().unwrap()).unwrap();
                way_back(b.part(BodySlot::Torso).unwrap());
                assert_eq!(crate::parse_build(&crate::save::to_json(&b)).unwrap(), b, "{path:?}");
            }
        }
    }

    #[test]
    fn a_full_torso_gains_a_hex_for_it_and_keeps_every_tile_where_it_was() {
        let mut p = generate(BodySlot::Torso, 0, 1, 1).unwrap();
        p.tiles.retain(|t| t.tile_type != RETURN);
        for h in p.hexes.clone() {
            if p.tile_index_at(h).is_none() {
                let mut t = Tile::fresh("Structural Strut", 0);
                t.coord = h;
                p.tiles.push(t);
            }
        }
        let full = p.clone();
        fit(&mut p);
        way_back(&p);
        assert_eq!(p.hexes.len(), full.hexes.len() + 1);
        assert_eq!(p.tiles[..full.tiles.len()], full.tiles[..]);
    }

    #[test]
    fn it_moves_as_a_link_does_and_its_faces_stop_at_the_rarity() {
        let mut e = crate::editor::Editor::new(Build { name: "t".into(), parts: vec![generate(BodySlot::Torso, 2, 0, 1).unwrap()] });
        let p = e.build.part(BodySlot::Torso).unwrap().clone();
        let from = way_back(&p).coord;
        let to = *p.hexes.iter().find(|h| p.tile_index_at(**h).is_none()).unwrap();
        e.move_link(BodySlot::Torso, from, to).unwrap();
        assert_eq!(way_back(e.build.part(BodySlot::Torso).unwrap()).coord, to);
        for d in 0..6 {
            let _ = e.toggle_face(BodySlot::Torso, to, d);
        }
        assert!(way_back(e.build.part(BodySlot::Torso).unwrap()).faces.len() <= 4);
        assert!(e.undo());
    }
}
