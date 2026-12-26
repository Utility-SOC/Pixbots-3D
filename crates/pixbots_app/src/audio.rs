//! Sound. The game's sound effects and music are Pixbots-G's, ported to Rust in the `pixbots_audio` crate (procedural: no audio files); this file
//! opens the audio device (cpal: ALSA, WASAPI or CoreAudio), runs the mixer in the device's callback, and decides which music plays. Major Tom's
//! voice is synthesised here (sine harmonics for the meows, filtered noise for the hiss) and plays through the same mixer.
//!
//! With `--mute`, in a screenshot or a benchmark, or with no audio device, nothing is opened and every call is a quiet no-op. Every cat sound also
//! gets an on-screen subtitle, so the game stays legible without sound. How it *sounds* is not something a test can judge; the shapes are tested.

use pixbots_audio::genome::Genome;
use pixbots_audio::mixer::{Clip, Cmd, Mixer};
use pixbots_audio::music::{Ctx, Voice};
use pixbots_audio::sfx::Sfx;
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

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
    #[cfg(test)]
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

#[cfg(test)]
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
/// Mixer slot of a cat sound (after the twenty sound effects).
fn cat_slot(s: Sound) -> usize {
    pixbots_audio::sfx::ALL.len() + ALL_SOUNDS.iter().position(|x| *x == s).unwrap_or(0)
}

/// Which music to play: the mood, the dominant element (key), the wave tier, the table's voice and the genome's generation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MusicKey {
    pub ctx: Ctx,
    pub synergy: u8,
    pub tier: u32,
    pub voice: Option<Voice>,
    pub gen: u32,
}

/// Picks the loop for the moment, renders it on a background thread when it is not cached (the loop that is playing keeps playing meanwhile, so
/// a mood change never leaves a silent gap: G's `AudioManager`), and keeps the last few loops in memory.
struct MusicDirector {
    genome: Genome,
    path: Option<PathBuf>,
    cache: HashMap<MusicKey, Arc<Vec<f32>>>,
    order: VecDeque<MusicKey>,
    current: Option<MusicKey>,
    /// Brought songs (`config/music/<mood>.mid`), which take the composer's place for their mood: read once, when first wanted.
    songs: HashMap<Ctx, Option<Arc<pixbots_audio::midi::Song>>>,
    pending: Option<(MusicKey, Receiver<Option<Vec<f32>>>, Arc<AtomicBool>)>,
}

const MUSIC_CACHE: usize = 12;

