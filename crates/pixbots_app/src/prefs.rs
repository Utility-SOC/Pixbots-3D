//! Small settings kept between runs: keys, volumes, feel, zoom, paint, kits and the last pick.

use crate::*;

/// The paint shop's saved state (`<data>/paint.txt`, `paint::Shop::encode`): money, owned pots, the scheme worn.
/// The key table saved last time (`<data>/keys.txt`: `Action=Key` lines and a `sens=` line), over the defaults.
pub(crate) fn load_keys() -> Bindings {
    let mut b = Bindings::default();
    if let Some(dir) = warroom::data_dir() {
        if let Ok(t) = std::fs::read_to_string(dir.join("keys.txt")) {
            b.apply_text(&t);
        }
    }
    b
}

/// The volumes the player set (`<data>/volumes.txt`: "master music effects", each 0 to 1): full when there is no file.
/// The feel switches (`<data>/feel.txt`: two 0 or 1): on when there is no file.
/// The feel switches (`<data>/feel.txt`, one 0 or 1 each): an older file with fewer switches keeps the new ones on.
pub(crate) fn load_feel() -> [bool; menu::FEEL] {
    let mut out = menu::FEEL_DEFAULTS;
    if let Some(t) = warroom::data_dir().and_then(|d| std::fs::read_to_string(d.join("feel.txt")).ok()) {
        for (i, v) in t.split_whitespace().take(menu::FEEL).enumerate() {
            out[i] = v == "1";
        }
    }
    out
}

pub(crate) fn save_feel(f: [bool; menu::FEEL]) {
    let Some(dir) = warroom::data_dir() else { return };
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("feel.txt"), f.iter().map(|b| (*b as u8).to_string()).collect::<Vec<_>>().join(" ") + "\n");
}

/// The colour-vision profile and the language (`<data>/prefs.txt`: `vision=1`, `lang=de`). An older install with the colour-blind switch on gets
/// the first profile. `lang` from the command line wins for this run.
pub(crate) fn load_prefs(old_colour_blind: bool, lang: Option<&str>, collect: bool) {
    let dir = warroom::data_dir();
    let text = dir.as_ref().and_then(|d| std::fs::read_to_string(d.join("prefs.txt")).ok()).unwrap_or_default();
    let get = |key: &str| text.lines().find_map(|l| l.strip_prefix(key)).map(|v| v.trim().to_string());
    let vision = get("vision=").and_then(|v| v.parse::<u8>().ok()).unwrap_or(u8::from(old_colour_blind)).min(3);
    hud::VISION.store(vision, std::sync::atomic::Ordering::Relaxed);
    if let Some(code) = lang.map(str::to_string).or_else(|| get("lang=")) {
        if let Err(e) = pixbots_build::lang::set(&code) {
            eprintln!("[lang] {code}: {e}");
        }
    }
    if collect {
        // in the game's folder, where the modtools' language page looks for it
        let file = std::path::PathBuf::from("lang_missing.txt");
        println!("[lang] untranslated text is noted in {}", file.display());
        pixbots_build::lang::collect_into(file);
    }
}

pub(crate) fn save_prefs() {
    let Some(dir) = warroom::data_dir() else { return };
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("prefs.txt"), format!("vision={}\nlang={}\n", hud::vision(), pixbots_build::lang::current()));
}

pub(crate) fn load_volumes() -> [f32; 3] {
    let read = || -> Option<[f32; 3]> {
        let t = std::fs::read_to_string(warroom::data_dir()?.join("volumes.txt")).ok()?;
        let v: Vec<f32> = t.split_whitespace().filter_map(|x| x.parse::<f32>().ok()).collect();
        (v.len() == 3).then(|| [v[0].clamp(0.0, 1.0), v[1].clamp(0.0, 1.0), v[2].clamp(0.0, 1.0)])
    };
    read().unwrap_or([1.0; 3])
}

pub(crate) fn save_volumes(v: [f32; 3]) {
    let Some(dir) = warroom::data_dir() else { return };
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("volumes.txt"), format!("{} {} {}\n", v[0], v[1], v[2]));
}

pub(crate) fn load_sens() -> Option<f32> {
    let dir = warroom::data_dir()?;
    let t = std::fs::read_to_string(dir.join("keys.txt")).ok()?;
    t.lines()
        .find_map(|l| l.strip_prefix("sens="))
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|v| OLD_DEFAULT_SENS.iter().all(|o| (*v - o).abs() > 1e-3))
        .map(|v| v.clamp(menu::SENS_MIN, menu::SENS_MAX))
}

/// The outside cameras' zoom from the last run (`<data>/camera.txt`).
pub(crate) fn load_zoom() -> Option<f32> {
    std::fs::read_to_string(warroom::data_dir()?.join("camera.txt")).ok()?.trim().strip_prefix("zoom=")?.parse().ok()
}

pub(crate) fn save_zoom(zoom: f32) {
    let Some(dir) = warroom::data_dir() else { return };
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("camera.txt"), format!("zoom={zoom:.3}\n"));
}

