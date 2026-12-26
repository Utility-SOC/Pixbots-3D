//! The AI learns the player (the user's binding requirement, `docs/archive/EXEC_PLAN.md` L1-L5: "wave 1 should be smarter every time I play it
//! because it has lessons from how I play all the way through wave 150"). Each wave's habits (`WaveHabits`, counted by the sim) are folded into
//! a `PlayerProfile` kept in `learned.json` for the player, not the save: every run and every new game uses it. From the profile come
//! **lessons**, each a habit with a counter-behaviour and a confidence; at a wave's start the game hands the strongest few to the enemies (more
//! as the waves and the difficulty rise). Lessons change how bots fight, never their stats.
//!
//! Habits fade slowly (`DECAY` a wave), so a player who changes how they play is learned anew; a lesson the player keeps beating (it was used and
//! the player still crushed the wave) loses confidence: the player can out-learn it.

use crate::telemetry::WaveTelemetry;
use pixbots_dmath::Det as _;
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
    /// What each lesson has done to this player: how often it was tried and the pressure it added over the usual for that stage of a run
    /// (both fading slowly). The director plays the counters that work on you, and tries the untried ones now and then.
    pub worth: BTreeMap<String, Worth>,
    /// The usual pressure for each stage of a run (`STAGE_WAVES` waves a stage), whatever was fielded.
    pub usual: [f32; STAGES],
    pub usual_n: [f32; STAGES],
}

/// A lesson's record against this player.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Worth {
    pub tries: f32,
    /// Summed pressure over the usual while it was fielded.
    pub gain: f32,
}

impl Worth {
    /// The pressure it adds on average (0 untried).
    pub fn mean(&self) -> f32 {
        if self.tries > 0.0 {
            self.gain / self.tries
        } else {
            0.0
        }
    }
}

/// A counter played at a level (0 as learned, up to 3): each level makes it bite harder.
pub fn escalate(t: Tweak, level: u8) -> Tweak {
    let k = level.min(3) as f32;
    match t {
        Tweak::Mirror(m) => Tweak::Mirror((m + 0.15 * k).min(1.0)),
        Tweak::Focus(r) => Tweak::Focus(r + 20.0 * k),
        Tweak::Chase(b) => Tweak::Chase((b + 0.08 * k).min(0.9)),
        Tweak::Lead(l) => Tweak::Lead(l),
        Tweak::Range(r) => Tweak::Range(r),
    }
}

/// Waves watched before it starts probing, the probes (each a counter a habit would otherwise have to justify), and their confidence.
pub const PROBE_AFTER: f32 = 3.0;
pub const PROBE_CONFIDENCE: f32 = 0.25;
pub const PROBES: [(&str, &str, Tweak); 4] = [
    ("mirror", "THEY SLIDE WITH YOU", Tweak::Mirror(0.6)),
    ("brawl", "WHEN YOU CLOSE ON ONE, THE REST OPEN UP", Tweak::Focus(70.0)),
    ("retreat", "THEY CHASE YOU WHEN YOU ARE HURT", Tweak::Chase(0.5)),
    ("far", "THEY CLOSE IN FAST", Tweak::Range(55.0)),
];

/// Stages a run is cut into for the usual pressure, and the waves in each (the last one holds every later wave).
pub const STAGES: usize = 8;
pub const STAGE_WAVES: u32 = 5;
/// How much an untried lesson is worth trying (in pressure: the share of the player's toughness a wave takes off).
pub const EXPLORE: f32 = 0.12;
/// Each wave, every lesson's record counts this much (a long memory, but a player who changes is relearned).
pub const WORTH_DECAY: f32 = 0.99;

/// How hard a wave pushed the player: the most of its body it lost (or, from older telemetry, the share of its hit points), and more if it
/// died.
pub fn pressure_of(t: &WaveTelemetry) -> f32 {
    let lost = if t.worst > 0.0 {
        t.worst.clamp(0.0, 1.0)
    } else if t.player_ehp > 0.0 {
        (t.taken / t.player_ehp).clamp(0.0, 1.0)
    } else {
        0.0
    };
    lost + if t.died { 0.5 } else { 0.0 }
}

fn stage(wave: u32) -> usize {
    ((wave.max(1) - 1) / STAGE_WAVES).min(STAGES as u32 - 1) as usize
}

