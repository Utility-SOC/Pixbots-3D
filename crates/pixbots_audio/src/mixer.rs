//! The mixer: Pixbots-G's playback rules (`SfxManager.gd`, `AudioManager.gd`) with no device attached. The app's audio callback owns a [`Mixer`],
//! feeds it [`Cmd`]s from the game thread and asks it for samples.
//!
//! - Sound effects play on a fixed pool of [`POOL_SIZE`] voices. The same sound cannot restart within its minimum interval (a machine gun is a
//!   handful of voices, not a hundred), a far sound is quieter (quadratic falloff to [`Mixer::hearing_range`]) and too far is dropped, and when every
//!   voice is busy the new sound takes the quietest voice if it is at least 3 dB louder, else it is dropped. Each play gets a small pitch jitter.
//! - Heavy sounds (explosions, deaths) duck the music by about 9 dB and it swells back within about a second (G measured this on its compressor).
//! - Music is one looping track at a time; a new track crossfades in over [`CROSSFADE_SECONDS`] with equal-power curves, so there is never a dip.

use crate::rng::Rng;
use crate::RATE;
use std::sync::Arc;

pub const POOL_SIZE: usize = 20;
pub const PITCH_JITTER: f32 = 0.07;
pub const CROSSFADE_SECONDS: f32 = 1.8;
/// The music level while a heavy sound has just played (about -9 dB), and how fast it comes back.
pub const DUCK_FLOOR: f32 = 0.355;
pub const DUCK_RELEASE_SECONDS: f32 = 0.35;

/// A sound the mixer can play.
#[derive(Clone, Debug)]
pub struct Clip {
    pub samples: Arc<Vec<f32>>,
    pub min_interval: f64,
    pub base_db: f32,
    pub heavy: bool,
}

impl Clip {
    /// A clip of one of the procedural sound effects.
    pub fn sfx(id: crate::sfx::Sfx) -> Clip {
        Clip { samples: Arc::new(crate::sfx::render(id)), min_interval: id.min_interval(), base_db: id.base_db(), heavy: id.heavy() }
    }
}

/// What the game asks of the mixer.
#[derive(Clone, Debug)]
pub enum Cmd {
    /// Put a clip in slot `id` (the sound effects use `Sfx::index`; the game adds its own after them).
    Register(usize, Clip),
    /// Play clip `clip`, `gain_db` louder or quieter than its base level, `distance` metres from the listener (None: not spatial).
    Play { clip: usize, gain_db: f32, distance: Option<f32> },
    /// As `Play`, from a direction: `bearing` in radians from where the listener faces (0 ahead, positive to the right, pi behind).
    PlayFrom { clip: usize, gain_db: f32, distance: f32, bearing: f32 },
    /// Crossfade to this looping track (None: fade the music out).
    Music(Option<Arc<Vec<f32>>>),
    /// The same for a stereo loop (samples interleaved left, right).
    MusicStereo(Arc<Vec<f32>>),
    /// Linear volumes, 0 to 1.
    Volumes { master: f32, music: f32, sfx: f32 },
    /// How far sound carries (metres).
    HearingRange(f32),
}

#[derive(Clone, Debug)]
struct Voice {
    samples: Arc<Vec<f32>>,
    pos: f64,
    rate: f64,
    gain: f32,
    db: f32,
    /// Where it comes from: the two ears' gains, how much later (in clip samples) the far ear hears it, and the dulling of a sound behind.
    pan: [f32; 2],
    lag: [f64; 2],
    dull: f32,
    low: [f32; 2],
}

#[derive(Clone, Debug)]
struct Track {
    samples: Arc<Vec<f32>>,
    pos: f64,
    stereo: bool,
}

/// The most the far ear lags the near one (a head's width), in seconds.
pub const EAR_LAG: f32 = 0.00065;

