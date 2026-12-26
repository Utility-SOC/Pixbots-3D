//! The player model: a port of G's `PlayerModel.gd`. Two decayed memories of what the player does (damage and kills by weapon style): a recent one
//! (half-life about 2.4 waves) and a slow one (about 23). When they diverge the player has changed style: the old counters are retired and pressure
//! eases. Pressure ratchets up when the player is barely scratched and only feeds exploration, tactic complexity and squad size, never raw enemy stats.

use crate::telemetry::{WaveTelemetry, STYLE_KEYS};
use serde::{Deserialize, Serialize};

pub const RECENT_DECAY: f64 = 0.75;
pub const SLOW_DECAY: f64 = 0.97;
pub const SHIFT_THRESHOLD: f64 = 0.35;
pub const SHIFT_MIN_KILL_MASS: f64 = 10.0;
pub const SHIFT_COOLDOWN_WAVES: u32 = 6;
pub const MAX_PRESSURE: f32 = 4.0;
pub const DRIFT_PER_WAVE: f32 = 0.02;
/// G's damage-mass floor for a shift is 300 on its scale; here the unit is the enemy hit points of a wave, so the floor follows the game's size.
pub const SHIFT_MIN_DAMAGE_FRACTION: f64 = 0.5;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlayerModel {
    pub recent_damage: [f64; STYLE_KEYS],
    pub slow_damage: [f64; STYLE_KEYS],
    pub recent_kills: [f64; STYLE_KEYS],
    pub slow_kills: [f64; STYLE_KEYS],
    pub pressure: f32,
    pub waves_since_shift: u32,
    pub shift_count: u32,
    pub last_dominance: f32,
    /// Moving average of the enemy hit points per wave: the unit damage is measured in.
    pub scale: f64,
}

impl Default for PlayerModel {
    fn default() -> Self {
        Self {
            recent_damage: [0.0; STYLE_KEYS],
            slow_damage: [0.0; STYLE_KEYS],
            recent_kills: [0.0; STYLE_KEYS],
            slow_kills: [0.0; STYLE_KEYS],
            pressure: 0.0,
            waves_since_shift: 99,
            shift_count: 0,
            last_dominance: 0.0,
            scale: 0.0,
        }
    }
}

fn total(a: &[f64; STYLE_KEYS]) -> f64 {
    a.iter().sum()
}

/// Total-variation distance between two distributions (0 identical, 1 disjoint); 0 if either is empty.
fn tv_distance(a: &[f64; STYLE_KEYS], b: &[f64; STYLE_KEYS]) -> f64 {
    let (ta, tb) = (total(a), total(b));
    if ta <= 0.0 || tb <= 0.0 {
        return 0.0;
    }
    0.5 * (0..STYLE_KEYS).map(|i| (a[i] / ta - b[i] / tb).abs()).sum::<f64>()
}

fn decay(a: &mut [f64; STYLE_KEYS], f: f64) {
    for v in a.iter_mut() {
        *v *= f;
    }
}

/// What a wave did to the model.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ModelUpdate {
    pub shifted: bool,
    pub dominance: f32,
}

impl PlayerModel {
    /// The style key with the most recent damage, and its share of the total.
    pub fn top_style(&self) -> Option<(usize, f64)> {
        let t = total(&self.recent_damage);
        if t <= 0.0 {
            return None;
        }
        let (i, v) = self.recent_damage.iter().enumerate().fold((0, 0.0), |b, (i, v)| if *v > b.1 { (i, *v) } else { b });
        Some((i, v / t))
    }

    pub fn shift_score(&self) -> f64 {
        let floor = SHIFT_MIN_DAMAGE_FRACTION * self.scale;
        let mut s: f64 = 0.0;
        if total(&self.slow_damage) >= floor && total(&self.recent_damage) >= floor * 0.2 {
            s = s.max(tv_distance(&self.recent_damage, &self.slow_damage));
        }
        if total(&self.slow_kills) >= SHIFT_MIN_KILL_MASS && total(&self.recent_kills) >= SHIFT_MIN_KILL_MASS * 0.3 {
            s = s.max(tv_distance(&self.recent_kills, &self.slow_kills));
        }
        s
    }

