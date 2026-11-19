//! A bot's body as sim data: a set of 2 m cubes, each with hit points. Shots hit the first living cube they reach, so exposed cubes
//! (armour) take damage before the ones behind them (the reactor); a destroyed cube vanishes and exposes its neighbours. Cells are
//! in the build's lattice (x, y from the bot's lowest cube = 0, z); the torso group rotates with the torso and the legs group with the legs.

use std::collections::HashMap;

pub type Cell = [i32; 3];
pub const CUBE: f32 = 2.0;
/// Sample spacing when sweeping a shot segment through the cube lattice (cubes are 2 m, so this cannot skip one).
const SWEEP_STEP: f32 = 0.5;

pub const GROUP_TORSO: u8 = 0;
pub const GROUP_LEGS: u8 = 1;

#[derive(Clone, Debug, PartialEq)]
pub struct CubeSpec {
    pub cell: Cell,
    pub group: u8,
    pub hp: f32,
    /// Destroying a core cube kills the bot.
    pub core: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BodySpec {
    pub cubes: Vec<CubeSpec>,
}

#[derive(Clone, Debug)]
struct Cube {
    cell: Cell,
    group: u8,
    hp: f32,
    max_hp: f32,
    core: bool,
    alive: bool,
}

#[derive(Clone, Debug)]
pub struct Body {
    cubes: Vec<Cube>,
    index: HashMap<(u8, Cell), usize>,
    alive: usize,
    hp_left: f32,
    hp_max: f32,
    dead: bool,
}

/// Lattice cell containing a bot-local point (metres). Cube centres sit at x = 2 i, y = 2 j + 1, z = 2 k.
pub fn cell_of(local: [f32; 3]) -> Cell {
    [(local[0] / CUBE).round() as i32, (local[1] / CUBE).floor() as i32, (local[2] / CUBE).round() as i32]
}

/// Bot-local centre of a cell (metres).
pub fn cell_centre(c: Cell) -> [f32; 3] {
    [c[0] as f32 * CUBE, c[1] as f32 * CUBE + CUBE * 0.5, c[2] as f32 * CUBE]
}

impl Body {
    pub fn from_spec(spec: &BodySpec) -> Body {
        let mut cubes = Vec::with_capacity(spec.cubes.len());
        let mut index = HashMap::with_capacity(spec.cubes.len());
        let mut hp_max = 0.0;
        for (i, c) in spec.cubes.iter().enumerate() {
            index.insert((c.group, c.cell), i);
            hp_max += c.hp;
            cubes.push(Cube { cell: c.cell, group: c.group, hp: c.hp, max_hp: c.hp, core: c.core, alive: true });
        }
        Body { alive: cubes.len(), hp_left: hp_max, hp_max, cubes, index, dead: false }
    }

    pub fn cube_count(&self) -> usize {
        self.cubes.len()
    }

    pub fn alive_cubes(&self) -> usize {
        self.alive
    }

