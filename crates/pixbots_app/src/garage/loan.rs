//! Playing a tournament on a loaned bot: the player builds it out with copies of their own bot's tiles, and when it goes back every tile of the loan
//! goes with it. Nothing is made by it and nothing is lost.

use super::bays::{take_like, Opened};
use super::{loose_of, LootTile, ALL_SLOTS};
use pixbots_build::Build;
use pixbots_sim::Haul;

/// What a loan put in the player's hands that is not theirs.
#[derive(Clone, Debug, PartialEq)]
pub struct Loan {
    /// The player's own bot, kept aside.
    pub own: Build,
    tiles: Vec<LootTile>,
    opened: Opened,
}

/// Every tile that can be taken off the bot, with those inside its Drone Bays.
fn loose(b: &Build) -> Vec<LootTile> {
    let mut v = loose_of(b, &ALL_SLOTS);
    v.retain(|t| !pixbots_sim::loot::is_plumbing(&t.tile_type) && t.tile_type != "Core Reactor");
    v
}

impl Loan {
    /// `own` is put aside for `spares`: copies of its tiles go to the haul, and what the spares come with is noted down as not the player's.
    pub fn start(own: Build, spares: &Build, haul: &mut Haul, opened: &mut Opened) -> Loan {
        let mut tiles = loose(&own);
        tiles.iter().for_each(|t| haul.give(t.clone()));
        tiles.extend(loose(spares));
        let was = std::mem::replace(opened, Opened([u32::MAX / 2; 5])); // (no bay brings a mount of its own while on loan)
        Loan { own, tiles, opened: was }
    }

    /// The loaned bot, as it was built out to `worn`, goes back. A loaned tile that was sold meanwhile is paid back in scrap.
    pub fn end(self, worn: &Build, haul: &mut Haul, opened: &mut Opened) -> Build {
        loose(worn).into_iter().for_each(|t| haul.give(t));
        let missing: Vec<LootTile> = self.tiles.into_iter().filter(|t| !haul.take(t)).collect();
        for t in missing {
            if take_like(haul, &t).is_none() {
                haul.scrap = haul.scrap.saturating_sub(pixbots_sim::scrap_value(t.rarity));
            }
        }
        *opened = self.opened;
        self.own
    }
}

#[cfg(test)]
mod tests {
    use super::super::{GarageAction, Session};
    use super::*;

    fn starter() -> Build {
        pixbots_build::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap()
    }

    fn sorted(h: &Haul) -> Vec<(String, u8, u8, u32)> {
        let mut v: Vec<_> = h.tiles.iter().filter(|t| t.1 > 0).map(|(t, n)| (t.tile_type.clone(), t.rarity, t.level, *n)).collect();
        v.sort();
        v
    }

    #[test]
    fn after_a_tournament_on_spares_the_haul_is_what_it_was_whatever_was_built_on_them() {
        for (league, seed) in [(0, 1), (1, 7), (2, 25), (4, 99)] {
            let mut haul = Haul { scrap: 1000, ..Default::default() };
            haul.give(LootTile::leveled("Amplifier", 2, 3));
            haul.give(LootTile::new("Drone Bay", 1));
            let (before, scrap, mut opened) = (sorted(&haul), haul.scrap, Opened([0, 1, 0, 0, 0]));
            let spares = pixbots_build::displacement::spares(league, seed);
            let loan = Loan::start(starter(), &spares, &mut haul, &mut opened);
            let mut s = Session::new(spares);
            s.opened = opened;
            if seed != 1 {
                s.apply(GarageAction::AutoFillAll, None, &mut haul);
            }
            let own = loan.end(&s.editor.build, &mut haul, &mut s.opened);
            assert_eq!((sorted(&haul), haul.scrap, s.opened), (before, scrap, Opened([0, 1, 0, 0, 0])), "league {league}");
            assert!(own == starter(), "the player's own bot comes back untouched");
        }
    }

    #[test]
    fn a_loaned_tile_that_was_sold_is_paid_back() {
        let (mut haul, mut opened) = (Haul { scrap: 5000, ..Default::default() }, Opened::default());
        let spares = pixbots_build::displacement::spares(0, 3);
        let loan = Loan::start(starter(), &spares, &mut haul, &mut opened);
        let t = haul.tiles[0].0.clone();
        let paid = haul.sell_one(&t).unwrap();
        assert!(paid > 0 && haul.scrap == 5000 + paid);
        // (the spares were stripped of theirs, so that none can stand in for it)
        loan.end(&Build { name: String::new(), parts: Vec::new() }, &mut haul, &mut opened);
        assert!(haul.scrap <= 5000, "{}", haul.scrap);
        assert!(haul.tiles.iter().all(|t| t.1 == 0));
    }
}