impl MusicDirector {
    fn load() -> MusicDirector {
        let path = crate::warroom::data_dir().map(|d| d.join("music_genome.txt"));
        let genome = path.as_ref().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| Genome::from_line(&t)).unwrap_or_else(|| {
            let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(7);
            Genome::create(seed)
        });
        let d = MusicDirector { genome, path, cache: HashMap::new(), order: VecDeque::new(), current: None, songs: HashMap::new(), pending: None };
        d.save();
        d
    }

    fn save(&self) {
        if let Some(p) = &self.path {
            if let Some(dir) = p.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(p, self.genome.to_line());
        }
    }

    /// Note the furthest wave reached: every eight waves the music gains a layer (and the cached loops are stale).
    fn note_wave(&mut self, wave: u32) {
        if self.genome.note_wave(wave) {
            self.cache.clear();
            self.order.clear();
            self.save();
        }
    }

    /// Ask for the music for this moment; returns a track to crossfade to when one is ready and is not already playing.
    fn want(&mut self, ctx: Ctx, synergy: u8, wave: u32, voice: Option<Voice>) -> Option<Arc<Vec<f32>>> {
        let song = self.songs.entry(ctx).or_insert_with(|| brought_song(ctx)).clone();
        // a brought song is the same whatever the element, wave or table
        let key = if song.is_some() {
            MusicKey { ctx, synergy: 0, tier: 0, voice: None, gen: 0 }
        } else {
            MusicKey {
                ctx,
                synergy,
                tier: pixbots_audio::music::wave_tier(wave),
                voice: if ctx == Ctx::Combat { voice } else { None },
                gen: self.genome.generation,
            }
        };
        // a finished render goes into the cache
        if let Some((k, rx, _)) = &self.pending {
            match rx.try_recv() {
                Ok(Some(samples)) => {
                    let k = *k;
                    self.cache.insert(k, Arc::new(samples));
                    self.order.push_back(k);
                    while self.order.len() > MUSIC_CACHE {
                        if let Some(old) = self.order.pop_front() {
                            self.cache.remove(&old);
                        }
                    }
                    self.pending = None;
                }
                Ok(None) | Err(std::sync::mpsc::TryRecvError::Disconnected) => self.pending = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        if self.current == Some(key) {
            return None;
        }
        if let Some(t) = self.cache.get(&key) {
            self.current = Some(key);
            return Some(t.clone());
        }
        if self.pending.as_ref().map(|p| p.0) != Some(key) {
            if let Some((_, _, stop)) = self.pending.take() {
                stop.store(true, Ordering::Relaxed); // the mood moved on: drop that render
            }
            let (tx, rx) = channel();
            let stop = Arc::new(AtomicBool::new(false));
            let (genome, flag) = (self.genome, stop.clone());
            let spawned = std::thread::Builder::new().name("music".into()).spawn(move || {
                let loop_ = match &song {
                    Some(s) => pixbots_audio::music::render_song(s, key.ctx, Some(&flag)),
                    None => pixbots_audio::music::render_stereo(key.ctx, key.synergy, key.tier, key.voice, &genome, Some(&flag)),
                };
                let _ = tx.send(loop_);
            });
            if spawned.is_ok() {
                self.pending = Some((key, rx, stop));
            }
        }
        None
    }
}

/// `config/music/<mood>.mid` (the game's folder or a mod's), if there is a good one.
fn brought_song(ctx: Ctx) -> Option<Arc<pixbots_audio::midi::Song>> {
    let name = match ctx {
        Ctx::Garage => "garage",
        Ctx::Combat => "combat",
        Ctx::Boss => "boss",
    };
    let path = pixbots_build::modfs::resolve(&format!("config/music/{name}.mid"));
    if std::fs::metadata(&path).ok()?.len() > pixbots_audio::midi::MAX_BYTES as u64 {
        eprintln!("[music] {}: too large, ignored", path.display());
        return None;
    }
    match pixbots_audio::midi::parse(&std::fs::read(&path).ok()?) {
        Ok(mut s) => {
            let made = pixbots_build::modfs::resolve(&format!("config/music/{name}.instruments.json"));
            if std::fs::metadata(&made).is_ok_and(|m| m.len() <= pixbots_audio::instruments::MAX_BYTES as u64) {
                match std::fs::read_to_string(&made).map_err(|e| e.to_string()).and_then(|t| pixbots_audio::instruments::parse(&t)) {
                    Ok(i) => s.instruments = i,
                    Err(e) => eprintln!("[music] {}: {e}; playing on the game's instruments", made.display()),
                }
            }
            Some(Arc::new(s))
        }
        Err(e) => {
            eprintln!("[music] {}: {e}; playing the game's own", path.display());
            None
        }
    }
}

impl Drop for MusicDirector {
    fn drop(&mut self) {
        if let Some((_, _, stop)) = &self.pending {
            stop.store(true, Ordering::Relaxed);
        }
    }
}

pub struct Audio {
    tx: Option<Sender<Cmd>>,
    _stream: Option<cpal::Stream>,
    music: Option<MusicDirector>,
}

fn open_stream(rx: Receiver<Cmd>) -> Result<cpal::Stream, String> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    let host = cpal::default_host();
    let device = host.default_output_device().ok_or("no audio output device")?;
    let config = device.default_output_config().map_err(|e| e.to_string())?;
    let rate = config.sample_rate().0;
    let channels = config.channels() as usize;
    let mixer = Mixer::new(rate);
    let err = |e| eprintln!("[audio] stream error: {e}");
    fn run<T: cpal::SizedSample + cpal::FromSample<f32>>(
        device: &cpal::Device,
        cfg: &cpal::StreamConfig,
        mut mixer: Mixer,
        rx: Receiver<Cmd>,
        channels: usize,
        err: impl FnMut(cpal::StreamError) + Send + 'static,
    ) -> Result<cpal::Stream, cpal::BuildStreamError> {
        let mut stereo: Vec<f32> = Vec::with_capacity(8192);
        device.build_output_stream(
            cfg,
            move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
                while let Ok(c) = rx.try_recv() {
                    mixer.handle(c);
                }
                let frames = data.len() / channels.max(1);
                stereo.resize(frames * 2, 0.0);
                mixer.render_stereo(&mut stereo);
                for (f, v) in data.chunks_mut(channels.max(1)).zip(stereo.chunks_exact(2)) {
                    match f {
                        [one] => *one = T::from_sample((v[0] + v[1]) * 0.5),
                        // left and right go to the front pair; any more speakers stay quiet
                        _ => {
                            for (i, s) in f.iter_mut().enumerate() {
                                *s = T::from_sample(v.get(i).copied().unwrap_or(0.0));
                            }
                        }
                    }
                }
            },
            err,
            None,
        )
    }
    let cfg: cpal::StreamConfig = config.clone().into();
    let stream = match config.sample_format() {
        cpal::SampleFormat::F32 => run::<f32>(&device, &cfg, mixer, rx, channels, err),
        cpal::SampleFormat::I16 => run::<i16>(&device, &cfg, mixer, rx, channels, err),
        cpal::SampleFormat::U16 => run::<u16>(&device, &cfg, mixer, rx, channels, err),
        f => return Err(format!("unsupported sample format {f:?}")),
    }
    .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    println!("[audio] {} Hz, {} channel(s), {:?}", rate, channels, config.sample_format());
    Ok(stream)
}

