//! Procedural music, ported from Pixbots-G's `ProceduralSynth.gd`. Renders one seamless 8-bar loop per call:
//!
//! - Garage: downtime. Slow dorian pads, a low drone and sparse bell tones. No drums.
//! - Combat: wave music. Synthwave bass, pad and 16th arpeggio, kick, snare and hat, a lead line from wave 4 and denser hats from wave 12.
//! - Boss: phrygian, faster, driven distorted bass, double-time kicks, lead.
//!
//! The key comes from the dominant element; combat on some tables uses a voice of its own (surf, fae, snow, dune, forge, crypt, farm). Everything
//! is additive synthesis and one-pole filters at 22.05 kHz mono. Notes wrap round the loop end, so tails and pads cross the seam without a click.
//! With a [`Genome`] the render is deterministic (same genome and mood, same track), and the genome's generation adds orchestral layers.

use crate::genome::Genome;
use crate::rng::Rng;
use crate::RATE;
use std::f32::consts::TAU;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ctx {
    Garage,
    Combat,
    Boss,
}

const DORIAN: [i32; 7] = [0, 2, 3, 5, 7, 9, 10];
const MINOR: [i32; 7] = [0, 2, 3, 5, 7, 8, 10];
const PHRYGIAN: [i32; 7] = [0, 1, 3, 5, 7, 8, 10];
const PHRYGIAN_DOM: [i32; 7] = [0, 1, 4, 5, 7, 8, 10];
const LYDIAN: [i32; 7] = [0, 2, 4, 6, 7, 9, 11];
const HARM_MINOR: [i32; 7] = [0, 2, 3, 5, 7, 8, 11];
const MIXOLYDIAN: [i32; 7] = [0, 2, 4, 5, 7, 9, 10];

const PROGRESSIONS: [[usize; 4]; 5] = [[0, 5, 2, 6], [0, 6, 5, 6], [0, 2, 5, 6], [0, 3, 5, 4], [0, 5, 3, 6]];
const BOSS_PROGRESSIONS: [[usize; 4]; 3] = [[0, 1, 0, 6], [0, 0, 1, 5], [0, 6, 1, 0]];

pub const BARS: usize = 8;
pub const STEPS_PER_BAR: usize = 16;

/// The table voices of combat music (G's biome voices).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Voice {
    Surf,
    Fae,
    Snow,
    Dune,
    Forge,
    Crypt,
    Farm,
}

impl Voice {
    pub fn name(self) -> &'static str {
        match self {
            Voice::Surf => "surf",
            Voice::Fae => "fae",
            Voice::Snow => "snow",
            Voice::Dune => "dune",
            Voice::Forge => "forge",
            Voice::Crypt => "crypt",
            Voice::Farm => "farm",
        }
    }
    fn bpm(self) -> f32 {
        match self {
            Voice::Surf => 150.0,
            Voice::Fae => 98.0,
            Voice::Snow => 92.0,
            Voice::Dune => 104.0,
            Voice::Forge => 96.0,
            Voice::Crypt => 84.0,
            Voice::Farm => 128.0,
        }
    }
    fn scale(self) -> [i32; 7] {
        match self {
            Voice::Surf | Voice::Dune => PHRYGIAN_DOM,
            Voice::Fae => LYDIAN,
            Voice::Snow => DORIAN,
            Voice::Forge => PHRYGIAN,
            Voice::Crypt => HARM_MINOR,
            Voice::Farm => MIXOLYDIAN,
        }
    }

    /// The voice for one of the game's terrain families (by name, as `--terrain` spells it); None keeps the synthwave sound. G's map types were
    /// Water, Forest, Tundra, Desert, Volcano, Dungeon and FightShovel; 3D's families map onto them by feel.
    pub fn for_terrain(name: &str) -> Option<Voice> {
        match name {
            "wetland" => Some(Voice::Surf),
            "forest" | "wizard" => Some(Voice::Fae),
            "desert" | "canyon" => Some(Voice::Dune),
            "industrial" | "crash" | "aftermath" => Some(Voice::Forge),
            "cavern" | "gothic" => Some(Voice::Crypt),
            "farmland" => Some(Voice::Farm),
            _ => None,
        }
    }
}

fn bpm_for(ctx: Ctx, wave: u32, voice: Option<Voice>) -> f32 {
    if let (Some(v), Ctx::Combat) = (voice, ctx) {
        return v.bpm();
    }
    match ctx {
        Ctx::Garage => 72.0,
        Ctx::Boss => 144.0,
        Ctx::Combat => 116.0 + (wave as f32).min(30.0) * 0.5,
    }
}

/// The loop's length in seconds.
pub fn loop_seconds(ctx: Ctx, wave: u32, voice: Option<Voice>) -> f32 {
    BARS as f32 * 4.0 * 60.0 / bpm_for(ctx, wave, voice)
}

/// Representative wave per tier: the composer's wave-dependent features (tempo creep, lead from wave 4, denser hats from wave 12) only change at
/// these boundaries, so one render serves the whole tier (G's `WAVE_TIERS`).
pub fn wave_tier(wave: u32) -> u32 {
    [30, 12, 4, 1].into_iter().find(|t| wave >= *t).unwrap_or(1)
}

fn midi(m: f32) -> f32 {
    440.0 * 2f32.powf((m - 69.0) / 12.0)
}

fn scale_note(scale: &[i32; 7], deg: i32) -> i32 {
    scale[deg.rem_euclid(7) as usize] + 12 * (deg as f32 / 7.0).floor() as i32
}

#[derive(Clone, Copy)]
enum Buf {
    Bass,
    Pad,
    PadWide,
    Mel,
    Arp,
    Bells,
    Strings,
    Brass,
    Drums,
    Snare,
    Hat,
    Perc,
}

const BUSES: usize = 12;
/// Where each bus sits between the ears (-1 left, 1 right): the low end in the middle, the rest spread round it.
const PAN: [f32; BUSES] = [0.0, -0.6, 0.6, -0.15, 0.55, -0.5, -0.35, 0.35, 0.0, 0.08, 0.45, -0.45];

struct Chord {
    root: i32,
    tones: [i32; 3],
}

struct Composer<'a> {
    rng: Rng,
    n: usize,
    step: usize,
    bus: [Vec<f32>; BUSES],
    duck: Vec<f32>,
    cancel: Option<&'a AtomicBool>,
}

/// Render one loop. `synergy` is the dominant element (0..=9 in the game's synergy order; picks the key), `wave` the wave (use [`wave_tier`] for
/// caching), `voice` the table's voice (combat only). Returns mono samples at [`crate::RATE`] that loop seamlessly, or None if `cancel` was set
/// during the render (the game is closing or the mood moved on).
pub fn render(ctx: Ctx, synergy: u8, wave: u32, voice: Option<Voice>, genome: &Genome, cancel: Option<&AtomicBool>) -> Option<Vec<f32>> {
    render_stereo(ctx, synergy, wave, voice, genome, cancel).map(|s| {
        let mut m: Vec<f32> = s.as_chunks::<2>().0.iter().map(|f| (f[0] + f[1]) * 0.5).collect();
        // folded down, the sides are quieter than they were: bring the loudest sample back to the mood's level
        let peak = m.iter().fold(0.0f32, |p, x| p.max(x.abs()));
        if peak > 0.001 {
            let k = level(ctx) / peak;
            m.iter_mut().for_each(|v| *v *= k);
        }
        m
    })
}

