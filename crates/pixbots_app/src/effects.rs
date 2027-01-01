//! Cosmetic effects driven by sim events: muzzle flashes and impact sparks. Pure client state (never read by the sim). Ingest events
//! every sim tick so none are lost at low frame rates; update per frame.

use pixbots_sim::Snapshot;

const FLASH_LIFE: f32 = 0.07;
const SPARK_LIFE: f32 = 0.35;
const GRAVITY: f32 = 60.0;
const DEBRIS_LIFE: f32 = 1.4;

pub struct Spark {
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    pub age: f32,
}

/// A chunk of a destroyed cube, tumbling away under gravity.
pub struct Debris {
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    pub age: f32,
    pub size: f32,
}

pub struct Flash {
    pub pos: [f32; 3],
    pub age: f32,
    pub size: f32,
}

/// An explosion shell expanding and fading (client only).
pub struct BlastFx {
    pub pos: [f32; 3],
    pub radius: f32,
    pub age: f32,
    pub life: f32,
}

/// Chunks that came to rest stay on the table for the wave (the report, item 6: the table records the battle), at most this many.
pub const MAX_RUBBLE: usize = 220;

/// A smoke puff's life (s), and the body share under which a bot smokes.
pub const SMOKE_LIFE: f32 = 1.3;
const HURT: f32 = 0.45;

