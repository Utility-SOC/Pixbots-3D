//! Checking a mod (P4.11): load every file in a mod folder with the parser the game uses for that kind of file and say what is wrong, with the file. Used by
//! `pixbots --validate-mods` and `pixbots_tools check --mods`, so a broken mod is found before it is played.

use std::path::{Path, PathBuf};

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            walk(&p, out);
        } else {
            out.push(p);
        }
    }
}

/// What is wrong with the file at `rel` (its path under the mod folder, such as `config/enemies/gunner.json`), if anything.
pub fn check_file(rel: &str, text: &str) -> Option<String> {
    if !rel.ends_with(".json") {
        return None;
    }
    if let Err(e) = serde_json::from_str::<serde_json::Value>(text) {
        return Some(format!("not valid JSON: {e}"));
    }
    let parts: Vec<&str> = rel.split('/').collect();
    let result: Result<(), String> = match parts.as_slice() {
        ["config", "cutscenes", _] => crate::cutscene::parse_scene(text).map(|_| ()),
        ["config", "characters", _, "sheet.json"] => crate::character::Sheet::parse(text).map(|_| ()),
        ["config", "characters", _, "figure.json"] => crate::figure::Figure::parse(text).map(|_| ()),
        ["config", "characters", _, "clips", _] => crate::motion::Clip::parse(text).map(|_| ()),
        ["config", "modes", f] => crate::moderules::parse(f.trim_end_matches(".json"), text).map(|_| ()),
        ["config", "modes", "custom", _] => crate::custommode::parse(text).map(|_| ()),
        // the sound crate reads these (pixbots_tools checks them with its parser)
        ["config", "music", _] => Ok(()),
        ["config", "lang", _] => crate::lang::parse(text).map(|_| ()),
        ["config", "story", "beats.json"] => crate::story::parse(text).map(|_| ()),
        ["config", "tables", "enemy_roles.json"] => crate::tables::check_roles(text).map(|_| ()),
        ["config", "tables", "loot.json"] => crate::tables::check_loot(text),
        ["config", "tables", "tiles.json"] => crate::tables::check_tiles(text),
        ["config", "tables", "cameras.json"] => crate::tables::check_cameras(text),
        ["config", "tables", "shots.json"] => crate::tables::check_shots(text),
        ["config", "tables", "weapons.json"] => crate::tables::check_weapons(text),
        ["config", "tables", "stages.json"] => crate::tables::check_stages(text),
        ["config", "tables", "waves.json"] => crate::tables::check_waves(text),
        ["config", "tables", "kit_tiers.json"] => crate::tables::check_kit_tiers(text),
        ["config", "puzzles", _] => crate::puzzle::Puzzle::parse(text)
            .and_then(|p| p.best_answer().map(|_| ()).ok_or_else(|| format!("{} has no solution the solver can find (try fewer constraints)", p.name))),
        ["config", "terrain", _] => crate::terrainfile::TerrainFile::parse(text, crate::terrainfile::default_extents()).map(|_| ()),
        ["config", "builds", _] | ["config", "enemies", _] => crate::load::parse_build(text).map(|_| ()).map_err(|e| e.to_string()),
        ["config", f] if f.starts_with("frank_lines_") => crate::frank::parse_lines(text).map(|_| ()),
        _ => Ok(()),
    };
    result.err()
}

/// Every problem in the mod folder `dir`: its `mod.json`, then each file by its kind. Each line starts with the file's path.
pub fn check_mod(dir: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    if let Err(e) = crate::modfs::read_mod(dir) {
        problems.push(e);
    }
    let mut files = Vec::new();
    walk(dir, &mut files);
    for f in files {
        let Ok(rel) = f.strip_prefix(dir) else { continue };
        let rel = rel.to_string_lossy().replace('\\', "/");
        if rel == "mod.json" {
            continue;
        }
        match std::fs::read_to_string(&f) {
            Ok(t) => {
                if let Some(e) = check_file(&rel, &t) {
                    problems.push(format!("{}: {e}", f.display()));
                }
            }
            Err(e) => {
                if f.extension().is_some_and(|x| x == "json") {
                    problems.push(format!("{}: {e}", f.display()));
                }
            }
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_of_file_is_checked_by_the_parser_the_game_uses() {
        assert!(check_file("config/cutscenes/a.json", r#"{"actors":{},"steps":[]}"#).is_none());
        assert!(check_file("config/cutscenes/a.json", r#"{"actors":{}}"#).is_some(), "a scene with no steps");
        assert!(check_file("config/characters/x/clips/c.json", r#"{"name":"c","length":0,"tracks":[]}"#).unwrap().contains("length"));
        assert!(check_file("config/characters/x/sheet.json", r#"{"id":"x"}"#).is_none());
        assert!(check_file("config/enemies/e.json", "{ nope").unwrap().contains("valid JSON"));
        assert!(check_file("config/anything.json", "{}").is_none(), "an unknown table is only checked for JSON");
        assert!(check_file("readme.txt", "whatever").is_none());
    }

    #[test]
    fn a_whole_mod_folder_is_checked_and_the_games_own_config_passes_as_a_mod() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config");
        // the game's own config folder, treated as if it were a mod laid out like config/: nothing in it may fail
        let mut files = Vec::new();
        walk(&root, &mut files);
        let mut bad = Vec::new();
        for f in files {
            let rel = format!("config/{}", f.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/"));
            if rel.starts_with("config/g/") {
                continue; // G's reference data is not the game's own format
            }
            if let (Some(e), true) = (check_file(&rel, &std::fs::read_to_string(&f).unwrap_or_default()), f.extension().is_some_and(|x| x == "json")) {
                bad.push(format!("{rel}: {e}"));
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
        let d = std::env::temp_dir().join(format!("pixbots_modcheck_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("config/cutscenes")).unwrap();
        std::fs::write(d.join("mod.json"), r#"{"name":"t"}"#).unwrap();
        std::fs::write(d.join("config/cutscenes/bad.json"), "{ x").unwrap();
        let p = check_mod(&d);
        assert_eq!(p.len(), 1);
        assert!(p[0].contains("bad.json"), "{p:?}");
        let _ = std::fs::remove_dir_all(d);
    }
}
