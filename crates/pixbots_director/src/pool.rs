//! The fitness pool: which (enemy template, tactic) combinations have worked against this player. G's scores are par-normalised so 100 means a typical
//! result (`FitnessPar`); the same here. An entry's score is a moving average over the waves it was tried in. The pool is how the director "learns":
//! it picks squads in proportion to what has hurt the player, keeps a share of picks random so it keeps trying new things, and retires what keeps failing.

use crate::plan::Tactic;
use crate::telemetry::{EnemyRecord, WaveTelemetry};
use serde::{Deserialize, Serialize};

pub const MAX_ENTRIES: usize = 256;
/// A combination with this many trials and a score under `CULL_SCORE` is "at risk of culling" and gets a token weight.
pub const CULL_TRIALS: u32 = 5;
pub const CULL_SCORE: f32 = 40.0;
const SCORE_ALPHA: f32 = 0.3;
const PAR_ALPHA: f32 = 0.2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Evidence {
    Unproven,
    Trial,
    Proven,
    AtRisk,
}

impl Evidence {
    pub fn name(self) -> &'static str {
        match self {
            Evidence::Unproven => "UNPROVEN",
            Evidence::Trial => "ON TRIAL",
            Evidence::Proven => "PROVEN",
            Evidence::AtRisk => "AT RISK",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    pub template: u16,
    pub tactic: u8,
    pub trials: u32,
    /// Par-normalised: 100 is a typical result.
    pub score: f32,
    pub last_wave: u32,
}

impl Default for Entry {
    fn default() -> Self {
        Self { template: 0, tactic: 0, trials: 0, score: 100.0, last_wave: 0 }
    }
}

impl Entry {
    pub fn evidence(&self) -> Evidence {
        if self.trials >= CULL_TRIALS && self.score < CULL_SCORE {
            Evidence::AtRisk
        } else if self.trials < 3 {
            Evidence::Unproven
        } else if self.trials < 8 {
            Evidence::Trial
        } else {
            Evidence::Proven
        }
    }

