//! Procedural sound effects, ported from Pixbots-G's `SfxSynth.gd`. Every sound is a short mono clip rendered once from a fixed seed (the id's
//! hash), so the bank is deterministic. Recipes are built from a few primitives: exponential envelopes, swept sines, filtered noise, partials.

use crate::rng::{hash, Rng};
use crate::RATE;
use std::f32::consts::TAU;

/// The twenty sounds, in G's order. The first ten are the shot sounds of the ten synergies (see [`Sfx::for_element`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sfx {
    Kinetic,
    Pierce,
    Fire,
    Ice,
    Lightning,
    Poison,
    Explosive,
    Vortex,
    Vampiric,
    Raw,
    Hit,
    MechHit,
    Clang,
    Boom,
    BoomSmall,
    Death,
    DeathBoss,
    Pickup,
    MineBlip,
    Charge,
    /// A wave begins (two rising notes) and ends (three, resolving): the table's own stings.
    WaveStart,
    WaveClear,
    /// A quiet tick for a button.
    Click,
    /// A kill confirmed: two quick rising ticks.
    Confirm,
    /// A cloaked bot nearby: a low, wavering hum (the report: cloaks hide who, never that someone is there).
    CloakHum,
    /// The sub-bass layer under a heavy blast near the player: a swept sine felt more than heard.
    Sub,
    /// A kill's own sting: a bright, falling chime over a thump, different from every other sound.
    KillSting,
    /// The crate reveal (the report, item 14: one sound per tier): a soft tick for Common, rising chimes for Uncommon and Rare, a fanfare
    /// over a thump for Legendary, a whole chord swelling with sparkle for Mythic.
    RevealCommon,
    RevealUncommon,
    RevealRare,
    RevealLegendary,
    RevealMythic,
    /// An enemy vehicle within earshot: a diesel's lope and track clatter, so a tank behind a wall can be placed by ear.
    Engine,
}

pub const ALL: [Sfx; 33] = [
    Sfx::Kinetic,
    Sfx::Pierce,
    Sfx::Fire,
    Sfx::Ice,
    Sfx::Lightning,
    Sfx::Poison,
    Sfx::Explosive,
    Sfx::Vortex,
    Sfx::Vampiric,
    Sfx::Raw,
    Sfx::Hit,
    Sfx::MechHit,
    Sfx::Clang,
    Sfx::Boom,
    Sfx::BoomSmall,
    Sfx::Death,
    Sfx::DeathBoss,
    Sfx::Pickup,
    Sfx::MineBlip,
    Sfx::Charge,
    Sfx::WaveStart,
    Sfx::WaveClear,
    Sfx::Click,
    Sfx::Confirm,
    Sfx::CloakHum,
    Sfx::Sub,
    Sfx::KillSting,
    Sfx::RevealCommon,
    Sfx::RevealUncommon,
    Sfx::RevealRare,
    Sfx::RevealLegendary,
    Sfx::RevealMythic,
    Sfx::Engine,
];

impl Sfx {
    /// The crate reveal's sound for a rarity (0 Common .. 4 Mythic).
    pub fn reveal(rarity: u8) -> Sfx {
        [Sfx::RevealCommon, Sfx::RevealUncommon, Sfx::RevealRare, Sfx::RevealLegendary, Sfx::RevealMythic][rarity.min(4) as usize]
    }

    pub fn index(self) -> usize {
        ALL.iter().position(|s| *s == self).unwrap_or(0)
    }

