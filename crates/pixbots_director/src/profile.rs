//! The AI learns the player (the user's binding requirement, `docs/EXEC_PLAN.md` L1-L5: "wave 1 should be smarter every time I play it
//! because it has lessons from how I play all the way through wave 150"). Each wave's habits (`WaveHabits`, counted by the sim) are folded into
//! a `PlayerProfile` kept in `learned.json` for the player, not the save: every run and every new game uses it. From the profile come
//! **lessons**, each a habit with a counter-behaviour and a confidence; at a wave's start the game hands the strongest few to the enemies (more
//! as the waves and the difficulty rise). Lessons change how bots fight, never their stats.
//!
//! Habits fade slowly (`DECAY` a wave), so a player who changes how they play is learned anew; a lesson the player keeps beating (it was used and
//! the player still crushed the wave) loses confidence: the player can out-learn it.

use crate::telemetry::WaveTelemetry;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Each wave the old habits count this much (about a 30-wave memory).
pub const DECAY: f32 = 0.97;
/// The bands the player's fighting range is counted in: under 60 m, 60-120, 120-200, 200-300, 300 and over.
pub const RANGE_BANDS: [f32; 4] = [60.0, 120.0, 200.0, 300.0];

/// What one wave saw the player do (filled by the sim, plain counters).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WaveHabits {
    /// Ticks the player fired, by the distance to the nearest enemy (`RANGE_BANDS`).
    pub range: [u32; 5],
    /// Ticks the player strafed left and right with an enemy within 300 m, and ticks it stood or walked straight then.
    pub strafe: [u32; 2],
    pub still: u32,
    /// The player's body share each time it started backing away from a near enemy (summed), and how many times.
    pub retreat_hp: f32,
    pub retreats: u32,
    /// Metres the player closed on the nearest enemy in a wave's first five seconds (positive: it rushed in).
    pub opening: f32,
}

/// One thing the director has learned and what it does about it.
#[derive(Clone, Debug, PartialEq)]
pub struct Lesson {
    pub id: &'static str,
    /// What it noticed, and what the enemies do about it (for the War Room and the toasts).
    pub noticed: String,
    pub answer: String,
    /// 0..1.
    pub confidence: f32,
    pub tweak: Tweak,
}

/// How a lesson changes a bot's fighting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tweak {
    /// Hold this range instead (blended with the role's own).
    Range(f32),
    /// Lead a moving target this much (0..1).
    Lead(f32),
    /// Push in when the target's body is below this share.
    Chase(f32),
    /// Strafe with the target (0..1), so its sidestep does not carry it out of their sights.
    Mirror(f32),
    /// Focus fire: when the target is this close (m) to one of them, the rest stop pausing and push in.
    Focus(f32),
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlayerProfile {
    pub version: u32,
    /// Decayed counts of the habits above.
    pub range: [f32; 5],
    pub strafe: [f32; 2],
    pub still: f32,
    pub retreat_hp: f32,
    pub retreats: f32,
    pub opening: f32,
    pub waves: f32,
    /// How often each lesson was used, and how much it has been beaten (a penalty on its confidence, fading).
    pub used: BTreeMap<String, u32>,
    pub beaten: BTreeMap<String, f32>,
    /// The lessons fielded this wave (cleared when it is learned from).
    #[serde(skip)]
    pub fielded: Vec<&'static str>,
}

pub const PROFILE_VERSION: u32 = 1;

fn finite(v: f32) -> f32 {
    if v.is_finite() {
        v.max(0.0)
    } else {
        0.0
    }
}

impl PlayerProfile {
    /// Learn from a wave: fade the old, add the new; a lesson that was used while the player still dominated loses confidence.
    pub fn observe(&mut self, t: &WaveTelemetry, dominance: f32) {
        let h = &t.habits;
        let fade = |v: &mut f32| *v *= DECAY;
        for v in self.range.iter_mut().chain(self.strafe.iter_mut()) {
            fade(v);
        }
        for v in [&mut self.still, &mut self.retreat_hp, &mut self.retreats, &mut self.opening, &mut self.waves] {
            fade(v);
        }
        for (k, v) in h.range.iter().enumerate() {
            self.range[k] += *v as f32;
        }
        self.strafe[0] += h.strafe[0] as f32;
        self.strafe[1] += h.strafe[1] as f32;
        self.still += h.still as f32;
        self.retreat_hp += h.retreat_hp;
        self.retreats += h.retreats as f32;
        self.opening += h.opening;
        self.waves += 1.0;
        for v in self.beaten.values_mut() {
            *v *= 0.9;
        }
        if dominance > 0.75 {
            for id in &self.fielded {
                *self.beaten.entry(id.to_string()).or_default() += 0.25;
            }
        }
        self.fielded.clear();
        self.version = PROFILE_VERSION;
        self.sanitize();
    }