    /// Remaining hit points as a fraction of the original total (the player's "core integrity" gauge).
    pub fn integrity(&self) -> f32 {
        if self.hp_max > 0.0 {
            (self.hp_left / self.hp_max).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// Restore every cube to full health (the garage repair between waves).
    pub fn repair(&mut self) {
        for c in &mut self.cubes {
            c.hp = c.max_hp;
            c.alive = true;
        }
        self.alive = self.cubes.len();
        self.hp_left = self.hp_max;
        self.dead = false;
    }

    pub fn is_dead(&self) -> bool {
        self.dead
    }

    pub fn is_alive_at(&self, group: u8, cell: Cell) -> bool {
        self.index.get(&(group, cell)).map(|&i| self.cubes[i].alive).unwrap_or(false)
    }

    /// First living cube along the bot-local segment p0 -> p1 for one group: (cube index, entry parameter t in 0..=1).
    pub fn sweep(&self, group: u8, p0: [f32; 3], p1: [f32; 3]) -> Option<(usize, f32)> {
        let d = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        let n = (len / SWEEP_STEP).ceil().max(1.0) as u32;
        for s in 0..=n {
            let t = s as f32 / n as f32;
            let p = [p0[0] + d[0] * t, p0[1] + d[1] * t, p0[2] + d[2] * t];
            if let Some(&i) = self.index.get(&(group, cell_of(p))) {
                if self.cubes[i].alive {
                    return Some((i, t));
                }
            }
        }
        None
    }

    /// Apply damage to a cube. Returns the destroyed cell (and group) if it broke.
    pub fn damage(&mut self, idx: usize, amount: f32) -> Option<(u8, Cell)> {
        let total = self.cubes.len();
        let c = &mut self.cubes[idx];
        if !c.alive {
            return None;
        }
        let dealt = amount.min(c.hp);
        c.hp -= dealt;
        self.hp_left -= dealt;
        if c.hp <= 0.0 {
            c.alive = false;
            self.alive -= 1;
            if c.core || self.alive * 4 < total {
                self.dead = true; // core destroyed, or under a quarter of the bot is left
            }
            return Some((c.group, c.cell));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 3-cube column along z: armour in front (z = -1), the core behind it (z = 0), armour at the back (z = +1).
    fn column() -> Body {
        Body::from_spec(&BodySpec {
            cubes: vec![
                CubeSpec { cell: [0, 0, -1], group: GROUP_TORSO, hp: 40.0, core: false },
                CubeSpec { cell: [0, 0, 0], group: GROUP_TORSO, hp: 100.0, core: true },
                CubeSpec { cell: [0, 0, 1], group: GROUP_TORSO, hp: 40.0, core: false },
                CubeSpec { cell: [4, 0, 0], group: GROUP_TORSO, hp: 40.0, core: false },
            ],
        })
    }

    #[test]
    fn cell_mapping_round_trips_through_centres() {
        for c in [[0, 0, 0], [2, 3, -4], [-1, 0, 5]] {
            assert_eq!(cell_of(cell_centre(c)), c);
        }
        // a point near the edge of a cube still maps to it
        assert_eq!(cell_of([0.99, 0.01, -0.99]), [0, 0, 0]);
    }

    #[test]
    fn a_shot_from_the_front_hits_the_front_armour_first_not_the_core() {
        let b = column();
        let (idx, _) = b.sweep(GROUP_TORSO, [0.0, 1.0, -10.0], [0.0, 1.0, 10.0]).expect("hit");
        assert_eq!(b.cubes[idx].cell, [0, 0, -1], "front armour is hit before the core behind it");
    }

    #[test]
    fn destroying_the_front_exposes_the_core_and_killing_the_core_kills_the_bot() {
        let mut b = column();
        let front = b.sweep(GROUP_TORSO, [0.0, 1.0, -10.0], [0.0, 1.0, 10.0]).unwrap().0;
        assert_eq!(b.damage(front, 25.0), None, "armour survives the first hit");
        assert_eq!(b.damage(front, 25.0), Some((GROUP_TORSO, [0, 0, -1])), "and breaks on the second");
        let next = b.sweep(GROUP_TORSO, [0.0, 1.0, -10.0], [0.0, 1.0, 10.0]).unwrap().0;
        assert_eq!(b.cubes[next].cell, [0, 0, 0], "the core is exposed now");
        assert!(!b.is_dead());
        for _ in 0..4 {
            b.damage(next, 25.0);
        }
        assert!(b.is_dead(), "core destroyed");
    }

    #[test]
    fn misses_and_wrong_groups_do_not_hit() {
        let b = column();
        assert!(b.sweep(GROUP_TORSO, [10.0, 1.0, -10.0], [10.0, 1.0, 10.0]).is_none());
        assert!(b.sweep(GROUP_LEGS, [0.0, 1.0, -10.0], [0.0, 1.0, 10.0]).is_none());
    }

    #[test]
    fn integrity_falls_as_cubes_take_damage() {
        let mut b = column();
        assert!((b.integrity() - 1.0).abs() < 1e-6);
        b.damage(0, 20.0);
        assert!(b.integrity() < 1.0 && b.integrity() > 0.8);
    }

    #[test]
    fn a_thin_fast_sweep_cannot_skip_a_cube() {
        let b = column();
        // 5.3 m per tick along z through the column
        assert!(b.sweep(GROUP_TORSO, [0.0, 1.0, -3.0], [0.0, 1.0, 2.3]).is_some());
    }
}
