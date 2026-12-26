//! The editing operations the windows call, kept apart from drawing so they are tested without a window. They work on the same JSON the game reads: a scene stays a
//! `serde_json::Value` (so fields the tool does not know survive a save), a clip is the game's `Clip`.

use pixbots_build::motion::{Clip, Ease, Key, Track, CHANNELS};
use serde_json::{json, Value};

/// A new step of `cmd` with sensible fields (the game's defaults, so it plays as soon as it is added).
pub fn new_step(cmd: &str, actor: &str) -> Value {
    match cmd {
        "enter" => json!({"cmd": "enter", "actor": actor, "from": [-0.1, 0.62], "to": [0.3, 0.62], "duration": 0.8}),
        "move" => json!({"cmd": "move", "actor": actor, "to": [0.5, 0.62], "duration": 0.6}),
        "exit" => json!({"cmd": "exit", "actor": actor, "to": [1.1, 0.62], "duration": 0.8}),
        "say" => json!({"cmd": "say", "actor": actor, "name": actor, "text": "...", "auto": 3.0}),
        "shake" => json!({"cmd": "shake", "actor": actor, "duration": 0.35, "strength": 4.0}),
        "flip" => json!({"cmd": "flip", "actor": actor}),
        "wait" => json!({"cmd": "wait", "duration": 1.0}),
        "shot" => json!({"cmd": "shot", "name": "wide", "glide": 0.0}), // glide 0: an instant cut
        "play" => json!({"cmd": "play", "actor": actor, "clip": ""}),
        k => json!({"cmd": k, "actor": actor, "duration": 0.6}), // jump, bounce, vibrate, sway: the game fills amount and rate
    }
}

/// Every command the tool can add.
pub const COMMANDS: [&str; 13] = ["enter", "move", "exit", "say", "shake", "flip", "wait", "shot", "jump", "bounce", "vibrate", "sway", "play"];

fn steps_mut(scene: &mut Value) -> Result<&mut Vec<Value>, String> {
    scene.get_mut("steps").and_then(|s| s.as_array_mut()).ok_or_else(|| "the scene has no steps".to_string())
}

/// Insert a step at `at` (clamped to the end).
pub fn add_step(scene: &mut Value, at: usize, step: Value) -> Result<usize, String> {
    let steps = steps_mut(scene)?;
    let at = at.min(steps.len());
    steps.insert(at, step);
    Ok(at)
}

pub fn delete_step(scene: &mut Value, at: usize) -> Result<(), String> {
    let steps = steps_mut(scene)?;
    if at >= steps.len() {
        return Err(format!("no step {}", at + 1));
    }
    steps.remove(at);
    Ok(())
}

/// Move step `at` by `by` places (negative is earlier); returns where it ended up.
pub fn move_step(scene: &mut Value, at: usize, by: i32) -> Result<usize, String> {
    let steps = steps_mut(scene)?;
    if at >= steps.len() {
        return Err(format!("no step {}", at + 1));
    }
    let to = (at as i32 + by).clamp(0, steps.len() as i32 - 1) as usize;
    let s = steps.remove(at);
    steps.insert(to, s);
    Ok(to)
}

pub fn set_field(scene: &mut Value, at: usize, key: &str, v: Value) -> Result<(), String> {
    let steps = steps_mut(scene)?;
    let s = steps.get_mut(at).ok_or_else(|| format!("no step {}", at + 1))?;
    s[key] = v;
    Ok(())
}

/// A one-line summary of a step for the list.
pub fn describe(step: &Value) -> String {
    let cmd = step.get("cmd").and_then(|c| c.as_str()).unwrap_or("?");
    let actor = step.get("actor").and_then(|c| c.as_str()).unwrap_or("");
    match cmd {
        "say" => format!("{actor} says: {}", step.get("text").and_then(|t| t.as_str()).unwrap_or("")),
        "wait" => format!("wait {}s", step.get("duration").and_then(|t| t.as_f64()).unwrap_or(0.0)),
        "shot" => format!("camera: {}", step.get("name").and_then(|t| t.as_str()).unwrap_or("")),
        "play" => format!("{actor} plays {}", step.get("clip").and_then(|t| t.as_str()).unwrap_or("")),
        c => format!("{actor} {c}"),
    }
}

