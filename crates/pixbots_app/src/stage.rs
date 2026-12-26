//! Stages: every map the player plays on is a composed one, never the bare void, and everything is in the game shop.
//!
//! A stage is a terrain family together with how the shop dresses it: the table's **surface** (the mat, felt, dust, dungeon, gothic, sci-fi or city board)
//! and the **shop room** round it (the open table with its walls and shelving, the same with a cardboard game-board rail, or the table pushed into a corner).
//! The sim only knows the terrain family; the surface and the room are the look the app draws. Anything not asked for on the command line comes from the stage,
//! so a bare launch is the shop table, and `--terrain city` is the city board *in the shop*.
//!
//! The farm, crypt and skyline rooms are **specialist tournament tables**: kept, not part of ordinary play. `--tournament` (or a tournament mode later) puts a
//! stage in its specialist room, if it has one; `--room` picks any room outright.

use crate::scenery::{Room, Theme};
use pixbots_sim::recipes::Family;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stage {
    pub name: &'static str,
    pub family: Family,
    /// The table's surface.
    pub theme: Theme,
    /// The shop room round it (always one of the shop's: open, railed, or corner).
    pub room: Room,
    /// The specialist room it is played in at a tournament (the same as `room` when it has none).
    pub tournament: Room,
}

/// The stage of a terrain family.
pub fn of(family: Family) -> Stage {
    let (name, theme, room, tournament) = match family {
        Family::Mat => ("The Shop Table", Theme::Mat, Room::Shop, Room::Shop),
        Family::Industrial => ("The Workbench", Theme::Mat, Room::Rails, Room::Rails),
        Family::Hyper => ("The Hobby Case", Theme::Scifi, Room::Shop, Room::Shop),
        Family::Farmland => ("The Farm Board", Theme::Felt, Room::Rails, Room::Farm),
        Family::Wetland => ("The Fen Board", Theme::Felt, Room::Rails, Room::Farm),
        Family::Forest => ("The Greenwood Board", Theme::Felt, Room::Rails, Room::Farm),
        Family::Desert => ("The Sand Tray", Theme::Dust, Room::Corner, Room::Corner),
        Family::Canyon => ("The Canyon Tray", Theme::Dust, Room::Corner, Room::Corner),
        Family::Fort => ("The Fort Table", Theme::Dust, Room::Rails, Room::Rails),
        Family::Aftermath => ("The Aftermath Tray", Theme::Dust, Room::Corner, Room::Corner),
        Family::Gothic => ("The Gothic Board", Theme::Gothic, Room::Rails, Room::Crypt),
        Family::Wizard => ("The Wizard's Table", Theme::Gothic, Room::Rails, Room::Crypt),
        Family::Cavern => ("The Dungeon Board", Theme::Dungeon, Room::Corner, Room::Crypt),
        Family::City => ("The City Board", Theme::City, Room::Rails, Room::Skyline),
        Family::Megacity => ("The Megacity Board", Theme::City, Room::Rails, Room::Skyline),
        Family::Crash => ("The Crash Site", Theme::Dust, Room::Corner, Room::Skyline),
        Family::Coast => ("The Beach Diorama", Theme::Dust, Room::Shop, Room::Corner),
        Family::Arena => ("The Mythic Arena", Theme::Scifi, Room::Arena, Room::Arena),
    };
    let mut st = Stage { name, family, theme, room, tournament };
    // the table's look as data (`config/tables/stages.json` looks, edited in the modtools' Tables & ads tab) wins over the choice above
    if let Some(l) = pixbots_build::tables::stages().look(family) {
        if let Some(r) = l.room.as_deref().and_then(Room::parse) {
            st.room = r;
        }
        if let Some(r) = l.tournament_room.as_deref().and_then(Room::parse) {
            st.tournament = r;
        }
        if let Some(t) = l.surface.as_deref().and_then(Theme::parse) {
            st.theme = t;
        }
    }
    st
}

#[cfg(test)]
/// Every stage, one per family, in the order of `Family::ALL`.
pub fn all() -> Vec<Stage> {
    Family::ALL.into_iter().map(of).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_room_and_surface_the_data_may_name_is_one_the_game_draws() {
        for r in pixbots_build::tables::ROOMS {
            assert!(Room::parse(r).is_some(), "room {r}");
        }
        for t in pixbots_build::tables::SURFACES {
            assert!(Theme::parse(t).is_some(), "surface {t}");
        }
        // the data reproduces the game's own looks, so nothing changed when they moved into it
        assert_eq!(of(Family::City).tournament, Room::Skyline);
        assert_eq!(of(Family::Farmland).tournament, Room::Farm);
        assert_eq!(of(Family::Gothic).tournament, Room::Crypt);
        assert_eq!(of(Family::Mat).room, Room::Shop);
    }

    fn shop(r: Room) -> bool {
        matches!(r, Room::Shop | Room::Rails | Room::Corner)
    }

    #[test]
    fn every_family_has_a_stage_and_ordinary_play_is_in_the_shop_except_where_a_table_says_otherwise() {
        let all = all();
        assert_eq!(all.len(), Family::ALL.len());
        // the rooms are data now (stages.json looks): the farm table plays outdoors by choice (the user, 2026-11-26); nothing plays in the void
        assert!(all.iter().all(|s| s.room != Room::None), "no ordinary stage is the void");
        // (and the Mythic arena, which is never ordinary play: only the Mythic league's tournaments are fought there)
        assert!(
            all.iter().filter(|s| !shop(s.room)).all(|s| matches!(s.family, Family::Farmland | Family::Arena)),
            "only the farm table and the arena leave the shop: {:?}",
            all.iter().filter(|s| !shop(s.room)).map(|s| s.name).collect::<Vec<_>>()
        );
        let mut names: Vec<&str> = all.iter().map(|s| s.name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), all.len(), "each stage has its own name");
    }

    #[test]
    fn the_specialist_rooms_are_kept_as_tournament_tables() {
        let all = all();
        for room in [Room::Farm, Room::Crypt, Room::Skyline] {
            assert!(all.iter().any(|s| s.tournament == room), "{room:?} is somebody's tournament table");
        }
        assert!(all.iter().all(|s| s.tournament != Room::None));
    }

    #[test]
    fn the_default_stage_is_the_shop_table_with_its_walls() {
        let s = of(Family::Mat);
        assert_eq!((s.theme, s.room), (Theme::Mat, Room::Shop));
    }
}
