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
        "say" => json!({"cmd": "say", "actor": actor, "name": actor, "text": "..."}),
        "shake" => json!({"cmd": "shake", "actor": actor, "duration": 0.35, "strength": 4.0}),
        "flip" => json!({"cmd": "flip", "actor": actor}),
        "wait" => json!({"cmd": "wait", "duration": 1.0}),
        "shot" => json!({"cmd": "shot", "name": "wide"}),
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
            assert!(parse_scene(&json!({"actors": {"frank": {}}, "steps": [new_step(c, "frank")]}).to_string()).unwrap().steps.len() == 1, "{c} parses as a step");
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
}
