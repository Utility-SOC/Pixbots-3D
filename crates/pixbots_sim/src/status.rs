//! Elemental status effects (phase 4; G's `StatusEffectRunner`): burning, poisoned, frozen, paralysed.
//!
//! A packet shot carries one dominant element. When it lands on a bot, that element's status starts or refreshes:
//! - **Fire** burns: damage over time scaled by the shot (never below 5/s), 3 s.
//! - **Poison** poisons: damage over time scaled by the shot (never below 4/s), 7 s, and a 20% slow.
//! - **Ice** freezes: a 60% slow for 2.5 s.
//! - **Lightning** paralyses for 0.4 s (the bot cannot move), then cannot be paralysed again for 3 s, so it never locks a bot down for good.
//!
//! All numbers are G's where G has one. Everything is a pure function of the shots that land, never of the wall clock, and nothing here is
//! hashed while no status is running, so the default hashes stay put.

use crate::hash::StateHasher;

/// Synergy indices used by `Shot::elem` (see `projectile::SYNERGIES`).
pub const FIRE: u8 = 1;
pub const ICE: u8 = 2;
pub const LIGHTNING: u8 = 3;
pub const POISON: u8 = 5;

pub const BURN_SECONDS: f32 = 3.0;
pub const POISON_SECONDS: f32 = 7.0;
pub const FREEZE_SECONDS: f32 = 2.5;
pub const PARALYSE_SECONDS: f32 = 0.4;
/// After a paralysis ends the bot shrugs off another for this long.
pub const PARALYSE_IMMUNE_SECONDS: f32 = 3.0;

const BURN_BASE_DPS: f32 = 5.0;
const BURN_PER_DAMAGE: f32 = 5.0 / 120.0;
const POISON_BASE_DPS: f32 = 4.0;
const POISON_PER_DAMAGE: f32 = 4.0 / 120.0;

/// The statuses running on one bot.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Status {
    pub burning: f32,
    pub burn_dps: f32,
    pub poisoned: f32,
    pub poison_dps: f32,
    pub frozen: f32,
    pub paralysed: f32,
    /// Counts down after a paralysis so it cannot be chained.
    pub paralyse_immune: f32,
}

impl Status {
    pub fn any(&self) -> bool {
        self.burning > 0.0 || self.poisoned > 0.0 || self.frozen > 0.0 || self.paralysed > 0.0 || self.paralyse_immune > 0.0
    }

    /// A shot of `damage` and dominant element `elem` lands: start or refresh that element's status. A burn or poison already running keeps
    /// the stronger of the two intensities.
    pub fn apply(&mut self, elem: u8, damage: f32) {
        match elem {
            FIRE => {
                let dps = BURN_BASE_DPS.max(damage * BURN_PER_DAMAGE);
                self.burn_dps = if self.burning > 0.0 { self.burn_dps.max(dps) } else { dps };
                self.burning = BURN_SECONDS;
            }
            POISON => {
                let dps = POISON_BASE_DPS.max(damage * POISON_PER_DAMAGE);
                self.poison_dps = if self.poisoned > 0.0 { self.poison_dps.max(dps) } else { dps };
                self.poisoned = POISON_SECONDS;
            }
            ICE => self.frozen = FREEZE_SECONDS,
            LIGHTNING => {
                if self.paralysed <= 0.0 && self.paralyse_immune <= 0.0 {
                    self.paralysed = PARALYSE_SECONDS;
                }
            }
            _ => {}
        }
    }

    /// Damage per second the running statuses deal right now.
    pub fn dps(&self) -> f32 {
        (if self.burning > 0.0 { self.burn_dps } else { 0.0 }) + (if self.poisoned > 0.0 { self.poison_dps } else { 0.0 })
    }

    /// Multiplier on the bot's speed.
    pub fn speed_mult(&self) -> f32 {
        if self.paralysed > 0.0 {
            return 0.0;
        }
        let mut m = 1.0;
        if self.frozen > 0.0 {
            m *= 0.4;
        }
        if self.poisoned > 0.0 {
            m *= 0.8;
        }
        m
    }

    /// Advance `dt` seconds.
    pub fn step(&mut self, dt: f32) {
        for t in [&mut self.burning, &mut self.poisoned, &mut self.frozen] {
            *t = (*t - dt).max(0.0);
        }
        if self.paralysed > 0.0 {
            self.paralysed -= dt;
            if self.paralysed <= 0.0 {
                self.paralysed = 0.0;
                self.paralyse_immune = PARALYSE_IMMUNE_SECONDS;
            }
        } else {
            self.paralyse_immune = (self.paralyse_immune - dt).max(0.0);
        }
    }

    pub fn hash_into(&self, h: &mut StateHasher) {
        for v in [self.burning, self.burn_dps, self.poisoned, self.poison_dps, self.frozen, self.paralysed, self.paralyse_immune] {
            h.f32(v);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fire_burns_for_three_seconds_and_a_bigger_shot_burns_harder() {
        let mut s = Status::default();
        s.apply(FIRE, 120.0);
        assert!((s.dps() - 5.0).abs() < 1e-4, "a 120 shot burns for 5/s");
        s.apply(FIRE, 600.0);
        assert!((s.dps() - 25.0).abs() < 1e-4, "a 600 shot burns for 25/s");
        s.apply(FIRE, 120.0);
        assert!((s.dps() - 25.0).abs() < 1e-4, "a weaker shot does not weaken a running burn");
        for _ in 0..182 {
            s.step(1.0 / 60.0);
        }
        assert!(s.burning <= 0.0 && s.dps() == 0.0, "it is over after 3 s");
    }

    #[test]
    fn poison_and_ice_slow_and_paralysis_cannot_be_chained() {
        let mut s = Status::default();
        s.apply(ICE, 100.0);
        assert!((s.speed_mult() - 0.4).abs() < 1e-6);
        s.apply(POISON, 100.0);
        assert!((s.speed_mult() - 0.32).abs() < 1e-5, "frozen and poisoned slows multiply");
        let mut p = Status::default();
        p.apply(LIGHTNING, 100.0);
        assert_eq!(p.speed_mult(), 0.0, "paralysed bots cannot move");
        for _ in 0..30 {
            p.step(1.0 / 60.0);
        }
        assert!(p.speed_mult() > 0.0, "0.4 s later it moves again");
        p.apply(LIGHTNING, 100.0);
        assert!(p.speed_mult() > 0.0, "and shrugs off the next bolt");
        for _ in 0..200 {
            p.step(1.0 / 60.0);
        }
        p.apply(LIGHTNING, 100.0);
        assert_eq!(p.speed_mult(), 0.0, "immunity wears off");
    }

    #[test]
    fn an_idle_bot_has_no_status_and_hashes_nothing() {
        assert!(!Status::default().any());
    }
}
