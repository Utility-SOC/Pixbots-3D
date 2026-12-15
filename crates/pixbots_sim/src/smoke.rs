//! Smoke Grenade (G's `SmokeGrenadeTile` and `SmokeCloud`): a single-charge drop. With a full charge the player drops a cloud where they stand;
//! it refills over `recharge` seconds. Inside a cloud a bot is hidden from foes further than `SMOKE_DETECT` away, and the damage it takes
//! is cut to `SMOKE_DAMAGE` (G: smoke stops line-of-sight weapons; here it covers everything but explosions and the vortex's wringing).

use pixbots_dmath::Det as _;
/// What the build's Smoke Grenade gives (from `pixbots_build::smoke`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SmokeSpec {
    /// Seconds to refill after a drop; the cloud's radius (metres) and how long it lingers (seconds).
    pub recharge: f32,
    pub radius: f32,
    pub duration: f32,
}

/// A cloud on the table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SmokeCloud {
    pub pos: [f32; 3],
    pub radius: f32,
    pub ttl: f32,
    pub life: f32,
}

impl SmokeCloud {
    /// The cloud's radius now: it billows out over its first second and thins away over its last.
    pub fn reach(&self) -> f32 {
        let age = self.life - self.ttl;
        self.radius * (age / 1.0).clamp(0.3, 1.0) * (self.ttl / 0.8).clamp(0.0, 1.0).max(0.4)
    }

    pub fn covers(&self, p: [f32; 3]) -> bool {
        (p[0] - self.pos[0]).dhypot(p[2] - self.pos[2]) <= self.reach()
    }
}

/// How close a foe must be to see a bot inside smoke (metres), and the share of damage that still gets through.
pub const SMOKE_DETECT: f32 = 14.0;
pub const SMOKE_DAMAGE: f32 = 0.5;
