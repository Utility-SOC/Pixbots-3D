//! Write the game's sounds to WAV files, for listening outside the game, the trailer and the store page.
//!
//! `cargo run --release -p pixbots_audio --example export_wav -- OUT_DIR [sfx|music|all]`
//! Every sound effect (`sfx/NAME.wav`) and, for music, a garage, a combat and a boss loop (`music/*.wav`, each looped twice). Mono, 16-bit,
//! at the game's own rate (`pixbots_audio::RATE`).

use pixbots_audio::{genome::Genome, music, sfx, RATE};
use std::path::Path;

/// A mono 16-bit PCM WAV of `samples` (clipped to -1..1).
fn wav(samples: &[f32]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // fmt chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes()); // bytes a second
    out.extend_from_slice(&2u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        out.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes());
    }
    out
}

fn write(dir: &Path, name: &str, samples: &[f32]) {
    std::fs::create_dir_all(dir).expect("make the folder");
    let path = dir.join(format!("{name}.wav"));
    std::fs::write(&path, wav(samples)).expect("write the file");
    println!("{} ({:.2} s)", path.display(), samples.len() as f32 / RATE as f32);
}

fn main() {
    let mut args = std::env::args().skip(1);
    let out = args.next().unwrap_or_else(|| "sounds".into());
    let what = args.next().unwrap_or_else(|| "all".into());
    let out = Path::new(&out);
    if what == "sfx" || what == "all" {
        for id in sfx::ALL {
            write(&out.join("sfx"), id.name(), &sfx::render(id));
        }
    }
    if what == "music" || what == "all" {
        let g = Genome::create(7);
        for (name, ctx, wave, voice) in
            [("garage", music::Ctx::Garage, 1, None), ("combat", music::Ctx::Combat, 12, Some(music::Voice::Forge)), ("boss", music::Ctx::Boss, 30, None)]
        {
            if let Some(mut loop1) = music::render(ctx, 1, wave, voice, &g, None) {
                let again = loop1.clone();
                loop1.extend_from_slice(&again);
                write(&out.join("music"), name, &loop1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_header_is_a_valid_wav() {
        let w = wav(&[0.0, 1.0, -1.0]);
        assert_eq!(&w[0..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(w[4..8].try_into().unwrap()), 36 + 6);
        assert_eq!(&w[36..40], b"data");
        assert_eq!(i16::from_le_bytes([w[46], w[47]]), 32767);
        assert_eq!(i16::from_le_bytes([w[48], w[49]]), -32767);
    }
}
