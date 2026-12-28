//! Cutscenes: the data model and timeline player. The format is Pixbots-G's scene JSON (`config/cutscenes/*.json`: `actors` and `steps` of
//! `enter`, `move`, `exit`, `say`, `shake`, `flip`, `wait`), so G's 27 scenes play unchanged, plus two optional 3D commands:
//! `shot` (pick a named camera) and `cam` (a camera nudge). Positions are normalised viewport coordinates, as in G.
//!
//! The player is pure: `update(dt, advance)` moves time forward and exposes the actors' state and the line being typed. Drawing is the
//! app's job. Nothing here reads a clock.

use crate::motion::{eval_kind, Clip, Motion, MotionKind};
use serde_json::Value;

/// Typewriter speed (characters per second), as in G: everyone's, unless their voice says otherwise (`cps_for`).
pub const CPS: f32 = 40.0;
/// After a line has finished typing, how long it holds before an automatic line moves on: room for the joke to land (the report, item 21).
pub const REACTION_HOLD: f32 = 1.2;

/// How fast a speaker types (the report, item 21): Frank takes his time, Silas more so, the makers' sales reps rattle along, everyone else at
/// the old speed.
pub fn cps_for(name: &str) -> f32 {
    let n = name.to_ascii_uppercase();
    if n.contains("SILAS") {
        26.0
    } else if n.contains("FRANK") {
        30.0
    } else if n.contains("REP") || n.contains("SALES") || n.contains("ANNOUNCER") {
        46.0
    } else {
        CPS
    }
}

/// A line as it will be typed: its text with `{pause}` (half a second) and `{pause:0.8}` marks taken out, and the second each character appears,
/// with a beat after commas and a longer one after a full stop, a question or an exclamation (a run of dots pauses at its end).
pub fn typing_plan(text: &str, cps: f32) -> (String, Vec<f32>) {
    let mut out = String::new();
    let mut times = Vec::new();
    let mut t = 0.0f32;
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if let Some(mark) = rest.strip_prefix("{pause") {
            if let Some(end) = mark.find('}') {
                t += mark[..end].trim_start_matches(':').trim().parse::<f32>().ok().filter(|p| !p.is_nan()).unwrap_or(0.5).clamp(0.0, 5.0);
                rest = &mark[end + 1..];
                continue;
            }
        }
        rest = &rest[c.len_utf8()..];
        t += 1.0 / cps.max(1.0);
        out.push(c);
        times.push(t);
        let next = rest.chars().next();
        t += match c {
            '.' if next == Some('.') => 0.05,
            '.' | '!' | '?' if !next.is_some_and(|n| n.is_ascii_digit()) => 0.28, // not inside a number like 3.5
            ',' | ';' | ':' => 0.12,
            '…' => 0.4,
            _ => 0.0,
        };
    }
    (out, times)
}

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
    Enter {
        actor: String,
        from: [f32; 2],
        to: [f32; 2],
        duration: f32,
    },
    Move {
        actor: String,
        to: [f32; 2],
        duration: f32,
    },
    Exit {
        actor: String,
        to: [f32; 2],
        duration: f32,
    },
    Say {
        actor: String,
        name: String,
        text: String,
        auto: f32,
    },
    Shake {
        actor: String,
        duration: f32,
        strength: f32,
    },
    Flip {
        actor: String,
    },
    Wait {
        duration: f32,
    },
    /// A named camera (3D only): `wide`, `two`, `close`, `low`.
    /// Cut to a named camera (`config/tables/cameras.json`). A cut is instant, as in film; `glide` > 0 moves the camera there over that many seconds instead.
    Shot {
        name: String,
        glide: f32,
    },
    /// A procedural motion (`jump`, `bounce`, `vibrate`, `sway`; P3.11): `amount` and `rate` as `MotionKind::defaults` when a step gives none.
    Motion {
        actor: String,
        kind: MotionKind,
        duration: f32,
        amount: f32,
        rate: f32,
    },
    /// A named clip of the actor's (`config/characters/<actor>/clips/`) played to its end (or for `duration`, which a looping clip needs).
    Play {
        actor: String,
        clip: String,
        duration: Option<f32>,
    },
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
            "shake" => Step::Shake {
                actor,
                duration: s.get("duration").and_then(|d| d.as_f64()).unwrap_or(0.35) as f32,
                strength: s.get("strength").and_then(|d| d.as_f64()).unwrap_or(4.0) as f32,
            },
            "flip" => Step::Flip { actor },
            "wait" => Step::Wait { duration: dur },
            "shot" => Step::Shot {
                name: s.get("name").and_then(|n| n.as_str()).unwrap_or("wide").to_string(),
                glide: s.get("glide").and_then(|g| g.as_f64()).unwrap_or(0.0).max(0.0) as f32,
            },
            "play" => Step::Play {
                actor,
                clip: s.get("clip").and_then(|n| n.as_str()).unwrap_or("").to_string(),
                duration: s.get("duration").and_then(|d| d.as_f64()).map(|d| d as f32),
            },
            other => match MotionKind::parse(other) {
                Some(kind) => {
                    let (a, r) = kind.defaults();
                    Step::Motion {
                        actor,
                        kind,
                        duration: s.get("duration").and_then(|d| d.as_f64()).unwrap_or(0.6) as f32,
                        amount: s.get("amount").and_then(|d| d.as_f64()).map_or(a, |d| d as f32),
                        rate: s.get("rate").and_then(|d| d.as_f64()).map_or(r, |d| d as f32),
                    }
                }
                None => continue,
            },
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
    /// What a motion step or a clip is doing to the actor now (presentation only).
    pub motion: Motion,
}