    /// How strongly the director favours this entry when it chooses a squad.
    pub fn weight(&self) -> f32 {
        match self.evidence() {
            Evidence::Unproven => 1.0,
            Evidence::AtRisk => 0.1,
            _ => (self.score / 100.0).clamp(0.15, 3.0),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pool {
    pub entries: Vec<Entry>,
    /// Moving average of damage per second to the player, per bot: what "typical" means.
    pub par: f32,
}

impl Default for Pool {
    fn default() -> Self {
        Self { entries: Vec::new(), par: 0.0 }
    }
}

/// What a bot achieved: damage to the player per second alive (at least one second, so a bot that died at once is not a division by zero).
pub fn efficacy(e: &EnemyRecord) -> f32 {
    let secs = (e.alive_ticks as f32 / 60.0).max(1.0);
    e.dealt / secs
}

impl Pool {
    pub fn get(&self, template: u16, tactic: Tactic) -> Option<&Entry> {
        self.entries.iter().find(|e| e.template == template && e.tactic == tactic as u8)
    }

    /// The weight for choosing `(template, tactic)`; an unseen combination is as good as an unproven one.
    pub fn weight(&self, template: u16, tactic: Tactic) -> f32 {
        self.get(template, tactic).map_or(1.0, Entry::weight)
    }

    /// Learn from a finished wave. Returns the entries that changed, with the wave's fitness for each.
    pub fn learn(&mut self, t: &WaveTelemetry) -> Vec<(u16, Tactic, f32)> {
        if t.enemies.is_empty() {
            return Vec::new();
        }
        let mean = t.enemies.iter().map(efficacy).sum::<f32>() / t.enemies.len() as f32;
        self.par = if self.par <= 0.0 { mean } else { (1.0 - PAR_ALPHA) * self.par + PAR_ALPHA * mean };
        let par = self.par.max(1e-3);
        // group the wave's bots by (template, tactic) and take each group's mean
        let mut groups: Vec<(u16, u8, f32, u32)> = Vec::new();
        for e in &t.enemies {
            match groups.iter_mut().find(|g| g.0 == e.template && g.1 == e.tactic) {
                Some(g) => {
                    g.2 += efficacy(e);
                    g.3 += 1;
                }
                None => groups.push((e.template, e.tactic, efficacy(e), 1)),
            }
        }
        let mut out = Vec::new();
        for (template, tactic, sum, n) in groups {
            let fitness = if self.par <= 1e-3 { 100.0 } else { 100.0 * (sum / n as f32) / par };
            let fitness = fitness.clamp(0.0, 400.0);
            let i = match self.entries.iter().position(|e| e.template == template && e.tactic == tactic) {
                Some(i) => i,
                None => {
                    if self.entries.len() >= MAX_ENTRIES {
                        // make room by dropping the entry that has scored worst for longest
                        let worst = self
                            .entries
                            .iter()
                            .enumerate()
                            .min_by(|a, b| a.1.score.partial_cmp(&b.1.score).unwrap_or(std::cmp::Ordering::Equal))
                            .map(|(i, _)| i)
                            .unwrap_or(0);
                        self.entries.remove(worst);
                    }
                    self.entries.push(Entry { template, tactic, ..Default::default() });
                    self.entries.len() - 1
                }
            };
            let e = &mut self.entries[i];
            e.score = if e.trials == 0 { fitness } else { (1.0 - SCORE_ALPHA) * e.score + SCORE_ALPHA * fitness };
            e.trials += 1;
            e.last_wave = t.wave;
            out.push((template, Tactic::from_index(tactic), fitness));
        }
        out
    }

    pub fn sanitize(&mut self) {
        self.entries.truncate(MAX_ENTRIES);
        for e in self.entries.iter_mut() {
            e.tactic = e.tactic.min(2);
            e.trials = e.trials.min(100_000);
            e.score = if e.score.is_finite() { e.score.clamp(0.0, 400.0) } else { 100.0 };
        }
        // one entry per (template, tactic): keep the first
        let mut seen: Vec<(u16, u8)> = Vec::new();
        self.entries.retain(|e| {
            let k = (e.template, e.tactic);
            if seen.contains(&k) {
                false
            } else {
                seen.push(k);
                true
            }
        });
        if !self.par.is_finite() || self.par < 0.0 {
            self.par = 0.0;
        }
        self.par = self.par.min(1.0e6);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(template: u16, tactic: u8, dealt: f32, secs: f32) -> EnemyRecord {
        EnemyRecord { template, tactic, dealt, alive_ticks: (secs * 60.0) as u32, ..Default::default() }
    }

    fn wave(n: u32, enemies: Vec<EnemyRecord>) -> WaveTelemetry {
        WaveTelemetry { wave: n, enemies, ..Default::default() }
    }

    #[test]
    fn a_typical_result_scores_about_one_hundred_and_a_better_one_more() {
        let mut p = Pool::default();
        p.learn(&wave(1, vec![rec(0, 0, 10.0, 10.0), rec(1, 0, 10.0, 10.0)]));
        assert!((p.get(0, Tactic::Swarm).unwrap().score - 100.0).abs() < 1.0, "{:?}", p.entries);
        p.learn(&wave(2, vec![rec(0, 0, 10.0, 10.0), rec(1, 0, 40.0, 10.0)]));
        assert!(p.get(1, Tactic::Swarm).unwrap().score > p.get(0, Tactic::Swarm).unwrap().score);
    }

    #[test]
    fn what_keeps_failing_is_at_risk_and_loses_its_weight_what_works_gains_it() {
        let mut p = Pool::default();
        for w in 1..=8 {
            p.learn(&wave(w, vec![rec(0, 0, 0.0, 10.0), rec(1, 1, 30.0, 10.0), rec(2, 2, 10.0, 10.0)]));
        }
        assert_eq!(p.get(0, Tactic::Swarm).unwrap().evidence(), Evidence::AtRisk);
        assert!(p.weight(0, Tactic::Swarm) <= 0.1 + 1e-6);
        assert!(p.weight(1, Tactic::Pincer) > p.weight(2, Tactic::SyncStrike));
        assert_eq!(p.weight(9, Tactic::Swarm), 1.0, "unseen is neutral");
    }

    #[test]
    fn evidence_tiers_follow_the_trial_count() {
        let mut e = Entry { score: 100.0, ..Default::default() };
        assert_eq!(e.evidence(), Evidence::Unproven);
        e.trials = 4;
        assert_eq!(e.evidence(), Evidence::Trial);
        e.trials = 9;
        assert_eq!(e.evidence(), Evidence::Proven);
    }

    #[test]
    fn the_pool_is_bounded_and_sanitised() {
        let mut p = Pool::default();
        for i in 0..400u16 {
            p.learn(&wave(i as u32, vec![rec(i, 0, i as f32, 5.0)]));
        }
        assert!(p.entries.len() <= MAX_ENTRIES);
        let mut h = Pool {
            entries: vec![
                Entry { template: 1, tactic: 9, trials: u32::MAX, score: f32::NAN, last_wave: 0 },
                Entry { template: 1, tactic: 2, ..Default::default() },
            ],
            par: f32::INFINITY,
        };
        h.sanitize();
        assert!(h.entries.iter().all(|e| e.tactic <= 2 && e.score.is_finite() && e.trials <= 100_000));
        assert_eq!(h.entries.len(), 1, "the duplicate (1, sync) collapsed");
        assert!(h.par.is_finite() || h.par == 0.0);
        assert_eq!(h.par, 0.0, "infinite par resets");
    }
}
