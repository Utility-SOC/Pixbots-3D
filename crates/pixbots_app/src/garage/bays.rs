//! A Drone Bay's own tiles are the player's like any other (the owner, 2026-12-31): a bay taken off the bot, by hand or with its part, gives the tiles
//! of its field back to the haul, and they are laid again when it goes back on. A bay never seen before brings one mount of its own, once.

use super::{LootTile, Session, Tile};
use pixbots_build::flow::is_link;
use pixbots_sim::Haul;

pub(super) const BAY: &str = "Drone Bay";

/// A tile as the haul holds it.
pub(super) fn as_loot(t: &Tile) -> LootTile {
    LootTile::leveled(&t.tile_type, t.rarity, t.level).makers(t.makers)
}

/// Whether the player may take it off: not the chassis' own, and not a link.
pub(super) fn is_loose(t: &Tile) -> bool {
    !t.is_fixed && !is_link(&t.tile_type)
}

/// A tile and the loose ones of the field inside it.
pub(super) fn with_field(t: &Tile) -> Vec<LootTile> {
    let field = t.loadout.iter().flat_map(|p| p.tiles.iter()).filter(|t| is_loose(t)).map(as_loot);
    std::iter::once(as_loot(t)).chain(field).collect()
}

/// Of each rarity, how many bays have given up the mount they came with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Opened(pub [u32; 5]);

impl Opened {
    /// A bay of `rarity` leaves the bot; its tiles go to the haul.
    pub(super) fn off(&mut self, t: &LootTile) {
        if t.tile_type == BAY {
            self.0[t.rarity.min(4) as usize] += 1;
        }
    }

    /// A bay of `rarity` goes on the bot: the first time, the mount it brings joins `haul`.
    pub(super) fn on(&mut self, rarity: u8, haul: &mut Haul) {
        let n = &mut self.0[rarity.min(4) as usize];
        if *n > 0 {
            *n -= 1;
        } else {
            haul.give(LootTile::new("Weapon Mount", rarity));
        }
    }
}

/// Take `t` out of the haul, at its own level or else the best there is. Returns the level taken.
pub(super) fn take_like(haul: &mut Haul, t: &LootTile) -> Option<u8> {
    if haul.take(t) {
        return Some(t.level);
    }
    let best = haul
        .tiles
        .iter()
        .map(|(x, _)| x)
        .filter(|x| (&x.tile_type, x.rarity, x.makers) == (&t.tile_type, t.rarity, t.makers))
        .max_by_key(|x| x.level)
        .cloned()?;
    haul.take(&best).then_some(best.level)
}

/// Lay these tiles from `stock`, each at its own level where there is one, then at the best there is: what was laid, and what is not there. (The number
/// is the caller's: which part each belongs to.) A bay's field is laid with it.
pub(super) fn lay_all(tiles: Vec<(usize, Tile)>, stock: &mut Haul, opened: &mut Opened) -> (Vec<(usize, Tile)>, Vec<(usize, Tile)>) {
    let exact: Vec<bool> = tiles.iter().map(|(_, t)| is_loose(t) && stock.take(&as_loot(t))).collect();
    let (mut kept, mut short) = (Vec::new(), Vec::new());
    for ((k, mut t), exact) in tiles.into_iter().zip(exact) {
        if is_loose(&t) && !exact {
            match take_like(stock, &as_loot(&t)) {
                Some(level) => t.level = level,
                None => {
                    short.push((k, t));
                    continue;
                }
            }
        }
        kept.push((k, t));
    }
    for (_, t) in kept.iter_mut().filter(|(_, t)| t.tile_type == BAY && !t.is_fixed) {
        opened.on(t.rarity, stock);
        if let Some(field) = t.loadout.as_mut() {
            lay(&mut field.tiles, stock, opened); // (what is missing of a field is an empty hex in it)
        }
    }
    (kept, short)
}

