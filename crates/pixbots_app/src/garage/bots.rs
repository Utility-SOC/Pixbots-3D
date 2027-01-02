//! More than one built bot (the owner, 2027-01-01): three places, and one collection of tiles between them. A bot only remembers which tiles go where, so
//! one tile may be in all three at once, and never twice in one bot beyond what is owned. Each bot has its own parts, of its own rarity and its own hexes:
//! raising a part raises it for that bot, and the others keep it at the size it had.
//!
//! The collection is what the bot on the bench wears and the haul. Changing bots puts everything in the haul and lays the other one from it.

use super::layouts::{Layout, KEPT};
use super::{bays, loose_of, Session, Tile, ALL_SLOTS};
use pixbots_build::model::Part;
use pixbots_build::{displacement, share, Build, Editor};
use pixbots_sim::{Haul, LootTile};
use serde::{Deserialize, Serialize};

/// How many bots there is room for.
pub const PLACES: usize = 3;
const NAME_LEN: usize = 16;

/// A built bot that is not on the bench.
#[derive(Clone, Debug, PartialEq)]
pub struct Bot {
    /// With every tile it should have, whether it is there at the moment or not.
    pub build: Build,
    layouts: Vec<Layout>,
    /// Its body kits and its paint, as they are saved.
    pub kit: String,
    pub paint: String,
}

/// The places. The one in `on` is on the bench: its name is here, and everything else is in the session itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Bots {
    pub names: [String; PLACES],
    others: [Option<Bot>; PLACES],
    pub on: usize,
    /// The furthest every raised part has been taken: it was paid for, so any bot may have it, at any size it has had.
    raised: Vec<Part>,
}

impl Default for Bots {
    fn default() -> Self {
        Self { names: std::array::from_fn(|i| format!("BOT {}", i + 1)), others: [None, None, None], on: 0, raised: Vec::new() }
    }
}

/// A tile that bots would be without, how many of it, and which bots.
#[derive(Clone, Debug, PartialEq)]
pub struct Loss {
    pub tile: LootTile,
    pub n: u32,
    pub bots: Vec<String>,
}

/// A bot as the run save holds it (the one on the bench with no parts: the build file has it).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedBot {
    pub place: usize,
    pub name: String,
    pub parts: Vec<String>,
    pub layouts: Vec<(String, Vec<(i32, i32)>)>,
    pub kit: String,
    pub paint: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedBots {
    pub on: usize,
    pub bots: Vec<SavedBot>,
    pub raised: Vec<String>,
}

fn times(tiles: &[LootTile], t: &LootTile) -> u32 {
    tiles.iter().filter(|x| *x == t).count() as u32
}

/// Several tiles in words: "2 RARE AMPLIFIER, 1 COMMON SPLITTER".
fn in_words(tiles: &[Tile]) -> String {
    crate::stakes::list(&tiles.iter().map(bays::as_loot).collect::<Vec<_>>())
}

/// `name` as a bot may be called.
pub fn tidy_name(name: &str) -> String {
    let s: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || " -'.".contains(*c)).take(NAME_LEN).collect();
    s.trim_start().to_uppercase()
}

