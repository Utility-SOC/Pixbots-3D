//! The story spine for arc one (design in `docs/STORY_BIBLE.md`, data in `config/story/beats.json`). Thirty beats, one for every fifth
//! wave up to 150. A beat is queued when its wave is cleared and delivered when the player next leaves the garage, so skipping, dying or
//! sprinting never loses one. Pure: callers pass the wave in; nothing here touches the clock or a window.

use serde_json::Value;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    /// The cinematic at an act door (25, 50, ... 150): up to 40 seconds, skippable.
    Full,
    /// A hand-written scene on any other fifth wave (15 to 40 seconds): a rep visit, a tutorial, a drop-off, a bracket discussion, Silas.
    Scene,
    /// One sticky note, radio line, prop or window change (no beat uses this tier since every fifth wave got a scene; the delivery path stays for notes).
    Mini,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Beat {
    pub wave: u32,
    pub tier: Tier,
    pub channel: String,
    /// For a `rep` beat: the maker whose rep visits (a name from `stock::NAMES`).
    pub maker: String,
    /// What the scene is for: `tutorial`, `parents`, `silas`, `bracket`, `door` or `rep` (free text, used by the docs and the checks).
    pub kind: String,
    /// The cutscene file of a hand-written scene (empty for a rep beat, whose file follows his bay, and for a generated one).
    pub scene: String,
    /// A game feature the scene teaches or needs (`paint_shop`, `black_market`, `bodykit_picker`, `editor`, `sponsorship`); empty when none.
    pub requires: String,
    pub title: String,
    pub summary: String,
    pub hint_level: u8,
    pub lines: Vec<String>,
    pub max_seconds: f32,
    pub slip: bool,
    pub arc_end: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Act {
    pub id: u8,
    pub name: String,
    pub first: u32,
    pub last: u32,
    pub hint_level: u8,
    /// Window sky colour and how much haze hangs over it.
    pub sky: [f32; 3],
    pub haze: f32,
}

/// The eight makers' names as the wall's ad boards show them.
pub const MAKER_BOARDS: [&str; 8] = [
    "FARSIGHT OPTICS",
    "AEGIS DYNAMICS",
    "SHADOW SYSTEMS",
    "VELOCITY WORKS",
    "KEENEYE SENSING",
    "PRIME CIRCUITS",
    "GRIDWORK DISTRIBUTION",
    "HEARTWOOD BIOLOGICS",
];

#[derive(Clone, Debug)]
pub struct StoryData {
    pub acts: Vec<Act>,
    pub beats: Vec<Beat>,
    pub slips: Vec<String>,
    /// Scrolling ad boards on the table wall: from this wave, plus the text channels that open at later waves.
    pub scrolling_from: Option<u32>,
    pub ad_channels: Vec<(u32, Vec<String>)>,
    /// How many of the newest channels' slogans are on the boards at once (`wall_ads.channels_shown`, default 2).
    pub ad_channels_shown: usize,
}

fn f3(v: &Value) -> [f32; 3] {
    let g = |i: usize| v.get(i).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32;
    [g(0), g(1), g(2)]
}

pub fn parse(json: &str) -> Result<StoryData, String> {
    let v: Value = serde_json::from_str(json).map_err(|e| format!("story: {e}"))?;
    let mut acts = Vec::new();
    for a in v.get("acts").and_then(|a| a.as_array()).ok_or("story: no acts")? {
        let w = a.get("waves").and_then(|w| w.as_array()).ok_or("story: act without waves")?;
        acts.push(Act {
            id: a.get("id").and_then(|x| x.as_u64()).ok_or("story: act id")? as u8,
            name: a.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            first: w.first().and_then(|x| x.as_u64()).ok_or("story: act first wave")? as u32,
            last: w.get(1).and_then(|x| x.as_u64()).ok_or("story: act last wave")? as u32,
            hint_level: a.get("hint_level").and_then(|x| x.as_u64()).unwrap_or(1) as u8,
            sky: f3(&a["sky"]),
            haze: a.get("haze").and_then(|x| x.as_f64()).unwrap_or(0.0) as f32,
        });
    }
    let mut beats = Vec::new();
    for b in v.get("beats").and_then(|b| b.as_array()).ok_or("story: no beats")? {
        let tier = match b.get("tier").and_then(|t| t.as_str()) {
            Some("full") => Tier::Full,
            Some("scene") => Tier::Scene,
            Some("mini") => Tier::Mini,
            other => return Err(format!("story: bad tier {other:?}")),
        };
        beats.push(Beat {
            wave: b.get("wave").and_then(|x| x.as_u64()).ok_or("story: beat wave")? as u32,
            tier,
            channel: b.get("channel").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            maker: b.get("maker").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            kind: b.get("kind").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            // a scene is a file of the game's own or a mod's: never a path that climbs out or starts at the disk's root
            scene: b.get("scene").and_then(|x| x.as_str()).filter(|s| inside(s)).unwrap_or("").to_string(),
            requires: b.get("requires").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            title: b.get("title").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            summary: b.get("summary").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            hint_level: b.get("hint_level").and_then(|x| x.as_u64()).unwrap_or(1) as u8,
            lines: b.get("lines").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|s| s.as_str().map(str::to_string)).collect()).unwrap_or_default(),
            max_seconds: b.get("max_seconds").and_then(|x| x.as_f64()).unwrap_or(10.0) as f32,
            slip: b.get("slip").and_then(|x| x.as_bool()).unwrap_or(false),
            arc_end: b.get("arc_end").and_then(|x| x.as_bool()).unwrap_or(false),
        });
    }
    beats.sort_by_key(|b| b.wave);
    let slips = v
        .pointer("/frank_slips/lines")
        .and_then(|a| a.as_array())
        .map(|a| a.iter().filter_map(|s| s.as_str().map(str::to_string)).collect())
        .unwrap_or_default();
    let scrolling_from = v.pointer("/wall_ads/scrolling_from_wave").and_then(|x| x.as_u64()).map(|n| n as u32);
    let mut ad_channels: Vec<(u32, Vec<String>)> = v
        .pointer("/wall_ads/text_channels")
        .and_then(|a| a.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|c| {
                    Some((c.get("from_wave")?.as_u64()? as u32, c.get("lines")?.as_array()?.iter().filter_map(|l| l.as_str().map(str::to_string)).collect()))
                })
                .collect()
        })
        .unwrap_or_default();
    ad_channels.sort_by_key(|c| c.0);
    let ad_channels_shown = v.pointer("/wall_ads/channels_shown").and_then(|x| x.as_u64()).map_or(2, |n| n.max(1) as usize);
    Ok(StoryData { acts, beats, slips, scrolling_from, ad_channels, ad_channels_shown })
}

