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
use pixbots_dmath::Det as _;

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
pub const THROW_H: f32 = 220.0;
pub const THROW_V: f32 = 65.0;
pub const SWAT_DAMAGE: f32 = 140.0;
pub const LAND_DAMAGE: f32 = 90.0;
/// Seconds between his spontaneous meows (drawn between these).
pub const MEOW_MIN: f32 = 3.5;
pub const MEOW_MAX: f32 = 9.0;
/// A pounce: from `POUNCE_MIN` to `POUNCE_MAX` metres away he crouches for `POUNCE_WINDUP` seconds, leaps for `LEAP_SECONDS` in an arc `LEAP_HEIGHT`
/// high, and lands with a slam on whoever he was after (the bot that hit him, if it is still standing, else the nearest). Then he recovers.
pub const POUNCE_MIN: f32 = 70.0;
pub const POUNCE_MAX: f32 = 240.0;
pub const POUNCE_WINDUP: f32 = 0.8;
pub const LEAP_SECONDS: f32 = 0.75;
pub const LEAP_HEIGHT: f32 = 30.0;
pub const POUNCE_RECOVER: f32 = 1.0;
pub const POUNCE_COOLDOWN: f32 = 5.5;
pub const SLAM_RADIUS: f32 = 40.0;
/// The slam kills every bot within this radius of the landing outright. The landing spot is fixed when the crouch begins, so there are
/// `POUNCE_WINDUP + LEAP_SECONDS` seconds to get out of the radius.
/// His hit height: crouched he is lower.
pub const HIT_HEIGHT_CROUCHED: f32 = 24.0;

/// Playing with the dead: after a slam kills something he plays with the wreck like a cat with a dead mouse, through the six acts of `PLAY_ACTS` in order
/// (his temper clock waits while he plays), then he is bored and leaves it.
pub const PLAY_ACTS: [PlayAct; 6] = [PlayAct::Bat, PlayAct::Shake, PlayAct::Bat, PlayAct::Kick, PlayAct::Bat, PlayAct::Shake];
pub const PLAY_WALK: f32 = 75.0;
pub const PLAY_REACH: f32 = 16.0;
pub const BAT_WINDUP: f32 = 0.35;
pub const BAT_SPEED: f32 = 55.0;
pub const BAT_LOFT: f32 = 26.0;
pub const BAT_SWING: f32 = 0.25;
pub const SHAKE_SECONDS: f32 = 1.8;
pub const TOSS_SPEED: f32 = 55.0;
pub const TOSS_LOFT: f32 = 36.0;
pub const KICK_HOLD: f32 = 0.9;
pub const KICK_SPEED: f32 = 120.0;
pub const KICK_LOFT: f32 = 60.0;
pub const KICK_AFTER: f32 = 0.7;

// The tail whip: provoked, his tail flails flat across the table behind him in a wide fast sweep, and it hurts. Anything it sweeps takes a blow and is thrown
// sideways along the sweep (and a little away from him). The shape is the one the renderer draws (`tail_sway`).
/// Where the tail starts, behind his middle along his own axis (m), and how long it is.
pub const TAIL_BASE: f32 = 17.0;
pub const TAIL_LEN: f32 = 28.0;
/// A bot is hit when its middle is this close to the tail (the tail's own thickness plus a bot's body).
pub const TAIL_HIT_RADIUS: f32 = 9.0;
pub const TAIL_DAMAGE: f32 = 45.0;
pub const TAIL_KNOCK_H: f32 = 150.0;
pub const TAIL_KNOCK_V: f32 = 40.0;
/// A bot the tail has just hit cannot be hit by it again for this long (it is thrown clear, and a flail would otherwise hit it every tick).
pub const TAIL_COOLDOWN: f32 = 0.9;

