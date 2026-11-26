//! The named competitors: the characters of the cinematic roster (`docs/CAST.md`). Everyone is in every tournament except the Grand Championship's own five
//! (Dan, Evan, Hrothgar, Frank, Joe), who appear only in the Grand Championship, where everyone is in. `skill` is a relative strength in 0 to 1 used to
//! decide the matches the player is not in: Arthur buys the best of everything and is always maxed out for the league (1.0); the Grand five's bots are a
//! little h4x (the highest of the rest).

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Competitor {
    pub id: &'static str,
    pub name: &'static str,
    pub skill: f32,
    pub grand_only: bool,
}

const fn c(id: &'static str, name: &'static str, skill: f32, grand_only: bool) -> Competitor {
    Competitor { id, name, skill, grand_only }
}

pub const PLAYER_ID: &str = "player";
pub const ARTHUR: &str = "arthur";

/// The built-in competitors (`config/tables/characters.json` replaces them: `set`).
pub const DEFAULT: [Competitor; 27] = [
    c("arthur", "Arthur", 1.0, false),
    c("leo", "Leo", 0.62, false),
    c("luna", "Luna", 0.62, false),
    c("declan", "Declan", 0.55, false),
    c("vance", "Vance", 0.7, false),
    c("zane", "Zane", 0.5, false),
    c("chloe", "Chloe", 0.58, false),
    c("sammy", "Sammy", 0.3, false),
    c("beatrice", "Beatrice", 0.66, false),
    c("grog", "Grog", 0.6, false),
    c("rudy", "Rudy", 0.52, false),
    c("professor_p", "Professor P.", 0.64, false),
    c("maya", "Maya", 0.72, false),
    c("jin", "Jin", 0.45, false),
    c("rex", "Rex", 0.6, false),
    c("silas", "Silas", 0.4, false),
    c("cosplayer", "Cosplayer", 0.25, false),
    c("coach", "Coach", 0.48, false),
    c("hall_monitor", "Hall Monitor", 0.35, false),
    c("band_kid", "Band Kid", 0.3, false),
    c("influencer", "Influencer", 0.28, false),
    c("tiny_kid", "Tiny Kid", 0.42, false),
    c("dan", "Dan", 0.9, true),
    c("evan", "Evan", 0.9, true),
    c("hrothgar", "Hrothgar", 0.92, true),
    c("frank", "Frank", 0.88, true),
    c("joe", "Joe", 0.9, true),
];

static ROSTER: std::sync::OnceLock<Vec<Competitor>> = std::sync::OnceLock::new();

/// Replace the roster (before anything asks for it: the first call wins). Returns whether it took.
pub fn set(v: Vec<Competitor>) -> bool {
    ROSTER.set(v).is_ok()
}

/// The roster in use: the table's if `set` was called, else the built-in one.
pub fn all() -> &'static [Competitor] {
    ROSTER.get().map_or(&DEFAULT[..], |v| v.as_slice())
}

/// A competitor from owned strings (the table's): the strings are kept for the life of the program.
pub fn leak(id: &str, name: &str, skill: f32, grand_only: bool) -> Competitor {
    Competitor { id: Box::leak(id.to_string().into_boxed_str()), name: Box::leak(name.to_string().into_boxed_str()), skill, grand_only }
}

/// The competitors of a tournament (not the player): everyone but the Grand five, or everyone in the Grand Championship.
pub fn roster_for(grand: bool) -> Vec<Competitor> {
    all().iter().copied().filter(|c| grand || !c.grand_only).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_grand_five_appear_only_in_the_grand_championship_and_arthur_is_always_the_strongest_of_the_rest() {
        let normal = roster_for(false);
        let grand = roster_for(true);
        assert_eq!((normal.len(), grand.len()), (22, 27), "22 characters, and the Grand five on top of them in the Grand Championship");
        for id in ["dan", "evan", "hrothgar", "frank", "joe"] {
            assert!(!normal.iter().any(|c| c.id == id), "{id} is only in the Grand Championship");
            assert!(grand.iter().any(|c| c.id == id), "{id} competes in the Grand Championship");
        }
        for r in [&normal, &grand] {
            let arthur = r.iter().find(|c| c.id == ARTHUR).unwrap();
            assert!(r.iter().all(|c| c.skill <= arthur.skill), "he buys all the best: maxed out");
        }
        let mut ids: Vec<&str> = all().iter().map(|c| c.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 27, "no id twice");
    }
}
