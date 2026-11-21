//! Cutscenes: the data model and timeline player. The format is Pixbots-G's scene JSON (`config/cutscenes/*.json`: `actors` and `steps` of
//! `enter`, `move`, `exit`, `say`, `shake`, `flip`, `wait`), so G's 27 scenes play unchanged, plus two optional 3D commands:
//! `shot` (pick a named camera) and `cam` (a camera nudge). Positions are normalised viewport coordinates, as in G.
//!
//! The player is pure: `update(dt, advance)` moves time forward and exposes the actors' state and the line being typed. Drawing is the
//! app's job. Nothing here reads a clock.

use serde_json::Value;

/// Typewriter speed (characters per second), as in G.
pub const CPS: f32 = 40.0;

#[derive(Clone, Debug, PartialEq)]
pub struct ActorDef {
    pub id: String,
    pub scale: f32,
    pub colour: [f32; 3],
    /// Which figure to draw instead of the plain suited bell, e.g. `rep:aegis` (a maker's rep, see the app's `reps`); None = a bell in `colour`.
    pub figure: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Enter { actor: String, from: [f32; 2], to: [f32; 2], duration: f32 },
    Move { actor: String, to: [f32; 2], duration: f32 },
    Exit { actor: String, to: [f32; 2], duration: f32 },
    Say { actor: String, name: String, text: String, auto: f32 },
    Shake { actor: String, duration: f32, strength: f32 },
    Flip { actor: String },
    Wait { duration: f32 },
    /// A named camera (3D only): `wide`, `two`, `close`, `low`.
    Shot { name: String },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    pub background: String,
    pub actors: Vec<ActorDef>,
    pub steps: Vec<Step>,
}

fn f2(v: Option<&Value>, default: [f32; 2]) -> [f32; 2] {
    match v.and_then(|v| v.as_array()) {
        Some(a) if a.len() >= 2 => [a[0].as_f64().unwrap_or(default[0] as f64) as f32, a[1].as_f64().unwrap_or(default[1] as f64) as f32],
        _ => default,
    }
}

fn colour(s: &str) -> [f32; 3] {
    let h = s.trim_start_matches('#');
    if h.len() == 6 {
        if let Ok(n) = u32::from_str_radix(h, 16) {
            return [((n >> 16) & 255) as f32 / 255.0, ((n >> 8) & 255) as f32 / 255.0, (n & 255) as f32 / 255.0];
        }
    }
    [0.30, 0.55, 0.83]
}

/// Parse a scene. Unknown commands and fields are ignored; a step without a known `cmd` is skipped (G's player does the same).
pub fn parse_scene(json: &str) -> Result<Scene, String> {
    let v: Value = serde_json::from_str(json).map_err(|e| format!("scene json: {e}"))?;
    let background = v.get("background").and_then(|b| b.get("scene")).and_then(|s| s.as_str()).unwrap_or("shop").to_string();
    let mut actors = Vec::new();
    if let Some(map) = v.get("actors").and_then(|a| a.as_object()) {
        for (id, a) in map {
            actors.push(ActorDef {
                id: id.clone(),
                scale: a.get("scale").and_then(|s| s.as_f64()).unwrap_or(5.0) as f32,
                colour: colour(a.get("placeholder_color").and_then(|c| c.as_str()).unwrap_or("#4d8bd4")),
                figure: a.get("figure").and_then(|f| f.as_str()).map(|f| f.to_string()),
            });
        }
    }
    actors.sort_by(|a, b| a.id.cmp(&b.id)); // JSON objects are unordered; keep the list stable
    let mut steps = Vec::new();
    for s in v.get("steps").and_then(|s| s.as_array()).ok_or("scene has no steps")? {
        let cmd = s.get("cmd").and_then(|c| c.as_str()).unwrap_or("");
        let actor = s.get("actor").and_then(|a| a.as_str()).unwrap_or("").to_string();
        let dur = s.get("duration").and_then(|d| d.as_f64()).unwrap_or(0.6) as f32;
        steps.push(match cmd {
            "enter" => Step::Enter { actor, from: f2(s.get("from"), [-0.1, 0.62]), to: f2(s.get("to"), [0.3, 0.62]), duration: dur },
            "move" => Step::Move { actor, to: f2(s.get("to"), [0.5, 0.62]), duration: dur },
            "exit" => Step::Exit { actor, to: f2(s.get("to"), [1.1, 0.62]), duration: dur },
            "say" => {
                let text = s.get("text").and_then(|t| t.as_str()).unwrap_or("").to_string();
                let name = s.get("name").and_then(|t| t.as_str()).unwrap_or(&actor).to_string();
                let auto = s.get("auto").and_then(|t| t.as_f64()).unwrap_or(0.0) as f32;
                Step::Say { actor, name, text, auto }
            }
            "shake" => Step::Shake { actor, duration: s.get("duration").and_then(|d| d.as_f64()).unwrap_or(0.35) as f32, strength: s.get("strength").and_then(|d| d.as_f64()).unwrap_or(4.0) as f32 },
            "flip" => Step::Flip { actor },
            "wait" => Step::Wait { duration: dur },
            "shot" => Step::Shot { name: s.get("name").and_then(|n| n.as_str()).unwrap_or("wide").to_string() },
            _ => continue,
        });
    }
    Ok(Scene { background, actors, steps })
}