#[derive(Default)]
pub struct Effects {
    /// Puffs rising from badly hurt bots.
    pub smoke: Vec<Spark>,
    pub blasts: Vec<BlastFx>,
    pub sparks: Vec<Spark>,
    pub flashes: Vec<Flash>,
    pub debris: Vec<Debris>,
    /// Chunks lying where they landed, until the wave ends.
    pub rubble: Vec<Debris>,
    /// Which bots were already wrecks (a new wreck bursts), and the wave (a new one sweeps the rubble).
    dead: Vec<bool>,
    wave: u32,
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
        if snap.game.wave != self.wave {
            self.wave = snap.game.wave;
            self.rubble.clear();
        }
        if self.dead.len() != snap.mechs.len() {
            self.dead.resize(snap.mechs.len(), false);
        }
        // a badly hurt bot smokes, more the worse it is, and spits a spark now and then
        for (i, m) in snap.mechs.iter().enumerate() {
            let every = (4.0 + 26.0 * (m.integrity / HURT)).max(4.0) as u32;
            if m.dead || m.integrity <= 0.0 || m.integrity >= HURT || m.stealth > 0.0 || !(snap.tick + i as u32 * 7).is_multiple_of(every) {
                continue;
            }
            let (u, v) = (hash01(m.pos[0], snap.tick as f32, 3), hash01(m.pos[2], snap.tick as f32, 4));
            let s = m.s();
            let at = [m.pos[0] + (u - 0.5) * 7.0 * s, m.pos[1] - m.drop + (11.0 + 5.0 * v) * s, m.pos[2] + (v - 0.5) * 5.0 * s];
            self.smoke.push(Spark { pos: at, vel: [(u - 0.5) * 2.0 + 0.8, 5.0 + 3.0 * v, (v - 0.5) * 2.0], age: 0.0 });
            if u < 0.3 {
                self.sparks.push(Spark { pos: at, vel: [(v - 0.5) * 24.0, 8.0 + 12.0 * v, (u - 0.15) * 60.0], age: 0.0 });
            }
        }
        if self.smoke.len() > 160 {
            let drop = self.smoke.len() - 160;
            self.smoke.drain(0..drop);
        }
        // a bot destroyed: a white-hot flash three times a hit's, and a burst of its blocks thrown out (the report, item 6)
        for (i, m) in snap.mechs.iter().enumerate() {
            if m.dead && !self.dead[i] {
                let s = m.s();
                let c = [m.pos[0], m.pos[1] + 10.0 * s - m.drop, m.pos[2]];
                self.flashes.push(Flash { pos: c, age: 0.0, size: 14.0 * s });
                self.blasts.push(BlastFx { pos: c, radius: 16.0 * s, age: 0.0, life: 0.45 });
                for k in 0..20u32 {
                    let (u, v, sp) = (hash01(c[0], c[2], k * 3 + 101), hash01(c[2], c[0], k * 3 + 102), hash01(c[1], c[0], k * 3 + 103));
                    let ang = u * std::f32::consts::TAU;
                    let speed = (10.0 + 34.0 * sp) * s.sqrt();
                    self.debris.push(Debris {
                        pos: [c[0] + ang.cos() * 3.0 * s, c[1], c[2] + ang.sin() * 3.0 * s],
                        vel: [ang.cos() * speed, (8.0 + 30.0 * v) * s.sqrt(), ang.sin() * speed],
                        age: 0.0,
                        size: (0.8 + 1.4 * sp) * s.sqrt(),
                    });
                }
            }
            self.dead[i] = m.dead;
        }
        for b in &snap.blasts {
            let life = if b.kind == pixbots_sim::WeaponKind::Nuclear { 2.2 } else { 0.55 };
            self.blasts.push(BlastFx { pos: b.pos, radius: b.radius, age: 0.0, life });
            for k in 0..14u32 {
                let (u, v, sp) = (hash01(b.pos[0], b.pos[2], k * 3 + 40), hash01(b.pos[2], b.pos[0], k * 3 + 41), hash01(b.pos[1], b.pos[0], k * 3 + 42));
                let ang = u * std::f32::consts::TAU;
                let speed = (0.4 + 0.8 * sp) * b.radius * 1.2;
                self.sparks.push(Spark { pos: b.pos, vel: [ang.cos() * speed, (0.2 + v) * speed, ang.sin() * speed], age: 0.0 });
            }
        }
        for p in &snap.flashes {
            self.flashes.push(Flash { pos: *p, age: 0.0, size: 3.2 });
        }
        for (a, b) in &snap.arcs {
            // a lightning arc: a string of bright flashes from one cube to the next, kinked a little so it reads as a bolt
            for k in 0..=7u32 {
                let t = k as f32 / 7.0;
                let (jx, jy, jz) = (hash01(a[0], b[2], k * 5 + 90) - 0.5, hash01(a[1], b[0], k * 5 + 91) - 0.5, hash01(a[2], b[1], k * 5 + 92) - 0.5);
                let kink = if k == 0 || k == 7 { 0.0 } else { 2.0 };
                let p = [a[0] + (b[0] - a[0]) * t + jx * kink, a[1] + (b[1] - a[1]) * t + jy * kink, a[2] + (b[2] - a[2]) * t + jz * kink];
                self.flashes.push(Flash { pos: p, age: 0.0, size: 2.4 });
            }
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
        for p in &snap.crits {
            // a critical hit on a vehicle's weak spot: a big flash and a fountain of sparks, twice an ordinary hit
            self.flashes.push(Flash { pos: *p, age: 0.0, size: 11.0 });
            for k in 0..26u32 {
                let (u, v, sp) = (hash01(p[0], p[2], k * 3 + 400), hash01(p[2], p[0], k * 3 + 401), hash01(p[1], p[0], k * 3 + 402));
                let ang = u * std::f32::consts::TAU;
                let up = 0.3 + 0.7 * v;
                let speed = 40.0 + 70.0 * sp;
                self.sparks.push(Spark { pos: *p, vel: [ang.cos() * speed * (1.0 - up * 0.5), up * speed, ang.sin() * speed * (1.0 - up * 0.5)], age: 0.0 });
            }
        }
        for m in snap.mechs.iter().filter(|m| m.jetting) {
            // jumpjet flame: sparks streaming down from both feet while thrusting
            let (st, ct) = m.leg_yaw.sin_cos();
            for (k, sx) in [-4.0f32, 4.0].iter().enumerate() {
                let p = [m.pos[0] + sx * ct, m.pos[1] + 0.5, m.pos[2] + sx * st];
                for n in 0..3u32 {
                    let (u, v) = (hash01(p[0], p[2], snap.tick.wrapping_mul(7) + n + k as u32 * 3), hash01(p[2], p[1], snap.tick.wrapping_mul(5) + n));
                    let ang = u * std::f32::consts::TAU;
                    self.sparks.push(Spark { pos: p, vel: [ang.cos() * 6.0 * v, -22.0 - 14.0 * v, ang.sin() * 6.0 * v], age: 0.1 * v });
                }
            }
        }
        for d in snap.detached.iter().take(14) {
            // a cube cut loose from its bot: it falls away as a bigger chunk
            let (u, v) = (hash01(d.pos[0], d.pos[2], 91), hash01(d.pos[2], d.pos[1], 92));
            let ang = u * std::f32::consts::TAU;
            self.debris.push(Debris { pos: d.pos, vel: [ang.cos() * 6.0, 2.0 + 6.0 * v, ang.sin() * 6.0], age: 0.0, size: 1.7 });
        }
        for h in &snap.hits {
            // a shot landing on a bot: a small flash and sparks; a destroyed cube also throws chunks
            self.flashes.push(Flash { pos: h.pos, age: 0.0, size: 3.0 });
            for k in 0..6u32 {
                let (u, v, sp) = (hash01(h.pos[0], h.pos[2], k * 5 + 1), hash01(h.pos[2], h.pos[1], k * 5 + 2), hash01(h.pos[1], h.pos[0], k * 5 + 3));
                let ang = u * std::f32::consts::TAU;
                let speed = 20.0 + 40.0 * sp;
                self.sparks.push(Spark { pos: h.pos, vel: [ang.cos() * speed, (0.2 + v) * speed, ang.sin() * speed], age: 0.0 });
            }
            if h.destroyed.is_some() {
                for k in 0..7u32 {
                    let (u, v, sp) = (hash01(h.pos[0], h.pos[1], k * 7 + 11), hash01(h.pos[1], h.pos[2], k * 7 + 12), hash01(h.pos[2], h.pos[0], k * 7 + 13));
                    let ang = u * std::f32::consts::TAU;
                    let speed = 8.0 + 22.0 * sp;
                    self.debris.push(Debris { pos: h.pos, vel: [ang.cos() * speed, 6.0 + 22.0 * v, ang.sin() * speed], age: 0.0, size: 0.6 + 0.9 * sp });
                }
            }
        }
        if self.debris.len() > 300 {
            let drop = self.debris.len() - 300;
            self.debris.drain(0..drop);
        }
        if self.sparks.len() > 600 {
            let drop = self.sparks.len() - 600;
            self.sparks.drain(0..drop);
        }
    }

