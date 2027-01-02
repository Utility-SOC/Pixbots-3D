//! Saved runs (the user, 2026-11-26: "I need a game save option", then "save slots/unlimited saves"): `<data>/saves/<name>.json` with its bot
//! in `<name>.build.json`. The slot `auto` is written at every wave cleared; SAVE in the pause menu writes a new slot every time (`save-<time>`),
//! so there is no limit. LOAD (the pause menu or the main menu) lists them newest first and starts the game again with `--continue NAME`.
//! (The single `run.json` of the first version is moved in as `auto` the first time the list is read.) A run resumes at the start of a wave (the sim is deterministic and a wave restarts cleanly), so a save made mid-wave
//! resumes at that wave and a save made after a clear resumes at the next one; a clear that is due a tournament resumes at that wave, so the
//! tournament is not skipped. The save before is kept as `run.json.bak`.
//! What the run carries: the wave, the score, the lives left, the stash (tiles, parts, scrap), the bot, the difficulty, the maker, and the story
//! so far. Money, paint, the War Room, the trophies and the rivals already live in their own files.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const FILE: &str = "run.json";
pub const BUILD_FILE: &str = "run_build.json";
pub const VERSION: u32 = 1;
/// The slot written at every wave cleared.
pub const AUTO: &str = "auto";

/// One saved run as the menus list it.
#[derive(Clone, Debug, PartialEq)]
pub struct Slot {
    pub name: String,
    pub save: RunSave,
    pub build: PathBuf,
}

impl Slot {
    /// "AUTOSAVE  WAVE 12  HARD  2026-11-26 14:03" (UTC).
    pub fn label(&self) -> String {
        let d = pixbots_sim::Difficulty::ALL.get(self.save.difficulty).map_or("?", |d| d.name()).to_uppercase();
        format!("{}  WAVE {}  {}  {}", if self.name == AUTO { "AUTOSAVE" } else { "SAVE" }, self.save.wave, d, when(self.save.saved_at))
    }
}

/// Seconds since 1970 as "YYYY-MM-DD HH:MM" (UTC), without a date library.
pub fn when(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let (h, m) = ((secs % 86_400) / 3600, (secs % 3600) / 60);
    // days to a civil date (Howard Hinnant's algorithm)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + (mo <= 2) as i64;
    format!("{y:04}-{mo:02}-{d:02} {h:02}:{m:02}")
}

fn saves(dir: &Path) -> PathBuf {
    dir.join("saves")
}

/// A name for a new manual save, unique in `dir`.
pub fn new_name(dir: &Path) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let mut name = format!("save-{now}");
    let mut k = 2;
    while saves(dir).join(format!("{name}.json")).exists() {
        name = format!("save-{now}-{k}");
        k += 1;
    }
    name
}