    pub fn sanitize(&mut self) {
        for v in self.range.iter_mut().chain(self.strafe.iter_mut()) {
            *v = finite(*v);
        }
        for v in [&mut self.still, &mut self.retreat_hp, &mut self.retreats, &mut self.waves] {
            *v = finite(*v);
        }
        if !self.opening.is_finite() {
            self.opening = 0.0;
        }
        self.beaten.retain(|_, v| v.is_finite() && *v > 0.01);
        self.used.retain(|k, _| k.len() < 32);
    }

    fn penalty(&self, id: &str) -> f32 {
        self.beaten.get(id).copied().unwrap_or(0.0)
    }

    /// Everything it has learned, most confident first.
    pub fn lessons(&self) -> Vec<Lesson> {
        let mut out = Vec::new();
        let fired: f32 = self.range.iter().sum();
        // enough watching to say anything: about 20 seconds of shooting
        let sure = |n: f32, need: f32| (n / need).clamp(0.0, 1.0);
        if fired > 0.0 {
            let far = (self.range[3] + self.range[4]) / fired;
            let near = self.range[0] / fired;
            let ev = sure(fired, 1200.0);
            if far >= 0.5 {
                out.push(Lesson { id: "far", noticed: format!("YOU FIGHT FROM FAR AWAY ({:.0}% OF YOUR SHOTS FROM 200 M OUT)", far * 100.0), answer: "THEY CLOSE IN FAST".into(), confidence: ((far - 0.4) * 1.7).min(1.0) * ev, tweak: Tweak::Range(55.0) });
            } else if near >= 0.5 {
                out.push(Lesson { id: "near", noticed: format!("YOU LIKE IT UP CLOSE ({:.0}% OF YOUR SHOTS INSIDE 60 M)", near * 100.0), answer: "THEY HOLD YOU AT ARM'S LENGTH".into(), confidence: ((near - 0.4) * 1.7).min(1.0) * ev, tweak: Tweak::Range(90.0) });
                // a brawler picks bots off one at a time: the second answer is that the others come to help
                out.push(Lesson { id: "brawl", noticed: format!("YOU PICK US OFF ONE AT A TIME, UP CLOSE ({:.0}%)", near * 100.0), answer: "WHEN YOU CLOSE ON ONE, THE REST OPEN UP".into(), confidence: ((near - 0.45) * 1.6).min(1.0) * ev, tweak: Tweak::Focus(70.0) });
            }
        }
        let strafing = self.strafe[0] + self.strafe[1];
        let moving = strafing / (strafing + self.still).max(1.0);
        if moving >= 0.35 {
            let side = if self.strafe[0] > self.strafe[1] * 1.5 { " LEFT" } else if self.strafe[1] > self.strafe[0] * 1.5 { " RIGHT" } else { "" };
            out.push(Lesson { id: "strafe", noticed: format!("YOU STRAFE{side} UNDER FIRE ({:.0}% OF THE TIME)", moving * 100.0), answer: "THEY LEAD THEIR SHOTS".into(), confidence: ((moving - 0.25) * 2.0).min(1.0) * sure(strafing, 900.0), tweak: Tweak::Lead(0.85) });
            if moving >= 0.45 {
                out.push(Lesson { id: "mirror", noticed: format!("YOU SIDESTEP OUT OF OUR SIGHTS ({:.0}% OF THE TIME)", moving * 100.0), answer: "THEY SLIDE WITH YOU".into(), confidence: ((moving - 0.35) * 1.8).min(1.0) * sure(strafing, 1200.0), tweak: Tweak::Mirror(0.6) });
            }
        }
        // the opening: a player who charges in at the start of every wave is met by shots aimed where it will be
        if self.waves >= 2.0 {
            let rush = self.opening / self.waves;
            if rush > 40.0 {
                out.push(Lesson { id: "rush", noticed: format!("YOU CHARGE IN AS A WAVE STARTS ({rush:.0} M IN FIVE SECONDS)"), answer: "THEY AIM WHERE YOU WILL BE".into(), confidence: ((rush - 30.0) / 60.0).min(1.0) * sure(self.waves, 4.0), tweak: Tweak::Lead(1.0) });
            }
        }
        if self.retreats >= 3.0 {
            let at = (self.retreat_hp / self.retreats).clamp(0.05, 0.95);
            if at < 0.7 {
                out.push(Lesson { id: "retreat", noticed: format!("YOU BACK OFF WHEN YOU ARE DOWN TO {:.0}%", at * 100.0), answer: "THEY CHASE YOU WHEN YOU ARE HURT".into(), confidence: sure(self.retreats, 10.0) * 0.9, tweak: Tweak::Chase((at + 0.1).min(0.8)) });
            }
        }
        for l in out.iter_mut() {
            l.confidence = (l.confidence - self.penalty(l.id)).clamp(0.0, 1.0);
        }
        out.retain(|l| l.confidence >= 0.2);
        out.sort_by(|a, b| b.confidence.total_cmp(&a.confidence));
        out
    }

