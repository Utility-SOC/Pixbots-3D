//! The music genome, ported from Pixbots-G's `MusicGenome.gd`. The game's music is a numeric seed that grows: the seed fixes every random choice
//! of the composer (so a track is reproducible and cacheable), and the generation decides how many orchestral layers stack on top. Later
//! generations keep the same progression and key and only add voices, so the score gets more symphonic the further you have played.

use crate::rng::{hash, Rng};

pub const MAX_GENERATION: u32 = 4;
pub const WAVES_PER_GENERATION: u32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Genome {
    pub seed: u32,
    pub generation: u32,
    pub prog: u32,
    pub best_wave: u32,
}

impl Genome {
    /// A fresh genome from a seed (the game passes the install's first-run time or any fixed number).
    pub fn create(seed: u64) -> Genome {
        let mut r = Rng::new(seed);
        Genome { seed: r.randi() & 0x7fff_ffff, generation: 0, prog: r.randi() & 0xffff, best_wave: 0 }
    }

    pub fn generation_for_wave(wave: u32) -> u32 {
        (wave / WAVES_PER_GENERATION).min(MAX_GENERATION)
    }

    /// Note a wave reached. True when the generation advanced (cached tracks of the old generation are then stale).
    pub fn note_wave(&mut self, wave: u32) -> bool {
        if wave <= self.best_wave {
            return false;
        }
        self.best_wave = wave;
        let g = Self::generation_for_wave(wave);
        if g > self.generation {
            self.generation = g;
            return true;
        }
        false
    }

    /// Stable id for cache keys: changes when the seed or the generation does.
    pub fn tag(&self) -> String {
        format!("{}.{}", self.seed, self.generation)
    }

    /// Saved as one line: `seed gen prog best`.
    pub fn to_line(&self) -> String {
        format!("{} {} {} {}", self.seed, self.generation, self.prog, self.best_wave)
    }

    /// Read a saved line; None if it is not one (the caller makes a fresh genome).
    pub fn from_line(s: &str) -> Option<Genome> {
        let v: Vec<u32> = s.split_whitespace().map(|x| x.parse().ok()).collect::<Option<Vec<u32>>>()?;
        if v.len() != 4 {
            return None;
        }
        Some(Genome { seed: v[0] & 0x7fff_ffff, generation: v[1].min(MAX_GENERATION), prog: v[2] & 0xffff, best_wave: v[3] })
    }

    /// A seed for one render: the same genome and mood always give the same track.
    pub fn render_seed(&self, parts: &[u8]) -> u64 {
        let mut b = self.seed.to_le_bytes().to_vec();
        b.extend_from_slice(parts);
        hash(&b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generations_grow_every_eight_waves_to_four_and_round_trip() {
        let mut g = Genome::create(42);
        assert_eq!(g.generation, 0);
        assert!(!g.note_wave(7));
        assert!(g.note_wave(8), "wave 8 starts generation 1");
        assert!(!g.note_wave(5), "going back changes nothing");
        assert!(g.note_wave(100));
        assert_eq!(g.generation, MAX_GENERATION);
        assert_eq!(Genome::from_line(&g.to_line()), Some(g));
        assert_eq!(Genome::from_line("junk"), None);
        assert_eq!(Genome::create(42), Genome::create(42));
    }
}
