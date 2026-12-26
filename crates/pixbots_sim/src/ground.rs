//! Ground hazards that wait for a trigger (phase 6; G's `OilSlickHazard` and `UnexplodedOrdnance`).
//!
//! - **Oil slick**: a dark pool that does nothing until a fire shot lands within `IGNITE_RADIUS` of it. Then it burns for `BURN_SECONDS`, hurting and
//!   igniting everyone standing in it, and cannot catch again for `REIGNITE_COOLDOWN`.
//! - **Unexploded ordnance**: a dud shell half buried in the table. Walking up to it, or an explosion nearby, sets it off after a short fuse for a big
//!   blast, and one going off sets off its neighbours.
//!
//! Placed from their own seeded stream at the start of a wave, advanced by whole ticks, and folded into the state hash only while any exists.

use crate::hash::StateHasher;
use crate::map::MapLayout;
use crate::rng::Rng;
use pixbots_dmath::Det as _;

pub const SLICK_FIRST_WAVE: u32 = 6;
pub const ORDNANCE_FIRST_WAVE: u32 = 8;
pub const MAX_SLICKS: usize = 3;
pub const MAX_ORDNANCE: usize = 4;

/// A fire shot this close sets a slick alight (metres).
pub const IGNITE_RADIUS: f32 = 48.0;
pub const SLICK_RADIUS: f32 = 28.0;
pub const BURN_SECONDS: f32 = 6.0;
pub const REIGNITE_COOLDOWN: f32 = 4.0;
/// A burning slick hurts every half second: this share of a body's hit points.
pub const BURN_TICK_SECONDS: f32 = 0.5;
pub const BURN_TICK_SHARE: f32 = 0.01;

pub const TRIGGER_RADIUS: f32 = 26.0;
pub const BLAST_RADIUS: f32 = 110.0;
pub const CHAIN_DELAY: f32 = 0.35;
/// Share of a body's hit points a blast takes at its centre (it falls to 40% at the edge).
pub const BLAST_SHARE: f32 = 0.2;

pub fn slicks_for(wave: u32) -> usize {
    if wave < SLICK_FIRST_WAVE {
        0
    } else {
        (1 + (wave - SLICK_FIRST_WAVE) / 10).min(MAX_SLICKS as u32) as usize
    }
}

