//! Pixbots audio: everything that makes and mixes sound, ported from Pixbots-G (`scripts/audio/`), with no device code.
//!
//! - [`sfx`]: the twenty procedural sound effects (G's `SfxSynth.gd`), rendered once into clips.
//! - [`music`]: the procedural composer (G's `ProceduralSynth.gd`): one seamless 8-bar loop per mood (garage, combat, boss), keyed by element,
//!   wave tier and table voice, with the symphonic layers that grow with the music genome.
//! - [`genome`]: the music's seed and generation (G's `MusicGenome.gd`).
//! - [`mixer`]: the voice pool and music crossfade (G's `SfxManager.gd` and `AudioManager.gd`): rate limits per sound, distance falloff, dropping
//!   the quietest voice when all are busy, ducking the music under explosions, equal-power crossfades between loops.
//!
//! Everything renders at [`RATE`] (22.05 kHz mono), as G does; the mixer resamples to the device rate.

pub mod genome;
pub mod instruments;
pub mod midi;
pub mod mixer;
pub mod music;
pub mod rng;
pub mod sfx;

/// Sample rate of every clip and loop (G's rate).
pub const RATE: u32 = 22_050;
