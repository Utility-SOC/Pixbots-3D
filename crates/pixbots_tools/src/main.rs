//! `pixbots_tools`: the modtools (P3.11). `pixbots_tools check [ROOT]` checks the game's data files without a window (exit status 1 on any error, for CI).
//! The editing windows come on top of `pixbots_tools::{save_scene, save_clip, save_sheet}`.

use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(|s| s.as_str()) {
        Some("check") => {
            let root = args.get(1).map(|s| s.as_str()).unwrap_or(".");
            let r = pixbots_tools::check(Path::new(root));
            for n in &r.notes {
                println!("note: {n}");
            }
            for e in &r.errors {
                println!("ERROR: {e}");
            }
            println!("{} scenes, {} character sheets, {} clips: {} error(s)", r.scenes, r.sheets, r.clips, r.errors.len());
            std::process::exit(if r.ok() { 0 } else { 1 });
        }
        _ => {
            println!("pixbots_tools check [ROOT]    check scenes, character sheets, clips and story beats (exit 1 on any error)");
            std::process::exit(2);
        }
    }
}