    pub fn name(self) -> &'static str {
        match self {
            Sfx::Kinetic => "kinetic",
            Sfx::Pierce => "pierce",
            Sfx::Fire => "fire",
            Sfx::Ice => "ice",
            Sfx::Lightning => "lightning",
            Sfx::Poison => "poison",
            Sfx::Explosive => "explosive",
            Sfx::Vortex => "vortex",
            Sfx::Vampiric => "vampiric",
            Sfx::Raw => "raw",
            Sfx::Hit => "hit",
            Sfx::MechHit => "mech_hit",
            Sfx::Clang => "clang",
            Sfx::Boom => "boom",
            Sfx::BoomSmall => "boom_small",
            Sfx::Death => "death",
            Sfx::DeathBoss => "death_boss",
            Sfx::Pickup => "pickup",
            Sfx::MineBlip => "mine_blip",
            Sfx::Charge => "charge",
            Sfx::WaveStart => "wave_start",
            Sfx::WaveClear => "wave_clear",
            Sfx::Click => "click",
            Sfx::Confirm => "confirm",
            Sfx::CloakHum => "cloak_hum",
            Sfx::Sub => "sub",
            Sfx::KillSting => "kill_sting",
            Sfx::RevealCommon => "reveal_common",
            Sfx::RevealUncommon => "reveal_uncommon",
            Sfx::RevealRare => "reveal_rare",
            Sfx::RevealLegendary => "reveal_legendary",
            Sfx::RevealMythic => "reveal_mythic",
            Sfx::Engine => "engine",
        }
    }

    /// The shot sound of an element. The order is the game's synergy order (raw, fire, ice, lightning, vortex, poison, explosion, kinetic, pierce,
    /// vampiric), the same as G's `SYNERGY_SOUND`; 10 (nuclear) is a boom.
    pub fn for_element(elem: u8) -> Sfx {
        match elem {
            0 => Sfx::Raw,
            1 => Sfx::Fire,
            2 => Sfx::Ice,
            3 => Sfx::Lightning,
            4 => Sfx::Vortex,
            5 => Sfx::Poison,
            6 => Sfx::Explosive,
            7 => Sfx::Kinetic,
            8 => Sfx::Pierce,
            9 => Sfx::Vampiric,
            _ => Sfx::Boom,
        }
    }

    /// Minimum seconds between two plays of the same sound (G's `MIN_INTERVAL`: kills machine-gun stacking).
    pub fn min_interval(self) -> f64 {
        match self {
            Sfx::Kinetic | Sfx::Pierce | Sfx::Raw | Sfx::MechHit | Sfx::BoomSmall | Sfx::Pickup => 0.05,
            Sfx::Fire => 0.09,
            Sfx::Ice | Sfx::Clang => 0.07,
            Sfx::Lightning | Sfx::Explosive | Sfx::Death => 0.06,
            Sfx::Poison | Sfx::Vampiric | Sfx::Boom => 0.08,
            Sfx::Vortex => 0.15,
            Sfx::Hit => 0.035,
            Sfx::DeathBoss => 0.5,
            Sfx::MineBlip => 0.12,
            Sfx::Charge => 0.2,
            Sfx::WaveStart | Sfx::WaveClear => 1.0,
            Sfx::Click => 0.03,
            Sfx::Confirm => 0.12,
            Sfx::CloakHum => 0.4,
            Sfx::Engine => 0.75,
            Sfx::Sub => 0.12,
            Sfx::KillSting => 0.15,
            Sfx::RevealCommon | Sfx::RevealUncommon | Sfx::RevealRare => 0.1,
            Sfx::RevealLegendary | Sfx::RevealMythic => 0.5,
        }
    }

    /// Base level in dB (G's `BASE_DB`, default -7).
    pub fn base_db(self) -> f32 {
        match self {
            Sfx::Boom | Sfx::DeathBoss => 0.0,
            Sfx::BoomSmall => -4.0,
            Sfx::Death => -2.0,
            Sfx::Explosive => -3.0,
            Sfx::Pickup => -6.0,
            Sfx::Hit => -10.0,
            Sfx::MineBlip => -12.0,
            Sfx::Click => -14.0,
            Sfx::Confirm => -9.0,
            Sfx::WaveStart | Sfx::WaveClear => -8.0,
            Sfx::CloakHum => -9.0,
            Sfx::Engine => -13.0,
            Sfx::Sub => -3.0,
            Sfx::KillSting => -6.0,
            Sfx::RevealCommon => -12.0,
            Sfx::RevealUncommon => -9.0,
            Sfx::RevealRare => -7.0,
            Sfx::RevealLegendary | Sfx::RevealMythic => -4.0,
            _ => -7.0,
        }
    }

    /// Heavy sounds duck the music (G sends them through the "Impact" bus, which sidechains a compressor on the music).
    pub fn heavy(self) -> bool {
        matches!(self, Sfx::Boom | Sfx::BoomSmall | Sfx::Death | Sfx::DeathBoss | Sfx::Explosive)
    }
}

