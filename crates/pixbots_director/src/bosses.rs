//! Evolved bosses (EXEC_PLAN P4.2, after G's `BossEvolution.gd`): every boss fight teaches the next boss. Each of a boss's three moves (ring,
//! charge, summon) is scored by the damage it did to the player per use, and later bosses lean on what hurt; a boss that did little comes back
//! quicker between moves. The one-second tell never shortens, so a move is always readable before it lands. Saved with the War Room's data.

use serde::{Deserialize, Serialize};

/// The quickest a boss gets between moves (a factor on its idle time) and the slowest.
pub const PACE_MIN: f32 = 0.6;
pub const PACE_MAX: f32 = 1.0;
const ALPHA: f32 = 0.35;
pub const MOVE_NAMES: [&str; 3] = ["RING OF FIRE", "CHARGE", "SUMMONS"];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BossLearning {
    /// Damage to the player per use of each move, a moving average.
    pub hurt: [f32; 3],
    pub uses: [u32; 3],
    /// A factor on the idle time between moves.
    pub pace: f32,
    pub fights: u32,
    /// What its fights have done to the player on average (to judge the next one against).
    pub mean_fight: f32,
}

impl Default for BossLearning {
    fn default() -> Self {
        Self { hurt: [0.0; 3], uses: [0; 3], pace: PACE_MAX, fights: 0, mean_fight: 0.0 }
    }
}

impl BossLearning {
    /// The next boss's tuning: a weight per move (a move not yet tried counts as the best so far, so all get tried) and the pace.
    pub fn tune(&self) -> [f32; 4] {
        let top = self.hurt.iter().cloned().fold(0.0f32, f32::max).max(1e-3);
        let w = |m: usize| if self.uses[m] == 0 { 1.0 } else { 0.2 + 1.8 * (self.hurt[m] / top) };
        [w(0), w(1), w(2), self.pace]
    }

    /// Learn from a wave's boss moves: (damage to the player, uses) per move. Nothing is learned from a wave with no boss move.
    pub fn learn(&mut self, moves: &[(f32, u32); 3]) {
        let total_uses: u32 = moves.iter().map(|m| m.1).sum();
        if total_uses == 0 {
            return;
        }
        let mut fight = 0.0;
        for (m, (dmg, n)) in moves.iter().enumerate() {
            fight += dmg;
            if *n == 0 {
                continue;
            }
            let per = (dmg / *n as f32).max(0.0);
            self.hurt[m] = if self.uses[m] == 0 { per } else { (1.0 - ALPHA) * self.hurt[m] + ALPHA * per };
            self.uses[m] = self.uses[m].saturating_add(*n);
        }
        // a fight that did less than usual: the next boss presses harder (less idle between moves); one that did more keeps its pace
        if self.fights > 0 && fight < self.mean_fight {
            self.pace = (self.pace - 0.05).max(PACE_MIN);
        }
        self.mean_fight = if self.fights == 0 { fight } else { (1.0 - ALPHA) * self.mean_fight + ALPHA * fight };
        self.fights += 1;
    }

    /// The move that has hurt the player most, once each move it has used was tried.
    pub fn favourite(&self) -> Option<&'static str> {
        if self.fights == 0 {
            return None;
        }
        (0..3).filter(|&m| self.uses[m] > 0).max_by(|a, b| self.hurt[*a].total_cmp(&self.hurt[*b])).map(|m| MOVE_NAMES[m])
    }

    pub fn sanitize(&mut self) {
        for h in self.hurt.iter_mut() {
            *h = if h.is_finite() { h.clamp(0.0, 1.0e7) } else { 0.0 };
        }
        self.pace = if self.pace.is_finite() { self.pace.clamp(PACE_MIN, PACE_MAX) } else { PACE_MAX };
        self.mean_fight = if self.mean_fight.is_finite() { self.mean_fight.clamp(0.0, 1.0e8) } else { 0.0 };
        self.fights = self.fights.min(1_000_000);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_move_that_hurts_gets_the_weight_and_a_toothless_boss_comes_back_quicker() {
        let mut b = BossLearning::default();
        assert_eq!(b.tune(), [1.0, 1.0, 1.0, 1.0], "untaught: even");
        b.learn(&[(10.0, 2), (300.0, 1), (0.0, 0)]);
        let t = b.tune();
        assert!(t[1] > t[0] * 3.0, "the charge hurt: {t:?}");
        assert_eq!(t[2], 1.0, "summon untried, still in the running");
        assert_eq!(b.favourite(), Some("CHARGE"));
        // a fight that did less than usual: the pace quickens, never past the floor
        for _ in 0..20 {
            b.learn(&[(1.0, 1), (1.0, 1), (0.0, 0)]);
        }
        assert!((b.pace - PACE_MIN).abs() < 1e-4);
        b.learn(&[(0.0, 0); 3]);
        assert_eq!(b.fights, 21, "no boss, nothing learned");
        let mut bad = BossLearning { hurt: [f32::NAN, -1.0, f32::INFINITY], pace: 9.0, mean_fight: f32::NAN, ..Default::default() };
        bad.sanitize();
        assert!(bad.hurt.iter().all(|h| h.is_finite() && *h >= 0.0) && bad.pace == PACE_MAX && bad.mean_fight == 0.0);
    }
}
