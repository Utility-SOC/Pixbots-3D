//! Raising a part's rarity (the owner, 2027-01-01, as in Pixbots-G): each step gives hexes that the player lays by hand, anywhere along the part's
//! edge, so its shape is theirs. It is permanent: it stays with the part on and off the bot, and no undo takes it back.

use crate::model::{Part, Tile};
use pixbots_core::hex::{HexCoord, DIRECTIONS};

/// What a raised part was made as. Its first `hexes` hexes are the ones it came with; the rest were laid by the player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grown {
    pub rarity: u8,
    pub hexes: usize,
    /// Hexes given and not laid yet.
    pub left: u8,
}

/// Scrap to REACH each rarity (G's `UPGRADE_COSTS`).
const COST: [u32; 5] = [0, 500, 1500, 4000, 10_000];

/// The scrap the next step costs, or None for a Mythic part.
pub fn cost(part: &Part) -> Option<u32> {
    COST.get(part.rarity as usize + 1).copied()
}

/// How many hexes the step to `rarity` gives (G's `upgrade_rarity`: 4 for Uncommon to 7 for Mythic).
pub fn gives(rarity: u8) -> u8 {
    3 + rarity
}

/// As far from the middle as a saved part may reach (`load::REACH`), with room to spare.
const FAR: i32 = 36;

impl Part {
    /// Hexes still to be laid.
    pub fn to_lay(&self) -> u8 {
        self.grown.map_or(0, |g| g.left)
    }

    /// The rarity and hexes it was made with.
    fn made(&self) -> (u8, &[HexCoord]) {
        self.grown.map_or((self.rarity, &self.hexes[..]), |g| (g.rarity, &self.hexes[..g.hexes.min(self.hexes.len())]))
    }

    /// A short text that is the same for the same part (`same_as`), to save beside something that belongs to it.
    pub fn identity(&self) -> String {
        let (rarity, hexes) = self.made();
        let mut h: Vec<[i32; 2]> = hexes.iter().map(|h| [h.q, h.r]).collect();
        h.sort_unstable();
        let name: String = self.name.chars().take(40).collect();
        format!("{name}|{rarity}|{:08x}", crate::reshape::fnv(h.into_iter().flatten()))
    }

    /// The same part, whatever is laid on it and however it was raised: its slot, name (which says the maker), and the rarity and shape it was made with.
    pub fn same_as(&self, other: &Part) -> bool {
        let sorted = |h: &[HexCoord]| {
            let mut v: Vec<(i32, i32)> = h.iter().map(|h| (h.q, h.r)).collect();
            v.sort_unstable();
            v
        };
        let ((ra, ha), (rb, hb)) = (self.made(), other.made());
        let blocks = |p: &Part, n: usize| p.blocks.as_ref().map(|b| b[..n.min(b.len())].to_vec());
        self.slot == other.slot
            && self.name == other.name
            && ra == rb
            && ha.len() == hb.len()
            && sorted(ha) == sorted(hb)
            && blocks(self, ha.len()) == blocks(other, hb.len())
    }

    /// `other` is this part as it was raised: take its rarity and hexes on, if it is further than this one. Raising is for good, whichever copy of the
    /// part comes back.
    pub fn keep_growth(&mut self, other: &Part) {
        if other.grown.is_some() && (other.rarity, other.hexes.len()) > (self.rarity, self.hexes.len()) && self.same_as(other) {
            (self.rarity, self.grown) = (other.rarity, other.grown);
            self.hexes.clone_from(&other.hexes);
            self.blocks.clone_from(&other.blocks);
        }
    }

    /// Every size this part has had, as it is now first: one for each step it was raised, and as it was made.
    pub fn stages(&self) -> Vec<Part> {
        let Some(g) = self.grown else { return vec![self.clone()] };
        let mut out = vec![self.clone()];
        for r in (g.rarity..self.rarity).rev() {
            let n = (g.hexes + (g.rarity + 1..=r).map(|r| gives(r) as usize).sum::<usize>()).min(self.hexes.len());
            let mut p = self.clone();
            p.hexes.truncate(n);
            if let Some(b) = p.blocks.as_mut() {
                b.truncate(n);
            }
            (p.rarity, p.grown) = (r, (r > g.rarity).then_some(Grown { left: 0, ..g }));
            p.tiles.retain(|t| t.cells().iter().all(|h| p.hexes.contains(h)));
            p.tiles.iter_mut().filter(|t| t.tile_type == crate::returns::RETURN).for_each(|t| t.rarity = t.rarity.min(r));
            out.push(p);
        }
        out
    }

    /// Where the next hex may go: every empty neighbour of the part.
    pub fn edge(&self) -> Vec<HexCoord> {
        let have: std::collections::HashSet<HexCoord> = self.hexes.iter().copied().collect();
        let mut out: Vec<HexCoord> = Vec::new();
        for h in &self.hexes {
            for n in (0..6).map(|d| h.neighbor(d)) {
                let near = n.q.abs().max(n.r.abs()).max((n.q + n.r).abs()) <= FAR;
                if near && !have.contains(&n) && !out.contains(&n) {
                    out.push(n);
                }
            }
        }
        out
    }