impl Audio {
    /// Open the audio device (unless `muted`). The sound effects render on a background thread and arrive in the mixer when ready.
    pub fn new(muted: bool) -> Self {
        if muted {
            return Self { tx: None, _stream: None, music: None };
        }
        let (tx, rx) = channel();
        let stream = match open_stream(rx) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("[audio] off: {e}");
                return Self { tx: None, _stream: None, music: None };
            }
        };
        for s in ALL_SOUNDS {
            let samples: Vec<f32> = synth(s).iter().map(|v| *v as f32 / i16::MAX as f32).collect();
            let _ = tx.send(Cmd::Register(cat_slot(s), Clip { samples: Arc::new(samples), min_interval: 0.2, base_db: -2.0, heavy: false }));
        }
        let bank = tx.clone();
        let _ = std::thread::Builder::new().name("sfx".into()).spawn(move || {
            for id in pixbots_audio::sfx::ALL {
                if bank.send(Cmd::Register(id.index(), Clip::sfx(id))).is_err() {
                    return;
                }
            }
        });
        // master volume from PIXBOTS3D_VOLUME (0 to 1) until the settings page has sliders
        if let Some(v) = std::env::var("PIXBOTS3D_VOLUME").ok().and_then(|v| v.parse::<f32>().ok()) {
            let _ = tx.send(Cmd::Volumes { master: v.clamp(0.0, 1.0), music: 0.6, sfx: 0.9 });
        }
        Self { tx: Some(tx), _stream: Some(stream), music: Some(MusicDirector::load()) }
    }

    pub fn available(&self) -> bool {
        self.tx.is_some()
    }

    fn send(&self, c: Cmd) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(c);
        }
    }

    /// One of Major Tom's sounds.
    pub fn play(&mut self, s: Sound) {
        self.send(Cmd::Play { clip: cat_slot(s), gain_db: 0.0, distance: None });
    }

    /// A sound effect `distance` metres from the listener (None: not spatial), `gain_db` above its base level.
    pub fn sfx(&self, id: Sfx, gain_db: f32, distance: Option<f32>) {
        self.send(Cmd::Play { clip: id.index(), gain_db, distance });
    }

    /// A sound effect from a direction: `bearing` in radians from where the listener faces (positive to the right).
    pub fn sfx_from(&self, id: Sfx, gain_db: f32, distance: f32, bearing: f32) {
        self.send(Cmd::PlayFrom { clip: id.index(), gain_db, distance, bearing });
    }

    /// Linear volumes, 0 to 1.
    pub fn set_volumes(&self, master: f32, music: f32, sfx: f32) {
        self.send(Cmd::Volumes { master, music, sfx });
    }

    #[cfg(test)]
    #[allow(dead_code)]
    pub fn set_hearing_range(&self, metres: f32) {
        self.send(Cmd::HearingRange(metres));
    }

    /// Call every frame with the moment's mood: the music follows (crossfading, rendering new loops in the background).
    pub fn music(&mut self, ctx: Ctx, synergy: u8, wave: u32, voice: Option<Voice>) {
        let Some(d) = self.music.as_mut() else { return };
        d.note_wave(wave);
        if let Some(track) = d.want(ctx, synergy, wave, voice) {
            println!(
                "[music] {:?} loop, element {synergy}, wave tier {}, voice {}, generation {} ({:.1} s)",
                ctx,
                pixbots_audio::music::wave_tier(wave),
                voice.map_or("synthwave", |v| v.name()),
                d.genome.generation,
                track.len() as f32 / 2.0 / pixbots_audio::RATE as f32
            );
            self.send(Cmd::MusicStereo(track));
        }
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
    fn a_muted_audio_opens_nothing_and_every_call_is_a_quiet_no_op() {
        let mut a = Audio::new(true);
        assert!(!a.available());
        a.play(Sound::Hiss);
        a.sfx(Sfx::Boom, 0.0, Some(10.0));
        a.music(Ctx::Combat, 1, 5, None);
        assert!(a.music.is_none());
    }

    #[test]
    fn the_music_director_renders_in_the_background_then_plays_and_does_not_restart_the_same_loop() {
        let mut d = MusicDirector {
            genome: Genome::create(3),
            path: None,
            cache: HashMap::new(),
            order: VecDeque::new(),
            current: None,
            songs: HashMap::new(),
            pending: None,
        };
        assert!(d.want(Ctx::Garage, 2, 1, None).is_none(), "nothing ready yet: the render starts");
        let mut got = None;
        for _ in 0..400 {
            if let Some(t) = d.want(Ctx::Garage, 2, 1, None) {
                got = Some(t);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let t = got.expect("rendered within 4 s");
        assert!(t.len() > 22_050 * 10, "a loop of many seconds");
        assert!(d.want(Ctx::Garage, 2, 1, None).is_none(), "already playing: no restart");
        assert!(d.want(Ctx::Garage, 2, 3, None).is_none(), "waves 1 to 3 share a tier: the same loop");
        d.note_wave(8);
        assert_eq!(d.genome.generation, 1, "wave 8 grows the music");
        assert!(d.cache.is_empty(), "and the old loops are stale");
    }
}