impl Session {
    /// Why the bot on the bench cannot be changed for another just now.
    fn busy(&self) -> Option<&'static str> {
        if self.in_drone() {
            Some("close the drone field first (B)")
        } else if self.on_loan {
            Some("this bot is only on loan: your own bots are back after the tournament")
        } else if self.held_link.is_some() {
            Some("put down what you are holding first")
        } else {
            None
        }
    }

    /// The bot on the bench with every tile it should have, and what it remembers of parts it has worn.
    fn record(&self) -> (Build, Vec<Layout>) {
        let mut known = Session::new(self.editor.build.clone());
        known.layouts.clone_from(&self.layouts);
        for p in &self.editor.build.parts {
            known.remember(p.clone());
        }
        let wanted = |p: &Part| known.layouts.iter().rev().find(|l| l.part.same_as(p)).map_or(p.clone(), |l| l.part.clone());
        let parts = self.editor.build.parts.iter().map(wanted).collect();
        (Build { name: self.editor.build.name.clone(), parts }, known.layouts)
    }

    /// Bot `i` as it is built: the one on the bench, or as it is remembered.
    pub fn bot(&self, i: usize) -> Option<&Build> {
        if i == self.bots.on {
            Some(&self.editor.build)
        } else {
            self.bots.others.get(i)?.as_ref().map(|b| &b.build)
        }
    }

    /// The kits and paint of a bot that is not on the bench.
    pub fn bot_looks(&self, i: usize) -> Option<(&str, &str)> {
        self.bots.others.get(i)?.as_ref().map(|b| (b.kit.as_str(), b.paint.as_str()))
    }

    /// Put bot `i` on the bench. `looks` are the kits and paint of the one that leaves it. True when it is done.
    pub fn switch_bot(&mut self, i: usize, looks: (String, String), haul: &mut Haul) -> bool {
        if let Some(why) = self.busy() {
            self.say(why);
            return false;
        }
        if i == self.bots.on {
            return false;
        }
        let Some(next) = self.bots.others.get_mut(i).and_then(Option::take) else {
            self.say("there is no bot there yet");
            return false;
        };
        let (build, layouts) = self.record();
        let worn: Vec<Tile> = self.editor.build.parts.iter().flat_map(|p| &p.tiles).filter(|t| bays::is_loose(t)).cloned().collect();
        self.bring_back(&worn, haul);
        self.bots.others[self.bots.on] = Some(Bot { build, layouts, kit: looks.0, paint: looks.1 });
        self.bots.on = i;
        self.layouts = next.layouts;
        // the whole bot is laid at once: every tile that is there at its own level is taken before any stands in for another
        let mut parts = next.build.parts;
        let all: Vec<(usize, Tile)> = parts.iter_mut().enumerate().flat_map(|(k, p)| std::mem::take(&mut p.tiles).into_iter().map(move |t| (k, t))).collect();
        let (kept, short) = bays::lay_all(all, haul, &mut self.opened);
        for (k, t) in kept {
            parts[k].tiles.push(t);
        }
        for (k, part) in parts.iter().enumerate() {
            let missing: Vec<Tile> = short.iter().filter(|s| s.0 == k).map(|s| s.1.clone()).collect();
            if !missing.is_empty() {
                let mut full = part.clone();
                full.tiles.extend(missing.iter().cloned());
                self.layouts.retain(|l| !l.part.same_as(part));
                self.layouts.push(Layout { part: full, short: missing.iter().map(|t| (t.coord.q, t.coord.r)).collect() });
            }
        }
        self.editor = Editor::new(Build { name: next.build.name, parts });
        (self.raise_asked, self.scrub) = (None, None);
        self.lifted.clear();
        self.edited();
        let missing: Vec<Tile> = short.into_iter().map(|s| s.1).collect();
        let name = self.bots.names[i].to_lowercase();
        self.say(match missing.len() {
            0 => format!("{name} is on the bench"),
            _ => format!("{name} is on the bench, without {}: you no longer have them", in_words(&missing).to_lowercase()),
        });
        true
    }

    /// A copy of the bot on the bench in the empty place `i`. The tiles are shared, so nothing is used up.
    pub fn copy_bot(&mut self, i: usize, looks: (String, String)) {
        let (build, layouts) = self.record();
        self.put_bot(i, Bot { build, layouts, kit: looks.0, paint: looks.1 }, "a copy of this bot");
    }

    /// `build` in the empty place `i`, laid from the collection when it is put on the bench.
    pub fn new_bot(&mut self, i: usize, build: Build, looks: (String, String)) {
        self.put_bot(i, Bot { build, layouts: Vec::new(), kit: looks.0, paint: looks.1 }, "a small bot, for the next tournament");
    }

    fn put_bot(&mut self, i: usize, bot: Bot, what: &str) {
        if let Some(why) = self.busy() {
            return self.say(why);
        }
        if i >= PLACES || self.bot(i).is_some() {
            return self.say("there is a bot there already");
        }
        self.bots.others[i] = Some(bot);
        self.bots.names[i] = format!("BOT {}", i + 1);
        self.say(format!("{} is {what}", self.bots.names[i].to_lowercase()));
    }

    /// Forget the bot in place `i` (not the one on the bench). Its tiles and parts stay yours.
    pub fn empty_bot(&mut self, i: usize) {
        if let Some(why) = self.busy() {
            return self.say(why);
        }
        if i != self.bots.on && self.bots.others.get_mut(i).and_then(Option::take).is_some() {
            self.say(format!("{} is taken apart: its parts and tiles are still yours", self.bots.names[i].to_lowercase()));
        }
    }

    /// Its size, and whether the league of `rarity` takes it.
    pub fn bot_size(&self, i: usize) -> Option<u32> {
        self.bot(i).map(displacement::of)
    }

    /// The first other bot that the league of `rarity` takes.
    pub fn bot_that_fits(&self, rarity: u8) -> Option<usize> {
        (0..PLACES).filter(|i| *i != self.bots.on).find(|i| self.bot(*i).is_some_and(|b| displacement::fits(b, rarity)))
    }

    /// Every tile in the collection: on the bench and in the haul.
    pub fn owned(&self, t: &LootTile, haul: &Haul) -> u32 {
        let parked = self.parent.as_ref().map_or(0, |(e, _)| times(&loose_of(&e.build, &ALL_SLOTS), t));
        times(&loose_of(&self.editor.build, &ALL_SLOTS), t) + parked + haul.count(t)
    }

    /// The other bots with this tile in them, and how many each has.
    pub fn used_by(&self, t: &LootTile) -> Vec<(usize, u32)> {
        let others = self.bots.others.iter().enumerate().filter_map(|(i, b)| Some((i, times(&loose_of(&b.as_ref()?.build, &ALL_SLOTS), t))));
        others.filter(|(_, n)| *n > 0).collect()
    }

    /// The tiles that the other bots have in them.
    pub(super) fn in_other_bots(&self) -> Vec<LootTile> {
        self.bots.others.iter().flatten().flat_map(|b| loose_of(&b.build, &ALL_SLOTS)).collect()
    }

    /// Another bot takes this one's place at the bench for good or for a while (the loaned one, or your own back).
    pub fn bench(&mut self, build: Build, on_loan: bool) {
        self.on_loan = on_loan;
        self.size = displacement::of(&build);
        self.editor = Editor::new(build);
    }

    /// What the other bots would be without if these tiles were given up out of the haul.
    pub fn losses(&self, give: &[(LootTile, u32)], haul: &Haul) -> Vec<Loss> {
        let mut out = Vec::new();
        for (t, n) in give {
            let owned = self.owned(t, haul);
            let left = owned.saturating_sub(*n);
            let short = |need: u32| need.saturating_sub(left) - need.saturating_sub(owned);
            let hit: Vec<(usize, u32)> = self.used_by(t).into_iter().map(|(i, need)| (i, short(need))).filter(|h| h.1 > 0).collect();
            if let Some(most) = hit.iter().map(|h| h.1).max() {
                out.push(Loss { tile: t.clone(), n: most, bots: hit.iter().map(|h| self.bots.names[h.0].clone()).collect() });
            }
        }
        out
    }

    /// The other bots that wear `part`.
    pub fn worn_by(&self, part: &Part) -> Vec<String> {
        let wears = |i: &usize| *i != self.bots.on && self.bot(*i).is_some_and(|b| b.parts.iter().any(|p| p.same_as(part)));
        (0..PLACES).filter(wears).map(|i| self.bots.names[i].clone()).collect()
    }

    /// `part` is sold: no bot remembers it.
    pub fn forget_part(&mut self, part: &Part) {
        self.layouts.retain(|l| !l.part.same_as(part));
        self.bots.raised.retain(|p| !p.same_as(part));
        for b in self.bots.others.iter_mut().flatten() {
            b.layouts.retain(|l| !l.part.same_as(part));
        }
    }

    pub(super) fn take_off_others(&mut self, part: &Part, plain: &Build) {
        for b in self.bots.others.iter_mut().flatten() {
            for p in b.build.parts.iter_mut().filter(|p| p.same_as(part)) {
                if let Some(mut bare) = plain.part(p.slot).cloned() {
                    bare.tiles.retain(|t| !bays::is_loose(t));
                    *p = bare;
                }
            }
        }
    }

    /// Whether any bot has had `part` on: the tiles it came with have been handed over.
    pub(super) fn has_been_worn(&self, part: &Part) -> bool {
        let others = self.bots.others.iter().flatten();
        others.flat_map(|b| b.build.parts.iter().chain(b.layouts.iter().map(|l| &l.part))).any(|p| p.same_as(part))
    }

    /// A tile on the bench went from `old` to `new` (a level or a rarity up). A bot that used that very tile has it as it is now.
    pub(super) fn follow(&mut self, old: &LootTile, new: &LootTile, haul: &Haul) {
        let owned = self.owned(old, haul);
        for b in self.bots.others.iter_mut().flatten() {
            if times(&loose_of(&b.build, &ALL_SLOTS), old) <= owned {
                continue;
            }
            let top = b.build.parts.iter_mut().flat_map(|p| p.tiles.iter_mut());
            let all = top.flat_map(|t| {
                if t.loadout.is_some() && bays::as_loot(t) != *old {
                    t.loadout.iter_mut().flat_map(|f| f.tiles.iter_mut()).collect::<Vec<_>>()
                } else {
                    vec![t]
                }
            });
            if let Some(t) = all.into_iter().find(|t| bays::is_loose(t) && bays::as_loot(t) == *old) {
                (t.rarity, t.level) = (new.rarity, new.level);
            }
        }
    }

    /// The tile on this hex of the bench was `old` before it was worked on.
    pub(super) fn follow_hex(&mut self, slot: pixbots_build::BodySlot, h: super::HexCoord, old: &LootTile, haul: &Haul) {
        let now = self.editor.build.part(slot).and_then(|p| p.tile_index_at(h).map(|i| bays::as_loot(&p.tiles[i])));
        if let Some(new) = now.filter(|n| n != old) {
            self.follow(old, &new, haul);
        }
    }

    /// Keep what was paid for on `part`, for every bot to choose.
    pub(super) fn note_raised(&mut self, part: &Part) {
        if part.grown.is_none() || self.on_loan {
            return;
        }
        let before = |a: &Part, b: &Part| a.same_as(b) && a.rarity <= b.rarity && b.hexes.starts_with(&a.hexes);
        if self.bots.raised.iter().any(|p| before(part, p)) {
            return;
        }
        self.bots.raised.retain(|p| !before(p, part));
        let mut bare = part.clone();
        bare.tiles.retain(|t| !bays::is_loose(t));
        self.bots.raised.push(bare);
    }

    /// Every size each raised part has had, the largest first.
    pub fn sizes(&self) -> Vec<Part> {
        self.bots.raised.iter().flat_map(|p| p.stages()).collect()
    }

    pub fn bots_saved(&self) -> SavedBots {
        let codes = |ps: &[Part]| ps.iter().map(share::encode_part).collect::<Vec<_>>();
        let one = |(place, b): (usize, &Option<Bot>)| {
            let name = self.bots.names[place].clone();
            match b {
                Some(b) => Some(SavedBot {
                    place,
                    name,
                    parts: codes(&b.build.parts),
                    layouts: b.layouts.iter().map(Layout::saved).collect(),
                    kit: b.kit.clone(),
                    paint: b.paint.clone(),
                }),
                None => (place == self.bots.on).then(|| SavedBot { place, name, ..Default::default() }),
            }
        };
        SavedBots { on: self.bots.on, bots: self.bots.others.iter().enumerate().filter_map(one).collect(), raised: codes(&self.bots.raised) }
    }

    /// Take the bots back from a save; `self` has the one on the bench. One that does not read is left out.
    pub fn load_bots(&mut self, saved: &SavedBots) {
        let parts = |codes: &[String]| codes.iter().map(|c| share::decode_part(c).ok()).collect::<Option<Vec<Part>>>();
        let mut bots = Bots { on: if saved.on < PLACES { saved.on } else { 0 }, ..Default::default() };
        for b in saved.bots.iter().filter(|b| b.place < PLACES) {
            let name = tidy_name(&b.name);
            if !name.is_empty() {
                bots.names[b.place] = name;
            }
            if b.place != bots.on {
                bots.others[b.place] = parts(&b.parts).filter(|p| !p.is_empty()).map(|parts| Bot {
                    build: Build { name: bots.names[b.place].clone(), parts },
                    layouts: b.layouts.iter().take(KEPT).filter_map(Layout::read).collect(),
                    kit: b.kit.clone(),
                    paint: b.paint.clone(),
                });
            }
        }
        bots.raised = saved.raised.iter().take(KEPT).filter_map(|c| share::decode_part(c).ok()).collect();
        self.bots = bots;
    }
}

