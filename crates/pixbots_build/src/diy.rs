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
    Some(Part { slot, rarity: 0, name: format!("Custom {}", slot_word(slot)), hexes, fixed_sinks: stock.fixed_sinks.clone(), tiles, blocks: Some(blocks) })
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
    let centre = p.tiles.iter().find(|t| matches!(t.tile_type.as_str(), "Core Reactor" | "Energy Intake" | "Torso Return" | "Accessory Return")).map_or(p.hexes[0], |t| t.coord);
    let mut ring = 1;
    let mut queue: Vec<HexCoord> = Vec::new();
    while p.hexes.len() < blocks.len() {
        if queue.is_empty() {
            queue = ring_of(centre, ring);
            ring += 1;
        }
        let h = queue.remove(0);
        if !p.hexes.contains(&h) {
            p.hexes.push(h);
        }
    }
    p.blocks = Some(blocks.to_vec());
    p.rarity = rarity_for(slot, blocks.len()).min(cap);
    for t in p.tiles.iter_mut().filter(|t| t.tile_type == "Core Reactor") {
        t.rarity = p.rarity;
    }
    Ok(p)
}

/// The hexes `k` steps from `c`, in a fixed order.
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
        // bigger is rarer
        assert!(rarity_for(BodySlot::Torso, 200) > rarity_for(BodySlot::Torso, 30));
    }
}
