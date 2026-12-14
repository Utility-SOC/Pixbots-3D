//! `pixbots_host`: several game servers on one machine, each its own row in the multiplayer browser.
//!
//! `pixbots_host` opens the window; `pixbots_host --headless [hosting.json]` runs the servers in the file in a terminal (for a machine with
//! no screen). It reads the same `config/` and `mods/` as the game beside it: a server must play by the same numbers as its players.

#[cfg(feature = "gui")]
mod window;

use pixbots_net::host::{self, Host, HostFile};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Mutex;

/// The last lines the servers said, for the window.
pub static LOG: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());

fn log(line: &str) {
    println!("{line}");
    if let Ok(mut l) = LOG.lock() {
        l.push_back(line.to_string());
        while l.len() > 200 {
            l.pop_front();
        }
    }
}

/// Double-clicked from anywhere: work from the folder that holds the game's data.
fn find_game_folder() {
    if std::path::Path::new("config/tables").is_dir() {
        return;
    }
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(PathBuf::from)) {
        if dir.join("config/tables").is_dir() {
            let _ = std::env::set_current_dir(dir);
        }
    }
}

/// The mods and tables, as the game loads them before it serves.
fn load_data() {
    pixbots_build::modfs::init(&[PathBuf::from("mods")]);
    pixbots_sim::loot::set_loot_tuning(pixbots_build::tables::loot());
    pixbots_build::flow::set_flow_tuning(pixbots_build::tables::tiles());
    pixbots_build::shots::set_shot_tuning(pixbots_build::tables::shots());
    pixbots_sim::set_tuning(pixbots_build::tables::weapons());
    pixbots_sim::game::set_wave_tables(pixbots_build::tables::waves());
}

pub fn read_file(path: &std::path::Path) -> Result<HostFile, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    host::parse(&text).map_err(|e| format!("{}: {e}", path.display()))
}

fn headless(path: PathBuf) -> Result<(), String> {
    let file = read_file(&path)?;
    let mut host = Host::new(Some(pixbots_net::DISCOVERY_PORT), log);
    if !host.discoverable {
        log("[host] another program here already answers the LAN browser: players must join these servers by address");
    }
    for s in file.servers {
        let name = s.name.clone();
        if let Err(e) = host.start(s) {
            log(&format!("[host] {name}: {e}"));
        }
    }
    if host.running() == 0 {
        return Err("no server started".into());
    }
    log(&format!("[host] {} server(s) running; stop with Ctrl+C", host.running()));
    loop {
        std::thread::sleep(std::time::Duration::from_secs(3600));
    }
}

fn main() {
    find_game_folder();
    load_data();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let file = args.iter().find(|a| !a.starts_with("--")).map_or_else(|| PathBuf::from("hosting.json"), PathBuf::from);
    let result = if args.iter().any(|a| a == "--headless") || cfg!(not(feature = "gui")) {
        headless(file)
    } else {
        #[cfg(feature = "gui")]
        {
            window::run(file)
        }
        #[cfg(not(feature = "gui"))]
        {
            Ok(())
        }
    };
    if let Err(e) = result {
        eprintln!("[host] {e}");
        std::process::exit(1);
    }
}
