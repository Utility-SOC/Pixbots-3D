//! The modtools' library (P3.11): the checks and the safe file writes the tool and CI share. It reads and writes the same files the game reads, through the game's
//! own parsers in `pixbots_build`, so the tool and the game cannot disagree. No window, no GL, no audio.

pub mod edit;
pub mod events;
#[cfg(feature = "gui")]
pub mod gui;
pub mod kitwork;
pub mod pack;
pub mod sound;

use pixbots_build::character::Sheet;
use pixbots_build::cutscene::{parse_scene, Step};
use pixbots_build::motion::Clip;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// What `check` found: errors stop a release, notes are only worth knowing.
#[derive(Debug, Default)]
pub struct Report {
    pub errors: Vec<String>,
    pub notes: Vec<String>,
    pub scenes: usize,
    pub sheets: usize,
    pub clips: usize,
}

impl Report {
    pub fn ok(&self) -> bool {
        self.errors.is_empty()
    }
}

fn json_files(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> =
        std::fs::read_dir(dir).map(|d| d.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect()).unwrap_or_default();
    v.sort();
    v
}

/// The step's actor, if it names one.
fn step_actor(s: &Step) -> Option<&str> {
    match s {
        Step::Enter { actor, .. }
        | Step::Move { actor, .. }
        | Step::Exit { actor, .. }
        | Step::Say { actor, .. }
        | Step::Shake { actor, .. }
        | Step::Flip { actor }
        | Step::Motion { actor, .. }
        | Step::Play { actor, .. } => Some(actor),
        Step::Wait { .. } | Step::Shot { .. } => None,
    }
}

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

/// What is wrong with a brought song, if anything.
fn check_midi(f: &Path) -> Option<String> {
    if f.to_string_lossy().ends_with(".instruments.json") {
        let e = std::fs::read_to_string(f).map_err(|e| e.to_string()).and_then(|t| pixbots_audio::instruments::parse(&t)).err();
        return e.map(|e| format!("{}: {e}", f.display()));
    }
    if f.extension().is_none_or(|x| x != "mid") {
        return None;
    }
    let large = std::fs::metadata(f).is_ok_and(|m| m.len() > pixbots_audio::midi::MAX_BYTES as u64);
    let e = if large { Some("too large".to_string()) } else { std::fs::read(f).map_err(|e| e.to_string()).and_then(|b| pixbots_audio::midi::parse(&b)).err() };
    e.map(|e| format!("{}: {e}", f.display()))
}

/// Every problem in a mod folder, songs included.
pub fn check_mod(dir: &Path) -> Vec<String> {
    let mut problems = pixbots_build::modcheck::check_mod(dir);
    let mut files = Vec::new();
    walk(dir, &mut files);
    problems.extend(files.iter().filter_map(|f| check_midi(f)));
    problems
}

/// Every data file under `config/` through the parser the game uses for its kind (the same check a mod gets), so a new kind of file cannot
/// slip past the tool. `config/g` is Pixbots-G's reference data, not the game's format.
fn check_all(root: &Path, r: &mut Report) {
    let config = root.join("config");
    let mut files = Vec::new();
    walk(&config, &mut files);
    for f in files {
        let Ok(rel) = f.strip_prefix(&config) else { continue };
        let rel = format!("config/{}", rel.to_string_lossy().replace('\\', "/"));
        // the scenes, sheets and clips have their own, fuller, checks
        if rel.starts_with("config/g/") || rel.starts_with("config/cutscenes/") || rel.starts_with("config/characters/") {
            continue;
        }
        if let Some(e) = check_midi(&f) {
            r.errors.push(e);
        }
        if rel.ends_with(".json") {
            if let Some(e) = std::fs::read_to_string(&f).map_err(|e| e.to_string()).map_or_else(Some, |t| pixbots_build::modcheck::check_file(&rel, &t)) {
                r.errors.push(format!("{}: {e}", f.display()));
            }
        }
    }
}

