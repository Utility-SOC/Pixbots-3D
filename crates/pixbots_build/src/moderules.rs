//! The game modes' rules a player or mod may change (`config/modes/<mode>.json`), and the guard on them.
//!
//! **A rules file is data, never code.** It can set only the numbers listed here, each inside its range. There are no scripts, expressions, file
//! paths, commands or free text in it, so a mod or a hostile host has nothing to execute: the worst a file can do is be rejected, in which case the
//! built-in rules are used. The same guard runs on a file read from disk, a mod's file, and the rules a LAN host sends its players.

use serde_json::Value;
use std::collections::BTreeMap;

/// A rules file may not be larger than this.
pub const MAX_BYTES: usize = 16 * 1024;

/// One number a mode lets you change.
#[derive(Clone, Copy, Debug)]
pub struct Knob {
    pub key: &'static str,
    pub label: &'static str,
    pub default: i64,
    pub min: i64,
    pub max: i64,
}

const fn knob(key: &'static str, label: &'static str, default: i64, min: i64, max: i64) -> Knob {
    Knob { key, label, default, min, max }
}

/// Every mode's slug, as `ModeId` spells it.
pub const MODES: [&str; 11] = [
    "salvage_war",
    "coop_waves",
    "x_hero_siege",
    "pvp_lane_defense",
    "micro_moba",
    "arena_brawl",
    "rooftop_hold",
    "arch_enemy_hunt",
    "championship_night",
    "garage_ghosts",
    "daily_table",
];

/// Rules every mode has.
const COMMON: [Knob; 7] = [
    knob("start_gold", "Gold at the start (class modes)", 150, 0, 5000),
    knob("gold_per_second", "Gold a second (class modes)", 4, 0, 100),
    knob("kill_bounty", "Gold for a bot downed (class modes)", 50, 0, 1000),
    knob("upgrade_price_percent", "Upgrade prices, percent", 100, 10, 500),
    knob("cooldown_percent", "Ability cooldown, percent", 100, 10, 500),
    knob("cover", "Cover on the table (1 yes, 0 no)", 1, 0, 1),
    knob("vehicles", "Vehicles, in modes that use them (1 yes, 0 no)", 1, 0, 1),
];

fn own(mode: &str) -> &'static [Knob] {
    const RESPAWN: Knob = knob("respawn_seconds", "Seconds to come back", 3, 1, 60);
    match mode {
        "coop_waves" => {
            &const {
                [
                    knob("waves", "Waves to clear", 10, 1, 100),
                    knob("lives_per_player", "Shared lives per player", 2, 1, 20),
                    knob("base_enemies", "Enemies in a wave, to start", 3, 1, 20),
                    knob("enemies_per_wave_tenths", "Extra enemies per wave, in tenths", 15, 0, 100),
                    knob("tank_from_wave", "First wave with a tank", 3, 1, 101),
                    RESPAWN,
                ]
            }
        }
        "x_hero_siege" => {
            &const {
                [
                    knob("waves", "Waves to hold", 8, 1, 100),
                    knob("core_hp", "Core hit points", 1000, 100, 100_000),
                    knob("start_scrap", "Scrap at the start", 150, 0, 10_000),
                    knob("wave_seconds", "Seconds between waves", 18, 5, 120),
                    knob("turret_cost", "Turret cost", 100, 0, 10_000),
                    knob("repair_cost", "Repair cost", 75, 0, 10_000),
                    RESPAWN,
                ]
            }
        }
        "pvp_lane_defense" => {
            &const {
                [
                    knob("lives", "Lives per team", 5, 1, 50),
                    knob("start_scrap", "Scrap at the start", 100, 0, 10_000),
                    knob("wave_seconds", "Seconds between waves", 15, 5, 120),
                    RESPAWN,
                ]
            }
        }
        "micro_moba" => {
            &const { [knob("core_hp", "Core hit points", 800, 100, 100_000), knob("creep_seconds", "Seconds between creep waves", 14, 5, 120), RESPAWN] }
        }
        "arena_brawl" => {
            &const { [knob("score_limit", "Score to win", 15, 1, 200), knob("time_limit_seconds", "Match length, seconds", 300, 30, 3600), RESPAWN] }
        }
        "rooftop_hold" => {
            &const { [knob("hold_seconds", "Seconds of holding to win", 45, 5, 600), knob("move_seconds", "Seconds before the ring moves", 20, 5, 300), RESPAWN] }
        }
        "arch_enemy_hunt" => &const { [knob("lives_per_hunter", "Shared lives per seat", 2, 1, 20), RESPAWN] },
        "daily_table" => {
            &const { [knob("base_enemies", "Enemies in a wave, to start", 2, 1, 12), knob("first_wave_seconds", "Seconds before the first wave", 5, 0, 60)] }
        }
        "salvage_war" => {
            &const {
                [
                    knob("mine_cost", "Mine cost", 100, 0, 10_000),
                    knob("factory_cost", "Factory cost", 220, 0, 10_000),
                    knob("start_salvage", "Salvage at the start", 150, 0, 10_000),
                    knob("match_minutes", "Match length, minutes", 8, 1, 60),
                ]
            }
        }
        _ => &[],
    }
}

