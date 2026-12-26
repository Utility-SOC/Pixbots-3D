//! Test runs never touch the player's save. A screenshot, a burst, a timed run, a report, a bench or an unattended tournament is not play, but
//! the War Room learns and saves after every wave and prizes pay into `paint.txt`, so such a run used to write into `~/.local/share/pixbots3d`
//! (found 2026-11-25: three screenshot runs taught the War Room three waves and paid 1,560 money). Now a test run gets a fresh throwaway data
//! folder unless it says `--real-save`; `--copy-save` starts it from a copy of the real save, so a test can use your data without changing it.

use std::path::{Path, PathBuf};

/// Switches that make a run a test run (not play).
pub const TEST_SWITCHES: [&str; 10] =
    ["--shot", "--burst", "--seconds", "--report", "--sim-bench", "--kpi-bench", "--kpi-learn", "--kpi-counters", "--championship-auto", "--scenario"];

/// What a run does with the save: the player's own, or a throwaway one (empty, or a copy of the player's).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveUse {
    Real,
    Scratch { copy: bool },
}

/// Decide from the raw arguments (and whether `PIXBOTS3D_DATA` is already set: then the caller chose a folder and it is used as given).
pub fn decide(args: &[String], data_env_set: bool) -> SaveUse {
    let has = |s: &str| args.iter().any(|a| a == s);
    if data_env_set || has("--real-save") || !TEST_SWITCHES.iter().any(|s| has(s)) {
        SaveUse::Real
    } else {
        SaveUse::Scratch { copy: has("--copy-save") }
    }
}

/// Copy the save's files and its loadouts into `to` (not the session logs, the backups or the crash logs: they are history, not state).
pub fn copy_save(from: &Path, to: &Path) -> std::io::Result<usize> {
    let mut n = 0;
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let name = e.file_name().to_string_lossy().to_string();
        if e.file_type()?.is_file() && !name.starts_with("crash-") {
            std::fs::copy(e.path(), to.join(&name))?;
            n += 1;
        } else if e.file_type()?.is_dir() && name == "loadouts" {
            n += copy_save(&e.path(), &to.join(&name))?;
        }
    }
    Ok(n)
}

/// Call first thing in `main`: point `PIXBOTS3D_DATA` at a fresh folder for a test run (every save path in the game reads it).
pub fn apply(args: &[String]) {
    let real = crate::warroom::data_dir();
    match decide(args, std::env::var_os("PIXBOTS3D_DATA").is_some()) {
        SaveUse::Real => {}
        SaveUse::Scratch { copy } => {
            let dir: PathBuf = std::env::temp_dir().join(format!("pixbots3d-test-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            let _ = std::fs::create_dir_all(&dir);
            if copy {
                if let Some(r) = real.as_deref().filter(|r| r.is_dir()) {
                    match copy_save(r, &dir) {
                        Ok(n) => println!("[save] test run: a copy of your save ({n} files) at {}", dir.display()),
                        Err(e) => eprintln!("[save] could not copy the save: {e}"),
                    }
                }
            } else {
                println!("[save] test run: a fresh throwaway save at {} (--real-save to use yours, --copy-save for a copy of it)", dir.display());
            }
            std::env::set_var("PIXBOTS3D_DATA", &dir);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(s: &str) -> Vec<String> {
        s.split_whitespace().map(str::to_string).collect()
    }

    #[test]
    fn play_uses_the_real_save_and_test_runs_a_throwaway_one() {
        assert_eq!(decide(&a("pixbots"), false), SaveUse::Real, "a bare launch is play");
        assert_eq!(decide(&a("pixbots --retail --build heartwood_testbed --wave"), false), SaveUse::Real);
        assert_eq!(decide(&a("pixbots --shot x.ppm"), false), SaveUse::Scratch { copy: false });
        assert_eq!(decide(&a("pixbots --championship 1 --shot x.ppm --burst 8"), false), SaveUse::Scratch { copy: false });
        assert_eq!(decide(&a("pixbots --seconds 4 --copy-save"), false), SaveUse::Scratch { copy: true });
        assert_eq!(decide(&a("pixbots --shot x.ppm --real-save"), false), SaveUse::Real, "asked for");
        assert_eq!(decide(&a("pixbots --shot x.ppm"), true), SaveUse::Real, "PIXBOTS3D_DATA already chose a folder");
    }

    #[test]
    fn a_copied_save_has_the_files_and_loadouts_but_not_the_history() {
        let root = std::env::temp_dir().join(format!("pixbots3d-sandbox-test-{}", std::process::id()));
        let (from, to) = (root.join("real"), root.join("copy"));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(from.join("loadouts")).unwrap();
        std::fs::create_dir_all(from.join("sessions")).unwrap();
        std::fs::write(from.join("learned.json"), "{}").unwrap();
        std::fs::write(from.join("crash-1.txt"), "x").unwrap();
        std::fs::write(from.join("loadouts/mine.json"), "{}").unwrap();
        std::fs::write(from.join("sessions/1.jsonl"), "{}").unwrap();
        assert_eq!(copy_save(&from, &to).unwrap(), 2);
        assert!(to.join("learned.json").exists() && to.join("loadouts/mine.json").exists());
        assert!(!to.join("sessions").exists() && !to.join("crash-1.txt").exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