impl StoryData {
    pub fn beat(&self, wave: u32) -> Option<&Beat> {
        self.beats.iter().find(|b| b.wave == wave)
    }

    /// The text that scrolls on the table wall's ad boards at a wave (None before `scrolling_from_wave`): the eight makers' names with the
    /// slogans of the newest `channels_shown` channels between them, like a stadium's boards. The slogans are the soft reveal, so a new act's
    /// lines come in and the oldest roll off (which also keeps the tape, and its vertex count, bounded).
    pub fn ticker_lines(&self, wave: u32) -> Option<Vec<String>> {
        self.ticker_lines_with(wave, &[])
    }

    /// The same with a table's own slogans mixed in among the story's (`stages.json` looks ads).
    pub fn ticker_lines_with(&self, wave: u32, table: &[String]) -> Option<Vec<String>> {
        let from = self.scrolling_from?;
        if wave < from {
            return None;
        }
        let open: Vec<&(u32, Vec<String>)> = self.ad_channels.iter().filter(|(w, _)| *w <= wave).collect();
        let mut slogans: Vec<&String> = open[open.len().saturating_sub(self.ad_channels_shown)..].iter().flat_map(|(_, l)| l.iter()).collect();
        // the table's own lines go in among the story's, every other slot
        for (k, t) in table.iter().enumerate() {
            slogans.insert((k * 2 + 1).min(slogans.len()), t);
        }
        let mut out = Vec::new();
        for i in 0..MAKER_BOARDS.len().max(slogans.len()) {
            if let Some(m) = MAKER_BOARDS.get(i) {
                out.push(m.to_string());
            }
            if let Some(l) = slogans.get(i) {
                out.push(l.to_string());
            }
        }
        Some(out)
    }

    pub fn act_for(&self, wave: u32) -> Option<&Act> {
        let w = wave.max(1);
        self.acts.iter().find(|a| (a.first..=a.last).contains(&w)).or_else(|| self.acts.last())
    }

