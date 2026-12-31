//! Training (the user, 2026-11-28: "the game also needs a much deeper optional tutorial"): short lessons in chapters, picked from TRAINING on
//! the title. Frank teaches the first chapters, then the shop's regulars take over (peer learning). Each lesson is a fresh launch of the game
//! with the lesson's switches (`--lesson ID`), a few lines from its teacher, and one goal the game checks; a finished chapter pays paint money.
//! During a normal run, the first time something new turns up (a vehicle, a status effect, the draft), a toast says Training has a lesson on it,
//! once, and never pauses anything. Lessons are data: `config/training/lessons.json`. Progress is `<data>/training.txt`.

use serde::Deserialize;
use std::path::Path;

#[derive(Clone, Debug, Deserialize)]
pub struct Chapter {
    pub n: u8,
    pub name: String,
    pub teacher: String,
    #[serde(default)]
    pub reward: u32,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Goal {
    pub kind: String,
    #[serde(default)]
    pub n: f32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Lesson {
    pub id: String,
    pub chapter: u8,
    pub title: String,
    /// Overrides the chapter's teacher.
    #[serde(default)]
    pub teacher: Option<String>,
    pub say: Vec<String>,
    #[serde(default)]
    pub args: Vec<String>,
    pub goal: Goal,
    pub done: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Course {
    pub chapters: Vec<Chapter>,
    pub lessons: Vec<Lesson>,
}

/// The goal kinds the game can check.
pub const KINDS: [&str; 17] =
    ["walk", "twist", "jet", "kill", "group", "mode", "clear", "edits", "element", "puzzle", "status", "weak", "smoke", "pickup", "draft", "warroom", "lance"];

impl Course {
    pub fn parse(text: &str) -> Result<Course, String> {
        let c: Course = serde_json::from_str(text).map_err(|e| format!("training lessons: {e}"))?;
        for l in &c.lessons {
            if !KINDS.contains(&l.goal.kind.as_str()) {
                return Err(format!("lesson {}: unknown goal '{}'", l.id, l.goal.kind));
            }
            if !c.chapters.iter().any(|ch| ch.n == l.chapter) {
                return Err(format!("lesson {}: no chapter {}", l.id, l.chapter));
            }
        }
        Ok(c)
    }

    /// The course from `config/training/lessons.json` (a mod can replace it), or the built-in one.
    pub fn load() -> Course {
        let embedded = include_str!("../../../config/training/lessons.json");
        let text = pixbots_build::modfs::read_to_string("config/training/lessons.json").unwrap_or_else(|_| embedded.to_string());
        Course::parse(&text).unwrap_or_else(|e| {
            eprintln!("[training] {e}; using the built-in lessons");
            Course::parse(embedded).expect("the built-in lessons parse")
        })
    }

    pub fn lesson(&self, id: &str) -> Option<&Lesson> {
        self.lessons.iter().find(|l| l.id == id)
    }

    pub fn teacher_of(&self, l: &Lesson) -> String {
        l.teacher.clone().unwrap_or_else(|| self.chapters.iter().find(|c| c.n == l.chapter).map_or("Frank".into(), |c| c.teacher.clone()))
    }

    /// The lesson after `id`, if any.
    pub fn next_after(&self, id: &str) -> Option<&Lesson> {
        let i = self.lessons.iter().position(|l| l.id == id)?;
        self.lessons.get(i + 1)
    }

    /// The lessons NEW GAME opens with, the whole first chapter: the first one, or the one after `id` (none: the fight comes next). They run in every
    /// new game, done before or not (the owner, 2026-12-31); `I` skips them, and QUICK START goes straight to the fight.
    pub fn opening(&self, after: Option<&str>) -> Option<&Lesson> {
        match after {
            None => self.lessons.iter().find(|l| l.chapter == 1),
            Some(id) => self.next_after(id).filter(|l| l.chapter == 1),
        }
    }

    /// The lesson that teaches what a first-time `topic` in a run is about.
    pub fn lesson_for_topic(&self, topic: &str) -> Option<&Lesson> {
        let id = match topic {
            "vehicle" => "weakspots",
            "status" => "status",
            "draft" => "draft",
            "smoke" => "smoke",
            "loot" => "loot",
            "lance" => "lance",
            _ => return None,
        };
        self.lesson(id)
    }
}

/// Fill `{Action}` with the key bound to it now (rebinding keeps the text right).
pub fn with_keys(line: &str, key: &dyn Fn(&str) -> Option<String>) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(a) = rest.find('{') {
        out.push_str(&rest[..a]);
        match rest[a..].find('}') {
            Some(b) => {
                let name = &rest[a + 1..a + b];
                out.push_str(&key(name).unwrap_or_else(|| name.to_uppercase()));
                rest = &rest[a + b + 1..];
            }
            None => {
                out.push_str(&rest[a..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// What is done and what has been offered (`<data>/training.txt`: `done ID`, `offered TOPIC`, `paid N` lines).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Progress {
    pub done: Vec<String>,
    pub offered: Vec<String>,
    pub paid: Vec<u8>,
}

impl Progress {
    pub fn load(dir: &Path) -> Progress {
        let mut p = Progress::default();
        let Ok(t) = std::fs::read_to_string(dir.join("training.txt")) else { return p };
        for line in t.lines() {
            let mut w = line.splitn(2, ' ');
            match (w.next(), w.next()) {
                (Some("done"), Some(id)) => p.done.push(id.trim().to_string()),
                (Some("offered"), Some(t)) => p.offered.push(t.trim().to_string()),
                (Some("paid"), Some(n)) => p.paid.extend(n.trim().parse::<u8>().ok()),
                _ => {}
            }
        }
        p
    }

    pub fn save(&self, dir: &Path) {
        let mut s = String::new();
        for d in &self.done {
            s += &format!("done {d}\n");
        }
        for o in &self.offered {
            s += &format!("offered {o}\n");
        }
        for n in &self.paid {
            s += &format!("paid {n}\n");
        }
        let _ = std::fs::create_dir_all(dir);
        let _ = std::fs::write(dir.join("training.txt"), s);
    }

    /// Mark `id` done. Returns a chapter that this completes and that has not been paid yet (its number and reward); it is marked paid.
    pub fn finish(&mut self, course: &Course, id: &str) -> Option<(u8, u32)> {
        if !self.done.iter().any(|d| d == id) {
            self.done.push(id.to_string());
        }
        let ch = course.lesson(id)?.chapter;
        let all = course.lessons.iter().filter(|l| l.chapter == ch).all(|l| self.done.contains(&l.id));
        if all && !self.paid.contains(&ch) {
            self.paid.push(ch);
            return course.chapters.iter().find(|c| c.n == ch).map(|c| (ch, c.reward));
        }
        None
    }

    /// Whether `topic` should be offered now (first time only); marks it offered.
    pub fn offer(&mut self, topic: &str) -> bool {
        if self.offered.iter().any(|o| o == topic) {
            return false;
        }
        self.offered.push(topic.to_string());
        true
    }
}

/// What the game saw this frame, for a lesson's goal. Counts are totals since the lesson began.
#[derive(Clone, Debug, Default)]
pub struct Signals {
    pub walked: f32,
    pub twisted: bool,
    pub height: f32,
    pub kills: u32,
    pub group_changed: bool,
    pub mode_changed: bool,
    pub cleared: bool,
    pub edits: u32,
    pub elements_changed: u32,
    pub puzzle_solved: bool,
    pub status_seen: bool,
    pub weak_hits: u32,
    pub smoked: bool,
    pub picked_up: u32,
    pub drafted: bool,
    pub warroom: bool,
    pub lanced: bool,
}

/// How far along the goal is, 0 to 1.
pub fn progress(goal: &Goal, s: &Signals) -> f32 {
    let frac = |have: f32| {
        if goal.n <= 0.0 {
            if have > 0.0 {
                1.0
            } else {
                0.0
            }
        } else {
            (have / goal.n).clamp(0.0, 1.0)
        }
    };
    let flag = |b: bool| if b { 1.0 } else { 0.0 };
    match goal.kind.as_str() {
        "walk" => frac(s.walked),
        "twist" => flag(s.twisted),
        "jet" => frac(s.height),
        "kill" => frac(s.kills as f32),
        "group" => flag(s.group_changed),
        "mode" => flag(s.mode_changed),
        "clear" => flag(s.cleared),
        "edits" => frac(s.edits as f32),
        "element" => frac(s.elements_changed as f32),
        "puzzle" => flag(s.puzzle_solved),
        "status" => flag(s.status_seen),
        "weak" => frac(s.weak_hits as f32),
        "smoke" => flag(s.smoked),
        "pickup" => frac(s.picked_up as f32),
        "draft" => flag(s.drafted),
        "warroom" => flag(s.warroom),
        "lance" => flag(s.lanced),
        _ => 0.0,
    }
}

/// The goal in a few words, with the count so far.
pub fn goal_line(goal: &Goal, s: &Signals) -> String {
    let n = goal.n.max(1.0) as u32;
    match goal.kind.as_str() {
        "walk" => format!("WALK {n} M  ({:.0})", s.walked.min(goal.n)),
        "twist" => "TURN THE TORSO WELL AWAY FROM THE LEGS".into(),
        "jet" => format!("GET {n} M OFF THE TABLE  ({:.0})", s.height.min(goal.n)),
        "kill" => format!("DESTROY {n}  ({})", s.kills.min(n)),
        "group" => "CHANGE THE FIRE GROUP".into(),
        "mode" => "CHANGE THE FIRE MODE".into(),
        "clear" => "CLEAR THE WAVE".into(),
        "edits" => format!("CHANGE THE BOT {n} TIME{}  ({})", if n == 1 { "" } else { "S" }, s.edits.min(n)),
        "element" => "CHANGE AN ELEMENT".into(),
        "puzzle" => "SOLVE THE PART".into(),
        "status" => "LEAVE A STATUS EFFECT ON AN ENEMY".into(),
        "weak" => format!("HIT A WEAK SPOT {n} TIMES  ({})", s.weak_hits.min(n)),
        "smoke" => "POP SMOKE".into(),
        "pickup" => "PICK SOMETHING UP".into(),
        "draft" => "KEEP A DRAFTED TILE".into(),
        "warroom" => "OPEN THE WAR ROOM".into(),
        "lance" => "FIRE THE LANCE".into(),
        _ => String::new(),
    }
}

/// The lesson in play.
#[derive(Clone, Debug)]
pub struct Run {
    pub lesson: Lesson,
    pub teacher: String,
    pub signals: Signals,
    pub done: bool,
    /// The game tick it was done on.
    pub done_tick: u32,
}

/// After the last lesson of a new game's first wave the fight starts by itself this many ticks later, for a player who does not press Enter.
pub const FIGHT_AFTER: u32 = 8 * pixbots_sim::TICK_HZ;

impl Run {
    pub fn new(course: &Course, id: &str) -> Option<Run> {
        let l = course.lesson(id)?.clone();
        Some(Run { teacher: course.teacher_of(&l), lesson: l, signals: Signals::default(), done: false, done_tick: 0 })
    }

    /// Check the goal; true the moment it is met.
    pub fn check(&mut self) -> bool {
        if !self.done && progress(&self.lesson.goal, &self.signals) >= 1.0 {
            self.done = true;
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_course_parses_every_goal_is_checkable_and_frank_hands_over_to_peers() {
        let c = Course::parse(include_str!("../../../config/training/lessons.json")).unwrap();
        assert!(c.lessons.len() >= 20 && c.chapters.len() == 7);
        assert_eq!(c.teacher_of(c.lesson("walk").unwrap()), "Frank");
        assert_eq!(c.teacher_of(c.lesson("p1").unwrap()), "Beatrice");
        assert_eq!(c.teacher_of(c.lesson("lance").unwrap()), "Grog", "Grog teaches the Lance");
        assert_eq!(c.lesson_for_topic("lance").map(|l| l.id.as_str()), Some("lance"));
        assert!(c.chapters.iter().filter(|ch| ch.n >= 4).all(|ch| ch.teacher != "Frank"), "peers from chapter 4");
        let mut ids: Vec<&str> = c.lessons.iter().map(|l| l.id.as_str()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), c.lessons.len(), "unique ids");
        assert!(Course::parse(
            r#"{"chapters":[{"n":1,"name":"x","teacher":"F"}],"lessons":[{"id":"a","chapter":1,"title":"t","say":[],"goal":{"kind":"fly"},"done":""}]}"#
        )
        .is_err());
    }

    #[test]
    fn keys_fill_in_and_goals_count_up() {
        let k = |n: &str| (n == "Jumpjet").then(|| "SHIFT L".to_string());
        assert_eq!(with_keys("Hold {Jumpjet} to fly, {Nope} stays", &k), "Hold SHIFT L to fly, NOPE stays");
        let g = Goal { kind: "walk".into(), n: 100.0 };
        let mut s = Signals { walked: 50.0, ..Default::default() };
        assert!((progress(&g, &s) - 0.5).abs() < 1e-6);
        s.walked = 120.0;
        assert_eq!(progress(&g, &s), 1.0);
        assert_eq!(goal_line(&g, &s), "WALK 100 M  (100)");
        assert_eq!(progress(&Goal { kind: "twist".into(), n: 0.0 }, &Signals { twisted: true, ..Default::default() }), 1.0);
    }

    #[test]
    fn every_new_game_opens_with_the_whole_first_chapter_and_pays_for_it_once() {
        let c = Course::load();
        let mut p = Progress::default();
        for (run, paid) in [(1, 1), (2, 0)] {
            let (mut at, mut seen, mut pays) = (c.opening(None), Vec::new(), 0);
            while let Some(l) = at {
                seen.push(l.id.as_str());
                pays += p.finish(&c, &l.id).is_some() as u32;
                at = c.opening(Some(&l.id));
            }
            assert_eq!(seen, ["walk", "torso", "jets"], "new game {run}");
            assert_eq!(pays, paid, "new game {run}");
        }
    }

    #[test]
    fn a_chapter_pays_once_when_its_last_lesson_is_done_and_offers_come_once() {
        let c = Course::parse(include_str!("../../../config/training/lessons.json")).unwrap();
        let mut p = Progress::default();
        assert_eq!(p.finish(&c, "walk"), None);
        assert_eq!(p.finish(&c, "torso"), None);
        assert_eq!(p.finish(&c, "jets"), Some((1, 100)), "chapter 1 done");
        assert_eq!(p.finish(&c, "jets"), None, "paid once");
        assert!(p.offer("vehicle") && !p.offer("vehicle"));
        let d = std::env::temp_dir().join(format!("pixbots_training_{}", std::process::id()));
        p.save(&d);
        assert_eq!(Progress::load(&d), p);
        let _ = std::fs::remove_dir_all(&d);
    }
}