struct Synth {
    rng: Rng,
}

fn buf(seconds: f32) -> Vec<f32> {
    vec![0.0; (seconds * RATE as f32) as usize]
}

fn env(t: f32, attack: f32, decay: f32) -> f32 {
    let a = (t / attack.max(0.0001)).clamp(0.0, 1.0);
    a * (-t / decay.max(0.0001)).exp()
}

/// Sine whose frequency glides from f0 to f1 over the clip (exponentially).
fn sweep(b: &mut [f32], f0: f32, f1: f32, amp: f32, attack: f32, decay: f32, start: f32) {
    let n = b.len();
    let s0 = ((start * RATE as f32) as usize).min(n);
    let mut phase = 0.0f32;
    let len_s = (n - s0) as f32 / RATE as f32;
    for i in s0..n {
        let t = (i - s0) as f32 / RATE as f32;
        let f = f0 * (f1 / f0).powf((t / len_s.max(0.001)).clamp(0.0, 1.0));
        phase += TAU * f / RATE as f32;
        b[i] += phase.sin() * amp * env(t, attack, decay);
    }
}

fn partial(b: &mut [f32], f: f32, amp: f32, decay: f32, start: f32) {
    let s0 = ((start * RATE as f32) as usize).min(b.len());
    for i in s0..b.len() {
        let t = (i - s0) as f32 / RATE as f32;
        b[i] += (TAU * f * t).sin() * amp * env(t, 0.002, decay);
    }
}

impl Synth {
    #[allow(clippy::too_many_arguments)]
    fn noise(&mut self, b: &mut [f32], amp: f32, attack: f32, decay: f32, cutoff: f32, start: f32, cutoff_end: f32) {
        let n = b.len();
        let s0 = ((start * RATE as f32) as usize).min(n);
        let mut lp = 0.0f32;
        let len_s = (n - s0) as f32 / RATE as f32;
        for i in s0..n {
            let t = (i - s0) as f32 / RATE as f32;
            let fc = if cutoff_end < 0.0 { cutoff } else { cutoff + (cutoff_end - cutoff) * (t / len_s.max(0.001)).clamp(0.0, 1.0) };
            let a = (TAU * fc / RATE as f32).clamp(0.0, 1.0);
            lp += a * (self.rng.randf_range(-1.0, 1.0) - lp);
            b[i] += lp * amp * env(t, attack, decay);
        }
    }

    fn tone_burst(&mut self, f: f32, seconds: f32, amp: f32) -> Vec<f32> {
        let mut b = buf(seconds);
        partial(&mut b, f, amp, seconds * 0.5, 0.0);
        b
    }

    fn kinetic(&mut self) -> Vec<f32> {
        let mut b = buf(0.18);
        sweep(&mut b, 220.0, 55.0, 0.9, 0.002, 0.05, 0.0);
        self.noise(&mut b, 0.5, 0.001, 0.012, 4000.0, 0.0, -1.0);
        b
    }

    fn pierce(&mut self) -> Vec<f32> {
        let mut b = buf(0.12);
        sweep(&mut b, 2400.0, 1000.0, 0.6, 0.001, 0.03, 0.0);
        self.noise(&mut b, 0.15, 0.001, 0.01, 8000.0, 0.0, -1.0);
        b
    }

    fn fire(&mut self) -> Vec<f32> {
        let mut b = buf(0.3);
        self.noise(&mut b, 0.9, 0.04, 0.09, 500.0, 0.0, 2600.0);
        sweep(&mut b, 120.0, 80.0, 0.25, 0.02, 0.1, 0.0);
        b
    }

