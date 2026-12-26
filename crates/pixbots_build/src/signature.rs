//! Seating a maker's signature tile on a bot (the user, 2026-12-04: every maker's first bot should be set up to use its signature tile, with a splitter
//! or reflector where the tile has to be fed off the main run, and every maker's bot should do about the same damage).
//!
//! No layout is hand-drawn: the part's free hexes are tried with the real simulator. A tile goes either straight on a free hex the energy reaches, or
//! on a free hex beside a Splitter that takes the place of a free hex or one of the part's Amplifiers and sends one face to the tile and one back along
//! the run. Of the placements that feed the tile, the one that leaves the bot's damage nearest `AIM` times what it did without the tile wins (a tile that takes
//! energy costs some; a gun or a Microcore adds some, so those are seated at the rarity that keeps them within the band). A tile counts as fed when energy
//! enters its cell; a Microcore (it makes energy, it does not take it) counts when the bot's damage goes up.

use crate::autofill::weapon_dps;
use crate::flow::simulate_build;
use crate::model::{Build, Tile};
use crate::BodySlot;
use pixbots_core::hex::HexCoord;

/// Parts a signature tile may sit on, in the order tried (the torso's own run first).
const PARTS: [BodySlot; 3] = [BodySlot::Torso, BodySlot::Head, BodySlot::Backpack];

/// Did energy reach the tile at `at` in `slot`?
fn fed(b: &Build, slot: BodySlot, at: HexCoord) -> bool {
    simulate_build(b).part(slot).and_then(|p| p.cell((at.q, at.r))).is_some_and(|c| c.energy > 1e-9)
}

fn occupied(part: &crate::model::Part, h: HexCoord) -> bool {
    part.tiles.iter().any(|t| t.coord == h)
}

/// The damage a placement aims for, as a share of the bot's damage without the tile: a little above, so a gun or a Microcore is seated strong but not
/// past the band, and a tile that takes energy is seated where it takes the least.
const AIM: f64 = 1.05;

/// Fed weapon mounts on the bot (a score is a billion a fed mount plus damage per second).
fn coverage(b: &Build) -> f64 {
    (weapon_dps(b) / 1.0e9).floor()
}

/// A score is a billion a fed weapon mount plus damage per second: this is the damage part.
fn damage(b: &Build) -> f64 {
    weapon_dps(b).rem_euclid(1.0e9)
}

/// The way found to seat one `tile_type` on `build`, at the highest rarity up to `max_rarity` that keeps the bot's damage closest to what it was, and
/// have it fed; `None` if no placement on the torso, head or backpack does. The result is the build with the tile (and a Splitter, if one was needed) laid on it.
pub fn place(build: &Build, tile_type: &str, max_rarity: u8) -> Option<Build> {
    let base = damage(build);
    let source = tile_type == "Microcore";
    // no gun may go dark for the tile, and a Weapon Mount must itself be fed
    let need = coverage(build) + if tile_type == "Weapon Mount" { 1.0 } else { 0.0 };
    // (distance from the old damage in 2% steps, a lower rarity loses), the build
    let mut best: Option<((i64, i64), Build)> = None;
    for rarity in (0..=max_rarity.min(4)).rev() {
        let mut consider = |cand: Build, slot: BodySlot, at: HexCoord| {
            let d = damage(&cand);
            let works = coverage(&cand) >= need && if source { d > base * 1.01 } else { fed(&cand, slot, at) };
            if !works {
                return;
            }
            let key = ((((d / base.max(1.0)) - AIM).abs() * 50.0).round() as i64, -(rarity as i64));
            if best.as_ref().map_or(true, |(k, _)| key < *k) {
                best = Some((key, cand));
            }
        };
        seat(build, tile_type, rarity, source, &mut consider);
    }
    best.map(|(_, b)| b)
}

fn seat(build: &Build, tile_type: &str, rarity: u8, source: bool, consider: &mut dyn FnMut(Build, BodySlot, HexCoord)) {
    for slot in PARTS {
        let Some(part) = build.part(slot) else { continue };
        let free: Vec<HexCoord> = part.hexes.iter().copied().filter(|h| !occupied(part, *h)).collect();
        let with = |edit: &dyn Fn(&mut crate::model::Part)| {
            let mut b = build.clone();
            if let Some(p) = b.parts.iter_mut().find(|p| p.slot == slot) {
                edit(p);
            }
            b
        };
        let face_sets: Vec<Vec<u8>> = if source { (0..6u8).map(|f| vec![f]).collect() } else { vec![Vec::new()] };
        // 1. straight on a free hex
        for &h in &free {
            for faces in &face_sets {
                let cand = with(&|p| {
                    let mut t = Tile::fresh(tile_type, rarity);
                    t.coord = h;
                    if !faces.is_empty() {
                        t.faces = faces.clone();
                    }
                    p.tiles.push(t);
                });
                consider(cand, slot, h);
            }
        }
        if source {
            continue;
        }
        // 2. beside a Splitter: on a free hex or an Amplifier's hex, one face to the tile and one the energy carries on by
        let splitter_spots: Vec<HexCoord> =
            free.iter().copied().chain(part.tiles.iter().filter(|t| t.tile_type == "Amplifier" && !t.is_fixed).map(|t| t.coord)).collect();
        for &s in &splitter_spots {
            for to_tile in 0..6usize {
                let h = s.neighbor(to_tile);
                if !free.contains(&h) {
                    continue;
                }
                for onward in 0..6u8 {
                    if onward as usize == to_tile {
                        continue;
                    }
                    let cand = with(&|p| {
                        p.tiles.retain(|t| !(t.coord == s && t.tile_type == "Amplifier"));
                        let mut sp = Tile::fresh("Splitter", 0);
                        sp.coord = s;
                        sp.faces = vec![to_tile as u8, onward];
                        p.tiles.push(sp);
                        let mut t = Tile::fresh(tile_type, rarity);
                        t.coord = h;
                        p.tiles.push(t);
                    });
                    consider(cand, slot, h);
                }
            }
        }
    }
}
