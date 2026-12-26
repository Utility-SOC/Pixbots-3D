//! Character motion as data (P3.11, the user 2026-11-25: "the jumping/vibrating/etc. for the characters", and an animation editor). Two layers:
//! - **procedural motions** (`MotionKind`: jump, bounce, vibrate, sway) a cutscene step runs with an amount and a rate;
//! - **clips** (`Clip`): named keyframe tracks over channels (`x`, `y`, `tilt`, `squash`) with easing, looped or not, that a step plays by name and that the
//!   modtool edits. `Motion` is what either makes at a moment: a presentation offset, never sim state.
//!
//! Pure functions of time (nothing reads a clock), JSON in and out through `serde_json`, so the tool and the game cannot disagree.

use pixbots_dmath::Det as _;
use serde_json::{json, Value};

/// What an actor is doing on top of where the scene put them: sideways and up offsets (in scene units, a hop of 5 is about a head), a roll in radians, a squash
/// (1 = none; above 1 is taller and thinner).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    pub x: f32,
    pub y: f32,
    pub tilt: f32,
    pub squash: f32,
}

impl Default for Motion {
    fn default() -> Self {
        Motion { x: 0.0, y: 0.0, tilt: 0.0, squash: 1.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotionKind {
    /// One hop up and down.
    Jump,
    /// Hops that shrink away, with squash on landing.
    Bounce,
    /// A fast shudder that settles.
    Vibrate,
    /// A slow side to side rock.
    Sway,
}

impl MotionKind {
    pub fn parse(s: &str) -> Option<MotionKind> {
        Some(match s {
            "jump" => MotionKind::Jump,
            "bounce" => MotionKind::Bounce,
            "vibrate" => MotionKind::Vibrate,
            "sway" => MotionKind::Sway,
            _ => return None,
        })
    }
    pub fn name(self) -> &'static str {
        match self {
            MotionKind::Jump => "jump",
            MotionKind::Bounce => "bounce",
            MotionKind::Vibrate => "vibrate",
            MotionKind::Sway => "sway",
        }
    }
    /// A sensible amount and rate for a step that gives none.
    pub fn defaults(self) -> (f32, f32) {
        match self {
            MotionKind::Jump => (6.0, 1.0),
            MotionKind::Bounce => (4.0, 3.0),
            MotionKind::Vibrate => (1.2, 24.0),
            MotionKind::Sway => (0.18, 1.5),
        }
    }
}

/// The motion `kind` makes `t` seconds into a `duration`-second run, at `amount` (height, shudder width or rock angle) and `rate` (hops, shudders or rocks a
/// second). It is the rest pose at the start and at the end.
pub fn eval_kind(kind: MotionKind, t: f32, duration: f32, amount: f32, rate: f32) -> Motion {
    let d = duration.max(0.01);
    let k = (t / d).clamp(0.0, 1.0);
    let mut m = Motion::default();
    match kind {
        MotionKind::Jump => {
            m.y = amount * 4.0 * k * (1.0 - k);
            m.squash = 1.0 + 0.08 * (1.0 - (2.0 * k - 1.0).abs()); // stretches in the air
        }
        MotionKind::Bounce => {
            let phase = (t * rate).fract();
            let decay = (1.0 - k).powi(2);
            m.y = amount * decay * 4.0 * phase * (1.0 - phase);
            m.squash = 1.0 - 0.12 * decay * (1.0 - 4.0 * phase * (1.0 - phase));
            // squashed as it lands
        }
        MotionKind::Vibrate => {
            m.x = amount * (1.0 - k) * (t * rate * std::f32::consts::TAU).dsin();
        }
        MotionKind::Sway => {
            let env = (k * std::f32::consts::PI).dsin(); // eases in and out
            m.tilt = amount * env * (t * rate * std::f32::consts::TAU).dsin();
            m.x = m.tilt * 6.0;
        }
    }
    m
}

/// How a key eases into the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ease {
    Linear,
    /// Slow in, slow out.
    Smooth,
    /// Hold the value until the next key.
    Step,
}

impl Ease {
    pub fn parse(s: &str) -> Ease {
        match s {
            "smooth" => Ease::Smooth,
            "step" => Ease::Step,
            _ => Ease::Linear,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Ease::Linear => "linear",
            Ease::Smooth => "smooth",
            Ease::Step => "step",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Key {
    pub t: f32,
    pub v: f32,
    pub ease: Ease,
}

/// The channels a track can drive.
pub const CHANNELS: [&str; 4] = ["x", "y", "tilt", "squash"];

#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub channel: String,
    /// Sorted by time.
    pub keys: Vec<Key>,
}

impl Track {
    /// The value at `t`: held before the first key and after the last.
    pub fn eval(&self, t: f32) -> Option<f32> {
        let first = self.keys.first()?;
        if t <= first.t {
            return Some(first.v);
        }
        for w in self.keys.windows(2) {
            let (a, b) = (w[0], w[1]);
            if t < b.t {
                let k = ((t - a.t) / (b.t - a.t).max(1e-6)).clamp(0.0, 1.0);
                let k = match a.ease {
                    Ease::Linear => k,
                    Ease::Smooth => k * k * (3.0 - 2.0 * k),
                    Ease::Step => 0.0,
                };
                return Some(a.v + (b.v - a.v) * k);
            }
        }
        self.keys.last().map(|k| k.v)
    }
}

/// A named clip: tracks over a length, looped or played once.
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    pub name: String,
    pub length: f32,
    pub looping: bool,
    pub tracks: Vec<Track>,
}

impl Clip {
    /// The pose `t` seconds in (a looping clip wraps; a one-shot holds its last pose).
    pub fn eval(&self, t: f32) -> Motion {
        let t = if self.looping && self.length > 0.0 { t.rem_euclid(self.length) } else { t.clamp(0.0, self.length.max(0.0)) };
        let mut m = Motion::default();
        for tr in &self.tracks {
            let Some(v) = tr.eval(t) else { continue };
            match tr.channel.as_str() {
                "x" => m.x = v,
                "y" => m.y = v,
                "tilt" => m.tilt = v,
                "squash" => m.squash = v,
                _ => {}
            }
        }
        m
    }