pub(crate) fn save_keys(b: &Bindings, sens: f32) {
    let Some(dir) = warroom::data_dir() else { return };
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("keys.txt"), format!("{}sens={sens}\n", b.encode()));
}

/// The last first-bot pick (`<data>/newgame.txt`: "maker build"), for QUICK START.
pub(crate) fn load_pick() -> Option<(usize, usize)> {
    let dir = warroom::data_dir()?;
    let t = std::fs::read_to_string(dir.join("newgame.txt")).ok()?;
    let mut w = t.split_whitespace().filter_map(|x| x.parse::<usize>().ok());
    let (m, b) = (w.next()?, w.next()?);
    (m < newgame::MAKERS.len() && b < newgame::BUILDS.len()).then_some((m, b))
}

pub(crate) fn save_pick(maker: usize, build: usize, difficulty: usize) {
    let Some(dir) = warroom::data_dir() else { return };
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("newgame.txt"), format!("{maker} {build} {difficulty}\n"));
}

pub(crate) fn load_show_flow() -> bool {
    warroom::data_dir().and_then(|d| std::fs::read_to_string(d.join("garage_flow.txt")).ok()).map_or(true, |t| t.trim() != "0")
}

pub(crate) fn save_show_flow(on: bool) {
    let Some(dir) = warroom::data_dir() else { return };
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("garage_flow.txt"), if on { "1\n" } else { "0\n" });
}

/// The saved runs for the Load page: (slot name, label), newest first.
pub(crate) fn save_list() -> Vec<(String, String)> {
    warroom::data_dir().map(|d| runsave::list(&d).into_iter().map(|s| (s.name.clone(), s.label())).collect()).unwrap_or_default()
}

/// The difficulty last picked on the new-game screen (the third number in newgame.txt; older files have two).
pub(crate) fn load_pick_difficulty() -> Option<usize> {
    let t = std::fs::read_to_string(warroom::data_dir()?.join("newgame.txt")).ok()?;
    t.split_whitespace().nth(2)?.parse::<usize>().ok().filter(|d| *d < pixbots_sim::Difficulty::ALL.len())
}

pub(crate) fn load_owned() -> std::collections::HashSet<String> {
    let Some(dir) = warroom::data_dir() else { return Default::default() };
    std::fs::read_to_string(dir.join("shop.txt")).map(|t| t.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect()).unwrap_or_default()
}

pub(crate) fn save_owned(owned: &std::collections::HashSet<String>) {
    let Some(dir) = warroom::data_dir() else { return };
    let _ = std::fs::create_dir_all(&dir);
    let mut ids: Vec<&String> = owned.iter().collect();
    ids.sort();
    let _ = std::fs::write(dir.join("shop.txt"), ids.iter().map(|i| format!("{i}\n")).collect::<String>());
}

pub(crate) fn load_paint() -> pixbots_build::paint::Shop {
    let Some(dir) = warroom::data_dir() else { return Default::default() };
    std::fs::read_to_string(dir.join("paint.txt")).map(|t| pixbots_build::paint::Shop::parse(&t)).unwrap_or_default()
}

pub(crate) fn save_paint(shop: &pixbots_build::paint::Shop) {
    let Some(dir) = warroom::data_dir() else { return };
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("paint.txt"), shop.encode());
}

/// The body kits the player picked last time (`<data>/kit.txt`, in `KitSet::encode` form).
pub(crate) fn load_kit() -> pixbots_build::kit::KitSet {
    let Some(dir) = warroom::data_dir() else { return Default::default() };
    std::fs::read_to_string(dir.join("kit.txt")).map(|t| pixbots_build::kit::KitSet::parse(&t)).unwrap_or_default()
}

/// The champion kits the player has won (`<data>/champion_kits.txt`, one per line in `KitSet::encode` form), oldest first.
pub(crate) fn champion_kits_owned() -> Vec<pixbots_build::kit::KitSet> {
    let Some(dir) = warroom::data_dir() else { return Vec::new() };
    let text = std::fs::read_to_string(dir.join("champion_kits.txt")).unwrap_or_default();
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(pixbots_build::kit::KitSet::parse)
        .filter(|k| pixbots_build::kit_tier::league_of(k.tier).is_some())
        .collect()
}

/// Keep a won champion kit (once each).
pub(crate) fn add_champion_kit(k: &pixbots_build::kit::KitSet) {
    let Some(dir) = warroom::data_dir() else { return };
    if champion_kits_owned().iter().any(|o| o.encode() == k.encode()) {
        return;
    }
    let _ = std::fs::create_dir_all(&dir);
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("champion_kits.txt")) {
        let _ = writeln!(f, "{}", k.encode());
    }
}

/// Remember the picked kits (none removes the file). Failures are ignored: it is only a preference.
pub(crate) fn save_kit(kit: &pixbots_build::kit::KitSet) {
    let Some(dir) = warroom::data_dir() else { return };
    let path = dir.join("kit.txt");
    if kit.is_bare() {
        let _ = std::fs::remove_file(path);
    } else {
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(path, kit.encode());
    }
}
