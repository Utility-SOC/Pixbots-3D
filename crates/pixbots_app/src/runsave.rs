//! The saved run (the user, 2026-11-26: "I need a game save option"): one slot, `<data>/run.json` with the bot in `<data>/run_build.json`.
//! Written at every wave cleared and by SAVE in the pause menu; LOAD (the pause menu or the main menu) starts the game again with `--continue`,
//! which reads it back. A run resumes at the start of a wave (the sim is deterministic and a wave restarts cleanly), so a save made mid-wave
//! resumes at that wave and a save made after a clear resumes at the next one; a clear that is due a tournament resumes at that wave, so the
//! tournament is not skipped. The save before is kept as `run.json.bak`.
//! What the run carries: the wave, the score, the lives left, the stash (tiles, parts, scrap), the bot, the difficulty, the maker, and the story
//! so far. Money, paint, the War Room, the trophies and the rivals already live in their own files.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const FILE: &str = "run.json";
pub const BUILD_FILE: &str = "run_build.json";
pub const VERSION: u32 = 1;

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
    pub parts: Vec<SavedPart>,
    pub scrap: u32,
    pub story_wave: u32,
    pub story: Option<pixbots_build::story::StoryState>,
    /// Seconds since 1970 when it was written (shown on the menus).
    pub saved_at: u64,
}

/// The wave a run saved now picks up at: the next one after a clear (unless a tournament is due after it), else the one being fought.
pub fn resume_wave(wave: u32, cleared: bool) -> u32 {
    if !cleared || wave == 0 {
        return wave.max(1);
    }
    if wave % 25 == 0 {
        wave // a tournament follows this wave: play it again and the tournament comes after
    } else {
        wave + 1
    }
}

/// The stash as it is saved.
pub fn from_haul(h: &pixbots_sim::world::Haul) -> (Vec<(String, u8, u32)>, Vec<SavedPart>, u32) {
    let tiles = h.tiles.iter().map(|(t, n)| (t.tile_type.clone(), t.rarity, *n)).collect();
    let parts = h.parts.iter().map(|p| SavedPart { slot: p.slot, rarity: p.rarity, seed: p.seed, prefix: p.prefix.to_string(), kit: p.kit }).collect();
    (tiles, parts, h.scrap)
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
        tiles: r.tiles.iter().map(|(t, rar, n)| (pixbots_sim::LootTile::new(t, *rar), *n)).collect(),
        parts: r.parts.iter().map(|p| pixbots_sim::loot::ComponentDrop { slot: p.slot, rarity: p.rarity, seed: p.seed, prefix: prefix(&p.prefix), kit: p.kit }).collect(),
        scrap: r.scrap,
    }
}

/// Write the run and its bot into `dir`, keeping the last save as `.bak`.
pub fn write(dir: &Path, r: &RunSave, build: &pixbots_build::model::Build) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let (p, bp) = (dir.join(FILE), dir.join(BUILD_FILE));
    if p.exists() {
        let _ = std::fs::copy(&p, dir.join(format!("{FILE}.bak")));
        let _ = std::fs::copy(&bp, dir.join(format!("{BUILD_FILE}.bak")));
    }
    pixbots_build::save::save_build(build, &bp)?;
    let mut r = r.clone();
    r.version = VERSION;
    r.saved_at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    // write to a temporary name and rename, so a crash mid-write never leaves half a save
    let tmp = dir.join(format!("{FILE}.tmp"));
    std::fs::write(&tmp, serde_json::to_string_pretty(&r).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &p).map_err(|e| e.to_string())
}

/// The saved run in `dir` and the path of its bot, if there is one that reads.
pub fn read(dir: &Path) -> Option<(RunSave, PathBuf)> {
    let r: RunSave = serde_json::from_str(&std::fs::read_to_string(dir.join(FILE)).ok()?).ok()?;
    let bp = dir.join(BUILD_FILE);
    (r.wave >= 1 && bp.exists()).then_some((r, bp))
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
        haul.scrap = 125;
        let (tiles, parts, scrap) = from_haul(&haul);
        let mut story = pixbots_build::story::StoryState::new();
        let data = pixbots_build::story::parse(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/story/beats.json")).unwrap()).unwrap();
        story.on_wave_cleared(&data, 5);
        let r = RunSave { wave: 12, score: 4400, lives: 2, difficulty: 3, maker: Some(4), tiles, parts, scrap, story_wave: 11, story: Some(story.clone()), ..Default::default() };
        let build = pixbots_build::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap();
        write(&dir, &r, &build).unwrap();
        let (back, bp) = read(&dir).expect("it reads back");
        assert_eq!((back.wave, back.score, back.lives, back.difficulty, back.maker, back.scrap), (12, 4400, 2, 3, Some(4), 125));
        assert_eq!(back.story, Some(story), "the story so far");
        assert_eq!(to_haul(&back), haul, "the stash, parts and all");
        assert_eq!(pixbots_build::load_build(&bp.to_string_lossy()).unwrap().parts.len(), build.parts.len(), "the bot");
        write(&dir, &RunSave { wave: 13, ..back.clone() }, &build).unwrap();
        assert_eq!(read(&dir).unwrap().0.wave, 13);
        assert!(dir.join("run.json.bak").exists(), "the save before is kept");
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
}