    /// The window sky colour and haze at a wave: each act's colour sits at the middle of the act and the colours blend between those
    /// anchors, so the sky drifts rather than jumping at the act door.
    pub fn sky_at(&self, wave: u32) -> ([f32; 3], f32) {
        if self.acts.is_empty() {
            return ([0.8, 0.86, 0.93], 0.0);
        }
        let mid = |a: &Act| (a.first as f32 + a.last as f32) * 0.5;
        let w = wave as f32;
        if w <= mid(&self.acts[0]) {
            return (self.acts[0].sky, self.acts[0].haze);
        }
        for pair in self.acts.windows(2) {
            let (a, b) = (&pair[0], &pair[1]);
            if w <= mid(b) {
                let t = (w - mid(a)) / (mid(b) - mid(a)).max(1.0);
                let l = |x: f32, y: f32| x + (y - x) * t;
                return ([l(a.sky[0], b.sky[0]), l(a.sky[1], b.sky[1]), l(a.sky[2], b.sky[2])], l(a.haze, b.haze));
            }
        }
        let last = &self.acts[self.acts.len() - 1]; // not empty: checked above
        (last.sky, last.haze)
    }
}

/// What the shop window shows at a wave (the quiet channel of the story): sky and haze from the act, shutters coming down late, a tall dark
/// figure standing across the street for a stretch (the standing man, beats 45 to 70), and the league banner once the street is shuttered.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowLook {
    pub sky: [f32; 3],
    pub haze: f32,
    /// 0 open .. 1 fully shuttered.
    pub shutter: f32,
    pub figure: bool,
    pub banner: bool,
}

impl StoryData {
    pub fn window_at(&self, wave: u32) -> WindowLook {
        let (sky, haze) = self.sky_at(wave);
        WindowLook { sky, haze, shutter: ((wave as f32 - 100.0) / 40.0).clamp(0.0, 1.0), figure: (45..=70).contains(&wave), banner: wave >= 110 }
    }
}

/// What has been delivered and what waits. Small and serialisable (a list of wave numbers).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct StoryState {
    delivered: BTreeSet<u32>,
    queued: Vec<u32>,
}

/// More than this many waiting mini beats and the oldest are dropped (a full cinematic is never dropped).
pub const MAX_QUEUED_MINI: usize = 3;

impl StoryState {
    pub fn new() -> StoryState {
        StoryState::default()
    }

    /// `wave` was just cleared. Every beat up to it that is neither delivered nor queued joins the queue (so a jumped save, or a beat missed
    /// before the story was enabled, still arrives), oldest first.
    pub fn on_wave_cleared(&mut self, data: &StoryData, wave: u32) {
        for b in data.beats.iter().filter(|b| b.wave <= wave) {
            if !self.delivered.contains(&b.wave) && !self.queued.contains(&b.wave) {
                self.queued.push(b.wave);
            }
        }
        let mut minis: Vec<u32> = self.queued.iter().copied().filter(|w| data.beat(*w).is_some_and(|b| b.tier != Tier::Full)).collect();
        while minis.len() > MAX_QUEUED_MINI {
            let drop = minis.remove(0);
            self.queued.retain(|w| *w != drop);
            self.delivered.insert(drop); // too old to matter: counted as delivered so it does not come back
        }
    }

    pub fn pending(&self) -> usize {
        self.queued.len()
    }

    /// The player is leaving the garage: the next beat to deliver. A full cinematic goes before minis; otherwise oldest first.
    pub fn on_leave_garage(&mut self, data: &StoryData) -> Option<Beat> {
        let pick = self.queued.iter().copied().find(|w| data.beat(*w).is_some_and(|b| b.tier == Tier::Full)).or_else(|| self.queued.first().copied())?;
        self.queued.retain(|w| *w != pick);
        self.delivered.insert(pick);
        data.beat(pick).cloned()
    }

    pub fn delivered_count(&self) -> usize {
        self.delivered.len()
    }

    pub fn to_json(&self) -> String {
        format!("{{\"version\":1,\"delivered\":{:?},\"queued\":{:?}}}", self.delivered.iter().collect::<Vec<_>>(), self.queued)
    }