/// Check everything under `root` (the game's folder): every cutscene parses and names only its own actors and clips that exist; every character sheet and clip
/// parses; every story beat that names a scene names a file that exists.
pub fn check(root: &Path) -> Report {
    let mut r = Report::default();
    check_all(root, &mut r);
    let chars = root.join("config/characters");
    // character sheets and clips
    let mut clip_names: Vec<(String, String)> = Vec::new();
    let mut sheet_ids: Vec<String> = Vec::new();
    if let Ok(dirs) = std::fs::read_dir(&chars) {
        let mut dirs: Vec<PathBuf> = dirs.flatten().map(|d| d.path()).filter(|p| p.is_dir()).collect();
        dirs.sort();
        for d in dirs {
            let id = d.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let sheet = d.join("sheet.json");
            if sheet.exists() {
                r.sheets += 1;
                match std::fs::read_to_string(&sheet).map_err(|e| e.to_string()).and_then(|t| Sheet::parse(&t)) {
                    Ok(s) if s.id != id => r.errors.push(format!("{}: the sheet's id {:?} is not its folder's name {id:?}", sheet.display(), s.id)),
                    Ok(_) => sheet_ids.push(id.clone()),
                    Err(e) => r.errors.push(format!("{}: {e}", sheet.display())),
                }
            }
            for f in json_files(&d.join("clips")) {
                r.clips += 1;
                match std::fs::read_to_string(&f).map_err(|e| e.to_string()).and_then(|t| Clip::parse(&t)) {
                    Ok(c) => {
                        let stem = f.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                        if c.name != stem {
                            r.errors.push(format!("{}: the clip is named {:?} but its file is {stem:?}", f.display(), c.name));
                        }
                        clip_names.push((id.clone(), c.name));
                    }
                    Err(e) => r.errors.push(format!("{}: {e}", f.display())),
                }
            }
        }
    }
    // cutscenes
    for f in json_files(&root.join("config/cutscenes")) {
        r.scenes += 1;
        let text = match std::fs::read_to_string(&f) {
            Ok(t) => t,
            Err(e) => {
                r.errors.push(format!("{}: {e}", f.display()));
                continue;
            }
        };
        let scene = match parse_scene(&text) {
            Ok(s) => s,
            Err(e) => {
                r.errors.push(format!("{}: {e}", f.display()));
                continue;
            }
        };
        for (i, s) in scene.steps.iter().enumerate() {
            if let Some(a) = step_actor(s).filter(|a| !a.is_empty()) {
                if !scene.actors.iter().any(|d| d.id == a) {
                    r.errors.push(format!("{}: step {} names the actor {a:?}, who is not in the scene", f.display(), i + 1));
                }
            }
            if let Step::Play { actor, clip, .. } = s {
                if !clip_names.iter().any(|(a, c)| a == actor && c == clip) {
                    r.errors.push(format!("{}: step {} plays the clip {clip:?}, which {actor:?} does not have", f.display(), i + 1));
                }
            }
        }
        for a in &scene.actors {
            if !sheet_ids.contains(&a.id) {
                r.notes.push(format!("{}: {:?} has no character sheet (the stage's defaults apply)", f.display(), a.id));
            }
        }
    }
    // story beats
    let beats = root.join("config/story/beats.json");
    if beats.exists() {
        match std::fs::read_to_string(&beats).map_err(|e| e.to_string()).and_then(|t| pixbots_build::story::parse(&t)) {
            Ok(d) => {
                for b in d.beats.iter().filter(|b| !b.scene.is_empty()) {
                    if !root.join(&b.scene).exists() {
                        r.errors.push(format!("{}: wave {} names the scene {}, which does not exist", beats.display(), b.wave, b.scene));
                    }
                }
            }
            Err(e) => r.errors.push(format!("{}: {e}", beats.display())),
        }
    }
    r
}

/// Save a scene the safe way: refuse text the game would not parse, keep the old file as `<name>.bak`, write pretty-printed JSON. Returns the bytes written.
pub fn save_scene(path: &Path, scene: &Value) -> Result<usize, String> {
    let text = serde_json::to_string_pretty(scene).map_err(|e| e.to_string())?;
    parse_scene(&text).map_err(|e| format!("refusing to save: the game would not read it ({e})"))?;
    write_with_backup(path, &text)
}

/// Save a clip the same way (refused unless it parses as a clip).
pub fn save_clip(path: &Path, clip: &Clip) -> Result<usize, String> {
    let text = serde_json::to_string_pretty(&clip.to_json()).map_err(|e| e.to_string())?;
    Clip::parse(&text).map_err(|e| format!("refusing to save: {e}"))?;
    write_with_backup(path, &text)
}

