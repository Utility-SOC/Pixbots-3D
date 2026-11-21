//! Major Tom's table visits (design in `docs/DIFFICULTY_AND_CAT.md`). From wave 75 of the story, at a chance that depends on the
//! difficulty tier, Frank's cat (in a small space suit) jumps onto the table: a shadow circle marks the landing for two seconds, the
//! landing thump knocks bots in the circle away (a shove, never damage), then he sits for twenty seconds with telegraphed tail swipes and
//! wanders off. Standing beside him for a few seconds pets him: a reward, once. Pure state machine: callers pass the dt and the bots.
//!
//! He is invulnerable: nothing damages him. But he has a body shots can hit. A hit or two earns an annoyed meow; too many in a short while
//! (`HISS_THRESHOLD`, with older hits fading over `STRIKE_DECAY_SECONDS`) and he hisses and turns hostile for `HOSTILE_SECONDS`: he chases the nearest
//! bot, whoever's it is, and every `SWAT_PERIOD` seconds (after a half-second wind-up) swats everything near him across the field, hurting it badly.
//! A hostile cat pays no petting reward. He also meows now and then on his own while he sits.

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

/// His body for shots: a cylinder this wide and tall (he is about 34 m long and 32 m to the top of his helmet).
pub const HIT_RADIUS: f32 = 22.0;
pub const HIT_HEIGHT: f32 = 34.0;
/// Weighted hits needed (within the fading window) to make him hiss; a shot is 1, a blast 3.
pub const HISS_THRESHOLD: f32 = 7.0;
pub const STRIKE_DECAY_SECONDS: f32 = 2.5;
pub const PROTEST_COOLDOWN: f32 = 1.5;
pub const HOSTILE_SECONDS: f32 = 20.0;
pub const CHASE_SPEED: f32 = 42.0;
pub const SWAT_REACH: f32 = 48.0;
pub const SWAT_PERIOD: f32 = 1.6;
pub const SWAT_WINDUP: f32 = 0.5;
pub const SWAT_RADIUS: f32 = 62.0;
/// A swatted bot's launch: horizontal and vertical speed (m/s), the damage of the swat (on the flank that faced him, so the core is hurt less than the
/// cubes around it), and of the landing (on the legs).
pub const THROW_H: f32 = 90.0;
pub const THROW_V: f32 = 45.0;
pub const SWAT_DAMAGE: f32 = 140.0;
pub const LAND_DAMAGE: f32 = 90.0;
/// Seconds between his spontaneous meows (drawn between these).
pub const MEOW_MIN: f32 = 3.5;
pub const MEOW_MAX: f32 = 9.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    /// The landing circle is shown; he lands when the timer ends.
    Telegraph,
    Sitting,
    /// Provoked: he hisses, chases the nearest bot and swats.
    Hostile,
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
    /// Seconds until his next spontaneous meow.
    pub meow_in: f32,
    /// Recent hits, weighted, fading with `STRIKE_DECAY_SECONDS`.
    pub strikes: f32,
    pub protest_cd: f32,
    pub hostile_left: f32,
    /// Seconds since his last swat (hostile only); the wind-up is the last `SWAT_WINDUP` of the period.
    pub swat_t: f32,
    /// The way he faces (radians; 0 is +x, the way his model sits). Only a hostile cat turns, toward whoever he is hunting.
    pub facing: f32,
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
    /// A meow: on his own, or (`protest`) because something hit him.
    Meow { pos: [f32; 2], protest: bool },
    /// Too many hits: he hisses and turns hostile.
    Hiss { pos: [f32; 2] },
    /// A hostile swat landed: throw and hurt everything within the radius of `pos`.
    Swat { pos: [f32; 2], radius: f32 },
    /// His temper is over; he leaves.
    Calmed { pos: [f32; 2] },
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
        Cat { pos, phase: Phase::Telegraph, t: 0.0, swipe_t: 0.0, pet_progress: 0.0, petted: false, meow_in: MEOW_MIN, strikes: 0.0, protest_cd: 0.0, hostile_left: 0.0, swat_t: 0.0, facing: 0.0 }
    }

    /// Advance by `dt`. `player` is the player's (x, z) if alive, `bots` every living bot's (x, z) (what a hostile cat hunts), `rng` the event
    /// stream (the gaps between meows). Returns the events and whether the visit is over.
    pub fn step(&mut self, dt: f32, player: Option<[f32; 2]>, bots: &[[f32; 2]], rng: &mut Rng) -> (Vec<CatEvent>, bool) {
        let mut ev = Vec::new();
        self.t += dt;
        self.strikes *= (-dt / STRIKE_DECAY_SECONDS).exp();
        self.protest_cd = (self.protest_cd - dt).max(0.0);
        if matches!(self.phase, Phase::Sitting | Phase::Leaving) {
            self.meow_in -= dt;
            if self.meow_in <= 0.0 {
                ev.push(CatEvent::Meow { pos: self.pos, protest: false });
                self.meow_in = MEOW_MIN + rng.next_f32() * (MEOW_MAX - MEOW_MIN);
            }
        }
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
            Phase::Hostile => {
                self.hostile_left -= dt;
                self.swat_t += dt;
                let nearest = bots.iter().copied().map(|b| (b, (b[0] - self.pos[0]).hypot(b[1] - self.pos[1]))).min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
                if let Some((b, d)) = nearest {
                    if d > 0.5 {
                        self.facing = (b[1] - self.pos[1]).atan2(b[0] - self.pos[0]);
                    }
                    if d > SWAT_REACH * 0.8 {
                        let k = (CHASE_SPEED * dt).min(d);
                        self.pos[0] += (b[0] - self.pos[0]) / d * k;
                        self.pos[1] += (b[1] - self.pos[1]) / d * k;
                    }
                    if self.swat_t >= SWAT_PERIOD && d <= SWAT_REACH + 10.0 {
                        ev.push(CatEvent::Swat { pos: self.pos, radius: SWAT_RADIUS });
                        self.swat_t = 0.0;
                    }
                } else {
                    self.swat_t = self.swat_t.min(SWAT_PERIOD); // nobody to swat: wait with the paw raised
                }
                if self.hostile_left <= 0.0 {
                    ev.push(CatEvent::Calmed { pos: self.pos });
                    self.phase = Phase::Leaving;
                    self.t = 0.0;
                }
            }
            Phase::Leaving => {}
        }
        let over = self.phase == Phase::Leaving && self.t >= LEAVE_SECONDS;
        (ev, over)
    }

    /// Can shots hit him? Not while he is still falling, and nothing he does while leaving changes that.
    pub fn solid(&self) -> bool {
        self.phase != Phase::Telegraph
    }

    /// Where (as a fraction of the segment) a shot from `p0` to `p1` first enters his body, if it does.
    pub fn hit_by_segment(&self, p0: [f32; 3], p1: [f32; 3]) -> Option<f32> {
        if !self.solid() {
            return None;
        }
        // the segment against the circle of HIT_RADIUS in x, z (a quadratic), then the height at that point
        let (dx, dz) = (p1[0] - p0[0], p1[2] - p0[2]);
        let (fx, fz) = (p0[0] - self.pos[0], p0[2] - self.pos[1]);
        let a = dx * dx + dz * dz;
        let inside = |t: f32| {
            let y = p0[1] + (p1[1] - p0[1]) * t;
            y >= 0.0 && y <= HIT_HEIGHT
        };
        if a < 1e-9 {
            return if fx.hypot(fz) <= HIT_RADIUS && inside(0.0) { Some(0.0) } else { None };
        }
        let b = 2.0 * (fx * dx + fz * dz);
        let c = fx * fx + fz * fz - HIT_RADIUS * HIT_RADIUS;
        if c <= 0.0 {
            return if inside(0.0) { Some(0.0) } else { None }; // starts inside
        }
        let disc = b * b - 4.0 * a * c;
        if disc < 0.0 {
            return None;
        }
        let t = (-b - disc.sqrt()) / (2.0 * a);
        if (0.0..=1.0).contains(&t) && inside(t) {
            Some(t)
        } else {
            None
        }
    }

    /// Something hit him (`weight` 1 for a shot, 3 for a blast). He is never hurt; he complains, and enough hits in a short while make him hiss and
    /// turn hostile. A hostile or leaving cat takes no notice.
    pub fn struck(&mut self, weight: f32) -> Vec<CatEvent> {
        let mut ev = Vec::new();
        if self.phase != Phase::Sitting {
            return ev;
        }
        self.strikes += weight;
        if self.strikes >= HISS_THRESHOLD {
            self.phase = Phase::Hostile;
            self.t = 0.0;
            self.hostile_left = HOSTILE_SECONDS;
            self.swat_t = 0.0;
            self.pet_progress = 0.0;
            self.petted = true; // no reward from a cat you provoked
            ev.push(CatEvent::Hiss { pos: self.pos });
        } else if self.protest_cd <= 0.0 {
            self.protest_cd = PROTEST_COOLDOWN;
            ev.push(CatEvent::Meow { pos: self.pos, protest: true });
        }
        ev
    }

    /// 0..1 while a hostile swat is winding up (the last half second before it lands); 0 otherwise.
    pub fn swat_windup(&self) -> f32 {
        if self.phase != Phase::Hostile {
            return 0.0;
        }
        ((self.swat_t - (SWAT_PERIOD - SWAT_WINDUP)) / SWAT_WINDUP).clamp(0.0, 1.0)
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
            let (e, o) = cat.step(dt, None, &[], &mut Rng::new(1));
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
            cat.step(1.0 / 60.0, None, &[], &mut Rng::new(1));
        }
        assert_eq!(cat.swipe_warning(), 0.0);
        for _ in 0..(4.0 * 60.0) as usize {
            cat.step(1.0 / 60.0, None, &[], &mut Rng::new(1));
        }
        assert_eq!(cat.swipe_warning(), 0.0, "4 s in, nothing yet");
        for _ in 0..(1.0 * 60.0) as usize {
            cat.step(1.0 / 60.0, None, &[], &mut Rng::new(1));
        }
        assert!(cat.swipe_warning() > 0.3 && cat.swipe_warning() < 1.0, "the arc is growing: {}", cat.swipe_warning());
    }

    #[test]
    fn petting_pays_once_and_wandering_off_resets_the_progress() {
        let mut cat = Cat::arriving([0.0, 0.0]);
        for _ in 0..130 {
            cat.step(1.0 / 60.0, Some([500.0, 0.0]), &[], &mut Rng::new(1));
        }
        let mut paid = 0;
        // a bit of petting, then away, then back: progress decays when away
        for _ in 0..120 {
            cat.step(1.0 / 60.0, Some([10.0, 0.0]), &[], &mut Rng::new(1));
        }
        let p = cat.pet_progress;
        assert!(p > 1.5 && p < PET_SECONDS);
        for _ in 0..60 {
            cat.step(1.0 / 60.0, Some([500.0, 0.0]), &[], &mut Rng::new(1));
        }
        assert!(cat.pet_progress < p);
        for _ in 0..600 {
            let (e, _) = cat.step(1.0 / 60.0, Some([10.0, 0.0]), &[], &mut Rng::new(1));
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

    fn seated() -> Cat {
        let mut cat = Cat::arriving([0.0, 0.0]);
        let mut r = Rng::new(3);
        for _ in 0..(TELEGRAPH_SECONDS * 60.0) as usize + 2 {
            cat.step(1.0 / 60.0, None, &[], &mut r);
        }
        assert_eq!(cat.phase, Phase::Sitting);
        cat
    }

    #[test]
    fn he_has_a_body_shots_can_hit_but_not_while_he_is_still_falling() {
        let mut cat = Cat::arriving([100.0, 50.0]);
        assert!(!cat.solid() && cat.hit_by_segment([0.0, 10.0, 50.0], [300.0, 10.0, 50.0]).is_none(), "nothing to hit in the telegraph");
        cat.phase = Phase::Sitting;
        let t = cat.hit_by_segment([0.0, 10.0, 50.0], [300.0, 10.0, 50.0]).unwrap();
        assert!((t * 300.0 - (100.0 - HIT_RADIUS)).abs() < 0.5, "enters at his near edge: {}", t * 300.0);
        assert!(cat.hit_by_segment([0.0, HIT_HEIGHT + 5.0, 50.0], [300.0, HIT_HEIGHT + 5.0, 50.0]).is_none(), "over his helmet");
        assert!(cat.hit_by_segment([0.0, 10.0, 200.0], [300.0, 10.0, 200.0]).is_none(), "wide of him");
        assert!(cat.hit_by_segment([0.0, 10.0, 50.0], [60.0, 10.0, 50.0]).is_none(), "stops short");
        assert_eq!(cat.hit_by_segment([100.0, 10.0, 50.0], [300.0, 10.0, 50.0]), Some(0.0), "a shot that starts inside him counts at once");
    }

    #[test]
    fn a_hit_or_two_earns_a_protest_but_never_damage_and_too_many_make_him_hiss_and_turn_hostile() {
        let mut cat = seated();
        let ev = cat.struck(1.0);
        assert_eq!(ev, vec![CatEvent::Meow { pos: [0.0, 0.0], protest: true }], "an annoyed meow");
        assert!(cat.struck(1.0).is_empty(), "not another one inside the cooldown");
        assert_eq!(cat.phase, Phase::Sitting);
        let mut hissed = false;
        for _ in 0..10 {
            hissed |= cat.struck(1.0).iter().any(|e| matches!(e, CatEvent::Hiss { .. }));
            if hissed {
                break;
            }
        }
        assert!(hissed && cat.phase == Phase::Hostile, "enough hits in a short while: hostile");
        assert_eq!(cat.hostile_left, HOSTILE_SECONDS);
        assert!(cat.petted, "a provoked cat pays no petting reward");
        assert!(cat.struck(5.0).is_empty(), "already angry: no more reactions");
    }

    #[test]
    fn hits_spread_over_time_never_add_up_and_a_blast_counts_three() {
        let mut cat = seated();
        let mut r = Rng::new(1);
        for _ in 0..10 {
            cat.struck(1.0);
            for _ in 0..(1.5 * 60.0) as usize {
                cat.step(1.0 / 60.0, None, &[], &mut r); // a hit every 1.5 s fades before the next
            }
        }
        assert_eq!(cat.phase, Phase::Sitting, "slow plinking only annoys him: strikes {}", cat.strikes);
        let mut cat = seated();
        cat.struck(3.0);
        cat.struck(3.0);
        assert_eq!(cat.phase, Phase::Sitting);
        cat.struck(3.0);
        assert_eq!(cat.phase, Phase::Hostile, "three blasts do it");
        let mut leaving = seated();
        leaving.phase = Phase::Leaving;
        assert!(leaving.struck(50.0).is_empty() && leaving.phase == Phase::Leaving, "a cat already leaving takes no notice");
    }

    #[test]
    fn a_hostile_cat_chases_the_nearest_bot_swats_on_a_beat_with_a_windup_then_calms_down() {
        let mut cat = seated();
        cat.phase = Phase::Hostile;
        cat.hostile_left = HOSTILE_SECONDS;
        cat.swat_t = 0.0;
        let bots = [[400.0, 0.0], [200.0, 0.0]];
        let mut r = Rng::new(2);
        let (mut swats, mut t, mut saw_windup, mut calmed) = (Vec::new(), 0.0f32, false, false);
        let mut over = false;
        while !over && t < 40.0 {
            let (ev, o) = cat.step(1.0 / 60.0, None, &bots, &mut r);
            saw_windup |= cat.swat_windup() > 0.0;
            for e in ev {
                match e {
                    CatEvent::Swat { radius, .. } => swats.push((t, radius)),
                    CatEvent::Calmed { .. } => calmed = true,
                    _ => {}
                }
            }
            over = o;
            t += 1.0 / 60.0;
        }
        assert!(cat.pos[0] > 100.0 && cat.pos[0] < 200.0, "he stopped near the nearer bot, not the far one: {:?}", cat.pos);
        assert!(swats.len() >= 8 && swats.len() <= 13, "a swat every {SWAT_PERIOD} s for {HOSTILE_SECONDS} s: {}", swats.len());
        assert!(swats.windows(2).all(|w| (w[1].0 - w[0].0 - SWAT_PERIOD).abs() < 0.05), "on a beat");
        assert!(swats.iter().all(|s| s.1 == SWAT_RADIUS));
        assert!(saw_windup && calmed && over, "a wind-up before each swat; the temper ends and he leaves");
        // nobody to hunt: he waits with his paw raised and does not swat
        let mut idle = seated();
        idle.phase = Phase::Hostile;
        idle.hostile_left = 5.0;
        let n = (0..200).map(|_| idle.step(1.0 / 60.0, None, &[], &mut r).0).flatten().filter(|e| matches!(e, CatEvent::Swat { .. })).count();
        assert_eq!(n, 0);
    }

    #[test]
    fn he_meows_on_his_own_while_he_sits_at_random_gaps_and_never_while_falling() {
        let mut cat = Cat::arriving([0.0, 0.0]);
        let mut r = Rng::new(11);
        let mut times = Vec::new();
        let mut t = 0.0f32;
        for _ in 0..(60.0 * 60.0) as usize / 2 {
            let (ev, over) = cat.step(1.0 / 60.0, None, &[], &mut r);
            for e in ev {
                if let CatEvent::Meow { protest: false, .. } = e {
                    times.push(t);
                }
            }
            t += 1.0 / 60.0;
            if over {
                break;
            }
        }
        assert!(times.len() >= 2, "a visit is 25 s: {times:?}");
        assert!(times.iter().all(|t| *t > TELEGRAPH_SECONDS), "never while he is still falling: {times:?}");
        for w in times.windows(2) {
            let gap = w[1] - w[0];
            assert!(gap >= MEOW_MIN - 0.05 && gap <= MEOW_MAX + 0.05, "gap {gap}");
        }
    }
}