    pub fn from_json(s: &str) -> Result<StoryState, String> {
        let v: Value = serde_json::from_str(s).map_err(|e| format!("story state: {e}"))?;
        let nums = |k: &str| -> Vec<u32> {
            v.get(k).and_then(|a| a.as_array()).map(|a| a.iter().filter_map(|x| x.as_u64().map(|n| n as u32)).collect()).unwrap_or_default()
        };
        let delivered: BTreeSet<u32> = nums("delivered").into_iter().collect();
        let mut queued = Vec::new();
        for w in nums("queued") {
            if !delivered.contains(&w) && !queued.contains(&w) {
                queued.push(w);
            }
        }
        Ok(StoryState { delivered, queued })
    }
}

/// What to show for a delivered beat.
#[derive(Clone, Debug, PartialEq)]
pub enum Delivery {
    /// A short cinematic: the beat and the cutscene JSON to play.
    Cinematic(Beat, String),
    /// A sticky note: the beat and the text.
    Note(Beat, String),
    /// A hand-written scene (tier scene, or an act door with a scene file): the beat; the app loads `beat.scene`, or for a `rep` beat the file that follows the maker's bay.
    Scene(Beat),
}

/// The player is leaving the garage: take the next queued beat and decide how to show it. A slip beat gets one of Frank's slips appended
/// (one per act, in order). Notes are at most 150 characters.
pub fn deliver(state: &mut StoryState, data: &StoryData) -> Option<Delivery> {
    let mut beat = state.on_leave_garage(data)?;
    if beat.slip && !data.slips.is_empty() {
        let act = data.act_for(beat.wave).map_or(1, |a| a.id.max(1)) as usize; // a mod may number its acts from 0
        beat.lines.push(data.slips[(act - 1) % data.slips.len()].clone());
    }
    Some(match beat.tier {
        Tier::Scene => Delivery::Scene(beat),
        Tier::Full if !beat.scene.is_empty() => Delivery::Scene(beat),
        Tier::Full => {
            let json = scene_json(&beat);
            Delivery::Cinematic(beat, json)
        }
        Tier::Mini => {
            let text: String = match beat.lines.first() {
                Some(l) => format!("{}: {}", beat.title, l),
                None => beat.summary.clone(),
            };
            Delivery::Note(beat, text.chars().take(150).collect())
        }
    })
}

/// Seconds a generated scene looks at the window before cutting to the counter.
pub const WINDOW_SECONDS: f32 = 2.5;

/// A short cutscene (the same JSON the cutscene player reads) generated from a beat's lines: Frank's suit enters, says them, and leaves.
/// Used for any full beat that has no hand-authored scene file.
pub fn scene_json(beat: &Beat) -> String {
    let quoted = |s: &str| Value::from(s).to_string(); // quotes, line breaks and all
    let mut lines = beat.lines.clone();
    if lines.is_empty() {
        lines.push(beat.title.clone());
    }
    let per = ((beat.max_seconds - WINDOW_SECONDS - 3.0).max(3.0) / lines.len() as f32).clamp(2.0, 5.0);
    // open on the shop window (the quiet channel: where the world shows), then cut to the counter
    let mut steps = vec![
        "{ \"cmd\": \"shot\", \"name\": \"window\" }".to_string(),
        format!("{{ \"cmd\": \"wait\", \"duration\": {WINDOW_SECONDS:.1} }}"),
        "{ \"cmd\": \"shot\", \"name\": \"two\" }".to_string(),
        "{ \"cmd\": \"enter\", \"actor\": \"frank\", \"from\": [-0.08, 0.62], \"to\": [0.30, 0.62], \"duration\": 1.0 }".to_string(),
    ];
    for l in &lines {
        steps.push(format!("{{ \"cmd\": \"say\", \"actor\": \"frank\", \"name\": \"Frank\", \"text\": {}, \"auto\": {:.1} }}", quoted(l), per));
    }
    steps.push("{ \"cmd\": \"exit\", \"actor\": \"frank\", \"to\": [1.1, 0.62], \"duration\": 0.8 }".to_string());
    format!(
        "{{ \"background\": {{ \"scene\": \"shop\" }}, \"actors\": {{ \"frank\": {{ \"scale\": 5, \"placeholder_color\": \"#4d8bd4\" }} }}, \"steps\": [{}] }}",
        steps.join(", ")
    )
}

/// A relative path that stays inside the game's folder.
fn inside(path: &str) -> bool {
    !path.contains(':') && !path.starts_with(['/', '\\']) && !path.split(['/', '\\']).any(|p| p == "..")
}

