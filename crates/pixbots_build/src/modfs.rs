//! The mod folder (P4.11): `mods/<name>/` (next to `config/`, and in the player's data folder) holds a `mod.json` and files laid out like `config/`. A mod **overlays
//! `config/` file by file**: when the game asks for `config/enemies/gunner.json`, the last mod in the load order that has that path answers instead. A mod that does
//! not parse is skipped with a message, so a broken mod can never crash the game. With no mods everything resolves to the file it always did.
//!
//! The load order is the order of `order.txt` (one mod folder name per line) in the mods folder, then any other folders alphabetically. `log()` says what each mod
//! replaced.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// One loaded mod.
#[derive(Clone, Debug, PartialEq)]
pub struct Mod {
    pub name: String,
    pub version: String,
    pub dir: PathBuf,
}

#[derive(Default)]
struct State {
    mods: Vec<Mod>,
    /// Messages: skipped mods and what was replaced.
    log: Vec<String>,
}

fn state() -> &'static Mutex<State> {
    static S: OnceLock<Mutex<State>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(State::default()))
}

/// Check one mod folder's `mod.json`: returns the mod or what is wrong with it.
pub fn read_mod(dir: &Path) -> Result<Mod, String> {
    let f = dir.join("mod.json");
    let text = std::fs::read_to_string(&f).map_err(|e| format!("{}: {e}", f.display()))?;
    let v: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", f.display()))?;
    let name =
        v.get("name").and_then(|n| n.as_str()).filter(|n| !n.trim().is_empty()).ok_or_else(|| format!("{}: a mod needs a \"name\"", f.display()))?.to_string();
    let version = v.get("version").and_then(|n| n.as_str()).unwrap_or("0").to_string();
    Ok(Mod { name, version, dir: dir.to_path_buf() })
}

/// The mod folders under `root` in load order (`order.txt` first, the rest alphabetically), each with its parse result.
pub fn discover(root: &Path) -> Vec<(PathBuf, Result<Mod, String>)> {
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(root).map(|d| d.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default();
    dirs.sort();
    let mut ordered: Vec<PathBuf> = Vec::new();
    if let Ok(t) = std::fs::read_to_string(root.join("order.txt")) {
        for line in t.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
            let p = root.join(line);
            if p.is_dir() && !ordered.contains(&p) {
                ordered.push(p);
            }
        }
    }
    for d in dirs {
        if !ordered.contains(&d) {
            ordered.push(d);
        }
    }
    ordered
        .into_iter()
        .map(|d| {
            let m = read_mod(&d);
            (d, m)
        })
        .collect()
}

/// Load the mods under each of `roots` (the game's folder and the data folder). Bad mods are skipped and logged. Safe to call again: it replaces the list.
pub fn init(roots: &[PathBuf]) {
    let mut st = State::default();
    for root in roots {
        for (dir, m) in discover(root) {
            match m {
                Ok(m) => {
                    st.log.push(format!("mod {} {} loaded from {}", m.name, m.version, dir.display()));
                    st.mods.push(m);
                }
                Err(e) => st.log.push(format!("mod skipped: {e}")),
            }
        }
    }
    *state().lock().unwrap_or_else(std::sync::PoisonError::into_inner) = st;
}

/// The mods loaded now, in load order.
pub fn loaded() -> Vec<Mod> {
    state().lock().unwrap_or_else(std::sync::PoisonError::into_inner).mods.clone()
}

/// What happened: each mod loaded or skipped, and each replacement a lookup made (so far).
pub fn log() -> Vec<String> {
    state().lock().unwrap_or_else(std::sync::PoisonError::into_inner).log.clone()
}

/// Where the file `rel` (a path under the game's folder, such as `config/enemies/gunner.json`) is read from: the last loaded mod that has it, else `rel` itself.
pub fn resolve(rel: &str) -> PathBuf {
    let mut st = state().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    for m in st.mods.iter().rev() {
        let p = m.dir.join(rel);
        if p.is_file() {
            let msg = format!("{rel} replaced by mod {}", m.name);
            if !st.log.contains(&msg) {
                st.log.push(msg);
            }
            return p;
        }
    }
    PathBuf::from(rel)
}

/// `std::fs::read_to_string` of the resolved file.
pub fn read_to_string(rel: &str) -> std::io::Result<String> {
    std::fs::read_to_string(resolve(rel))
}

/// The files of a folder `rel` (such as `config/cutscenes`): the folder's own and every mod's, a mod's file replacing the one of the same name. Sorted by name.
pub fn list(rel: &str) -> Vec<PathBuf> {
    let st = state().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut by_name: std::collections::BTreeMap<std::ffi::OsString, PathBuf> = std::collections::BTreeMap::new();
    let mut add = |dir: PathBuf| {
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                by_name.insert(e.file_name(), e.path());
            }
        }
    };
    add(PathBuf::from(rel));
    for m in st.mods.iter() {
        add(m.dir.join(rel));
    }
    by_name.into_values().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("pixbots_modfs_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn put(root: &Path, rel: &str, text: &str) {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    // one test touches the global state (the tests of this module run in one thread each: keep it to this single test)
    #[test]
    fn a_mod_overlays_exactly_the_file_it_names_in_load_order_and_a_broken_mod_is_skipped() {
        let root = scratch("overlay");
        put(&root, "a_first/mod.json", r#"{"name":"First","version":"1"}"#);
        put(&root, "a_first/config/x/one.txt", "first one");
        put(&root, "a_first/config/x/two.txt", "first two");
        put(&root, "b_second/mod.json", r#"{"name":"Second"}"#);
        put(&root, "b_second/config/x/two.txt", "second two");
        put(&root, "c_broken/mod.json", "{ nope");
        put(&root, "d_nameless/mod.json", "{}");
        init(std::slice::from_ref(&root));
        assert_eq!(loaded().iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), vec!["First", "Second"]);
        assert!(log().iter().any(|l| l.contains("c_broken")) && log().iter().any(|l| l.contains("needs a")), "{:?}", log());
        let read = |rel: &str| std::fs::read_to_string(resolve(rel)).unwrap();
        assert_eq!(read("config/x/one.txt"), "first one", "only the first mod has it");
        assert_eq!(read("config/x/two.txt"), "second two", "the later mod wins");
        assert_eq!(resolve("config/x/none.txt"), PathBuf::from("config/x/none.txt"), "a file no mod has is the game's own");
        assert!(log().iter().any(|l| l.contains("config/x/two.txt replaced by mod Second")));
        // order.txt reverses the order
        put(&root, "order.txt", "b_second\na_first\n");
        init(std::slice::from_ref(&root));
        assert_eq!(read("config/x/two.txt"), "first two", "the load order decides");
        let names: Vec<String> = list("config/x").iter().map(|p| p.file_name().unwrap().to_string_lossy().to_string()).collect();
        assert_eq!(names, vec!["one.txt", "two.txt"]);
        // no mods: everything is the game's own
        init(&[]);
        assert_eq!(resolve("config/x/two.txt"), PathBuf::from("config/x/two.txt"));
        assert!(loaded().is_empty());
        let _ = std::fs::remove_dir_all(root);
    }
}
