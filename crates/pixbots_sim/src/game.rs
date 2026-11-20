//! The run loop: wave survival. The sim owns it (deterministic, replicable), so single-player and later co-op share one code path.
//! Phases: Ready (garage, before wave 1) -> Fighting -> Cleared (garage between waves) -> Fighting ... ; the player's core dying ends
//! the run (GameOver). One button (`BTN_CONFIRM`, Enter) starts the next wave from Ready/Cleared and restarts from GameOver.

use crate::ai::AiParams;
use crate::body::{BodySpec, Muzzle};
use crate::world::Mobility;

pub const MAX_ENEMIES: usize = 12;
const SCORE_PER_KILL: u32 = 100;
const SCORE_PER_WAVE: u32 = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Ready,
    Fighting,
    Cleared,
    GameOver,
}

/// Everything needed to spawn one kind of enemy (built from a stock build by the app).
#[derive(Clone, Debug)]
pub struct EnemyTemplate {
    pub spec: BodySpec,
    pub muzzles: Vec<Muzzle>,
    pub mobility: Mobility,
    pub ai: AiParams,
}

#[derive(Clone, Debug)]
pub struct Director {
    pub wave: u32,
    pub phase: Phase,
    pub score: u32,
    pub kills: u32,
    pub templates: Vec<EnemyTemplate>,
    /// When set, every wave has exactly this many enemies (instead of growing).
    pub fixed_enemies: Option<usize>,
}

impl Default for Director {
    fn default() -> Self {
        Director { wave: 0, phase: Phase::Ready, score: 0, kills: 0, templates: Vec::new(), fixed_enemies: None }
    }
}

/// Enemies in wave `n` (1-based): 3, 4, 5, ... up to the cap.
pub fn enemies_in_wave(n: u32) -> usize {
    ((n + 2) as usize).min(MAX_ENEMIES)
}

/// What a client shows about the run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameView {
    pub wave: u32,
    pub phase: Phase,
    pub score: u32,
    pub enemies_left: u32,
    pub kills: u32,
}

pub fn award_kill(score: u32, wave: u32) -> u32 {
    score + SCORE_PER_KILL * wave.max(1)
}

pub fn award_wave(score: u32, wave: u32) -> u32 {
    score + SCORE_PER_WAVE * wave
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waves_grow_then_cap() {
        assert_eq!(enemies_in_wave(1), 3);
        assert_eq!(enemies_in_wave(2), 4);
        assert_eq!(enemies_in_wave(50), MAX_ENEMIES);
    }

    #[test]
    fn later_kills_are_worth_more() {
        assert!(award_kill(0, 3) > award_kill(0, 1));
        assert_eq!(award_wave(0, 2), 100);
    }
}