/// The most a scene can run: a delivered cutscene must fit the beat's budget (enter, lines at their pace, exit).
pub fn scene_seconds(beat: &Beat) -> f32 {
    let n = beat.lines.len().max(1) as f32;
    let per = ((beat.max_seconds - WINDOW_SECONDS - 3.0).max(3.0) / n).clamp(2.0, 5.0);
    WINDOW_SECONDS + 1.0 + n * per + 0.8
}

#[cfg(test)]
mod tests {
    use super::*;

    fn real() -> StoryData {
        let p = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/story/beats.json");
        parse(&std::fs::read_to_string(p).expect("config/story/beats.json")).expect("parses")
    }

    #[test]
    fn the_real_file_has_thirty_beats_on_every_fifth_wave_and_six_acts() {
        let d = real();
        assert_eq!(d.beats.iter().map(|b| b.wave).collect::<Vec<_>>(), (1..=30).map(|k| k * 5).collect::<Vec<_>>());
        assert_eq!(d.acts.len(), 6);
        assert_eq!(d.beats.iter().filter(|b| b.tier == Tier::Full).map(|b| b.wave).collect::<Vec<_>>(), vec![25, 50, 75, 100, 125, 150]);
        // every fifth wave is a cinematic: a full one at an act door, a scene on the rest
        assert!(d.beats.iter().all(|b| b.tier == Tier::Full || b.tier == Tier::Scene), "every fifth wave has a cinematic");
        assert!(d.beats.iter().all(|b| b.max_seconds <= 40.0 && b.max_seconds >= 25.0));
        assert_eq!(d.beats.iter().filter(|b| b.arc_end).map(|b| b.wave).collect::<Vec<_>>(), vec![150]);
        assert!(d.slips.len() >= 8);
        // acts tile 1..=150 with no gap or overlap
        let mut next = 1;
        for a in &d.acts {
            assert_eq!(a.first, next);
            next = a.last + 1;
        }
        assert_eq!(next, 151);
    }

    /// The writing brief: parents who are grateful, several bracket set-ups, a shady kid who opens the black market, tutorials, and a visit from every maker's rep;
    /// every scene file exists, parses, and only uses actors it declares.
    #[test]
    fn every_scene_exists_parses_and_the_cast_of_kinds_is_all_there() {
        let d = real();
        let count = |k: &str| d.beats.iter().filter(|b| b.kind == k).count();
        assert!(count("parents") >= 3, "parents' scenes");
        assert!(count("bracket") >= 4, "bracket set-ups");
        assert!(count("silas") >= 3, "Silas: intro, the black market, leaving");
        assert!(count("tutorial") >= 3, "tutorials: paint, body kit, tiles");
        assert_eq!(count("rep"), 8, "a visit from every maker's rep");
        assert_eq!(count("door"), 6);
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
        let mut without_frank = 0;
        for b in &d.beats {
            if b.channel == "rep" {
                continue; // a rep's scene follows his bay: checked in stock.rs
            }
            assert!(!b.scene.is_empty(), "beat {} names a scene file", b.wave);
            let text = std::fs::read_to_string(format!("{root}/{}", b.scene)).unwrap_or_else(|e| panic!("{}: {e}", b.scene));
            let sc = crate::cutscene::parse_scene(&text).unwrap_or_else(|e| panic!("{}: {e}", b.scene));
            let secs: f32 = sc.steps.len() as f32; // a sanity bound only: the real length is checked by tools/validate_story.py
            assert!(secs > 5.0, "{} has something in it", b.scene);
            if !sc.actors.iter().any(|a| a.id == "frank") {
                without_frank += 1;
            }
        }
        assert!((2..=6).contains(&without_frank), "Frank is not in every scene (the kids carry some), but he is in most: {without_frank} without him");
    }

    #[test]
    fn a_beat_waits_in_the_queue_until_you_leave_the_garage() {
        let d = real();
        let mut s = StoryState::new();
        s.on_wave_cleared(&d, 4);
        assert_eq!(s.pending(), 0, "nothing before wave 5");
        s.on_wave_cleared(&d, 5);
        assert_eq!(s.pending(), 1);
        s.on_wave_cleared(&d, 5);
        assert_eq!(s.pending(), 1, "clearing again does not queue twice");
        let b = s.on_leave_garage(&d).expect("a beat");
        assert_eq!(b.wave, 5);
        assert_eq!(s.pending(), 0);
        assert!(s.on_leave_garage(&d).is_none());
        s.on_wave_cleared(&d, 6);
        assert!(s.on_leave_garage(&d).is_none(), "wave 5's beat never repeats");
    }

