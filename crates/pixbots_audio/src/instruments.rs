//! Instruments made from a recording (`config/music/<mood>.instruments.json`), played in place of the game's own for that brought song.
//! An instrument is a handful of numbers: how loud each harmonic is, and how a note swells and dies. [`analyse`] takes them from the recording
//! the notes came from, so the result takes after it loosely. The file is untrusted like any mod file: size, count and every number are bounded.

use crate::midi::Song;
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

pub const MAX_BYTES: usize = 8 * 1024;
pub const MAX_INSTRUMENTS: usize = 6;
pub const HARMONICS: usize = 12;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Instrument {
    /// The notes it plays (MIDI pitches, inclusive).
    pub low: u8,
    pub high: u8,
    /// Loudness of the 1st, 2nd, 3rd... harmonic, in percent of the loudest.
    pub harmonics: Vec<u8>,
    pub attack_ms: u16,
    /// From the peak down to the held level.
    pub decay_ms: u16,
    /// The held level, percent of the peak.
    pub sustain: u8,
    pub release_ms: u16,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    instruments: Vec<Instrument>,
}

pub fn parse(text: &str) -> Result<Vec<Instrument>, String> {
    if text.len() > MAX_BYTES {
        return Err(format!("larger than {} KB", MAX_BYTES / 1024));
    }
    let f: File = serde_json::from_str(text).map_err(|e| format!("not an instruments file: {e}"))?;
    if f.instruments.len() > MAX_INSTRUMENTS {
        return Err(format!("at most {MAX_INSTRUMENTS} instruments"));
    }
    for i in &f.instruments {
        let ok = i.low <= i.high
            && i.high <= 127
            && (1..=HARMONICS).contains(&i.harmonics.len())
            && i.harmonics.iter().all(|h| *h <= 100)
            && i.attack_ms <= 2000
            && i.decay_ms <= 5000
            && i.sustain <= 100
            && i.release_ms <= 3000;
        if !ok {
            return Err("an instrument's numbers are out of range".into());
        }
    }
    Ok(f.instruments)
}

pub fn write(instruments: &[Instrument]) -> String {
    format!("{}\n", serde_json::to_string(&File { instruments: instruments.to_vec() }).unwrap_or_default())
}

/// How strong frequency `f` is in `x` (Goertzel).
fn strength(x: &[f32], rate: f32, f: f32) -> f32 {
    let k = 2.0 * (TAU * f / rate).cos();
    let (mut a, mut b) = (0.0f32, 0.0f32);
    for (i, s) in x.iter().enumerate() {
        let hann = 0.5 - 0.5 * (TAU * i as f32 / x.len() as f32).cos();
        (a, b) = (s * hann + k * a - b, a);
    }
    (a * a + b * b - k * a * b).max(0.0).sqrt()
}

