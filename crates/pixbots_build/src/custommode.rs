//! Game modes a player makes (`config/modes/custom/<name>.json`): a table, two sides or one, and a list of "when this happens, do that".
//!
//! **A mode file is data, never code.** The things that can happen and the things that can be done are the fixed lists below; there are no
//! expressions, loops, file paths or commands. Every number has a range, every list a length, unknown keys are refused, and a bad file is
//! refused whole. A LAN host's mode goes through the same [`parse`] on every player's machine.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MAX_BYTES: usize = 32 * 1024;
pub const MAX_TRIGGERS: usize = 64;
pub const MAX_ACTIONS: usize = 8;
pub const MAX_ZONES: usize = 6;
pub const MAX_SPAWN: u32 = 16;
/// The folder a mode's file lives in, under the game's (or a mod's) folder.
pub const FOLDER: &str = "config/modes/custom";
/// A custom mode's slug in menus and on the command line is this and its file's name.
pub const PREFIX: &str = "custom:";

/// Who plays: everyone together against what the triggers send, or two sides.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sides {
    #[default]
    Coop,
    Teams,
}

/// Who wins when the clock runs out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimeUp {
    #[default]
    Draw,
    /// Side 0 (in a co-op mode, the players).
    Players,
    /// Side 1.
    Others,
    /// Whoever has downed more bots.
    MostKills,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Skill {
    Novice,
    #[default]
    Normal,
    Hard,
    Ace,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    #[default]
    Edges,
    North,
    South,
    East,
    West,
    Centre,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Machine {
    #[default]
    Tank,
    Helicopter,
    Bomber,
}

/// A capture ring, placed in percent of the way from the middle to the table's edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Zone {
    pub x: i32,
    pub z: i32,
    pub radius: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum When {
    /// The match begins.
    Start,
    AtSecond(u32),
    EverySeconds(u32),
    /// Nobody on that side is standing or coming back.
    SideCleared(u8),
    /// That side has downed this many bots.
    Kills {
        side: u8,
        count: u32,
    },
    /// That side has held the ring this long, in all.
    ZoneHeld {
        side: u8,
        seconds: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    Spawn {
        side: u8,
        count: u32,
        #[serde(default)]
        skill: Skill,
        #[serde(default)]
        place: Place,
    },
    Vehicle {
        side: u8,
        kind: Machine,
        #[serde(default)]
        place: Place,
    },
    /// A line on everyone's screen.
    Say(String),
    /// The ring moves to the next zone in the list.
    NextZone,
    Win(u8),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trigger {
    pub when: When,
    /// How many times it may fire (0: as often as it comes true).
    #[serde(default = "once")]
    pub times: u32,
    pub then: Vec<Action>,
}

fn once() -> u32 {
    1
}
fn yes() -> bool {
    true
}
fn four() -> u8 {
    4
}
fn three() -> u32 {
    3
}
fn ten_minutes() -> u32 {
    600
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Def {
    pub name: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub sides: Sides,
    /// Bots at the table to begin with; CPU bots take the seats no player does.
    #[serde(default = "four")]
    pub seats: u8,
    /// A table family's id, "" for the bare table.
    #[serde(default)]
    pub map: String,
    #[serde(default)]
    pub big_table: bool,
    #[serde(default = "yes")]
    pub cover: bool,
    /// Gold, class picks and abilities.
    #[serde(default = "yes")]
    pub classes: bool,
    /// 0: a downed player stays down.
    #[serde(default = "three")]
    pub respawn_seconds: u32,
    /// Comebacks a side shares (0: as many as it likes).
    #[serde(default)]
    pub lives: u32,
    #[serde(default = "ten_minutes")]
    pub time_limit_seconds: u32,
    #[serde(default)]
    pub on_time_up: TimeUp,
    #[serde(default)]
    pub zones: Vec<Zone>,
    #[serde(default)]
    pub triggers: Vec<Trigger>,
    /// The shared numbers of `moderules` (gold, bounty, prices, cooldowns, vehicles).
    #[serde(default)]
    pub rules: BTreeMap<String, i64>,
}

fn line(s: &str, max: usize, what: &str) -> Result<(), String> {
    if s.chars().count() > max || s.chars().any(char::is_control) {
        return Err(format!("{what} is longer than {max} characters or has control characters"));
    }
    Ok(())
}

fn range(v: u32, lo: u32, hi: u32, what: &str) -> Result<(), String> {
    if v < lo || v > hi {
        return Err(format!("{what} is {v}: it must be {lo} to {hi}"));
    }
    Ok(())
}

impl Def {
    /// Every limit, checked.
    pub fn check(&self) -> Result<(), String> {
        line(&self.name, 32, "the name")?;
        if self.name.trim().is_empty() {
            return Err("it needs a name".into());
        }
        line(&self.summary, 120, "the summary")?;
        range(self.seats as u32, 1, 8, "seats")?;
        if self.sides == Sides::Teams && self.seats < 2 {
            return Err("two sides need at least two seats".into());
        }
        if !self.map.is_empty() && pixbots_map_ids().iter().all(|m| *m != self.map) {
            return Err(format!("no table called {:?}", self.map.chars().take(20).collect::<String>()));
        }
        range(self.respawn_seconds, 0, 60, "respawn_seconds")?;
        range(self.lives, 0, 100, "lives")?;
        range(self.time_limit_seconds, 30, 3600, "time_limit_seconds")?;
        if self.zones.len() > MAX_ZONES || self.triggers.len() > MAX_TRIGGERS {
            return Err(format!("at most {MAX_ZONES} zones and {MAX_TRIGGERS} triggers"));
        }
        for z in &self.zones {
            if z.x.unsigned_abs() > 90 || z.z.unsigned_abs() > 90 {
                return Err("a zone's x and z are -90 to 90".into());
            }
            range(z.radius, 10, 80, "a zone's radius")?;
        }
        let side = |s: u8| range(s as u32, 0, 1, "a side");
        for (i, t) in self.triggers.iter().enumerate() {
            let at = |e: String| format!("trigger {}: {e}", i + 1);
            range(t.times, 0, 1000, "times").map_err(at)?;
            match t.when {
                When::Start => {}
                When::AtSecond(s) => range(s, 0, 3600, "at_second").map_err(at)?,
                When::EverySeconds(s) => range(s, 5, 3600, "every_seconds").map_err(at)?,
                When::SideCleared(s) => side(s).map_err(at)?,
                When::Kills { side: s, count } => side(s).and_then(|_| range(count, 1, 1000, "count")).map_err(at)?,
                When::ZoneHeld { side: s, seconds } => {
                    side(s).and_then(|_| range(seconds, 1, 3600, "seconds")).map_err(at)?;
                    if self.zones.is_empty() {
                        return Err(at("zone_held needs a zone".into()));
                    }
                }
            }
            if t.then.is_empty() || t.then.len() > MAX_ACTIONS {
                return Err(at(format!("it needs 1 to {MAX_ACTIONS} things to do")));
            }
            for a in &t.then {
                match a {
                    Action::Spawn { side: s, count, .. } => side(*s).and_then(|_| range(*count, 1, MAX_SPAWN, "count")).map_err(at)?,
                    Action::Vehicle { side: s, .. } | Action::Win(s) => side(*s).map_err(at)?,
                    Action::Say(text) => line(text, 80, "a line to say").map_err(at)?,
                    Action::NextZone => {}
                }
            }
        }
        crate::moderules::Rules::common(&self.rules)?;
        Ok(())
    }
}

/// The table families' ids (`pixbots_sim::recipes::Family`, which this crate does not depend on).
pub fn pixbots_map_ids() -> [&'static str; 18] {
    [
        "mat",
        "farmland",
        "industrial",
        "gothic",
        "desert",
        "wetland",
        "forest",
        "cavern",
        "hyper",
        "city",
        "fort",
        "canyon",
        "wizard",
        "megacity",
        "crash",
        "aftermath",
        "coast",
        "arena",
    ]
}

/// Read a mode file.
pub fn parse(text: &str) -> Result<Def, String> {
    if text.len() > MAX_BYTES {
        return Err(format!("larger than {} KB", MAX_BYTES / 1024));
    }
    let def: Def = serde_json::from_str(text).map_err(|e| format!("not a mode file: {e}"))?;
    def.check()?;
    Ok(def)
}

pub fn write(def: &Def) -> String {
    format!("{}\n", serde_json::to_string_pretty(def).unwrap_or_default())
}

/// A file name for a mode: small letters, numbers and `_`.
pub fn good_slug(s: &str) -> bool {
    (1..=32).contains(&s.len()) && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// The text of the mode `custom:<name>` (the game's own or a mod's), if it reads.
pub fn load(slug: &str) -> Result<(Def, String), String> {
    let name = slug.strip_prefix(PREFIX).filter(|n| good_slug(n)).ok_or("not a custom mode's name")?;
    let rel = format!("{FOLDER}/{name}.json");
    let path = crate::modfs::resolve(&rel);
    let size = std::fs::metadata(&path).map_err(|_| format!("{rel}: no such mode"))?.len();
    if size > MAX_BYTES as u64 {
        return Err(format!("{rel}: too large"));
    }
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{rel}: {e}"))?;
    let def = parse(&text).map_err(|e| format!("{rel}: {e}"))?;
    Ok((def, text))
}

/// Every mode of the player's own that reads: (slug, definition). Bad files are reported on stderr and left out.
pub fn all() -> Vec<(String, Def)> {
    let mut out = Vec::new();
    for path in crate::modfs::list(FOLDER) {
        let Some(name) = path.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_suffix(".json")) else { continue };
        let slug = format!("{PREFIX}{name}");
        match load(&slug) {
            Ok((def, _)) => out.push((slug, def)),
            Err(e) => eprintln!("[mode] {e}"),
        }
    }
    out
}

/// Starting points for a new mode: (label, definition).
pub fn templates() -> Vec<(&'static str, Def)> {
    let base = |name: &str, summary: &str| Def {
        name: name.into(),
        summary: summary.into(),
        sides: Sides::Coop,
        seats: 4,
        map: String::new(),
        big_table: false,
        cover: true,
        classes: true,
        respawn_seconds: 3,
        lives: 0,
        time_limit_seconds: 600,
        on_time_up: TimeUp::Draw,
        zones: Vec::new(),
        triggers: Vec::new(),
        rules: BTreeMap::new(),
    };
    let spawn = |side, count, skill| Action::Spawn { side, count, skill, place: Place::Edges };
    let trigger = |when, times, then| Trigger { when, times, then };

    let mut waves = base("Last Stand", "Hold out for five minutes while the waves keep coming.");
    (waves.lives, waves.time_limit_seconds, waves.on_time_up) = (8, 300, TimeUp::Players);
    waves.triggers = vec![
        trigger(When::Start, 1, vec![Action::Say("HOLD OUT FOR FIVE MINUTES".into()), spawn(1, 3, Skill::Novice)]),
        trigger(When::EverySeconds(30), 0, vec![spawn(1, 3, Skill::Normal)]),
        trigger(When::AtSecond(150), 1, vec![Action::Say("ARMOUR ON THE TABLE".into()), Action::Vehicle { side: 1, kind: Machine::Tank, place: Place::North }]),
        trigger(When::AtSecond(240), 1, vec![spawn(1, 4, Skill::Hard)]),
    ];

    let mut hill = base("Two Hills", "Two sides, a ring that moves, first to a minute of holding.");
    (hill.sides, hill.on_time_up, hill.map) = (Sides::Teams, TimeUp::MostKills, "city".into());
    hill.zones = vec![Zone { x: 0, z: 0, radius: 36 }, Zone { x: 45, z: 0, radius: 30 }, Zone { x: -45, z: 0, radius: 30 }];
    hill.triggers = vec![
        trigger(When::EverySeconds(25), 0, vec![Action::NextZone, Action::Say("THE RING HAS MOVED".into())]),
        trigger(When::ZoneHeld { side: 0, seconds: 60 }, 1, vec![Action::Win(0)]),
        trigger(When::ZoneHeld { side: 1, seconds: 60 }, 1, vec![Action::Win(1)]),
    ];

    let mut brawl = base("Race To Twenty", "Two sides; the first to down twenty wins.");
    (brawl.sides, brawl.on_time_up) = (Sides::Teams, TimeUp::MostKills);
    brawl.triggers =
        vec![trigger(When::Kills { side: 0, count: 20 }, 1, vec![Action::Win(0)]), trigger(When::Kills { side: 1, count: 20 }, 1, vec![Action::Win(1)])];

    let mut assault = base("Break The Line", "Clear three defending squads before the clock runs out.");
    (assault.lives, assault.on_time_up, assault.map) = (6, TimeUp::Others, "fort".into());
    let squad = |count, skill, place| Action::Spawn { side: 1, count, skill, place };
    assault.triggers = vec![
        trigger(When::Start, 1, vec![squad(3, Skill::Normal, Place::North)]),
        trigger(When::SideCleared(1), 1, vec![Action::Say("FIRST LINE BROKEN".into()), squad(4, Skill::Normal, Place::East)]),
        trigger(When::AtSecond(600), 1, vec![Action::Say("TOO LATE".into())]),
        trigger(When::Kills { side: 0, count: 7 }, 1, vec![Action::Say("LAST LINE".into()), squad(5, Skill::Hard, Place::West)]),
        trigger(When::Kills { side: 0, count: 12 }, 1, vec![Action::Win(0)]),
    ];

    vec![("Survive the waves", waves), ("King of the hill", hill), ("Race to a score", brawl), ("Assault", assault)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_templates_read_back_and_anything_outside_the_lists_is_refused() {
        for (label, def) in templates() {
            assert_eq!(parse(&write(&def)).as_ref(), Ok(&def), "{label}");
        }
        for bad in [
            r#"{}"#,
            r#"{"name":""}"#,
            r#"{"name":"x","seats":9}"#,
            r#"{"name":"x","script":"rm"}"#,
            r#"{"name":"x","map":"../../etc"}"#,
            r#"{"name":"x","time_limit_seconds":0}"#,
            r#"{"name":"x","triggers":[{"when":"start","then":[]}]}"#,
            r#"{"name":"x","triggers":[{"when":{"every_seconds":0},"then":["next_zone"]}]}"#,
            r#"{"name":"x","triggers":[{"when":"start","then":[{"run":"calc"}]}]}"#,
            r#"{"name":"x","triggers":[{"when":"start","then":[{"spawn":{"side":1,"count":4000}}]}]}"#,
            r#"{"name":"x","triggers":[{"when":"start","then":[{"win":7}]}]}"#,
            r#"{"name":"x","rules":{"waves":3}}"#,
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
        assert!(parse(&" ".repeat(MAX_BYTES + 1)).is_err());
        assert!(load("custom:../x").is_err() && !good_slug("A b"));
    }
}
