//! `pixbots_tools`: the modtools (P3.11). `pixbots_tools check [ROOT]` checks the game's data files without a window (exit status 1 on any error, for CI).
//! The editing windows come on top of `pixbots_tools::{save_scene, save_clip, save_sheet}`.

use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(|s| s.as_str()) {
        Some("check") if args.get(1).map(|s| s.as_str()) == Some("--mods") => {
            // every mod under ROOT/mods (or the folder given), each checked with the parsers the game uses
            let root = args.get(2).map(|s| s.as_str()).unwrap_or(".");
            let mods = Path::new(root).join("mods");
            let mut bad = 0;
            // ROOT/mods if there is one; else ROOT itself when it holds mod folders (each with a mod.json), or is one; else nothing to check
            let holds_mods = |p: &Path| std::fs::read_dir(p).map(|d| d.flatten().any(|e| e.path().join("mod.json").exists())).unwrap_or(false);
            let found = if mods.is_dir() {
                pixbots_build::modfs::discover(&mods)
            } else if Path::new(root).join("mod.json").exists() {
                let one = Path::new(root);
                vec![(one.to_path_buf(), pixbots_build::modfs::read_mod(one))]
            } else if holds_mods(Path::new(root)) {
                pixbots_build::modfs::discover(Path::new(root))
            } else {
                Vec::new()
            };
            for (dir, m) in &found {
                let problems = pixbots_tools::check_mod(dir);
                match m {
                    Ok(m) => println!("mod {} {} ({}): {} problem(s)", m.name, m.version, dir.display(), problems.len()),
                    Err(_) => println!("mod folder {}: {} problem(s)", dir.display(), problems.len()),
                }
                for p in &problems {
                    println!("  {p}");
                }
                bad += problems.len();
            }
            println!("{} mod(s), {bad} problem(s)", found.len());
            std::process::exit(if bad == 0 { 0 } else { 1 });
        }
        Some("sound") => {
            let (Some(input), Some(out)) = (args.get(1), args.get(2)) else {
                println!("pixbots_tools sound RECORDING OUT.mid");
                std::process::exit(2);
            };
            let tools = pixbots_tools::sound::prereqs();
            if !tools.ready() {
                println!("Two tools are needed first (they are not shipped with the game):");
                for (name, url, how) in pixbots_tools::sound::HOW_TO {
                    println!("  {name}: {url}\n    {how}");
                }
                std::process::exit(1);
            }
            match pixbots_tools::sound::convert(&tools, Path::new(input), Path::new(out)) {
                Ok(said) => println!("{said}"),
                Err(e) => {
                    eprintln!("{e}");
                    std::process::exit(1);
                }
            }
        }
        Some("pack") => {
            let (Some(dir), Some(out)) = (args.get(1), args.get(2)) else {
                println!("pixbots_tools pack MODFOLDER OUT.zip");
                std::process::exit(2);
            };
            match pixbots_tools::pack::pack_mod(Path::new(dir), Path::new(out)) {
                Ok(n) => println!("packed {n} file(s) into {out}"),
                Err(e) => {
                    eprintln!("{e}");
                    std::process::exit(1);
                }
            }
        }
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
        #[cfg(feature = "gui")]
        Some("gui") => {
            let root = args.get(1).map(|s| s.as_str()).unwrap_or(".");
            if let Err(e) = pixbots_tools::gui::run(root.into()) {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        _ => {
            println!("pixbots_tools gui [ROOT]      the editing windows (build with --features gui)");
            println!("pixbots_tools check --mods [ROOT]  check every mod (ROOT/mods) with the parsers the game uses");
            println!("pixbots_tools pack MODFOLDER OUT.zip        zip a mod for sharing");
            println!("pixbots_tools sound RECORDING OUT.mid       turn a recording into the game's MIDI (needs ffmpeg and basic-pitch)");
            println!("pixbots_tools check [ROOT]    check scenes, character sheets, clips and story beats (exit 1 on any error)");
            std::process::exit(2);
        }
    }
}