/// The tail's sweep angle (radians about the vertical, 0 straight back) at clock `t` seconds, wider and faster as a pounce winds up (`windup` 0..1).
pub fn tail_sway(t: f32, windup: f32) -> f32 {
    (1.0 + 0.5 * windup) * (0.95 * (t * 9.0).dsin() + 0.18 * (t * 23.0).dsin())
}

/// What he does with the wreck.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayAct {
    /// Walk up, wind up and bat it across the table with a paw.
    Bat,
    /// Grab it in his mouth, shake it hard and toss it.
    Shake,
    /// Flop on his back, hold it over his hind feet and kick it very hard.
    Kick,
}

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
    /// Height above the table (m): only while leaping.
    pub y: f32,
    /// The mech (index plus one) that last hit him, 0 for none: the bot he holds a grudge against, and where it is now (set by the world each tick,
    /// None if it is gone).
    pub grudge: u8,
    pub grudge_at: Option<[f32; 2]>,
    /// Pounce state: seconds of crouch left before the leap, of the leap left, where it started and where it will land (fixed when the crouch begins),
    /// the recovery after the landing, and the cooldown.
    pub crouch_t: f32,
    pub leap_t: f32,
    pub leap_from: [f32; 2],
    pub leap_to: [f32; 2],
    pub recover: f32,
    pub pounce_cd: f32,
    /// The wreck he is playing with: the mech index plus one (0 for none), where it is, how it moves, and how it is turned.
    pub toy: u8,
    pub toy_p: [f32; 3],
    pub toy_v: [f32; 3],
    pub toy_spin: f32,
    /// Which act of `PLAY_ACTS` he is on, the stage inside it (0 walk up, 1 wind up or hold, 2 the blow, 3 watch where it lands), seconds in the stage, the
    /// direction he settled on, and whether the wreck is held (in his mouth or over his feet).
    pub play_n: u8,
    pub play_stage: u8,
    pub play_t: f32,
    pub play_face: f32,
    pub held: bool,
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
    /// He leaps from `from` toward `to`.
    Pounce { from: [f32; 2], to: [f32; 2] },
    /// He landed: throw and hurt everything within the radius of `pos`, harder than a swat.
    Slam { pos: [f32; 2], radius: f32 },
    /// His tail swept a bot at `pos` (hurt and thrown).
    TailHit { pos: [f32; 2] },
    /// He did something to the wreck: a blow, a grab, a flip onto his back, a kick.
    Play { act: PlayMove, pos: [f32; 2] },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayMove {
    Bat,
    Grab,
    Toss,
    Flip,
    Kick,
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
        Cat {
            pos,
            phase: Phase::Telegraph,
            t: 0.0,
            swipe_t: 0.0,
            pet_progress: 0.0,
            petted: false,
            meow_in: MEOW_MIN,
            strikes: 0.0,
            protest_cd: 0.0,
            hostile_left: 0.0,
            swat_t: 0.0,
            facing: 0.0,
            y: 0.0,
            grudge: 0,
            grudge_at: None,
            crouch_t: 0.0,
            leap_t: 0.0,
            leap_from: [0.0; 2],
            leap_to: [0.0; 2],
            recover: 0.0,
            pounce_cd: 0.0,
            toy: 0,
            toy_p: [0.0; 3],
            toy_v: [0.0; 3],
            toy_spin: 0.0,
            play_n: 0,
            play_stage: 0,
            play_t: 0.0,
            play_face: 0.0,
            held: false,
        }
    }

    /// Advance by `dt`. `player` is the player's (x, z) if alive, `bots` every living bot's (x, z) (what a hostile cat hunts), `rng` the event
    /// stream (the gaps between meows). Returns the events and whether the visit is over.
    pub fn step(&mut self, dt: f32, player: Option<[f32; 2]>, bots: &[[f32; 2]], rng: &mut Rng) -> (Vec<CatEvent>, bool) {
        let mut ev = Vec::new();
        self.t += dt;
        self.strikes *= (-dt / STRIKE_DECAY_SECONDS).dexp();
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
                    if (p[0] - self.pos[0]).dhypot(p[1] - self.pos[1]) <= PET_RADIUS {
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
                if self.toy == 0 {
                    self.hostile_left -= dt; // his temper clock waits while he plays with the dead
                }
                self.swat_t += dt;
                self.pounce_cd = (self.pounce_cd - dt).max(0.0);
                let dist = |b: [f32; 2]| (b[0] - self.pos[0]).dhypot(b[1] - self.pos[1]);
                let nearest = bots.iter().copied().map(|b| (b, dist(b))).min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
                // whoever hit him, if it is still standing; otherwise the nearest bot
                let target = self.grudge_at.map(|g| (g, dist(g))).or(nearest);
                if self.toy > 0 {
                    self.play(dt, bots, &mut ev);
                } else if self.leap_t > 0.0 {
                    // in the air: along the arc toward where the target was when he launched
                    self.leap_t = (self.leap_t - dt).max(0.0);
                    let p = 1.0 - self.leap_t / LEAP_SECONDS;
                    self.pos = [self.leap_from[0] + (self.leap_to[0] - self.leap_from[0]) * p, self.leap_from[1] + (self.leap_to[1] - self.leap_from[1]) * p];
                    self.y = 4.0 * LEAP_HEIGHT * p * (1.0 - p);
                    if self.leap_t <= 0.0 {
                        self.y = 0.0;
                        ev.push(CatEvent::Slam { pos: self.pos, radius: SLAM_RADIUS });
                        self.recover = POUNCE_RECOVER;
                        self.swat_t = 0.0;
                    }
                } else if self.recover > 0.0 {
                    self.recover = (self.recover - dt).max(0.0);
                } else if self.crouch_t > 0.0 {
                    // the wind-up: low and still, eyes on the target
                    self.crouch_t = (self.crouch_t - dt).max(0.0);
                    if let Some((b, d)) = target {
                        if d > 0.5 {
                            self.facing = (b[1] - self.pos[1]).datan2(b[0] - self.pos[0]);
                        }
                    }
                    if self.crouch_t <= 0.0 {
                        let to = self.leap_to;
                        self.leap_from = self.pos;
                        self.leap_t = LEAP_SECONDS;
                        ev.push(CatEvent::Pounce { from: self.pos, to });
                    }
                } else if let Some((b, d)) = target {
                    if d > 0.5 {
                        self.facing = (b[1] - self.pos[1]).datan2(b[0] - self.pos[0]);
                    }
                    if self.pounce_cd <= 0.0 && (POUNCE_MIN..=POUNCE_MAX).contains(&d) {
                        self.crouch_t = POUNCE_WINDUP;
                        self.pounce_cd = POUNCE_COOLDOWN;
                        self.leap_to = b; // the landing spot is fixed now (the renderer rings it), so a bot that moves can get out
                    } else {
                        if d > SWAT_REACH * 0.8 {
                            let k = (CHASE_SPEED * dt).min(d);
                            self.pos[0] += (b[0] - self.pos[0]) / d * k;
                            self.pos[1] += (b[1] - self.pos[1]) / d * k;
                        }
                        if self.swat_t >= SWAT_PERIOD && d <= SWAT_REACH + 10.0 {
                            ev.push(CatEvent::Swat { pos: self.pos, radius: SWAT_RADIUS });
                            self.swat_t = 0.0;
                        }
                    }
                } else {
                    self.swat_t = self.swat_t.min(SWAT_PERIOD); // nobody to swat: wait with the paw raised
                }
                if self.hostile_left <= 0.0 {
                    ev.push(CatEvent::Calmed { pos: self.pos });
                    self.toy = 0;
                    self.held = false;
                    self.phase = Phase::Leaving;
                    self.t = 0.0;
                    self.y = 0.0;
                    self.leap_t = 0.0;
                    self.crouch_t = 0.0;
                }
            }
            Phase::Leaving => {}
        }
        let over = self.phase == Phase::Leaving && self.t >= LEAVE_SECONDS;
        (ev, over)
    }

    /// A slam killed something: he takes the wreck (mech `mech`, at `p`, turned `yaw`, flung with `v`) as his toy.
    pub fn begin_play(&mut self, mech: usize, p: [f32; 3], v: [f32; 3], yaw: f32) {
        self.toy = (mech + 1).min(255) as u8;
        self.toy_p = p;
        self.toy_v = v;
        self.toy_spin = yaw;
        self.play_n = 0;
        self.play_stage = 0;
        self.play_t = 0.0;
        self.held = false;
    }

    /// The act he is on.
    pub fn act(&self) -> PlayAct {
        PLAY_ACTS[self.play_n as usize % PLAY_ACTS.len()]
    }

    /// Is he flat on his back (kicking)?
    pub fn on_back(&self) -> bool {
        self.toy > 0 && self.act() == PlayAct::Kick && (self.play_stage == 1 || self.play_stage == 2 || (self.play_stage == 3 && self.play_t < KICK_AFTER))
    }

    /// 0..1 how far through a blow with the paw (a lunge, then back), 0 when he is not batting.
    pub fn swing(&self) -> f32 {
        if self.toy > 0 && self.act() == PlayAct::Bat && self.play_stage == 3 && self.play_t < BAT_SWING {
            1.0 - self.play_t / BAT_SWING
        } else {
            0.0
        }
    }

    /// 0..1 through a kick: the hind legs draw back while he holds it, snap forward on the blow.
    pub fn kick_phase(&self) -> f32 {
        if !self.on_back() {
            0.0
        } else if self.play_stage == 1 {
            (self.play_t / KICK_HOLD).clamp(0.0, 1.0)
        } else {
            -1.0
        }
    }

    /// One tick of playing with the wreck.
    fn play(&mut self, dt: f32, bots: &[[f32; 2]], ev: &mut Vec<CatEvent>) {
        // a live bot within reach: he drops the dead one for a new toy
        if bots.iter().any(|b| (b[0] - self.pos[0]).dhypot(b[1] - self.pos[1]) <= SWAT_REACH) {
            self.toy = 0;
            self.held = false;
            self.swat_t = SWAT_PERIOD;
            return;
        }
        self.play_t += dt;
        let to_toy = |s: &Cat| (s.toy_p[0] - s.pos[0], s.toy_p[2] - s.pos[1]);
        let (dx, dz) = to_toy(self);
        let d = dx.dhypot(dz);
        let dir_to = if d > 0.01 { dz.datan2(dx) } else { self.facing };
        let speed = (self.toy_v[0] * self.toy_v[0] + self.toy_v[2] * self.toy_v[2]).sqrt();
        let landed = self.toy_p[1] <= 0.5 && self.toy_v[1].abs() < 8.0 && speed < 8.0;
        let next_act = |s: &mut Cat| {
            s.play_n = s.play_n.saturating_add(1);
            s.play_stage = 0;
            s.play_t = 0.0;
        };
        if self.play_n as usize >= PLAY_ACTS.len() && self.play_stage == 0 {
            self.toy = 0; // bored of it
            self.held = false;
            return;
        }
        match self.play_stage {
            0 => {
                // walk to the wreck once it has stopped
                self.facing = dir_to;
                if d > PLAY_REACH * 0.8 {
                    let k = (PLAY_WALK * dt).min(d);
                    self.pos[0] += dx / d * k;
                    self.pos[1] += dz / d * k;
                }
                if d <= PLAY_REACH && landed {
                    self.play_stage = 1;
                    self.play_t = 0.0;
                    self.play_face = dir_to;
                    match self.act() {
                        PlayAct::Bat => {}
                        PlayAct::Shake => {
                            self.held = true;
                            ev.push(CatEvent::Play { act: PlayMove::Grab, pos: self.pos });
                        }
                        PlayAct::Kick => {
                            self.held = true;
                            ev.push(CatEvent::Play { act: PlayMove::Flip, pos: self.pos });
                        }
                    }
                }
            }
            1 => match self.act() {
                PlayAct::Bat => {
                    self.facing = self.play_face;
                    if self.play_t >= BAT_WINDUP {
                        // a blow in a direction that wanders from one bat to the next
                        let a = self.play_face + ((self.play_n as f32) * 2.39).dsin() * 1.1;
                        self.toy_v = [a.dcos() * BAT_SPEED, BAT_LOFT, a.dsin() * BAT_SPEED];
                        ev.push(CatEvent::Play { act: PlayMove::Bat, pos: [self.toy_p[0], self.toy_p[2]] });
                        self.play_stage = 3;
                        self.play_t = 0.0;
                    }
                }
                PlayAct::Shake => {
                    // in his mouth, his head whipping from side to side
                    self.facing = self.play_face + 0.55 * (self.play_t * 38.0).dsin();
                    self.toy_p =
                        [self.pos[0] + self.facing.dcos() * 18.0, 11.0 + 1.5 * (self.play_t * 50.0).dsin().abs(), self.pos[1] + self.facing.dsin() * 18.0];
                    self.toy_v = [0.0; 3];
                    self.toy_spin = self.facing;
                    if self.play_t >= SHAKE_SECONDS {
                        let f = self.facing;
                        self.held = false;
                        self.toy_v = [f.dcos() * TOSS_SPEED, TOSS_LOFT, f.dsin() * TOSS_SPEED];
                        ev.push(CatEvent::Play { act: PlayMove::Toss, pos: self.pos });
                        self.play_stage = 3;
                        self.play_t = 0.0;
                    }
                }
                PlayAct::Kick => {
                    // on his back, head away, the wreck held over his hind feet
                    self.facing = self.play_face + std::f32::consts::PI;
                    self.toy_p = [self.pos[0] + self.play_face.dcos() * 14.0, 12.0, self.pos[1] + self.play_face.dsin() * 14.0];
                    self.toy_v = [0.0; 3];
                    if self.play_t >= KICK_HOLD {
                        self.held = false;
                        let a = self.play_face;
                        self.toy_v = [a.dcos() * KICK_SPEED, KICK_LOFT, a.dsin() * KICK_SPEED];
                        ev.push(CatEvent::Play { act: PlayMove::Kick, pos: [self.toy_p[0], self.toy_p[2]] });
                        self.play_stage = 3;
                        self.play_t = 0.0;
                    }
                }
            },
            _ => {
                // watch it fly; on to the next act when it lands (or after a while)
                if (landed && self.play_t > 0.4) || self.play_t > 4.0 {
                    next_act(self);
                }
            }
        }
        // the wreck's own motion: a ballistic arc, a skid on the table
        if !self.held {
            self.toy_v[1] -= 30.0 * dt;
            for k in 0..3 {
                self.toy_p[k] += self.toy_v[k] * dt;
            }
            if self.toy_p[1] <= 0.0 {
                self.toy_p[1] = 0.0;
                self.toy_v[1] = if self.toy_v[1] < -12.0 { -self.toy_v[1] * 0.3 } else { 0.0 };
                let f = (1.0 - 5.0 * dt).max(0.0);
                self.toy_v[0] *= f;
                self.toy_v[2] *= f;
            }
            self.toy_spin += (speed * 0.04).min(9.0) * dt;
        }
    }

    /// Can shots hit him? Not while he is still falling, and nothing he does while leaving changes that.
    pub fn solid(&self) -> bool {
        self.phase != Phase::Telegraph
    }

    /// How tall his body is now: crouched (hostile) he is lower.
    pub fn hit_height(&self) -> f32 {
        if self.phase == Phase::Hostile {
            HIT_HEIGHT_CROUCHED
        } else {
            HIT_HEIGHT
        }
    }

    /// Remember who hit him (the mech index): the bot he will pounce on when he is angry.
    pub fn struck_by(&mut self, weight: f32, by: usize) -> Vec<CatEvent> {
        self.grudge = (by + 1).min(255) as u8;
        self.struck(weight)
    }

    /// 0..1 through the crouch before a pounce (0 when he is not winding up).
    /// The tail at clock `t`: five points along it (world x, z, from near the root to the tip) and the unit direction it is sweeping in at the tip.
    pub fn tail_points(&self, t: f32) -> ([[f32; 2]; 5], [f32; 2]) {
        let w = self.pounce_windup();
        let th = tail_sway(t, w);
        let dth = tail_sway(t + 0.01, w) - th;
        let (sf, cf) = self.facing.dsin_cos();
        // cat-local (x forward, z to the side) to world: turned by his facing
        let to_world = |lx: f32, lz: f32| [self.pos[0] + lx * cf - lz * sf, self.pos[1] + lx * sf + lz * cf];
        let mut pts = [[0.0; 2]; 5];
        for (i, p) in pts.iter_mut().enumerate() {
            let d = TAIL_LEN * (i as f32 + 1.0) / 5.0;
            *p = to_world(-TAIL_BASE - d * th.dcos(), d * th.dsin());
        }
        // the tip's velocity direction in local space is d/d(theta) of (-cos, sin) * L = (sin, cos) * dtheta
        let (vx, vz) = (th.dsin() * dth.signum(), th.dcos() * dth.signum());
        let v = [vx * cf - vz * sf, vx * sf + vz * cf];
        (pts, v)
    }

    pub fn pounce_windup(&self) -> f32 {
        if self.phase == Phase::Hostile && self.toy > 0 && self.play_stage == 1 && self.act() == PlayAct::Bat {
            (self.play_t / BAT_WINDUP).clamp(0.0, 1.0) // winding up to bat the wreck
        } else if self.phase == Phase::Hostile && self.crouch_t > 0.0 {
            1.0 - self.crouch_t / POUNCE_WINDUP
        } else {
            0.0
        }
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
        let (y0, y1) = (self.y, self.y + self.hit_height());
        let inside = |t: f32| {
            let y = p0[1] + (p1[1] - p0[1]) * t;
            y >= y0 && y <= y1
        };
        if a < 1e-9 {
            return if fx.dhypot(fz) <= HIT_RADIUS && inside(0.0) { Some(0.0) } else { None };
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
        if self.phase != Phase::Hostile || self.toy > 0 {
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
    let d = dx.dhypot(dz);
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
        assert!(near[0].dhypot(near[1]) <= KNOCK_SPEED + 1e-3, "bounded");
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
        let bots = [[400.0, 0.0], [60.0, 0.0]]; // the nearer is inside pouncing range's minimum, so he chases and swats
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
        assert!(cat.pos[0] > 15.0 && cat.pos[0] < 45.0, "he stopped near the nearer bot, not the far one: {:?}", cat.pos);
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

    fn angry() -> Cat {
        let mut cat = seated();
        cat.phase = Phase::Hostile;
        cat.hostile_left = HOSTILE_SECONDS;
        cat.swat_t = 0.0;
        cat
    }

    #[test]
    fn a_hostile_cat_crouches_leaps_in_an_arc_and_slams_on_the_bot_that_hit_him_not_the_nearer_one() {
        let mut cat = angry();
        cat.grudge = 3;
        cat.grudge_at = Some([150.0, 0.0]);
        let bots = [[30.0, 0.0], [150.0, 0.0]]; // a bystander close, the offender farther
        let mut r = Rng::new(4);
        let (mut t, mut pounce_at, mut slam_at, mut peak, mut swat_before) = (0.0f32, None, None, 0.0f32, false);
        let start = cat.pos;
        while t < 4.0 && slam_at.is_none() {
            let (ev, _) = cat.step(1.0 / 60.0, None, &bots, &mut r);
            for e in ev {
                match e {
                    CatEvent::Pounce { to, .. } => {
                        pounce_at = Some(t);
                        assert!((to[0] - 150.0).abs() < 1.0, "he leaps at the offender, not the bystander: {to:?}");
                    }
                    CatEvent::Slam { pos, radius } => {
                        slam_at = Some(t);
                        assert!((pos[0] - 150.0).abs() < 1.5 && pos[1].abs() < 1.5, "he lands on the offender: {pos:?}");
                        assert_eq!(radius, SLAM_RADIUS);
                    }
                    CatEvent::Swat { .. } => swat_before = true,
                    _ => {}
                }
            }
            if pounce_at.is_none() {
                assert_eq!(cat.pos, start, "he crouches in place while he winds up");
                assert!(cat.pounce_windup() >= 0.0 && cat.y == 0.0);
            }
            peak = peak.max(cat.y);
            t += 1.0 / 60.0;
        }
        let (p, l) = (pounce_at.unwrap(), slam_at.unwrap());
        assert!((p - POUNCE_WINDUP).abs() < 0.05, "the wind-up lasts {POUNCE_WINDUP} s: {p}");
        assert!((l - p - LEAP_SECONDS).abs() < 0.05, "the leap lasts {LEAP_SECONDS} s: {}", l - p);
        assert!(peak > 0.9 * LEAP_HEIGHT && peak <= LEAP_HEIGHT + 0.5, "an arc {LEAP_HEIGHT} high: {peak}");
        assert_eq!(cat.y, 0.0, "back on the table");
        assert!(!swat_before, "no swat while he is going for a pounce");
        assert!(cat.recover > 0.0 && cat.swat_t == 0.0, "he recovers after the landing");
    }

    #[test]
    fn without_a_standing_grudge_he_pounces_on_the_nearest_and_the_pounce_has_a_cooldown() {
        let mut cat = angry();
        cat.grudge = 2; // the offender is gone: grudge_at stays None
        let bots = [[200.0, 0.0], [100.0, 0.0]];
        let mut r = Rng::new(5);
        let mut pounces = Vec::new();
        let mut t = 0.0f32;
        while t < 12.0 {
            let (ev, _) = cat.step(1.0 / 60.0, None, &bots, &mut r);
            for e in ev {
                if let CatEvent::Pounce { to, .. } = e {
                    pounces.push((t, to));
                }
            }
            t += 1.0 / 60.0;
        }
        assert!(!pounces.is_empty() && (pounces[0].1[0] - 100.0).abs() < 1.0, "the nearest bot: {pounces:?}");
        for w in pounces.windows(2) {
            assert!(w[1].0 - w[0].0 >= POUNCE_COOLDOWN - 0.1, "at most one pounce per {POUNCE_COOLDOWN} s: {pounces:?}");
        }
    }

    #[test]
    fn he_remembers_who_hit_him_even_while_hostile_and_his_crouched_body_is_lower_and_lifts_in_a_leap() {
        let mut cat = seated();
        cat.struck_by(1.0, 4);
        assert_eq!(cat.grudge, 5, "mech index plus one");
        cat.phase = Phase::Hostile;
        cat.struck_by(1.0, 1);
        assert_eq!(cat.grudge, 2, "the latest attacker");
        assert_eq!(cat.hit_height(), HIT_HEIGHT_CROUCHED);
        assert!(cat.hit_by_segment([0.0, HIT_HEIGHT_CROUCHED + 3.0, 0.0], [0.0 + 300.0, HIT_HEIGHT_CROUCHED + 3.0, 0.0]).is_none(), "over his crouched back");
        cat.y = 20.0; // mid-leap
        assert!(cat.hit_by_segment([-60.0, 8.0, 0.0], [60.0, 8.0, 0.0]).is_none(), "under him as he sails over");
        assert!(cat.hit_by_segment([-60.0, 30.0, 0.0], [60.0, 30.0, 0.0]).is_some(), "but a shot at his body in the air hits");
    }

    fn playing(toy: [f32; 3]) -> Cat {
        let mut cat = angry();
        cat.begin_play(1, toy, [0.0; 3], 0.0);
        cat
    }

    #[test]
    fn after_a_kill_he_bats_grabs_and_shakes_flips_and_kicks_the_wreck_in_turn_then_gets_bored() {
        let mut cat = playing([40.0, 0.0, 0.0]);
        let mut r = Rng::new(7);
        let (mut moves, mut t, mut max_kick, mut max_bat, mut shaken, mut back) = (Vec::new(), 0.0f32, 0.0f32, 0.0f32, false, false);
        while t < 90.0 && cat.toy > 0 {
            let before = cat.toy_v;
            let (ev, _) = cat.step(1.0 / 60.0, None, &[], &mut r);
            for e in ev {
                if let CatEvent::Play { act, .. } = e {
                    moves.push(act);
                    let sp = (cat.toy_v[0].powi(2) + cat.toy_v[2].powi(2)).sqrt();
                    match act {
                        PlayMove::Kick => max_kick = max_kick.max(sp),
                        PlayMove::Bat => max_bat = max_bat.max(sp),
                        _ => {}
                    }
                    let _ = before;
                }
            }
            if cat.held && cat.act() == PlayAct::Shake && cat.play_stage == 1 && cat.play_t > 0.0 {
                shaken = true;
                let d = (cat.toy_p[0] - cat.pos[0]).dhypot(cat.toy_p[2] - cat.pos[1]);
                assert!((d - 18.0).abs() < 0.1 && cat.toy_p[1] > 10.0, "in his mouth, off the table: {d} {:?}", cat.toy_p);
            }
            if cat.toy > 0 {
                assert_eq!(cat.swat_windup(), 0.0, "no swat warning while he plays");
            }
            back |= cat.on_back();
            assert!(cat.toy_p.iter().all(|c| c.is_finite()) && cat.toy_p[1] >= 0.0, "{:?}", cat.toy_p);
            t += 1.0 / 60.0;
        }
        assert_eq!(cat.toy, 0, "bored after the last act");
        use PlayMove::*;
        let expect = [Bat, Grab, Toss, Bat, Flip, Kick, Bat, Grab, Toss];
        assert!(moves == expect, "the acts in order: {moves:?}");
        assert!(shaken && back, "he shook it and lay on his back");
        assert!(max_kick > 1.3 * max_bat, "the kick is the hardest blow: {max_kick} vs {max_bat}");
        assert!((max_kick - KICK_SPEED).abs() < 25.0, "{max_kick}");
    }

    #[test]
    fn a_live_bot_in_reach_makes_him_drop_the_wreck_and_go_for_it() {
        let mut cat = playing([60.0, 0.0, 0.0]);
        cat.pos = [30.0, 0.0];
        let mut r = Rng::new(8);
        let (ev, _) = cat.step(1.0 / 60.0, None, &[[40.0, 0.0]], &mut r);
        assert_eq!(cat.toy, 0, "the toy is dropped for a live one");
        assert!(ev.iter().all(|e| !matches!(e, CatEvent::Play { .. })));
    }

    #[test]
    fn his_temper_clock_waits_while_he_plays_and_runs_again_once_he_is_bored() {
        let mut cat = playing([40.0, 0.0, 0.0]);
        cat.hostile_left = 0.5;
        let mut r = Rng::new(9);
        for _ in 0..60 * 5 {
            cat.step(1.0 / 60.0, None, &[], &mut r);
        }
        assert!(cat.toy > 0 && cat.phase == Phase::Hostile && cat.hostile_left == 0.5, "still playing, temper clock frozen");
        for _ in 0..60 * 80 {
            cat.step(1.0 / 60.0, None, &[], &mut r);
        }
        assert_eq!(cat.toy, 0, "bored");
        assert_eq!(cat.phase, Phase::Leaving, "and then the clock ran out");
    }
}