fn median(mut v: Vec<f32>) -> f32 {
    v.sort_by(f32::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(0.0)
}

/// Up to three instruments (low, middle and high notes) from the sound of the recording at each note of `song`.
pub fn analyse(samples: &[f32], rate: u32, song: &Song) -> Vec<Instrument> {
    let r = rate as f32;
    let mut out = Vec::new();
    for (low, high) in [(0u8, 47u8), (48, 66), (67, 127)] {
        let mut notes: Vec<_> = song.notes.iter().filter(|n| n.channel != 9 && (low..=high).contains(&n.pitch)).collect();
        // the longest notes say the most; a few dozen are plenty
        notes.sort_by(|a, b| b.len.total_cmp(&a.len));
        notes.truncate(48);
        let mut harm: [Vec<f32>; HARMONICS] = Default::default();
        let (mut attack, mut decay, mut sustain) = (Vec::new(), Vec::new(), Vec::new());
        for n in notes {
            let start = (n.at.max(0.0) * r) as usize;
            let end = (((n.at + n.len) * r) as usize).min(samples.len());
            if start >= end || end - start < (0.06 * r) as usize {
                continue;
            }
            let note = &samples[start..end];
            let f0 = 440.0 * 2f32.powf((n.pitch as f32 - 69.0) / 12.0);
            let skip = (0.02 * r) as usize;
            let window = &note[skip.min(note.len() - 1)..(skip + (0.25 * r) as usize).min(note.len())];
            let s: Vec<f32> = (1..=HARMONICS).map(|h| if f0 * h as f32 > r * 0.45 { 0.0 } else { strength(window, r, f0 * h as f32) }).collect();
            let peak = s.iter().copied().fold(0.0, f32::max);
            if peak <= 1e-3 {
                continue;
            }
            for (h, v) in s.iter().enumerate() {
                harm[h].push(v / peak);
            }
            // loudness in 10 ms steps: how fast it speaks, what it falls to and how fast
            let step = (0.01 * r) as usize;
            let loud: Vec<f32> = note.chunks(step.max(1)).map(|c| (c.iter().map(|x| x * x).sum::<f32>() / c.len() as f32).sqrt()).collect();
            let top = loud.iter().copied().fold(0.0, f32::max);
            let at_top = loud.iter().position(|l| *l >= top * 0.9).unwrap_or(0);
            let held = loud[(loud.len() * 7 / 10).min(loud.len() - 1)] / top.max(1e-6);
            let half = held + (1.0 - held) * 0.3;
            let fell = loud.iter().skip(at_top).position(|l| *l <= top * half).unwrap_or(loud.len() - at_top);
            attack.push(at_top as f32 * 10.0);
            sustain.push(held * 100.0);
            decay.push(fell as f32 * 10.0);
        }
        if attack.is_empty() {
            continue;
        }
        let harmonics: Vec<u8> = harm.into_iter().map(|v| (median(v) * 100.0).round().clamp(0.0, 100.0) as u8).collect();
        let attack_ms = median(attack).clamp(3.0, 500.0) as u16;
        let sustain = median(sustain).clamp(0.0, 100.0) as u8;
        out.push(Instrument { low, high, harmonics, attack_ms, decay_ms: median(decay).clamp(30.0, 3000.0) as u16, sustain, release_ms: 60 + sustain as u16 });
    }
    out
}

impl Instrument {
    /// One cycle of the wave, using harmonics up to `count`, its loudest sample at 1.
    pub(crate) fn wave(&self, count: usize) -> Vec<f32> {
        let mut w: Vec<f32> = (0..1024)
            .map(|i| self.harmonics.iter().take(count.max(1)).enumerate().map(|(h, a)| *a as f32 * (TAU * (h + 1) as f32 * i as f32 / 1024.0).sin()).sum())
            .collect();
        let peak = w.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        if peak > 0.0 {
            w.iter_mut().for_each(|x| *x /= peak);
        }
        w
    }

    /// Loudness `t` seconds into a note that is let go at `len`.
    pub(crate) fn envelope(&self, t: f32, len: f32) -> f32 {
        let (a, d, s, r) = (
            (self.attack_ms as f32 / 1000.0).max(0.002),
            (self.decay_ms as f32 / 1000.0).max(0.01),
            self.sustain as f32 / 100.0,
            (self.release_ms as f32 / 1000.0).max(0.01),
        );
        let body = if t < a { t / a } else { s + (1.0 - s) * (-(t - a) * 2.5 / d).exp() };
        body * if t > len { (1.0 - (t - len) / r).max(0.0) } else { 1.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::midi;

    #[test]
    fn a_recording_s_harmonics_and_shape_come_through_and_bad_files_are_refused() {
        // one second of A3 with a strong third harmonic, slow to speak and held
        let rate = 22050u32;
        let samples: Vec<f32> = (0..rate)
            .map(|i| {
                let t = i as f32 / rate as f32;
                (t / 0.1).min(1.0) * ((TAU * 220.0 * t).sin() + 0.6 * (TAU * 660.0 * t).sin()) * 0.4
            })
            .collect();
        let song = midi::parse(&midi::write(&[(0, 57, 0.0, 2.0)])).unwrap();
        let made = analyse(&samples, rate, &song);
        assert_eq!(made.len(), 1);
        let i = &made[0];
        assert!(i.harmonics[0] >= 95 && (50..=70).contains(&i.harmonics[2]) && i.harmonics[1] < 10, "{:?}", i.harmonics);
        assert!((50..=150).contains(&i.attack_ms) && i.sustain > 80, "{i:?}");
        assert_eq!(parse(&write(&made)).unwrap(), made);
        for bad in [
            r#"{"instruments":[{"low":0,"high":1,"harmonics":[],"attack_ms":1,"decay_ms":1,"sustain":1,"release_ms":1}]}"#,
            r#"{"instruments":[],"run":1}"#,
            "[]",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }
}