    #[test]
    fn a_skipped_or_died_before_leaving_wave_loses_nothing() {
        let d = real();
        let mut s = StoryState::new();
        // clear 5 and 10 and never visit the garage; the beats wait
        s.on_wave_cleared(&d, 5);
        s.on_wave_cleared(&d, 10);
        assert_eq!(s.pending(), 2);
        assert_eq!(s.on_leave_garage(&d).unwrap().wave, 5, "oldest first");
        assert_eq!(s.on_leave_garage(&d).unwrap().wave, 10);
        // dying in wave 14 (never cleared) queues nothing new
        s.on_wave_cleared(&d, 10);
        assert_eq!(s.pending(), 0);
    }

    #[test]
    fn a_jumped_save_catches_up_but_never_floods() {
        let d = real();
        let mut s = StoryState::new();
        s.on_wave_cleared(&d, 60); // twelve beats due at once
        assert!(s.pending() <= MAX_QUEUED_MINI + 2, "queue stays bounded: {}", s.pending());
        // both full cinematics (25, 50) survive the cap, and are delivered first
        assert_eq!(s.on_leave_garage(&d).unwrap().wave, 25);
        assert_eq!(s.on_leave_garage(&d).unwrap().wave, 50);
        // the rest are the three newest minis
        let rest: Vec<u32> = std::iter::from_fn(|| s.on_leave_garage(&d)).map(|b| b.wave).collect();
        assert_eq!(rest, vec![45, 55, 60]);
    }

    #[test]
    fn state_round_trips_through_json_and_rejects_nothing_harmful() {
        let d = real();
        let mut s = StoryState::new();
        s.on_wave_cleared(&d, 25);
        let b = s.on_leave_garage(&d).unwrap();
        assert_eq!(b.wave, 25);
        let back = StoryState::from_json(&s.to_json()).unwrap();
        assert_eq!(back, s);
        assert!(StoryState::from_json("not json").is_err());
        let odd = StoryState::from_json("{\"delivered\":[5,5],\"queued\":[5,10,10,\"x\"]}").unwrap();
        assert_eq!(odd.pending(), 1, "a queued beat that is also delivered, and duplicates, are dropped");
    }

    #[test]
    fn the_window_sky_drifts_smoothly_across_acts_and_stays_in_range() {
        let d = real();
        let mut prev = d.sky_at(1).0;
        let mut biggest_step = 0.0f32;
        for w in 2..=200u32 {
            let (c, h) = d.sky_at(w);
            assert!(c.iter().all(|x| (0.0..=1.0).contains(x)) && (0.0..=1.0).contains(&h), "wave {w}");
            for k in 0..3 {
                biggest_step = biggest_step.max((c[k] - prev[k]).abs());
            }
            prev = c;
        }
        assert!(biggest_step < 0.08, "no jump at an act door: {biggest_step}");
        // the sky darkens over the arc
        let lum = |c: [f32; 3]| c[0] + c[1] + c[2];
        assert!(lum(d.sky_at(1).0) > lum(d.sky_at(75).0) && lum(d.sky_at(75).0) > lum(d.sky_at(150).0));
        assert!(d.sky_at(150).1 > d.sky_at(1).1, "haze grows");
        assert_eq!(d.act_for(150).unwrap().id, 6);
        assert_eq!(d.act_for(1).unwrap().id, 1);
        assert_eq!(d.act_for(999).unwrap().id, 6, "past 150 stays in the last act until arc two");
    }

