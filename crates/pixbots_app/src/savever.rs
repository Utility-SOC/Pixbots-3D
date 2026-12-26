//! Save versioning (P3.8): the player's data folder carries `version.txt`. A folder with none is version 0 (everything saved before this existed); `migrate` brings
//! it to `CURRENT` one step at a time, first copying the files it is about to touch into `backup-v<old>/` so a bad migration loses nothing. A folder from a *newer*
//! game is left alone and said so.

use std::path::Path;

/// The save format this build writes.
pub const CURRENT: u32 = 1;

/// The files the game keeps in its data folder that a migration may touch.
const FILES: [&str; 10] =
    ["keys.txt", "paint.txt", "kit.txt", "volumes.txt", "newgame.txt", "shop.txt", "tournament_last.txt", "trophies.txt", "learned.json", "champion_kits.txt"];

/// What a migration step does to the folder `dir` (from `from` to `from + 1`). Version 0 to 1 changes nothing but the stamp: the formats were already stable.
fn step(_dir: &Path, from: u32) -> Result<(), String> {
    match from {
        0 => Ok(()),
        n => Err(format!("no migration from version {n}")),
    }
}

pub fn read_version(dir: &Path) -> u32 {
    std::fs::read_to_string(dir.join("version.txt")).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0)
}

/// Bring `dir` to `CURRENT`. Returns what was done, one line.
pub fn migrate(dir: &Path) -> Result<String, String> {
    if !dir.exists() {
        return Ok("no data folder yet".into());
    }
    let mut v = read_version(dir);
    if v > CURRENT {
        return Ok(format!("data folder is version {v}, newer than this game's {CURRENT}: left alone"));
    }
    if v == CURRENT {
        return Ok(format!("data folder is current (version {v})"));
    }
    let backup = dir.join(format!("backup-v{v}"));
    std::fs::create_dir_all(&backup).map_err(|e| e.to_string())?;
    for f in FILES {
        let p = dir.join(f);
        if p.is_file() {
            std::fs::copy(&p, backup.join(f)).map_err(|e| format!("{f}: {e}"))?;
        }
    }
    let from = v;
    while v < CURRENT {
        step(dir, v)?;
        v += 1;
        std::fs::write(dir.join("version.txt"), format!("{v}\n")).map_err(|e| e.to_string())?;
    }
    Ok(format!("migrated the data folder from version {from} to {CURRENT} (old files kept in {})", backup.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(n: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("pixbots_savever_{n}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn an_old_folder_is_stamped_backed_up_and_its_files_still_load() {
        let d = scratch("old");
        // fixtures: the files of every format the game has written so far
        std::fs::write(d.join("paint.txt"), "money 120\nown cherry,gold\nscheme cherry,-,gold\n").unwrap();
        std::fs::write(d.join("kit.txt"), "torso=aegis,head=velocity\n").unwrap();
        std::fs::write(d.join("keys.txt"), "sens=1.5\n").unwrap();
        let msg = migrate(&d).unwrap();
        assert!(msg.contains("from version 0 to 1"), "{msg}");
        assert_eq!(read_version(&d), 1);
        assert_eq!(
            std::fs::read_to_string(d.join("backup-v0/paint.txt")).unwrap(),
            std::fs::read_to_string(d.join("paint.txt")).unwrap(),
            "the old file is kept"
        );
        // and the files read back as before
        let shop = pixbots_build::paint::Shop::parse(&std::fs::read_to_string(d.join("paint.txt")).unwrap());
        assert_eq!(shop.money, 120);
        assert_eq!(pixbots_build::kit::KitSet::parse(&std::fs::read_to_string(d.join("kit.txt")).unwrap()).slots[0], Some("aegis"));
        assert!(migrate(&d).unwrap().contains("current"), "a second time does nothing");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_newer_folder_is_left_alone_and_a_missing_one_is_fine() {
        let d = scratch("new");
        std::fs::write(d.join("version.txt"), "9\n").unwrap();
        assert!(migrate(&d).unwrap().contains("newer"));
        assert_eq!(read_version(&d), 9);
        assert!(!d.join("backup-v9").exists());
        assert!(migrate(&d.join("nope")).unwrap().contains("no data folder"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
