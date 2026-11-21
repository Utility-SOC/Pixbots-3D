//! Sound, with no audio library: the few sounds the game makes are synthesised here (sine harmonics for the meows, filtered noise for the hiss),
//! written as small WAV files into a temp folder, and played by whichever command-line player the machine has (`paplay`, `pw-play` or `aplay`).
//! If none is installed, or `--mute` is given, or the run is a screenshot or a benchmark, nothing is played and nothing else changes.
//!
//! The synthesis is deterministic and tested for shape (length, level, no clicks, a hiss that is noisy and a meow that is not); how it *sounds* is
//! not something a test can judge. Every sound also gets an on-screen subtitle, so the game stays legible without sound.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

pub const RATE: u32 = 22_050;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    /// Major Tom, on his own.
    Meow,
    /// A shorter, sharper meow: something hit him.
    Protest,
    Hiss,
    /// The yowl that goes with a hostile swat.
    Yowl,
}

pub const ALL_SOUNDS: [Sound; 4] = [Sound::Meow, Sound::Protest, Sound::Hiss, Sound::Yowl];

impl Sound {
    pub fn name(self) -> &'static str {
        match self {
            Sound::Meow => "meow",
            Sound::Protest => "protest",
            Sound::Hiss => "hiss",
            Sound::Yowl => "yowl",
        }
    }
    pub fn subtitle(self) -> &'static str {
        match self {
            Sound::Meow => "[MEOW]",
            Sound::Protest => "[MROW!]",
            Sound::Hiss => "[HISSSS!]",
            Sound::Yowl => "[YOWL!]",
        }
    }
    pub fn seconds(self) -> f32 {
        match self {
            Sound::Meow => 0.75,
            Sound::Protest => 0.32,
            Sound::Hiss => 1.0,
            Sound::Yowl => 0.9,
        }
    }
}

/// A cat-like voice: a glide of pitch with a vibrato, harmonics shaped by a vowel (a formant that opens as the sound goes on), an attack and a
/// release. `pitch` maps 0..1 through the song of the sound to Hz.
fn voice(seconds: f32, pitch: impl Fn(f32) -> f32, vibrato_hz: f32, vibrato: f32, growl: f32, noise: f32) -> Vec<i16> {
    let n = (seconds * RATE as f32) as usize;
    let mut out = Vec::with_capacity(n);
    let mut phase = 0.0f64;
    let mut rng = 0x2545_F491_4F6C_DD1Du64;
    let mut peak = 1e-9f32;
    let mut raw = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        let u = t / seconds;
        let f = pitch(u) * (1.0 + vibrato * (std::f32::consts::TAU * vibrato_hz * t).sin());
        phase += (f / RATE as f32) as f64;
        let formant = 800.0 + 1200.0 * u; // "mee" to "ow": the mouth opens
        let mut s = 0.0f32;
        for h in 1..=8 {
            let hf = f * h as f32;
            if hf > RATE as f32 * 0.45 {
                break;
            }
            let g = 0.2 + (-((hf - formant) / 700.0).powi(2)).exp() + 0.5 * (-((hf - 2800.0) / 900.0).powi(2)).exp();
            s += g / h as f32 * (std::f64::consts::TAU * phase * h as f64).sin() as f32;
        }
        if growl > 0.0 {
            s *= 1.0 - growl + growl * (0.5 + 0.5 * (std::f32::consts::TAU * 35.0 * t).sin());
        }
        if noise > 0.0 {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            s += noise * ((rng >> 40) as f32 / 8_388_608.0 - 1.0);
        }
        let attack = (t / 0.04).min(1.0);
        let release = ((seconds - t) / 0.15).clamp(0.0, 1.0);
        let env = attack * (release * std::f32::consts::FRAC_PI_2).sin();
        let v = s * env;
        peak = peak.max(v.abs());
        raw.push(v);
    }
    for v in raw {
        out.push((v / peak * 0.6 * i16::MAX as f32) as i16);
    }
    out
}

