//! Deterministic float maths for everything the sim computes.
//!
//! `f32::sin`, `cos`, `atan2`, `hypot`, `powf`, `exp` and `ln` call the operating system's C maths library, which gives different last
//! bits on different systems. On 2026-12-15 a spawn heading from `atan2` differed by one unit in the last place between Linux (glibc) and
//! Windows (mingw), so the two drifted apart from the first tick, a desync in lockstep LAN. These versions run `libm`, a Rust port of
//! musl's maths library: the same code on every target, so the same bits.
//!
//! `+ − × ÷`, `sqrt`, `abs`, `floor`, `round`, `min`, `max` and `powi` are already the same everywhere and need nothing here (`powi` is
//! Rust's own compiler-builtins code, the same on every target).
//!
//! Use: `use pixbots_dmath::Det as _;`, then `x.dsin()`, `y.datan2(x)`, `dx.dhypot(dz)`. `tools/check_rules.py` refuses the platform
//! versions in the sim crates.

/// The deterministic versions of the platform maths functions, on `f32` and `f64`.
pub trait Det: Sized {
    fn dsin(self) -> Self;
    fn dcos(self) -> Self;
    fn dtan(self) -> Self;
    fn dsin_cos(self) -> (Self, Self);
    /// `self.datan2(x)` is the angle of the point (x, self), as `f32::atan2`.
    fn datan2(self, x: Self) -> Self;
    fn dhypot(self, other: Self) -> Self;
    fn dpowf(self, n: Self) -> Self;
    fn dexp(self) -> Self;
    fn dln(self) -> Self;
}

impl Det for f32 {
    #[inline]
    fn dsin(self) -> f32 {
        libm::sinf(self)
    }
    #[inline]
    fn dcos(self) -> f32 {
        libm::cosf(self)
    }
    #[inline]
    fn dtan(self) -> f32 {
        libm::tanf(self)
    }
    #[inline]
    fn dsin_cos(self) -> (f32, f32) {
        libm::sincosf(self)
    }
    #[inline]
    fn datan2(self, x: f32) -> f32 {
        libm::atan2f(self, x)
    }
    #[inline]
    fn dhypot(self, other: f32) -> f32 {
        libm::hypotf(self, other)
    }
    #[inline]
    fn dpowf(self, n: f32) -> f32 {
        libm::powf(self, n)
    }
    #[inline]
    fn dexp(self) -> f32 {
        libm::expf(self)
    }
    #[inline]
    fn dln(self) -> f32 {
        libm::logf(self)
    }
}

impl Det for f64 {
    #[inline]
    fn dsin(self) -> f64 {
        libm::sin(self)
    }
    #[inline]
    fn dcos(self) -> f64 {
        libm::cos(self)
    }
    #[inline]
    fn dtan(self) -> f64 {
        libm::tan(self)
    }
    #[inline]
    fn dsin_cos(self) -> (f64, f64) {
        libm::sincos(self)
    }
    #[inline]
    fn datan2(self, x: f64) -> f64 {
        libm::atan2(self, x)
    }
    #[inline]
    fn dhypot(self, other: f64) -> f64 {
        libm::hypot(self, other)
    }
    #[inline]
    fn dpowf(self, n: f64) -> f64 {
        libm::pow(self, n)
    }
    #[inline]
    fn dexp(self) -> f64 {
        libm::exp(self)
    }
    #[inline]
    fn dln(self) -> f64 {
        libm::log(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Golden bits, checked on Linux: the same test must pass on Windows (CI runs it there), which is the point of the crate.
    #[test]
    fn golden_bits_are_the_same_on_every_target() {
        let cases: [(f32, u32); 6] = [
            (0.7f32.dsin(), 0x3f24eb73),
            (0.7f32.dcos(), 0x3f43ccb3),
            (0.3f32.datan2(-0.9), 0x4034784b),
            (3.0f32.dhypot(4.0), 0x40a00000),
            (2.0f32.dpowf(0.5), 0x3fb504f3),
            (1.5f32.dexp().dln(), 0x3fc00000),
        ];
        for (i, (v, bits)) in cases.iter().enumerate() {
            assert_eq!(v.to_bits(), *bits, "case {i}: {v} is {:#010x}", v.to_bits());
        }
    }

    #[test]
    fn close_to_the_platform_versions() {
        for i in -200..200 {
            let x = i as f32 * 0.037;
            assert!((x.dsin() - x.sin()).abs() <= 1e-6);
            assert!((x.dcos() - x.cos()).abs() <= 1e-6);
            let (s, c) = x.dsin_cos();
            assert_eq!((s.to_bits(), c.to_bits()), (x.dsin().to_bits(), x.dcos().to_bits()));
            assert!((x.datan2(0.5) - x.atan2(0.5)).abs() <= 1e-6);
            assert!((x.dhypot(1.3) - x.hypot(1.3)).abs() <= 1e-5);
            assert!((x.abs().dpowf(1.7) - x.abs().powf(1.7)).abs() <= 1e-4);
        }
    }
}