pub fn ordnance_for(wave: u32) -> usize {
    if wave < ORDNANCE_FIRST_WAVE {
        0
    } else {
        (1 + (wave - ORDNANCE_FIRST_WAVE) / 8).min(MAX_ORDNANCE as u32) as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slick {
    pub pos: [f32; 2],
    /// Seconds of burning left (0 = not burning).
    pub burning: f32,
    /// Seconds before it can catch again.
    pub cooldown: f32,
    /// Time to the next damage tick while burning.
    pub tick: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ordnance {
    pub pos: [f32; 2],
    /// Seconds until it goes off (negative = not lit).
    pub fuse: f32,
    pub exploded: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ground {
    pub slicks: Vec<Slick>,
    pub ordnance: Vec<Ordnance>,
}

impl Ground {
    pub fn is_empty(&self) -> bool {
        self.slicks.is_empty() && self.ordnance.is_empty()
    }

    pub fn place(&mut self, layout: &MapLayout, rng: &mut Rng, wave: u32) {
        self.slicks = (0..slicks_for(wave)).map(|_| Slick { pos: layout.random_spot(rng), burning: 0.0, cooldown: 0.0, tick: 0.0 }).collect();
        self.ordnance = (0..ordnance_for(wave)).map(|_| Ordnance { pos: layout.random_spot(rng), fuse: -1.0, exploded: false }).collect();
    }

    /// A fire shot landed at (x, z): any slick in reach that is ready catches. Returns how many caught.
    pub fn ignite_near(&mut self, at: [f32; 2]) -> usize {
        let mut n = 0;
        for s in &mut self.slicks {
            if s.burning <= 0.0 && s.cooldown <= 0.0 && (s.pos[0] - at[0]).dhypot(s.pos[1] - at[1]) <= IGNITE_RADIUS {
                s.burning = BURN_SECONDS;
                s.tick = BURN_TICK_SECONDS;
                n += 1;
            }
        }
        n
    }

    /// An explosion of `radius` at (x, z): every unlit shell within `radius + TRIGGER_RADIUS` starts its fuse.
    pub fn explosion_near(&mut self, at: [f32; 2], radius: f32) {
        for o in &mut self.ordnance {
            if !o.exploded && o.fuse < 0.0 && (o.pos[0] - at[0]).dhypot(o.pos[1] - at[1]) <= radius + TRIGGER_RADIUS {
                o.fuse = CHAIN_DELAY;
            }
        }
    }

    /// Light any unlit shell a bot at `at` is standing next to.
    pub fn walked_on(&mut self, at: [f32; 2]) {
        for o in &mut self.ordnance {
            if !o.exploded && o.fuse < 0.0 && (o.pos[0] - at[0]).dhypot(o.pos[1] - at[1]) <= TRIGGER_RADIUS {
                o.fuse = CHAIN_DELAY;
            }
        }
    }

    /// Advance `dt` seconds. Returns the shells that go off this step (their index and position) and the slicks that tick damage (index).
    pub fn step(&mut self, dt: f32) -> (Vec<usize>, Vec<usize>) {
        let mut blasts = Vec::new();
        let mut ticks = Vec::new();
        for (i, s) in self.slicks.iter_mut().enumerate() {
            if s.cooldown > 0.0 {
                s.cooldown = (s.cooldown - dt).max(0.0);
            }
            if s.burning > 0.0 {
                s.burning -= dt;
                s.tick -= dt;
                if s.tick <= 0.0 {
                    s.tick += BURN_TICK_SECONDS;
                    ticks.push(i);
                }
                if s.burning <= 0.0 {
                    s.burning = 0.0;
                    s.cooldown = REIGNITE_COOLDOWN;
                }
            }
        }
        for (i, o) in self.ordnance.iter_mut().enumerate() {
            if o.exploded || o.fuse < 0.0 {
                continue;
            }
            o.fuse -= dt;
            if o.fuse <= 0.0 {
                o.exploded = true;
                blasts.push(i);
            }
        }
        (blasts, ticks)
    }

    pub fn hash_into(&self, h: &mut StateHasher) {
        if self.is_empty() {
            return; // nothing in play: the default hash is unchanged
        }
        h.u32(self.slicks.len() as u32);
        for s in &self.slicks {
            h.f32(s.pos[0]);
            h.f32(s.pos[1]);
            h.f32(s.burning);
            h.f32(s.cooldown);
        }
        h.u32(self.ordnance.len() as u32);
        for o in &self.ordnance {
            h.f32(o.pos[0]);
            h.f32(o.pos[1]);
            h.f32(o.fuse);
            h.u32(o.exploded as u32);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one_of_each() -> Ground {
        Ground {
            slicks: vec![Slick { pos: [0.0, 0.0], burning: 0.0, cooldown: 0.0, tick: 0.0 }],
            ordnance: vec![Ordnance { pos: [100.0, 0.0], fuse: -1.0, exploded: false }, Ordnance { pos: [160.0, 0.0], fuse: -1.0, exploded: false }],
        }
    }

    #[test]
    fn counts_start_at_their_waves_and_grow_to_a_cap() {
        assert_eq!([1, 5, 6, 16, 26, 60].map(slicks_for), [0, 0, 1, 2, 3, 3]);
        assert_eq!([1, 7, 8, 16, 24, 40, 100].map(ordnance_for), [0, 0, 1, 2, 3, 4, 4]);
    }

    #[test]
    fn a_fire_shot_lights_a_slick_it_burns_out_and_then_cools_down() {
        let mut g = one_of_each();
        assert_eq!(g.ignite_near([200.0, 0.0]), 0, "too far");
        assert_eq!(g.ignite_near([20.0, 0.0]), 1);
        assert_eq!(g.ignite_near([20.0, 0.0]), 0, "already burning");
        let mut ticks = 0;
        for _ in 0..(60 * 7) {
            ticks += g.step(1.0 / 60.0).1.len();
        }
        assert!(ticks >= 10 && g.slicks[0].burning == 0.0, "it burned (ticks {ticks}) and went out");
        assert!(g.slicks[0].cooldown > 0.0 && g.ignite_near([20.0, 0.0]) == 0, "cooling down");
    }

    #[test]
    fn a_shell_goes_off_after_its_fuse_when_walked_on_and_a_blast_lights_its_neighbour() {
        let mut g = one_of_each();
        g.walked_on([500.0, 0.0]);
        assert!(g.ordnance.iter().all(|o| o.fuse < 0.0), "far away: nothing");
        g.walked_on([100.0, 5.0]);
        assert!(g.ordnance[0].fuse > 0.0 && g.ordnance[1].fuse < 0.0);
        let mut went = Vec::new();
        for _ in 0..30 {
            went.extend(g.step(1.0 / 60.0).0);
        }
        assert_eq!(went, vec![0], "the first shell went off");
        g.explosion_near(g.ordnance[0].pos, BLAST_RADIUS);
        assert!(g.ordnance[1].fuse > 0.0, "and it set the next one off");
    }
}