    pub fn update(&mut self, dt: f32) {
        for b in &mut self.blasts {
            b.age += dt;
        }
        self.blasts.retain(|b| b.age < b.life);
        for f in &mut self.flashes {
            f.age += dt;
        }
        self.flashes.retain(|f| f.age < FLASH_LIFE);
        for p in &mut self.smoke {
            p.age += dt;
            for k in 0..3 {
                p.pos[k] += p.vel[k] * dt;
            }
        }
        self.smoke.retain(|p| p.age < SMOKE_LIFE);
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
        for d in &mut self.debris {
            d.age += dt;
            d.vel[1] -= GRAVITY * dt;
            for k in 0..3 {
                d.pos[k] += d.vel[k] * dt;
            }
            if d.pos[1] < d.size * 0.5 {
                d.pos[1] = d.size * 0.5;
                d.vel = [d.vel[0] * 0.5, -d.vel[1] * 0.25, d.vel[2] * 0.5];
            }
        }
        // a chunk that has come to rest on the table stays there as rubble; the rest fade
        let mut k = 0;
        while k < self.debris.len() {
            let d = &self.debris[k];
            if d.age > DEBRIS_LIFE * 0.7 && d.pos[1] <= d.size * 0.5 + 0.01 && d.vel[0].hypot(d.vel[2]) < 6.0 {
                let mut r = self.debris.swap_remove(k);
                r.vel = [0.0; 3];
                self.rubble.push(r);
                continue;
            }
            k += 1;
        }
        if self.rubble.len() > MAX_RUBBLE {
            let drop = self.rubble.len() - MAX_RUBBLE;
            self.rubble.drain(0..drop);
        }
        self.debris.retain(|d| d.age < DEBRIS_LIFE);
    }