/// A brought song (`config/music/<mood>.mid`) as a stereo loop for `ctx`, interleaved left, right.
pub fn render_song(song: &crate::midi::Song, ctx: Ctx, cancel: Option<&AtomicBool>) -> Option<Vec<f32>> {
    let n = ((song.seconds.clamp(1.0, crate::midi::MAX_SECONDS)) * RATE as f32) as usize;
    let mut c = Composer { rng: Rng::new(0x3d1), n, step: 1, bus: std::array::from_fn(|_| vec![0.0; n]), duck: vec![1.0; n], cancel };
    c.play_song(song)?;
    Some(c.spread(level(ctx)))
}

/// The garage sits well under the wave and boss mixes, so downtime stays in the background.
fn level(ctx: Ctx) -> f32 {
    if ctx == Ctx::Garage {
        0.5
    } else {
        0.85
    }
}

/// [`render`] with the instruments spread between the ears: samples interleaved left, right.
pub fn render_stereo(ctx: Ctx, synergy: u8, wave: u32, voice: Option<Voice>, genome: &Genome, cancel: Option<&AtomicBool>) -> Option<Vec<f32>> {
    let voice = if ctx == Ctx::Combat { voice } else { None };
    let seed = genome.render_seed(&[ctx as u8, synergy, (wave & 0xff) as u8, (wave >> 8) as u8, voice.map_or(0, |v| v as u8 + 1)]);
    let bpm = bpm_for(ctx, wave, voice);
    let step = (60.0 / bpm / 4.0 * RATE as f32).round() as usize;
    let n = step * STEPS_PER_BAR * BARS;
    let mut c = Composer { rng: Rng::new(seed), n, step, bus: std::array::from_fn(|_| vec![0.0; n]), duck: vec![1.0; n], cancel };
    c.compose(ctx, synergy, wave, voice, genome)?;
    Some(c.mix(ctx))
}

impl<'a> Composer<'a> {
    fn cancelled(&self) -> bool {
        self.cancel.is_some_and(|c| c.load(Ordering::Relaxed))
    }

    fn buf(&mut self, b: Buf) -> &mut Vec<f32> {
        &mut self.bus[b as usize]
    }

    /// kind: 0 sine, 1 saw, 2 pulse. Notes wrap past the loop end.
    #[allow(clippy::too_many_arguments)]
    fn tone(&mut self, b: Buf, start: i64, length: usize, freq: f32, kind: u8, amp: f32, attack: f32, release: f32, decay: f32, pw: f32) {
        let n = self.n;
        let inc = freq / RATE as f32;
        let mut phase = if kind != 0 { self.rng.randf() } else { 0.0 };
        let att = (attack * RATE as f32).max(1.0);
        let rel = (release * RATE as f32).max(1.0);
        let mut g = 1.0f32;
        let dm = if decay > 0.0 { (-decay / RATE as f32).exp() } else { 1.0 };
        let mut idx = start.rem_euclid(n as i64) as usize;
        let buf = self.buf(b);
        for i in 0..length {
            let mut e = g;
            if (i as f32) < att {
                e *= i as f32 / att;
            }
            let rem = (length - i) as f32;
            if rem < rel {
                e *= rem / rel;
            }
            let w = match kind {
                0 => (TAU * phase).sin(),
                1 => 2.0 * phase - 1.0,
                _ => {
                    if phase < pw {
                        1.0
                    } else {
                        -1.0
                    }
                }
            };
            buf[idx] += w * e * amp;
            phase += inc;
            if phase >= 1.0 {
                phase -= 1.0;
            }
            g *= dm;
            idx += 1;
            if idx >= n {
                idx = 0;
            }
        }
    }

    /// Additive sine note: partials are (freq multiple, amp, decay per second). Stops once the decaying note is inaudible.
    #[allow(clippy::too_many_arguments)]
    fn partials(&mut self, b: Buf, start: i64, length: usize, freq: f32, parts: &[[f32; 3]], amp: f32, attack: f32, release: f32) {
        let n = self.n;
        let att = (attack * RATE as f32).max(1.0);
        let rel = (release * RATE as f32).max(1.0);
        let buf = self.buf(b);
        for p in parts {
            let f = freq * p[0];
            if f > RATE as f32 * 0.45 {
                continue;
            }
            let inc = f / RATE as f32;
            let pa = amp * p[1];
            let dm = if p[2] > 0.0 { (-p[2] / RATE as f32).exp() } else { 1.0 };
            let mut g = 1.0f32;
            let mut phase = 0.0f32;
            let mut idx = start.rem_euclid(n as i64) as usize;
            for i in 0..length {
                if g < 0.004 {
                    break;
                }
                let mut e = g;
                if (i as f32) < att {
                    e *= i as f32 / att;
                }
                let rem = (length - i) as f32;
                if rem < rel {
                    e *= rem / rel;
                }
                buf[idx] += (TAU * phase).sin() * e * pa;
                phase += inc;
                if phase >= 1.0 {
                    phase -= 1.0;
                }
                g *= dm;
                idx += 1;
                if idx >= n {
                    idx = 0;
                }
            }
        }
    }

    /// Vibrato voice for flute, snake-charmer and harmonica (kind 0 sine plus octave, 1 saw).
    #[allow(clippy::too_many_arguments)]
    fn vib_tone(&mut self, b: Buf, start: i64, length: usize, freq: f32, amp: f32, attack: f32, release: f32, kind: u8) {
        let n = self.n;
        let att = (attack * RATE as f32).max(1.0);
        let rel = (release * RATE as f32).max(1.0);
        let mut phase = 0.0f32;
        let mut idx = start.rem_euclid(n as i64) as usize;
        let buf = self.buf(b);
        for i in 0..length {
            let t = i as f32 / RATE as f32;
            let vib = 1.0 + 0.006 * (TAU * 5.4 * t).sin() * (t / 0.25).clamp(0.0, 1.0);
            let mut e = 1.0;
            if (i as f32) < att {
                e = i as f32 / att;
            }
            let rem = (length - i) as f32;
            if rem < rel {
                e *= rem / rel;
            }
            let w = if kind == 0 { (TAU * phase).sin() + 0.18 * (TAU * phase * 2.0).sin() } else { 2.0 * phase - 1.0 };
            buf[idx] += w * e * amp;
            phase += freq * vib / RATE as f32;
            if phase >= 1.0 {
                phase -= 1.0;
            }
            idx += 1;
            if idx >= n {
                idx = 0;
            }
        }
    }