    pub fn to_json(&self) -> Value {
        json!({
            "name": self.name,
            "length": self.length,
            "loop": self.looping,
            "tracks": self.tracks.iter().map(|tr| json!({
                "channel": tr.channel,
                "keys": tr.keys.iter().map(|k| json!({"t": k.t, "v": k.v, "ease": k.ease.name()})).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
        })
    }

    /// Parse a clip, naming what is wrong (the tool shows it; the game refuses the clip).
    pub fn parse(json: &str) -> Result<Clip, String> {
        let v: Value = serde_json::from_str(json).map_err(|e| format!("clip json: {e}"))?;
        let name = v.get("name").and_then(|n| n.as_str()).ok_or("clip has no name")?.to_string();
        let length = v.get("length").and_then(|n| n.as_f64()).ok_or("clip has no length")? as f32;
        if !(length > 0.0 && length.is_finite()) {
            return Err(format!("clip {name}: length must be above zero"));
        }
        let looping = v.get("loop").and_then(|n| n.as_bool()).unwrap_or(false);
        let mut tracks = Vec::new();
        for tr in v.get("tracks").and_then(|t| t.as_array()).ok_or("clip has no tracks")? {
            let channel = tr.get("channel").and_then(|c| c.as_str()).ok_or("a track has no channel")?.to_string();
            if !CHANNELS.contains(&channel.as_str()) {
                return Err(format!("clip {name}: unknown channel {channel:?} (one of {CHANNELS:?})"));
            }
            let mut keys: Vec<Key> = Vec::new();
            for k in tr.get("keys").and_then(|k| k.as_array()).ok_or("a track has no keys")? {
                let t = k.get("t").and_then(|x| x.as_f64()).ok_or("a key has no t")? as f32;
                let v = k.get("v").and_then(|x| x.as_f64()).ok_or("a key has no v")? as f32;
                keys.push(Key { t, v, ease: Ease::parse(k.get("ease").and_then(|e| e.as_str()).unwrap_or("linear")) });
            }
            keys.sort_by(|a, b| a.t.total_cmp(&b.t));
            if keys.iter().any(|k| k.t < 0.0 || k.t > length) {
                return Err(format!("clip {name}: a {channel} key is outside 0 to {length}"));
            }
            tracks.push(Track { channel, keys });
        }
        Ok(Clip { name, length, looping, tracks })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_motion_rests_at_the_start_and_end_and_moves_between() {
        for kind in [MotionKind::Jump, MotionKind::Bounce, MotionKind::Vibrate, MotionKind::Sway] {
            let (a, r) = kind.defaults();
            let rest = |t: f32| {
                let m = eval_kind(kind, t, 1.0, a, r);
                m.x.abs() + m.y.abs() + m.tilt.abs()
            };
            assert!(rest(1.0) < 1e-3, "{kind:?} ends at rest");
            assert!((0..20).any(|i| rest(i as f32 / 20.0 + 0.013) > 1e-3), "{kind:?} moves");
            assert_eq!(MotionKind::parse(kind.name()), Some(kind));
        }
        assert!(eval_kind(MotionKind::Jump, 0.5, 1.0, 6.0, 1.0).y > 5.9, "the top of a jump is its height");
    }

    #[test]
    fn a_clip_evaluates_eases_loops_and_round_trips() {
        let c = Clip {
            name: "startled".into(),
            length: 1.0,
            looping: false,
            tracks: vec![Track {
                channel: "y".into(),
                keys: vec![Key { t: 0.0, v: 0.0, ease: Ease::Linear }, Key { t: 0.5, v: 4.0, ease: Ease::Smooth }, Key { t: 1.0, v: 0.0, ease: Ease::Step }],
            }],
        };
        assert_eq!(c.eval(0.0).y, 0.0);
        assert!((c.eval(0.25).y - 2.0).abs() < 1e-5, "linear half way up");
        assert!((c.eval(0.5).y - 4.0).abs() < 1e-5);
        assert!(c.eval(5.0).y == 0.0, "a one-shot holds its last pose");
        let again = Clip::parse(&c.to_json().to_string()).unwrap();
        assert_eq!(again, c);
        let mut l = c.clone();
        l.looping = true;
        assert!((l.eval(1.25).y - c.eval(0.25).y).abs() < 1e-5, "a loop wraps");
    }

    #[test]
    fn a_bad_clip_is_named() {
        assert!(Clip::parse(r#"{"name":"a","length":1,"tracks":[{"channel":"zoom","keys":[]}]}"#).unwrap_err().contains("zoom"));
        assert!(Clip::parse(r#"{"name":"a","length":0,"tracks":[]}"#).unwrap_err().contains("length"));
        assert!(Clip::parse(r#"{"name":"a","length":1,"tracks":[{"channel":"x","keys":[{"t":2,"v":1}]}]}"#).unwrap_err().contains("outside"));
    }
}
