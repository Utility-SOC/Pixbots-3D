//! Ground vents (phase 6; G's `LavaVent` and `Geyser`): a crack in the table that warns, then erupts on a timer.
//!
//! Every eruption has a **telegraph** (a ring closing in), then a short **burst** that hurts everything standing in it, enemies and the player alike,
//! so a vent is a tool as much as a threat. A **lava** vent burns (and sets the victim alight); a **geyser** scalds (damage over time and a slow).
//! Like the capture rings they are placed from their own seeded stream at the start of a wave, advance by whole ticks, and are folded into the state
//! hash only while any exists.

use crate::hash::StateHasher;
use crate::map::MapLayout;
use crate::rng::Rng;

/// The first wave with a vent, and the waves where a second and third join.
pub const FIRST_WAVE: u32 = 5;
pub const SECOND_WAVE: u32 = 15;
pub const THIRD_WAVE: u32 = 30;

/// How many vents a wave has.
pub fn count_for(wave: u32) -> usize {
    (wave >= FIRST_WAVE) as usize + (wave >= SECOND_WAVE) as usize + (wave >= THIRD_WAVE) as usize
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VentKind {
    Lava,
    Geyser,
}

impl VentKind {
    pub fn radius(self) -> f32 {
        match self {
            VentKind::Lava => 40.0,
            VentKind::Geyser => 48.0,
        }
    }
    /// Seconds of warning, then of burst (G's numbers).
    pub fn telegraph(self) -> f32 {
        match self {
            VentKind::Lava => 1.2,
            VentKind::Geyser => 1.6,
        }
    }
    pub fn burst(self) -> f32 {
        match self {
            VentKind::Lava => 0.35,
            VentKind::Geyser => 0.6,
        }
    }
    /// Seconds between eruptions: a range, drawn each time.
    pub fn period(self) -> (f32, f32) {
        match self {
            VentKind::Lava => (6.0, 11.0),
            VentKind::Geyser => (7.0, 14.0),
        }
    }
    /// Share of a body's total hit points one eruption takes (3D bodies are cubes on their own scale, so G's 30 and 14 become shares).
    pub fn damage_share(self) -> f32 {
        match self {
            VentKind::Lava => 0.05,
            VentKind::Geyser => 0.025,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Telegraph,
    Burst,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vent {
    pub pos: [f32; 2],
    pub kind: VentKind,
    pub phase: Phase,
    /// Seconds left in the phase.
    pub timer: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Vents {
    pub list: Vec<Vent>,
}

impl Vents {
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Lay out this wave's vents: alternating lava and geyser, each with its first eruption staggered so they do not pulse in unison.
    pub fn place(&mut self, layout: &MapLayout, rng: &mut Rng, wave: u32) {
        self.list.clear();
        for n in 0..count_for(wave) {
            let kind = if n % 2 == 0 { VentKind::Lava } else { VentKind::Geyser };
            let pos = layout.random_spot(rng);
            let (lo, hi) = kind.period();
            let timer = lo * 0.3 + rng.next_f32() * (hi - lo * 0.3);
            self.list.push(Vent { pos, kind, phase: Phase::Idle, timer });
        }
    }

    /// Make every vent start its warning in `secs` seconds (screenshots and tests).
    pub fn set_first(&mut self, secs: f32) {
        for v in &mut self.list {
            v.timer = secs;
        }
    }

    /// Advance `dt` seconds; returns the indices of vents that started a burst this step.
    pub fn step(&mut self, dt: f32, rng: &mut Rng) -> Vec<usize> {
        let mut erupted = Vec::new();
        for (i, v) in self.list.iter_mut().enumerate() {
            v.timer -= dt;
            if v.timer > 0.0 {
                continue;
            }
            match v.phase {
                Phase::Idle => {
                    v.phase = Phase::Telegraph;
                    v.timer = v.kind.telegraph();
                }
                Phase::Telegraph => {
                    v.phase = Phase::Burst;
                    v.timer = v.kind.burst();
                    erupted.push(i);
                }
                Phase::Burst => {
                    let (lo, hi) = v.kind.period();
                    v.phase = Phase::Idle;
                    v.timer = lo + rng.next_f32() * (hi - lo);
                }
            }
        }
        erupted
    }

    pub fn hash_into(&self, h: &mut StateHasher) {
        if self.list.is_empty() {
            return; // nothing in play: the default hash is unchanged
        }
        h.u32(self.list.len() as u32);
        for v in &self.list {
            h.f32(v.pos[0]);
            h.f32(v.pos[1]);
            h.f32(v.timer);
            h.u32(v.phase as u32 + 4 * v.kind as u32);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::SimRng;

    #[test]
    fn vents_come_in_with_wave_five_and_more_join_later() {
        assert_eq!([1, 4, 5, 14, 15, 29, 30].map(count_for), [0, 0, 1, 1, 2, 2, 3]);
    }

    #[test]
    fn a_vent_warns_then_bursts_then_waits_and_the_default_hash_ignores_an_empty_set() {
        let layout = MapLayout::grid(1, 1);
        let mut rng = SimRng::new(3);
        let mut v = Vents::default();
        v.place(&layout, rng.stream("vent"), 5);
        assert_eq!(v.list.len(), 1);
        let mut seen = [false; 3];
        let mut bursts = 0;
        for _ in 0..(60 * 40) {
            bursts += v.step(1.0 / 60.0, rng.stream("vent")).len();
            seen[v.list[0].phase as usize] = true;
        }
        assert_eq!(seen, [true; 3], "idle, telegraph and burst all happen");
        assert!(bursts >= 2, "and it erupts again: {bursts}");
        let (mut a, mut b) = (StateHasher::new(), StateHasher::new());
        a.u32(1);
        b.u32(1);
        Vents::default().hash_into(&mut b);
        assert_eq!(a.finish(), b.finish());
    }
}
