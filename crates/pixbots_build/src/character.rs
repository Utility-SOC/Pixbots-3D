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
        Idle { hum: 0.16, talk_hop: 5.0, talk_rate: 7.5, squash: 0.10 }
    }
}

impl Idle {
    /// Perfectly still.
    pub fn still() -> Idle {
        Idle { hum: 0.0, talk_hop: 0.0, talk_rate: 7.5, squash: 0.0 }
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
        let idle = Idle { hum: num("hum", d.hum), talk_hop: num("talk_hop", d.talk_hop), talk_rate: num("talk_rate", d.talk_rate), squash: num("squash", d.squash) };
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
        let s = Sheet { id: "frank".into(), name: "Frank".into(), colour: [0.3, 0.5, 0.8], voice: "gruff".into(), idle: Idle { hum: 0.2, talk_hop: 3.0, talk_rate: 6.0, squash: 0.05 } };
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
