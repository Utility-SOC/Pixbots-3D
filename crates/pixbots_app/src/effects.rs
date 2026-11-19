//! Cosmetic effects driven by sim events: muzzle flashes and impact sparks. Pure client state (never read by the sim). Ingest events
//! every sim tick so none are lost at low frame rates; update per frame.

use pixbots_sim::Snapshot;

const FLASH_LIFE: f32 = 0.07;
const SPARK_LIFE: f32 = 0.35;
const GRAVITY: f32 = 60.0;

pub struct Spark {
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    pub age: f32,
}

pub struct Flash {
    pub pos: [f32; 3],
    pub age: f32,
    pub size: f32,
}

#[derive(Default)]
pub struct Effects {
    pub sparks: Vec<Spark>,
    pub flashes: Vec<Flash>,
}

/// Small deterministic hash -> [0, 1).
fn hash01(a: f32, b: f32, k: u32) -> f32 {
    let mut h = a.to_bits().wrapping_mul(0x9E37_79B1) ^ b.to_bits().wrapping_mul(0x85EB_CA77) ^ k.wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    (h & 0xffff) as f32 / 65536.0
}

impl Effects {
    pub fn ingest(&mut self, snap: &Snapshot) {
        for p in &snap.flashes {
            self.flashes.push(Flash { pos: *p, age: 0.0, size: 3.2 });
        }
        for p in &snap.impacts {
            self.flashes.push(Flash { pos: *p, age: 0.0, size: 4.5 });
            for k in 0..10u32 {
                let (u, v, sp) = (hash01(p[0], p[2], k * 3), hash01(p[2], p[0], k * 3 + 1), hash01(p[1], p[0], k * 3 + 2));
                let ang = u * std::f32::consts::TAU;
                let up = 0.4 + 0.6 * v;
                let speed = 25.0 + 45.0 * sp;
                self.sparks.push(Spark { pos: *p, vel: [ang.cos() * speed * (1.0 - up * 0.5), up * speed, ang.sin() * speed * (1.0 - up * 0.5)], age: 0.0 });
            }
        }
        if self.sparks.len() > 600 {
            let drop = self.sparks.len() - 600;
            self.sparks.drain(0..drop);
        }
    }

    pub fn update(&mut self, dt: f32) {
        for f in &mut self.flashes {
            f.age += dt;
        }
        self.flashes.retain(|f| f.age < FLASH_LIFE);
        for s in &mut self.sparks {
            s.age += dt;
            s.vel[1] -= GRAVITY * dt;
            for k in 0..3 {
                s.pos[k] += s.vel[k] * dt;
            }
            if s.pos[1] < 0.0 {
                s.pos[1] = 0.0;
                s.vel = [s.vel[0] * 0.4, 0.0, s.vel[2] * 0.4];
            }
        }
        self.sparks.retain(|s| s.age < SPARK_LIFE);
    }

    /// 1 -> 0 over a flash's life (for shrinking).
    pub fn flash_scale(f: &Flash) -> f32 {
        (1.0 - f.age / FLASH_LIFE).max(0.0)
    }

    pub fn spark_scale(s: &Spark) -> f32 {
        (1.0 - s.age / SPARK_LIFE).max(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pixbots_sim::Snapshot;

    fn snap(flashes: Vec<[f32; 3]>, impacts: Vec<[f32; 3]>) -> Snapshot {
        Snapshot { tick: 0, mechs: vec![], shots: vec![], flashes, impacts }
    }

    #[test]
    fn events_spawn_effects_and_effects_expire() {
        let mut fx = Effects::default();
        fx.ingest(&snap(vec![[0.0, 10.0, 0.0]], vec![[5.0, 0.0, -50.0]]));
        assert_eq!(fx.flashes.len(), 2);
        assert_eq!(fx.sparks.len(), 10);
        for _ in 0..40 {
            fx.update(1.0 / 60.0);
        }
        assert!(fx.flashes.is_empty() && fx.sparks.is_empty(), "everything fades");
    }

    #[test]
    fn sparks_are_deterministic_and_stay_above_ground() {
        let mut a = Effects::default();
        let mut b = Effects::default();
        a.ingest(&snap(vec![], vec![[1.0, 0.0, 2.0]]));
        b.ingest(&snap(vec![], vec![[1.0, 0.0, 2.0]]));
        assert_eq!(a.sparks[3].vel, b.sparks[3].vel);
        for _ in 0..10 {
            a.update(1.0 / 60.0);
        }
        assert!(a.sparks.iter().all(|s| s.pos[1] >= 0.0));
    }
}
