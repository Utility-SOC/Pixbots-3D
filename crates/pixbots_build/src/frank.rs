//! The shopkeeper's tip engine (design in `docs/FRANK.md`). Lines are data: each has a situation `tag`, text, and an optional `topic` it
//! teaches. The engine never repeats a line in a session, never speaks a silenced topic (the "I know this" stamp), and cools each tag
//! down so one situation does not fire twice in a row. It is pure: callers pass the time in.

use serde_json::Value;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub id: String,
    pub tag: String,
    pub text: String,
    /// What the line teaches, so the stamp can silence it for good.
    pub topic: Option<String>,
}

/// Parse `[{ "id", "tag", "text", "topic"? }, ...]`. Entries without a tag or text are skipped.
pub fn parse_lines(json: &str) -> Result<Vec<Line>, String> {
    let v: Value = serde_json::from_str(json).map_err(|e| format!("frank lines: {e}"))?;
    let arr = v.as_array().ok_or("frank lines: expected an array")?;
    let mut out = Vec::new();
    for (i, e) in arr.iter().enumerate() {
        let (Some(tag), Some(text)) = (e.get("tag").and_then(|t| t.as_str()), e.get("text").and_then(|t| t.as_str())) else { continue };
        if tag.is_empty() || text.is_empty() {
            continue;
        }
        out.push(Line {
            id: e.get("id").and_then(|t| t.as_str()).map(str::to_string).unwrap_or_else(|| format!("{tag}-{i}")),
            tag: tag.to_string(),
            text: text.to_string(),
            topic: e.get("topic").and_then(|t| t.as_str()).map(str::to_string),
        });
    }
    Ok(out)
}

pub struct Frank {
    lines: Vec<Line>,
    spoken: HashSet<String>,
    silenced: HashSet<String>,
    last_said: HashMap<String, f32>,
    /// Seconds a tag stays quiet after it speaks.
    pub cooldown: f32,
    rng: u64,
}

impl Frank {
    pub fn new(lines: Vec<Line>, seed: u64) -> Frank {
        Frank { lines, spoken: HashSet::new(), silenced: HashSet::new(), last_said: HashMap::new(), cooldown: 25.0, rng: seed | 1 }
    }

    fn next(&mut self) -> u64 {
        // xorshift64*: plenty for picking among a handful of lines, and deterministic
        self.rng ^= self.rng >> 12;
        self.rng ^= self.rng << 25;
        self.rng ^= self.rng >> 27;
        self.rng.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// The "I know this" stamp: never say anything about `topic` again.
    pub fn silence(&mut self, topic: &str) {
        self.silenced.insert(topic.to_string());
    }

    /// Something for situation `tag` at time `now` (seconds), or None if every line for it was spoken, silenced, or the tag is cooling down.
    pub fn say(&mut self, tag: &str, now: f32) -> Option<Line> {
        if self.last_said.get(tag).map_or(false, |t| now - t < self.cooldown) {
            return None;
        }
        let fresh: Vec<usize> = (0..self.lines.len())
            .filter(|&i| {
                let l = &self.lines[i];
                l.tag == tag && !self.spoken.contains(&l.id) && !l.topic.as_ref().map_or(false, |t| self.silenced.contains(t))
            })
            .collect();
        if fresh.is_empty() {
            return None;
        }
        let pick = fresh[(self.next() % fresh.len() as u64) as usize];
        let line = self.lines[pick].clone();
        self.spoken.insert(line.id.clone());
        self.last_said.insert(tag.to_string(), now);
        Some(line)
    }

    /// A new session: every line may be spoken again.
    pub fn new_session(&mut self) {
        self.spoken.clear();
        self.last_said.clear();
    }

    pub fn line_count(&self) -> usize {
        self.lines.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINES: &str = r#"[
        {"id":"a1","tag":"garage_return","text":"Welcome back."},
        {"id":"a2","tag":"garage_return","text":"Back already.","topic":"returning"},
        {"id":"b1","tag":"first_nuke","text":"Slot four.","topic":"nuke"},
        {"tag":"idle","text":"No rush."},
        {"tag":"","text":"ignored"},
        {"id":"x"}
    ]"#;

    #[test]
    fn parses_lines_and_skips_incomplete_ones() {
        let l = parse_lines(LINES).unwrap();
        assert_eq!(l.len(), 4, "the empty-tag and the text-less entries are skipped");
        assert_eq!(l[3].id, "idle-3", "an id is made up when missing");
        assert!(parse_lines("{}").is_err());
    }

    #[test]
    fn never_repeats_a_line_in_a_session() {
        let mut f = Frank::new(parse_lines(LINES).unwrap(), 7);
        f.cooldown = 0.0;
        let a = f.say("garage_return", 0.0).unwrap();
        let b = f.say("garage_return", 1.0).unwrap();
        assert_ne!(a.id, b.id);
        assert!(f.say("garage_return", 2.0).is_none(), "both spoken: silence, not a repeat");
        f.new_session();
        assert!(f.say("garage_return", 3.0).is_some(), "a new session starts fresh");
    }

    #[test]
    fn the_stamp_silences_a_topic_and_a_tag_cools_down() {
        let mut f = Frank::new(parse_lines(LINES).unwrap(), 7);
        f.silence("nuke");
        assert!(f.say("first_nuke", 0.0).is_none(), "silenced topic stays silent");
        assert!(f.say("idle", 0.0).is_some());
        let mut g = Frank::new(parse_lines(LINES).unwrap(), 7);
        assert!(g.say("garage_return", 0.0).is_some());
        assert!(g.say("garage_return", 5.0).is_none(), "cooling down (25 s)");
        assert!(g.say("garage_return", 30.0).is_some(), "and then the other line");
    }

    #[test]
    fn the_shipped_line_files_parse_and_cover_the_same_situations() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../config");
        let a = parse_lines(&std::fs::read_to_string(root.join("frank_lines_a.json")).unwrap()).unwrap();
        let b = parse_lines(&std::fs::read_to_string(root.join("frank_lines_b.json")).unwrap()).unwrap();
        let tags = |l: &[Line]| l.iter().map(|x| x.tag.clone()).collect::<std::collections::BTreeSet<_>>();
        assert_eq!(tags(&a), tags(&b), "both voices answer the same situations");
        for l in a.iter().chain(b.iter()) {
            assert!(l.text.chars().count() <= 140, "{}: a tip is two short lines, not a wall ({} chars)", l.id, l.text.chars().count());
        }
        let ids: HashSet<_> = a.iter().chain(b.iter()).map(|l| &l.id).collect();
        assert_eq!(ids.len(), a.len() + b.len(), "ids are unique");
    }
}