#[derive(Clone, Debug)]
pub struct Line {
    pub name: String,
    pub text: String,
    /// Characters revealed so far.
    pub shown: usize,
    /// When each character appears (seconds into the line; `typing_plan`).
    pub times: Vec<f32>,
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
    /// Seconds the camera takes to reach the current shot (0: a cut).
    pub glide: f32,
    /// Total seconds played (for slow camera moves).
    pub elapsed: f32,
    pub done: bool,
    /// Clips by (actor, name).
    clips: Vec<(String, Clip)>,
}

impl Player {
    pub fn new(scene: Scene) -> Player {
        let actors = scene
            .actors
            .iter()
            .map(|a| ActorState { id: a.id.clone(), pos: [-0.2, 0.62], visible: false, flipped: false, shake: 0.0, speaking: false, motion: Motion::default() })
            .collect();
        let mut p = Player {
            scene,
            step: 0,
            t: 0.0,
            from: [0.0; 2],
            actors,
            line: None,
            shot: "two".to_string(),
            glide: 0.0,
            elapsed: 0.0,
            done: false,
            clips: Vec::new(),
        };
        p.begin_step();
        p
    }

    /// Give the player the clips `play` steps may name, each with the actor it belongs to.
    pub fn with_clips(mut self, clips: Vec<(String, Clip)>) -> Player {
        self.clips = clips;
        self
    }