#[derive(Clone, Debug, PartialEq)]
pub struct ActorState {
    pub id: String,
    pub pos: [f32; 2],
    pub visible: bool,
    pub flipped: bool,
    pub shake: f32,
    pub speaking: bool,
}

#[derive(Clone, Debug)]
pub struct Line {
    pub name: String,
    pub text: String,
    /// Characters revealed so far.
    pub shown: usize,
}

pub struct Player {
    scene: Scene,
    step: usize,
    /// Seconds into the current step.
    t: f32,
    /// Where the current movement started.
    from: [f32; 2],
    pub actors: Vec<ActorState>,
    pub line: Option<Line>,
    pub shot: String,
    /// Total seconds played (for slow camera moves).
    pub elapsed: f32,
    pub done: bool,
}

impl Player {
    pub fn new(scene: Scene) -> Player {
        let actors = scene.actors.iter().map(|a| ActorState { id: a.id.clone(), pos: [-0.2, 0.62], visible: false, flipped: false, shake: 0.0, speaking: false }).collect();
        let mut p = Player { scene, step: 0, t: 0.0, from: [0.0; 2], actors, line: None, shot: "two".to_string(), elapsed: 0.0, done: false };
        p.begin_step();
        p
    }

    pub fn scene(&self) -> &Scene {
        &self.scene
    }

    fn actor(&mut self, id: &str) -> Option<&mut ActorState> {
        self.actors.iter_mut().find(|a| a.id == id)
    }

    fn begin_step(&mut self) {
        self.t = 0.0;
        self.line = None;
        for a in self.actors.iter_mut() {
            a.speaking = false;
            a.shake = 0.0;
        }
        let Some(step) = self.scene.steps.get(self.step).cloned() else {
            self.done = true;
            return;
        };
        match step {
            Step::Enter { actor, from, .. } => {
                if let Some(a) = self.actor(&actor) {
                    a.visible = true;
                    a.pos = from;
                }
                self.from = from;
            }
            Step::Move { actor, .. } | Step::Exit { actor, .. } => {
                let start = self.actor(&actor).map(|a| a.pos).unwrap_or([0.5, 0.62]);
                self.from = start;
            }
            Step::Say { actor, name, text, .. } => {
                if let Some(a) = self.actor(&actor) {
                    a.speaking = true;
                }
                self.line = Some(Line { name, text, shown: 0 });
            }
            Step::Flip { actor } => {
                if let Some(a) = self.actor(&actor) {
                    a.flipped = !a.flipped;
                }
            }
            Step::Shot { name } => self.shot = name,
            Step::Shake { .. } | Step::Wait { .. } => {}
        }
    }

    fn finish_step(&mut self) {
        if let Some(Step::Exit { actor, to, .. }) = self.scene.steps.get(self.step).cloned() {
            if let Some(a) = self.actor(&actor) {
                a.pos = to;
                a.visible = false;
            }
        }
        if let Some(Step::Enter { actor, to, .. } | Step::Move { actor, to, .. }) = self.scene.steps.get(self.step).cloned() {
            if let Some(a) = self.actor(&actor) {
                a.pos = to;
            }
        }
        self.step += 1;
        self.begin_step();
    }

    /// Move time on by `dt`. `advance` is a click, Space or Enter: it completes the line being typed, or moves on once it is complete.
    pub fn update(&mut self, dt: f32, advance: bool) {
        if self.done {
            return;
        }
        self.elapsed += dt;
        self.t += dt;
        let Some(step) = self.scene.steps.get(self.step).cloned() else {
            self.done = true;
            return;
        };
        let lerp = |a: [f32; 2], b: [f32; 2], k: f32| {
            let e = k * k * (3.0 - 2.0 * k);
            [a[0] + (b[0] - a[0]) * e, a[1] + (b[1] - a[1]) * e]
        };
        match step {
            Step::Enter { actor, to, duration, .. } | Step::Move { actor, to, duration } | Step::Exit { actor, to, duration } => {
                let k = if duration <= 0.0 { 1.0 } else { (self.t / duration).clamp(0.0, 1.0) };
                let from = self.from;
                if let Some(a) = self.actor(&actor) {
                    a.pos = lerp(from, to, k);
                }
                if k >= 1.0 || advance && false {
                    self.finish_step();
                }
            }
            Step::Say { text, auto, .. } => {
                let total = text.chars().count();
                let typed = ((self.t * CPS) as usize).min(total);
                let mut was_complete = false;
                if let Some(l) = self.line.as_mut() {
                    was_complete = l.shown >= total; // already fully revealed (by typing, or by an earlier click)
                    l.shown = l.shown.max(typed);
                    if advance && !was_complete {
                        l.shown = total; // a click while typing reveals the rest, and is consumed
                    }
                }
                let complete = self.line.as_ref().map_or(true, |l| l.shown >= total);
                if advance && was_complete {
                    self.finish_step();
                } else if complete && auto > 0.0 && self.t >= auto.max(total as f32 / CPS + 0.8) {
                    self.finish_step();
                }
            }
            Step::Shake { actor, duration, strength } => {
                let k = (self.t / duration.max(0.01)).clamp(0.0, 1.0);
                if let Some(a) = self.actor(&actor) {
                    a.shake = strength * (1.0 - k);
                }
                if k >= 1.0 {
                    self.finish_step();
                }
            }
            Step::Wait { duration } => {
                if self.t >= duration {
                    self.finish_step();
                }
            }
            Step::Flip { .. } | Step::Shot { .. } => self.finish_step(),
        }
    }