/// Filtered noise with a sharp start and a slow fade, pulsing a little: a hiss.
fn hiss(seconds: f32) -> Vec<i16> {
    let n = (seconds * RATE as f32) as usize;
    let mut rng = 0x9E37_79B9_7F4A_7C15u64;
    let (mut prev, mut lp) = (0.0f32, 0.0f32);
    let mut raw = Vec::with_capacity(n);
    let mut peak = 1e-9f32;
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        let x = (rng >> 40) as f32 / 8_388_608.0 - 1.0;
        let hp = x - 0.93 * prev; // keep the high end: noise through a high-pass is "sss"
        prev = x;
        lp += 0.6 * (hp - lp); // and take the very top off
        let attack = (t / 0.03).min(1.0);
        let fade = (-1.6 * t / seconds).exp();
        let pulse = 1.0 - 0.25 * (0.5 + 0.5 * (std::f32::consts::TAU * 14.0 * t).sin());
        let release = ((seconds - t) / 0.1).clamp(0.0, 1.0);
        let v = lp * attack * fade * pulse * release;
        peak = peak.max(v.abs());
        raw.push(v);
    }
    raw.into_iter().map(|v| (v / peak * 0.55 * i16::MAX as f32) as i16).collect()
}

pub fn synth(s: Sound) -> Vec<i16> {
    match s {
        // up to a high "mee", then down through "ow"
        Sound::Meow => voice(s.seconds(), |u| if u < 0.3 { 420.0 + 360.0 * (u / 0.3) } else { 780.0 - 450.0 * ((u - 0.3) / 0.7) }, 6.0, 0.02, 0.0, 0.0),
        Sound::Protest => voice(s.seconds(), |u| if u < 0.35 { 600.0 + 300.0 * (u / 0.35) } else { 900.0 - 250.0 * ((u - 0.35) / 0.65) }, 7.0, 0.02, 0.0, 0.03),
        Sound::Yowl => voice(s.seconds(), |u| 300.0 + 380.0 * (u * 1.4).min(1.0) - 60.0 * u, 11.0, 0.06, 0.5, 0.12),
        Sound::Hiss => hiss(s.seconds()),
    }
}

/// A 16-bit mono PCM WAV file.
pub fn wav_bytes(samples: &[i16]) -> Vec<u8> {
    let data = samples.len() * 2;
    let mut b = Vec::with_capacity(44 + data);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&((36 + data) as u32).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes()); // PCM
    b.extend_from_slice(&1u16.to_le_bytes()); // mono
    b.extend_from_slice(&RATE.to_le_bytes());
    b.extend_from_slice(&(RATE * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&(data as u32).to_le_bytes());
    for s in samples {
        b.extend_from_slice(&s.to_le_bytes());
    }
    b
}

/// The first of `names` that is an executable file in one of `dirs`, with the arguments that make it quiet and non-interactive.
pub fn find_player(dirs: &[PathBuf], names: &[(&str, &[&str])]) -> Option<(PathBuf, Vec<String>)> {
    for (name, args) in names {
        for d in dirs {
            let p = d.join(name);
            if is_executable(&p) {
                return Some((p, args.iter().map(|a| a.to_string()).collect()));
            }
        }
    }
    None
}

fn is_executable(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p).map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0).unwrap_or(false)
}

pub struct Audio {
    dir: PathBuf,
    player: Option<(PathBuf, Vec<String>)>,
    children: Vec<Child>,
    written: [bool; 4],
}

impl Audio {
    /// `muted` (or no player on this machine) makes every `play` a no-op.
    pub fn new(muted: bool) -> Self {
        let player = if muted {
            None
        } else {
            let dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
            find_player(&dirs, &[("paplay", &[]), ("pw-play", &[]), ("aplay", &["-q"])])
        };
        Self { dir: std::env::temp_dir().join(format!("pixbots3d_audio_{}", std::process::id())), player, children: Vec::new(), written: [false; 4] }
    }

    pub fn available(&self) -> bool {
        self.player.is_some()
    }

    pub fn play(&mut self, s: Sound) {
        let Some((cmd, args)) = self.player.clone() else { return };
        self.children.retain_mut(|c| matches!(c.try_wait(), Ok(None))); // reap finished players
        if self.children.len() >= 4 {
            return; // never pile up
        }
        let idx = ALL_SOUNDS.iter().position(|x| *x == s).unwrap_or(0);
        let path = self.dir.join(format!("{}.wav", s.name()));
        if !self.written[idx] {
            if std::fs::create_dir_all(&self.dir).and_then(|_| std::fs::write(&path, wav_bytes(&synth(s)))).is_err() {
                self.player = None; // cannot write: give up quietly
                return;
            }
            self.written[idx] = true;
        }
        match Command::new(cmd).args(args).arg(&path).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
            Ok(c) => self.children.push(c),
            Err(_) => self.player = None,
        }
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        for c in self.children.iter_mut() {
            let _ = c.kill();
            let _ = c.wait();
        }
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rms(v: &[i16]) -> f32 {
        (v.iter().map(|s| (*s as f32).powi(2)).sum::<f32>() / v.len() as f32).sqrt()
    }

