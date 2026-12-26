//! Turning a recording (MP3, WAV, anything ffmpeg reads) into the MIDI the game plays, with two tools the modder installs: ffmpeg decodes it and
//! Spotify's basic-pitch writes down the notes. Neither is shipped with the game.
//!
//! Safety: the programs are found on the `PATH` by fixed names (never taken from a mod or a settings file), started directly with no shell, given
//! absolute paths as separate arguments, and ffmpeg is told to read local files only (a crafted playlist cannot make it fetch from the network).
//! They work in a fresh temporary folder, and the result goes through the game's own MIDI reader before it is kept. The game itself never runs
//! them: only the modtools, when asked.

use pixbots_audio::{instruments, midi};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// A recording larger than this is refused.
pub const MAX_INPUT_BYTES: u64 = 200 * 1024 * 1024;

#[derive(Clone, Debug, Default)]
pub struct Prereqs {
    pub ffmpeg: Option<PathBuf>,
    pub basic_pitch: Option<PathBuf>,
}

impl Prereqs {
    pub fn ready(&self) -> bool {
        self.ffmpeg.is_some() && self.basic_pitch.is_some()
    }
}

/// How to get them, shown until both are found.
pub const HOW_TO: [(&str, &str, &str); 2] = [
    ("ffmpeg", "https://ffmpeg.org/download.html", "Linux: sudo apt install ffmpeg\nWindows: winget install Gyan.FFmpeg\nmacOS: brew install ffmpeg"),
    ("basic-pitch", "https://github.com/spotify/basic-pitch", "Needs Python 3.8 to 3.11 (Apache 2.0, by Spotify). numpy must stay below 2.\nLinux/macOS: python3 -m venv ~/.local/share/basic-pitch && ~/.local/share/basic-pitch/bin/pip install basic-pitch \"numpy<2\" && mkdir -p ~/.local/bin && ln -sf ~/.local/share/basic-pitch/bin/basic-pitch ~/.local/bin/\nWindows: winget install Python.Python.3.11 then py -3.11 -m pip install basic-pitch \"numpy<2\""),
];

/// The program `name` on the `PATH`, or where the usual installs put it. Folders given relative to the current one are skipped, so a file
/// planted beside the mods is never run.
fn find(name: &str) -> Option<PathBuf> {
    let file = if cfg!(windows) { format!("{name}.exe") } else { name.to_string() };
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(PathBuf::from(home).join(".local/bin"));
    }
    if cfg!(windows) {
        // Python does not put its Scripts folder on the PATH unless asked to
        for (var, under) in [("LOCALAPPDATA", "Programs/Python"), ("APPDATA", "Python")] {
            if let Some(base) = std::env::var_os(var) {
                dirs.extend(["38", "39", "310", "311"].iter().map(|v| PathBuf::from(&base).join(under).join(format!("Python{v}")).join("Scripts")));
            }
        }
    }
    dirs.into_iter().filter(|d| d.is_absolute()).map(|d| d.join(&file)).find(|p| p.is_file())
}

pub fn prereqs() -> Prereqs {
    Prereqs { ffmpeg: find("ffmpeg"), basic_pitch: find("basic-pitch") }
}

fn run(program: &Path, args: &[&std::ffi::OsStr]) -> Result<(), String> {
    let mut command = Command::new(program);
    command.args(args).stdin(Stdio::null());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000); // no console window flashing up
    let out = command.output().map_err(|e| format!("{}: {e}", program.display()))?;
    if out.status.success() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&out.stderr);
    let tail: String = said.chars().rev().take(500).collect::<Vec<_>>().into_iter().rev().collect();
    Err(format!("{} failed: {}", program.file_name().unwrap_or_default().to_string_lossy(), tail.trim()))
}

/// The samples of the 16-bit mono WAV ffmpeg was asked for, and their rate.
fn samples(wav: &[u8]) -> Option<(Vec<f32>, u32)> {
    if wav.get(..4)? != b"RIFF" || wav.get(8..12)? != b"WAVE" {
        return None;
    }
    let (mut i, mut rate) = (12usize, 0u32);
    while let Some(head) = wav.get(i..i + 8) {
        let n = u32::from_le_bytes(head[4..8].try_into().ok()?) as usize;
        let body = &wav[i + 8..(i + 8).saturating_add(n).min(wav.len())];
        if &head[..4] == b"fmt " {
            rate = u32::from_le_bytes(body.get(4..8)?.try_into().ok()?);
        } else if &head[..4] == b"data" {
            return (rate > 0).then(|| (body.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect(), rate));
        }
        i = i.saturating_add(8 + n + (n & 1));
    }
    None
}

