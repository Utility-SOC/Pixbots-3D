//! Build it yourself (the user, 2026-11-29): from wave 100, with the expert kit, a part can be built block by block in 3D. Every block is
//! a hex: `Part::blocks[i]` is the cell of `Part::hexes[i]`. A built part keeps its slot's plumbing (the reactor and links on a torso, the
//! energy intake on a limb) on starting blocks the player cannot take away; every block added is one more hex, laid out ring by ring
//! round the plumbing. Its rarity comes from its size (the displacement table's bands), capped by the DIY kit the player has unlocked:
//! Rare from wave 100 (the expert kit), Legendary from 200, Mythic from 250. Built parts mix with stock and found parts freely.

use crate::model::{BodySlot, Part, Tile};
use pixbots_core::hex::HexCoord;

/// The waves the DIY kits arrive on, and the rarity each lets a built part reach.
pub const KITS: [(u32, u8); 3] = [(100, 2), (200, 3), (250, 4)];

/// The highest rarity a built part may reach on `wave` (None: no DIY kit yet).
pub fn kit_for(wave: u32) -> Option<u8> {
    KITS.iter().rev().find(|(w, _)| wave >= *w).map(|(_, r)| *r)
}

/// The kit's name for the HUD.
pub fn kit_name(rarity: u8) -> &'static str {
    match rarity {
        2 => "EXPERT KIT (RARE)",
        3 => "MASTER KIT (LEGENDARY)",
        _ => "GRANDMASTER KIT (MYTHIC)",
    }
}

fn is_plumbing(t: &Tile) -> bool {
    t.is_fixed || crate::flow::is_link(&t.tile_type) || matches!(t.tile_type.as_str(), "Energy Intake" | "Torso Return" | "Accessory Return" | "Core Reactor")
}

/// The starting point for a slot: its plumbing tiles, their hexes and sinks, and a block under each (laid out as the stock part folds).
pub fn seed(slot: BodySlot) -> Option<Part> {
    let stock = crate::partgen::stock(slot)?;
    let tiles: Vec<Tile> = stock.tiles.iter().filter(|t| is_plumbing(t)).cloned().collect();
    let mut hexes: Vec<HexCoord> = tiles.iter().map(|t| t.coord).collect();
    for s in &stock.fixed_sinks {
        if !hexes.contains(s) {
            hexes.push(*s);
        }
    }
    if hexes.is_empty() {
        hexes.push(HexCoord::new(0, 0));
    }
    let blocks: Vec<[i32; 3]> = hexes.iter().map(|h| crate::mesh::fold_cell(*h)).collect();
    Some(Part {
        slot,
        rarity: 0,
        name: format!("Custom {}", slot_word(slot)),
        hexes,
        fixed_sinks: stock.fixed_sinks.clone(),
        tiles,
        blocks: Some(blocks),
        grown: None,
    })
}

/// How many blocks the slot's starting point has (they cannot be taken away).
pub fn seed_len(slot: BodySlot) -> usize {
    seed(slot).map_or(0, |p| p.hexes.len())
}

/// The rarity a built part of `slot` with `n` blocks has: the smallest whose largest part is at least as big (displacement table).
pub fn rarity_for(slot: BodySlot, n: usize) -> u8 {
    (0u8..=4).find(|r| crate::displacement::largest(slot, *r) as usize >= n).unwrap_or(4)
}

/// The most blocks a built part of `slot` may have with the kit reaching `cap`.
pub fn max_blocks(slot: BodySlot, cap: u8) -> usize {
    crate::displacement::largest(slot, cap) as usize
}