/// A lesson's level against this player, for the War Room's pips: 0 not yet known to work, 1 to 3 how well it works.
pub fn level(w: &Worth) -> u8 {
    if w.tries < 2.0 {
        return 0;
    }
    match w.mean() {
        m if m >= 0.20 => 3,
        m if m >= 0.08 => 2,
        m if m >= 0.02 => 1,
        _ => 0,
    }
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
        // what the fielded lessons did: this wave's pressure against the usual for its stage of a run
        let p = pressure_of(t);
        let st = stage(t.wave);
        let usual = if self.usual_n[st] > 0.0 { self.usual[st] } else { p };
        for w in self.worth.values_mut() {
            w.tries *= WORTH_DECAY;
            w.gain *= WORTH_DECAY;
        }
        for id in &self.fielded {
            let w = self.worth.entry(id.to_string()).or_default();
            w.tries += 1.0;
            w.gain += p - usual;
        }
        // the usual is a slow mean (its first waves count fully)
        self.usual_n[st] = (self.usual_n[st] + 1.0).min(20.0);
        self.usual[st] += (p - self.usual[st]) / self.usual_n[st];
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
        self.worth.retain(|k, w| k.len() < 32 && w.tries.is_finite() && w.gain.is_finite() && w.tries > 0.01);
        for w in self.worth.values_mut() {
            w.gain = w.gain.clamp(-w.tries * 2.0, w.tries * 2.0);
        }
        for k in 0..STAGES {
            self.usual[k] = if self.usual[k].is_finite() { self.usual[k].clamp(0.0, 2.0) } else { 0.0 };
            self.usual_n[k] = if self.usual_n[k].is_finite() { self.usual_n[k].clamp(0.0, 20.0) } else { 0.0 };
        }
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
                out.push(Lesson {
                    id: "far",
                    noticed: format!("YOU FIGHT FROM FAR AWAY ({:.0}% OF YOUR SHOTS FROM 200 M OUT)", far * 100.0),
                    answer: "THEY CLOSE IN FAST".into(),
                    confidence: ((far - 0.4) * 1.7).min(1.0) * ev,
                    tweak: Tweak::Range(55.0),
                });
            } else if near >= 0.5 {
                out.push(Lesson {
                    id: "near",
                    noticed: format!("YOU LIKE IT UP CLOSE ({:.0}% OF YOUR SHOTS INSIDE 60 M)", near * 100.0),
                    answer: "THEY HOLD YOU AT ARM'S LENGTH".into(),
                    confidence: ((near - 0.4) * 1.7).min(1.0) * ev,
                    tweak: Tweak::Range(90.0),
                });
                // a brawler picks bots off one at a time: the second answer is that the others come to help
                out.push(Lesson {
                    id: "brawl",
                    noticed: format!("YOU PICK US OFF ONE AT A TIME, UP CLOSE ({:.0}%)", near * 100.0),
                    answer: "WHEN YOU CLOSE ON ONE, THE REST OPEN UP".into(),
                    confidence: ((near - 0.45) * 1.6).min(1.0) * ev,
                    tweak: Tweak::Focus(70.0),
                });
            }
        }
        let strafing = self.strafe[0] + self.strafe[1];
        let moving = strafing / (strafing + self.still).max(1.0);
        if moving >= 0.35 {
            let side = if self.strafe[0] > self.strafe[1] * 1.5 {
                " LEFT"
            } else if self.strafe[1] > self.strafe[0] * 1.5 {
                " RIGHT"
            } else {
                ""
            };
            out.push(Lesson {
                id: "strafe",
                noticed: format!("YOU STRAFE{side} UNDER FIRE ({:.0}% OF THE TIME)", moving * 100.0),
                answer: "THEY LEAD THEIR SHOTS".into(),
                confidence: ((moving - 0.25) * 2.0).min(1.0) * sure(strafing, 900.0),
                tweak: Tweak::Lead(0.85),
            });
            if moving >= 0.45 {
                out.push(Lesson {
                    id: "mirror",
                    noticed: format!("YOU SIDESTEP OUT OF OUR SIGHTS ({:.0}% OF THE TIME)", moving * 100.0),
                    answer: "THEY SLIDE WITH YOU".into(),
                    confidence: ((moving - 0.35) * 1.8).min(1.0) * sure(strafing, 1200.0),
                    tweak: Tweak::Mirror(0.6),
                });
            }
        }
        // the opening: a player who charges in at the start of every wave is met by shots aimed where it will be
        if self.waves >= 2.0 {
            let rush = self.opening / self.waves;
            if rush > 40.0 {
                out.push(Lesson {
                    id: "rush",
                    noticed: format!("YOU CHARGE IN AS A WAVE STARTS ({rush:.0} M IN FIVE SECONDS)"),
                    answer: "THEY AIM WHERE YOU WILL BE".into(),
                    confidence: ((rush - 30.0) / 60.0).min(1.0) * sure(self.waves, 4.0),
                    tweak: Tweak::Lead(1.0),
                });
            }
        }
        if self.retreats >= 3.0 {
            let at = (self.retreat_hp / self.retreats).clamp(0.05, 0.95);
            if at < 0.7 {
                out.push(Lesson {
                    id: "retreat",
                    noticed: format!("YOU BACK OFF WHEN YOU ARE DOWN TO {:.0}%", at * 100.0),
                    answer: "THEY CHASE YOU WHEN YOU ARE HURT".into(),
                    confidence: sure(self.retreats, 10.0) * 0.9,
                    tweak: Tweak::Chase((at + 0.1).min(0.8)),
                });
            }
        }
        // probes: once it has watched a few waves, the counters no habit called for are tried too (at low confidence), so a player with no
        // strong habit still teaches it something; what each does to the player (`worth`) decides whether it stays
        if self.waves >= PROBE_AFTER {
            for (id, answer, tweak) in PROBES {
                if !out.iter().any(|l| l.id == id || std::mem::discriminant(&l.tweak) == std::mem::discriminant(&tweak)) {
                    out.push(Lesson {
                        id,
                        noticed: "NOTHING CERTAIN YET: TRYING SOMETHING ON YOU".into(),
                        answer: answer.into(),
                        confidence: PROBE_CONFIDENCE,
                        tweak,
                    });
                }
            }
        }
        // the out-learning rule: a lesson the player keeps crushing shows less confidence; whether it is still fielded is up to what it does
        // to the player (`ranked`), so a probe is not thrown away after one easy wave
        out.retain(|l| l.confidence >= 0.2);
        for l in out.iter_mut() {
            l.confidence = (l.confidence - self.penalty(l.id)).clamp(0.0, 1.0);
        }
        out.sort_by(|a, b| b.confidence.total_cmp(&a.confidence));
        out
    }

    /// The lessons in the order the director would field them: by what each has done to this player, plus a bonus for the little-tried
    /// (an upper-confidence pick, so a counter that works is found and then kept; deterministic). One lesson per kind of change (two
    /// ways to lead the aim do not both go).
    pub fn ranked(&self) -> Vec<Lesson> {
        let ls = self.lessons();
        let total: f32 = ls.iter().map(|l| self.worth.get(l.id).map_or(0.0, |w| w.tries)).sum::<f32>() + 1.0;
        let value = |l: &Lesson| {
            let w = self.worth.get(l.id).copied().unwrap_or_default();
            w.mean() + EXPLORE * (total.dln() / (w.tries + 1.0)).sqrt() + 0.02 * l.confidence
        };
        let mut scored: Vec<(f32, Lesson)> = ls.into_iter().map(|l| (value(&l), l)).collect();
        scored.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut out: Vec<Lesson> = Vec::new();
        for (_, l) in scored {
            if !out.iter().any(|o| std::mem::discriminant(&o.tweak) == std::mem::discriminant(&l.tweak)) {
                out.push(l);
            }
        }
        out
    }

    /// The lesson's level against this player (War Room pips): see `level`.
    pub fn level_of(&self, id: &str) -> u8 {
        self.worth.get(id).map_or(0, level)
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
        let mut ls = self.ranked();
        ls.truncate(Self::allowance(wave, difficulty));
        // a counter that has proven itself on this player is played harder (the War Room's levels), up to what the difficulty allows
        let cap = match difficulty {
            0 => 1,
            1 => 2,
            _ => 3,
        };
        for l in ls.iter_mut() {
            l.tweak = escalate(l.tweak, self.level_of(l.id).min(cap));
        }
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

    /// A player who stands close and strafes, so it teaches several lessons of different kinds.
    fn mixed() -> PlayerProfile {
        let mut p = PlayerProfile::default();
        for _ in 0..6 {
            p.observe(&wave(WaveHabits { range: [500, 60, 20, 10, 0], strafe: [400, 380], still: 200, ..Default::default() }), 0.5);
        }
        p
    }

    fn played(p: &mut PlayerProfile, wave: u32, lesson: &str, taken: f32) {
        p.fielded = p.lessons().iter().filter(|l| l.id == lesson).map(|l| l.id).collect();
        p.observe(&WaveTelemetry { wave, taken, player_ehp: 100.0, ..Default::default() }, 0.5);
    }

    #[test]
    fn the_director_learns_which_counter_works_on_you_and_keeps_it() {
        let mut p = mixed();
        let ids: Vec<&str> = p.lessons().iter().map(|l| l.id).collect();
        assert!(ids.contains(&"mirror") && ids.contains(&"near"), "{ids:?}");
        // the usual for waves 1-5 is set by plain waves, then: mirror hurts this player (40 of 100 taken), the arm's-length one does not
        for w in 1..=3 {
            played(&mut p, w, "none", 10.0);
        }
        for w in 0..6 {
            played(&mut p, 2 + w % 3, "mirror", 40.0);
            played(&mut p, 2 + w % 3, "near", 8.0);
        }
        assert_eq!(p.ranked()[0].id, "mirror", "the counter that worked goes first: {:?}", p.ranked().iter().map(|l| l.id).collect::<Vec<_>>());
        assert_eq!(p.clone().field(1, 1)[0].id, "mirror", "and it is wave 1's one lesson");
        assert!(p.level_of("mirror") >= 2 && p.level_of("near") == 0, "pips: mirror {} near {}", p.level_of("mirror"), p.level_of("near"));
    }

    #[test]
    fn a_proven_counter_is_played_harder_up_to_the_difficulty() {
        let mut p = mixed();
        for w in 1..=3 {
            played(&mut p, w, "none", 10.0);
        }
        for w in 0..8 {
            played(&mut p, 2 + w % 3, "mirror", 60.0);
        }
        assert_eq!(p.level_of("mirror"), 3);
        let at = |p: &PlayerProfile, d: u8| match p.clone().field(6, d)[0].tweak {
            Tweak::Mirror(m) => m,
            t => panic!("{t:?}"),
        };
        assert!(at(&p, 0) < at(&p, 1) && at(&p, 1) < at(&p, 3), "easy {} medium {} top {}", at(&p, 0), at(&p, 1), at(&p, 3));
        assert!((at(&p, 3) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn an_untried_counter_gets_its_chance() {
        let mut p = mixed();
        played(&mut p, 1, "none", 10.0);
        // the top-ranked lesson keeps doing nothing; sooner or later another kind is tried
        let first = p.ranked()[0].id;
        let mut tried = vec![first];
        for w in 0..12 {
            let top = p.ranked()[0].id;
            if !tried.contains(&top) {
                tried.push(top);
            }
            played(&mut p, 1 + w % 5, top, 10.0);
        }
        assert!(tried.len() >= 3, "it explored: {tried:?}");
    }

    #[test]
    fn worth_survives_a_save_and_bad_numbers_are_cleaned() {
        let mut p = mixed();
        played(&mut p, 1, "mirror", 50.0);
        let j = serde_json::to_string(&p).unwrap();
        let mut q: PlayerProfile = serde_json::from_str(&j).unwrap();
        assert_eq!(q.worth, p.worth);
        q.worth.insert("bad".into(), Worth { tries: f32::NAN, gain: 1.0 });
        q.usual[0] = f32::INFINITY;
        q.sanitize();
        assert!(!q.worth.contains_key("bad") && q.usual[0] == 0.0);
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
        let m = ls.iter().find(|l| l.id == "mirror").expect("mirror is still probed");
        assert!(m.noticed.contains("TRYING") && m.confidence <= PROBE_CONFIDENCE, "it stood still, so mirror is only a probe: {m:?}");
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