/// A fresh clip with one track and a rest key at each end.
pub fn new_clip(name: &str) -> Clip {
    Clip { name: name.to_string(), length: 1.0, looping: false, tracks: vec![new_track("y", 1.0)] }
}

pub fn new_track(channel: &str, length: f32) -> Track {
    let rest = if channel == "squash" { 1.0 } else { 0.0 };
    Track { channel: channel.to_string(), keys: vec![Key { t: 0.0, v: rest, ease: Ease::Smooth }, Key { t: length, v: rest, ease: Ease::Linear }] }
}

/// Add a track for `channel` (refused if the clip has one already or the channel is unknown).
pub fn add_track(clip: &mut Clip, channel: &str) -> Result<(), String> {
    if !CHANNELS.contains(&channel) {
        return Err(format!("unknown channel {channel:?}"));
    }
    if clip.tracks.iter().any(|t| t.channel == channel) {
        return Err(format!("the clip already has a {channel} track"));
    }
    let len = clip.length;
    clip.tracks.push(new_track(channel, len));
    Ok(())
}

/// Add a key to a track (replacing one at the same time), keeping the keys in order; returns its index.
pub fn add_key(clip: &mut Clip, track: usize, t: f32, v: f32) -> Result<usize, String> {
    let len = clip.length;
    let tr = clip.tracks.get_mut(track).ok_or("no such track")?;
    let t = t.clamp(0.0, len);
    if let Some(i) = tr.keys.iter().position(|k| (k.t - t).abs() < 1e-4) {
        tr.keys[i].v = v;
        return Ok(i);
    }
    tr.keys.push(Key { t, v, ease: Ease::Smooth });
    tr.keys.sort_by(|a, b| a.t.total_cmp(&b.t));
    Ok(tr.keys.iter().position(|k| (k.t - t).abs() < 1e-4).unwrap_or(0))
}

/// Move a key to a new time and value (clamped into the clip); returns its new index.
pub fn move_key(clip: &mut Clip, track: usize, key: usize, t: f32, v: f32) -> Result<usize, String> {
    let len = clip.length;
    let tr = clip.tracks.get_mut(track).ok_or("no such track")?;
    let mut k = *tr.keys.get(key).ok_or("no such key")?;
    k.t = t.clamp(0.0, len);
    k.v = v;
    tr.keys.remove(key);
    tr.keys.push(k);
    tr.keys.sort_by(|a, b| a.t.total_cmp(&b.t));
    Ok(tr.keys.iter().position(|x| x.t == k.t && x.v == k.v).unwrap_or(0))
}

pub fn delete_key(clip: &mut Clip, track: usize, key: usize) -> Result<(), String> {
    let tr = clip.tracks.get_mut(track).ok_or("no such track")?;
    if key >= tr.keys.len() {
        return Err("no such key".into());
    }
    tr.keys.remove(key);
    Ok(())
}

/// Change a clip's length; keys past the new end are pulled back onto it.
pub fn set_length(clip: &mut Clip, length: f32) {
    clip.length = length.max(0.05);
    for tr in clip.tracks.iter_mut() {
        for k in tr.keys.iter_mut() {
            k.t = k.t.min(clip.length);
        }
    }
}

/// What a JSON editor does to a value at a path (keys and indices from the root).
#[derive(Clone, Debug, PartialEq)]
pub enum Seg {
    Key(String),
    Idx(usize),
}

pub fn at_mut<'a>(root: &'a mut Value, path: &[Seg]) -> Option<&'a mut Value> {
    let mut cur = root;
    for seg in path {
        cur = match seg {
            Seg::Key(k) => cur.get_mut(k)?,
            Seg::Idx(i) => cur.get_mut(*i)?,
        };
    }
    Some(cur)
}

