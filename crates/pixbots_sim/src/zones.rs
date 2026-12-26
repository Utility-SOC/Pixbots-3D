//! Capture zones: a ring on the table that the player holds for a few seconds to earn a timed buff (G's `ZoneObjective` and `CaptureBuffs`).
//!
//! Deterministic: the zones are placed from their own seeded stream when a wave starts, progress and buffs advance by whole ticks, and the state is folded
//! into the sim hash only while any zone or buff exists (the default hash does not change).

use crate::hash::StateHasher;
use crate::map::MapLayout;
use crate::rng::Rng;
use pixbots_dmath::Det as _;

/// Seconds the player must stand in a ring to take it.
pub const HOLD_SECONDS: f32 = 8.0;
/// How long a buff lasts, and how many may run at once.
pub const BUFF_SECONDS: f32 = 45.0;
pub const MAX_BUFFS: usize = 3;
pub const ZONE_RADIUS: f32 = 32.0;
/// Radius around an enemy-held ring within which enemies get armor and regen (P2.8).
pub const ENEMY_BUFF_RADIUS: f32 = 60.0;
pub const ENEMY_ARMOR_MULT: f32 = 0.9;
pub const ENEMY_REGEN_PER_SEC: f32 = 0.01;
/// The rings come in with wave 2 (wave 1 stays a plain tutorial wave).
pub const FIRST_WAVE: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuffKind {
    /// Weapon damage x1.12.
    Weapons,
    /// Damage taken x0.9.
    Armor,
    /// Speed and acceleration x1.12.
    Speed,
    /// 1 % of the body's hit points mended per second.
    Regen,
}

