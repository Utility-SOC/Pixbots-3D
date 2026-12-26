//! Cruel evolution (EXEC_PLAN P4.1, the user: "I want the AI to evolve in a possibly cruel way"; the shape of G's `TacticGenome.gd` and
//! `GenePool.gd`). Each squad the director fields carries a genome: where it comes from relative to the way the player faces, how far back it
//! likes to fight, and how loose its cluster is. After the wave each genome is scored by what its bots did (damage to the player per second
//! alive, par-normalised like the pool), and between waves the pool breeds: the worst proven genome is replaced by a child of two good ones,
//! with a little mutation. Over a run the squads drift toward whatever hurts this player: often from behind, at the range they cannot answer.
//! Saved with the War Room's data. Pure and deterministic in (state, rng).

use pixbots_dmath::Det as _;
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};

/// How many genomes the pool holds.
pub const POOL_SIZE: usize = 10;
/// A genome is proven (it can be culled, and it can be a parent) after this many waves fielded.
pub const PROVEN: u32 = 2;
/// The genes' ranges.
pub const RANGE_MIN: f32 = 0.6;
pub const RANGE_MAX: f32 = 1.6;
pub const SPREAD_MIN: f32 = 0.5;
pub const SPREAD_MAX: f32 = 2.0;
const SCORE_ALPHA: f32 = 0.4;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Genome {
    /// Radians from the player's facing the squad comes in from (0 ahead, pi behind).
    pub bearing: f32,
    /// A factor on the bots' preferred range.
    pub range: f32,
    /// A factor on the squad's scatter.
    pub spread: f32,
    /// Par-normalised: 100 is a typical result.
    pub fitness: f32,
    pub trials: u32,
    /// The generation it was born in.
    pub born: u32,
}

impl Default for Genome {
    fn default() -> Self {
        Self { bearing: 0.0, range: 1.0, spread: 1.0, fitness: 100.0, trials: 0, born: 0 }
    }
}

