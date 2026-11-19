//! Named, seeded random streams (the Rust counterpart of G's `SimRng`). Each system draws from its own stream so adding
//! a roll in one system does not shift another. Streams live in a `Vec` (never a `HashMap`) so iteration is stable.
//! The generator is splitmix64. It is NOT bit-compatible with Godot's RandomNumberGenerator; parity checks against G
//! compare rules and outputs given the same rolls, not the roll sequence itself.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    #[inline]
    pub fn next_u32(&mut self) -> u32 {
        (self.next_u64() >> 32) as u32
    }

    /// Uniform in [0, 1).
    #[inline]
    pub fn next_f32(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 * (1.0 / 16_777_216.0)
    }

    /// Uniform integer in [0, n). `n` must be > 0.
    #[inline]
    pub fn below(&mut self, n: u32) -> u32 {
        ((self.next_u32() as u64 * n as u64) >> 32) as u32
    }

    pub fn state(&self) -> u64 {
        self.state
    }

    /// In-place Fisher-Yates shuffle.
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            let j = self.below(i as u32 + 1) as usize;
            items.swap(i, j);
        }
    }
}

/// FNV-1a over a base seed and a stream name.
fn stream_seed(base: u64, name: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ base;
    for b in name.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01B3);
    }
    h
}

#[derive(Clone, Debug)]
pub struct SimRng {
    base: u64,
    streams: Vec<(String, Rng)>,
}

impl SimRng {
    pub fn new(base_seed: u64) -> Self {
        Self { base: base_seed, streams: Vec::new() }
    }

    /// The stream called `name`, created on first use from the base seed.
    pub fn stream(&mut self, name: &str) -> &mut Rng {
        let idx = match self.streams.iter().position(|(n, _)| n == name) {
            Some(i) => i,
            None => {
                self.streams.push((name.to_string(), Rng::new(stream_seed(self.base, name))));
                self.streams.len() - 1
            }
        };
        &mut self.streams[idx].1
    }

    /// Stable view of every stream's state (for hashing).
    pub fn states(&self) -> impl Iterator<Item = (&str, u64)> {
        self.streams.iter().map(|(n, r)| (n.as_str(), r.state()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_sequence() {
        let mut a = SimRng::new(42);
        let mut b = SimRng::new(42);
        for _ in 0..100 {
            assert_eq!(a.stream("combat").next_u64(), b.stream("combat").next_u64());
        }
    }

    #[test]
    fn streams_are_independent() {
        let mut a = SimRng::new(7);
        let mut b = SimRng::new(7);
        // Extra draws on another stream must not shift "combat".
        for _ in 0..50 {
            a.stream("loot").next_u64();
        }
        for _ in 0..10 {
            assert_eq!(a.stream("combat").next_u64(), b.stream("combat").next_u64());
        }
    }

    #[test]
    fn below_is_in_range_and_floats_in_unit() {
        let mut r = Rng::new(1);
        for _ in 0..1000 {
            assert!(r.below(6) < 6);
            let f = r.next_f32();
            assert!((0.0..1.0).contains(&f));
        }
    }

    #[test]
    fn shuffle_is_a_permutation() {
        let mut r = Rng::new(3);
        let mut v: Vec<u32> = (0..20).collect();
        r.shuffle(&mut v);
        let mut s = v.clone();
        s.sort();
        assert_eq!(s, (0..20).collect::<Vec<_>>());
    }
}
