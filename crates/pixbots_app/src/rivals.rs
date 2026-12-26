//! Rivals who remember (the user, 2026-11-26: "Arthur saying he has never lost, after I beat him three times doesn't make sense"). Every
//! tournament match against a named character is written to `<data>/rivals.json` (met, your wins, their wins, who won last), and what they say
//! before the next match comes from `config/tables/rival_lines.json` by how it has gone between you: a first meeting, after you won last time,
//! after they did, a series you dominate, one they dominate. Each meeting takes the next pair of lines, so a rematch says something new.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

pub const FILE: &str = "rivals.json";
const EMBEDDED_LINES: &str = include_str!("../../../config/tables/rival_lines.json");

/// Your record against one character.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Record {
    pub met: u32,
    /// Matches you won against them, and they against you.
    pub won: u32,
    pub lost: u32,
    /// Whether you won the last one.
    pub last_won: Option<bool>,
}

impl Record {
    pub fn add(&mut self, you_won: bool) {
        self.met += 1;
        if you_won {
            self.won += 1;
        } else {
            self.lost += 1;
        }
        self.last_won = Some(you_won);
    }

    /// How it has gone between you, as the line table names it.
    pub fn mood(&self) -> &'static str {
        if self.met == 0 {
            "first"
        } else if self.won >= 3 && self.won >= 2 * self.lost + 1 {
            "you_dominate"
        } else if self.lost >= 3 && self.lost >= 2 * self.won + 1 {
            "they_dominate"
        } else if self.last_won == Some(true) {
            "you_won_last"
        } else {
            "they_won_last"
        }
    }
}

/// Everyone's records, by character id.
pub type Records = BTreeMap<String, Record>;

pub fn load(dir: &Path) -> Records {
    std::fs::read_to_string(dir.join(FILE)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub fn save(dir: &Path, r: &Records) {
    let _ = std::fs::create_dir_all(dir);
    if let Ok(t) = serde_json::to_string_pretty(r) {
        let _ = std::fs::write(dir.join(FILE), t);
    }
}

/// A match against `id` ended: write it down.
pub fn record_match(dir: &Path, id: &str, you_won: bool) -> Record {
    let mut all = load(dir);
    let r = all.entry(id.to_string()).or_default();
    r.add(you_won);
    let out = *r;
    save(dir, &all);
    out
}

/// The line table (through the mod overlay, else the built-in one).
fn table() -> serde_json::Value {
    pixbots_build::modfs::read_to_string("config/tables/rival_lines.json")
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_else(|| serde_json::from_str(EMBEDDED_LINES).unwrap_or_default())
}

/// What `id` (of `role`, called `name`) says before a match, given your record with them.
pub fn lines(id: &str, role: &str, name: &str, rec: &Record) -> Vec<String> {
    lines_from(&table(), id, role, name, rec)
}

fn lines_from(t: &serde_json::Value, id: &str, role: &str, name: &str, rec: &Record) -> Vec<String> {
    let mood = rec.mood();
    // their own block, else their role's, else anyone's; within it this mood, else a first meeting
    let pick = [id, role, "_any"]
        .iter()
        .find_map(|k| t.get(*k).and_then(|b| b.get(mood).or_else(|| b.get("first"))).and_then(|m| m.as_array()).filter(|a| !a.is_empty()));
    let Some(pairs) = pick else { return vec![format!("I am {name}. Good luck.")] };
    // each meeting takes the next pair, so a rematch says something new
    let pair = &pairs[rec.met as usize % pairs.len()];
    let fill = |s: &str| {
        s.replace("{name}", name).replace("{wins}", &rec.won.to_string()).replace("{losses}", &rec.lost.to_string()).replace("{met}", &rec.met.to_string())
    };
    pair.as_array().map(|a| a.iter().filter_map(|l| l.as_str()).map(fill).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(won: u32, lost: u32, last: Option<bool>) -> Record {
        Record { met: won + lost, won, lost, last_won: last }
    }

    #[test]
    fn arthur_stops_saying_he_has_never_lost_once_you_have_beaten_him() {
        let t: serde_json::Value = serde_json::from_str(EMBEDDED_LINES).unwrap();
        let first = lines_from(&t, "arthur", "warden", "Arthur", &Record::default()).join(" ");
        assert!(first.contains("never lost"), "a first meeting: {first}");
        for r in [rec(1, 0, Some(true)), rec(3, 0, Some(true)), rec(2, 1, Some(true)), rec(1, 2, Some(false))] {
            let l = lines_from(&t, "arthur", "warden", "Arthur", &r).join(" ");
            assert!(!l.contains("never lost"), "after {r:?}: {l}");
        }
        let beaten = lines_from(&t, "arthur", "warden", "Arthur", &rec(3, 0, Some(true))).join(" ");
        assert!(beaten.contains("3"), "the count is said: {beaten}");
    }

    #[test]
    fn the_mood_follows_the_record_and_rematches_vary() {
        assert_eq!(Record::default().mood(), "first");
        assert_eq!(rec(1, 0, Some(true)).mood(), "you_won_last");
        assert_eq!(rec(1, 1, Some(false)).mood(), "they_won_last");
        assert_eq!(rec(3, 1, Some(true)).mood(), "you_dominate");
        assert_eq!(rec(0, 3, Some(false)).mood(), "they_dominate");
        let t: serde_json::Value = serde_json::from_str(EMBEDDED_LINES).unwrap();
        // a character with no block of their own speaks for their role, then for anyone, with their name filled in
        assert!(!lines_from(&t, "vance", "ranger", "Vance", &Record::default()).is_empty());
        assert!(!lines_from(&t, "nobody", "nothing", "Nobody", &Record::default()).is_empty());
        let a = lines_from(&t, "arthur", "warden", "Arthur", &rec(1, 0, Some(true)));
        let b = lines_from(&t, "arthur", "warden", "Arthur", &Record { met: 2, won: 1, lost: 0, last_won: Some(true) });
        assert_ne!(a, b, "a rematch in the same mood says something new");
        for (k, block) in t.as_object().unwrap().iter().filter(|(k, _)| !k.starts_with('_') || *k == "_any") {
            for m in ["first", "you_won_last", "they_won_last", "you_dominate", "they_dominate"] {
                assert!(block.get(m).and_then(|x| x.as_array()).is_some_and(|a| !a.is_empty()), "{k} has lines for {m}");
            }
        }
    }

    #[test]
    fn a_match_is_written_down_and_read_back() {
        let dir = std::env::temp_dir().join(format!("pixbots-rivals-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        record_match(&dir, "arthur", true);
        record_match(&dir, "arthur", true);
        let r = record_match(&dir, "arthur", false);
        assert_eq!(r, Record { met: 3, won: 2, lost: 1, last_won: Some(false) });
        assert_eq!(load(&dir).get("arthur").copied(), Some(r));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
