//! `pixbots_modtools`: the modtools' own program, to double-click. It works from the game's folder (the one with `config/`), which is where
//! the download puts it.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::path::PathBuf;

fn main() {
    let here = std::env::args().nth(1).map(PathBuf::from);
    let beside = std::env::current_exe().ok().and_then(|e| e.parent().map(PathBuf::from));
    let root = here
        .or_else(|| PathBuf::from("config/tables").is_dir().then(|| PathBuf::from(".")))
        .or(beside.filter(|d| d.join("config/tables").is_dir()))
        .unwrap_or_else(|| PathBuf::from("."));
    let _ = std::env::set_current_dir(&root);
    eprintln!("Starting Pixbots modtools...");
    if let Err(e) = pixbots_tools::gui::run(PathBuf::from(".")) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