    /// 1 -> 0 over a flash's life (for shrinking).
    pub fn flash_scale(f: &Flash) -> f32 {
        (1.0 - f.age / FLASH_LIFE).max(0.0)
    }

    pub fn debris_scale(d: &Debris) -> f32 {
        (1.0 - d.age / DEBRIS_LIFE).clamp(0.0, 1.0).sqrt()
    }

    pub fn spark_scale(s: &Spark) -> f32 {
        (1.0 - s.age / SPARK_LIFE).max(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pixbots_sim::{GameView, Phase, Snapshot};

    fn snap(flashes: Vec<[f32; 3]>, impacts: Vec<[f32; 3]>) -> Snapshot {
        Snapshot {
            tick: 0,
            mechs: vec![],
            shots: vec![],
            flashes,
            fired: vec![],
            backfires: vec![],
            coughing: vec![],
            impacts,
            arcs: vec![],
            hits: vec![],
            detached: vec![],
            game: GameView {
                boss_lane: None,
                wave: 0,
                phase: Phase::Ready,
                score: 0,
                enemies_left: 0,
                kills: 0,
                rule: pixbots_sim::TableRule::Plain,
                next_rule: pixbots_sim::TableRule::Plain,
                next_extraction: false,
                lives: 0,
                reboot: 0,
                heal: None,
                shield: None,
                cloak: None,
                smoke: None,
                orders: None,
                auto_next: None,
                pick_held: false,
                exit_open: false,
                in_match: false,
                match_won: None,
                boss_alive: false,
                boss_tell: None,
                jammed: 0,
                heat: [0; 8],
                venting: 0,
            },
            extents: [1.0, 1.0],
            map: pixbots_sim::MapLayout::single(),
            fields: vec![],
            blasts: vec![],
            cat: None,
            cat_events: vec![],
            ground: Default::default(),
            terrain: vec![],
            terrain_gen: 0,
            pickups: vec![],
            picked: vec![],
            haul: (0, 0),
            drones: vec![],
            dealt: vec![],
            taken: vec![],
            vehicles: vec![],
            powers: Default::default(),
            mortars: vec![],
            shells: vec![],
            gun_mark: None,
            zones: vec![],
            buffs: vec![],
            extraction: None,
            vents: vec![],
            statuses: vec![],
            jammers: vec![],
            clouds: vec![],
            lances: vec![],
            residue: vec![],
            crits: vec![],
            decoy: None,
            decoys: vec![],
            tractor: None,
            orbs: vec![],
        }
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
    fn a_destroyed_cube_throws_debris_and_a_plain_hit_only_sparks() {
        use pixbots_sim::BodyHit;
        let mut fx = Effects::default();
        let mut sn = snap(vec![], vec![]);
        sn.hits = vec![BodyHit { mech: 1, pos: [1.0, 5.0, -9.0], destroyed: None }];
        fx.ingest(&sn);
        assert_eq!((fx.debris.len(), fx.sparks.len()), (0, 6));
        sn.hits = vec![BodyHit { mech: 1, pos: [1.0, 5.0, -9.0], destroyed: Some((0, [0, 1, 2])) }];
        fx.ingest(&sn);
        assert_eq!(fx.debris.len(), 7);
        for _ in 0..120 {
            fx.update(1.0 / 60.0);
        }
        assert!(fx.debris.is_empty(), "debris fades");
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
