//! The one maker's own tile a run begins with (the owner, 2026-12-31): it is on the first bot of a new run, and in a run from before there were any the
//! tile it was given at the start becomes it, once. What such a tile does better is in its own system (`pixbots_build::cloak`).

use crate::{newgame::MAKERS, App};
use pixbots_build::Build;
use pixbots_sim::loot::{makers_name, LEGENDARY};
use pixbots_sim::Haul;

/// Whether this maker has a better tile of its own (so far).
pub fn has_own(maker: usize) -> bool {
    MAKERS.get(maker).is_some_and(|m| makers_name(m.tile).is_some())
}

/// Turn one of the maker's tiles, Legendary or raised since, into the maker's own: on the bot first, else in the haul. Its name, or None: there is none left.
pub fn mark_one(b: &mut Build, haul: &mut Haul, maker: usize) -> Option<&'static str> {
    let kind = MAKERS.get(maker)?.tile;
    let name = makers_name(kind)?;
    let on_bot = b.parts.iter_mut().flat_map(|p| &mut p.tiles).filter(|t| t.tile_type == kind && !t.is_fixed && t.rarity >= LEGENDARY);
    if let Some(t) = on_bot.min_by_key(|t| (t.rarity, std::cmp::Reverse(t.level))) {
        t.makers = true;
        return Some(name);
    }
    let in_haul = haul.tiles.iter().map(|(t, _)| t).filter(|t| t.tile_type == kind && t.rarity >= LEGENDARY);
    let t = in_haul.min_by_key(|t| (t.rarity, std::cmp::Reverse(t.level))).cloned()?;
    haul.take(&t);
    haul.give(t.makers(true));
    Some(name)
}

impl App {
    /// A run from before makers had tiles of their own: the one it was given becomes it.
    pub(crate) fn give_makers_own(&mut self, maker: Option<usize>) {
        let (Some(maker), Some(s)) = (maker.filter(|m| has_own(*m)), self.session.as_mut()) else { return };
        match mark_one(&mut s.editor.build, self.world.haul_mut(), maker) {
            Some(name) => {
                println!("[makers] this run's own tile is now a {name}");
                self.hud.toasts.push((format!("YOUR {} IS A {} NOW: ITS MAKER'S OWN", MAKERS[maker].tile.to_uppercase(), name.to_uppercase()), 3, 0.0));
            }
            None => println!("[makers] no {} of this run's is left to become its maker's own", MAKERS[maker].tile),
        }
        self.refresh_player_build();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::garage::{GarageAction, Session};
    use crate::{newgame, runsave};
    use pixbots_sim::LootTile;

    const SHADOW: usize = 2;
    const KIND: &str = "Cloak Generator";

    fn first() -> Build {
        let base = pixbots_build::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap();
        let (b, seated) = newgame::first_bot(&base, 0, SHADOW);
        assert!(seated);
        b
    }

    fn own(b: &Build) -> usize {
        b.parts.iter().flat_map(|p| &p.tiles).filter(|t| t.makers).count()
    }

    #[test]
    fn one_tile_becomes_the_makers_own_on_the_bot_first_then_in_the_haul_and_never_from_nothing() {
        let (mut b, mut haul) = (first(), Haul::default());
        haul.give(LootTile::new(KIND, 3));
        haul.give(LootTile::new(KIND, 1));
        assert_eq!(mark_one(&mut b, &mut haul, SHADOW), Some("Shadow Cloak"));
        assert_eq!((own(&b), haul.tiles.iter().filter(|t| t.0.makers).count(), haul.tile_total()), (1, 0, 2));
        let mut none = Build { name: String::new(), parts: Vec::new() };
        assert!(mark_one(&mut none, &mut haul, SHADOW).is_some());
        assert_eq!((haul.count(&LootTile::new(KIND, 3).makers(true)), haul.tile_total()), (1, 2), "one, in place of the ordinary one");
        haul.tiles.retain(|t| t.0.rarity < 3);
        assert_eq!(mark_one(&mut none, &mut haul, SHADOW), None);
        assert_eq!(haul.tile_total(), 1);
        assert!(has_own(SHADOW) && !has_own(0), "the other makers' come later");
    }

    /// It is lifted, laid, raised, filled in, saved and read back, and stays the one it is; it is not sold.
    #[test]
    fn the_makers_own_tile_stays_what_it_is_wherever_it_goes() {
        let (mut b, mut haul) = (first(), Haul { scrap: 1_000_000, ..Default::default() });
        mark_one(&mut b, &mut haul, SHADOW);
        let (slot, at) = b.parts.iter().find_map(|p| Some((p.slot, p.tiles.iter().find(|t| t.makers)?.coord))).unwrap();
        let target = Some((slot, (at.q, at.r)));
        let mut s = Session::new(b);
        s.apply(GarageAction::Upgrade, target, &mut haul);
        s.apply(GarageAction::Promote, target, &mut haul);
        s.apply(GarageAction::Remove, target, &mut haul);
        let t = LootTile::leveled(KIND, 4, 2).makers(true);
        assert_eq!((own(&s.editor.build), haul.count(&t), t.name()), (0, 1, "Shadow Cloak"));
        haul.give(LootTile::leveled(KIND, 4, 2));
        // the stash is saved and read back
        let (tiles, parts, scrap) = runsave::from_haul(&haul);
        let r =
            runsave::RunSave { tiles, parts, scrap, upgraded: runsave::upgraded_of(&haul), makers_own: runsave::makers_own_of(&haul), ..Default::default() };
        let r: runsave::RunSave = serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
        let mut haul = runsave::to_haul(&r);
        assert_eq!((haul.count(&t), haul.count(&LootTile::leveled(KIND, 4, 2))), (1, 1), "beside an ordinary one of the same kind, rarity and level");
        // selling everything leaves it
        s.apply(GarageAction::SellUpTo(4), None, &mut haul);
        s.inv_sel = 0;
        s.apply(GarageAction::SellOne, None, &mut haul);
        assert_eq!((haul.tile_total(), haul.count(&t)), (1, 1), "{:?}", s.message);
        // and it goes back on as itself
        s.apply(GarageAction::Place, target, &mut haul);
        assert_eq!((own(&s.editor.build), haul.tile_total()), (1, 0), "{:?}", s.message);
        s.apply(GarageAction::AutoFillAll, None, &mut haul);
        assert_eq!(own(&s.editor.build) as u32 + haul.count(&t), 1, "filling in neither loses nor doubles it");
    }
}
