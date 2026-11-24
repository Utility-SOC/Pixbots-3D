//! A tiny deterministic random source (splitmix64) and a stable string hash, so the same id or mood always renders the same sound.

#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed ^ 0x9E37_79B9_7F4A_7C15)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A non-negative integer (GDScript's `randi()`), used as `randi() % n`.
    pub fn randi(&mut self) -> u32 {
        (self.next_u64() >> 33) as u32
    }

    /// Uniform in [0, 1).
    pub fn randf(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn randf_range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.randf()
    }
}

/// FNV-1a over bytes: a stable hash for seeding (GDScript's `hash()` is not stable across versions anyway).
pub fn hash(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_stream_and_values_in_range() {
        let (mut a, mut b) = (Rng::new(7), Rng::new(7));
        for _ in 0..1000 {
            let x = a.randf();
            assert_eq!(x, b.randf());
            assert!((0.0..1.0).contains(&x));
        }
        assert_ne!(Rng::new(1).randi(), Rng::new(2).randi());
        assert_eq!(hash(b"kinetic"), hash(b"kinetic"));
        assert_ne!(hash(b"kinetic"), hash(b"pierce"));
    }
}