    /// Fold in a finished wave.
    pub fn end_wave(&mut self, t: &WaveTelemetry) -> ModelUpdate {
        for k in 0..STYLE_KEYS {
            self.recent_damage[k] += t.dmg_by_weapon[k] as f64;
            self.slow_damage[k] += t.dmg_by_weapon[k] as f64;
            self.recent_kills[k] += t.kills_by_weapon[k] as f64;
            self.slow_kills[k] += t.kills_by_weapon[k] as f64;
        }
        let ehp = t.enemy_ehp() as f64;
        if ehp > 0.0 {
            self.scale = if self.scale <= 0.0 { ehp } else { 0.8 * self.scale + 0.2 * ehp };
        }
        decay(&mut self.recent_damage, RECENT_DECAY);
        decay(&mut self.recent_kills, RECENT_DECAY);
        decay(&mut self.slow_damage, SLOW_DECAY);
        decay(&mut self.slow_kills, SLOW_DECAY);
        self.waves_since_shift = self.waves_since_shift.saturating_add(1);

        let mut shifted = false;
        if self.waves_since_shift >= SHIFT_COOLDOWN_WAVES && self.shift_score() >= SHIFT_THRESHOLD {
            shifted = true;
            self.shift_count += 1;
            self.waves_since_shift = 0;
            self.pressure *= 0.5;
            self.slow_damage = self.recent_damage;
            self.slow_kills = self.recent_kills;
        }
        // dying is the opposite of dominating, however little damage the numbers show (a core hit ends a run long before the hit points do)
        self.last_dominance = if t.died { 0.0 } else { (1.0 - t.taken / t.player_ehp.max(1.0)).clamp(0.0, 1.0) };
        if !shifted {
            if self.last_dominance > 0.6 {
                self.pressure += 0.05 + 0.25 * (self.last_dominance - 0.6) / 0.4;
            } else if self.last_dominance < 0.25 {
                self.pressure -= 0.15;
            }
            self.pressure += DRIFT_PER_WAVE;
        }
        self.pressure = self.pressure.clamp(0.0, MAX_PRESSURE);
        ModelUpdate { shifted, dominance: self.last_dominance }
    }