/// Make the part from the blocks (the first `seed_len` are the plumbing's, in the seed's order). Hexes for the extra blocks are laid ring
/// by ring round the slot's centre (the reactor, or the energy intake), skipping hexes already used. Errors: too few or too many blocks.
pub fn make(slot: BodySlot, blocks: &[[i32; 3]], cap: u8) -> Result<Part, String> {
    let mut p = seed(slot).ok_or("no such slot")?;
    let k = p.hexes.len();
    if blocks.len() < k {
        return Err(format!("a {} needs at least its {} starting blocks", slot_word(slot), k));
    }
    let most = max_blocks(slot, cap);
    if blocks.len() > most {
        return Err(format!("{} blocks: your kit allows a {} of {} at most", blocks.len(), slot_word(slot), most));
    }
    let centre = p
        .tiles
        .iter()
        .find(|t| matches!(t.tile_type.as_str(), "Core Reactor" | "Energy Intake" | "Torso Return" | "Accessory Return"))
        .map_or(p.hexes[0], |t| t.coord);
    // first ensure every plumbing hex and sink is connected to the centre;
    // then project each sculpted 3D block into 2D (E/W = +-X, NE/SW = +-Y, NW/SE = +-Z), resolving collisions to the nearest free connected hex
    let mut ends: Vec<HexCoord> = p.hexes.clone();
    ends.sort_by_key(|h| hex_dist(centre, *h));
    let mut bridge: Vec<HexCoord> = ends.iter().flat_map(|e| line(centre, *e)).filter(|h| !p.hexes.contains(h)).collect();
    bridge.dedup();
    let b0 = blocks[0];
    let mut bi = k;
    while p.hexes.len() < blocks.len() {
        let h = if !bridge.is_empty() {
            let next = bridge.remove(0);
            if p.hexes.contains(&next) {
                continue;
            }
            next
        } else {
            let b = blocks[bi];
            bi += 1;
            let target = HexCoord::new(centre.q + (b[0] - b0[0]) + (b[1] - b0[1]), centre.r - (b[1] - b0[1]) + (b[2] - b0[2]));
            let mut best: Option<HexCoord> = None;
            let mut best_key = (i32::MAX, i32::MAX, i32::MAX, i32::MAX);
            for &existing in &p.hexes {
                for d in pixbots_core::hex::DIRECTIONS {
                    let cand = HexCoord::new(existing.q + d.q, existing.r + d.r);
                    if p.hexes.contains(&cand) {
                        continue;
                    }
                    let key = (hex_dist(cand, target), hex_dist(cand, centre), cand.q, cand.r);
                    if best.is_none() || key < best_key {
                        best = Some(cand);
                        best_key = key;
                    }
                }
            }
            best.unwrap_or(target)
        };
        if !p.hexes.contains(&h) {
            p.hexes.push(h);
        }
    }
    p.blocks = Some(blocks.to_vec());
    p.rarity = rarity_for(slot, blocks.len()).min(cap);
    for t in p.tiles.iter_mut().filter(|t| t.tile_type == "Core Reactor") {
        t.rarity = p.rarity;
    }
    crate::returns::fit(&mut p);
    Ok(p)
}

/// Blocks a builder of the shop (a tournament regular, from wave 100) would put together: the slot's starting blocks, then `n` in all,
/// each new one on a face of one already there, mirrored left and right where it can be, picked by `seed` (the same seed, the same part).
pub fn grow(slot: BodySlot, n: usize, seed: u32) -> Vec<[i32; 3]> {
    let mut blocks = seed_blocks(slot);
    let x0 = blocks.first().map_or(0, |b| b[0]);
    let mut rng = seed.wrapping_mul(2654435761).max(1);
    let mut next = || {
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        rng
    };
    let faces = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];
    let mut tries = 0;
    while blocks.len() < n && tries < 20_000 {
        tries += 1;
        let from = blocks[next() as usize % blocks.len()];
        let f = faces[next() as usize % 6];
        let c = [from[0] + f[0], from[1] + f[1], from[2] + f[2]];
        if blocks.contains(&c) {
            continue;
        }
        blocks.push(c);
        let m = [2 * x0 - c[0], c[1], c[2]];
        if blocks.len() < n && !blocks.contains(&m) {
            blocks.push(m);
        }
    }
    blocks
}

fn seed_blocks(slot: BodySlot) -> Vec<[i32; 3]> {
    seed(slot).and_then(|p| p.blocks).unwrap_or_else(|| vec![[0, 0, 0]])
}

