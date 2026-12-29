//! A mod's numbers in a running fight: the real program plays a few waves, with no window, on tables filled with the largest and smallest
//! numbers their readers let through. (The tables are read once per run of the program, so each case needs a run of its own.)

// (the lint knows a `#[test]`, not a helper in a file of tests)
#![allow(clippy::unwrap_used)]

use serde_json::{json, Value};
use std::io::Write;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const TABLES: [&str; 4] = ["weapons", "shots", "tiles", "loot"];

/// The game's own table with every number replaced by what `f` makes of its name and value.
fn table(name: &str, f: &dyn Fn(&str, &Value) -> Value) -> Value {
    let path = format!("{}/../../config/tables/{name}.json", env!("CARGO_MANIFEST_DIR"));
    let v: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let each = |k: &str, x: &Value| x.as_array().map_or_else(|| f(k, x), |a| a.iter().map(|x| f(k, x)).collect());
    v.as_object().unwrap().iter().filter(|(k, _)| !k.starts_with('_')).map(|(k, x)| (k.clone(), each(k, x))).collect::<serde_json::Map<_, _>>().into()
}

/// Play three waves with these tables as a mod: everything the program said. It has to end by itself, in good order.
fn play(case: &str, tables: &[(&str, Value)]) -> String {
    let data = std::env::temp_dir().join(format!("pixbots_mod_numbers_{case}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&data);
    let folder = data.join("mods/x/config/tables");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(data.join("mods/x/mod.json"), r#"{"name":"x"}"#).unwrap();
    for (name, v) in tables {
        std::fs::write(folder.join(format!("{name}.json")), v.to_string()).unwrap();
    }
    let said = data.join("said.txt");
    let file = std::fs::File::create(&said).unwrap();
    let mut game = Command::new(env!("CARGO_BIN_EXE_pixbots"))
        .arg("--play-session")
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .env("PIXBOTS3D_DATA", &data)
        .stdin(Stdio::piped())
        .stdout(file.try_clone().unwrap())
        .stderr(file)
        .spawn()
        .unwrap();
    let mut lines = json!({"op": "new", "build": "heartwood_testbed", "seed": 7}).to_string() + "\n";
    for _ in 0..3 {
        lines += "{\"op\":\"next_wave\"}\n{\"op\":\"step\",\"ticks\":900,\"do\":\"autopilot\"}\n";
    }
    let _ = game.stdin.take().unwrap().write_all(lines.as_bytes()); // (a game that stopped early is reported below)
    let began = Instant::now();
    let code = loop {
        if let Some(code) = game.try_wait().unwrap() {
            break Some(code);
        }
        if began.elapsed() > Duration::from_secs(120) {
            let _ = game.kill();
            let _ = game.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let text = std::fs::read_to_string(&said).unwrap();
    let _ = std::fs::remove_dir_all(&data);
    assert!(code.is_some_and(|c| c.success()), "{case}: ended with {code:?} (None: it hung)\n{text}");
    let answers: Vec<&str> = text.lines().filter(|l| l.starts_with("PLAY ")).collect();
    assert_eq!(answers.len(), 8, "{case}: a greeting and an answer to every request\n{text}");
    // a number that is infinite or not a number at all is written as null (a bot with no shield says so with a null too)
    let sound = |l: &&str| !l.replace("\"shield\":null", "").contains(":null") && !l.contains("\"error\"");
    assert!(answers.iter().all(sound), "{case}: {answers:#?}");
    text
}

const REFUSED: &str = "using the built-in table";

#[test]
fn a_fight_runs_on_the_largest_numbers_a_mod_may_use() {
    let most = |k: &str, _: &Value| match k {
        "arc_falloff" | "weak_shot" | "player_shot" | "lightning_share" => json!(1),
        "arc_jumps" | "lightning_bolts" => json!(24),
        "component_drop_chance" | "boss_tile_drop_chance" | "streak_drop_rate" | "mythic_max" | "boost_max" => json!(1),
        "flood_factor" | "flood_min" | "splitter_drop_chance" | "splitter_max" => json!(1),
        _ => json!(1_000_000_000),
    };
    for t in TABLES {
        assert!(!play(&format!("most_{t}"), &[(t, table(t, &most))]).contains(REFUSED), "{t}: the test means to use its table");
    }
    assert!(!play("most_all", &TABLES.map(|t| (t, table(t, &most)))).contains(REFUSED));
}

#[test]
fn a_fight_runs_on_the_smallest_numbers_a_mod_may_use() {
    let least = |k: &str, _: &Value| match k {
        "damage_per_energy" | "heat_k" | "base_interval" | "max_interval" => json!(0.016),
        "max_shot_damage" | "nuke_damage" | "reference_damage" | "banked_bonus" | "soft_anchor" | "rarity_multiplier" => json!(1),
        _ => json!(0),
    };
    for t in TABLES {
        assert!(!play(&format!("least_{t}"), &[(t, table(t, &least))]).contains(REFUSED), "{t}: the test means to use its table");
    }
    // the one that was found: a loot table that wants no lucky upgrades
    play("no_boost", &[("loot", json!({"boost_max": 0}))]);
}