    /// Replace anything a hostile file could have broken: NaN, infinities, negatives, absurd sizes.
    pub fn sanitize(&mut self) {
        let fix = |a: &mut [f64; STYLE_KEYS]| {
            for v in a.iter_mut() {
                if !v.is_finite() || *v < 0.0 {
                    *v = 0.0;
                }
                *v = v.min(1.0e9);
            }
        };
        fix(&mut self.recent_damage);
        fix(&mut self.slow_damage);
        fix(&mut self.recent_kills);
        fix(&mut self.slow_kills);
        if !self.pressure.is_finite() {
            self.pressure = 0.0;
        }
        self.pressure = self.pressure.clamp(0.0, MAX_PRESSURE);
        if !self.last_dominance.is_finite() {
            self.last_dominance = 0.0;
        }
        self.last_dominance = self.last_dominance.clamp(0.0, 1.0);
        if !self.scale.is_finite() || self.scale < 0.0 {
            self.scale = 0.0;
        }
        self.scale = self.scale.min(1.0e9);
        self.waves_since_shift = self.waves_since_shift.min(9999);
        self.shift_count = self.shift_count.min(9999);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wave(dmg: [f32; 4], kills: [u32; 4], taken: f32) -> WaveTelemetry {
        let (mut d, mut k) = ([0.0; STYLE_KEYS], [0; STYLE_KEYS]);
        d[..4].copy_from_slice(&dmg);
        k[..4].copy_from_slice(&kills);
        WaveTelemetry {
            wave: 1,
            dmg_by_weapon: d,
            kills_by_weapon: k,
            taken,
            player_ehp: 1000.0,
            enemies: vec![crate::telemetry::EnemyRecord { hp: 400.0, ..Default::default() }],
            ..Default::default()
        }
    }

    #[test]
    fn pressure_ratchets_when_the_player_is_untouched_and_eases_when_hurt() {
        let mut m = PlayerModel::default();
        for _ in 0..5 {
            m.end_wave(&wave([200.0, 0.0, 0.0, 0.0], [5, 0, 0, 0], 20.0));
        }
        let high = m.pressure;
        assert!(high > 0.5, "untouched player raises pressure: {high}");
        for _ in 0..3 {
            m.end_wave(&wave([200.0, 0.0, 0.0, 0.0], [5, 0, 0, 0], 900.0));
        }
        assert!(m.pressure < high, "a hurt player eases it: {} vs {high}", m.pressure);
        for _ in 0..200 {
            m.end_wave(&wave([200.0, 0.0, 0.0, 0.0], [5, 0, 0, 0], 0.0));
        }
        assert!(m.pressure <= MAX_PRESSURE);
    }

    #[test]
    fn dying_counts_as_losing_whatever_the_damage_numbers_say() {
        let mut m = PlayerModel::default();
        m.pressure = 2.0;
        let mut t = wave([200.0, 0.0, 0.0, 0.0], [5, 0, 0, 0], 20.0);
        t.died = true;
        let u = m.end_wave(&t);
        assert_eq!(u.dominance, 0.0);
        assert!(m.pressure < 2.0, "pressure eases after a death: {}", m.pressure);
    }

    #[test]
    fn a_change_of_style_is_detected_halves_pressure_and_respects_the_cooldown() {
        let mut m = PlayerModel::default();
        for _ in 0..30 {
            m.end_wave(&wave([300.0, 0.0, 0.0, 0.0], [6, 0, 0, 0], 100.0));
        }
        assert_eq!(m.shift_count, 0, "a steady style is not a shift");
        let before = m.pressure;
        let mut shifted_at = None;
        for w in 0..10 {
            let u = m.end_wave(&wave([0.0, 0.0, 300.0, 0.0], [0, 0, 6, 0], 100.0));
            if u.shifted {
                shifted_at = Some(w);
                break;
            }
        }
        assert!(shifted_at.is_some(), "switching from kinetic to explosive must register");
        assert_eq!(m.shift_count, 1);
        assert!(m.pressure < before + 0.5, "pressure eased: {} from {before}", m.pressure);
        // right after a shift the cooldown blocks another
        let u = m.end_wave(&wave([300.0, 0.0, 0.0, 0.0], [6, 0, 0, 0], 100.0));
        assert!(!u.shifted);
    }

    #[test]
    fn the_damage_floor_follows_the_size_of_the_game() {
        let mut small = PlayerModel::default();
        let mut big = PlayerModel::default();
        let mk = |ehp: f32, d: f32| WaveTelemetry {
            dmg_by_weapon: {
                let mut a = [0.0; STYLE_KEYS];
                a[0] = d;
                a
            },
            player_ehp: 1000.0,
            enemies: vec![crate::telemetry::EnemyRecord { hp: ehp, ..Default::default() }],
            ..Default::default()
        };
        small.end_wave(&mk(100.0, 80.0));
        big.end_wave(&mk(10_000.0, 80.0));
        assert!(small.scale < big.scale);
    }

    #[test]
    fn hostile_numbers_are_cleaned() {
        let mut m = PlayerModel {
            pressure: f32::NAN,
            recent_damage: [f64::INFINITY; STYLE_KEYS],
            slow_kills: [-5.0; STYLE_KEYS],
            scale: f64::NAN,
            ..Default::default()
        };
        m.sanitize();
        assert_eq!(m.pressure, 0.0);
        assert!(m.recent_damage.iter().all(|v| v.is_finite() && *v <= 1.0e9));
        assert!(m.slow_kills.iter().all(|v| *v == 0.0));
        assert_eq!(m.scale, 0.0);
    }
}