/// The shared rules (a custom mode may set these).
pub fn common_knobs() -> [Knob; 7] {
    COMMON
}

/// Everything `mode` lets you change: its own rules, then the common ones.
pub fn knobs(mode: &str) -> Vec<Knob> {
    own(mode).iter().chain(COMMON.iter()).copied().collect()
}

/// A mode's rules as they will be played: every knob, with the built-in number unless changed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rules(BTreeMap<String, i64>);

impl Rules {
    pub fn defaults(mode: &str) -> Rules {
        Rules(knobs(mode).iter().map(|k| (k.key.to_string(), k.default)).collect())
    }

    /// The shared numbers only, for a mode of the player's own.
    pub fn common(changes: &BTreeMap<String, i64>) -> Result<Rules, String> {
        let mut r = Rules(COMMON.iter().map(|k| (k.key.to_string(), k.default)).collect());
        for (key, v) in changes {
            let k = COMMON.iter().find(|k| k.key == key).ok_or_else(|| format!("no rule {:?}", key.chars().take(40).collect::<String>()))?;
            if *v < k.min || *v > k.max {
                return Err(format!("{} is {v}: it must be {} to {}", k.key, k.min, k.max));
            }
            r.0.insert(key.clone(), *v);
        }
        Ok(r)
    }

    /// The number for `key` (0 for a key the mode does not have).
    pub fn get(&self, key: &str) -> i64 {
        self.0.get(key).copied().unwrap_or(0)
    }

    pub fn values(&self) -> &BTreeMap<String, i64> {
        &self.0
    }

    /// What differs from the built-in rules (what a file holds and a host sends).
    pub fn changes(&self, mode: &str) -> BTreeMap<String, i64> {
        let d = Rules::defaults(mode);
        self.0.iter().filter(|(k, v)| d.0.get(*k) != Some(*v)).map(|(k, v)| (k.clone(), *v)).collect()
    }

    /// The defaults with `changes` laid on top; refused as a whole when any key is unknown or any number out of range.
    pub fn with(mode: &str, changes: &BTreeMap<String, i64>) -> Result<Rules, String> {
        if !MODES.contains(&mode) {
            return Err("unknown mode".into());
        }
        let specs = knobs(mode);
        let mut r = Rules::defaults(mode);
        for (key, v) in changes {
            let Some(k) = specs.iter().find(|k| k.key == key) else {
                return Err(format!("{mode} has no rule {:?}", key.chars().take(40).collect::<String>()));
            };
            if *v < k.min || *v > k.max {
                return Err(format!("{} is {v}: it must be {} to {}", k.key, k.min, k.max));
            }
            r.0.insert(key.clone(), *v);
        }
        Ok(r)
    }
}