    fn ice(&mut self) -> Vec<f32> {
        let mut b = buf(0.3);
        partial(&mut b, 2093.0, 0.5, 0.07, 0.0);
        partial(&mut b, 3136.0, 0.35, 0.05, 0.015);
        partial(&mut b, 4186.0, 0.2, 0.04, 0.03);
        self.noise(&mut b, 0.08, 0.001, 0.01, 9000.0, 0.0, -1.0);
        b
    }

    fn lightning(&mut self) -> Vec<f32> {
        let mut b = buf(0.2);
        let mut phase = 0.0f32;
        for i in 0..b.len() {
            let t = i as f32 / RATE as f32;
            let f = 300.0 + 900.0 * (t * 90.0).sin() + self.rng.randf_range(-250.0, 250.0);
            phase += TAU * f.abs() / RATE as f32;
            b[i] += phase.sin().signum() * 0.3 * env(t, 0.001, 0.05);
        }
        self.noise(&mut b, 0.5, 0.001, 0.03, 7000.0, 0.0, -1.0);
        b
    }

    fn poison(&mut self) -> Vec<f32> {
        let mut b = buf(0.35);
        for k in 0..3 {
            let st = k as f32 * 0.09 + self.rng.randf_range(0.0, 0.02);
            let f0 = self.rng.randf_range(250.0, 400.0);
            let mut sub = buf(0.12);
            sweep(&mut sub, f0, f0 * 2.2, 0.6, 0.004, 0.03, 0.0);
            let s0 = (st * RATE as f32) as usize;
            for (i, v) in sub.iter().enumerate() {
                if s0 + i < b.len() {
                    b[s0 + i] += v;
                }
            }
        }
        b
    }

    fn boom(&mut self, seconds: f32, f: f32, amp: f32) -> Vec<f32> {
        let mut b = buf(seconds);
        sweep(&mut b, f * 1.6, f * 0.4, amp, 0.004, seconds * 0.35, 0.0);
        self.noise(&mut b, 0.9 * amp, 0.003, seconds * 0.3, 900.0, 0.0, 200.0);
        self.noise(&mut b, 0.4 * amp, 0.001, 0.03, 5000.0, 0.0, -1.0);
        b
    }

    fn vortex(&mut self) -> Vec<f32> {
        let mut b = buf(0.4);
        let mut phase = 0.0f32;
        for i in 0..b.len() {
            let t = i as f32 / RATE as f32;
            let f = 200.0 + 60.0 * (t * TAU * 9.0).sin() - 80.0 * t;
            phase += TAU * f / RATE as f32;
            b[i] += phase.sin() * 0.7 * env(t, 0.04, 0.2);
        }
        self.noise(&mut b, 0.15, 0.05, 0.2, 700.0, 0.0, -1.0);
        b
    }

    fn vampiric(&mut self) -> Vec<f32> {
        let mut b = buf(0.3);
        for i in 0..b.len() {
            let t = i as f32 / RATE as f32;
            b[i] += (TAU * 110.0 * t).sin() * (0.6 + 0.4 * (TAU * 18.0 * t).sin()) * env(t, 0.01, 0.12);
        }
        sweep(&mut b, 300.0, 700.0, 0.2, 0.02, 0.1, 0.05);
        b
    }

    fn raw(&mut self) -> Vec<f32> {
        let mut b = buf(0.08);
        for i in 0..b.len() {
            let t = i as f32 / RATE as f32;
            b[i] += if (TAU * 620.0 * t).sin() > 0.0 { 1.0 } else { -1.0 } * 0.3 * env(t, 0.001, 0.025);
        }
        b
    }

    fn hit(&mut self) -> Vec<f32> {
        let mut b = buf(0.07);
        self.noise(&mut b, 0.9, 0.001, 0.012, 3500.0, 0.0, -1.0);
        sweep(&mut b, 500.0, 200.0, 0.3, 0.001, 0.015, 0.0);
        b
    }