impl Genome {
    /// Where it comes from, in words.
    pub fn approach(&self) -> &'static str {
        let b = wrap(self.bearing).abs();
        if b < PI / 4.0 {
            "HEAD ON"
        } else if b > PI * 3.0 / 4.0 {
            "FROM BEHIND YOU"
        } else if wrap(self.bearing) > 0.0 {
            "ON YOUR RIGHT"
        } else {
            "ON YOUR LEFT"
        }
    }

    pub fn distance(&self) -> &'static str {
        if self.range > 1.25 {
            "HANGING BACK"
        } else if self.range < 0.8 {
            "UP CLOSE"
        } else {
            "AT ITS USUAL RANGE"
        }
    }

    fn sanitize(&mut self) {
        let fin = |v: f32, d: f32| if v.is_finite() { v } else { d };
        self.bearing = wrap(fin(self.bearing, 0.0));
        self.range = fin(self.range, 1.0).clamp(RANGE_MIN, RANGE_MAX);
        self.spread = fin(self.spread, 1.0).clamp(SPREAD_MIN, SPREAD_MAX);
        self.fitness = fin(self.fitness, 100.0).clamp(0.0, 400.0);
        self.trials = self.trials.min(100_000);
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GenePool {
    pub genomes: Vec<Genome>,
    pub generation: u32,
}

/// Wrap an angle into -pi..pi.
pub fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

impl GenePool {
    /// Fill an empty pool with the founders: evenly round the compass, at mixed ranges (`r` gives numbers in 0..1).
    pub fn seed(&mut self, r: &mut dyn FnMut() -> f32) {
        while self.genomes.len() < POOL_SIZE {
            let k = self.genomes.len() as f32;
            self.genomes.push(Genome {
                bearing: wrap(k / POOL_SIZE as f32 * TAU + (r() - 0.5) * 0.4),
                range: RANGE_MIN + r() * (RANGE_MAX - RANGE_MIN),
                spread: SPREAD_MIN + r() * (SPREAD_MAX - SPREAD_MIN),
                ..Genome::default()
            });
        }
    }

    /// The genome a squad fields: in proportion to fitness raised to `exploit` (an untried one counts as typical).
    pub fn pick(&self, r: &mut dyn FnMut() -> f32, exploit: f32) -> usize {
        let w: Vec<f32> = self.genomes.iter().map(|g| (g.fitness / 100.0).max(0.05).dpowf(exploit.clamp(0.0, 3.0))).collect();
        let total: f32 = w.iter().sum();
        let mut x = r() * total;
        for (i, v) in w.iter().enumerate() {
            if x < *v {
                return i;
            }
            x -= v;
        }
        self.genomes.len().saturating_sub(1)
    }

    /// Score genome `i` with one wave's fitness.
    pub fn score(&mut self, i: usize, fitness: f32) {
        if let Some(g) = self.genomes.get_mut(i) {
            let f = fitness.clamp(0.0, 400.0);
            g.fitness = if g.trials == 0 { f } else { (1.0 - SCORE_ALPHA) * g.fitness + SCORE_ALPHA * f };
            g.trials += 1;
        }
    }

    /// One generation: the worst proven genome makes way for a child of two good ones (each picked as the better of two at random), its genes
    /// a blend of theirs plus a small mutation. Nothing happens until there are three proven genomes. Returns the child's index.
    pub fn breed(&mut self, r: &mut dyn FnMut() -> f32) -> Option<usize> {
        let proven: Vec<usize> = (0..self.genomes.len()).filter(|&i| self.genomes[i].trials >= PROVEN).collect();
        if proven.len() < 3 {
            return None;
        }
        let worst = *proven.iter().min_by(|a, b| self.genomes[**a].fitness.total_cmp(&self.genomes[**b].fitness))?;
        let parent = |r: &mut dyn FnMut() -> f32| {
            let a = proven[((r() * proven.len() as f32) as usize).min(proven.len() - 1)];
            let b = proven[((r() * proven.len() as f32) as usize).min(proven.len() - 1)];
            if self.genomes[a].fitness >= self.genomes[b].fitness {
                a
            } else {
                b
            }
        };
        let (pa, pb) = (parent(r), parent(r));
        let (a, b) = (self.genomes[pa].clone(), self.genomes[pb].clone());
        let mix = r();
        // blend the bearings round the shorter way, so two parents behind the player do not average to one in front
        let bearing = wrap(a.bearing + wrap(b.bearing - a.bearing) * mix + (r() - 0.5) * 0.6);
        let child = Genome {
            bearing,
            range: (a.range + (b.range - a.range) * mix + (r() - 0.5) * 0.2).clamp(RANGE_MIN, RANGE_MAX),
            spread: (a.spread + (b.spread - a.spread) * mix + (r() - 0.5) * 0.3).clamp(SPREAD_MIN, SPREAD_MAX),
            // it starts at its parents' level, unproven
            fitness: (a.fitness + b.fitness) * 0.5,
            trials: 0,
            born: self.generation + 1,
        };
        self.generation += 1;
        self.genomes[worst] = child;
        Some(worst)
    }

    /// The best proven genome, for the War Room.
    pub fn best(&self) -> Option<&Genome> {
        self.genomes.iter().filter(|g| g.trials >= PROVEN).max_by(|a, b| a.fitness.total_cmp(&b.fitness))
    }

    pub fn sanitize(&mut self) {
        self.genomes.truncate(POOL_SIZE);
        for g in self.genomes.iter_mut() {
            g.sanitize();
        }
        self.generation = self.generation.min(1_000_000);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rng(seed: u64) -> impl FnMut() -> f32 {
        let mut s = seed;
        move || {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((s >> 40) as f32) / 16_777_216.0
        }
    }

    #[test]
    fn a_pool_that_is_hurt_from_behind_learns_to_come_from_behind() {
        let mut r = rng(3);
        let mut p = GenePool::default();
        p.seed(&mut r);
        assert_eq!(p.genomes.len(), POOL_SIZE);
        // the player cannot answer what comes from behind: fitness rises as the bearing nears pi
        for _ in 0..300 {
            let i = p.pick(&mut r, 1.3);
            let f = 30.0 + 170.0 * (p.genomes[i].bearing.abs() / PI);
            p.score(i, f);
            p.breed(&mut r);
        }
        let behind = p.genomes.iter().filter(|g| g.bearing.abs() > PI * 0.7).count();
        assert!(behind >= POOL_SIZE / 2, "most genomes now come from behind: {:?}", p.genomes.iter().map(|g| g.bearing).collect::<Vec<_>>());
        assert!(p.generation > 10);
        assert_eq!(p.best().unwrap().approach(), "FROM BEHIND YOU");
    }

    #[test]
    fn nothing_breeds_before_three_are_proven_and_the_pool_is_sanitised() {
        let mut r = rng(1);
        let mut p = GenePool::default();
        p.seed(&mut r);
        p.score(0, 100.0);
        p.score(0, 100.0);
        assert!(p.breed(&mut r).is_none());
        let mut bad = GenePool {
            genomes: vec![Genome { bearing: f32::NAN, range: 9.0, spread: -1.0, fitness: f32::INFINITY, ..Genome::default() }; 30],
            generation: u32::MAX,
        };
        bad.sanitize();
        assert_eq!(bad.genomes.len(), POOL_SIZE);
        assert!(bad.genomes.iter().all(|g| g.bearing.is_finite() && g.range <= RANGE_MAX && g.spread >= SPREAD_MIN && g.fitness <= 400.0));
        // two parents just either side of behind blend to behind, not ahead
        assert!(wrap(3.0 + wrap(-3.0 - 3.0) * 0.5).abs() > 3.0);
    }
}