/// The same for one part's tiles; the missing ones are taken out of `tiles` and returned.
pub(super) fn lay(tiles: &mut Vec<Tile>, stock: &mut Haul, opened: &mut Opened) -> Vec<Tile> {
    let (kept, short) = lay_all(std::mem::take(tiles).into_iter().map(|t| (0, t)).collect(), stock, opened);
    *tiles = kept.into_iter().map(|t| t.1).collect();
    short.into_iter().map(|t| t.1).collect()
}

impl Session {
    /// These tiles leave the bot for the haul.
    pub(super) fn bring_back<'a>(&mut self, tiles: impl IntoIterator<Item = &'a Tile>, haul: &mut Haul) {
        for t in tiles {
            self.opened.off(&as_loot(t));
            with_field(t).into_iter().for_each(|t| haul.give(t));
        }
    }

    /// An edit took the bot's tiles from `before` to `after` (`loose_of`): the haul, and what is known of the bays, follow.
    pub(super) fn settle(&mut self, haul: &mut Haul, before: &[LootTile], after: &[LootTile]) {
        for r in 0..5u8 {
            let bays = |l: &[LootTile]| l.iter().filter(|t| t.tile_type == BAY && t.rarity == r).count();
            let (was, is) = (bays(before), bays(after));
            self.opened.0[r as usize] += was.saturating_sub(is) as u32;
            (was..is).for_each(|_| self.opened.on(r, haul));
        }
        super::conserve(haul, before, after);
    }

    /// The bay put on at `hex`, out of `haul` with its field: as it was when it was lifted, or as a new one comes. None: there is no such bay.
    pub(super) fn bay_from(&self, mut bay: Tile, haul: &Haul) -> Option<(Tile, Haul, Opened)> {
        if self.opened.0[bay.rarity.min(4) as usize] == 0 && self.moving.is_none() {
            bay.loadout = Tile::fresh(BAY, bay.rarity).loadout; // (the one that was lifted is on the bot again: this is another)
        }
        let (mut stock, mut opened, mut one) = (haul.clone(), self.opened, vec![bay]);
        lay(&mut one, &mut stock, &mut opened);
        Some((one.pop()?, stock, opened))
    }
}

#[cfg(test)]
mod tests {
    use super::super::{loose_of, GarageAction, Haul, LootTile, Session, Target, ALL_SLOTS};
    use super::*;
    use pixbots_build::BodySlot;

    fn all(s: &Session, h: &Haul) -> Vec<(String, u8, u8)> {
        let mut v: Vec<_> = loose_of(&s.editor.build, &ALL_SLOTS);
        v.extend(h.tiles.iter().flat_map(|(t, n)| std::iter::repeat_n(t.clone(), *n as usize)));
        let mut v: Vec<_> = v.into_iter().map(|t| (t.tile_type, t.rarity, t.level)).collect();
        v.sort();
        v
    }

    /// The starter with a bay on its torso whose field was worked on: its mount is at level 4 and an amplifier out of the haul stands beside it.
    fn setup() -> (Session, Haul, Target) {
        let b = pixbots_build::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap();
        let free = b.part(BodySlot::Torso).unwrap().hexes.iter().copied().find(|h| b.part(BodySlot::Torso).unwrap().tile_index_at(*h).is_none()).unwrap();
        let (mut s, mut h) = (Session::new(b), Haul { scrap: 100_000, ..Default::default() });
        h.give(LootTile::new(BAY, 2));
        h.give(LootTile::new("Amplifier", 1));
        let at: Target = (BodySlot::Torso, (free.q, free.r));
        assert!(s.select(&h, BAY, 2));
        s.apply(GarageAction::Place, Some(at), &mut h);
        assert_eq!(h.tile_total(), 1, "a new bay brings its own mount, and keeps it");
        s.apply(GarageAction::Drone, Some(at), &mut h);
        assert!(s.in_drone());
        for _ in 0..3 {
            s.apply(GarageAction::Upgrade, Some((BodySlot::Torso, (1, 0))), &mut h);
        }
        assert!(s.select(&h, "Amplifier", 1));
        s.apply(GarageAction::Place, Some((BodySlot::Torso, (0, 1))), &mut h);
        s.apply(GarageAction::Drone, None, &mut h);
        assert_eq!(h.tile_total(), 0);
        (s, h, at)
    }

