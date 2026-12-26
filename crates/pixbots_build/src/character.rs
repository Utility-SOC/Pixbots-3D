//! A character's sheet (P3.11): `config/characters/<id>/sheet.json`. Name, colour, a voice tag and the idle settings the cutscene stage draws them with (the hum, the
//! hop while talking). Clips live beside it in `clips/` (`motion::Clip`). The modtool edits this file and the game reads it through this same code.

use serde_json::{json, Value};

/// How a character stands and talks when no step is moving them. The defaults are the stage's old constants, so a character without a sheet looks as before.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Idle {
    /// Width of the constant fast hum (0 for a character who is perfectly still, as the makers' reps are).
    pub hum: f32,
    /// Height of the hop while speaking, and its rate (hops a second times pi... the stage uses `sin(t * talk_rate)`).
    pub talk_hop: f32,
    pub talk_rate: f32,
    /// How much they squash and stretch on those hops.
    pub squash: f32,
}

impl Default for Idle {
    fn default() -> Self {
        // no hum by default: a bell that is not talking or feeling something stands still (the user, 2026-11-25: "just bounces for no reason")
        Idle { hum: 0.0, talk_hop: 5.0, talk_rate: 7.5, squash: 0.12 }
    }
}

impl Idle {
    /// Perfectly still.
    pub fn still() -> Idle {
        Idle { hum: 0.0, talk_hop: 0.0, talk_rate: 7.5, squash: 0.0 }
    }
}

/// How a bell acts (the user, 2026-11-25, after Pixbots-G's opening scene): **hopping is part of talking** and **a shake is a mood**. A speaker
/// hops once at the start of each phrase as its words type out (squashing as it takes off and lands, stretching in the air) and stands still
/// once the line is out; a shake is a visible, fairly slow wobble that only a scene's `shake` step starts.
pub mod acting {
    use pixbots_dmath::Det as _;
    /// Seconds one talking hop lasts.
    pub const HOP_SECONDS: f32 = 0.32;
    /// A phrase this long without punctuation gets another hop at its next word.
    pub const BEAT_CHARS: usize = 26;
    /// The wobble of a mood shake, per second, and its width per unit of the step's strength.
    pub const SHAKE_HZ: f32 = 5.0;
    pub const SHAKE_WIDTH: f32 = 0.9;

    /// Where the hops fall in a line: the first letter, the first letter after each . , ! ? ; : or dash, and a word start every `BEAT_CHARS`
    /// letters inside a long phrase. Character indices.
    pub fn beats(text: &str) -> Vec<usize> {
        let c: Vec<char> = text.chars().collect();
        let mut out = Vec::new();
        let mut since = 0usize;
        let mut want = true;
        for i in 0..c.len() {
            let word_start = c[i] != ' ' && (i == 0 || c[i - 1] == ' ');
            if c[i] != ' ' && (want || (word_start && since >= BEAT_CHARS)) {
                out.push(i);
                since = 0;
                want = false;
            }
            since += 1;
            if ".,!?;:-".contains(c[i]) {
                want = true;
            }
        }
        out
    }

    /// The talking hop now (0 on the ground, 1 at the top) when `shown` letters of `text` have typed out at `cps` letters a second.
    pub fn hop(text: &str, shown: usize, cps: f32) -> f32 {
        let Some(b) = beats(text).into_iter().filter(|b| *b < shown).last() else { return 0.0 };
        let u = (shown - b) as f32 / cps / HOP_SECONDS;
        if u < 1.0 {
            (u * std::f32::consts::PI).dsin()
        } else {
            0.0
        }
    }

    /// Height and squash (y scale; x and z take its inverse root) for a hop of height `h` (0..1) with squash amount `k`: squat as it starts and
    /// lands, stretch at the top.
    pub fn hop_pose(h: f32, rising_or_falling: f32, k: f32) -> f32 {
        // near the ground (h small) the body squashes; in the air it stretches with the speed of the hop
        1.0 - k * (1.0 - h).powi(4) * (h > 0.0) as u8 as f32 + k * 0.6 * rising_or_falling.abs() * h
    }

    /// The sideways wobble and tilt of a mood shake of `strength` at time `t`.
    pub fn shake(t: f32, strength: f32) -> (f32, f32) {
        let w = (t * SHAKE_HZ * std::f32::consts::TAU).dsin();
        (w * strength * SHAKE_WIDTH, w * strength * 0.012)
    }

