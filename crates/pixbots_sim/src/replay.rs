//! Command-stream recording and replay. A replay is (seed, players, [(tick, command)]); replaying it must reproduce the
//! same per-tick state hashes on the same binary. Used for determinism regression tests and for benchmarks with no GPU.

use crate::command::PlayerCommand;
use crate::world::World;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReplayLog {
    pub seed: u64,
    pub players: u8,
    pub entries: Vec<(u32, PlayerCommand)>,
}

const MAGIC: &[u8; 4] = b"PBR1";

impl ReplayLog {
    pub fn new(seed: u64, players: u8) -> Self {
        Self { seed, players, entries: Vec::new() }
    }

    pub fn record(&mut self, tick: u32, c: PlayerCommand) {
        self.entries.push((tick, c));
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut v = Vec::with_capacity(16 + self.entries.len() * (4 + PlayerCommand::WIRE_BYTES));
        v.extend_from_slice(MAGIC);
        v.extend_from_slice(&self.seed.to_le_bytes());
        v.push(self.players);
        v.extend_from_slice(&(self.entries.len() as u32).to_le_bytes());
        for (t, c) in &self.entries {
            v.extend_from_slice(&t.to_le_bytes());
            c.write(&mut v);
        }
        v
    }

    pub fn from_bytes(b: &[u8]) -> Option<ReplayLog> {
        if b.len() < 17 || &b[0..4] != MAGIC {
            return None;
        }
        let seed = u64::from_le_bytes(b[4..12].try_into().ok()?);
        let players = b[12];
        let n = u32::from_le_bytes(b[13..17].try_into().ok()?) as usize;
        let mut rest = &b[17..];
        let mut entries = Vec::with_capacity(n.min(1 << 20));
        for _ in 0..n {
            if rest.len() < 4 {
                return None;
            }
            let t = u32::from_le_bytes(rest[0..4].try_into().ok()?);
            let (c, r) = PlayerCommand::read(&rest[4..])?;
            entries.push((t, c));
            rest = r;
        }
        Some(ReplayLog { seed, players, entries })
    }

    /// Run the log for `ticks` ticks; return the state hash after every tick.
    pub fn replay(&self, ticks: u32) -> Vec<u64> {
        let mut w = World::new(self.seed, self.players as usize);
        let mut hashes = Vec::with_capacity(ticks as usize);
        let mut idx = 0usize;
        let mut buf: Vec<PlayerCommand> = Vec::new();
        for t in 0..ticks {
            buf.clear();
            while idx < self.entries.len() && self.entries[idx].0 == t {
                buf.push(self.entries[idx].1);
                idx += 1;
            }
            w.tick(&buf);
            hashes.push(w.state_hash());
        }
        hashes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> ReplayLog {
        let mut log = ReplayLog::new(77, 2);
        for t in 0..200u32 {
            log.record(t, PlayerCommand { player: 0, seq: t + 1, throttle: 90, leg_turn: ((t / 20) % 3) as i8 * 40 - 40, ..Default::default() });
            if t % 3 == 0 {
                log.record(t, PlayerCommand { player: 1, seq: t / 3 + 1, strafe: -50, torso_turn: 12, ..Default::default() });
            }
        }
        log
    }

    #[test]
    fn bytes_round_trip() {
        let log = sample();
        assert_eq!(ReplayLog::from_bytes(&log.to_bytes()).unwrap(), log);
    }

    #[test]
    fn replay_is_deterministic() {
        let log = sample();
        assert_eq!(log.replay(200), log.replay(200));
    }

    #[test]
    fn bad_magic_is_rejected() {
        assert!(ReplayLog::from_bytes(b"nope0000000000000").is_none());
    }

    #[test]
    fn a_damaged_replay_is_refused_or_played_and_never_stops_the_game() {
        let good = sample().to_bytes();
        for n in 0..good.len() {
            assert!(ReplayLog::from_bytes(&good[..n]).is_none(), "cut at {n}");
        }
        let mut seed = 31u64;
        let mut rng = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize
        };
        let mut played = 0;
        for k in 0..2000 {
            let mut b = good.clone();
            for _ in 0..rng() % 6 + 1 {
                // the header in some of the changes, the commands in the rest
                let i = if rng().is_multiple_of(4) { rng() % 17 } else { rng() % b.len() };
                b[i] = rng() as u8;
            }
            if let Some(log) = ReplayLog::from_bytes(&b) {
                if k % 20 == 0 {
                    log.replay(30);
                    played += 1;
                }
            }
        }
        assert!(played > 20, "only {played} damaged replays were read and played");
    }
}
