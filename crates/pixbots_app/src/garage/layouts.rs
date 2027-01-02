//! Every part keeps its layout (the owner, 2027-01-01): a part taken off gives its loose tiles to the haul and is remembered as it was built; put on
//! again, it is laid out from the haul as before. A tile that is gone leaves its hex empty, and no tile is ever made or lost.

use super::{bays, HexCoord, Session};
use pixbots_build::model::Part;
use pixbots_sim::Haul;

/// How many parts are remembered; the one untouched longest goes first.
pub(super) const KEPT: usize = 200;

/// A part as it was last built.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub part: Part,
    /// Hexes whose tile was not in the haul at the last fitting: still remembered, as long as nothing else is put there.
    pub short: Vec<(i32, i32)>,
}

impl Layout {
    /// As the run save holds it: a part code and the hexes that were short.
    pub(super) fn saved(&self) -> (String, Vec<(i32, i32)>) {
        (pixbots_build::share::encode_part(&self.part), self.short.clone())
    }

    pub(super) fn read((code, short): &(String, Vec<(i32, i32)>)) -> Option<Layout> {
        Some(Layout { part: pixbots_build::share::decode_part(code).ok()?, short: short.clone() })
    }
}

impl Session {
    /// Remember `part` as it is built now.
    pub(super) fn remember(&mut self, mut part: Part) {
        if self.on_loan {
            return; // (a loaned bot's parts are not the player's)
        }
        if let Some(i) = self.layouts.iter().position(|l| l.part.same_as(&part)) {
            let old = self.layouts.remove(i);
            part.keep_growth(&old.part);
            for t in old.part.tiles {
                let at = (t.coord.q, t.coord.r);
                if old.short.contains(&at) && t.cells().iter().all(|h| part.tile_index_at(*h).is_none()) {
                    part.tiles.push(t); // it was missing at the last fitting, and nothing has taken its place
                }
            }
        }
        self.layouts.push(Layout { part, short: Vec::new() });
        if self.layouts.len() > KEPT {
            self.layouts.remove(0);
        }
    }

    /// Put a part of the player's own on: with the layout it had when it was last worn, laid from the haul, or as it comes the first time.
    pub fn refit_part(&mut self, part: Part, haul: &mut Haul) {
        let (slot, name) = (part.slot, part.name.clone());
        let Some(worn) = self.editor.build.part(slot).cloned() else { return self.use_part(part, haul) };
        if worn.same_as(&part) {
            return self.say(format!("{name} is already on the bot"));
        }
        if !self.layouts.iter().any(|l| l.part.same_as(&part)) && self.has_been_worn(&part) {
            self.layouts.push(Layout { part: part.clone(), short: Vec::new() });
            // another bot had its tiles: they are laid from the haul
        }
        let Some(i) = self.layouts.iter().position(|l| l.part.same_as(&part)) else {
            self.use_part(part.clone(), haul);
            if self.editor.build.part(slot) == Some(&part) {
                self.remember(part); // (its own tiles come with it this once)
            }
            return;
        };
        self.lay_known(i, worn, haul);
    }

    /// Put on exactly this size of a part that was raised (`Session::sizes`), with as much of its layout as it has room for.
    pub fn fit_size(&mut self, size: Part, haul: &mut Haul) {
        let Some(worn) = self.editor.build.part(size.slot).cloned() else { return };
        if worn.same_as(&size) && (worn.rarity, &worn.hexes) == (size.rarity, &size.hexes) {
            return self.say(format!("{} is already on the bot", size.name));
        }
        if worn.same_as(&size) {
            self.remember(worn.clone());
        }
        let known = self.layouts.iter().position(|l| l.part.same_as(&size)).map(|i| self.layouts.remove(i).part.tiles);
        let mut part = size;
        for t in known.unwrap_or_default().into_iter().filter(bays::is_loose) {
            if t.cells().iter().all(|h| part.hexes.contains(h) && part.tiles.iter().all(|x| !x.cells().contains(h))) {
                part.tiles.push(t);
            }
        }
        self.layouts.push(Layout { part, short: Vec::new() });
        self.lay_known(self.layouts.len() - 1, worn, haul);
    }