/// Set the value at `path`.
pub fn set_at(root: &mut Value, path: &[Seg], v: Value) -> Result<(), String> {
    *at_mut(root, path).ok_or("no such place")? = v;
    Ok(())
}

/// Append to the array at `path` a copy of its last element (or `null` when it is empty); returns the new index.
pub fn push_at(root: &mut Value, path: &[Seg]) -> Result<usize, String> {
    let a = at_mut(root, path).and_then(|v| v.as_array_mut()).ok_or("not an array")?;
    let item = a.last().cloned().unwrap_or(Value::Null);
    a.push(item);
    Ok(a.len() - 1)
}

/// Remove the array item or object key at `path`.
pub fn remove_at(root: &mut Value, path: &[Seg]) -> Result<(), String> {
    let (last, parent) = path.split_last().ok_or("cannot remove the root")?;
    let p = at_mut(root, parent).ok_or("no such place")?;
    match (last, p) {
        (Seg::Idx(i), Value::Array(a)) if *i < a.len() => {
            a.remove(*i);
            Ok(())
        }
        (Seg::Key(k), Value::Object(o)) => o.remove(k).map(|_| ()).ok_or_else(|| "no such key".to_string()),
        _ => Err("nothing there to remove".into()),
    }
}

/// Add a key (with `null`) to the object at `path`.
pub fn add_key_at(root: &mut Value, path: &[Seg], key: &str) -> Result<(), String> {
    let o = at_mut(root, path).and_then(|v| v.as_object_mut()).ok_or("not an object")?;
    if o.contains_key(key) {
        return Err(format!("{key} is already there"));
    }
    o.insert(key.to_string(), Value::Null);
    Ok(())
}

/// A short label for a value in a tree row.
pub fn summary(v: &Value) -> String {
    match v {
        Value::Object(o) => format!("{{{} keys}}", o.len()),
        Value::Array(a) => format!("[{} items]", a.len()),
        Value::String(s) => format!("\"{}\"", s.chars().take(40).collect::<String>()),
        other => other.to_string(),
    }
}