    #[test]
    fn delivery_hands_over_a_scene_for_every_fifth_wave_adds_slips_and_generates_a_cinematic_only_for_a_door_without_a_scene_file() {
        let d = real();
        let mut s = StoryState::new();
        s.on_wave_cleared(&d, 25);
        // wave 25 is an act door with a scene file and a slip: the scene plays first, the slip is kept for the note fallback
        match deliver(&mut s, &d) {
            Some(Delivery::Scene(b)) => {
                assert_eq!(b.wave, 25);
                assert!(b.lines.len() > d.beat(25).unwrap().lines.len(), "the slip was appended");
            }
            other => panic!("expected a scene, got {other:?}"),
        }
        assert!(deliver(&mut s, &d).is_some(), "the earlier waves' beats were queued behind it");
        // a door with no scene file still plays a generated cinematic from its lines
        let mut bare = d.clone();
        for b in bare.beats.iter_mut().filter(|b| b.wave == 50) {
            b.scene.clear();
        }
        let mut s = StoryState::new();
        let mut got = None;
        for w in (5..=50).step_by(5) {
            s.on_wave_cleared(&bare, w);
        }
        while let Some(x) = deliver(&mut s, &bare) {
            if let Delivery::Cinematic(b, json) = x {
                assert_eq!(b.wave, 50);
                assert!(crate::cutscene::parse_scene(&json).is_ok());
                got = Some(b.wave);
            }
        }
        assert_eq!(got, Some(50));
        // every beat of the whole arc delivers, in order, exactly once
        let mut s = StoryState::new();
        let mut seen = Vec::new();
        for w in (5..=150).step_by(5) {
            s.on_wave_cleared(&d, w);
            while let Some(x) = deliver(&mut s, &d) {
                seen.push(match x {
                    Delivery::Scene(b) | Delivery::Cinematic(b, _) | Delivery::Note(b, _) => b.wave,
                });
            }
        }
        assert_eq!(seen, (1..=30).map(|k| k * 5).collect::<Vec<_>>());
    }

    #[test]
    fn the_wall_ads_soft_reveal_the_world_a_little_more_each_act() {
        let d = real();
        let at = |w: u32| d.ticker_lines(w).expect("the boards scroll from the first wave");
        let has = |w: u32, t: &str| at(w).iter().any(|l| l.contains(t));
        // the makers are always there, with cheerful slogans between them
        for w in [1, 50, 150] {
            assert!(MAKER_BOARDS.iter().all(|m| at(w).iter().any(|l| l == m)), "wave {w}: every maker's board");
        }
        assert!(has(1, "FEEL GOOD") && !has(1, "SUN"), "wave 1 is only cheerful");
        assert!(has(10, "ISN'T A SUN TODAY"), "the first odd note comes late in act one");
        assert!(has(26, "TODAY'S AIR") && has(51, "CLOSED FOR MAINTENANCE") && has(76, "WATCHING YOU PLAY"));
        assert!(has(100, "STAY INSIDE") && has(126, "ALWAYS LISTENING") && has(140, "SKY IS SPONSORED"));
        assert!(!has(100, "FEEL GOOD"), "older slogans roll off as the newer ones come in");
        assert!(at(2)[0] == MAKER_BOARDS[0] && at(2)[1] == "FEEL GOOD!", "a maker, then a slogan, like a stadium's boards");
        for w in 1..=200 {
            let lines = at(w);
            assert!(lines.len() <= MAKER_BOARDS.len() * 2 + 2, "wave {w}: the tape stays short ({} lines)", lines.len());
            for l in &lines {
                assert!(l.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || " .,!-:'".contains(c)), "the board font has no glyph for {l:?}");
            }
        }
    }

    #[test]
    fn the_window_closes_over_the_arc_and_never_reopens() {
        let d = real();
        assert_eq!(d.window_at(1).shutter, 0.0);
        assert_eq!(d.window_at(150).shutter, 1.0);
        let mut prev = 0.0;
        for w in 1..=160 {
            let l = d.window_at(w);
            assert!(l.shutter >= prev, "shutters never rise (wave {w})");
            prev = l.shutter;
            assert!((0.0..=1.0).contains(&l.shutter));
        }
        assert!(!d.window_at(44).figure && d.window_at(45).figure && d.window_at(70).figure && !d.window_at(71).figure);
        assert!(!d.window_at(109).banner && d.window_at(110).banner && d.window_at(150).banner);
    }

    #[test]
    fn every_full_beat_makes_a_valid_short_scene() {
        let d = real();
        for b in d.beats.iter().filter(|b| b.tier == Tier::Full) {
            let json = scene_json(b);
            let scene = crate::cutscene::parse_scene(&json).unwrap_or_else(|e| panic!("beat {}: {e}", b.wave));
            assert!(!scene.steps.is_empty());
            assert!(scene_seconds(b) <= b.max_seconds + 0.01, "beat {} scene runs {:.1} s of {:.0}", b.wave, scene_seconds(b), b.max_seconds);
            assert!(!b.lines.is_empty(), "full beat {} needs spoken lines", b.wave);
        }
        // a line with quotes cannot break the JSON
        let mut b = d.beats[4].clone();
        b.lines = vec!["He said \"hi\" and left.".to_string()];
        assert!(crate::cutscene::parse_scene(&scene_json(&b)).is_ok());
    }
}