    /// Lay remembered part `i` from the haul in the place of `worn`.
    fn lay_known(&mut self, i: usize, worn: Part, haul: &mut Haul) {
        // the worn part's tiles go in first: the two may share them
        let (mut stock, mut opened) = (haul.clone(), self.opened);
        for t in worn.tiles.iter().filter(|t| bays::is_loose(t)) {
            opened.off(&bays::as_loot(t));
            bays::with_field(t).into_iter().for_each(|t| stock.give(t));
        }
        let mut laid = self.layouts[i].part.clone();
        let short = bays::lay(&mut laid.tiles, &mut stock, &mut opened);
        let back = laid.tiles.iter().filter(|t| bays::is_loose(t)).count();
        if let Err(e) = self.editor.replace_part(laid) {
            return self.say(e.say());
        }
        (*haul, self.opened) = (stock, opened);
        self.layouts[i].short = short.iter().map(|t| (t.coord.q, t.coord.r)).collect();
        if !self.layouts[i].part.same_as(&worn) {
            self.remember(worn);
        }
        self.edited();
        let tiles = |n: usize| format!("{n} tile{}", if n == 1 { "" } else { "s" });
        self.say(match short.len() {
            0 => format!("as you had it: {} back", tiles(back)),
            n => format!("as you had it, but {} missing", tiles(n)),
        });
    }

    /// The remembered parts, the last one taken off first.
    pub fn remembered(&self) -> impl Iterator<Item = &Part> {
        self.layouts.iter().rev().map(|l| &l.part)
    }

    /// RAISE: one rarity up for scrap, for good. The first press asks.
    pub(super) fn raise_part(&mut self, haul: &mut Haul) {
        let Some(part) = self.editor.build.part(self.tab) else { return };
        let (name, rarity, left) = (part.name.clone(), part.rarity, part.to_lay());
        if self.parent.is_some() {
            return self.say("a drone's field cannot be raised");
        }
        if self.on_loan {
            return self.say("this bot is only on loan: raise your own");
        }
        if left > 0 {
            return self.say(format!("lay your {left} hexes first (the +)"));
        }
        let Some(cost) = pixbots_build::grow::cost(part) else { return self.say(format!("{name} is already mythic")) };
        if haul.scrap < cost {
            return self.say(format!("that costs {cost} scrap and you have {}", haul.scrap));
        }
        if self.raise_asked != Some((self.tab, rarity)) {
            self.raise_asked = Some((self.tab, rarity));
            return self.say(format!("press again to pay {cost} scrap"));
        }
        self.raise_asked = None;
        match self.editor.raise_part(self.tab) {
            Ok(n) => {
                haul.scrap -= cost;
                if let Some(p) = self.editor.build.part(self.tab).cloned() {
                    self.note_raised(&p);
                }
                self.edited();
                let now = pixbots_sim::loot::RARITY_NAMES[(rarity + 1).min(4) as usize].to_lowercase();
                self.say(format!("{now}! lay {n} hexes on the + cells"));
            }
            Err(e) => self.say(e.say()),
        }
    }

    /// What the RAISE button says for `part`, and whether it is lit. None for a Mythic part with nothing left to lay, a drone and a loaned bot.
    pub fn raise_label(&self, part: &Part) -> Option<(String, bool)> {
        if self.parent.is_some() || self.on_loan {
            return None;
        }
        if part.to_lay() > 0 {
            return Some((format!("LAY {} NEW HEXES: CLICK THE +", part.to_lay()), true));
        }
        let cost = pixbots_build::grow::cost(part)?;
        let next = pixbots_sim::loot::RARITY_NAMES[(part.rarity as usize + 1).min(4)].to_uppercase();
        Some(if self.raise_asked == Some((part.slot, part.rarity)) {
            (format!("PRESS AGAIN: PAY {cost} SCRAP, FOR GOOD"), true)
        } else {
            (format!("MAKE THIS PART {next}: {cost} SCRAP, {} HEXES", pixbots_build::grow::gives(part.rarity + 1)), false)
        })
    }

    /// Lay one of the new hexes at `hex` of the part shown.
    pub fn lay_hex(&mut self, hex: (i32, i32)) {
        match self.editor.lay_hex(self.tab, HexCoord::new(hex.0, hex.1)) {
            Ok(()) => {
                if let Some(p) = self.editor.build.part(self.tab).cloned() {
                    self.note_raised(&p);
                }
                self.edited();
                let left = self.editor.build.part(self.tab).map_or(0, |p| p.to_lay());
                self.say(if left == 0 { "all laid, for good".to_string() } else { format!("{left} hexes left to lay") });
            }
            Err(e) => self.say(e.say()),
        }
    }

    /// The remembered layouts as the run save holds them: a part code and the hexes that were short.
    pub fn layouts_saved(&self) -> Vec<(String, Vec<(i32, i32)>)> {
        self.layouts.iter().map(Layout::saved).collect()
    }