    fn mech_hit(&mut self) -> Vec<f32> {
        let mut b = buf(0.16);
        sweep(&mut b, 160.0, 70.0, 0.8, 0.002, 0.04, 0.0);
        self.noise(&mut b, 0.6, 0.001, 0.02, 2200.0, 0.0, -1.0);
        b
    }

    fn clang(&mut self) -> Vec<f32> {
        let mut b = buf(0.35);
        partial(&mut b, 820.0, 0.5, 0.12, 0.0);
        partial(&mut b, 1340.0, 0.4, 0.09, 0.0);
        partial(&mut b, 2110.0, 0.3, 0.06, 0.0);
        self.noise(&mut b, 0.3, 0.001, 0.01, 6000.0, 0.0, -1.0);
        b
    }

    fn death(&mut self, seconds: f32, weight: f32) -> Vec<f32> {
        let mut b = buf(seconds);
        sweep(&mut b, 260.0 * weight, 35.0, 0.8, 0.005, seconds * 0.4, 0.0);
        self.noise(&mut b, 0.8, 0.005, seconds * 0.3, 1800.0, 0.0, 150.0);
        sweep(&mut b, 90.0, 30.0, 0.5, 0.05, seconds * 0.5, seconds * 0.15); // the boom tail
        b
    }

    fn pickup(&mut self) -> Vec<f32> {
        let mut b = buf(0.3);
        partial(&mut b, 784.0, 0.5, 0.08, 0.0);
        partial(&mut b, 1175.0, 0.45, 0.1, 0.07);
        partial(&mut b, 1568.0, 0.3, 0.12, 0.14);
        b
    }

    fn confirm(&mut self) -> Vec<f32> {
        let mut b = buf(0.16);
        partial(&mut b, 1318.0, 0.5, 0.05, 0.0);
        partial(&mut b, 1976.0, 0.5, 0.07, 0.06);
        b
    }

    fn wave_start(&mut self) -> Vec<f32> {
        let mut b = buf(0.6);
        partial(&mut b, 392.0, 0.5, 0.18, 0.0);
        partial(&mut b, 587.0, 0.5, 0.3, 0.16);
        b
    }

    fn wave_clear(&mut self) -> Vec<f32> {
        let mut b = buf(0.9);
        partial(&mut b, 523.0, 0.5, 0.18, 0.0);
        partial(&mut b, 659.0, 0.5, 0.18, 0.14);
        partial(&mut b, 784.0, 0.55, 0.4, 0.28);
        b
    }

    fn cloak_hum(&mut self) -> Vec<f32> {
        // two detuned low tones beating against each other, with a slow tremolo, fading in and out (it is played over and over while one is near)
        let mut b = buf(0.45);
        let n = b.len() as f32;
        for (i, v) in b.iter_mut().enumerate() {
            let t = i as f32 / RATE as f32;
            let edge = ((i as f32 / n) * std::f32::consts::PI).sin();
            let trem = 0.75 + 0.25 * (TAU * 7.0 * t).sin();
            *v += edge * trem * (0.55 * (TAU * 72.0 * t).sin() + 0.35 * (TAU * 76.5 * t).sin() + 0.15 * (TAU * 144.0 * t).sin());
        }
        b
    }

    fn engine(&mut self) -> Vec<f32> {
        // low firing strokes with a clatter of track links over them
        let mut b = buf(0.8);
        let n = b.len() as f32;
        for (i, v) in b.iter_mut().enumerate() {
            let t = i as f32 / RATE as f32;
            let edge = ((i as f32 / n) * std::f32::consts::PI).sin();
            let stroke = (-((t * 17.0).fract()) * 6.0).exp();
            let link = (-((t * 11.0).fract()) * 30.0).exp();
            let nz = self.rng.randf() * 2.0 - 1.0;
            *v += edge * (stroke * (TAU * 55.0 * t).sin() + 0.4 * (TAU * 34.0 * t).sin() + 0.3 * link * nz);
        }
        b
    }

    fn sub(&mut self) -> Vec<f32> {
        let mut b = buf(0.5);
        sweep(&mut b, 95.0, 32.0, 1.0, 0.004, 0.22, 0.0);
        b
    }