/// Every saved run in `dir`, newest first (the first version's single save moved in as the autosave).
pub fn list(dir: &Path) -> Vec<Slot> {
    let sd = saves(dir);
    if dir.join(FILE).exists() && !sd.join(format!("{AUTO}.json")).exists() {
        let _ = std::fs::create_dir_all(&sd);
        let _ = std::fs::rename(dir.join(FILE), sd.join(format!("{AUTO}.json")));
        let _ = std::fs::rename(dir.join(BUILD_FILE), sd.join(format!("{AUTO}.build.json")));
    }
    let mut out: Vec<Slot> = std::fs::read_dir(&sd)
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| {
                    let f = e.file_name().to_string_lossy().to_string();
                    let name = f.strip_suffix(".json").filter(|n| !n.ends_with(".build"))?.to_string();
                    read_slot(dir, &name).map(|(save, build)| Slot { name, save, build })
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by(|a, b| b.save.saved_at.cmp(&a.save.saved_at).then(a.name.cmp(&b.name)));
    out
}

/// One saved run by name.
pub fn read_slot(dir: &Path, name: &str) -> Option<(RunSave, PathBuf)> {
    if name.contains('/') || name.contains("..") {
        return None;
    }
    let sd = saves(dir);
    let mut r: RunSave = serde_json::from_str(&std::fs::read_to_string(sd.join(format!("{name}.json"))).ok()?).ok()?;
    r.tidy();
    let bp = sd.join(format!("{name}.build.json"));
    (r.wave >= 1 && bp.exists()).then_some((r, bp))
}

/// Remove a saved run.
pub fn delete_slot(dir: &Path, name: &str) {
    if name.contains('/') || name.contains("..") {
        return;
    }
    let sd = saves(dir);
    let _ = std::fs::remove_file(sd.join(format!("{name}.json")));
    let _ = std::fs::remove_file(sd.join(format!("{name}.build.json")));
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedPart {
    pub slot: u8,
    pub rarity: u8,
    pub seed: u32,
    pub prefix: String,
    pub kit: u8,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RunSave {
    pub version: u32,
    /// The wave the run picks up at.
    pub wave: u32,
    pub score: u32,
    pub lives: u32,
    /// `pixbots_sim::Difficulty::ALL` index.
    pub difficulty: usize,
    pub maker: Option<usize>,
    /// The stash: (tile type, rarity, count).
    pub tiles: Vec<(String, u8, u32)>,
    /// Upgraded tiles of the stash: (tile type, rarity, level, count).
    pub upgraded: Vec<(String, u8, u8, u32)>,
    /// Makers' own tiles in the stash: (tile type, rarity, level, count). And whether the run has had the one it starts with.
    pub makers_own: Vec<(String, u8, u8, u32)>,
    pub makers_given: bool,
    pub parts: Vec<SavedPart>,
    /// The layouts of parts taken off: a part code and the hexes whose tile was missing (`garage/layouts.rs`).
    pub layouts: Vec<(String, Vec<(i32, i32)>)>,
    /// Drone Bays of each rarity that have given up the mount they came with (`garage/bays.rs`).
    pub opened_bays: [u32; 5],
    /// The other built bots (`garage/bots.rs`); none in a save from before there were any.
    pub bots: crate::garage::bots::SavedBots,
    pub scrap: u32,
    pub story_wave: u32,
    pub story: Option<pixbots_build::story::StoryState>,
    /// Draft offers not answered yet: the wave each came from and its three tiles (type, rarity).
    pub offers: Vec<(u32, Vec<(String, u8)>)>,
    /// Seconds since 1970 when it was written (shown on the menus).
    pub saved_at: u64,
}

impl RunSave {
    /// Bring a damaged or hand-edited save back inside what the game can hold, and keep the rest of it: a run is worth more than a wrong number.
    fn tidy(&mut self) {
        const MANY: u32 = 1_000_000;
        self.wave = self.wave.min(MANY);
        self.story_wave = self.story_wave.min(MANY);
        self.lives = self.lives.min(1000);
        self.score = self.score.min(u32::MAX / 2); // both still have to grow
        self.scrap = self.scrap.min(u32::MAX / 2);
        // a line of no tiles would turn into four billion when one is taken from it
        self.tiles.retain(|t| t.2 > 0);
        self.upgraded.retain(|t| t.3 > 0);
        self.makers_own.retain(|t| t.3 > 0);
        self.makers_own.truncate(100);
        self.tiles.truncate(1000);
        self.upgraded.truncate(1000);
        for (rarity, n) in
            self.tiles.iter_mut().map(|t| (&mut t.1, &mut t.2)).chain(self.upgraded.iter_mut().chain(&mut self.makers_own).map(|t| (&mut t.1, &mut t.3)))
        {
            (*rarity, *n) = ((*rarity).min(4), (*n).min(MANY));
        }
        for t in self.upgraded.iter_mut().chain(&mut self.makers_own) {
            t.2 = t.2.min(pixbots_sim::MAX_TILE_LEVEL);
        }
        self.offers.retain(|o| o.0 > 0 && o.1.len() == 3 && o.1.iter().all(|t| pixbots_sim::loot::TILE_TYPES.contains(&pixbots_sim::loot::name_now(&t.0))));
        self.offers.truncate(20);
        for t in self.offers.iter_mut().flat_map(|o| o.1.iter_mut()) {
            t.1 = t.1.min(4);
        }
        self.parts.truncate(10_000);
        for p in &mut self.parts {
            (p.rarity, p.kit) = (p.rarity.min(4), p.kit.min(2));
        }
    }
}

/// A draft offer as it is saved.
pub fn from_offer(o: &(u32, [pixbots_sim::LootTile; 3])) -> (u32, Vec<(String, u8)>) {
    (o.0, o.1.iter().map(|t| (t.tile_type.clone(), t.rarity)).collect())
}

/// The saved draft offers, ready to go up again.
pub fn to_offers(r: &RunSave) -> Vec<(u32, [pixbots_sim::LootTile; 3])> {
    let three = |o: &(u32, Vec<(String, u8)>)| <[_; 3]>::try_from(o.1.iter().map(|t| pixbots_sim::LootTile::new(&t.0, t.1)).collect::<Vec<_>>()).ok();
    r.offers.iter().filter_map(|o| Some((o.0, three(o)?))).collect()
}

/// The wave a run saved now picks up at: the next one after a clear (unless a tournament is due after it), else the one being fought.
pub fn resume_wave(wave: u32, cleared: bool) -> u32 {
    if !cleared || wave == 0 {
        return wave.max(1);
    }
    if wave.is_multiple_of(25) {
        wave // a tournament follows this wave: play it again and the tournament comes after
    } else {
        wave + 1
    }
}

/// The stash as it is saved.
pub fn from_haul(h: &pixbots_sim::world::Haul) -> (Vec<(String, u8, u32)>, Vec<SavedPart>, u32) {
    let tiles = h.tiles.iter().filter(|(t, _)| t.level <= 1 && !t.makers).map(|(t, n)| (t.tile_type.clone(), t.rarity, *n)).collect();
    let parts = h.parts.iter().map(|p| SavedPart { slot: p.slot, rarity: p.rarity, seed: p.seed, prefix: p.prefix.to_string(), kit: p.kit }).collect();
    (tiles, parts, h.scrap)
}

/// The stash's upgraded tiles as they are saved (`from_haul` holds the rest).
pub fn upgraded_of(h: &pixbots_sim::world::Haul) -> Vec<(String, u8, u8, u32)> {
    h.tiles.iter().filter(|(t, _)| t.level > 1 && !t.makers).map(|(t, n)| (t.tile_type.clone(), t.rarity, t.level, *n)).collect()
}

/// The makers' own tiles in the stash as they are saved.
pub fn makers_own_of(h: &pixbots_sim::world::Haul) -> Vec<(String, u8, u8, u32)> {
    h.tiles.iter().filter(|(t, _)| t.makers).map(|(t, n)| (t.tile_type.clone(), t.rarity, t.level, *n)).collect()
}

/// A saved part's name back as the game's own words (the only prefixes there are).
fn prefix(s: &str) -> &'static str {
    match s {
        "Boss" => "Boss",
        "Prize" => "Prize",
        "Debug" => "Debug",
        _ => "Salvaged",
    }
}

/// The saved stash as the sim's.
pub fn to_haul(r: &RunSave) -> pixbots_sim::world::Haul {
    pixbots_sim::world::Haul {
        tiles: r
            .tiles
            .iter()
            .map(|(t, rar, n)| (pixbots_sim::LootTile::new(t, *rar), *n))
            .chain(r.upgraded.iter().map(|(t, rar, lv, n)| (pixbots_sim::LootTile::leveled(t, *rar, *lv), *n)))
            .chain(r.makers_own.iter().map(|(t, rar, lv, n)| (pixbots_sim::LootTile::leveled(t, *rar, *lv).makers(true), *n)))
            .collect(),
        parts: r
            .parts
            .iter()
            .map(|p| pixbots_sim::loot::ComponentDrop { slot: p.slot, rarity: p.rarity, seed: p.seed, prefix: prefix(&p.prefix), kit: p.kit })
            .collect(),
        scrap: r.scrap,
    }
}

/// Write the run and its bot as slot `name` in `dir`.
pub fn write_slot(dir: &Path, name: &str, r: &RunSave, build: &pixbots_build::model::Build) -> Result<(), String> {
    if name.is_empty() || name.contains('/') || name.contains("..") {
        return Err(format!("not a save name: {name}"));
    }
    let sd = saves(dir);
    std::fs::create_dir_all(&sd).map_err(|e| e.to_string())?;
    pixbots_build::save::save_build(build, &sd.join(format!("{name}.build.json")))?;
    let mut r = r.clone();
    r.version = VERSION;
    r.saved_at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    // write to a temporary name and rename, so a crash mid-write never leaves half a save
    let tmp = sd.join(format!("{name}.json.tmp"));
    std::fs::write(&tmp, serde_json::to_string_pretty(&r).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, sd.join(format!("{name}.json"))).map_err(|e| e.to_string())
}

/// Record the story's progress in slot `name` without touching the rest of the save. A slot from another point of the story, or with no
/// story, is left alone.
pub fn mark_story(dir: &Path, name: &str, story: &pixbots_build::story::StoryState, story_wave: u32) -> Result<(), String> {
    let Some((mut r, _)) = read_slot(dir, name) else { return Ok(()) };
    if r.story.is_none() || r.story_wave != story_wave {
        return Ok(());
    }
    r.story = Some(story.clone());
    let sd = saves(dir);
    let tmp = sd.join(format!("{name}.json.tmp"));
    std::fs::write(&tmp, serde_json::to_string_pretty(&r).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, sd.join(format!("{name}.json"))).map_err(|e| e.to_string())
}

/// The newest saved run in `dir`, if any.
pub fn read(dir: &Path) -> Option<(RunSave, PathBuf)> {
    list(dir).into_iter().next().map(|s| (s.save, s.build))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_saves_and_reads_back_with_its_stash_and_keeps_the_last_save() {
        let dir = std::env::temp_dir().join(format!("pixbots-runsave-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut haul = pixbots_sim::world::Haul::default();
        haul.tiles.push((pixbots_sim::LootTile::new("Amplifier", 2), 3));
        haul.parts.push(pixbots_sim::loot::ComponentDrop { slot: 3, rarity: 4, seed: 77, prefix: "Prize", kit: 2 });
        haul.tiles.push((pixbots_sim::LootTile::leveled("Amplifier", 2, 4), 1));
        haul.scrap = 125;
        let (tiles, parts, scrap) = from_haul(&haul);
        let upgraded = upgraded_of(&haul);
        let mut story = pixbots_build::story::StoryState::new();
        let data =
            pixbots_build::story::parse(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/story/beats.json")).unwrap()).unwrap();
        story.on_wave_cleared(&data, 5);
        let r = RunSave {
            wave: 12,
            score: 4400,
            lives: 2,
            difficulty: 3,
            maker: Some(4),
            tiles,
            upgraded,
            parts,
            scrap,
            story_wave: 11,
            story: Some(story.clone()),
            ..Default::default()
        };
        let build = pixbots_build::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap();
        write_slot(&dir, AUTO, &r, &build).unwrap();
        let (back, bp) = read(&dir).expect("it reads back");
        assert_eq!((back.wave, back.score, back.lives, back.difficulty, back.maker, back.scrap), (12, 4400, 2, 3, Some(4), 125));
        assert_eq!(back.story, Some(story.clone()), "the story so far");
        let mut seen = story;
        let _ = seen.on_leave_garage(&data);
        mark_story(&dir, AUTO, &seen, 10).unwrap();
        assert_ne!(read(&dir).unwrap().0.story, Some(seen.clone()), "another point of the story is left alone");
        mark_story(&dir, AUTO, &seen, 11).unwrap();
        let marked = read(&dir).unwrap().0;
        assert_eq!((marked.story, marked.wave, marked.saved_at), (Some(seen), 12, back.saved_at), "only the story changes");
        assert_eq!(to_haul(&back), haul, "the stash, parts and all");
        assert_eq!(pixbots_build::load_build(&bp.to_string_lossy()).unwrap().parts.len(), build.parts.len(), "the bot");
        // a manual save is a new slot every time: nothing is overwritten
        std::thread::sleep(std::time::Duration::from_millis(1100));
        let n1 = new_name(&dir);
        write_slot(&dir, &n1, &RunSave { wave: 13, ..back.clone() }, &build).unwrap();
        let n2 = new_name(&dir);
        assert_ne!(n1, n2, "two saves in the same second get different names");
        write_slot(&dir, &n2, &RunSave { wave: 14, ..back.clone() }, &build).unwrap();
        let all = list(&dir);
        assert_eq!(all.len(), 3, "the autosave and two saves");
        assert!(all[0].save.saved_at >= all[2].save.saved_at, "newest first");
        assert!(
            all.iter().any(|s| s.name == AUTO && s.label().starts_with("AUTOSAVE  WAVE 12  HARD")),
            "{:?}",
            all.iter().map(|s| s.label()).collect::<Vec<_>>()
        );
        delete_slot(&dir, &n1);
        assert_eq!(list(&dir).len(), 2);
        assert!(read_slot(&dir, "../escape").is_none() && write_slot(&dir, "../x", &back, &build).is_err(), "a name cannot leave the saves folder");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_first_versions_single_save_becomes_the_autosave() {
        let dir = std::env::temp_dir().join(format!("pixbots-runsave-old-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(FILE), r#"{"wave": 9, "saved_at": 5}"#).unwrap();
        std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json"), dir.join(BUILD_FILE)).unwrap();
        let all = list(&dir);
        assert_eq!(all.len(), 1);
        assert_eq!((all[0].name.as_str(), all[0].save.wave), (AUTO, 9));
        assert!(!dir.join(FILE).exists());
        assert_eq!(when(0), "1970-01-01 00:00");
        assert_eq!(when(1_795_699_980), "2026-11-26 13:33");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_run_resumes_at_the_next_wave_after_a_clear_and_never_skips_a_tournament() {
        assert_eq!(resume_wave(7, true), 8);
        assert_eq!(resume_wave(7, false), 7, "saved mid-wave: that wave again from its start");
        assert_eq!(resume_wave(25, true), 25, "a tournament follows wave 25: play it again, then the tournament");
        assert_eq!(resume_wave(0, false), 1);
        assert_eq!(prefix("Salvaged"), "Salvaged");
        assert_eq!(prefix("nonsense"), "Salvaged");
    }

    #[test]
    fn a_damaged_save_is_refused_or_tidied_and_never_stops_the_game() {
        use crate::mangle::{mangled, rng};
        let dir = std::env::temp_dir().join(format!("pixbots-runsave-damaged-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let config = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config");
        let build = pixbots_build::load_build(&format!("{config}/builds/starter.json")).unwrap();
        let data = pixbots_build::story::parse(&std::fs::read_to_string(format!("{config}/story/beats.json")).unwrap()).unwrap();
        let mut story = pixbots_build::story::StoryState::new();
        story.on_wave_cleared(&data, 12);
        let r = RunSave {
            wave: 12,
            score: 4400,
            lives: 2,
            difficulty: 3,
            tiles: vec![("Amplifier".into(), 2, 3), ("Splitter".into(), 0, 1)],
            offers: vec![from_offer(&(11, crate::draft::offer(5, 11)))],
            upgraded: vec![("Amplifier".into(), 2, 4, 1)],
            parts: vec![SavedPart { slot: 3, rarity: 4, seed: 77, prefix: "Prize".into(), kit: 2 }],
            scrap: 125,
            story_wave: 11,
            story: Some(story),
            ..Default::default()
        };
        write_slot(&dir, AUTO, &r, &build).unwrap();
        let file = saves(&dir).join(format!("{AUTO}.json"));
        let good = std::fs::read_to_string(&file).unwrap();
        let whole = serde_json::from_str(&good).unwrap();
        assert_eq!(to_offers(&read(&dir).unwrap().0), vec![(11, crate::draft::offer(5, 11))], "an open draft offer comes back with the run");
        let (mut seed, mut read) = (41u64, 0);
        for n in 0..1500 {
            let cut = n % 10 == 0;
            let text = if cut {
                good[..rng(&mut seed) as usize % (good.len() - 2)].to_string()
            } else {
                mangled(&whole, &["", "Boss", "no such tile"], &mut seed).to_string()
            };
            std::fs::write(&file, text).unwrap();
            let Some(slot) = list(&dir).pop() else { continue };
            assert!(!cut, "half a save is refused");
            read += 1;
            let _ = slot.label();
            let _ = to_offers(&slot.save);
            let mut haul = to_haul(&slot.save);
            let total: u64 = haul.tiles.iter().map(|t| t.1 as u64).sum();
            assert_eq!(total, haul.tile_total() as u64, "the stash can be counted");
            for t in haul.tiles.clone() {
                assert!(haul.take(&t.0) && t.1 > 0 && haul.count(&t.0) < u32::MAX / 2, "a tile taken out leaves one less: {t:?}");
            }
            for p in &haul.parts {
                let _ = p.sell_value();
                let _ = pixbots_build::partgen::slot_of_drop(p.slot).and_then(|s| pixbots_build::kitted::part_for(s, p.rarity, p.maker(), p.seed, p.kit));
            }
            if let Some(mut st) = slot.save.story {
                st.on_wave_cleared(&data, slot.save.wave);
                while pixbots_build::story::deliver(&mut st, &data).is_some() {}
            }
        }
        assert!(read > 300, "only {read} damaged saves were still read");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