    /// Take them back from a save. One that does not read is left out.
    pub fn load_layouts(&mut self, saved: &[(String, Vec<(i32, i32)>)]) {
        self.layouts = saved.iter().take(KEPT).filter_map(Layout::read).collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pixbots_build::{flow::is_link, BodySlot};
    use pixbots_sim::LootTile;

    fn bot(name: &str) -> pixbots_build::Build {
        pixbots_build::load_build(&format!("{}/../../config/builds/{name}.json", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    /// Every loose tile there is, on the bot and in the haul.
    fn all(s: &Session, h: &Haul) -> Vec<(String, u8, u8)> {
        let on = s.editor.build.parts.iter().flat_map(|p| &p.tiles).filter(|t| !t.is_fixed && !is_link(&t.tile_type));
        let mut v: Vec<_> = on.map(|t| (t.tile_type.clone(), t.rarity, t.level)).collect();
        v.extend(h.tiles.iter().flat_map(|(t, n)| std::iter::repeat_n((t.tile_type.clone(), t.rarity, t.level), *n as usize)));
        v.sort();
        v
    }

    fn sorted(p: &Part) -> Part {
        let mut p = p.clone();
        p.tiles.sort_by_key(|t| (t.coord.q, t.coord.r));
        p
    }

    /// A starter bot whose torso has an upgraded tile and a moved link, and the other torso it is swapped for.
    fn setup() -> (Session, Haul, Part, Part) {
        let mut b = bot("starter");
        let mut other = bot("mythic").part(BodySlot::Torso).unwrap().clone();
        other.name = "Another Torso".into();
        let torso = b.parts.iter_mut().find(|p| p.slot == BodySlot::Torso).unwrap();
        let free = *torso.hexes.iter().find(|h| torso.tile_index_at(**h).is_none()).unwrap();
        torso.tiles.iter_mut().find(|t| is_link(&t.tile_type)).unwrap().coord = free;
        let t = torso.tiles.iter_mut().find(|t| !t.is_fixed && !is_link(&t.tile_type)).unwrap();
        t.level = 4;
        torso.tiles.iter_mut().find(|t| t.tile_type == "Reflector").unwrap().rotation = 3;
        let mine = torso.clone();
        assert!(!mine.same_as(&other));
        (Session::new(b), Haul::default(), mine, other)
    }

    #[test]
    fn a_part_put_on_again_is_laid_out_as_it_was_and_no_tile_is_made_or_lost() {
        // the owner, 2027-01-01: "when I reequipped it after, none of the tiles were there, it didn't save the layout"
        let (mut s, mut h, mine, other) = setup();
        let mut bare = mine.clone();
        bare.tiles.retain(|t| t.is_fixed || is_link(&t.tile_type)); // a found part comes back from its seed: bare
        s.refit_part(other.clone(), &mut h);
        let count = all(&s, &h);
        for turn in 0..10 {
            s.refit_part(bare.clone(), &mut h);
            assert_eq!(sorted(s.editor.build.part(BodySlot::Torso).unwrap()), sorted(&mine), "turn {turn}");
            assert!(s.message.as_ref().unwrap().0.contains("as you had it"));
            assert_eq!(all(&s, &h), count, "turn {turn}");
            s.refit_part(other.clone(), &mut h);
            assert_eq!(sorted(s.editor.build.part(BodySlot::Torso).unwrap()), sorted(&other), "turn {turn}");
            assert_eq!(all(&s, &h), count, "a part's own tiles come once only, turn {turn}");
        }
        s.apply(super::super::GarageAction::Undo, None, &mut h);
        assert_eq!(all(&s, &h), count, "undo");
        s.refit_part(other.clone(), &mut h);
        let on = h.clone();
        s.refit_part(other, &mut h);
        assert_eq!((h, all(&s, &on)), (on, count), "the part already worn");
    }

    #[test]
    fn a_raised_part_keeps_its_rarity_and_hexes_off_and_on_the_bot_and_costs_its_price_once() {
        let (mut s, mut h, mine, other) = setup();
        h.scrap = 20_000;
        let raise = |s: &mut Session, h: &mut Haul| s.apply(super::super::GarageAction::RaisePart, None, h);
        raise(&mut s, &mut h);
        assert_eq!((h.scrap, s.editor.build.part(BodySlot::Torso).unwrap().rarity), (20_000, mine.rarity), "the first press asks");
        let mut paid = 0;
        for r in mine.rarity + 1..=4 {
            let price = pixbots_build::grow::cost(s.editor.build.part(BodySlot::Torso).unwrap()).unwrap();
            if s.raise_asked.is_none() {
                raise(&mut s, &mut h);
            }
            raise(&mut s, &mut h);
            paid += price;
            assert_eq!((h.scrap, s.editor.build.part(BodySlot::Torso).unwrap().rarity), (20_000 - paid, r));
            raise(&mut s, &mut h);
            assert_eq!(h.scrap, 20_000 - paid, "the hexes are laid before the next step");
            while s.editor.build.part(BodySlot::Torso).unwrap().to_lay() > 0 {
                let at = s.editor.build.part(BodySlot::Torso).unwrap().edge()[0];
                s.lay_hex((at.q, at.r));
            }
        }
        let big = s.editor.build.part(BodySlot::Torso).unwrap().clone();
        s.refit_part(other, &mut h);
        assert!(s.remembered().any(|p| p.same_as(&mine) && p.rarity == 4));
        // through the run save, then on again from the plain part the list holds
        let saved = s.layouts_saved();
        s.load_layouts(&saved);
        s.refit_part(mine, &mut h);
        assert_eq!(sorted(s.editor.build.part(BodySlot::Torso).unwrap()), sorted(&big));
        assert_eq!(h.scrap, 20_000 - paid);
    }

    #[test]
    fn every_part_of_the_bot_is_raised_from_its_own_tab_and_its_hexes_laid_by_the_player() {
        // the owner, 2027-01-01: "it isn't just for chassis upgrades, anything that gets a new rarity gets new hexes"
        let b = bot("starter");
        let (mut s, mut h) = (Session::new(b.clone()), Haul { scrap: 100_000, ..Default::default() });
        for was in &b.parts {
            s.tab = was.slot;
            assert!(s.raise_label(was).is_some(), "{:?} has the button", was.slot);
            for _ in 0..2 {
                s.apply(super::super::GarageAction::RaisePart, None, &mut h);
            }
            let gives = pixbots_build::grow::gives(was.rarity + 1);
            assert_eq!(s.editor.build.part(was.slot).unwrap().to_lay(), gives, "{:?}", was.slot);
            for _ in 0..gives {
                let at = *s.editor.build.part(was.slot).unwrap().edge().last().unwrap();
                s.lay_hex((at.q, at.r));
                assert_eq!(s.editor.build.part(was.slot).unwrap().hexes.last(), Some(&at), "where the player put it");
            }
            let now = s.editor.build.part(was.slot).unwrap();
            assert_eq!((now.rarity, now.hexes.len(), now.to_lay()), (was.rarity + 1, was.hexes.len() + gives as usize, 0));
        }
    }

    #[test]
    fn a_first_fitting_undone_does_not_bring_the_tiles_twice() {
        let (mut s, mut h, _, other) = setup();
        s.refit_part(other.clone(), &mut h);
        let count = all(&s, &h);
        s.apply(super::super::GarageAction::Undo, None, &mut h);
        s.refit_part(other, &mut h);
        assert_eq!(all(&s, &h), count);
    }

    #[test]
    fn a_tile_sold_meanwhile_leaves_its_hex_empty_and_is_still_remembered() {
        let (mut s, mut h, mine, other) = setup();
        s.refit_part(other.clone(), &mut h);
        let gone = mine.tiles.iter().find(|t| t.level == 4).unwrap();
        let kind = |t: &LootTile| t.tile_type == gone.tile_type && t.rarity == gone.rarity;
        h.tiles.retain(|(t, _)| !kind(t));
        s.refit_part(mine.clone(), &mut h);
        assert!(s.editor.build.part(BodySlot::Torso).unwrap().tile_index_at(gone.coord).is_none());
        assert!(s.message.as_ref().unwrap().0.contains("missing"), "{:?}", s.message);
        // off, saved, loaded, and the tiles found again: all of it is back
        s.refit_part(other, &mut h);
        let saved = s.layouts_saved();
        let mut s = Session::new(s.editor.build.clone());
        s.load_layouts(&saved);
        assert_eq!(s.layouts_saved(), saved);
        for t in mine.tiles.iter().filter(|t| t.tile_type == gone.tile_type && t.rarity == gone.rarity) {
            h.give(LootTile::leveled(&t.tile_type, t.rarity, t.level));
        }
        s.refit_part(mine.clone(), &mut h);
        assert_eq!(sorted(s.editor.build.part(BodySlot::Torso).unwrap()), sorted(&mine));
        s.load_layouts(&[("rubbish".into(), vec![])]);
        assert!(s.layouts.is_empty(), "a damaged one is left out");
    }
}