/// Save a JSON config file the safe way for any kind: refused unless the game's parser for that kind accepts it (`modcheck::check_file`), the old file kept as
/// `.bak`, pretty-printed. `rel` is the file's path under the game's folder (such as `config/tables/enemy_roles.json`); `path` is where it is written.
pub fn save_config(rel: &str, path: &std::path::Path, v: &Value) -> Result<usize, String> {
    let text = serde_json::to_string_pretty(v).map_err(|e| e.to_string())?;
    if let Some(e) = pixbots_build::modcheck::check_file(rel, &text) {
        return Err(format!("refusing to save: the game would not read it ({e})"));
    }
    if rel.ends_with("enemy_roles.json") {
        pixbots_build::tables::check_roles(&text).map_err(|e| format!("refusing to save: {e}"))?;
    }
    if path.exists() {
        std::fs::copy(path, path.with_extension("json.bak")).map_err(|e| e.to_string())?;
    }
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    std::fs::write(path, format!("{text}\n")).map_err(|e| e.to_string())?;
    Ok(text.len() + 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pixbots_build::cutscene::parse_scene;

    fn scene() -> Value {
        json!({"actors": {"frank": {}}, "steps": [new_step("enter", "frank"), new_step("say", "frank"), new_step("wait", "")]})
    }

    #[test]
    fn steps_are_added_moved_edited_and_deleted_and_the_scene_still_parses() {
        let mut s = scene();
        add_step(&mut s, 1, new_step("jump", "frank")).unwrap();
        add_step(&mut s, 99, new_step("play", "frank")).unwrap();
        assert_eq!(s["steps"].as_array().unwrap().len(), 5);
        assert_eq!(move_step(&mut s, 1, 2).unwrap(), 3);
        assert_eq!(describe(&s["steps"][1]), "frank says: ...");
        set_field(&mut s, 1, "text", Value::from("Hello, kid.")).unwrap();
        assert_eq!(describe(&s["steps"][1]), "frank says: Hello, kid.");
        delete_step(&mut s, 0).unwrap();
        assert!(delete_step(&mut s, 40).is_err());
        let parsed = parse_scene(&s.to_string()).unwrap();
        assert_eq!(parsed.steps.len(), 4);
        for c in COMMANDS {
            assert!(
                parse_scene(&json!({"actors": {"frank": {}}, "steps": [new_step(c, "frank")]}).to_string()).unwrap().steps.len() == 1,
                "{c} parses as a step"
            );
        }
    }

    #[test]
    fn clip_keys_are_added_moved_and_deleted_in_order() {
        let mut c = new_clip("hop");
        let i = add_key(&mut c, 0, 0.5, 4.0).unwrap();
        assert_eq!(c.tracks[0].keys[i].v, 4.0);
        assert_eq!(c.tracks[0].keys.len(), 3);
        add_key(&mut c, 0, 0.5, 5.0).unwrap();
        assert_eq!(c.tracks[0].keys.len(), 3, "a key at the same time is replaced");
        let j = move_key(&mut c, 0, 1, 0.9, 2.0).unwrap();
        assert!(c.tracks[0].keys[j].t == 0.9 && c.tracks[0].keys.windows(2).all(|w| w[0].t <= w[1].t));
        delete_key(&mut c, 0, j).unwrap();
        assert_eq!(c.tracks[0].keys.len(), 2);
        add_track(&mut c, "tilt").unwrap();
        assert!(add_track(&mut c, "tilt").is_err() && add_track(&mut c, "zoom").is_err());
        set_length(&mut c, 0.4);
        assert!(c.tracks.iter().flat_map(|t| &t.keys).all(|k| k.t <= 0.4));
        assert_eq!(Clip::parse(&c.to_json().to_string()).unwrap(), c, "what the windows build is what the game parses");
    }

    #[test]
    fn the_generic_json_editor_sets_pushes_removes_and_adds_keys() {
        let mut v = json!({"roles": [{"name": "a", "n": 1}], "x": {"y": 2}});
        let n = [Seg::Key("roles".into()), Seg::Idx(0), Seg::Key("n".into())];
        set_at(&mut v, &n, Value::from(5)).unwrap();
        assert_eq!(v["roles"][0]["n"], 5);
        assert_eq!(push_at(&mut v, &[Seg::Key("roles".into())]).unwrap(), 1);
        assert_eq!(v["roles"][1]["name"], "a", "a copy of the last item");
        remove_at(&mut v, &[Seg::Key("roles".into()), Seg::Idx(0)]).unwrap();
        assert_eq!(v["roles"].as_array().unwrap().len(), 1);
        add_key_at(&mut v, &[Seg::Key("x".into())], "z").unwrap();
        assert!(add_key_at(&mut v, &[Seg::Key("x".into())], "z").is_err());
        remove_at(&mut v, &[Seg::Key("x".into()), Seg::Key("y".into())]).unwrap();
        assert!(v["x"].get("y").is_none() && v["x"]["z"].is_null());
        assert!(remove_at(&mut v, &[]).is_err() && set_at(&mut v, &[Seg::Key("nope".into())], Value::Null).is_err());
        assert_eq!(summary(&v["roles"]), "[1 items]");
    }

    #[test]
    fn saving_a_config_is_refused_unless_the_game_would_read_it() {
        let d = std::env::temp_dir().join(format!("pixbots_saveconf_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let p = d.join("config/cutscenes/a.json");
        assert!(save_config("config/cutscenes/a.json", &p, &json!({"actors": {}})).is_err(), "no steps");
        assert!(!p.exists());
        save_config("config/cutscenes/a.json", &p, &json!({"actors": {}, "steps": []})).unwrap();
        save_config("config/cutscenes/a.json", &p, &json!({"actors": {}, "steps": [{"cmd": "wait"}]})).unwrap();
        assert!(p.with_extension("json.bak").exists());
        let tables = d.join("config/tables/enemy_roles.json");
        assert!(save_config("config/tables/enemy_roles.json", &tables, &json!({"roles": []})).is_err(), "a role table needs its five roles");
        let _ = std::fs::remove_dir_all(&d);
    }
}