impl BuffKind {
    pub const ALL: [BuffKind; 4] = [BuffKind::Weapons, BuffKind::Armor, BuffKind::Speed, BuffKind::Regen];
    pub fn label(self) -> &'static str {
        match self {
            BuffKind::Weapons => "WEAPONS +12%",
            BuffKind::Armor => "ARMOR -10% DAMAGE",
            BuffKind::Speed => "SPEED +12%",
            BuffKind::Regen => "REGEN 1% PER S",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ZoneOwner {
    #[default]
    Neutral,
    Enemy,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zone {
    pub centre: [f32; 2],
    pub radius: f32,
    pub buff: BuffKind,
    /// 0..1: how much of the hold is done by the player.
    pub progress: f32,
    pub owner: ZoneOwner,
    /// 0..1: how much of the hold is done by enemies while neutral.
    pub enemy_progress: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ActiveBuff {
    pub kind: BuffKind,
    pub left: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Zones {
    pub zones: Vec<Zone>,
    pub buffs: Vec<ActiveBuff>,
}

/// The buff a ring gives, from where it stands (as in G: by position): the four quadrants of the table.
pub fn buff_at(centre: [f32; 2]) -> BuffKind {
    let q = ((centre[1].datan2(centre[0]) / std::f32::consts::FRAC_PI_2).floor() as i32).rem_euclid(4) as usize;
    BuffKind::ALL[q]
}

impl Zones {
    /// Rings for wave `wave`: one at wave 2, two from wave 10, three from wave 25, in spots on the table away from the middle and from each other.
    pub fn place(&mut self, layout: &MapLayout, rng: &mut Rng, wave: u32) {
        self.zones.clear();
        if wave < FIRST_WAVE {
            return;
        }
        let n = 1 + (wave >= 10) as usize + (wave >= 25) as usize;
        for _ in 0..n {
            let mut best = layout.random_spot(rng);
            for _ in 0..12 {
                let at = layout.random_spot(rng);
                let ok = at[0].dhypot(at[1]) > 90.0 && self.zones.iter().all(|z| (z.centre[0] - at[0]).dhypot(z.centre[1] - at[1]) > 160.0);
                if ok {
                    best = at;
                    break;
                }
            }
            self.zones.push(Zone { centre: best, radius: ZONE_RADIUS, buff: buff_at(best), progress: 0.0, owner: ZoneOwner::Neutral, enemy_progress: 0.0 });
        }
    }

    /// One tick. `player` is the player's position when alive. Returns the buffs granted this tick.
    pub fn step(&mut self, player: Option<[f32; 3]>, dt: f32) -> Vec<BuffKind> {
        self.step_with_enemies(player, &[], dt)
    }

    /// One tick with enemy positions: enemies can capture neutral rings; the player captures or recaptures by standing in them (P2.8).
    pub fn step_with_enemies(&mut self, player: Option<[f32; 3]>, enemies: &[[f32; 3]], dt: f32) -> Vec<BuffKind> {
        let mut granted = Vec::new();
        for b in self.buffs.iter_mut() {
            b.left -= dt;
        }
        self.buffs.retain(|b| b.left > 0.0);
        let mut done = Vec::new();
        for (i, z) in self.zones.iter_mut().enumerate() {
            let player_in = player.is_some_and(|p| (p[0] - z.centre[0]).dhypot(p[2] - z.centre[1]) <= z.radius);
            let enemy_in = enemies.iter().any(|e| (e[0] - z.centre[0]).dhypot(e[2] - z.centre[1]) <= z.radius);
            if player_in {
                z.progress = (z.progress + dt / HOLD_SECONDS).min(1.0);
                z.enemy_progress = (z.enemy_progress - dt / HOLD_SECONDS).max(0.0);
                if z.progress >= 1.0 {
                    done.push(i);
                }
            } else if enemy_in && z.owner == ZoneOwner::Neutral {
                z.progress = (z.progress - dt / HOLD_SECONDS * 0.5).max(0.0);
                z.enemy_progress = (z.enemy_progress + dt / HOLD_SECONDS).min(1.0);
                if z.enemy_progress >= 1.0 {
                    z.owner = ZoneOwner::Enemy;
                }
            } else {
                z.progress = (z.progress - dt / HOLD_SECONDS * 0.5).max(0.0); // an empty ring slowly lets go
                if z.owner == ZoneOwner::Neutral {
                    z.enemy_progress = (z.enemy_progress - dt / HOLD_SECONDS * 0.5).max(0.0);
                }
            }
        }
        for i in done.into_iter().rev() {
            let z = self.zones.remove(i);
            // one buff per kind (taking the same kind again renews it); at most MAX_BUFFS at once (the oldest gives way)
            if let Some(b) = self.buffs.iter_mut().find(|b| b.kind == z.buff) {
                b.left = BUFF_SECONDS;
            } else {
                if self.buffs.len() >= MAX_BUFFS {
                    self.buffs.remove(0);
                }
                self.buffs.push(ActiveBuff { kind: z.buff, left: BUFF_SECONDS });
            }
            granted.push(z.buff);
        }
        granted
    }

    pub fn has(&self, k: BuffKind) -> bool {
        self.buffs.iter().any(|b| b.kind == k)
    }

    pub fn weapons_mult(&self) -> f32 {
        if self.has(BuffKind::Weapons) {
            1.12
        } else {
            1.0
        }
    }
    pub fn damage_taken_mult(&self) -> f32 {
        if self.has(BuffKind::Armor) {
            0.9
        } else {
            1.0
        }
    }
    pub fn speed_mult(&self) -> f32 {
        if self.has(BuffKind::Speed) {
            1.12
        } else {
            1.0
        }
    }
    pub fn regen_per_second(&self) -> f32 {
        if self.has(BuffKind::Regen) {
            0.01
        } else {
            0.0
        }
    }

    /// True if `pos` is within `ENEMY_BUFF_RADIUS` (60 m) of any enemy-held ring (P2.8).
    pub fn enemy_buff_at(&self, pos: [f32; 3]) -> bool {
        self.zones.iter().any(|z| z.owner == ZoneOwner::Enemy && (pos[0] - z.centre[0]).dhypot(pos[2] - z.centre[1]) <= ENEMY_BUFF_RADIUS)
    }

    pub fn is_empty(&self) -> bool {
        self.zones.is_empty() && self.buffs.is_empty()
    }

    pub fn hash_into(&self, h: &mut StateHasher) {
        if self.is_empty() {
            return; // nothing in play: the default hash is unchanged
        }
        h.u32(self.zones.len() as u32);
        for z in &self.zones {
            h.f32(z.centre[0]);
            h.f32(z.centre[1]);
            h.f32(z.progress);
            h.u32(z.buff as u32);
            if z.owner != ZoneOwner::Neutral || z.enemy_progress > 0.0 {
                h.u32(z.owner as u32);
                h.f32(z.enemy_progress);
            }
        }
        h.u32(self.buffs.len() as u32);
        for b in &self.buffs {
            h.u32(b.kind as u32);
            h.f32(b.left);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::SimRng;

    const DT: f32 = 1.0 / 60.0;

    fn ring(at: [f32; 2], buff: BuffKind) -> Zones {
        Zones { zones: vec![Zone { centre: at, radius: ZONE_RADIUS, buff, progress: 0.0, owner: ZoneOwner::Neutral, enemy_progress: 0.0 }], buffs: Vec::new() }
    }

    #[test]
    fn standing_in_a_ring_for_the_hold_time_grants_its_buff_and_the_ring_is_used_up() {
        let mut z = ring([100.0, 0.0], BuffKind::Weapons);
        let mut granted = Vec::new();
        for _ in 0..((HOLD_SECONDS / DT) as usize + 2) {
            granted.extend(z.step(Some([100.0, 0.0, 10.0]), DT));
        }
        assert_eq!(granted, vec![BuffKind::Weapons]);
        assert!(z.zones.is_empty() && z.has(BuffKind::Weapons));
        assert!((z.weapons_mult() - 1.12).abs() < 1e-6 && z.damage_taken_mult() == 1.0);
    }

    #[test]
    fn leaving_lets_go_slowly_and_an_absent_player_takes_nothing() {
        let mut z = ring([100.0, 0.0], BuffKind::Speed);
        for _ in 0..120 {
            z.step(Some([100.0, 0.0, 0.0]), DT);
        }
        let p = z.zones[0].progress;
        assert!(p > 0.2 && p < 0.3, "{p}");
        for _ in 0..60 {
            z.step(Some([500.0, 0.0, 0.0]), DT);
        }
        assert!(z.zones[0].progress < p);
        for _ in 0..2000 {
            z.step(None, DT);
        }
        assert!(z.buffs.is_empty() && z.zones[0].progress == 0.0);
    }

    #[test]
    fn buffs_expire_renew_and_cap_at_three() {
        let mut z = Zones::default();
        for k in BuffKind::ALL {
            z.buffs.push(ActiveBuff { kind: k, left: 1.0 });
            if z.buffs.len() > MAX_BUFFS {
                break;
            }
        }
        let mut z = Zones {
            zones: Vec::new(),
            buffs: vec![
                ActiveBuff { kind: BuffKind::Weapons, left: 1.0 },
                ActiveBuff { kind: BuffKind::Armor, left: 20.0 },
                ActiveBuff { kind: BuffKind::Speed, left: 20.0 },
            ],
        };
        z.zones.push(Zone { centre: [0.0, 0.0], radius: ZONE_RADIUS, buff: BuffKind::Regen, progress: 0.999, owner: ZoneOwner::Neutral, enemy_progress: 0.0 });
        z.step(Some([0.0, 0.0, 0.0]), DT);
        assert_eq!(z.buffs.len(), 3, "a fourth buff pushes the oldest out");
        assert!(z.has(BuffKind::Regen) && !z.has(BuffKind::Weapons));
        z.buffs.iter_mut().for_each(|b| b.left = 0.01);
        for _ in 0..3 {
            z.step(None, DT);
        }
        assert!(z.buffs.is_empty(), "buffs run out");
        // the same kind renews instead of stacking
        let mut z = Zones {
            zones: vec![Zone {
                centre: [0.0, 0.0],
                radius: ZONE_RADIUS,
                buff: BuffKind::Armor,
                progress: 0.9999,
                owner: ZoneOwner::Neutral,
                enemy_progress: 0.0,
            }],
            buffs: vec![ActiveBuff { kind: BuffKind::Armor, left: 5.0 }],
        };
        z.step(Some([0.0, 0.0, 0.0]), DT);
        assert_eq!(z.buffs.len(), 1);
        assert!(z.buffs[0].left > 40.0);
    }

    #[test]
    fn rings_are_placed_the_same_way_every_time_and_grow_with_the_waves() {
        let layout = MapLayout::l_shape();
        let place = |wave: u32| {
            let mut z = Zones::default();
            let mut sr = SimRng::new(7);
            z.place(&layout, sr.stream("zone"), wave);
            z
        };
        assert!(place(1).zones.is_empty());
        assert_eq!(place(2).zones.len(), 1);
        assert_eq!(place(10).zones.len(), 2);
        assert_eq!(place(25).zones.len(), 3);
        assert_eq!(place(25), place(25), "same seed, same rings");
        for z in place(25).zones {
            assert_eq!(z.buff, buff_at(z.centre));
        }
    }

    #[test]
    fn nothing_in_play_leaves_the_hash_alone() {
        let mut a = StateHasher::new();
        a.u32(1);
        let mut b = StateHasher::new();
        b.u32(1);
        Zones::default().hash_into(&mut b);
        assert_eq!(a.finish(), b.finish());
        let mut c = StateHasher::new();
        c.u32(1);
        ring([1.0, 2.0], BuffKind::Armor).hash_into(&mut c);
        assert_ne!(a.finish(), c.finish());
    }

    #[test]
    fn enemies_capture_rings_grant_local_buff_and_can_be_recaptured() {
        let mut z = ring([100.0, 0.0], BuffKind::Armor);
        let enemy = [100.0, 0.0, 5.0];
        for _ in 0..((HOLD_SECONDS / DT) as usize + 2) {
            let g = z.step_with_enemies(None, &[enemy], DT);
            assert!(g.is_empty(), "enemy capture grants no player buff");
        }
        assert_eq!(z.zones.len(), 1, "enemy-held ring stays on the table");
        assert_eq!(z.zones[0].owner, ZoneOwner::Enemy);
        assert!(z.enemy_buff_at([100.0, 0.0, 59.0]), "buff applies within 60 m");
        assert!(!z.enemy_buff_at([100.0, 0.0, 61.0]), "buff does not apply past 60 m");

        // Player recaptures by standing in it
        let mut granted = Vec::new();
        for _ in 0..((HOLD_SECONDS / DT) as usize + 2) {
            granted.extend(z.step_with_enemies(Some([100.0, 0.0, 0.0]), &[enemy], DT));
        }
        assert_eq!(granted, vec![BuffKind::Armor]);
        assert!(z.zones.is_empty() && z.has(BuffKind::Armor));
    }
}
