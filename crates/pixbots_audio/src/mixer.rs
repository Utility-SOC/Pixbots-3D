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
    /// Crossfade to this looping track (None: fade the music out).
    Music(Option<Arc<Vec<f32>>>),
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
}

#[derive(Clone, Debug)]
struct Track {
    samples: Arc<Vec<f32>>,
    pos: f64,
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
            Cmd::Music(track) => {
                let same = match (&self.music, &track) {
                    (Some(a), Some(b)) => Arc::ptr_eq(&a.samples, b),
                    (None, None) => true,
                    _ => false,
                };
                if same {
                    return;
                }
                self.fading = self.music.take();
                self.music = track.map(|samples| Track { samples, pos: 0.0 });
                self.xf = 0.0;
            }
            Cmd::Volumes { master, music, sfx } => {
                self.master = master.clamp(0.0, 1.0);
                self.music_volume = music.clamp(0.0, 1.0);
                self.sfx_volume = sfx.clamp(0.0, 1.0);
            }
            Cmd::HearingRange(r) => self.hearing_range = r.max(1.0),
        }
    }

    /// Start a sound if the rules allow it. True when it started.
    pub fn play(&mut self, clip: usize, gain_db: f32, distance: Option<f32>) -> bool {
        let Some(Some(c)) = self.clips.get(clip).cloned() else { return false };
        if self.now - self.last_play[clip] < c.min_interval {
            self.dropped += 1;
            return false;
        }
        let mut db = c.base_db + gain_db;
        if let Some(d) = distance {
            let att = attenuation(d, self.hearing_range);
            if att <= 0.003 {
                self.dropped += 1;
                return false;
            }
            db += 20.0 * att.log10();
        }
        // a free voice, or the quietest busy one if this sound is louder than it by 3 dB
        let slot = match self.voices.iter().position(|v| v.is_none()) {
            Some(i) => Some(i),
            None => {
                let (i, q) = self.voices.iter().enumerate().map(|(i, v)| (i, v.as_ref().map_or(-1000.0, |v| v.db))).fold((0, f32::MAX), |a, b| if b.1 < a.1 { b } else { a });
                if db > q + 3.0 {
                    Some(i)
                } else {
                    None
                }
            }
        };
        let Some(slot) = slot else {
            self.dropped += 1;
            return false;
        };
        let jitter = 1.0 + self.rng.randf_range(-PITCH_JITTER, PITCH_JITTER) as f64;
        self.voices[slot] = Some(Voice { samples: c.samples.clone(), pos: 0.0, rate: self.step * jitter, gain: db_to_lin(db), db });
        self.last_play[clip] = self.now;
        if c.heavy {
            self.duck = self.duck.min(DUCK_FLOOR);
        }
        self.played += 1;
        true
    }

    fn track_sample(t: &mut Track, step: f64) -> f32 {
        let n = t.samples.len();
        if n == 0 {
            return 0.0;
        }
        let i = t.pos as usize % n;
        let f = (t.pos - t.pos.floor()) as f32;
        let a = t.samples[i];
        let b = t.samples[(i + 1) % n];
        t.pos += step;
        if t.pos >= n as f64 {
            t.pos -= n as f64;
        }
        a + (b - a) * f
    }

    /// Fill `out` with mono samples at the output rate.
    pub fn render(&mut self, out: &mut [f32]) {
        let xf_step = 1.0 / (CROSSFADE_SECONDS * self.out_rate);
        for o in out.iter_mut() {
            let mut sfx = 0.0f32;
            for v in self.voices.iter_mut() {
                let Some(voice) = v else { continue };
                let n = voice.samples.len();
                let i = voice.pos as usize;
                if i + 1 >= n {
                    *v = None;
                    continue;
                }
                let f = (voice.pos - i as f64) as f32;
                sfx += (voice.samples[i] + (voice.samples[i + 1] - voice.samples[i]) * f) * voice.gain;
                voice.pos += voice.rate;
            }
            let mut music = 0.0f32;
            if self.xf < 1.0 {
                self.xf = (self.xf + xf_step).min(1.0);
            }
            let a = self.xf * std::f32::consts::FRAC_PI_2;
            if let Some(t) = self.music.as_mut() {
                music += Self::track_sample(t, self.step) * a.sin();
            }
            if let Some(t) = self.fading.as_mut() {
                music += Self::track_sample(t, self.step) * a.cos();
            }
            if self.xf >= 1.0 {
                self.fading = None;
            }
            self.duck += (1.0 - self.duck) * self.duck_k;
            let mix = self.master * (self.sfx_volume * sfx + self.music_volume * music * self.duck);
            *o = mix.tanh(); // a soft limit: a pile-up never clips harshly
            self.now += 1.0 / self.out_rate as f64;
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
}
