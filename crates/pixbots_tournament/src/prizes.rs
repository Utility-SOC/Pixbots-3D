//! The prizes by final place (the user's table, `docs/CHAMPIONSHIPS.md`).
//!
//! 1st: the champion kit of the tournament. 2nd to 4th: a fully built, a partly filled and an empty backpack. 5th and 6th: a kitted and a less kitted arm; 7th and 8th a
//! leg; 9th and 10th a head; 11th to 13th an empty arm, leg and head. Below that, hex tiles only. **Everyone gets the tournament sponsor's signature tile**, except
//! whoever lost every match they were in, who gets nothing. A component's fill is how many hexes (tiles) come with it: *empty* none, *partial* the least that makes
//! it work, *full* well built and blinged for its rarity; "less kitted" is a partial fill. The component's rarity is the league's.

use crate::schedule::{signature_tile, TournamentInfo};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Backpack,
    Arm,
    Leg,
    Head,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fill {
    Full,
    Partial,
    Empty,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prize {
    /// The champion kit of this tournament: its sponsor's brand at the league's rarity (cosmetic only).
    ChampionKit {
        sponsor: &'static str,
        rarity: u8,
    },
    Component {
        slot: Slot,
        fill: Fill,
        rarity: u8,
    },
    /// No component: tiles only.
    TilesOnly,
    /// Lost every match: nothing at all.
    Nothing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TileAward {
    pub rarity: u8,
    pub count: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Award {
    pub place: usize,
    pub prize: Prize,
    /// The tournament sponsor's signature tile, at the league's rarity (None for whoever lost every match).
    pub signature: Option<(&'static str, u8)>,
    /// Hex tiles: Places 1 to 13 get `TILES_TOP`, the rest `TILES_REST`, of the rarity their bracket earned.
    pub tiles: Option<TileAward>,
}

/// Tiles that come with a place (a tuning number: "everyone else gets hex tiles").
pub const TILES_TOP: u8 = 2;
pub const TILES_REST: u8 = 3;

/// The prize for final `place` (1 is the champion). `won_below`: the competitor won a match in the losers' or the loser-loser bracket (their tiles are one rarity
/// above the league's, Mythic at most). `lost_every_match`: they get nothing.
pub fn award_for(info: &TournamentInfo, place: usize, won_below: bool, lost_every_match: bool) -> Award {
    if lost_every_match {
        return Award { place, prize: Prize::Nothing, signature: None, tiles: None };
    }
    let rarity = info.rarity;
    let c = |slot, fill| Prize::Component { slot, fill, rarity };
    let prize = match place {
        1 => Prize::ChampionKit { sponsor: info.sponsor, rarity },
        2 => c(Slot::Backpack, Fill::Full),
        3 => c(Slot::Backpack, Fill::Partial),
        4 => c(Slot::Backpack, Fill::Empty),
        5 => c(Slot::Arm, Fill::Full),
        6 => c(Slot::Arm, Fill::Partial),
        7 => c(Slot::Leg, Fill::Full),
        8 => c(Slot::Leg, Fill::Partial),
        9 => c(Slot::Head, Fill::Full),
        10 => c(Slot::Head, Fill::Partial),
        11 => c(Slot::Arm, Fill::Empty),
        12 => c(Slot::Leg, Fill::Empty),
        13 => c(Slot::Head, Fill::Empty),
        _ => Prize::TilesOnly,
    };
    let tile_rarity = if won_below { (rarity + 1).min(4) } else { rarity };
    Award {
        place,
        prize,
        signature: Some((signature_tile(info.sponsor), rarity)),
        tiles: Some(TileAward { rarity: tile_rarity, count: if place <= 13 { TILES_TOP } else { TILES_REST } }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schedule::info;

    #[test]
    fn the_prize_table_by_place_is_the_users() {
        let i = info(3); // Rare, sponsored by Shadow
        let p = |n| award_for(&i, n, false, false).prize;
        assert_eq!(p(1), Prize::ChampionKit { sponsor: "shadow", rarity: 2 });
        assert_eq!(p(2), Prize::Component { slot: Slot::Backpack, fill: Fill::Full, rarity: 2 });
        assert_eq!(p(3), Prize::Component { slot: Slot::Backpack, fill: Fill::Partial, rarity: 2 });
        assert_eq!(p(4), Prize::Component { slot: Slot::Backpack, fill: Fill::Empty, rarity: 2 });
        assert_eq!(
            (p(5), p(6)),
            (Prize::Component { slot: Slot::Arm, fill: Fill::Full, rarity: 2 }, Prize::Component { slot: Slot::Arm, fill: Fill::Partial, rarity: 2 })
        );
        assert_eq!(
            (p(7), p(8)),
            (Prize::Component { slot: Slot::Leg, fill: Fill::Full, rarity: 2 }, Prize::Component { slot: Slot::Leg, fill: Fill::Partial, rarity: 2 })
        );
        assert_eq!(
            (p(9), p(10)),
            (Prize::Component { slot: Slot::Head, fill: Fill::Full, rarity: 2 }, Prize::Component { slot: Slot::Head, fill: Fill::Partial, rarity: 2 })
        );
        assert_eq!(
            (p(11), p(12), p(13)),
            (
                Prize::Component { slot: Slot::Arm, fill: Fill::Empty, rarity: 2 },
                Prize::Component { slot: Slot::Leg, fill: Fill::Empty, rarity: 2 },
                Prize::Component { slot: Slot::Head, fill: Fill::Empty, rarity: 2 }
            )
        );
        assert_eq!((p(14), p(27)), (Prize::TilesOnly, Prize::TilesOnly), "below 13th no components, only the tiles");
    }

    #[test]
    fn everybody_gets_the_sponsors_signature_tile_and_whoever_lost_every_match_gets_nothing() {
        let i = info(8); // the Grand Championship, Heartwood
        for place in [1usize, 5, 13, 14, 28] {
            let a = award_for(&i, place, false, false);
            assert_eq!(a.signature, Some(("Heartwood Beacon", 4)), "place {place}");
            assert!(a.tiles.is_some());
        }
        let none = award_for(&i, 28, false, true);
        assert_eq!((none.prize, none.signature, none.tiles), (Prize::Nothing, None, None));
        // even a first place that somehow lost every match gets nothing (it cannot happen: the champion won)
        assert_eq!(award_for(&i, 1, false, true).prize, Prize::Nothing);
    }

    #[test]
    fn tiles_are_one_rarity_up_for_the_losers_brackets_and_the_leagues_own_otherwise_never_above_mythic() {
        let common = info(1);
        assert_eq!(award_for(&common, 20, false, false).tiles.unwrap().rarity, 0, "a Common tourney pays a Common tile");
        assert_eq!(award_for(&common, 20, true, false).tiles.unwrap().rarity, 1, "from the losers' bracket, an Uncommon one");
        assert_eq!(award_for(&info(5), 20, true, false).tiles.unwrap().rarity, 4, "capped at Mythic");
        assert_eq!(award_for(&common, 20, false, false).tiles.unwrap().count, TILES_REST);
        assert_eq!(award_for(&common, 5, false, false).tiles.unwrap().count, TILES_TOP);
    }

    #[test]
    fn a_whole_tournament_pays_every_place_but_the_one_who_lost_everything() {
        use crate::bracket::Tournament;
        use crate::roster::roster_for;
        let i = info(4);
        let mut t = Tournament::new(i, &roster_for(false), 0.5, None, 21);
        t.run_all(false);
        let places = t.placements();
        let mut nothing = 0;
        for (n, idx) in places.iter().enumerate() {
            let e = &t.entries[*idx];
            let a = award_for(&i, n + 1, e.wins_below > 0, e.lost_every_match());
            if a.prize == Prize::Nothing {
                nothing += 1;
                assert!(e.lost_every_match());
            } else {
                assert!(a.signature.is_some());
            }
        }
        assert!(nothing >= 1, "somebody lost every match they played (the player here, who loses them all)");
    }
}