/// A built version of `old` as big as the largest stock part of its rarity (capped by `cap`), shaped by `seed`, carrying only its plumbing:
/// the caller lays the old part's tiles back on it (autofill).
pub fn built_like(old: &Part, seed: u32, cap: u8) -> Option<Part> {
    let r = old.rarity.min(cap);
    let n = max_blocks(old.slot, r).max(seed_len(old.slot));
    let mut p = make(old.slot, &grow(old.slot, n, seed), cap).ok()?;
    p.name = format!("Hand-built {}", slot_word(old.slot));
    Some(p)
}

fn hex_dist(a: HexCoord, b: HexCoord) -> i32 {
    let (dq, dr) = (a.q - b.q, a.r - b.r);
    dq.abs().max(dr.abs()).max((dq + dr).abs())
}

/// The hexes on the straight line from `a` to `b` (both ends included), by rounding cube coordinates.
fn line(a: HexCoord, b: HexCoord) -> Vec<HexCoord> {
    let n = hex_dist(a, b);
    (0..=n)
        .map(|i| {
            let t = if n == 0 { 0.0 } else { i as f32 / n as f32 };
            let (q, r) = (a.q as f32 + (b.q - a.q) as f32 * t + 1e-4, a.r as f32 + (b.r - a.r) as f32 * t + 1e-4);
            let s = -q - r;
            let (mut rq, mut rr, rs) = (q.round(), r.round(), s.round());
            let (dq, dr, ds) = ((rq - q).abs(), (rr - r).abs(), (rs - s).abs());
            if dq > dr && dq > ds {
                rq = -rr - rs;
            } else if dr > ds {
                rr = -rq - rs;
            }
            HexCoord::new(rq as i32, rr as i32)
        })
        .collect()
}