/// Save a character sheet the same way.
pub fn save_sheet(path: &Path, sheet: &Sheet) -> Result<usize, String> {
    let text = serde_json::to_string_pretty(&sheet.to_json()).map_err(|e| e.to_string())?;
    Sheet::parse(&text).map_err(|e| format!("refusing to save: {e}"))?;
    write_with_backup(path, &text)
}

fn write_with_backup(path: &Path, text: &str) -> Result<usize, String> {
    if path.exists() {
        let bak = path.with_extension("json.bak");
        std::fs::copy(path, &bak).map_err(|e| format!("{}: {e}", bak.display()))?;
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::write(path, format!("{text}\n")).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(text.len() + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("pixbots_tools_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn put(root: &Path, rel: &str, text: &str) {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    #[test]
    fn the_checker_finds_each_deliberate_fault_and_names_the_file() {
        let d = scratch("faults");
        put(&d, "config/cutscenes/ok.json", r#"{"actors":{"frank":{}},"steps":[{"cmd":"enter","actor":"frank"},{"cmd":"play","actor":"frank","clip":"nod"}]}"#);
        put(&d, "config/cutscenes/ghost.json", r#"{"actors":{"frank":{}},"steps":[{"cmd":"say","actor":"nobody","text":"hi"}]}"#);
        put(&d, "config/cutscenes/broken.json", "{ not json");
        put(&d, "config/characters/frank/sheet.json", r#"{"id":"frank"}"#);
        put(&d, "config/characters/frank/clips/nod.json", r#"{"name":"nod","length":1,"tracks":[{"channel":"y","keys":[{"t":0,"v":0}]}]}"#);
        put(&d, "config/characters/frank/clips/bad.json", r#"{"name":"bad","length":1,"tracks":[{"channel":"zoom","keys":[]}]}"#);
        put(&d, "config/characters/mia/sheet.json", r#"{"id":"someone_else"}"#);
        let r = check(&d);
        let all = r.errors.join("\n");
        assert!(all.contains("ghost.json") && all.contains("nobody"), "{all}");
        assert!(all.contains("broken.json"), "{all}");
        assert!(all.contains("bad.json") && all.contains("zoom"), "{all}");
        assert!(all.contains("mia") && all.contains("someone_else"), "{all}");
        assert!(!all.contains("ok.json"), "the good scene passes (its clip exists): {all}");
        assert_eq!((r.scenes, r.sheets, r.clips), (3, 2, 2));
        assert!(!r.ok());
    }

    #[test]
    fn a_missing_clip_is_an_error_and_a_missing_sheet_only_a_note() {
        let d = scratch("clip");
        put(&d, "config/cutscenes/a.json", r#"{"actors":{"frank":{}},"steps":[{"cmd":"play","actor":"frank","clip":"missing"}]}"#);
        let r = check(&d);
        assert!(r.errors.iter().any(|e| e.contains("missing")));
        assert!(r.notes.iter().any(|n| n.contains("no character sheet")));
    }

    #[test]
    fn saving_keeps_a_backup_and_refuses_what_the_game_would_not_read() {
        let d = scratch("save");
        let p = d.join("s.json");
        let scene: Value = serde_json::from_str(r#"{"actors":{"a":{}},"steps":[{"cmd":"wait","duration":1}]}"#).unwrap();
        save_scene(&p, &scene).unwrap();
        assert!(!d.join("s.json.bak").exists(), "nothing to back up the first time");
        let mut changed = scene.clone();
        changed["steps"][0]["duration"] = Value::from(2);
        save_scene(&p, &changed).unwrap();
        assert!(d.join("s.json.bak").exists());
        let reread: Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
        assert_eq!(reread, changed, "load, save, load: equal");
        let bad: Value = serde_json::from_str(r#"{"actors":{}}"#).unwrap(); // no steps
        assert!(save_scene(&p, &bad).unwrap_err().contains("refusing"));
        let after: Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
        assert_eq!(after, changed, "a refused save leaves the file alone");
    }

    #[test]
    fn the_games_own_config_passes() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let r = check(&root);
        assert!(r.ok(), "{:#?}", r.errors);
        assert!(r.scenes > 20 && r.clips >= 2 && r.sheets >= 1);
    }
}
