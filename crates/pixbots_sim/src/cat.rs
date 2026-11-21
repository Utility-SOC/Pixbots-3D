//! Major Tom's table visits (design in `docs/DIFFICULTY_AND_CAT.md`). From wave 75 of the story, at a chance that depends on the
//! difficulty tier, Frank's cat (in a small space suit) jumps onto the table: a shadow circle marks the landing for two seconds, the
//! landing thump knocks bots in the circle away (a shove, never damage), then he sits for twenty seconds with telegraphed tail swipes and
//! wanders off. Standing beside him for a few seconds pets him: a reward, once. Pure state machine: callers pass the dt and the bots.

use crate::game::Difficulty;
use crate::rng::Rng;

pub const FIRST_WAVE: u32 = 75;
pub const TELEGRAPH_SECONDS: f32 = 2.0;
pub const SIT_SECONDS: f32 = 20.0;
pub const LEAVE_SECONDS: f32 = 3.0;
pub const LANDING_RADIUS: f32 = 55.0;
pub const SWIPE_PERIOD: f32 = 6.0;
pub const SWIPE_TELEGRAPH: f32 = 1.5;
pub const SWIPE_RADIUS: f32 = 70.0;
pub const PET_RADIUS: f32 = 45.0;
pub const PET_SECONDS: f32 = 3.0;
/// Shove speed (m/s) given to a bot caught by the thump or a swipe.
pub const KNOCK_SPEED: f32 = 55.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    /// The landing circle is shown; he lands when the timer ends.
    Telegraph,
    Sitting,
    Leaving,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cat {
    pub pos: [f32; 2],
    pub phase: Phase,
    /// Seconds in the current phase.
    pub t: f32,
    /// Seconds since a swipe cycle began (sitting only); a swipe lands when it reaches the period, and is shown for the telegraph before.
    pub swipe_t: f32,
    pub pet_progress: f32,
    pub petted: bool,
}

/// What happened this tick (events for the world to apply and clients to show).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CatEvent {
    /// Landed: shove everything within the radius of `pos`.
    Thump { pos: [f32; 2], radius: f32 },
    /// A swipe landed.
    Swipe { pos: [f32; 2], radius: f32 },
    /// Petted long enough: pay out once.
    Petted,
}

/// Chance per wave that he visits (numbers to tune; G's friendly cat is 2 percent).
pub fn chance_per_wave(d: Difficulty) -> f32 {
    [0.04, 0.08, 0.12, 0.20][d.base()]
}

/// Whether this wave brings him: never before wave 75, never when the event is off, otherwise one roll on the seeded `event` stream.
pub fn visits(enabled: bool, wave: u32, d: Difficulty, rng: &mut Rng) -> bool {
    if !enabled || wave < FIRST_WAVE {
        return false;
    }
    rng.next_f32() < chance_per_wave(d)
}

impl Cat {
    /// A new visit, landing at `pos`.
    pub fn arriving(pos: [f32; 2]) -> Cat {
        Cat { pos, phase: Phase::Telegraph, t: 0.0, swipe_t: 0.0, pet_progress: 0.0, petted: false }
    }

    /// Advance by `dt`. `player` is the player's (x, z) if alive. Returns the events and whether the visit is over.
    pub fn step(&mut self, dt: f32, player: Option<[f32; 2]>) -> (Vec<CatEvent>, bool) {
        let mut ev = Vec::new();
        self.t += dt;
        match self.phase {
            Phase::Telegraph => {
                if self.t >= TELEGRAPH_SECONDS {
                    ev.push(CatEvent::Thump { pos: self.pos, radius: LANDING_RADIUS });
                    self.phase = Phase::Sitting;
                    self.t = 0.0;
                    self.swipe_t = 0.0;
                }
            }
            Phase::Sitting => {
                self.swipe_t += dt;
                if self.swipe_t >= SWIPE_PERIOD {
                    ev.push(CatEvent::Swipe { pos: self.pos, radius: SWIPE_RADIUS });
                    self.swipe_t = 0.0;
                }
                if let (Some(p), false) = (player, self.petted) {
                    if (p[0] - self.pos[0]).hypot(p[1] - self.pos[1]) <= PET_RADIUS {
                        self.pet_progress += dt;
                        if self.pet_progress >= PET_SECONDS {
                            self.petted = true;
                            ev.push(CatEvent::Petted);
                        }
                    } else {
                        self.pet_progress = (self.pet_progress - dt).max(0.0);
                    }
                }
                if self.t >= SIT_SECONDS {
                    self.phase = Phase::Leaving;
                    self.t = 0.0;
                }
            }
            Phase::Leaving => {}
        }
        let over = self.phase == Phase::Leaving && self.t >= LEAVE_SECONDS;
        (ev, over)
    }

    /// 0..1: how close the next swipe is to landing (the telegraph arc grows over its last 1.5 s); 0 when none is coming.
    pub fn swipe_warning(&self) -> f32 {
        if self.phase != Phase::Sitting {
            return 0.0;
        }
        ((self.swipe_t - (SWIPE_PERIOD - SWIPE_TELEGRAPH)) / SWIPE_TELEGRAPH).clamp(0.0, 1.0)
    }
}

