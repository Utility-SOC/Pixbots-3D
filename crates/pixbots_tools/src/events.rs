//! Story events: a scene that plays after a wave is cleared (a beat in `config/story/beats.json` pointing at a scene in `config/cutscenes/`).
//! The Events tab lists them and makes new ones in one step, and the Scenes tab uses `generated`/`detach` so an edit is never overwritten by
//! `tools/story_scenes.py` or `tools/rep_scenes.py` (they leave a scene alone once it says it was edited here).

use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// One event as the Events tab shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub wave: u32,
    pub title: String,
    pub kind: String,
    pub scene: String,
    /// The scene file exists.
    pub found: bool,
}

/// Every event in the beats file, by wave.
pub fn list(root: &Path) -> Result<Vec<Event>, String> {
    let v = read_beats(root)?;
    let mut out: Vec<Event> = v["beats"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|b| {
                    // a rep's visit has no fixed scene: the shop picks rep_<maker>_<mood>.json by how stocked his bay is; show the friendly one
                    let scene = match (b["scene"].as_str(), b["maker"].as_str()) {
                        (Some(s), _) if !s.is_empty() => s.to_string(),
                        (_, Some(m)) => format!("config/cutscenes/rep_{m}_friendly.json"),
                        _ => String::new(),
                    };
                    Event {
                        wave: b["wave"].as_u64().unwrap_or(0) as u32,
                        title: b["title"].as_str().unwrap_or("").into(),
                        kind: b["kind"].as_str().unwrap_or("").into(),
                        found: !scene.is_empty() && root.join(&scene).exists(),
                        scene,
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by_key(|e| e.wave);
    Ok(out)
}

fn read_beats(root: &Path) -> Result<Value, String> {
    let p = root.join("config/story/beats.json");
    let t = std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
    serde_json::from_str(&t).map_err(|e| format!("{}: {e}", p.display()))
}

/// A file-name-safe word from a title ("Closing Time!" -> "closing_time").
pub fn slug(title: &str) -> String {
    let s: String = title.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    let s = s.split('_').filter(|w| !w.is_empty()).collect::<Vec<_>>().join("_");
    if s.is_empty() {
        "event".into()
    } else {
        s.chars().take(40).collect()
    }
}

/// A starter scene: the window, then Frank at the counter with one line to replace, and out.
pub fn starter_scene(wave: u32, title: &str) -> Value {
    json!({
        "_comment": format!("Made in the modtools: wave {wave}, {title}. Edit it here; the generators never touch it."),
        "background": {"scene": "shop"},
        "actors": {"frank": {"scale": 5, "placeholder_color": "#4d8bd4"}},
        "steps": [
            {"cmd": "shot", "name": "window"},
            {"cmd": "wait", "duration": 1.5},
            {"cmd": "shot", "name": "two"},
            {"cmd": "enter", "actor": "frank", "from": [-0.1, 0.62], "to": [0.3, 0.62], "duration": 1.0},
            {"cmd": "say", "actor": "frank", "name": "Frank", "text": "(Frank's line here.)", "auto": 3.0},
            {"cmd": "exit", "actor": "frank", "to": [-0.1, 0.62], "duration": 0.9}
        ]
    })
}

/// Make a new event: a starter scene at `config/cutscenes/event_<wave>_<slug>.json` and a beat for it, both saved the safe way (checked by the
/// game's own parsers, `.bak` kept). Refuses a wave that already has an event, or a scene file that already exists. Returns the scene's path.
pub fn create(root: &Path, wave: u32, title: &str) -> Result<PathBuf, String> {
    let title = title.trim();
    if wave == 0 {
        return Err("an event needs a wave of 1 or more".into());
    }
    if title.is_empty() {
        return Err("give the event a title".into());
    }
    let mut beats = read_beats(root)?;
    if let Some(e) = list(root)?.into_iter().find(|e| e.wave == wave) {
        return Err(format!("wave {wave} already has \"{}\" ({}): pick another wave, or open that one", e.title, e.scene));
    }
    let rel = format!("config/cutscenes/event_{wave}_{}.json", slug(title));
    let path = root.join(&rel);
    if path.exists() {
        return Err(format!("{rel} already exists"));
    }
    crate::save_scene(&path, &starter_scene(wave, title))?;
    let beat = json!({"wave": wave, "tier": "scene", "channel": "cinematic", "kind": "event", "scene": rel, "title": title, "summary": ""});
    beats["beats"].as_array_mut().ok_or("the beats file has no beats list")?.push(beat);
    if let Err(e) = crate::edit::save_config("config/story/beats.json", &root.join("config/story/beats.json"), &beats) {
        let _ = std::fs::remove_file(&path); // no orphan scene
        return Err(e);
    }
    Ok(path)
}

/// The generator that made this scene, if a generator did (its `_comment` starts with GENERATED).
pub fn generated(scene: &Value) -> Option<String> {
    let c = scene["_comment"].as_str()?;
    c.starts_with("GENERATED").then(|| c.split(':').next().unwrap_or(c).trim_start_matches("GENERATED by ").to_string())
}

/// Mark a generated scene as edited here, so its generator leaves it alone from now on.
pub fn detach(scene: &mut Value) {
    if let Some(g) = generated(scene) {
        scene["_comment"] = Value::from(format!("Edited in the modtools (first made by {g}); the generator leaves this file alone now."));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> PathBuf {
        let r = std::env::temp_dir().join(format!("pixbots-events-test-{}-{}", std::process::id(), rand_tag()));
        std::fs::create_dir_all(r.join("config/story")).unwrap();
        std::fs::create_dir_all(r.join("config/cutscenes")).unwrap();
        let real = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config/story/beats.json");
        std::fs::copy(real, r.join("config/story/beats.json")).unwrap();
        r
    }

    fn rand_tag() -> u64 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() as u64
    }

    #[test]
    fn a_new_event_makes_a_scene_the_game_reads_and_a_beat_that_points_at_it() {
        let r = root();
        let n = list(&r).unwrap().len();
        let p = create(&r, 7, "The Leaky Roof!").unwrap();
        assert!(p.ends_with("event_7_the_leaky_roof.json"));
        let text = std::fs::read_to_string(&p).unwrap();
        pixbots_build::cutscene::parse_scene(&text).expect("the game reads the new scene");
        let ev = list(&r).unwrap();
        assert_eq!(ev.len(), n + 1);
        let e = ev.iter().find(|e| e.wave == 7).unwrap();
        assert!(e.found && e.title == "The Leaky Roof!" && e.kind == "event");
        pixbots_build::story::parse(&std::fs::read_to_string(r.join("config/story/beats.json")).unwrap()).expect("the game reads the beats");
        assert!(create(&r, 7, "Again").unwrap_err().contains("already has"), "one event a wave");
        assert!(create(&r, 5, "Clash").unwrap_err().contains("Opening Day"), "a wave the story already uses is named");
        assert!(create(&r, 0, "x").is_err() && create(&r, 8, "  ").is_err());
        let rep = ev.iter().find(|e| e.wave == 40).unwrap();
        assert!(rep.scene.ends_with("rep_farsight_friendly.json"), "a rep's visit opens his friendly scene: {}", rep.scene);
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn a_generated_scene_is_marked_edited_when_saved_here() {
        let mut s = json!({"_comment": "GENERATED by tools/story_scenes.py from config/story/scenes.json: edit that, not this. Wave 25.", "steps": []});
        assert_eq!(generated(&s).as_deref(), Some("tools/story_scenes.py from config/story/scenes.json"));
        detach(&mut s);
        assert!(generated(&s).is_none() && s["_comment"].as_str().unwrap().contains("Edited in the modtools"));
        assert!(generated(&starter_scene(3, "x")).is_none());
        assert_eq!(slug("Closing Time!"), "closing_time");
        assert_eq!(slug("!!!"), "event");
    }
}