    fn kill_sting(&mut self) -> Vec<f32> {
        let mut b = buf(0.4);
        sweep(&mut b, 140.0, 55.0, 0.7, 0.002, 0.08, 0.0);
        partial(&mut b, 2093.0, 0.45, 0.09, 0.01);
        partial(&mut b, 1568.0, 0.4, 0.12, 0.06);
        partial(&mut b, 1047.0, 0.35, 0.16, 0.11);
        b
    }

    /// The crate reveal, one per tier (0 Common .. 4 Mythic): each tier adds notes and weight to the one below, so the ear learns the ladder.
    fn reveal(&mut self, tier: u8) -> Vec<f32> {
        // C major, rising: C6 E6 G6 C7 E7
        const NOTES: [f32; 5] = [1047.0, 1319.0, 1568.0, 2093.0, 2637.0];
        match tier {
            0 => {
                let mut b = buf(0.18);
                partial(&mut b, 880.0, 0.5, 0.05, 0.0);
                self.noise(&mut b, 0.15, 0.001, 0.02, 3000.0, 0.0, 3000.0);
                b
            }
            1 | 2 => {
                let n = tier as usize + 1;
                let mut b = buf(0.25 + 0.07 * n as f32);
                for (k, f) in NOTES.iter().take(n).enumerate() {
                    partial(&mut b, *f, 0.45, 0.14, k as f32 * 0.07);
                    partial(&mut b, *f * 2.0, 0.12, 0.08, k as f32 * 0.07);
                }
                b
            }
            3 => {
                let mut b = buf(0.9);
                sweep(&mut b, 120.0, 50.0, 0.7, 0.002, 0.12, 0.0);
                for (k, f) in NOTES.iter().take(4).enumerate() {
                    partial(&mut b, *f, 0.4, 0.3, 0.04 + k as f32 * 0.06);
                }
                partial(&mut b, NOTES[3], 0.35, 0.45, 0.3);
                b
            }
            _ => {
                let mut b = buf(1.6);
                sweep(&mut b, 90.0, 40.0, 0.8, 0.002, 0.25, 0.0);
                self.noise(&mut b, 0.25, 0.3, 0.5, 6000.0, 0.0, 12000.0);
                for (k, f) in NOTES.iter().enumerate() {
                    partial(&mut b, *f, 0.35, 0.7, 0.05 + k as f32 * 0.05);
                    partial(&mut b, *f * 0.5, 0.2, 0.9, 0.05 + k as f32 * 0.05);
                }
                for k in 0..8 {
                    partial(&mut b, NOTES[4] * (1.0 + 0.12 * (k % 3) as f32), 0.12, 0.06, 0.45 + k as f32 * 0.09);
                }
                b
            }
        }
    }

    fn charge(&mut self) -> Vec<f32> {
        let mut b = buf(0.35);
        sweep(&mut b, 200.0, 900.0, 0.5, 0.02, 0.4, 0.0);
        b
    }
}