/// The shove for a bot at (x, z) caught in a circle centred at `c` with `radius`: a velocity away from the centre, stronger near it, or None
/// outside. Always zero damage: the cat shoves, he never hurts.
pub fn knock(c: [f32; 2], radius: f32, bot: [f32; 2]) -> Option<[f32; 2]> {
    let (dx, dz) = (bot[0] - c[0], bot[1] - c[1]);
    let d = dx.hypot(dz);
    if d > radius {
        return None;
    }
    let (ux, uz) = if d < 0.01 { (1.0, 0.0) } else { (dx / d, dz / d) };
    let k = KNOCK_SPEED * (1.0 - 0.5 * d / radius);
    Some([ux * k, uz * k])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn he_never_visits_before_wave_75_or_when_off_and_visits_more_on_harder_tiers() {
        let mut r = Rng::new(1);
        for w in 1..75 {
            assert!(!visits(true, w, Difficulty::WhyAreYou, &mut r));
        }
        assert!(!(75..200).any(|w| visits(false, w, Difficulty::WhyAreYou, &mut r)));
        let count = |d: Difficulty| {
            let mut r = Rng::new(9);
            (0..5000).filter(|_| visits(true, 80, d, &mut r)).count()
        };
        let (c, n, h, y) = (count(Difficulty::Easy), count(Difficulty::Medium), count(Difficulty::Hard), count(Difficulty::WhyAreYou));
        assert_eq!(count(Difficulty::SpicyMedium), n, "spicy shares its plain tier's visit rate");
        assert!(0 < c && c < n && n < h && h < y, "{c} {n} {h} {y}");
        assert!((y as f32 / 5000.0 - 0.20).abs() < 0.03);
    }

    #[test]
    fn a_visit_telegraphs_thumps_sits_swipes_and_leaves_on_time() {
        let mut cat = Cat::arriving([100.0, 50.0]);
        let mut events = Vec::new();
        let mut t = 0.0f32;
        let dt = 1.0 / 60.0;
        let mut over = false;
        while !over && t < 60.0 {
            let (e, o) = cat.step(dt, None);
            events.extend(e.into_iter().map(|x| (t, x)));
            over = o;
            t += dt;
        }
        assert!(over);
        let thump = events.iter().find(|(_, e)| matches!(e, CatEvent::Thump { .. })).unwrap();
        assert!((thump.0 - TELEGRAPH_SECONDS).abs() < 0.05, "lands after the 2 s warning: {}", thump.0);
        let swipes: Vec<f32> = events.iter().filter(|(_, e)| matches!(e, CatEvent::Swipe { .. })).map(|(t, _)| *t).collect();
        assert_eq!(swipes.len(), 3, "20 s of sitting with a swipe every 6 s: {swipes:?}");
        assert!((t - (TELEGRAPH_SECONDS + SIT_SECONDS + LEAVE_SECONDS)).abs() < 0.1, "total {t}");
    }

    #[test]
    fn the_swipe_is_telegraphed_before_it_lands() {
        let mut cat = Cat::arriving([0.0, 0.0]);
        for _ in 0..(TELEGRAPH_SECONDS * 60.0) as usize + 1 {
            cat.step(1.0 / 60.0, None);
        }
        assert_eq!(cat.swipe_warning(), 0.0);
        for _ in 0..(4.0 * 60.0) as usize {
            cat.step(1.0 / 60.0, None);
        }
        assert_eq!(cat.swipe_warning(), 0.0, "4 s in, nothing yet");
        for _ in 0..(1.0 * 60.0) as usize {
            cat.step(1.0 / 60.0, None);
        }
        assert!(cat.swipe_warning() > 0.3 && cat.swipe_warning() < 1.0, "the arc is growing: {}", cat.swipe_warning());
    }

    #[test]
    fn petting_pays_once_and_wandering_off_resets_the_progress() {
        let mut cat = Cat::arriving([0.0, 0.0]);
        for _ in 0..130 {
            cat.step(1.0 / 60.0, Some([500.0, 0.0]));
        }
        let mut paid = 0;
        // a bit of petting, then away, then back: progress decays when away
        for _ in 0..120 {
            cat.step(1.0 / 60.0, Some([10.0, 0.0]));
        }
        let p = cat.pet_progress;
        assert!(p > 1.5 && p < PET_SECONDS);
        for _ in 0..60 {
            cat.step(1.0 / 60.0, Some([500.0, 0.0]));
        }
        assert!(cat.pet_progress < p);
        for _ in 0..600 {
            let (e, _) = cat.step(1.0 / 60.0, Some([10.0, 0.0]));
            paid += e.iter().filter(|x| matches!(x, CatEvent::Petted)).count();
        }
        assert_eq!(paid, 1, "paid exactly once");
        assert!(cat.petted);
    }

    #[test]
    fn the_knock_shoves_away_from_the_cat_harder_near_and_not_at_all_outside() {
        let c = [0.0, 0.0];
        let near = knock(c, 55.0, [10.0, 0.0]).unwrap();
        let far = knock(c, 55.0, [50.0, 0.0]).unwrap();
        assert!(near[0] > far[0] && far[0] > 0.0 && near[1].abs() < 1e-5);
        assert!(knock(c, 55.0, [60.0, 0.0]).is_none());
        assert!(knock(c, 55.0, [0.0, 0.0]).is_some(), "right under him still gets a shove");
        assert!(near[0].hypot(near[1]) <= KNOCK_SPEED + 1e-3, "bounded");
    }
}