    fn clip_for(&self, actor: &str, name: &str) -> Option<&Clip> {
        self.clips.iter().find(|(a, c)| a == actor && c.name == name).or_else(|| self.clips.iter().find(|(_, c)| c.name == name)).map(|(_, c)| c)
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
            a.motion = Motion::default();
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
                let (text, times) = typing_plan(&text, cps_for(&name));
                self.line = Some(Line { name, text, shown: 0, times });
            }
            Step::Flip { actor } => {
                if let Some(a) = self.actor(&actor) {
                    a.flipped = !a.flipped;
                }
            }
            Step::Shot { name, glide } => {
                self.shot = name;
                self.glide = glide;
            }
            Step::Shake { .. } | Step::Wait { .. } | Step::Motion { .. } | Step::Play { .. } => {}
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
            Step::Say { auto, .. } => {
                let (total, typed, typed_by) = self.line.as_ref().map_or((0, 0, 0.0), |l| {
                    (l.text.chars().count(), l.times.iter().filter(|x| **x <= self.t).count(), l.times.last().copied().unwrap_or(0.0))
                });
                let mut was_complete = false;
                if let Some(l) = self.line.as_mut() {
                    was_complete = l.shown >= total; // already fully revealed (by typing, or by an earlier click)
                    l.shown = l.shown.max(typed);
                    if advance && !was_complete {
                        l.shown = total; // a click while typing reveals the rest, and is consumed
                    }
                }
                let complete = self.line.as_ref().is_none_or(|l| l.shown >= total);
                let read_long_enough = complete && auto > 0.0 && self.t >= auto.max(typed_by + REACTION_HOLD);
                if (advance && was_complete) || read_long_enough {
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
            Step::Motion { actor, kind, duration, amount, rate } => {
                let m = eval_kind(kind, self.t, duration, amount, rate);
                if let Some(a) = self.actor(&actor) {
                    a.motion = m;
                }
                if self.t >= duration {
                    self.finish_step();
                }
            }
            Step::Play { actor, clip, duration } => {
                let found = self.clip_for(&actor, &clip).cloned();
                let len = duration.or(found.as_ref().map(|c| c.length)).unwrap_or(0.0);
                let t = self.t;
                if let (Some(c), Some(a)) = (found.as_ref(), self.actor(&actor)) {
                    a.motion = c.eval(t);
                }
                if self.t >= len {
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
        let mut files = vec![
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../config/cutscenes/frank_garage_a.json"),
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../config/cutscenes/frank_garage_b.json"),
        ];
        {
            let g = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../config/g/cutscenes");
            if let Ok(rd) = std::fs::read_dir(&g) {
                files.extend(
                    rd.filter_map(|e| e.ok())
                        .map(|e| e.path())
                        .filter(|p| p.extension().is_some_and(|x| x == "json") && p.file_name().is_some_and(|n| n != "manifest.json")),
                );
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

    #[test]
    fn motion_and_clip_steps_move_the_actor_and_end() {
        use crate::motion::{Ease, Key, Track};
        let scene = parse_scene(r#"{"actors":{"frank":{}},"steps":[{"cmd":"enter","actor":"frank","from":[0.3,0.6],"to":[0.3,0.6],"duration":0.0},{"cmd":"jump","actor":"frank","duration":1.0,"amount":8},{"cmd":"play","actor":"frank","clip":"nod"},{"cmd":"vibrate","actor":"frank"}]}"#).unwrap();
        assert!(matches!(scene.steps[1], Step::Motion { kind: MotionKind::Jump, amount, .. } if amount == 8.0));
        assert!(matches!(scene.steps[3], Step::Motion { kind: MotionKind::Vibrate, rate, .. } if rate == 24.0), "defaults when a step gives none");
        let nod = Clip {
            name: "nod".into(),
            length: 0.5,
            looping: false,
            tracks: vec![Track {
                channel: "tilt".into(),
                keys: vec![Key { t: 0.0, v: 0.0, ease: Ease::Linear }, Key { t: 0.25, v: 0.3, ease: Ease::Linear }, Key { t: 0.5, v: 0.0, ease: Ease::Linear }],
            }],
        };
        let mut p = Player::new(scene).with_clips(vec![("frank".into(), nod)]);
        let mut peak_y = 0.0f32;
        let mut peak_tilt = 0.0f32;
        let mut t = 0.0;
        while !p.done && t < 6.0 {
            p.update(1.0 / 60.0, false);
            peak_y = peak_y.max(p.actors[0].motion.y);
            peak_tilt = peak_tilt.max(p.actors[0].motion.tilt);
            t += 1.0 / 60.0;
        }
        assert!(p.done && peak_y > 7.0 && peak_tilt > 0.25, "jumped {peak_y}, nodded {peak_tilt}");
        assert_eq!(p.actors[0].motion, Motion::default(), "and rests at the end");
    }
}

#[cfg(test)]
mod typing_tests {
    use super::*;

    #[test]
    fn lines_pause_at_punctuation_and_marks_and_speakers_type_at_their_own_speed() {
        let (text, times) = typing_plan("Hi, Bob.{pause} Bell?", 40.0);
        assert_eq!(text, "Hi, Bob. Bell?", "the mark is taken out");
        assert_eq!(times.len(), text.chars().count());
        let gap = |i: usize| times[i + 1] - times[i];
        assert!((gap(0) - 0.025).abs() < 1e-4, "letters at 40 a second");
        assert!(gap(2) > 0.12, "a beat after the comma");
        assert!(gap(7) > 0.28 + 0.5, "a stop, then the half-second pause");
        let (_, dots) = typing_plan("Well... no", 40.0);
        assert!(dots[5] - dots[4] < 0.1 && dots[7] - dots[6] > 0.28, "a run of dots pauses at its end");
        assert!(cps_for("FRANK") < cps_for("AEGIS REP") && cps_for("Silas") < cps_for("Frank"));
        assert_eq!(cps_for("Dan"), CPS);
    }
}