    fn field(s: &Session, at: Target) -> Vec<(String, u8, (i32, i32))> {
        let t = s.tile_at(at).unwrap();
        let mut v: Vec<_> = t.loadout.as_ref().unwrap().tiles.iter().map(|t| (t.tile_type.clone(), t.level, (t.coord.q, t.coord.r))).collect();
        v.sort();
        v
    }

    #[test]
    fn a_bay_lifted_by_hand_gives_its_fields_tiles_back_and_they_are_laid_again_with_it() {
        let (mut s, mut h, at) = setup();
        let (was, count) = (field(&s, at), all(&s, &h));
        assert!(was.contains(&("Weapon Mount".into(), 4, (1, 0))));
        for turn in 0..10 {
            s.apply(GarageAction::Remove, Some(at), &mut h);
            assert_eq!((h.count(&LootTile::leveled("Weapon Mount", 2, 4)), h.count(&LootTile::new("Amplifier", 1))), (1, 1), "turn {turn}");
            assert_eq!(all(&s, &h), count, "turn {turn}");
            if turn % 2 == 0 {
                s.apply(GarageAction::Undo, None, &mut h);
            } else {
                assert!(s.select(&h, BAY, 2));
                s.apply(GarageAction::Place, Some(at), &mut h);
            }
            assert_eq!((field(&s, at), all(&s, &h)), (was.clone(), count.clone()), "turn {turn}");
        }
        // a field tile used elsewhere meanwhile leaves its hex empty
        s.apply(GarageAction::Remove, Some(at), &mut h);
        h.take(&LootTile::new("Amplifier", 1));
        assert!(s.select(&h, BAY, 2));
        s.apply(GarageAction::Place, Some(at), &mut h);
        assert_eq!(field(&s, at).len(), was.len() - 1);
        // a second bay is a new one
        h.give(LootTile::new(BAY, 2));
        let before = all(&s, &h).len();
        let free = s.editor.build.part(BodySlot::Torso).unwrap().clone();
        let hex = free.hexes.iter().find(|h| free.tile_index_at(**h).is_none()).unwrap();
        assert!(s.select(&h, BAY, 2));
        s.apply(GarageAction::Place, Some((BodySlot::Torso, (hex.q, hex.r))), &mut h);
        assert_eq!(all(&s, &h).len(), before + 1, "with the one mount it brings");
    }

    #[test]
    fn a_bays_tiles_go_to_the_haul_with_its_part_and_come_back_with_the_layout() {
        let (mut s, mut h, at) = setup();
        let mythic = pixbots_build::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/mythic.json")).unwrap();
        let mut other = mythic.part(BodySlot::Torso).unwrap().clone();
        other.name = "Another Torso".into();
        let (mine, was) = (s.editor.build.part(BodySlot::Torso).unwrap().clone(), field(&s, at));
        s.refit_part(other.clone(), &mut h);
        assert_eq!(h.count(&LootTile::leveled("Weapon Mount", 2, 4)), 1);
        let count = all(&s, &h);
        for turn in 0..10 {
            s.refit_part(mine.clone(), &mut h);
            assert_eq!((field(&s, at), all(&s, &h)), (was.clone(), count.clone()), "turn {turn}");
            if turn == 4 {
                // (through the run save)
                let (saved, opened) = (s.layouts_saved(), s.opened);
                let mut again = Session::new(s.editor.build.clone());
                again.load_layouts(&saved);
                again.opened = opened;
                s = again;
            }
            s.refit_part(other.clone(), &mut h);
            assert_eq!(all(&s, &h), count, "turn {turn}");
        }
        s.apply(GarageAction::Undo, None, &mut h);
        assert_eq!(all(&s, &h), count, "undo");
    }
}
