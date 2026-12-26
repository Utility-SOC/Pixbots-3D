//! A crash log (P3.8): when the game panics, the message, where, and a backtrace are written to `<data>/crash-<unix seconds>.txt` before the process goes down
//! (the release profile aborts on panic, so the hook is the only chance). The player can send that file back.

use std::path::{Path, PathBuf};

/// The text of a crash report.
pub fn report_text(message: &str, location: &str, backtrace: &str, version: &str) -> String {
    format!("Pixbots 3D crash report\nversion: {version}\nwhen (unix seconds): {}\nwhere: {location}\nmessage: {message}\n\nbacktrace:\n{backtrace}\n", now())
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Write a report into `dir` and return the file's path.
pub fn write_report(dir: &Path, text: &str) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let mut path = dir.join(format!("crash-{}.txt", now()));
    let mut n = 1;
    while path.exists() {
        path = dir.join(format!("crash-{}-{n}.txt", now()));
        n += 1;
    }
    std::fs::write(&path, text)?;
    Ok(path)
}

/// Install the panic hook (call first thing in `main`).
pub fn install(dir: Option<PathBuf>) {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let message = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "(no message)".into());
        let location = info.location().map_or("unknown".to_string(), |l| format!("{}:{}", l.file(), l.line()));
        let bt = std::backtrace::Backtrace::force_capture().to_string();
        let text = report_text(&message, &location, &bt, env!("CARGO_PKG_VERSION"));
        if let Some(d) = &dir {
            match write_report(d, &text) {
                Ok(p) => eprintln!("[crash] report written to {}", p.display()),
                Err(e) => eprintln!("[crash] could not write the report: {e}"),
            }
        }
        previous(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_names_the_message_and_place_and_never_overwrites_an_earlier_one() {
        let d = std::env::temp_dir().join(format!("pixbots_crash_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let t = report_text("index out of bounds", "src/world.rs:12", "frame 0\nframe 1", "0.0.1");
        assert!(t.contains("index out of bounds") && t.contains("src/world.rs:12") && t.contains("frame 1"));
        let a = write_report(&d, &t).unwrap();
        let b = write_report(&d, &t).unwrap();
        assert_ne!(a, b);
        assert!(std::fs::read_to_string(&a).unwrap().contains("backtrace"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