/// Convert `input` and write the MIDI file `out`. Returns what was made.
pub fn convert(tools: &Prereqs, input: &Path, out: &Path) -> Result<String, String> {
    let (Some(ffmpeg), Some(basic_pitch)) = (&tools.ffmpeg, &tools.basic_pitch) else {
        return Err("ffmpeg and basic-pitch are needed first".into());
    };
    let input = std::path::absolute(input).map_err(|e| e.to_string())?;
    let size = std::fs::metadata(&input).ok().filter(|m| m.is_file()).ok_or_else(|| format!("{}: no such file", input.display()))?.len();
    if size > MAX_INPUT_BYTES {
        return Err("that recording is over 200 MB".into());
    }
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let work = std::env::temp_dir().join(format!("pixbots_sound_{}_{nanos}", std::process::id()));
    let mut dir = std::fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut dir, 0o700);
    dir.create(&work).map_err(|e| format!("{}: {e}", work.display()))?;
    let result = (|| {
        let wav = work.join("in.wav");
        let mut args: Vec<&std::ffi::OsStr> =
            ["-nostdin", "-hide_banner", "-loglevel", "error", "-protocol_whitelist", "file", "-i"].iter().map(std::ffi::OsStr::new).collect();
        args.push(input.as_os_str());
        args.extend(["-vn", "-ac", "1", "-ar", "22050", "-t", "300"].iter().map(std::ffi::OsStr::new));
        args.push(wav.as_os_str());
        run(ffmpeg, &args)?;
        run(basic_pitch, &[work.as_os_str(), wav.as_os_str()]).map_err(|e| {
            if e.contains("cannot be loaded") {
                "basic-pitch cannot load its model: numpy is too new for it. Run: pip install \"numpy<2\" in the same Python".to_string()
            } else {
                e
            }
        })?;
        let made = work.join("in_basic_pitch.mid");
        let bytes = std::fs::read(&made).map_err(|_| "basic-pitch wrote no MIDI file".to_string())?;
        let song = midi::parse(&bytes)?;
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::write(out, &bytes).map_err(|e| format!("{}: {e}", out.display()))?;
        // instruments after the recording's own sound
        let made = std::fs::read(&wav).ok().and_then(|b| samples(&b)).map(|(x, rate)| instruments::analyse(&x, rate, &song)).unwrap_or_default();
        let beside = out.with_extension("instruments.json");
        if made.is_empty() {
            let _ = std::fs::remove_file(&beside);
        } else {
            std::fs::write(&beside, instruments::write(&made)).map_err(|e| format!("{}: {e}", beside.display()))?;
        }
        Ok(format!("{} notes, {:.0} seconds, {} instrument(s), in {}", song.notes.len(), song.seconds, made.len(), out.display()))
    })();
    let _ = std::fs::remove_dir_all(&work);
    result
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// The whole path with stand-ins for the two tools: the arguments reach them as they are, and the MIDI they leave is checked and copied.
    #[test]
    fn a_recording_goes_through_both_tools_and_only_good_midi_is_kept() {
        let d = std::env::temp_dir().join(format!("pixbots_sound_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("good.mid"), midi::write(&[(0, 60, 0.0, 1.0)])).unwrap();
        let script = |name: &str, body: String| {
            let p = d.join(name);
            std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
            p
        };
        let ffmpeg = script("ffmpeg", "for a; do last=$a; done; echo wav > \"$last\"".into());
        let good = script("bp", format!("cp '{}' \"$1/in_basic_pitch.mid\"", d.join("good.mid").display()));
        let bad = script("bp_bad", "echo junk > \"$1/in_basic_pitch.mid\"".into());
        // a name a shell would act on
        let input = d.join("my song; touch pwned $(x).mp3");
        std::fs::write(&input, "mp3").unwrap();
        let out = d.join("out/combat.mid");
        let tools = Prereqs { ffmpeg: Some(ffmpeg.clone()), basic_pitch: Some(good) };
        convert(&tools, &input, &out).unwrap();
        assert!(midi::parse(&std::fs::read(&out).unwrap()).is_ok());
        assert!(!d.join("pwned").exists());
        std::fs::remove_file(&out).unwrap();
        assert!(convert(&Prereqs { ffmpeg: Some(ffmpeg), basic_pitch: Some(bad) }, &input, &out).is_err());
        assert!(!out.exists());
        assert!(convert(&Prereqs::default(), &input, &out).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }
}