/// Read a rules file for `mode`. Only `mode` and `values` are allowed in it, and `values` holds whole numbers only.
pub fn parse(mode: &str, text: &str) -> Result<Rules, String> {
    if text.len() > MAX_BYTES {
        return Err(format!("larger than {MAX_BYTES} bytes"));
    }
    let v: Value = serde_json::from_str(text).map_err(|e| format!("not valid JSON: {e}"))?;
    let top = v.as_object().ok_or("not a JSON object")?;
    if top.keys().any(|k| k != "mode" && k != "values") {
        return Err("only \"mode\" and \"values\" are allowed".into());
    }
    if top.get("mode").and_then(Value::as_str) != Some(mode) {
        return Err(format!("\"mode\" must be {mode:?}, the same as the file's name"));
    }
    let values = top.get("values").and_then(Value::as_object).ok_or("\"values\" must be an object")?;
    let mut changes = BTreeMap::new();
    for (k, n) in values {
        let n = n.as_i64().ok_or_else(|| format!("{} must be a whole number", k.chars().take(40).collect::<String>()))?;
        changes.insert(k.clone(), n);
    }
    Rules::with(mode, &changes)
}

/// The file's text for some rules.
pub fn write(mode: &str, rules: &Rules) -> String {
    let v = serde_json::json!({ "mode": mode, "values": rules.values() });
    format!("{}\n", serde_json::to_string_pretty(&v).unwrap_or_default())
}

/// The rules in force for `mode`: its file (or a mod's) if there is a good one, else the built-in rules, with what was wrong.
pub fn load(mode: &str) -> (Rules, Option<String>) {
    let rel = format!("config/modes/{mode}.json");
    if !MODES.contains(&mode) {
        return (Rules::default(), Some("unknown mode".into()));
    }
    let path = crate::modfs::resolve(&rel);
    match std::fs::metadata(&path) {
        Err(_) => (Rules::defaults(mode), None),
        Ok(m) if m.len() > MAX_BYTES as u64 => (Rules::defaults(mode), Some(format!("{rel}: too large, ignored"))),
        Ok(_) => match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| parse(mode, &t)) {
            Ok(r) => (r, None),
            Err(e) => (Rules::defaults(mode), Some(format!("{rel}: {e}; using the built-in rules"))),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_changes_only_listed_numbers_inside_their_ranges_and_anything_else_is_refused_whole() {
        let ok = parse("coop_waves", r#"{"mode":"coop_waves","values":{"waves":3}}"#).unwrap();
        assert_eq!((ok.get("waves"), ok.get("start_gold")), (3, 150));
        assert_eq!(parse("coop_waves", &write("coop_waves", &ok)).unwrap(), ok);
        for bad in [
            r#"{"mode":"coop_waves","values":{"waves":0}}"#,
            r#"{"mode":"coop_waves","values":{"waves":1000000000}}"#,
            r#"{"mode":"coop_waves","values":{"waves":"rm -rf"}}"#,
            r#"{"mode":"coop_waves","values":{"waves":1.5}}"#,
            r#"{"mode":"coop_waves","values":{"on_start":1}}"#,
            r#"{"mode":"coop_waves","values":{},"script":"x"}"#,
            r#"{"mode":"arena_brawl","values":{}}"#,
            "[]",
        ] {
            assert!(parse("coop_waves", bad).is_err(), "{bad}");
        }
        assert!(parse("coop_waves", &" ".repeat(MAX_BYTES + 1)).is_err());
        assert!(Rules::with("../../etc", &BTreeMap::new()).is_err());
    }

    #[test]
    fn every_knob_s_default_is_inside_its_range() {
        for m in MODES {
            for k in knobs(m) {
                assert!(k.min <= k.default && k.default <= k.max, "{m} {}", k.key);
            }
        }
    }
}