    /// Skip to the end (Esc).
    pub fn skip(&mut self) {
        self.done = true;
        self.line = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCENE: &str = r##"{"background":{"scene":"shop"},"actors":{"frank":{"scale":5,"placeholder_color":"#4d8bd4"}},
        "steps":[{"cmd":"enter","actor":"frank","from":[-0.1,0.6],"to":[0.3,0.6],"duration":1.0},
                 {"cmd":"say","actor":"frank","name":"Frank","text":"Hello there.","auto":2.0},
                 {"cmd":"flip","actor":"frank"},
                 {"cmd":"shake","actor":"frank","duration":0.4,"strength":4},
                 {"cmd":"shot","name":"close"},
                 {"cmd":"bogus"},
                 {"cmd":"exit","actor":"frank","to":[1.1,0.6],"duration":1.0}]}"##;

    fn run(p: &mut Player, secs: f32) {
        let mut t = 0.0;
        while t < secs && !p.done {
            p.update(1.0 / 60.0, false);
            t += 1.0 / 60.0;
        }
    }

    #[test]
    fn parses_actors_steps_and_skips_unknown_commands() {
        let s = parse_scene(SCENE).unwrap();
        assert_eq!(s.background, "shop");
        assert_eq!(s.actors.len(), 1);
        assert_eq!(s.steps.len(), 6, "the bogus command is skipped");
        assert!((s.actors[0].colour[2] - 0xd4 as f32 / 255.0).abs() < 1e-3);
        assert!(parse_scene("{}").is_err());
    }

    #[test]
    fn an_actor_walks_in_types_a_line_and_walks_out() {
        let mut p = Player::new(parse_scene(SCENE).unwrap());
        assert!(!p.actors[0].visible || p.actors[0].pos[0] < 0.0);
        run(&mut p, 0.5);
        assert!(p.actors[0].visible && p.actors[0].pos[0] > -0.1 && p.actors[0].pos[0] < 0.3, "mid-walk: {:?}", p.actors[0].pos);
        run(&mut p, 0.6);
        let l = p.line.as_ref().expect("speaking now");
        assert!(p.actors[0].speaking && l.shown <= l.text.chars().count());
        run(&mut p, 0.1);
        assert!(p.line.as_ref().unwrap().shown > 0, "typewriter is revealing characters");
        run(&mut p, 10.0);
        assert!(p.done, "the scene ends");
        assert!(!p.actors[0].visible, "and Frank has left");
        assert_eq!(p.shot, "close");
    }

    #[test]
    fn advance_finishes_the_line_then_moves_on() {
        let mut p = Player::new(parse_scene(SCENE).unwrap());
        run(&mut p, 1.05); // arrive and start talking
        p.update(1.0 / 60.0, true); // click while typing: show it all
        let l = p.line.as_ref().unwrap();
        assert_eq!(l.shown, l.text.chars().count());
        p.update(1.0 / 60.0, true); // click again: next step
        assert!(p.line.is_none(), "moved past the line");
    }

    #[test]
    fn skip_ends_it_immediately() {
        let mut p = Player::new(parse_scene(SCENE).unwrap());
        p.skip();
        assert!(p.done);
        p.update(1.0, true);
        assert!(p.done);
    }

    #[test]
    fn the_shipped_scenes_parse_and_finish() {
        let mut files = vec![std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../config/cutscenes/frank_garage_a.json"), std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../config/cutscenes/frank_garage_b.json")];
        if let Some(home) = std::env::var_os("HOME") {
            let g = std::path::PathBuf::from(home).join("pixbots/Pixbots-G/config/cutscenes");
            if let Ok(rd) = std::fs::read_dir(&g) {
                files.extend(rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().map_or(false, |x| x == "json") && p.file_name().map_or(false, |n| n != "manifest.json")));
            }
        }
        let mut n = 0;
        for f in files {
            let Ok(text) = std::fs::read_to_string(&f) else { continue };
            let scene = parse_scene(&text).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
            let mut p = Player::new(scene);
            let mut guard = 0;
            while !p.done && guard < 60 * 600 {
                p.update(1.0 / 60.0, false);
                guard += 1;
            }
            assert!(p.done, "{} finishes by itself", f.display());
            n += 1;
        }
        assert!(n >= 2, "at least our two scenes were found");
    }
}