/// The hexes `k` steps from `c`, in a fixed order.
#[allow(dead_code)]
fn ring_of(c: HexCoord, k: i32) -> Vec<HexCoord> {
    let mut out = Vec::new();
    for q in -k..=k {
        for r in (-k).max(-q - k)..=k.min(-q + k) {
            let h = HexCoord::new(c.q + q, c.r + r);
            let d = q.abs().max(r.abs()).max((q + r).abs());
            if d == k {
                out.push(h);
            }
        }
    }
    out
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

    #[test]
    fn kits_arrive_at_100_200_and_250() {
        assert_eq!((kit_for(99), kit_for(100), kit_for(199), kit_for(200), kit_for(250)), (None, Some(2), Some(2), Some(3), Some(4)));
    }

    #[test]
    fn a_built_part_is_its_blocks_one_hex_each_with_the_plumbing_kept_and_its_rarity_from_its_size() {
        for slot in crate::displacement::SLOTS {
            let s = seed(slot).unwrap();
            let mut blocks = s.blocks.clone().unwrap();
            // grow a column of blocks out of the front of the first one (touching, as the builder places them)
            let top = blocks[0];
            let zmax = blocks.iter().map(|b| b[2]).max().unwrap_or(0);
            for k in 1..=6 {
                blocks.push([top[0], top[1], zmax + k]);
            }
            let p = make(slot, &blocks, 2).unwrap();
            assert_eq!(p.hexes.len(), blocks.len(), "{slot:?}: one hex a block");
            let unique: std::collections::HashSet<_> = p.hexes.iter().collect();
            assert_eq!(unique.len(), p.hexes.len(), "{slot:?}: no hex twice");
            assert!(s.tiles.iter().all(|t| p.tiles.iter().any(|u| u.coord == t.coord && u.tile_type == t.tile_type)), "{slot:?}: the plumbing kept");
            // its cubes are its blocks (legs also share the pelvis the layout fills between them and the torso)
            let v = crate::partgen::volume_of(&p);
            assert!(v == blocks.len() || (slot.is_leg() && v >= blocks.len()), "{slot:?}: {v} cubes for {} blocks", blocks.len());
            assert!(p.rarity <= 2);
        }
        // too big for the kit, and too small
        let s = seed(BodySlot::Head).unwrap();
        let mut blocks = s.blocks.clone().unwrap();
        for k in 0..60 {
            blocks.push([k, 30, 0]);
        }
        assert!(make(BodySlot::Head, &blocks, 2).is_err(), "a Rare kit cannot make a Mythic-sized head");
        assert!(make(BodySlot::Torso, &[[0, 0, 0]], 2).is_err());
        // saved and loaded with its blocks
        let b = crate::model::Build { name: "diy".into(), parts: vec![make(BodySlot::Torso, &seed(BodySlot::Torso).unwrap().blocks.unwrap(), 2).unwrap()] };
        let back = crate::load::parse_build(&crate::save::to_json(&b)).unwrap();
        assert_eq!(back.parts[0].blocks, b.parts[0].blocks);
        assert_eq!(back.parts[0].hexes, b.parts[0].hexes);
        // a shop regular's built part: as big as the largest of its rarity, the same each time for the same seed, its blocks touching
        for slot in crate::displacement::SLOTS {
            let a = grow(slot, 40, 7);
            assert_eq!(a, grow(slot, 40, 7));
            assert_eq!(a.len(), 40.max(seed_len(slot)));
            let old = crate::partgen::generate(slot, 2, 0, 3).unwrap();
            let p = built_like(&old, 11, 2).unwrap();
            assert_eq!(p.hexes.len(), max_blocks(slot, 2), "{slot:?}");
            assert_eq!(p.rarity, 2);
        }
        // a built part's hexes are one piece on the grid (every sink and plumbing hex reachable from the centre), so routes can reach them
        for slot in crate::displacement::SLOTS {
            let p = make(slot, &grow(slot, max_blocks(slot, 0).max(seed_len(slot)), 3), 2).unwrap();
            let set: std::collections::HashSet<HexCoord> = p.hexes.iter().copied().collect();
            let mut seen = std::collections::HashSet::new();
            let mut stack = vec![p.hexes[0]];
            while let Some(h) = stack.pop() {
                if seen.insert(h) {
                    for d in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, -1), (-1, 1)] {
                        let n = HexCoord::new(h.q + d.0, h.r + d.1);
                        if set.contains(&n) {
                            stack.push(n);
                        }
                    }
                }
            }
            assert!(p.fixed_sinks.iter().all(|s| seen.contains(s)), "{slot:?}: every sink joined to the centre");
        }
        // bigger is rarer
        assert!(rarity_for(BodySlot::Torso, 200) > rarity_for(BodySlot::Torso, 30));
    }

    #[test]
    fn sculpted_shape_projects_into_matching_2d_hex_silhouette() {
        let s = seed(BodySlot::Torso).unwrap();
        let mut wide = s.blocks.clone().unwrap();
        let b0 = wide[0];
        for dx in 1..=12 {
            wide.push([b0[0] + dx, b0[1], b0[2]]);
            wide.push([b0[0] - dx, b0[1], b0[2]]);
        }
        let pw = make(BodySlot::Torso, &wide, 4).unwrap();

        let mut tall = s.blocks.clone().unwrap();
        for dy in 1..=12 {
            tall.push([b0[0], b0[1] + dy, b0[2]]);
            tall.push([b0[0], b0[1] - dy, b0[2]]);
        }
        let pt = make(BodySlot::Torso, &tall, 4).unwrap();

        let span_r = |p: &Part| p.hexes.iter().map(|h| h.r).max().unwrap() - p.hexes.iter().map(|h| h.r).min().unwrap();
        let span_q = |p: &Part| p.hexes.iter().map(|h| h.q).max().unwrap() - p.hexes.iter().map(|h| h.q).min().unwrap();
        assert!(span_q(&pw) > span_r(&pw), "wide 3D sculpt should be wider along q than r: q={} r={}", span_q(&pw), span_r(&pw));
        assert!(span_r(&pt) > span_r(&pw), "tall 3D sculpt should span more along r than wide sculpt: tall={} wide={}", span_r(&pt), span_r(&pw));
    }
}
