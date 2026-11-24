//! The parts library: every part of every build the player has saved, plus the game's own stock builds, so a part can be put into the bot's slot
//! from the garage (the revived mix-and-match goal). Read-only: it only lists what is on disk.

use crate::model::{BodySlot, Part};
use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub part: Part,
    /// The build it came from (file name without the extension).
    pub from: String,
}

impl Entry {
    pub fn slot(&self) -> BodySlot {
        self.part.slot
    }

    /// One line for the browser: its name, the size of its field, how many tiles it holds and where it came from.
    pub fn label(&self) -> String {
        format!("{}   {} HEXES  {} TILES   FROM {}", self.part.name.to_uppercase(), self.part.hexes.len(), self.part.tiles.len(), self.from.to_uppercase())
    }
}

/// The parts of every `*.json` build in `dirs` (earlier folders first, files by name), the same part listed once. A file that does not load is skipped.
pub fn scan(dirs: &[&Path]) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    for dir in dirs {
        let Ok(rd) = std::fs::read_dir(dir) else { continue };
        let mut files: Vec<_> = rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
        files.sort();
        for f in files {
            let Ok(b) = crate::load_build(&f.to_string_lossy()) else { continue };
            let from = f.file_stem().and_then(|s| s.to_str()).unwrap_or("build").to_string();
            for part in b.parts {
                if part.slot == BodySlot::Drone || out.iter().any(|e| e.part == part) {
                    continue;
                }
                out.push(Entry { part, from: from.clone() });
            }
        }
    }
    out
}

/// The entries that fit `slot`.
pub fn for_slot(all: &[Entry], slot: BodySlot) -> Vec<&Entry> {
    all.iter().filter(|e| e.slot() == slot).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config_dir() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config/builds")
    }

    #[test]
    fn the_stock_builds_give_every_slot_a_choice_and_the_same_part_is_listed_once() {
        let all = scan(&[&config_dir(), &config_dir()]);
        assert!(!all.is_empty());
        for slot in [BodySlot::Torso, BodySlot::LeftArm, BodySlot::RightArm, BodySlot::Head] {
            assert!(!for_slot(&all, slot).is_empty(), "{slot:?}");
        }
        let mut seen: Vec<&Part> = Vec::new();
        for e in &all {
            assert!(!seen.contains(&&e.part), "listed twice: {}", e.label());
            seen.push(&e.part);
        }
        assert!(all.iter().all(|e| e.part.slot != BodySlot::Drone));
        assert!(for_slot(&all, BodySlot::LeftArm).iter().all(|e| e.slot() == BodySlot::LeftArm));
    }

    #[test]
    fn swapping_a_part_gives_back_its_loose_tiles_keeps_the_plumbing_and_undoes() {
        use crate::editor::Editor;
        let dir = config_dir();
        let mine = crate::load_build(&dir.join("starter.json").to_string_lossy()).unwrap();
        let other = crate::load_build(&dir.join("mythic.json").to_string_lossy()).unwrap();
        let new_arm = other.part(BodySlot::LeftArm).unwrap().clone();
        let old_arm = mine.part(BodySlot::LeftArm).unwrap().clone();
        let mut e = Editor::new(mine);
        let back = e.replace_part(new_arm.clone()).unwrap();
        assert_eq!(e.build.part(BodySlot::LeftArm).unwrap(), &new_arm, "the new part is in the slot, shape and all");
        let loose = old_arm.tiles.iter().filter(|t| !t.is_fixed && t.tile_type != "Energy Intake" && !crate::flow::is_link(&t.tile_type)).count();
        assert_eq!(back.len(), loose, "every loose tile of the old arm comes back");
        assert!(back.iter().any(|t| t.tile_type == "Weapon Mount") && back.iter().all(|t| t.tile_type != "Energy Intake"));
        assert!(e.undo());
        assert_eq!(e.build.part(BodySlot::LeftArm).unwrap(), &old_arm, "undo puts the old part back");
        assert!(e.redo() && e.build.part(BodySlot::LeftArm).unwrap() == &new_arm);
    }

    #[test]
    fn a_missing_folder_is_just_empty() {
        assert!(scan(&[Path::new("/nonexistent/pixbots")]).is_empty());
    }
}