/// What a direction does to a sound: ear gains (1, 1 dead ahead), ear lags in seconds, and the share of the highs lost from behind.
pub fn direction(bearing: f32) -> ([f32; 2], [f32; 2], f32) {
    let (side, front) = (bearing.sin(), bearing.cos());
    let a = (side + 1.0) * std::f32::consts::FRAC_PI_4;
    let behind = (-front).max(0.0);
    let level = std::f32::consts::SQRT_2 * (1.0 - 0.2 * behind);
    ([a.cos() * level, a.sin() * level], [side.max(0.0) * EAR_LAG, (-side).max(0.0) * EAR_LAG], behind * 0.85)
}

pub struct Mixer {
    step: f64,
    out_rate: f32,
    clips: Vec<Option<Clip>>,
    last_play: Vec<f64>,
    voices: Vec<Option<Voice>>,
    now: f64,
    rng: Rng,
    music: Option<Track>,
    fading: Option<Track>,
    xf: f32,
    duck: f32,
    duck_k: f32,
    pub master: f32,
    pub music_volume: f32,
    pub sfx_volume: f32,
    pub hearing_range: f32,
    /// Counters, for tests and the debug line.
    pub played: u64,
    pub dropped: u64,
}

fn db_to_lin(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// Attenuation 1 at the listener to 0 at `range` (quadratic falloff, G's `attenuation`).
pub fn attenuation(distance: f32, range: f32) -> f32 {
    let x = (1.0 - distance / range).clamp(0.0, 1.0);
    x * x
}

impl Mixer {
    /// A mixer producing mono samples at `out_rate` Hz (the device's rate; clips are resampled from [`RATE`]).
    pub fn new(out_rate: u32) -> Mixer {
        let out_rate = out_rate.max(8000) as f32;
        Mixer {
            step: RATE as f64 / out_rate as f64,
            out_rate,
            clips: Vec::new(),
            last_play: Vec::new(),
            voices: vec![None; POOL_SIZE],
            now: 0.0,
            rng: Rng::new(0x5f3),
            music: None,
            fading: None,
            xf: 1.0,
            duck: 1.0,
            duck_k: 1.0 - (-1.0 / (DUCK_RELEASE_SECONDS * out_rate)).exp(),
            master: 0.8,
            music_volume: 0.6,
            sfx_volume: 0.9,
            hearing_range: 700.0,
            played: 0,
            dropped: 0,
        }
    }

    /// A mixer with every procedural sound effect registered (slots `Sfx::index`).
    pub fn with_sfx(out_rate: u32) -> Mixer {
        let mut m = Mixer::new(out_rate);
        for id in crate::sfx::ALL {
            m.handle(Cmd::Register(id.index(), Clip::sfx(id)));
        }
        m
    }

    /// Seconds of audio rendered so far (the mixer's clock).
    pub fn now(&self) -> f64 {
        self.now
    }

    pub fn voices_busy(&self) -> usize {
        self.voices.iter().filter(|v| v.is_some()).count()
    }

    /// The music's current duck level (1 = not ducked).
    pub fn duck_level(&self) -> f32 {
        self.duck
    }

    pub fn handle(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::Register(id, clip) => {
                if self.clips.len() <= id {
                    self.clips.resize(id + 1, None);
                    self.last_play.resize(id + 1, -10.0);
                }
                self.clips[id] = Some(clip);
            }
            Cmd::Play { clip, gain_db, distance } => {
                self.play(clip, gain_db, distance);
            }
            Cmd::PlayFrom { clip, gain_db, distance, bearing } => {
                self.play_from(clip, gain_db, distance, bearing);
            }
            Cmd::MusicStereo(samples) => self.crossfade(Some(samples), true),
            Cmd::Music(track) => self.crossfade(track, false),
            Cmd::Volumes { master, music, sfx } => {
                self.master = master.clamp(0.0, 1.0);
                self.music_volume = music.clamp(0.0, 1.0);
                self.sfx_volume = sfx.clamp(0.0, 1.0);
            }
            Cmd::HearingRange(r) => self.hearing_range = r.max(1.0),
        }
    }

    fn crossfade(&mut self, track: Option<Arc<Vec<f32>>>, stereo: bool) {
        let same = match (&self.music, &track) {
            (Some(a), Some(b)) => Arc::ptr_eq(&a.samples, b),
            (None, None) => true,
            _ => false,
        };
        if same {
            return;
        }
        self.fading = self.music.take();
        self.music = track.map(|samples| Track { samples, pos: 0.0, stereo });
        self.xf = 0.0;
    }

    /// `play`, placed: see [`Cmd::PlayFrom`].
    pub fn play_from(&mut self, clip: usize, gain_db: f32, distance: f32, bearing: f32) -> bool {
        let Some(slot) = self.start(clip, gain_db, Some(distance)) else { return false };
        let (pan, lag, dull) = direction(bearing);
        if let Some(v) = self.voices[slot].as_mut() {
            (v.pan, v.dull) = (pan, dull);
            v.lag = [(lag[0] * RATE as f32) as f64, (lag[1] * RATE as f32) as f64];
        }
        true
    }

    /// Start a sound if the rules allow it. True when it started.
    pub fn play(&mut self, clip: usize, gain_db: f32, distance: Option<f32>) -> bool {
        self.start(clip, gain_db, distance).is_some()
    }

    /// Start a sound on a voice, centred; the voice it took.
    fn start(&mut self, clip: usize, gain_db: f32, distance: Option<f32>) -> Option<usize> {
        let Some(Some(c)) = self.clips.get(clip).cloned() else { return None };
        if self.now - self.last_play[clip] < c.min_interval {
            self.dropped += 1;
            return None;
        }
        let mut db = c.base_db + gain_db;
        if let Some(d) = distance {
            let att = attenuation(d, self.hearing_range);
            if att <= 0.003 {
                self.dropped += 1;
                return None;
            }
            db += 20.0 * att.log10();
        }
        // a free voice, or the quietest busy one if this sound is louder than it by 3 dB
        let slot = match self.voices.iter().position(|v| v.is_none()) {
            Some(i) => Some(i),
            None => {
                let (i, q) =
                    self.voices
                        .iter()
                        .enumerate()
                        .map(|(i, v)| (i, v.as_ref().map_or(-1000.0, |v| v.db)))
                        .fold((0, f32::MAX), |a, b| if b.1 < a.1 { b } else { a });
                if db > q + 3.0 {
                    Some(i)
                } else {
                    None
                }
            }
        };
        let Some(slot) = slot else {
            self.dropped += 1;
            return None;
        };
        let jitter = 1.0 + self.rng.randf_range(-PITCH_JITTER, PITCH_JITTER) as f64;
        self.voices[slot] = Some(Voice {
            samples: c.samples.clone(),
            pos: 0.0,
            rate: self.step * jitter,
            gain: db_to_lin(db),
            db,
            pan: [1.0, 1.0],
            lag: [0.0; 2],
            dull: 0.0,
            low: [0.0; 2],
        });
        self.last_play[clip] = self.now;
        if c.heavy {
            self.duck = self.duck.min(DUCK_FLOOR);
        }
        self.played += 1;
        Some(slot)
    }

    fn track_sample(t: &mut Track, step: f64) -> [f32; 2] {
        let ch = if t.stereo { 2 } else { 1 };
        let n = t.samples.len() / ch;
        if n == 0 {
            return [0.0; 2];
        }
        let i = t.pos as usize % n;
        let f = (t.pos - t.pos.floor()) as f32;
        let at = |c: usize| {
            let (a, b) = (t.samples[i * ch + c], t.samples[(i + 1) % n * ch + c]);
            a + (b - a) * f
        };
        let out = if t.stereo { [at(0), at(1)] } else { [at(0); 2] };
        t.pos += step;
        if t.pos >= n as f64 {
            t.pos -= n as f64;
        }
        out
    }

    /// One ear of one voice at `pos` clip samples (silence before the start and after the end).
    fn voice_sample(samples: &[f32], pos: f64) -> f32 {
        if pos < 0.0 {
            return 0.0;
        }
        let i = pos as usize;
        let Some(a) = samples.get(i) else { return 0.0 };
        a + (samples.get(i + 1).copied().unwrap_or(0.0) - a) * (pos - i as f64) as f32
    }

    /// The next frame: left and right.
    fn frame(&mut self) -> [f32; 2] {
        let mut sfx = [0.0f32; 2];
        for slot in &mut self.voices {
            let Some(v) = slot.as_mut() else { continue };
            if v.pos - v.lag[0].max(v.lag[1]) >= v.samples.len() as f64 {
                *slot = None;
                continue;
            }
            for ear in 0..2 {
                let x = Mixer::voice_sample(&v.samples, v.pos - v.lag[ear]) * v.gain * v.pan[ear];
                v.low[ear] += (x - v.low[ear]) * 0.12;
                sfx[ear] += x + (v.low[ear] - x) * v.dull;
            }
            v.pos += v.rate;
        }
        // music: the new track fades up as the old one fades down, equal power
        if self.xf < 1.0 {
            self.xf = (self.xf + 1.0 / (CROSSFADE_SECONDS * self.out_rate)).min(1.0);
            if self.xf >= 1.0 {
                self.fading = None;
            }
        }
        let mut music = [0.0f32; 2];
        for (track, gain) in
            [(&mut self.music, (self.xf * std::f32::consts::FRAC_PI_2).sin()), (&mut self.fading, (self.xf * std::f32::consts::FRAC_PI_2).cos())]
        {
            if let Some(t) = track {
                let s = Mixer::track_sample(t, self.step);
                music = [music[0] + s[0] * gain, music[1] + s[1] * gain];
            }
        }
        self.duck += (1.0 - self.duck) * self.duck_k;
        self.now += 1.0 / self.out_rate as f64;
        // a soft limit: a pile-up never clips harshly
        [0, 1].map(|c| (self.master * (self.sfx_volume * sfx[c] + self.music_volume * music[c] * self.duck)).tanh())
    }

    /// Fill `out` with mono samples at the output rate (the two ears averaged).
    pub fn render(&mut self, out: &mut [f32]) {
        for o in out.iter_mut() {
            let [l, r] = self.frame();
            *o = (l + r) * 0.5;
        }
    }

    /// Fill `out` with interleaved left, right frames at the output rate.
    pub fn render_stereo(&mut self, out: &mut [f32]) {
        for o in out.as_chunks_mut::<2>().0 {
            o.copy_from_slice(&self.frame());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sfx::Sfx;

    fn rms(v: &[f32]) -> f32 {
        (v.iter().map(|x| x * x).sum::<f32>() / v.len().max(1) as f32).sqrt()
    }

    #[test]
    fn silence_until_something_plays_then_the_sound_and_then_silence_again() {
        let mut m = Mixer::with_sfx(44_100);
        let mut buf = vec![0.0f32; 4410];
        m.render(&mut buf);
        assert_eq!(rms(&buf), 0.0);
        assert!(m.play(Sfx::Boom.index(), 0.0, None));
        m.render(&mut buf);
        assert!(rms(&buf) > 0.05, "the boom is heard");
        let mut long = vec![0.0f32; 44_100];
        m.render(&mut long);
        m.render(&mut buf);
        assert!(rms(&buf) < 1e-4 && m.voices_busy() == 0, "and it ends");
    }

    #[test]
    fn the_same_sound_is_rate_limited_and_far_sounds_are_quieter_or_dropped() {
        let mut m = Mixer::with_sfx(44_100);
        let k = Sfx::Kinetic.index();
        assert!(m.play(k, 0.0, None));
        assert!(!m.play(k, 0.0, None), "a second kinetic in the same instant is dropped");
        let mut buf = vec![0.0f32; 44_100 / 10];
        m.render(&mut buf); // 0.1 s later: past the 0.05 s interval
        assert!(m.play(k, 0.0, None));
        assert!(!m.play(Sfx::Ice.index(), 0.0, Some(m.hearing_range * 1.01)), "out of earshot");
        assert!(attenuation(0.0, 700.0) == 1.0 && attenuation(350.0, 700.0) == 0.25 && attenuation(800.0, 700.0) == 0.0);
    }

    #[test]
    fn a_full_pool_drops_quiet_sounds_and_steals_for_loud_ones() {
        let mut m = Mixer::with_sfx(44_100);
        let mut buf = vec![0.0f32; 44_100 / 10];
        // fill every voice with quiet, distant sounds (each a different clip or a moment later, to pass the rate limit)
        let mut n = 0;
        while m.voices_busy() < POOL_SIZE {
            for id in [Sfx::Fire, Sfx::Ice, Sfx::Vortex, Sfx::Poison, Sfx::Vampiric, Sfx::Clang, Sfx::Death, Sfx::Pickup] {
                m.play(id.index(), -20.0, None);
            }
            m.render(&mut buf[..441 * 2]);
            n += 1;
            assert!(n < 50);
        }
        let dropped = m.dropped;
        assert!(!m.play(Sfx::Hit.index(), -20.0, None), "as quiet as the rest: dropped");
        assert!(m.dropped > dropped);
        assert!(m.play(Sfx::DeathBoss.index(), 6.0, None), "much louder: takes the quietest voice");
    }

    #[test]
    fn an_explosion_ducks_the_music_about_9_db_and_it_comes_back_within_a_second() {
        let mut m = Mixer::with_sfx(44_100);
        m.handle(Cmd::Music(Some(Arc::new(vec![0.5; 22_050]))));
        let mut buf = vec![0.0f32; 44_100 * 2];
        m.render(&mut buf); // the crossfade in is done
        assert!((m.duck_level() - 1.0).abs() < 1e-3);
        m.play(Sfx::Boom.index(), 0.0, None);
        assert!((20.0 * m.duck_level().log10() + 9.0).abs() < 0.5, "about -9 dB: {}", m.duck_level());
        let mut sec = vec![0.0f32; 44_100];
        m.render(&mut sec);
        assert!(m.duck_level() > 0.94, "back within a second: {}", m.duck_level());
        m.play(Sfx::Kinetic.index(), 0.0, None);
        assert!(m.duck_level() > 0.94, "a gunshot does not duck");
    }

    #[test]
    fn music_crossfades_with_equal_power_and_never_dips() {
        let mut m = Mixer::new(22_050);
        m.handle(Cmd::Volumes { master: 1.0, music: 1.0, sfx: 1.0 });
        m.handle(Cmd::Music(Some(Arc::new(vec![0.3; 1000]))));
        let mut buf = vec![0.0f32; (22_050.0 * CROSSFADE_SECONDS) as usize + 10];
        m.render(&mut buf);
        let steady = buf[buf.len() - 1];
        assert!((steady - 0.3f32.tanh()).abs() < 1e-3);
        // a second identical-level track: the sum through the fade stays at least the steady level's (equal power, correlated: it bulges, never dips)
        m.handle(Cmd::Music(Some(Arc::new(vec![0.3; 1000]))));
        m.render(&mut buf);
        assert!(buf.iter().all(|v| *v >= steady - 1e-3), "no dip in the crossfade");
        // the same track again is not restarted
        let t = Arc::new(vec![0.1; 10]);
        m.handle(Cmd::Music(Some(t.clone())));
        m.handle(Cmd::Music(Some(t)));
        assert!(m.xf < 0.01);
    }

    #[test]
    fn a_sound_is_heard_from_its_side_first_and_louder_in_that_ear_and_duller_from_behind() {
        let play = |bearing: f32| {
            let mut m = Mixer::with_sfx(44_100);
            assert!(m.play_from(Sfx::Kinetic.index(), 0.0, 5.0, bearing));
            let mut buf = vec![0.0f32; 4410 * 2];
            m.render_stereo(&mut buf);
            let ear = |c: usize| buf.iter().skip(c).step_by(2).copied().collect::<Vec<f32>>();
            (ear(0), ear(1))
        };
        let highs = |v: &[f32]| v.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f32>();
        let first = |v: &[f32]| v.iter().position(|x| x.abs() > 1e-5).unwrap_or(usize::MAX);
        let (l, r) = play(std::f32::consts::FRAC_PI_2);
        assert!(rms(&r) > rms(&l) * 4.0 && first(&r) <= first(&l));
        let (al, ar) = play(0.0);
        assert!((rms(&al) - rms(&ar)).abs() < 1e-6);
        let (bl, _) = play(std::f32::consts::PI);
        assert!(highs(&bl) / rms(&bl) < highs(&al) / rms(&al) * 0.7, "behind is duller");
    }
}