    /// A slow breath while standing: a barely visible rise and fall (y scale), about every four seconds.
    pub fn breath(t: f32, phase: f32) -> f32 {
        1.0 + 0.006 * (t * 1.6 + phase).dsin()
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn hops_fall_on_phrases_and_stop_when_the_line_is_out() {
            let line = "Welcome in. The door's on the foot pedal, the bell's on the shelf.";
            let b = beats(line);
            assert_eq!(b[0], 0, "the first word");
            assert!(b.contains(&12) && b.contains(&42), "after the full stop and the comma: {b:?}");
            assert_eq!(hop(line, 0, 40.0), 0.0, "not started");
            let mid = hop(line, 6, 40.0); // 0.15 s into the first hop of 0.32
            assert!(mid > 0.9, "near the top: {mid}");
            assert_eq!(hop(line, line.chars().count(), 40.0), 0.0, "the line is out: standing still");
            let long = "aaaa bbbb cccc dddd eeee ffff gggg hhhh iiii jjjj";
            assert!(beats(long).len() >= 2, "a long phrase gets more than one hop");
        }

        #[test]
        fn a_shake_is_wide_and_slow_and_a_breath_is_tiny() {
            let peak = (0..200).map(|i| shake(i as f32 / 200.0, 4.0).0.abs()).fold(0.0f32, f32::max);
            assert!(peak > 3.0, "a strength-4 shake moves the bell {peak} units (the old one about 1.4)");
            let crossings = (1..200).filter(|i| shake(*i as f32 / 200.0, 4.0).0.signum() != shake((*i - 1) as f32 / 200.0, 4.0).0.signum()).count();
            assert!((8..=12).contains(&crossings), "about 5 wobbles a second: {crossings} crossings");
            assert!((breath(1.0, 0.0) - 1.0).abs() < 0.01);
            assert!(hop_pose(0.0, 0.0, 0.12) == 1.0, "standing: no squash");
            assert!(hop_pose(0.1, 1.0, 0.12) < 1.0 && hop_pose(0.95, 0.3, 0.12) > hop_pose(0.1, 1.0, 0.12), "squat near the ground, stretch in the air");
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    pub id: String,
    pub name: String,
    /// Placeholder colour (sRGB 0..1).
    pub colour: [f32; 3],
    /// Which voice the sound uses (a tag the audio crate maps; free text here).
    pub voice: String,
    pub idle: Idle,
}

impl Sheet {
    pub fn to_json(&self) -> Value {
        json!({
            "id": self.id, "name": self.name, "colour": self.colour, "voice": self.voice,
            "idle": { "hum": self.idle.hum, "talk_hop": self.idle.talk_hop, "talk_rate": self.idle.talk_rate, "squash": self.idle.squash },
        })
    }

    pub fn parse(json: &str) -> Result<Sheet, String> {
        let v: Value = serde_json::from_str(json).map_err(|e| format!("sheet json: {e}"))?;
        let id = v.get("id").and_then(|x| x.as_str()).filter(|s| !s.is_empty()).ok_or("sheet has no id")?.to_string();
        let name = v.get("name").and_then(|x| x.as_str()).unwrap_or(&id).to_string();
        let mut colour = [0.30, 0.55, 0.83];
        if let Some(a) = v.get("colour").and_then(|c| c.as_array()) {
            if a.len() != 3 || a.iter().any(|x| !x.as_f64().is_some_and(|f| (0.0..=1.0).contains(&f))) {
                return Err(format!("sheet {id}: colour must be three numbers from 0 to 1"));
            }
            for (i, x) in a.iter().enumerate() {
                colour[i] = x.as_f64().unwrap_or(0.0) as f32;
            }
        }
        let voice = v.get("voice").and_then(|x| x.as_str()).unwrap_or("").to_string();
        let d = Idle::default();
        let i = v.get("idle");
        let num = |k: &str, default: f32| i.and_then(|i| i.get(k)).and_then(|x| x.as_f64()).map_or(default, |x| x as f32);
        let idle =
            Idle { hum: num("hum", d.hum), talk_hop: num("talk_hop", d.talk_hop), talk_rate: num("talk_rate", d.talk_rate), squash: num("squash", d.squash) };
        if [idle.hum, idle.talk_hop, idle.talk_rate, idle.squash].iter().any(|x| !x.is_finite() || *x < 0.0) {
            return Err(format!("sheet {id}: idle settings must be zero or more"));
        }
        Ok(Sheet { id, name, colour, voice, idle })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sheet_round_trips_and_defaults_fill_the_gaps() {
        let s = Sheet {
            id: "frank".into(),
            name: "Frank".into(),
            colour: [0.3, 0.5, 0.8],
            voice: "gruff".into(),
            idle: Idle { hum: 0.2, talk_hop: 3.0, talk_rate: 6.0, squash: 0.05 },
        };
        assert_eq!(Sheet::parse(&s.to_json().to_string()).unwrap(), s);
        let min = Sheet::parse(r#"{"id":"x"}"#).unwrap();
        assert_eq!(min.idle, Idle::default());
        assert_eq!(min.name, "x");
    }

    #[test]
    fn a_bad_sheet_is_named() {
        assert!(Sheet::parse(r#"{"name":"no id"}"#).unwrap_err().contains("id"));
        assert!(Sheet::parse(r#"{"id":"a","colour":[2,0,0]}"#).unwrap_err().contains("colour"));
        assert!(Sheet::parse(r#"{"id":"a","idle":{"hum":-1}}"#).unwrap_err().contains("idle"));
    }
}