    /// One rarity up. Returns how many hexes that gives.
    pub(crate) fn raise(&mut self) -> Option<u8> {
        if self.rarity >= 4 {
            return None;
        }
        let g = self.grown.get_or_insert(Grown { rarity: self.rarity, hexes: self.hexes.len(), left: 0 });
        self.rarity += 1;
        g.left += gives(self.rarity);
        // the way back opens more faces with the torso's rarity
        for t in self.tiles.iter_mut().filter(|t: &&mut Tile| t.tile_type == crate::returns::RETURN) {
            t.rarity = t.rarity.max(self.rarity);
        }
        Some(gives(self.rarity))
    }

    /// Lay one of the hexes given on `h`. False (and nothing changes) if there is none left or it does not touch the part.
    pub(crate) fn lay_hex(&mut self, h: HexCoord) -> bool {
        if self.to_lay() == 0 || !self.edge().contains(&h) {
            return false;
        }
        if let Some(blocks) = self.blocks.as_mut() {
            // built block by block: the cube goes on a free side of the one it is laid against, the side its direction folds to first
            let beside = (0..6).filter_map(|d| self.hexes.iter().position(|x| x.neighbor(d) == h).map(|i| (blocks[i], DIRECTIONS[d])));
            let free = beside.flat_map(|(b, d)| {
                let first = crate::mesh::fold_cell(d);
                let sides = [[1, 0, 0], [0, 0, 1], [0, 1, 0], [-1, 0, 0], [0, 0, -1], [0, -1, 0]];
                std::iter::once(first).chain(sides).map(move |s| [b[0] + s[0], b[1] + s[1], b[2] + s[2]])
            });
            let Some(c) = free.filter(|c| !blocks.contains(c)).min_by_key(|c| c.iter().map(|v| v.abs()).sum::<i32>()) else { return false };
            blocks.push(c);
        }
        self.hexes.push(h);
        if let Some(g) = self.grown.as_mut() {
            g.left -= 1;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BodySlot, Editor};

    #[test]
    fn a_part_raised_to_mythic_gives_its_hexes_keeps_them_and_undo_cannot_take_them_back() {
        // the owner, 2027-01-01: "I want to be able to place the hexes/cubes (Like in pixbots-g) and 2, it is permanent"
        let b = crate::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap();
        for slot in [BodySlot::Torso, BodySlot::LeftArm, BodySlot::RightLeg, BodySlot::Head, BodySlot::Backpack] {
            let was = b.part(slot).unwrap().clone();
            let mut e = Editor::new(b.clone());
            let tile = was.tiles.iter().find(|t| !t.is_fixed && !crate::flow::is_link(&t.tile_type)).map(|t| t.coord);
            if let Some(t) = tile {
                e.remove(slot, t).unwrap();
            }
            let edits = e.edits();
            let mut given = 0;
            while cost(e.build.part(slot).unwrap()).is_some() {
                given += e.raise_part(slot).unwrap() as usize;
            }
            assert_eq!(given, (was.rarity + 1..=4).map(|r| gives(r) as usize).sum::<usize>());
            assert!(e.raise_part(slot).is_err() && e.lay_hex(slot, HexCoord::new(30, 30)).is_err());
            for k in 0..given {
                let edge = e.build.part(slot).unwrap().edge();
                e.lay_hex(slot, edge[k * 7 % edge.len()]).unwrap();
            }
            assert!(e.lay_hex(slot, e.build.part(slot).unwrap().edge()[0]).is_err(), "no more than were given");
            let p = e.build.part(slot).unwrap().clone();
            assert_eq!((p.rarity, p.hexes.len(), p.to_lay(), e.edits()), (4, was.hexes.len() + given, 0, edits));
            assert!(p.same_as(&was) && was.same_as(&p) && p.hexes.starts_with(&was.hexes));
            if tile.is_some() {
                assert!(e.undo());
                let u = e.build.part(slot).unwrap();
                assert_eq!(
                    (&u.hexes, u.rarity, u.grown, u.tiles.len()),
                    (&p.hexes, 4, p.grown, was.tiles.len()),
                    "undo gives the tile back and keeps the hexes"
                );
                assert!(e.redo());
                assert_eq!(e.build.part(slot).unwrap(), &p);
            }
            let chassis = crate::Chassis::standard();
            assert!(crate::mesh::bot_mass(&e.build, &chassis) > crate::mesh::bot_mass(&b, &chassis), "the cubes are on the bot");
            let back = crate::share::decode_part(&crate::share::encode_part(&p)).unwrap();
            assert_eq!((back.hexes, back.grown, back.rarity), (p.hexes, p.grown, 4), "saved and read back");
        }
    }

    #[test]
    fn a_part_built_block_by_block_grows_a_block_for_every_hex() {
        let mut p = crate::diy::seed(BodySlot::Torso).unwrap();
        let was = p.clone();
        let n = p.raise().unwrap();
        for _ in 0..n {
            let h = p.edge()[0];
            assert!(p.lay_hex(h));
        }
        let blocks = p.blocks.clone().unwrap();
        assert_eq!(blocks.len(), p.hexes.len());
        assert_eq!(blocks.iter().collect::<std::collections::HashSet<_>>().len(), blocks.len(), "no two in one place");
        assert!(p.same_as(&was));
    }
}