    /// How many lessons the enemies may use on `wave` at a difficulty (0 Easy, 1 Medium, 2 Hard, 3 and up the harder ones): one on the first
    /// waves, more as the waves go (the user: dumb early enemies are fine; possibly cruel later). Easy keeps the first five waves free of them.
    pub fn allowance(wave: u32, difficulty: u8) -> usize {
        let base = if wave <= 5 {
            1
        } else if wave <= 10 {
            2
        } else {
            3
        };
        match difficulty {
            0 if wave <= 5 => 0,
            0 => base - 1,
            1 | 2 => base,
            _ => base + 1,
        }
    }

    /// The lessons for a wave, and remember that they were fielded (for the out-learning rule).
    pub fn field(&mut self, wave: u32, difficulty: u8) -> Vec<Lesson> {
        let mut ls = self.lessons();
        ls.truncate(Self::allowance(wave, difficulty));
        self.fielded = ls.iter().map(|l| l.id).collect();
        for l in &ls {
            *self.used.entry(l.id.to_string()).or_default() += 1;
        }
        ls
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wave(h: WaveHabits) -> WaveTelemetry {
        WaveTelemetry { habits: h, ..Default::default() }
    }

    #[test]
    fn a_long_range_strafing_player_teaches_close_in_and_lead() {
        let mut p = PlayerProfile::default();
        for _ in 0..6 {
            p.observe(&wave(WaveHabits { range: [10, 20, 30, 300, 120], strafe: [400, 120], still: 300, ..Default::default() }), 0.5);
        }
        let ids: Vec<&str> = p.lessons().iter().map(|l| l.id).collect();
        assert!(ids.contains(&"far") && ids.contains(&"strafe") && ids.contains(&"mirror"), "{ids:?}");
        assert!(p.lessons().iter().any(|l| l.noticed.contains("LEFT")), "it noticed which way");
        // wave 1 of a new run still gets the strongest one; later waves more
        assert_eq!(p.clone().field(1, 1).len(), 1);
        assert_eq!(p.clone().field(30, 1).len(), 3);
        assert!(p.clone().field(1, 0).is_empty(), "Easy keeps the first waves plain");
    }

    #[test]
    fn a_brawler_teaches_arms_length_and_focus_fire() {
        let mut p = PlayerProfile::default();
        for _ in 0..6 {
            p.observe(&wave(WaveHabits { range: [500, 60, 20, 10, 0], still: 400, ..Default::default() }), 0.5);
        }
        let ls = p.lessons();
        assert!(ls.iter().any(|l| l.id == "near" && l.tweak == Tweak::Range(90.0)), "{ls:?}");
        assert!(ls.iter().any(|l| l.id == "brawl" && matches!(l.tweak, Tweak::Focus(r) if r > 0.0)), "{ls:?}");
        assert!(!ls.iter().any(|l| l.id == "mirror"), "it stood still: nothing to mirror");
    }

    #[test]
    fn a_lesson_the_player_keeps_beating_fades_and_habits_change() {
        let mut p = PlayerProfile::default();
        for _ in 0..8 {
            p.observe(&wave(WaveHabits { range: [500, 10, 0, 0, 0], ..Default::default() }), 0.5);
        }
        assert_eq!(p.lessons()[0].id, "near");
        let c0 = p.lessons()[0].confidence;
        for _ in 0..4 {
            p.field(20, 1);
            p.observe(&wave(WaveHabits { range: [500, 10, 0, 0, 0], ..Default::default() }), 0.95);
        }
        assert!(p.lessons().first().map_or(0.0, |l| l.confidence) < c0, "beaten again and again, it trusts the lesson less");
        // the player changes: fighting far for a long while turns the lesson over
        for _ in 0..60 {
            p.observe(&wave(WaveHabits { range: [0, 0, 10, 400, 100], ..Default::default() }), 0.5);
        }
        assert_eq!(p.lessons()[0].id, "far");
    }

    #[test]
    fn retreating_when_hurt_is_noticed_and_the_profile_round_trips() {
        let mut p = PlayerProfile::default();
        for _ in 0..5 {
            p.observe(&wave(WaveHabits { range: [0, 100, 100, 0, 0], retreat_hp: 0.6, retreats: 2, ..Default::default() }), 0.5);
        }
        let r = p.lessons().into_iter().find(|l| l.id == "retreat").expect("noticed");
        assert!(matches!(r.tweak, Tweak::Chase(t) if (t - 0.4).abs() < 0.01), "{:?}", r.tweak);
        let text = serde_json::to_string(&p).unwrap();
        let back: PlayerProfile = serde_json::from_str(&text).unwrap();
        assert_eq!(back.lessons(), p.lessons());
        let mut bad: PlayerProfile = serde_json::from_str(r#"{"range":[1e40,-5,0,0,0],"waves":-1}"#).unwrap_or_default();
        bad.sanitize();
        assert!(bad.range.iter().all(|v| v.is_finite() && *v >= 0.0));
    }
}