/// Render one sound: mono at [`RATE`], normalised to a 0.9 peak, with 2 ms edges so no clip ever clicks.
pub fn render(id: Sfx) -> Vec<f32> {
    let mut s = Synth { rng: Rng::new(hash(id.name().as_bytes())) };
    let b = match id {
        Sfx::Kinetic => s.kinetic(),
        Sfx::Pierce => s.pierce(),
        Sfx::Fire => s.fire(),
        Sfx::Ice => s.ice(),
        Sfx::Lightning => s.lightning(),
        Sfx::Poison => s.poison(),
        Sfx::Explosive => s.boom(0.35, 90.0, 0.7),
        Sfx::Vortex => s.vortex(),
        Sfx::Vampiric => s.vampiric(),
        Sfx::Raw => s.raw(),
        Sfx::Hit => s.hit(),
        Sfx::MechHit => s.mech_hit(),
        Sfx::Clang => s.clang(),
        Sfx::Boom => s.boom(0.8, 70.0, 1.0),
        Sfx::BoomSmall => s.boom(0.3, 110.0, 0.8),
        Sfx::Death => s.death(0.6, 1.0),
        Sfx::DeathBoss => s.death(1.3, 1.6),
        Sfx::Pickup => s.pickup(),
        Sfx::MineBlip => s.tone_burst(1000.0, 0.05, 0.4),
        Sfx::Charge => s.charge(),
        Sfx::WaveStart => s.wave_start(),
        Sfx::WaveClear => s.wave_clear(),
        Sfx::Click => s.tone_burst(1800.0, 0.02, 0.35),
        Sfx::Confirm => s.confirm(),
        Sfx::CloakHum => s.cloak_hum(),
        Sfx::Sub => s.sub(),
        Sfx::KillSting => s.kill_sting(),
        Sfx::RevealCommon => s.reveal(0),
        Sfx::RevealUncommon => s.reveal(1),
        Sfx::RevealRare => s.reveal(2),
        Sfx::RevealLegendary => s.reveal(3),
        Sfx::RevealMythic => s.reveal(4),
        Sfx::Engine => s.engine(),
    };
    finish(b)
}

/// Normalise to a 0.9 peak and fade the first and last 44 samples (G's `_to_stream`).
pub fn finish(mut b: Vec<f32>) -> Vec<f32> {
    let n = b.len();
    let peak = b.iter().fold(0.0001f32, |p, v| p.max(v.abs()));
    let norm = 0.9 / peak;
    let edge = 44usize;
    for (i, v) in b.iter_mut().enumerate() {
        let g = if i < edge {
            i as f32 / edge as f32
        } else if n - 1 - i < edge {
            (n - 1 - i) as f32 / edge as f32
        } else {
            1.0
        };
        *v = (*v * norm * g).clamp(-1.0, 1.0);
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rms(v: &[f32]) -> f32 {
        (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt()
    }

    #[test]
    fn every_sound_renders_with_a_sane_level_no_clicks_and_the_same_twice() {
        for id in ALL {
            let v = render(id);
            assert!(!v.is_empty(), "{}", id.name());
            let peak = v.iter().fold(0.0f32, |p, x| p.max(x.abs()));
            assert!(peak > 0.5 && peak <= 0.9001, "{}: peak {peak}", id.name());
            assert!(rms(&v) > 0.01, "{} is not silent", id.name());
            assert!(v[0].abs() < 1e-6 && v[v.len() - 1].abs() < 1e-6, "{} starts and ends at zero", id.name());
            assert_eq!(v, render(id), "{} is deterministic", id.name());
        }
    }

    #[test]
    fn lengths_match_g_and_elements_map_in_the_synergy_order() {
        let secs = |id: Sfx| render(id).len() as f32 / RATE as f32;
        assert!((secs(Sfx::Kinetic) - 0.18).abs() < 0.001);
        assert!((secs(Sfx::Boom) - 0.8).abs() < 0.001);
        assert!((secs(Sfx::DeathBoss) - 1.3).abs() < 0.001);
        let order: Vec<&str> = (0..10).map(|e| Sfx::for_element(e).name()).collect();
        assert_eq!(order, ["raw", "fire", "ice", "lightning", "vortex", "poison", "explosive", "kinetic", "pierce", "vampiric"]);
        assert_eq!(Sfx::for_element(10), Sfx::Boom, "nuclear");
        assert!(Sfx::Boom.heavy() && !Sfx::Kinetic.heavy());
    }

    #[test]
    fn a_lower_sound_has_more_low_end_than_a_high_one() {
        // zero crossings per second: the kinetic thump is low, the pierce whine and the ice chime are high
        let zc = |id: Sfx| {
            let v = render(id);
            v.windows(2).filter(|w| (w[0] >= 0.0) != (w[1] >= 0.0)).count() as f32 / (v.len() as f32 / RATE as f32)
        };
        assert!(zc(Sfx::Kinetic) < zc(Sfx::Pierce));
        assert!(zc(Sfx::Boom) < zc(Sfx::Ice));
    }
}
