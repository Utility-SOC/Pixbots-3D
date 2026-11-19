//! The authoritative world. P0 holds only player mechs with decoupled legs/torso movement so the tick, commands,
//! hashing, replay and perf harness are real from day one. Combat, enemies and the hex framework arrive in later phases.

use crate::command::PlayerCommand;
use crate::hash::StateHasher;
use crate::rng::SimRng;

pub const TICK_HZ: u32 = 60;
pub const DT: f32 = 1.0 / TICK_HZ as f32;

// Units: 1 world unit = 1 metre. A mech is ~11 m tall (a 28 mm figure at 1 table-mm = 0.4 m).
const MAX_SPEED: f32 = 18.0; // m/s
const ACCEL: f32 = 40.0; // m/s^2, deliberately snappier than MechWarrior
const LEG_TURN_RATE: f32 = 1.6; // rad/s at full stick
/// Table 8 ft x 4 ft = 2438 x 1219 mm = ~975 x 488 m.
pub const TABLE_HALF_X: f32 = 487.5;
pub const TABLE_HALF_Z: f32 = 243.8;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct MechState {
    pub pos: [f32; 3],
    pub vel: [f32; 2],
    pub leg_yaw: f32,
    pub torso_yaw: f32,
}

/// What a client needs to draw a frame. Plain data, cloneable, sendable.
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub tick: u32,
    pub mechs: Vec<MechState>,
}

pub struct World {
    tick: u32,
    rng: SimRng,
    mechs: Vec<MechState>,
    /// Last sequence number applied per player, for ordering checks.
    last_seq: Vec<u32>,
}

impl World {
    pub fn new(seed: u64, players: usize) -> Self {
        let mut mechs = Vec::with_capacity(players);
        for i in 0..players {
            mechs.push(MechState { pos: [i as f32 * 20.0, 0.0, 0.0], ..Default::default() });
        }
        Self { tick: 0, rng: SimRng::new(seed), mechs, last_seq: vec![0; players] }
    }

    pub fn tick_number(&self) -> u32 {
        self.tick
    }

    pub fn mechs(&self) -> &[MechState] {
        &self.mechs
    }

    pub fn rng_mut(&mut self) -> &mut SimRng {
        &mut self.rng
    }

    /// Advance one fixed step. `commands` are this tick's inputs, applied in slice order.
    pub fn tick(&mut self, commands: &[PlayerCommand]) {
        // Players that sent nothing this tick coast to a stop with zeroed input.
        let n = self.mechs.len();
        let mut used = [false; 64];
        for c in commands {
            let i = c.player as usize;
            if i >= n || i >= 64 {
                continue;
            }
            if c.seq != 0 && c.seq <= self.last_seq[i] {
                continue; // stale or duplicate command
            }
            self.last_seq[i] = c.seq;
            used[i] = true;
            self.step_mech(i, *c);
        }
        for i in 0..n.min(64) {
            if !used[i] {
                self.step_mech(i, PlayerCommand { player: i as u8, ..Default::default() });
            }
        }
        self.tick += 1;
    }

    fn step_mech(&mut self, i: usize, c: PlayerCommand) {
        let m = &mut self.mechs[i];
        // Legs steer and throttle; the torso aims independently (decoupled torso).
        m.leg_yaw += (c.leg_turn as f32 / 127.0) * LEG_TURN_RATE * DT;
        m.torso_yaw += c.torso_turn as f32 * 0.001;
        let (s, co) = m.leg_yaw.sin_cos();
        // OpenGL convention: +X right, +Y up, -Z forward. Positive yaw turns clockwise seen from above.
        let fwd = [s, -co];
        let right = [co, s];
        let t = c.throttle as f32 / 127.0;
        let st = c.strafe as f32 / 127.0;
        let want = [(fwd[0] * t + right[0] * st) * MAX_SPEED, (fwd[1] * t + right[1] * st) * MAX_SPEED];
        for k in 0..2 {
            let d = want[k] - m.vel[k];
            let max = ACCEL * DT;
            m.vel[k] += d.clamp(-max, max);
        }
        m.pos[0] = (m.pos[0] + m.vel[0] * DT).clamp(-TABLE_HALF_X, TABLE_HALF_X);
        m.pos[2] = (m.pos[2] + m.vel[1] * DT).clamp(-TABLE_HALF_Z, TABLE_HALF_Z);
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot { tick: self.tick, mechs: self.mechs.clone() }
    }

    /// Hash of every piece of sim state (stable order).
    pub fn state_hash(&self) -> u64 {
        let mut h = StateHasher::new();
        h.u32(self.tick);
        for m in &self.mechs {
            for p in m.pos {
                h.f32(p);
            }
            h.f32(m.vel[0]);
            h.f32(m.vel[1]);
            h.f32(m.leg_yaw);
            h.f32(m.torso_yaw);
        }
        for s in &self.last_seq {
            h.u32(*s);
        }
        for (name, st) in self.rng.states() {
            h.str(name);
            h.u64(st);
        }
        h.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cmd(seq: u32, throttle: i8, turn: i8) -> PlayerCommand {
        PlayerCommand { player: 0, seq, throttle, leg_turn: turn, ..Default::default() }
    }

    #[test]
    fn throttle_moves_the_mech_forward() {
        let mut w = World::new(1, 1);
        for s in 1..=120 {
            w.tick(&[cmd(s, 127, 0)]);
        }
        assert!(w.mechs()[0].pos[2] < -10.0);
    }

    #[test]
    fn stays_on_the_table() {
        let mut w = World::new(1, 1);
        for s in 1..=60 * 120 {
            w.tick(&[cmd(s, 127, 0)]);
        }
        assert!(w.mechs()[0].pos[2] >= -TABLE_HALF_Z - 0.01);
    }

    #[test]
    fn stale_commands_are_ignored() {
        let mut a = World::new(1, 1);
        let mut b = World::new(1, 1);
        a.tick(&[cmd(5, 127, 0)]);
        b.tick(&[cmd(5, 127, 0)]);
        a.tick(&[cmd(3, -127, 0)]); // older seq: dropped, so the mech just coasts
        b.tick(&[]);
        assert_eq!(a.mechs()[0].pos, b.mechs()[0].pos);
    }

    #[test]
    fn identical_runs_hash_identically() {
        let run = |seed| {
            let mut w = World::new(seed, 2);
            for s in 1..=300u32 {
                w.tick(&[cmd(s, 100, (s % 7) as i8 - 3), PlayerCommand { player: 1, seq: s, strafe: 60, ..Default::default() }]);
                w.rng_mut().stream("combat").next_u32();
            }
            w.state_hash()
        };
        assert_eq!(run(9), run(9));
        assert_ne!(run(9), run(10));
    }
}