    /// The buses a filter or echo meant for `b` also covers.
    fn family(b: Buf) -> &'static [Buf] {
        match b {
            Buf::Mel => &[Buf::Mel, Buf::Arp, Buf::Bells, Buf::Brass],
            Buf::Pad => &[Buf::Pad, Buf::PadWide, Buf::Strings],
            Buf::Bass => &[Buf::Bass],
            _ => &[Buf::Drums],
        }
    }

    fn lowpass(&mut self, b: Buf, fc: f32) {
        for &b in Composer::family(b) {
            self.lowpass_one(b, fc);
        }
    }

    fn echo(&mut self, b: Buf, delay: usize, fb: f32, taps: u32) {
        for &b in Composer::family(b) {
            self.echo_one(b, delay, fb, taps);
        }
    }

    fn lowpass_one(&mut self, b: Buf, fc: f32) {
        let n = self.n;
        let a = 1.0 - (-TAU * fc / RATE as f32).exp();
        let buf = self.buf(b);
        let mut y = buf[n - 1]; // seeded from the loop end so the seam stays smooth
        for v in buf.iter_mut() {
            y += a * (*v - y);
            *v = y;
        }
    }

    fn echo_one(&mut self, b: Buf, delay: usize, fb: f32, taps: u32) {
        let n = self.n;
        let buf = self.buf(b);
        let src = buf.clone();
        for t in 1..=taps {
            let g = fb.powi(t as i32);
            let off = delay * t as usize;
            for (i, v) in src.iter().enumerate() {
                buf[(i + off) % n] += v * g;
            }
        }
    }

    fn at(&self, s: usize) -> i64 {
        (s * self.step) as i64
    }

    fn chord_step(&self, c: usize, s: usize) -> i64 {
        ((c * STEPS_PER_BAR * 2 + s) * self.step) as i64
    }

    fn compose(&mut self, ctx: Ctx, synergy: u8, wave: u32, voice: Option<Voice>, genome: &Genome) -> Option<()> {
        let gen = genome.generation;
        let scale = match (ctx, voice) {
            (Ctx::Garage, _) => DORIAN,
            (Ctx::Boss, _) => PHRYGIAN,
            (_, Some(v)) => v.scale(),
            _ => MINOR,
        };
        let root_midi = 33.0 + ((synergy as i32 * 5) % 12) as f32; // A1..G#2: the element picks the key
        let prog: [usize; 4] = if ctx == Ctx::Boss { BOSS_PROGRESSIONS[genome.prog as usize % 3] } else { PROGRESSIONS[genome.prog as usize % 5] };
        let chords: Vec<Chord> = prog
            .iter()
            .map(|&d| {
                let mut tones = [0i32; 3];
                for (j, k) in [0usize, 2, 4].iter().enumerate() {
                    let idx = d + k;
                    tones[j] = scale[idx % 7] + if idx >= 7 { 12 } else { 0 };
                }
                Chord { root: scale[d], tones }
            })
            .collect();
        let chord_steps = STEPS_PER_BAR * 2;
        let step = self.step;

        if let Some(v) = voice {
            self.voice_layers(v, &chords, root_midi, &scale, wave)?;
            self.symphonic(gen, ctx, &chords, root_midi)?;
            return if self.cancelled() { None } else { Some(()) };
        }

        // pad (every mood)
        for (c, ch) in chords.iter().enumerate() {
            let start = (c * chord_steps * step) as i64;
            for off in ch.tones {
                if self.cancelled() {
                    return None;
                }
                let f = midi(root_midi + 12.0 + off as f32);
                let len = chord_steps * step + step * 4; // overlaps into the next chord
                let amp = if ctx == Ctx::Garage { 0.05 } else { 0.04 };
                self.tone(Buf::Pad, start, len, f * 0.997, 1, amp, 0.6, 0.9, 0.0, 0.5);
                self.tone(Buf::PadWide, start, len, f * 1.003, 1, amp, 0.6, 0.9, 0.0, 0.5);
            }
        }
        self.lowpass(Buf::Pad, if ctx != Ctx::Garage { 900.0 } else { 650.0 });

        // bass
        for (c, ch) in chords.iter().enumerate() {
            let r = root_midi + ch.root as f32;
            let start = c * chord_steps * step;
            if ctx == Ctx::Garage {
                if self.cancelled() {
                    return None;
                }
                self.tone(Buf::Bass, start as i64, chord_steps * step + step * 2, midi(r), 0, 0.22, 0.4, 0.6, 0.0, 0.5);
            } else {
                for s in 0..chord_steps {
                    let eighth = s % 2 == 0;
                    if ctx == Ctx::Combat && !eighth {
                        continue;
                    }
                    if ctx == Ctx::Boss && !(eighth || s % 8 == 7) {
                        continue;
                    }
                    let mut m = r;
                    if ctx == Ctx::Combat && s % 8 == 6 {
                        m += 12.0;
                    }
                    if ctx == Ctx::Boss && s % 8 == 7 && self.rng.randf() < 0.5 {
                        m += 1.0;
                    }
                    if self.cancelled() {
                        return None;
                    }
                    let st = (start + s * step) as i64;
                    let l1 = (step as f32 * if ctx == Ctx::Combat { 1.7 } else { 1.2 }) as usize;
                    self.tone(Buf::Bass, st, l1, midi(m), 1, 0.28, 0.01, 0.05, 3.0, 0.5);
                    self.tone(Buf::Bass, st, (step as f32 * 1.7) as usize, midi(m - 12.0), 0, 0.2, 0.01, 0.05, 2.0, 0.5);
                }
            }
        }
        self.lowpass(Buf::Bass, if ctx == Ctx::Garage { 500.0 } else { 900.0 });
        if ctx == Ctx::Boss {
            for v in self.bus[Buf::Bass as usize].iter_mut() {
                *v = (*v * 3.0).tanh() * 0.5; // grit
            }
        }

        // melodic layer: arpeggio, bells, lead
        if ctx == Ctx::Garage {
            self.garage_bells(&chords, root_midi)?;
        } else {
            self.arp(&chords, root_midi, ctx)?;
            if ctx == Ctx::Boss || wave >= 4 {
                self.lead(&chords, root_midi, &scale, ctx)?;
            }
        }
        self.lowpass(Buf::Mel, 4500.0);
        self.echo(Buf::Mel, step * if ctx != Ctx::Garage { 3 } else { 6 }, 0.35, 3);

        if ctx != Ctx::Garage {
            self.drum_pattern(ctx, wave);
        }
        self.symphonic(gen, ctx, &chords, root_midi)?;
        if self.cancelled() {
            return None;
        }
        Some(())
    }

    /// Orchestral layers that build up with the genome's generation: 1 counter-melody, 2 strings, 3 brass stabs (combat and boss), 4 choir.
    fn symphonic(&mut self, gen: u32, ctx: Ctx, chords: &[Chord], root_midi: f32) -> Option<()> {
        if gen == 0 {
            return Some(());
        }
        let chord_steps = STEPS_PER_BAR * 2;
        let step = self.step;
        let quiet = if ctx == Ctx::Garage { 0.6 } else { 1.0 };
        for (c, ch) in chords.iter().enumerate() {
            let start = (c * chord_steps * step) as i64;
            if self.cancelled() {
                return None;
            }
            if gen >= 1 {
                let f = midi(root_midi + 24.0 + ch.tones[1] as f32);
                self.tone(Buf::Brass, start + (step * 4) as i64, step * 12, f, 2, 0.025 * quiet, 0.08, 0.4, 0.4, 0.35);
                self.tone(
                    Buf::Brass,
                    start + (step * 20) as i64,
                    step * 10,
                    midi(root_midi + 24.0 + ch.tones[2] as f32),
                    2,
                    0.02 * quiet,
                    0.08,
                    0.4,
                    0.4,
                    0.35,
                );
            }
            if gen >= 2 {
                for off in ch.tones {
                    let fs = midi(root_midi + 12.0 + off as f32);
                    self.tone(Buf::Pad, start, chord_steps * step + step * 6, fs * 0.996, 1, 0.012 * quiet, 1.2, 1.0, 0.0, 0.5);
                    self.tone(Buf::PadWide, start, chord_steps * step + step * 6, fs * 1.004, 1, 0.012 * quiet, 1.2, 1.0, 0.0, 0.5);
                }
            }
            if gen >= 3 && ctx != Ctx::Garage {
                let r = root_midi + ch.root as f32;
                for beat in [0usize, 8, 16, 24] {
                    let st = start + (beat * step) as i64;
                    self.tone(Buf::Brass, st, step * 5, midi(r + 12.0), 1, 0.03, 0.02, 0.2, 2.0, 0.5);
                    self.tone(Buf::Brass, st, step * 5, midi(r + 19.0), 1, 0.02, 0.02, 0.2, 2.0, 0.5);
                }
            }
            if gen >= 4 {
                for off in ch.tones {
                    self.tone(Buf::Strings, start, chord_steps * step + step * 8, midi(root_midi + 36.0 + off as f32), 0, 0.012 * quiet, 1.6, 1.4, 0.0, 0.5);
                }
            }
        }
        if gen >= 2 {
            self.lowpass(Buf::Pad, if ctx != Ctx::Garage { 1400.0 } else { 900.0 });
        }
        Some(())
    }

    /// One note of a made instrument: its wave at `freq` under its envelope, held for `len` seconds and then let go.
    #[allow(clippy::too_many_arguments)]
    fn voice(&mut self, b: Buf, start: i64, len: f32, freq: f32, amp: f32, inst: &crate::instruments::Instrument, wave: &[f32]) {
        let n = self.n;
        let length = (((len + inst.release_ms as f32 / 1000.0) * RATE as f32) as usize).min(n);
        let inc = freq * wave.len() as f32 / RATE as f32;
        let mut phase = 0.0f32;
        let mut idx = start.rem_euclid(n as i64) as usize;
        let buf = self.buf(b);
        for i in 0..length {
            buf[idx] += wave[phase as usize % wave.len()] * inst.envelope(i as f32 / RATE as f32, len) * amp;
            phase = (phase + inc) % wave.len() as f32;
            idx += 1;
            if idx >= n {
                idx = 0;
            }
        }
    }

    /// Play a brought song with the game's own instruments: channel 10 is the drums, low notes the bass, pad programs the pads, and the rest
    /// of the channels take a lead, plucked or bell voice in turn.
    fn play_song(&mut self, song: &crate::midi::Song) -> Option<()> {
        let rate = RATE as f32;
        let mut waves = std::collections::HashMap::new();
        for note in &song.notes {
            if self.cancelled() {
                return None;
            }
            let start = (note.at * rate) as usize;
            let length = ((note.len * rate) as usize).clamp(RATE as usize / 40, self.n);
            let v = note.velocity as f32 / 127.0;
            if note.channel == 9 {
                match note.pitch {
                    35 | 36 => self.kick(start % self.n),
                    38 | 40 => self.snare(start % self.n),
                    41..=50 if note.pitch % 2 == 1 => self.taiko(start % self.n, 0.4 * v),
                    _ => self.hat(start % self.n, 0.5 * v),
                }
                continue;
            }
            let f = midi(note.pitch as f32);
            let start = start as i64;
            if let Some(i) = song.instruments.iter().position(|i| (i.low..=i.high).contains(&note.pitch)) {
                let count = ((rate * 0.45 / f) as usize).clamp(1, crate::instruments::HARMONICS);
                let wave = waves.entry((i, count)).or_insert_with(|| song.instruments[i].wave(count));
                let bus = if note.pitch < 48 {
                    Buf::Bass
                } else if note.pitch < 67 {
                    Buf::Mel
                } else {
                    Buf::Bells
                };
                let amp = if note.pitch < 48 { 0.3 } else { 0.11 } * v;
                self.voice(bus, start, note.len.min(self.n as f32 / rate), f, amp, &song.instruments[i], wave);
                continue;
            }
            if note.pitch < 48 {
                self.tone(Buf::Bass, start, length, f, 1, 0.26 * v, 0.01, 0.05, 2.0, 0.5);
                self.tone(Buf::Bass, start, length, f, 0, 0.14 * v, 0.01, 0.05, 1.0, 0.5);
            } else if (88..96).contains(&note.program) {
                self.tone(Buf::Pad, start, length, f * 0.997, 1, 0.035 * v, 0.25, 0.3, 0.0, 0.5);
                self.tone(Buf::PadWide, start, length, f * 1.003, 1, 0.035 * v, 0.25, 0.3, 0.0, 0.5);
            } else {
                match note.channel % 3 {
                    0 => self.tone(Buf::Mel, start, length, f, 1, 0.07 * v, 0.008, 0.08, 1.5, 0.5),
                    1 => self.tone(Buf::Arp, start, length, f, 2, 0.05 * v, 0.003, 0.04, 9.0, 0.28),
                    _ => self.tone(Buf::Bells, start, length, f, 0, 0.09 * v, 0.005, 0.3, 2.5, 0.5),
                }
            }
        }
        self.lowpass(Buf::Bass, 900.0);
        self.lowpass(Buf::Pad, 1400.0);
        // a made instrument's brightness is its own: only the game's voices are softened
        if song.instruments.is_empty() {
            self.lowpass(Buf::Mel, 4500.0);
        }
        Some(())
    }

    fn mix(&mut self, ctx: Ctx) -> Vec<f32> {
        self.spread(level(ctx))
    }

    /// The buses into an interleaved stereo loop, its loudest sample at `level`.
    fn spread(&mut self, level: f32) -> Vec<f32> {
        let n = self.n;
        let gains: [[f32; 2]; BUSES] = PAN.map(|p| {
            let a = (p + 1.0) * std::f32::consts::FRAC_PI_4;
            [a.cos() * std::f32::consts::SQRT_2, a.sin() * std::f32::consts::SQRT_2]
        });
        let mut mix = vec![0.0f32; n * 2];
        let mut peak = 0.0f32;
        for i in 0..n {
            let d = self.duck[i];
            let mut v = [0.0f32; 2];
            for (b, bus) in self.bus.iter().enumerate() {
                let x = bus[i]
                    * if b == Buf::Bass as usize {
                        d
                    } else if b == Buf::Pad as usize || b == Buf::PadWide as usize {
                        0.5 + 0.5 * d
                    } else {
                        1.0
                    };
                v = [v[0] + x * gains[b][0], v[1] + x * gains[b][1]];
            }
            for c in 0..2 {
                let s = (v[c] * 1.3).tanh() * 0.85;
                mix[i * 2 + c] = s;
                peak = peak.max(s.abs());
            }
        }
        let norm = if peak > 0.001 { level / peak } else { 1.0 };
        // a 3 ms fade at both ends: an onset landing exactly on the seam would otherwise click
        let fade = 64.min(n / 2);
        for i in 0..fade {
            let g = i as f32 / fade as f32;
            for c in 0..2 {
                mix[i * 2 + c] *= g;
                mix[(n - 1 - i) * 2 + c] *= g;
            }
        }
        for v in mix.iter_mut() {
            *v = (*v * norm).clamp(-1.0, 1.0);
        }
        mix
    }

    fn arp(&mut self, chords: &[Chord], root_midi: f32, ctx: Ctx) -> Option<()> {
        const PATTERNS: [[usize; 8]; 4] = [[0, 1, 2, 3, 2, 1, 0, 1], [0, 2, 1, 3, 2, 1, 3, 2], [0, 0, 1, 2, 3, 2, 1, 0], [3, 2, 1, 0, 1, 2, 3, 2]];
        let pat = PATTERNS[self.rng.randi() as usize % 4];
        let step = self.step;
        for (c, ch) in chords.iter().enumerate() {
            let tones = [ch.tones[0], ch.tones[1], ch.tones[2], ch.tones[0] + 12];
            for s in 0..STEPS_PER_BAR * 2 {
                if ctx == Ctx::Boss && s % 2 == 1 && s % 4 != 3 {
                    continue;
                }
                if self.cancelled() {
                    return None;
                }
                let off = tones[pat[s % 8]];
                let st = (c * STEPS_PER_BAR * 2 * step + s * step) as i64;
                self.tone(Buf::Arp, st, (step as f32 * 1.6) as usize, midi(root_midi + 24.0 + off as f32), 2, 0.05, 0.003, 0.04, 14.0, 0.28);
            }
        }
        Some(())
    }

    fn lead(&mut self, chords: &[Chord], root_midi: f32, scale: &[i32; 7], ctx: Ctx) -> Option<()> {
        let rhythms: [&[usize]; 5] = [&[0, 6, 8, 12], &[0, 3, 6, 10, 12], &[0, 8], &[4, 8, 14], &[0, 4, 6, 8, 12, 14]];
        let mut deg = 4 + (self.rng.randi() % 3) as i32;
        let step = self.step;
        for c in 0..chords.len() {
            for bar in 0..2 {
                let rh = rhythms[self.rng.randi() as usize % 5];
                for k in 0..rh.len() {
                    if self.cancelled() {
                        return None;
                    }
                    deg = (deg + (self.rng.randi() % 3) as i32 - 1).clamp(2, 9);
                    if self.rng.randf() < 0.25 {
                        deg = if deg < 7 { deg + 2 } else { deg - 2 };
                    }
                    let off = scale[(deg % 7) as usize] + 12 * (deg / 7);
                    let pos = rh[k];
                    let next = if k + 1 < rh.len() { rh[k + 1] } else { 16 };
                    let len_steps = (next as i32 - pos as i32).clamp(2, 6) as usize;
                    let st = (((c * 2 + bar) * STEPS_PER_BAR + pos) * step) as i64;
                    let f = midi(root_midi + 24.0 + off as f32);
                    self.tone(Buf::Mel, st, len_steps * step, f, 1, if ctx == Ctx::Combat { 0.045 } else { 0.06 }, 0.01, 0.08, 1.5, 0.5);
                    self.tone(Buf::Mel, st, len_steps * step, f * 1.004, 2, 0.03, 0.01, 0.08, 1.5, 0.4);
                }
            }
        }
        Some(())
    }

    fn garage_bells(&mut self, chords: &[Chord], root_midi: f32) -> Option<()> {
        let step = self.step;
        for bar in 0..BARS {
            if self.rng.randf() < 0.7 {
                if self.cancelled() {
                    return None;
                }
                let tones = chords[bar / 2].tones;
                let off = tones[self.rng.randi() as usize % 3] + if self.rng.randf() < 0.5 { 12 } else { 0 };
                let st = (bar * STEPS_PER_BAR * step + (self.rng.randi() as usize % 4) * 4 * step) as i64;
                let f = midi(root_midi + 24.0 + off as f32);
                self.tone(Buf::Bells, st, step * 14, f, 0, 0.07, 0.005, 0.5, 2.2, 0.5);
                self.tone(Buf::Bells, st, step * 10, f * 2.76, 0, 0.02, 0.005, 0.3, 4.0, 0.5);
                // the inharmonic bell partial
            }
        }
        Some(())
    }

    fn drum_pattern(&mut self, ctx: Ctx, wave: u32) {
        for s in 0..STEPS_PER_BAR * BARS {
            let bs = s % 16;
            let st = s * self.step;
            let kick = bs % 4 == 0 || (ctx == Ctx::Boss && (bs == 10 || bs == 14));
            if kick {
                self.kick(st);
            }
            if bs == 4 || bs == 12 {
                self.snare(st);
            }
            let hat = if wave >= 12 || ctx == Ctx::Boss { bs % 2 == 0 || bs % 4 == 3 } else { bs % 4 == 2 };
            if hat {
                self.hat(st, if bs % 4 == 2 { 0.5 } else { 0.3 });
            }
        }
    }

    fn kick(&mut self, start: usize) {
        let len = (0.22 * RATE as f32) as usize;
        let mut phase = 0.0f32;
        for i in 0..len {
            let t = i as f32 / RATE as f32;
            let f = 42.0 + 90.0 * (-t * 28.0).exp();
            phase += f / RATE as f32;
            let idx = (start + i) % self.n;
            self.bus[Buf::Drums as usize][idx] += (TAU * phase).sin() * (-t * 14.0).exp() * 0.55;
            self.duck[idx] = self.duck[idx].min(1.0 - 0.65 * (-t * 16.0).exp());
        }
    }

    fn snare(&mut self, start: usize) {
        let len = (0.18 * RATE as f32) as usize;
        for i in 0..len {
            let t = i as f32 / RATE as f32;
            let nz = self.rng.randf() * 2.0 - 1.0;
            let tone = (TAU * 185.0 * t).sin();
            let idx = (start + i) % self.n;
            self.bus[Buf::Snare as usize][idx] += nz * (-t * 22.0).exp() * 0.28 + tone * (-t * 30.0).exp() * 0.18;
        }
    }

    fn hat(&mut self, start: usize, vel: f32) {
        let len = (0.04 * RATE as f32) as usize;
        let mut prev = 0.0f32;
        for i in 0..len {
            let t = i as f32 / RATE as f32;
            let nz = self.rng.randf() * 2.0 - 1.0;
            let hp = nz - prev; // a crude high-pass
            prev = nz;
            let idx = (start + i) % self.n;
            self.bus[Buf::Hat as usize][idx] += hp * (-t * 90.0).exp() * 0.1 * vel;
        }
    }

    fn soft_thump(&mut self, start: usize, amp: f32, f0: f32) {
        let len = (0.28 * RATE as f32) as usize;
        let mut phase = 0.0f32;
        for i in 0..len {
            let t = i as f32 / RATE as f32;
            phase += f0 * (1.0 + 0.8 * (-t * 30.0).exp()) / RATE as f32;
            let idx = (start + i) % self.n;
            self.bus[Buf::Drums as usize][idx] += (TAU * phase).sin() * (-t * 11.0).exp() * amp;
        }
    }

    fn jingle(&mut self, start: usize, vel: f32) {
        let len = (0.12 * RATE as f32) as usize;
        let mut prev = 0.0f32;
        for i in 0..len {
            let t = i as f32 / RATE as f32;
            let nz = self.rng.randf() * 2.0 - 1.0;
            let hp = nz - prev;
            prev = nz;
            let ring = (TAU * 3100.0 * t).sin() + 0.7 * (TAU * 4300.0 * t).sin() + 0.5 * (TAU * 5800.0 * t).sin();
            let idx = (start + i) % self.n;
            self.bus[Buf::Perc as usize][idx] += (ring * 0.035 + hp * 0.03) * (-t * 26.0).exp() * vel;
        }
    }

    fn wind(&mut self) {
        let mut y = 0.0f32;
        let a = 1.0 - (-TAU * 450.0 / RATE as f32).exp();
        let n = self.n;
        for i in 0..n {
            y += a * ((self.rng.randf() * 2.0 - 1.0) - y);
            self.bus[Buf::Pad as usize][i] += y * (0.55 + 0.45 * (TAU * 2.0 * i as f32 / n as f32).sin()) * 0.2;
        }
    }

    fn taiko(&mut self, start: usize, amp: f32) {
        let len = (0.4 * RATE as f32) as usize;
        let mut phase = 0.0f32;
        for i in 0..len {
            let t = i as f32 / RATE as f32;
            phase += (48.0 + 70.0 * (-t * 22.0).exp()) / RATE as f32;
            let idx = (start + i) % self.n;
            let nz = self.rng.randf() * 2.0 - 1.0;
            self.bus[Buf::Drums as usize][idx] += ((TAU * phase).sin() * (-t * 7.0).exp() + nz * (-t * 60.0).exp() * 0.25) * amp;
            self.duck[idx] = self.duck[idx].min(1.0 - 0.55 * (-t * 12.0).exp());
        }
    }

    /// 0 dum, 1 tek.
    fn darbuka(&mut self, start: usize, kind: u8) {
        let len = ((if kind == 0 { 0.2 } else { 0.06 }) * RATE as f32) as usize;
        let mut phase = 0.0f32;
        for i in 0..len {
            let t = i as f32 / RATE as f32;
            let idx = (start + i) % self.n;
            if kind == 0 {
                phase += (95.0 + 90.0 * (-t * 30.0).exp()) / RATE as f32;
                self.bus[Buf::Perc as usize][idx] += (TAU * phase).sin() * (-t * 14.0).exp() * 0.45;
            } else {
                let nz = self.rng.randf() * 2.0 - 1.0;
                self.bus[Buf::Perc as usize][idx] += (nz * 0.18 + (TAU * 720.0 * t).sin() * 0.14) * (-t * 55.0).exp();
            }
        }
    }

    fn voice_layers(&mut self, v: Voice, chords: &[Chord], rm: f32, scale: &[i32; 7], wave: u32) -> Option<()> {
        match v {
            Voice::Surf => self.v_surf(chords, rm, scale, wave),
            Voice::Fae => self.v_fae(chords, rm, scale, wave),
            Voice::Snow => self.v_snow(chords, rm, scale),
            Voice::Dune => self.v_dune(chords, rm, scale, wave),
            Voice::Forge => self.v_forge(chords, rm, scale, wave),
            Voice::Crypt => self.v_crypt(chords, rm, wave),
            Voice::Farm => self.v_farm(chords, rm, scale, wave),
        }
    }

    /// Surf guitar: palm-muted bass, offbeat chord scratches, a tremolo-picked twangy lead running down into each chord, spring reverb, a driving kit.
    fn v_surf(&mut self, chords: &[Chord], rm: f32, scale: &[i32; 7], wave: u32) -> Option<()> {
        let step = self.step as f32;
        for (c, ch) in chords.iter().enumerate() {
            let r = rm + ch.root as f32;
            for s in 0..32 {
                if self.cancelled() {
                    return None;
                }
                let st = self.chord_step(c, s);
                if s % 2 == 0 {
                    self.tone(Buf::Bass, st, (step * 1.6) as usize, midi(r), 1, 0.26, 0.004, 0.03, 10.0, 0.5);
                }
                if s % 4 == 2 {
                    for off in ch.tones {
                        self.tone(Buf::Arp, st, (step * 0.9) as usize, midi(rm + 24.0 + off as f32), 2, 0.03, 0.002, 0.03, 26.0, 0.35);
                    }
                }
            }
            let d0 = [0, 2, 4, 5][self.rng.randi() as usize % 4];
            let held = rm + 24.0 + scale_note(scale, d0 + 7) as f32;
            for k in 0..8 {
                let st = self.chord_step(c, k);
                self.tone(Buf::Mel, st, (step * 1.4) as usize, midi(held), 2, 0.05, 0.002, 0.04, 14.0, 0.3);
            }
            for k in 0..8 {
                let dd = 9 - k as i32;
                let st = self.chord_step(c, 16 + k);
                self.tone(Buf::Mel, st, (step * 1.3) as usize, midi(rm + 24.0 + scale_note(scale, dd) as f32), 2, 0.05, 0.002, 0.04, 12.0, 0.3);
            }
            for k in 0..4 {
                let st = self.chord_step(c, 24 + k * 2);
                self.tone(Buf::Mel, st, (step * 3.0) as usize, midi(held), 2, 0.05, 0.002, 0.05, 6.0, 0.3);
            }
        }
        self.lowpass(Buf::Bass, 800.0);
        self.lowpass(Buf::Mel, 5200.0);
        self.echo(Buf::Mel, (0.035 * RATE as f32) as usize, 0.55, 4); // spring reverb
        self.drum_pattern(Ctx::Combat, wave);
        Some(())
    }

    /// Woodland fae: harp arpeggios, glockenspiel bells, an airy sine pad, a flute lead, shaker and a soft hand drum. Lydian, no hard kick.
    fn v_fae(&mut self, chords: &[Chord], rm: f32, scale: &[i32; 7], wave: u32) -> Option<()> {
        let harp = [[1.0, 1.0, 1.7], [2.0, 0.4, 3.4], [3.0, 0.18, 6.0]];
        let bell = [[1.0, 1.0, 2.0], [2.76, 0.4, 2.8], [5.4, 0.2, 3.6]];
        let step = self.step;
        for (c, ch) in chords.iter().enumerate() {
            if self.cancelled() {
                return None;
            }
            let t = ch.tones;
            let span = [t[0], t[1], t[2], t[0] + 12, t[1] + 12, t[2] + 12, t[0] + 24, t[2] + 12];
            for s in (0..32).step_by(2) {
                if self.rng.randf() < 0.14 {
                    continue;
                }
                let off = span[(s / 2) % 8];
                let st = self.chord_step(c, s);
                self.partials(Buf::Arp, st, step * 12, midi(rm + 12.0 + off as f32), &harp, 0.07, 0.002, 0.08);
            }
            for off in t {
                let st = self.chord_step(c, 0);
                self.tone(Buf::Pad, st, 32 * step + step * 4, midi(rm + 12.0 + off as f32), 0, 0.04, 0.9, 1.0, 0.0, 0.5);
            }
            for bar in 0..2 {
                if self.rng.randf() < 0.65 {
                    let nn = t[self.rng.randi() as usize % 3] + 24;
                    let st = self.chord_step(c, bar * 16 + 8);
                    self.partials(Buf::Bells, st, step * 20, midi(rm + 24.0 + nn as f32), &bell, 0.06, 0.002, 0.2);
                }
            }
        }
        if wave >= 4 {
            for c in 0..chords.len() {
                let mut deg = 7 + (self.rng.randi() % 3) as i32;
                for k in 0..3 {
                    if self.cancelled() {
                        return None;
                    }
                    deg = (deg + (self.rng.randi() % 3) as i32 - 1).clamp(5, 11);
                    let st = self.chord_step(c, k * 10 + 2);
                    self.vib_tone(Buf::Mel, st, step * 8, midi(rm + 24.0 + scale_note(scale, deg) as f32), 0.05, 0.08, 0.25, 0);
                }
            }
        }
        self.lowpass(Buf::Pad, 1500.0);
        self.echo(Buf::Mel, step * 4, 0.42, 3);
        for s in 0..STEPS_PER_BAR * BARS {
            if s % 2 == 0 {
                self.hat(s * step, 0.5);
            }
            if s % 8 == 0 {
                self.soft_thump(s * step, 0.22, 95.0);
            }
        }
        Some(())
    }

    /// Snow: celesta arpeggios, a glassy pad, a bell melody, a sleigh-bell gallop, distant wind and a soft heartbeat. Dorian, sparse.
    fn v_snow(&mut self, chords: &[Chord], rm: f32, scale: &[i32; 7]) -> Option<()> {
        let celesta = [[1.0, 1.0, 3.5], [4.0, 0.3, 7.0], [6.0, 0.12, 10.0]];
        let bell = [[1.0, 1.0, 2.0], [2.76, 0.4, 3.0], [5.4, 0.2, 4.0]];
        let step = self.step;
        for (c, ch) in chords.iter().enumerate() {
            if self.cancelled() {
                return None;
            }
            let t = ch.tones;
            let span = [t[0], t[2], t[1], t[2], t[0] + 12, t[1], t[2], t[1] + 12];
            for s in (0..32).step_by(2) {
                if self.rng.randf() < 0.3 {
                    continue;
                }
                let st = self.chord_step(c, s);
                self.partials(Buf::Arp, st, step * 9, midi(rm + 24.0 + span[(s / 2) % 8] as f32), &celesta, 0.06, 0.002, 0.06);
            }
            let st0 = self.chord_step(c, 0);
            self.tone(Buf::Pad, st0, 32 * step + step * 4, midi(rm + 12.0 + t[0] as f32), 0, 0.045, 0.9, 1.0, 0.0, 0.5);
            self.tone(Buf::Pad, st0, 32 * step + step * 4, midi(rm + 12.0 + t[1] as f32), 0, 0.035, 0.9, 1.0, 0.0, 0.5);
            self.tone(Buf::Pad, st0, 32 * step + step * 4, midi(rm + 24.0 + t[2] as f32), 0, 0.03, 0.9, 1.0, 0.0, 0.5);
            for bar in 0..2 {
                if self.rng.randf() < 0.55 {
                    let deg = 7 + (self.rng.randi() % 5) as i32;
                    let pick = (self.rng.randi() as usize % 3) * 4;
                    let st = self.chord_step(c, bar * 16 + pick);
                    self.partials(Buf::Bells, st, step * 18, midi(rm + 24.0 + scale_note(scale, deg) as f32), &bell, 0.07, 0.002, 0.2);
                }
                let st = self.chord_step(c, bar * 16);
                self.tone(Buf::Bass, st, step * 14, midi(rm + ch.root as f32), 0, 0.2, 0.02, 0.3, 0.0, 0.5);
            }
        }
        self.lowpass(Buf::Pad, 1700.0);
        self.lowpass(Buf::Bass, 400.0);
        self.echo(Buf::Mel, step * 3, 0.4, 4);
        self.wind();
        for s in 0..STEPS_PER_BAR * BARS {
            let bs = s % 16;
            if bs % 4 == 0 || bs % 4 == 3 {
                self.jingle(s * step, if bs % 4 == 0 { 1.0 } else { 0.6 });
            }
            if bs == 0 || bs == 8 {
                self.soft_thump(s * step, 0.3, 62.0);
            }
        }
        Some(())
    }

    /// Desert: an oud ostinato with grace notes, a droning pad, a snake-charmer lead and a maqsum darbuka groove. Phrygian dominant.
    fn v_dune(&mut self, chords: &[Chord], rm: f32, scale: &[i32; 7], wave: u32) -> Option<()> {
        let step = self.step;
        for (c, ch) in chords.iter().enumerate() {
            let r = rm + ch.root as f32;
            let st0 = self.chord_step(c, 0);
            for f in [0.0, 7.0] {
                self.tone(Buf::Pad, st0, 32 * step + step * 4, midi(r + 12.0 + f), 1, 0.03, 0.6, 0.8, 0.0, 0.5);
            }
            self.tone(Buf::Bass, st0, 32 * step, midi(r), 0, 0.18, 0.2, 0.4, 0.0, 0.5);
            let mut deg = 0i32;
            for s in (0..32).step_by(2) {
                if self.cancelled() {
                    return None;
                }
                deg = (deg + (self.rng.randi() % 3) as i32 - 1).clamp(-1, 5);
                let note = rm + ch.root as f32 + 12.0 + scale_note(scale, deg) as f32;
                let st = self.chord_step(c, s);
                if s % 8 == 6 {
                    self.tone(Buf::Mel, st - step as i64, (step as f32 * 1.2) as usize, midi(note + 1.0), 1, 0.05, 0.002, 0.03, 18.0, 0.5);
                    // grace note
                }
                self.tone(Buf::Mel, st, step * 3, midi(note), 1, 0.08, 0.003, 0.05, 6.0, 0.5);
            }
        }
        if wave >= 4 {
            for c in 0..chords.len() {
                let mut d = 7 + (self.rng.randi() % 3) as i32;
                for k in 0..3 {
                    d = (d + (self.rng.randi() % 3) as i32 - 1).clamp(6, 10);
                    let st = self.chord_step(c, k * 10 + 4);
                    self.vib_tone(Buf::Mel, st, step * 7, midi(rm + 12.0 + scale_note(scale, d) as f32), 0.045, 0.05, 0.15, 0);
                }
            }
        }
        self.lowpass(Buf::Pad, 600.0);
        self.lowpass(Buf::Mel, 2600.0);
        self.echo(Buf::Mel, step * 3, 0.3, 3);
        for s in 0..STEPS_PER_BAR * BARS {
            let bs = s % 16;
            if bs == 0 || bs == 8 || bs == 10 {
                self.darbuka(s * step, 0);
            }
            if bs == 4 || bs == 6 || bs == 12 || bs == 14 {
                self.darbuka(s * step, 1);
            }
        }
        Some(())
    }

    /// Volcano forge: low-brass swells, taiko, anvil rings and a sub rumble. Phrygian.
    fn v_forge(&mut self, chords: &[Chord], rm: f32, scale: &[i32; 7], wave: u32) -> Option<()> {
        let anvil = [[1.0, 1.0, 10.0], [2.4, 0.6, 12.0], [3.9, 0.4, 14.0], [5.3, 0.3, 16.0]];
        let step = self.step;
        for (c, ch) in chords.iter().enumerate() {
            if self.cancelled() {
                return None;
            }
            let r = rm + ch.root as f32;
            let st0 = self.chord_step(c, 0);
            for f in [0.0, 7.0] {
                self.tone(Buf::Pad, st0, 32 * step + step * 4, midi(r + 12.0 + f) * 0.998, 1, 0.05, 0.35, 0.5, 0.0, 0.5);
                self.tone(Buf::PadWide, st0, 32 * step + step * 4, midi(r + 12.0 + f) * 1.002, 1, 0.05, 0.35, 0.5, 0.0, 0.5);
            }
            for s in (0..32).step_by(4) {
                let st = self.chord_step(c, s);
                self.tone(Buf::Bass, st, step * 3, midi(r), 1, 0.3, 0.01, 0.06, 3.0, 0.5);
            }
            if wave >= 4 {
                let mut deg = 4i32;
                for k in 0..4 {
                    deg = (deg + (self.rng.randi() % 3) as i32 - 1).clamp(2, 7);
                    let st = self.chord_step(c, k * 8 + 2);
                    self.tone(Buf::Mel, st, step * 6, midi(rm + 12.0 + scale_note(scale, deg) as f32), 1, 0.05, 0.03, 0.12, 1.5, 0.5);
                }
            }
        }
        let n = self.n;
        self.tone(Buf::Bass, 0, n - 1, midi(rm - 12.0), 0, 0.12, 0.5, 0.5, 0.0, 0.5); // the sub rumble
        self.lowpass(Buf::Pad, 700.0);
        self.lowpass(Buf::Bass, 650.0);
        self.lowpass(Buf::Mel, 1800.0);
        for v in self.bus[Buf::Bass as usize].iter_mut() {
            *v = (*v * 2.4).tanh() * 0.55;
        }
        for s in 0..STEPS_PER_BAR * BARS {
            let bs = s % 16;
            if bs == 0 {
                self.taiko(s * step, 0.9);
            } else if bs == 6 || bs == 8 || bs == 11 {
                self.taiko(s * step, 0.55);
            }
            if bs == 4 || bs == 12 {
                self.partials(Buf::Drums, self.at(s), step * 5, 880.0, &anvil, 0.07, 0.001, 0.04);
            }
            if bs % 4 == 2 {
                self.hat(s * step, 0.35);
            }
        }
        Some(())
    }

    /// Dungeon crypt: an organ drone, a tolling bell, water drips and a heartbeat. Harmonic minor.
    fn v_crypt(&mut self, chords: &[Chord], rm: f32, wave: u32) -> Option<()> {
        let toll = [[1.0, 1.0, 1.2], [2.0, 0.6, 1.5], [2.76, 0.5, 2.0], [5.4, 0.2, 3.0]];
        let organ = [[1.0, 1.0, 0.0], [2.0, 0.45, 0.0]];
        let step = self.step;
        for (c, ch) in chords.iter().enumerate() {
            if self.cancelled() {
                return None;
            }
            let r = rm + ch.root as f32;
            let st0 = self.chord_step(c, 0);
            for f in [0.0, 7.0] {
                self.partials(Buf::Pad, st0, 32 * step + step * 4, midi(r + 12.0 + f), &organ, 0.04, 0.6, 0.8);
            }
            self.partials(Buf::Bells, st0, step * 40, midi(r + 12.0), &toll, 0.11, 0.003, 0.3);
            self.tone(Buf::Bass, st0, 32 * step, midi(r - 12.0), 0, 0.2, 0.3, 0.5, 0.0, 0.5);
        }
        for _ in 0..10 {
            let st = ((self.rng.randi() as usize % (STEPS_PER_BAR * BARS)) * step) as i64;
            let f = self.rng.randf_range(1500.0, 3300.0);
            self.tone(Buf::Mel, st, step * 4, f, 0, 0.035, 0.001, 0.05, 20.0, 0.5);
        }
        self.lowpass(Buf::Pad, 1200.0);
        self.echo(Buf::Mel, step * 5, 0.45, 4);
        for s in (0..STEPS_PER_BAR * BARS).step_by(16) {
            self.soft_thump(s * step, 0.32, 58.0);
            self.soft_thump((s + 3) * step, 0.22, 58.0);
        }
        if wave >= 8 {
            for s in (0..STEPS_PER_BAR * BARS).step_by(8) {
                self.soft_thump(((s + 8) % (STEPS_PER_BAR * BARS)) * step, 0.18, 52.0);
            }
        }
        Some(())
    }

    /// Farm: a banjo forward-roll, upright-bass pluck, stomp and clap, a harmonica lead.
    fn v_farm(&mut self, chords: &[Chord], rm: f32, scale: &[i32; 7], wave: u32) -> Option<()> {
        let roll = [0usize, 2, 1, 2, 0, 2, 1, 2];
        let step = self.step;
        for (c, ch) in chords.iter().enumerate() {
            if self.cancelled() {
                return None;
            }
            let r = rm + ch.root as f32;
            for s in 0..32 {
                let off = ch.tones[roll[s % 8]];
                let st = self.chord_step(c, s);
                self.tone(Buf::Arp, st, step * 2, midi(rm + 24.0 + off as f32), 2, 0.04, 0.002, 0.03, 15.0, 0.2);
            }
            for s in (0..32).step_by(4) {
                let note = if (s / 4) % 2 == 0 { r } else { r + 7.0 };
                let st = self.chord_step(c, s);
                self.tone(Buf::Bass, st, step * 3, midi(note), 1, 0.3, 0.004, 0.05, 5.0, 0.5);
            }
            if wave >= 4 {
                let mut deg = 7 + (self.rng.randi() % 3) as i32;
                for k in 0..3 {
                    deg = (deg + (self.rng.randi() % 3) as i32 - 1).clamp(5, 10);
                    let st = self.chord_step(c, k * 10 + 2);
                    self.vib_tone(Buf::Mel, st, step * 6, midi(rm + 24.0 + scale_note(scale, deg) as f32), 0.035, 0.02, 0.1, 1);
                }
            }
        }
        self.lowpass(Buf::Bass, 700.0);
        self.lowpass(Buf::Mel, 3800.0);
        self.echo(Buf::Mel, step * 3, 0.25, 2);
        self.drum_pattern(Ctx::Combat, 1);
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g() -> Genome {
        Genome::create(7)
    }

    #[test]
    fn every_mood_and_voice_renders_a_loop_of_the_right_length_at_a_sane_level() {
        let mut cases: Vec<(Ctx, Option<Voice>)> = vec![(Ctx::Garage, None), (Ctx::Combat, None), (Ctx::Boss, None)];
        for v in [Voice::Surf, Voice::Fae, Voice::Snow, Voice::Dune, Voice::Forge, Voice::Crypt, Voice::Farm] {
            cases.push((Ctx::Combat, Some(v)));
        }
        for (ctx, voice) in cases {
            let s = render(ctx, 3, 12, voice, &g(), None).unwrap();
            let want = (loop_seconds(ctx, 12, voice) * RATE as f32) as usize;
            assert!((s.len() as i64 - want as i64).abs() < 300, "{ctx:?} {voice:?}: {} vs {want}", s.len());
            let peak = s.iter().fold(0.0f32, |p, x| p.max(x.abs()));
            let limit = if ctx == Ctx::Garage { 0.5 } else { 0.85 };
            assert!(peak > limit * 0.95 && peak <= limit + 1e-4, "{ctx:?} {voice:?}: peak {peak}");
            assert!(s[0].abs() < 1e-6 && s[s.len() - 1].abs() < 1e-6, "the seam starts and ends at zero");
        }
    }

    #[test]
    fn the_same_genome_and_mood_give_the_same_track_and_a_new_generation_adds_layers() {
        let a = render(Ctx::Combat, 1, 4, None, &g(), None).unwrap();
        assert_eq!(a, render(Ctx::Combat, 1, 4, None, &g(), None).unwrap());
        assert_ne!(a, render(Ctx::Combat, 2, 4, None, &g(), None).unwrap(), "another element, another key");
        let mut later = g();
        later.generation = 4;
        assert_ne!(a, render(Ctx::Combat, 1, 4, None, &later, None).unwrap(), "generation 4 has the orchestra");
    }

    #[test]
    fn a_cancelled_render_stops_and_tiers_and_terrain_voices_map() {
        let stop = AtomicBool::new(true);
        assert!(render(Ctx::Combat, 0, 1, None, &g(), Some(&stop)).is_none());
        assert_eq!((wave_tier(1), wave_tier(3), wave_tier(4), wave_tier(20), wave_tier(99)), (1, 1, 4, 12, 30));
        assert_eq!(Voice::for_terrain("desert"), Some(Voice::Dune));
        assert_eq!(Voice::for_terrain("mat"), None);
        assert!(loop_seconds(Ctx::Garage, 1, None) > loop_seconds(Ctx::Boss, 1, None), "the garage is slow, the boss fast");
    }

    #[test]
    fn the_instruments_are_spread_between_the_ears_and_fold_back_to_the_mono_loop() {
        let s = render_stereo(Ctx::Combat, 1, 12, None, &g(), None).unwrap();
        let m = render(Ctx::Combat, 1, 12, None, &g(), None).unwrap();
        assert_eq!(s.len(), m.len() * 2);
        let apart: f32 = s.as_chunks::<2>().0.iter().map(|f| (f[0] - f[1]).abs()).sum::<f32>() / m.len() as f32;
        let level: f32 = m.iter().map(|v| v.abs()).sum::<f32>() / m.len() as f32;
        assert!(apart > level * 0.1, "the two sides differ: {apart} against {level}");
        assert!(s.iter().all(|v| v.abs() <= 1.0));
    }

    #[test]
    fn a_brought_song_plays_on_the_games_instruments_for_as_long_as_it_lasts() {
        let song = crate::midi::parse(&crate::midi::write(&[(0, 64, 0.0, 2.0), (1, 40, 0.0, 4.0), (9, 36, 2.0, 0.25), (9, 42, 3.0, 0.25)])).unwrap();
        let s = render_song(&song, Ctx::Combat, None).unwrap();
        assert_eq!(s.len(), (song.seconds * RATE as f32) as usize * 2);
        assert!(s.iter().any(|v| v.abs() > 0.5));
    }
}