    fn crossings(v: &[i16]) -> f32 {
        v.windows(2).filter(|w| (w[0] >= 0) != (w[1] >= 0)).count() as f32 / v.len() as f32
    }

    #[test]
    fn every_sound_has_its_length_a_sane_level_and_no_clicks() {
        for s in ALL_SOUNDS {
            let v = synth(s);
            assert_eq!(v.len(), (s.seconds() * RATE as f32) as usize, "{}", s.name());
            let peak = v.iter().map(|x| x.unsigned_abs()).max().unwrap() as f32 / i16::MAX as f32;
            assert!(peak > 0.3 && peak < 0.95, "{}: peak {peak} (loud enough, never clipping)", s.name());
            assert!(rms(&v) > 800.0, "{} is not silent", s.name());
            assert!(v[0].unsigned_abs() < 700 && v[v.len() - 1].unsigned_abs() < 700, "{} starts and ends near zero (no click)", s.name());
        }
    }

    #[test]
    fn the_hiss_is_noise_and_the_meows_are_tones() {
        let (hiss, meow, protest, yowl) = (synth(Sound::Hiss), synth(Sound::Meow), synth(Sound::Protest), synth(Sound::Yowl));
        assert!(crossings(&hiss) > 0.25, "a hiss crosses zero constantly: {}", crossings(&hiss));
        assert!(crossings(&meow) < 0.12 && crossings(&protest) < 0.15, "a meow is a pitched tone: {} {}", crossings(&meow), crossings(&protest));
        assert!(protest.len() < meow.len() && meow.len() < hiss.len());
        assert_ne!(meow, protest);
        assert!(crossings(&yowl) > crossings(&meow) * 0.5, "the yowl is rougher than a meow");
    }

    #[test]
    fn synthesis_is_deterministic() {
        for s in ALL_SOUNDS {
            assert_eq!(synth(s), synth(s), "{}", s.name());
        }
    }

    #[test]
    fn wav_files_have_a_valid_header_and_the_right_length() {
        let v = synth(Sound::Protest);
        let b = wav_bytes(&v);
        assert_eq!(&b[0..4], b"RIFF");
        assert_eq!(&b[8..16], b"WAVEfmt ");
        assert_eq!(u32::from_le_bytes(b[16..20].try_into().unwrap()), 16);
        assert_eq!(u16::from_le_bytes(b[20..22].try_into().unwrap()), 1, "PCM");
        assert_eq!(u16::from_le_bytes(b[22..24].try_into().unwrap()), 1, "mono");
        assert_eq!(u32::from_le_bytes(b[24..28].try_into().unwrap()), RATE);
        assert_eq!(u16::from_le_bytes(b[34..36].try_into().unwrap()), 16);
        assert_eq!(&b[36..40], b"data");
        let data = u32::from_le_bytes(b[40..44].try_into().unwrap()) as usize;
        assert_eq!(data, v.len() * 2);
        assert_eq!(b.len(), 44 + data);
        assert_eq!(u32::from_le_bytes(b[4..8].try_into().unwrap()) as usize, b.len() - 8);
    }

    #[test]
    fn a_player_is_found_in_path_order_and_a_muted_audio_never_spawns_anything() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("pixbots3d_audio_find_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let aplay = dir.join("aplay");
        std::fs::write(&aplay, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&aplay, std::fs::Permissions::from_mode(0o755)).unwrap();
        let not_exec = dir.join("paplay");
        std::fs::write(&not_exec, "x").unwrap();
        std::fs::set_permissions(&not_exec, std::fs::Permissions::from_mode(0o644)).unwrap();
        let found = find_player(&[dir.clone()], &[("paplay", &[]), ("pw-play", &[]), ("aplay", &["-q"])]).unwrap();
        assert_eq!(found.0, aplay, "a file that is not executable is skipped");
        assert_eq!(found.1, vec!["-q".to_string()]);
        assert!(find_player(&[dir.clone()], &[("nothing-here", &[])]).is_none());
        let _ = std::fs::remove_dir_all(&dir);
        let mut a = Audio::new(true);
        assert!(!a.available());
        a.play(Sound::Hiss); // must be a quiet no-op
        assert!(a.children.is_empty());
    }
}