#[cfg(test)]
mod tests {
    use super::super::GarageAction;
    use super::*;
    use pixbots_build::BodySlot;

    fn bot(name: &str) -> Build {
        pixbots_build::load_build(&format!("{}/../../config/builds/{name}.json", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    fn sorted(b: &Build) -> Build {
        let mut b = b.clone();
        b.name.clear();
        b.parts.iter_mut().for_each(|p| p.tiles.sort_by_key(|t| (t.coord.q, t.coord.r)));
        b
    }

    /// The collection, tile for tile.
    fn all(s: &Session, h: &Haul) -> Vec<(String, u8, u8)> {
        let mut v = loose_of(&s.editor.build, &ALL_SLOTS);
        v.extend(h.tiles.iter().flat_map(|(t, n)| std::iter::repeat_n(t.clone(), *n as usize)));
        let mut v: Vec<_> = v.into_iter().map(|t| (t.tile_type, t.rarity, t.level)).collect();
        v.sort();
        v
    }

    fn none() -> (String, String) {
        Default::default()
    }

    /// A mythic bot on the bench, the starter's parts in place 2, and a haul with the tiles the starter wants.
    fn two() -> (Session, Haul) {
        let mut h = Haul { scrap: 200_000, ..Default::default() };
        loose_of(&bot("starter"), &ALL_SLOTS).into_iter().for_each(|t| h.give(t));
        let mut s = Session::new(bot("mythic"));
        s.new_bot(1, bot("starter"), none());
        (s, h)
    }

    #[test]
    fn switching_there_and_back_gives_the_same_bots_and_the_same_tiles() {
        let (mut s, mut h) = two();
        let count = all(&s, &h);
        for turn in 0..4 {
            assert!(s.switch_bot(1, ("kit a".into(), "paint a".into()), &mut h));
            assert_eq!(sorted(&s.editor.build), sorted(&bot("starter")), "turn {turn}: {:?}", s.message);
            assert_eq!((all(&s, &h), s.bot_looks(0)), (count.clone(), Some(("kit a", "paint a"))));
            assert!(s.switch_bot(0, none(), &mut h));
            assert_eq!(sorted(&s.editor.build), sorted(&bot("mythic")), "turn {turn}: {:?}", s.message);
            assert_eq!(all(&s, &h), count);
        }
        assert!(!s.switch_bot(2, none(), &mut h) && !s.switch_bot(0, none(), &mut h) && !s.switch_bot(9, none(), &mut h));
        assert_eq!(all(&s, &h), count);
        s.empty_bot(0);
        assert!(s.bot(0).is_some(), "never the one on the bench");
        s.empty_bot(1);
        assert!(s.bot(1).is_none() && all(&s, &h) == count);
    }

    #[test]
    fn one_tile_sits_in_every_bot_and_a_copy_is_complete() {
        let (mut s, mut h) = (Session::new(bot("starter")), Haul::default());
        let count = all(&s, &h);
        s.copy_bot(1, none());
        s.copy_bot(2, none());
        for i in [1, 2, 0, 2] {
            assert!(s.switch_bot(i, none(), &mut h));
            assert_eq!((sorted(&s.editor.build), all(&s, &h), h.tile_total()), (sorted(&bot("starter")), count.clone(), 0));
            assert!(s.message.as_ref().unwrap().0.ends_with("on the bench"));
        }
    }

    #[test]
    fn a_tile_given_up_leaves_every_bot_that_lacks_it_is_named_and_comes_back_when_found_again() {
        let (mut s, mut h) = (Session::new(bot("starter")), Haul::default());
        s.copy_bot(1, none());
        let want = sorted(&s.editor.build);
        let t = s.editor.build.part(BodySlot::Torso).unwrap().tiles.iter().find(|t| bays::is_loose(t)).unwrap().clone();
        s.apply(GarageAction::Remove, Some((BodySlot::Torso, (t.coord.q, t.coord.r))), &mut h);
        let item = bays::as_loot(&t);
        let lost = s.losses(&[(item.clone(), 1)], &h);
        assert_eq!((lost.len(), lost[0].n, lost[0].bots.clone()), (1, 1, vec!["BOT 2".to_string()]));
        h.give(item.clone());
        assert!(s.losses(&[(item.clone(), 1)], &h).is_empty(), "a spare is nobody's loss");
        h.take(&item);
        h.take(&item);
        let count = all(&s, &h);
        assert!(s.switch_bot(1, none(), &mut h));
        assert!(s.message.as_ref().unwrap().0.contains(&t.tile_type.to_lowercase()), "{:?}", s.message);
        assert!(s.editor.build.part(BodySlot::Torso).unwrap().tile_index_at(t.coord).is_none());
        assert_eq!(all(&s, &h), count, "nothing out of nothing");
        // away, through a save, the tile found again, and back: the hex is filled
        s.switch_bot(0, none(), &mut h);
        let (saved, layouts) = (s.bots_saved(), s.layouts_saved());
        let text = serde_json::to_string(&saved).unwrap();
        let mut s = Session::new(s.editor.build.clone());
        s.load_layouts(&layouts);
        s.load_bots(&serde_json::from_str(&text).unwrap());
        assert_eq!(s.bots_saved(), saved);
        h.give(item);
        s.switch_bot(1, none(), &mut h);
        assert_eq!(sorted(&s.editor.build), want);
    }

    #[test]
    fn raising_a_shared_part_in_one_bot_leaves_the_other_as_it_was_and_it_may_take_the_raised_one_later() {
        let (mut s, mut h) = (Session::new(bot("starter")), Haul { scrap: 100_000, ..Default::default() });
        s.copy_bot(1, none());
        let (was, size) = (sorted(&bot("starter")), s.bot_size(1));
        for _ in 0..2 {
            s.apply(GarageAction::RaisePart, None, &mut h);
        }
        while s.editor.build.part(BodySlot::Torso).unwrap().to_lay() > 0 {
            let at = s.editor.build.part(BodySlot::Torso).unwrap().edge()[0];
            s.lay_hex((at.q, at.r));
        }
        let big = s.editor.build.part(BodySlot::Torso).unwrap().clone();
        assert!(s.bot_size(0) > size && s.bot_size(1) == size);
        let saved = s.bots_saved();
        s.load_bots(&saved);
        let scrap = h.scrap;
        assert!(s.switch_bot(1, none(), &mut h));
        assert_eq!((sorted(&s.editor.build), s.bot_size(1)), (was.clone(), size), "parts, hexes, tiles and size");
        // both sizes are on offer, free
        let sizes: Vec<(u8, usize)> = s.sizes().iter().map(|p| (p.rarity, p.hexes.len())).collect();
        let plain = was.parts.iter().find(|p| p.slot == BodySlot::Torso).unwrap();
        assert_eq!(sizes, [(big.rarity, big.hexes.len()), (plain.rarity, plain.hexes.len())]);
        let count = all(&s, &h);
        for (k, want) in [(0, &big), (1, plain), (0, &big)] {
            s.fit_size(s.sizes()[k].clone(), &mut h);
            let on = s.editor.build.part(BodySlot::Torso).unwrap();
            assert_eq!((on.rarity, &on.hexes), (want.rarity, &want.hexes), "{:?}", s.message);
            assert_eq!(all(&s, &h), count);
        }
        assert_eq!(h.scrap, scrap);
        s.switch_bot(0, none(), &mut h);
        assert_eq!(s.editor.build.part(BodySlot::Torso).unwrap().hexes, big.hexes);
    }

    #[test]
    fn a_tile_worked_on_in_one_bot_is_the_same_tile_in_the_others() {
        let (mut s, mut h) = (Session::new(bot("starter")), Haul { scrap: 100_000, ..Default::default() });
        s.copy_bot(1, none());
        let t = s.editor.build.part(BodySlot::LeftArm).unwrap().tiles.iter().find(|t| bays::is_loose(t) && t.tile_type == "Weapon Mount").unwrap().clone();
        let at = Some((BodySlot::LeftArm, (t.coord.q, t.coord.r)));
        for a in [GarageAction::Upgrade, GarageAction::Promote, GarageAction::Upgrade] {
            s.apply(a, at, &mut h);
        }
        let count = all(&s, &h);
        s.switch_bot(1, none(), &mut h);
        assert!(s.message.as_ref().unwrap().0.ends_with("on the bench"), "nothing is missing: {:?}", s.message);
        assert_eq!(all(&s, &h), count);
        let mounts = s.editor.build.parts.iter().flat_map(|p| &p.tiles).filter(|x| x.rarity == t.rarity + 1 && x.level == t.level + 2);
        assert_eq!(mounts.count(), 1);
    }

    #[test]
    fn a_part_that_comes_with_tiles_brings_them_once_whatever_bot_puts_it_on() {
        let (mut s, mut h) = (Session::new(bot("starter")), Haul::default());
        s.copy_bot(1, none());
        let mut gift = bot("mythic").part(BodySlot::Torso).unwrap().clone();
        gift.name = "A Shop Torso".into();
        s.refit_part(gift.clone(), &mut h);
        let count = all(&s, &h);
        s.switch_bot(1, none(), &mut h);
        s.refit_part(gift, &mut h);
        assert_eq!(s.editor.build.part(BodySlot::Torso).unwrap().name, "A Shop Torso");
        assert_eq!(all(&s, &h), count);
    }

    #[test]
    fn a_bot_on_loan_or_an_open_drone_never_reaches_a_place() {
        let (mut s, mut h) = two();
        s.on_loan = true;
        s.copy_bot(2, none());
        assert!(s.bot(2).is_none() && !s.switch_bot(1, none(), &mut h));
        assert_eq!(s.bots.on, 0);
    }

    #[test]
    fn thirty_tiles_four_in_use_by_two_bots_make_one_question_and_each_answer_does_what_it_says() {
        use super::super::sheet::Act;
        let make = || {
            let (mut s, mut h) = (Session::new(bot("starter")), Haul::default());
            s.copy_bot(1, none());
            s.copy_bot(2, none());
            // four different tiles of the bot go to the haul, where the others miss them, among 26 that nobody uses
            let mut kinds: Vec<LootTile> = Vec::new();
            for (slot, t) in s.editor.build.clone().parts.iter().flat_map(|p| p.tiles.iter().map(move |t| (p.slot, t))) {
                let item = bays::as_loot(t);
                if bays::is_loose(t) && t.rarity <= 2 && kinds.len() < 4 && !kinds.contains(&item) {
                    s.apply(GarageAction::Remove, Some((slot, (t.coord.q, t.coord.r))), &mut h);
                    kinds.push(item);
                }
            }
            assert_eq!(kinds.len(), 4, "{kinds:?}");
            (0..26).for_each(|_| h.give(LootTile::new("Anchor", 1)));
            (s, h)
        };
        let (mut s, mut h) = make();
        let used: u32 = s.losses(&h.tiles.clone(), &h).iter().map(|l| l.n).sum();
        s.apply(GarageAction::SellUpTo(2), None, &mut h);
        let asked = s.ask.clone().expect("it asks");
        assert_eq!((asked.losses.len(), h.tile_total(), h.scrap), (4, 30, 0), "once, and nothing is gone yet");
        assert!(asked.losses.iter().all(|l| l.bots == ["BOT 2", "BOT 3"]));
        s.answer(Act::Cancel, &mut h);
        assert_eq!((h.tile_total(), h.scrap, s.ask.is_none()), (30, 0, true));
        s.apply(GarageAction::SellUpTo(2), None, &mut h);
        s.answer(Act::Rest, &mut h);
        assert_eq!((h.tile_total(), h.scrap > 0), (used, true), "what the others use is kept");
        let (mut s, mut h) = make();
        s.apply(GarageAction::SellUpTo(2), None, &mut h);
        s.answer(Act::All, &mut h);
        assert_eq!(h.tile_total(), 0);
        // nobody misses it: no question
        h.give(LootTile::new("Anchor", 1));
        s.apply(GarageAction::SellUpTo(2), None, &mut h);
        assert!(s.ask.is_none() && h.tile_total() == 0);
    }
}
