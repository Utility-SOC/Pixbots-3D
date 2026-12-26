//! Doctrines: swappable AI profiles. A doctrine is a small set of biases the director reads when it builds a wave plan: which tactics to favour, how
//! often to explore, how big the waves run, how many squads. They export and import as short JSON. Imports are untrusted: size-capped, sanitised,
//! capped in number, and on probation for their first waves (their pull is halved).

use serde::{Deserialize, Serialize};

pub const MAX_CUSTOM: usize = 8;
pub const MAX_IMPORT_BYTES: usize = 2048;
pub const PROBATION_WAVES: u32 = 3;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Doctrine {
    pub name: String,
    /// Pull toward swarm, pincer, synchronized strike (1 is neutral, 0 never).
    pub tactic_weight: [f32; 3],
    /// Chance a squad is chosen at random instead of by what has worked (the director's curiosity).
    pub explore: f32,
    /// Wave size multiplier around the difficulty's count.
    pub count_bias: f32,
    pub max_squads: u8,
    #[serde(skip)]
    pub builtin: bool,
    /// Waves left on probation (imports only).
    #[serde(skip)]
    pub probation: u32,
}

impl Default for Doctrine {
    fn default() -> Self {
        Self { name: "Balanced".into(), tactic_weight: [1.0, 1.0, 1.0], explore: 0.15, count_bias: 1.0, max_squads: 3, builtin: false, probation: 0 }
    }
}

impl Doctrine {
    pub fn builtins() -> Vec<Doctrine> {
        let mk = |name: &str, w: [f32; 3], explore: f32, count_bias: f32, max_squads: u8| Doctrine {
            name: name.into(),
            tactic_weight: w,
            explore,
            count_bias,
            max_squads,
            builtin: true,
            probation: 0,
        };
        vec![
            mk("Balanced", [1.0, 1.0, 1.0], 0.15, 1.0, 3),
            mk("Swarmers", [3.0, 0.4, 0.2], 0.10, 1.15, 2),
            mk("Flankers", [0.5, 3.0, 0.6], 0.15, 0.95, 3),
            mk("Alpha strike", [0.3, 0.6, 3.0], 0.10, 0.9, 2),
        ]
    }

    /// Clamp everything a file could set; the name keeps printable ASCII only.
    pub fn sanitize(&mut self) {
        self.name = self.name.chars().filter(|c| c.is_ascii_graphic() || *c == ' ').take(24).collect::<String>().trim().to_string();
        if self.name.is_empty() {
            self.name = "Imported".into();
        }
        for w in self.tactic_weight.iter_mut() {
            *w = if w.is_finite() { w.clamp(0.0, 4.0) } else { 1.0 };
        }
        if self.tactic_weight.iter().all(|w| *w == 0.0) {
            self.tactic_weight = [1.0, 1.0, 1.0]; // a doctrine that can never act would stall the director
        }
        self.explore = if self.explore.is_finite() { self.explore.clamp(0.0, 0.6) } else { 0.15 };
        self.count_bias = if self.count_bias.is_finite() { self.count_bias.clamp(0.7, 1.3) } else { 1.0 };
        self.max_squads = self.max_squads.clamp(1, 3);
    }

    /// The weights actually used: an import on probation is pulled toward neutral.
    pub fn effective_weights(&self) -> [f32; 3] {
        if self.probation == 0 {
            return self.tactic_weight;
        }
        [0, 1, 2].map(|i| 0.5 * self.tactic_weight[i] + 0.5)
    }

    pub fn export(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// Parse an imported doctrine. Rejects oversized or malformed input; never executes anything from it.
    pub fn import(json: &str) -> Result<Doctrine, String> {
        if json.len() > MAX_IMPORT_BYTES {
            return Err(format!("doctrine is {} bytes, the most allowed is {MAX_IMPORT_BYTES}", json.len()));
        }
        let mut d: Doctrine = serde_json::from_str(json).map_err(|e| format!("not a doctrine: {e}"))?;
        d.sanitize();
        d.builtin = false;
        d.probation = PROBATION_WAVES;
        Ok(d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtins_are_sane_and_distinct() {
        let b = Doctrine::builtins();
        assert_eq!(b.len(), 4);
        for d in &b {
            let mut c = d.clone();
            c.sanitize();
            assert_eq!(
                (c.tactic_weight, c.explore, c.count_bias, c.max_squads),
                (d.tactic_weight, d.explore, d.count_bias, d.max_squads),
                "{} is already within limits",
                d.name
            );
            assert!(d.builtin);
        }
        assert_ne!(b[1].tactic_weight, b[3].tactic_weight);
    }

    #[test]
    fn an_export_imports_back_on_probation_and_pulls_toward_neutral() {
        let d = Doctrine::builtins()[3].clone();
        let back = Doctrine::import(&d.export()).unwrap();
        assert_eq!(back.name, "Alpha strike");
        assert!(!back.builtin && back.probation == PROBATION_WAVES);
        assert_eq!(back.tactic_weight, d.tactic_weight);
        let eff = back.effective_weights();
        assert!(eff[2] < d.tactic_weight[2] && eff[2] > 1.0, "halfway to neutral: {eff:?}");
    }

    #[test]
    fn hostile_imports_are_refused_or_clamped() {
        assert!(Doctrine::import(&"x".repeat(MAX_IMPORT_BYTES + 1)).unwrap_err().contains("bytes"));
        assert!(Doctrine::import("not json").is_err());
        assert!(Doctrine::import("[1,2,3]").is_err());
        let d = Doctrine::import(
            r#"{"name":"  \u0007evil\u202e name that is far too long to keep  ","tactic_weight":[99,-4,1e30],"explore":7,"count_bias":0.0,"max_squads":200}"#,
        )
        .unwrap();
        assert!(d.name.len() <= 24 && d.name.is_ascii());
        assert!(d.tactic_weight.iter().all(|w| (0.0..=4.0).contains(w)));
        assert!(d.explore <= 0.6 && d.count_bias >= 0.7 && d.max_squads == 3);
        let all_zero = Doctrine::import(r#"{"tactic_weight":[0,0,0]}"#).unwrap();
        assert_eq!(all_zero.tactic_weight, [1.0, 1.0, 1.0]);
        let empty_name = Doctrine::import(r#"{"name":"\u0001\u0002"}"#).unwrap();
        assert_eq!(empty_name.name, "Imported");
    }
}
