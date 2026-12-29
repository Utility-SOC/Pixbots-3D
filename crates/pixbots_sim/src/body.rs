//! A bot's body as sim data: a set of 2 m cubes, each with hit points. Structure matters: cubes that lose their face-connected path to
//! the reactor core detach and fall away (cutting a strut drops a whole arm; cutting the spine drops the legs and the torso topples to the
//! ground, still alive and firing, crawling). A bot dies when its reactor core or its head is destroyed. Shots hit the first living cube they reach, so exposed cubes
//! (armour) take damage before the ones behind them (the reactor); a destroyed cube vanishes and exposes its neighbours. Cells are
//! in the build's lattice (x, y from the bot's lowest cube = 0, z); the torso group rotates with the torso and the legs group with the legs.

use std::collections::HashMap;

pub type Cell = [i32; 3];
pub const CUBE: f32 = 2.0;
/// Sample spacing when sweeping a shot segment through the cube lattice (cubes are 2 m, so this cannot skip one).
const SWEEP_STEP: f32 = 0.5;

/// A weapon barrel tip (bot-local metres) and the mount cube it belongs to: lose the mount (destroyed or detached) and the gun goes with it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Muzzle {
    pub pos: [f32; 3],
    pub mount: Option<(u8, Cell)>,
}

impl From<[f32; 3]> for Muzzle {
    /// A muzzle with no mount cube (always works): handy for tests and for bots without cube-level weapons.
    fn from(pos: [f32; 3]) -> Muzzle {
        Muzzle { pos, mount: None }
    }
}

pub const GROUP_TORSO: u8 = 0;
pub const GROUP_LEGS: u8 = 1;

#[derive(Clone, Debug, PartialEq)]
pub struct CubeSpec {
    pub cell: Cell,
    pub group: u8,
    pub hp: f32,
    /// Destroying the core cube kills the bot; every other cube must stay face-connected to it or it detaches.
    pub core: bool,
    /// Head (cockpit) cubes: the bot dies when all of them are gone.
    pub head: bool,
}

/// Where an articulated leg's joints are (bot-local metres, y up from the lowest cube), so cubes can be grouped into pelvis, thigh, shin
/// and foot and swing with the walk cycle. Cubes of the legs group with x <= `left_max_x` belong to the left leg.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LegRig {
    pub ankle: f32,
    pub knee: f32,
    pub hip: f32,
    pub pivot_z: f32,
    pub left_max_x: i32,
}

/// Leg segments (0 = fixed to the hips: the pelvis and anything that is not a leg).
pub const SEG_FIXED: u8 = 0;
pub const SEG_THIGH: u8 = 1;
pub const SEG_SHIN: u8 = 2;
pub const SEG_FOOT: u8 = 3;

/// The arms, for the crawl: which cells belong to the left and right arm and where each hangs from (bot-local metres), so the hit cubes can
/// swing with the arm while the bot drags itself along.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ArmRig {
    pub shoulder_y: f32,
    /// Hinge z of the left and right arm.
    pub pivot_z: [f32; 2],
    pub left: Vec<Cell>,
    pub right: Vec<Cell>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BodySpec {
    pub cubes: Vec<CubeSpec>,
    pub rig: Option<LegRig>,
    pub arms: Option<ArmRig>,
}

#[derive(Clone, Debug)]
struct Cube {
    cell: Cell,
    group: u8,
    hp: f32,
    max_hp: f32,
    core: bool,
    head: bool,
    alive: bool,
    /// Leg articulation class: segment (SEG_*) and side (0 left, 1 right); see `LegRig`.
    seg: u8,
    side: u8,
    /// Whether the bot stands on it: a leg cube below the hip. The hip bridge above is part of the legs too, but no bot stands on that alone.
    stands: bool,
    /// 0 = not an arm, 1 = left arm, 2 = right arm.
    arm: u8,
}

#[derive(Clone, Debug)]
pub struct Body {
    cubes: Vec<Cube>,
    index: HashMap<(u8, Cell), usize>,
    by_cell: HashMap<Cell, usize>,
    core_idx: Option<usize>,
    alive: usize,
    hp_left: f32,
    hp_max: f32,
    dead: bool,
    head_total: usize,
    head_alive: usize,
    legs_total: usize,
    legs_alive: usize,
    toppled: bool,
    drop: f32,
    rig: Option<LegRig>,
    arms: Option<ArmRig>,
}

/// What one hit did to the structure.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Damage {
    /// The cube that broke, if this hit broke one.
    pub destroyed: Option<(u8, Cell)>,
    /// Cubes that lost their connection to the core because of it and fell away.
    pub detached: Vec<(u8, Cell)>,
    /// Hit points the hit actually took (never more than the cube had): for the damage numbers.
    pub dealt: f32,
}

const NEIGHBOURS: [Cell; 6] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];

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
        let mut by_cell = HashMap::with_capacity(spec.cubes.len());
        let (mut hp_max, mut head_total, mut legs_total) = (0.0, 0usize, 0usize);
        let mut core_idx = None;
        for (i, c) in spec.cubes.iter().enumerate() {
            index.insert((c.group, c.cell), i);
            by_cell.insert(c.cell, i);
            hp_max += c.hp;
            head_total += c.head as usize;
            if c.core && core_idx.is_none() {
                core_idx = Some(i);
            }
            let (mut seg, mut side) = (SEG_FIXED, 0u8);
            if let (Some(r), true) = (spec.rig, c.group == GROUP_LEGS) {
                let y = c.cell[1] as f32 * CUBE + CUBE * 0.5;
                seg = if y >= r.hip {
                    SEG_FIXED
                } else if y >= r.knee {
                    SEG_THIGH
                } else if y >= r.ankle {
                    SEG_SHIN
                } else {
                    SEG_FOOT
                };
                side = (c.cell[0] > r.left_max_x) as u8;
            }
            let stands = c.group == GROUP_LEGS && (spec.rig.is_none() || seg != SEG_FIXED);
            legs_total += stands as usize;
            let arm = spec.arms.as_ref().map_or(0, |a| {
                if a.left.contains(&c.cell) {
                    1
                } else if a.right.contains(&c.cell) {
                    2
                } else {
                    0
                }
            });
            cubes.push(Cube { cell: c.cell, group: c.group, hp: c.hp, max_hp: c.hp, core: c.core, head: c.head, alive: true, seg, side, stands, arm });
        }
        Body {
            alive: cubes.len(),
            hp_left: hp_max,
            hp_max,
            cubes,
            index,
            by_cell,
            core_idx,
            dead: false,
            head_total,
            head_alive: head_total,
            legs_total,
            legs_alive: legs_total,
            toppled: false,
            drop: 0.0,
            rig: spec.rig,
            arms: spec.arms.clone(),
        }
    }

    pub fn arm_rig(&self) -> Option<&ArmRig> {
        self.arms.as_ref()
    }

    pub fn rig(&self) -> Option<LegRig> {
        self.rig
    }

    /// Current hit points of cube `idx`.
    pub fn cube_hp(&self, idx: usize) -> f32 {
        self.cubes[idx].hp
    }

    /// The cubes of a region (0 torso, 1 head, 2 left arm, 3 right arm, 4 left leg, 5 right leg), by index: for tests and debug aids.
    pub fn region_cubes(&self, region: usize) -> Vec<usize> {
        (0..self.cubes.len()).filter(|&i| Self::region_of(&self.cubes[i]) == region).collect()
    }

    /// Every living cube (for systemic damage that reaches them all).
    pub fn living(&self) -> Vec<usize> {
        (0..self.cubes.len()).filter(|&i| self.cubes[i].alive).collect()
    }

    /// Would `amount` more damage to this cube kill the bot (the core, the last of the cockpit, or what holds the cockpit on)?
    pub fn would_die(&self, i: usize, amount: f32) -> bool {
        if self.cubes.get(i).is_none_or(|c| !c.alive || c.hp > amount) {
            return false;
        }
        let mut test = self.clone();
        test.damage(i, amount);
        test.is_dead()
    }

    pub fn cube_count(&self) -> usize {
        self.cubes.len()
    }

    /// Half-way up the torso (arms left out), in the body's own units above its feet: where a shooter aims for the middle of it.
    pub fn torso_middle(&self) -> Option<f32> {
        let ys = self.cubes.iter().filter(|c| c.alive && c.group == GROUP_TORSO && c.arm == 0).map(|c| cell_centre(c.cell)[1]);
        let (lo, hi) = ys.fold((f32::MAX, f32::MIN), |(lo, hi), y| (lo.min(y), hi.max(y)));
        (lo <= hi).then_some((lo + hi) * 0.5)
    }

    pub fn alive_cubes(&self) -> usize {
        self.alive
    }

    /// Total hit points when whole.
    pub fn max_hp(&self) -> f32 {
        self.hp_max
    }

    /// How much of each region is left (hit points as a fraction of the whole): torso (and pack), head, left arm, right arm, left leg, right leg.
    /// A region the body does not have reads 1. For the damage paper doll.
    pub fn regions(&self) -> [f32; 6] {
        let (mut left, mut max) = ([0f32; 6], [0f32; 6]);
        for c in &self.cubes {
            let r = Self::region_of(c);
            max[r] += c.max_hp;
            if c.alive {
                left[r] += c.hp.max(0.0);
            }
        }
        let mut out = [1.0f32; 6];
        for i in 0..6 {
            if max[i] > 0.0 {
                out[i] = (left[i] / max[i]).clamp(0.0, 1.0);
            }
        }
        out
    }

    /// Remaining hit points as a fraction of the original total (the player's "core integrity" gauge).
    pub fn integrity(&self) -> f32 {
        if self.hp_max > 0.0 {
            (self.hp_left / self.hp_max).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// Mend up to `amount` hit points on the living cubes, the most hurt first (a Chinook drone's pulse). Broken cubes stay broken. Returns what was mended.
    pub fn heal(&mut self, amount: f32) -> f32 {
        let mut left = amount.max(0.0);
        let mut done = 0.0;
        while left > 0.01 {
            let Some((i, _)) = self
                .cubes
                .iter()
                .enumerate()
                .filter(|(_, c)| c.alive && c.hp < c.max_hp)
                .max_by(|a, b| (a.1.max_hp - a.1.hp).partial_cmp(&(b.1.max_hp - b.1.hp)).unwrap_or(std::cmp::Ordering::Equal))
            else {
                break;
            };
            let c = &mut self.cubes[i];
            let step = left.min(c.max_hp - c.hp);
            c.hp += step;
            self.hp_left += step;
            left -= step;
            done += step;
        }
        done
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
        self.head_alive = self.head_total;
        self.legs_alive = self.legs_total;
        self.toppled = false;
        self.drop = 0.0;
    }

    /// Damage over time: `amount` to one living cube, chosen by `pick` (so a seeded or tick-based pick stays deterministic).
    pub fn damage_spread(&mut self, amount: f32, pick: u32) -> Damage {
        let alive: Vec<usize> = (0..self.cubes.len()).filter(|&i| self.cubes[i].alive).collect();
        if alive.is_empty() {
            return Damage::default();
        }
        self.damage(alive[pick as usize % alive.len()], amount)
    }

    /// Which of `regions()`' six a cube belongs to.
    fn region_of(c: &Cube) -> usize {
        if c.head {
            1
        } else if c.arm == 1 {
            2
        } else if c.arm == 2 {
            3
        } else if c.group == GROUP_LEGS {
            4 + (c.side.min(1) as usize)
        } else {
            0
        }
    }

    /// Bring one region back whole (a limb's reboot): its cubes return at full health and the counters follow. The torso (which holds the core)
    /// and the head (losing it ends the bot) are never rebooted this way; returns whether anything came back.
    pub fn repair_region(&mut self, region: usize) -> bool {
        if !(2..=5).contains(&region) {
            return false;
        }
        let mut any = false;
        for c in &mut self.cubes {
            if Self::region_of(c) == region && (!c.alive || c.hp < c.max_hp) {
                c.hp = c.max_hp;
                c.alive = true;
                any = true;
            }
        }
        if any {
            self.alive = self.cubes.iter().filter(|c| c.alive).count();
            self.hp_left = self.cubes.iter().filter(|c| c.alive).map(|c| c.hp.max(0.0)).sum();
            self.legs_alive = self.cubes.iter().filter(|c| c.alive && c.stands).count();
            if self.toppled && self.legs_alive > 0 {
                self.toppled = false;
                self.drop = 0.0;
            }
        }
        any
    }

    /// The legs were cut away: the torso has fallen to the ground and the bot crawls.
    pub fn is_toppled(&self) -> bool {
        self.toppled
    }

    /// The living leg cubes the torso stands on: the top of the hip bridge. With all of them gone the legs fall away.
    pub fn hip_joint(&self) -> Vec<usize> {
        let torso = |c: Cell| self.by_cell.get(&c).is_some_and(|&j| self.cubes[j].alive && self.cubes[j].group != GROUP_LEGS);
        let joint = |c: &Cube| NEIGHBOURS.iter().any(|d| torso([c.cell[0] + d[0], c.cell[1] + d[1], c.cell[2] + d[2]]));
        (0..self.cubes.len()).filter(|&i| self.cubes[i].alive && self.cubes[i].group == GROUP_LEGS && joint(&self.cubes[i])).collect()
    }

    /// How far (metres) the remaining body has dropped now that its legs are gone.
    pub fn drop_height(&self) -> f32 {
        self.drop
    }

    /// Is this cube still part of the bot (not destroyed, not detached)?
    pub fn is_attached(&self, group: u8, cell: Cell) -> bool {
        self.is_alive_at(group, cell)
    }

    pub fn is_dead(&self) -> bool {
        self.dead
    }

    pub fn is_alive_at(&self, group: u8, cell: Cell) -> bool {
        self.index.get(&(group, cell)).map(|&i| self.cubes[i].alive).unwrap_or(false)
    }

    /// First living cube along the bot-local segment p0 -> p1 for one group: (cube index, entry parameter t in 0..=1).
    pub fn sweep(&self, group: u8, p0: [f32; 3], p1: [f32; 3]) -> Option<(usize, f32)> {
        self.sweep_where(group, p0, p1, |_| true)
    }

    /// Sweep the torso group's cubes that are not part of an arm (used while the arms are drawn swinging).
    pub fn sweep_torso_without_arms(&self, p0: [f32; 3], p1: [f32; 3]) -> Option<(usize, f32)> {
        self.sweep_where(GROUP_TORSO, p0, p1, |c| c.arm == 0)
    }

    /// Sweep one arm's cubes (`side` 0 = left, 1 = right) at rest positions.
    pub fn sweep_arm(&self, side: u8, p0: [f32; 3], p1: [f32; 3]) -> Option<(usize, f32)> {
        self.sweep_where(GROUP_TORSO, p0, p1, |c| c.arm == side + 1)
    }

    /// The same sweep restricted to one articulated leg segment (`side` is ignored for the fixed segment).
    pub fn sweep_leg(&self, side: u8, seg: u8, p0: [f32; 3], p1: [f32; 3]) -> Option<(usize, f32)> {
        self.sweep_where(GROUP_LEGS, p0, p1, |c| c.seg == seg && (seg == SEG_FIXED || c.side == side))
    }

    fn sweep_where(&self, group: u8, p0: [f32; 3], p1: [f32; 3], keep: impl Fn(&Cube) -> bool) -> Option<(usize, f32)> {
        let d = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        let n = (len / SWEEP_STEP).ceil().max(1.0) as u32;
        for s in 0..=n {
            let t = s as f32 / n as f32;
            let p = [p0[0] + d[0] * t, p0[1] + d[1] * t, p0[2] + d[2] * t];
            if let Some(&i) = self.index.get(&(group, cell_of(p))) {
                if self.cubes[i].alive && keep(&self.cubes[i]) {
                    return Some((i, t));
                }
            }
        }
        None
    }

    /// Living cubes of one group whose centre is within `radius` metres of `centre` (bot-local): (cube index, distance). For blasts.
    pub fn cubes_within(&self, group: u8, centre: [f32; 3], radius: f32) -> Vec<(usize, f32)> {
        let mut v = Vec::new();
        for (i, c) in self.cubes.iter().enumerate() {
            if !c.alive || c.group != group {
                continue;
            }
            let p = cell_centre(c.cell);
            let d = ((p[0] - centre[0]).powi(2) + (p[1] - centre[1]).powi(2) + (p[2] - centre[2]).powi(2)).sqrt();
            if d <= radius {
                v.push((i, d));
            }
        }
        v
    }

    /// The world's centre of a living cube's bot-local position and group (for the one that was just hit).
    pub fn cube_cell(&self, idx: usize) -> (u8, Cell) {
        (self.cubes[idx].group, self.cubes[idx].cell)
    }

    fn lose(&mut self, j: usize) {
        let c = &mut self.cubes[j];
        if !c.alive {
            return;
        }
        c.alive = false;
        self.alive -= 1;
        self.head_alive -= c.head as usize;
        self.legs_alive -= c.stands as usize;
    }

    /// The living cubes of `group` that face a blast coming along `axis` (0 x, 1 y, 2 z) from the `sign` side: in every line of cubes
    /// along that axis, the `layers` nearest it.
    pub fn facing_cubes(&self, group: u8, axis: usize, sign: i32, layers: usize) -> Vec<usize> {
        let mut lines: std::collections::BTreeMap<(i32, i32), Vec<(i32, usize)>> = Default::default();
        for (i, c) in self.cubes.iter().enumerate().filter(|(_, c)| c.alive && c.group == group) {
            lines.entry((c.cell[(axis + 1) % 3], c.cell[(axis + 2) % 3])).or_default().push((-c.cell[axis] * sign, i));
        }
        let mut out = Vec::new();
        for mut line in lines.into_values() {
            line.sort_unstable();
            out.extend(line.iter().take(layers).map(|x| x.1));
        }
        out
    }

    /// The living cubes a lightning strike on `struck` runs through: everything straight below it, and with `spread` above 0 the cubes
    /// around it and around those below, wider the further down (up to twice `spread`). Nearest first; the struck cube is not listed.
    pub fn strike_cubes(&self, struck: usize, spread: i32) -> Vec<usize> {
        let at = self.cubes[struck].cell;
        let mut out: Vec<(i32, i32, usize)> = Vec::new();
        for (i, c) in self.cubes.iter().enumerate().filter(|(i, c)| c.alive && *i != struck) {
            let down = at[1] - c.cell[1];
            if down < 0 {
                continue;
            }
            let reach = if spread == 0 { 0 } else { (spread + down / 3).min(spread * 2) };
            let out_by = (c.cell[0] - at[0]).abs().max((c.cell[2] - at[2]).abs());
            if out_by <= reach {
                out.push((down, out_by, i));
            }
        }
        out.sort_unstable();
        out.into_iter().map(|x| x.2).collect()
    }

    /// Apply damage to a cube; breaking it can detach whatever it was holding up.
    pub fn damage(&mut self, idx: usize, amount: f32) -> Damage {
        let mut out = Damage::default();
        let c = &mut self.cubes[idx];
        if !c.alive {
            return out;
        }
        let dealt = amount.min(c.hp);
        c.hp -= dealt;
        self.hp_left -= dealt;
        out.dealt = dealt;
        if c.hp > 0.0 {
            return out;
        }
        let (group, cell, core) = (c.group, c.cell, c.core);
        self.lose(idx);
        out.destroyed = Some((group, cell));
        if core {
            self.dead = true; // the reactor went: the whole bot dies
            return out;
        }
        self.settle(&mut out, Some(cell));
        out
    }

    /// Are the living face-neighbours of `c` (just removed) all still connected to each other by living cubes within the 26 cells around `c`?
    fn neighbours_still_joined(&self, c: Cell) -> bool {
        let alive_at = |p: Cell| self.by_cell.get(&p).is_some_and(|&j| self.cubes[j].alive);
        let faces: Vec<Cell> = NEIGHBOURS.iter().map(|d| [c[0] + d[0], c[1] + d[1], c[2] + d[2]]).filter(|&p| alive_at(p)).collect();
        if faces.len() <= 1 {
            return true; // a leaf (or an island) cannot cut anything
        }
        let near = |p: Cell| (p[0] - c[0]).abs() <= 1 && (p[1] - c[1]).abs() <= 1 && (p[2] - c[2]).abs() <= 1 && p != c;
        let mut seen: Vec<Cell> = vec![faces[0]];
        let mut stack = vec![faces[0]];
        while let Some(p) = stack.pop() {
            for d in NEIGHBOURS {
                let q = [p[0] + d[0], p[1] + d[1], p[2] + d[2]];
                if near(q) && alive_at(q) && !seen.contains(&q) {
                    seen.push(q);
                    stack.push(q);
                }
            }
        }
        faces.iter().all(|f| seen.contains(f))
    }

    /// After a cube broke: detach everything no longer face-connected to the core, then check the head and the legs.
    fn settle(&mut self, out: &mut Damage, removed: Option<Cell>) {
        // A cube whose living face-neighbours are still connected to each other through the 3x3x3 block around it cannot have cut anything off,
        // so the whole-body flood is skipped (the common case: peeling a surface, a blast eating a solid block). Exact, not a heuristic.
        let local_ok = removed.is_some_and(|c| self.neighbours_still_joined(c));
        if let (Some(root), false) = (self.core_idx, local_ok) {
            let mut reach = vec![false; self.cubes.len()];
            let mut stack = vec![root];
            reach[root] = true;
            while let Some(i) = stack.pop() {
                let cell = self.cubes[i].cell;
                for d in NEIGHBOURS {
                    if let Some(&j) = self.by_cell.get(&[cell[0] + d[0], cell[1] + d[1], cell[2] + d[2]]) {
                        if self.cubes[j].alive && !reach[j] {
                            reach[j] = true;
                            stack.push(j);
                        }
                    }
                }
            }
            let lost: Vec<usize> = (0..self.cubes.len()).filter(|&j| self.cubes[j].alive && !reach[j]).collect();
            for j in lost {
                self.hp_left -= self.cubes[j].hp.max(0.0);
                out.detached.push((self.cubes[j].group, self.cubes[j].cell));
                self.lose(j);
            }
        }
        if self.head_total > 0 && self.head_alive == 0 {
            self.dead = true; // the head (cockpit) is gone
        }
        if !self.toppled && self.legs_total > 0 && self.legs_alive == 0 {
            // the legs are gone: the rest drops until its lowest cube rests on the table
            self.toppled = true;
            // The torso lies on its own underside, not on the arms hanging below it: the lowest cube within the torso's footprint
            // (two cubes either side of the core) sets how far it drops. Arms may sink into the table, which reads as them dragging.
            let core = self.core_idx.map(|i| self.cubes[i].cell).unwrap_or([0, 0, 0]);
            let under = |c: &&Cube| c.alive && (c.cell[0] - core[0]).abs() <= 2 && (c.cell[2] - core[2]).abs() <= 2;
            let lowest = self
                .cubes
                .iter()
                .filter(under)
                .map(|c| c.cell[1])
                .min()
                .or_else(|| self.cubes.iter().filter(|c| c.alive).map(|c| c.cell[1]).min())
                .unwrap_or(0);
            self.drop = lowest.max(0) as f32 * CUBE;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 3-cube column along z: armour in front (z = -1), the core behind it (z = 0), armour at the back (z = +1).
    fn column() -> Body {
        Body::from_spec(&BodySpec {
            cubes: vec![
                CubeSpec { cell: [0, 0, -1], group: GROUP_TORSO, hp: 40.0, core: false, head: false },
                CubeSpec { cell: [0, 0, 0], group: GROUP_TORSO, hp: 100.0, core: true, head: false },
                CubeSpec { cell: [0, 0, 1], group: GROUP_TORSO, hp: 40.0, core: false, head: false },
                CubeSpec { cell: [4, 0, 0], group: GROUP_TORSO, hp: 40.0, core: false, head: false },
            ],
            rig: None,
            arms: None,
        })
    }

    #[test]
    fn a_lost_arm_can_be_rebooted_whole_but_never_the_torso_or_head() {
        let mut b = Body::from_spec(&BodySpec {
            cubes: vec![
                CubeSpec { cell: [0, 0, 0], group: GROUP_TORSO, hp: 100.0, core: true, head: false },
                CubeSpec { cell: [0, 1, 0], group: GROUP_TORSO, hp: 40.0, core: false, head: true },
                CubeSpec { cell: [0, 0, 1], group: GROUP_TORSO, hp: 40.0, core: false, head: false },
                CubeSpec { cell: [0, 0, 2], group: GROUP_TORSO, hp: 40.0, core: false, head: false },
            ],
            rig: None,
            arms: Some(ArmRig { shoulder_y: 0.0, pivot_z: [1.0, -1.0], left: vec![[0, 0, 1], [0, 0, 2]], right: vec![] }),
        });
        assert!(!b.repair_region(0) && !b.repair_region(1), "the torso and head are never rebooted");
        assert!(!b.repair_region(2), "nothing to bring back");
        for cell in [[0, 0, 1], [0, 0, 2]] {
            let i = b.index[&(GROUP_TORSO, cell)];
            b.damage(i, 1.0e6);
        }
        assert_eq!(b.regions()[2], 0.0, "the left arm is gone");
        let alive = b.alive_cubes();
        assert!(b.repair_region(2));
        assert_eq!(b.regions(), [1.0; 6]);
        assert!(b.alive_cubes() > alive);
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
        assert_eq!(b.damage(front, 25.0).destroyed, None, "armour survives the first hit");
        assert_eq!(b.damage(front, 25.0).destroyed, Some((GROUP_TORSO, [0, 0, -1])), "and breaks on the second");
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

    fn cube(cell: Cell, group: u8, hp: f32, core: bool, head: bool) -> CubeSpec {
        CubeSpec { cell, group, hp, core, head }
    }

    /// A little bot: legs (two cubes) under a single-cube spine, the core above it, the head on top, and an arm hanging off a strut.
    fn little_bot() -> Body {
        Body::from_spec(&BodySpec {
            cubes: vec![
                cube([0, 0, 0], GROUP_LEGS, 40.0, false, false),
                cube([0, 1, 0], GROUP_LEGS, 40.0, false, false),
                cube([0, 2, 0], GROUP_TORSO, 40.0, false, false), // the spine
                cube([0, 3, 0], GROUP_TORSO, 100.0, true, false), // reactor core
                cube([0, 4, 0], GROUP_TORSO, 40.0, false, true),  // head
                cube([1, 3, 0], GROUP_TORSO, 40.0, false, false), // arm strut
                cube([2, 3, 0], GROUP_TORSO, 40.0, false, false), // arm
            ],
            rig: None,
            arms: None,
        })
    }

    fn break_cube(b: &mut Body, group: u8, cell: Cell) -> Damage {
        let idx = b.index[&(group, cell)];
        let mut last = Damage::default();
        for _ in 0..20 {
            let d = b.damage(idx, 25.0);
            if d.destroyed.is_some() {
                last = d;
                break;
            }
        }
        last
    }

    #[test]
    fn cutting_the_spine_drops_the_legs_and_topples_the_bot_but_it_lives() {
        let mut b = little_bot();
        let d = break_cube(&mut b, GROUP_TORSO, [0, 2, 0]);
        assert_eq!(d.destroyed, Some((GROUP_TORSO, [0, 2, 0])));
        let mut gone = d.detached.clone();
        gone.sort();
        assert_eq!(gone, vec![(GROUP_LEGS, [0, 0, 0]), (GROUP_LEGS, [0, 1, 0])], "the legs fall away with the cut spine");
        assert!(b.is_toppled() && !b.is_dead(), "toppled but alive");
        assert!((b.drop_height() - 3.0 * CUBE).abs() < 1e-4, "the body drops to rest on the table: {}", b.drop_height());
        assert!(b.is_attached(GROUP_TORSO, [0, 4, 0]) && b.is_attached(GROUP_TORSO, [2, 3, 0]), "head and arm stay on");
    }

    #[test]
    fn cutting_an_arm_strut_drops_only_the_arm() {
        let mut b = little_bot();
        let d = break_cube(&mut b, GROUP_TORSO, [1, 3, 0]);
        assert_eq!(d.detached, vec![(GROUP_TORSO, [2, 3, 0])]);
        assert!(!b.is_toppled() && !b.is_dead() && b.is_attached(GROUP_LEGS, [0, 0, 0]));
    }

    #[test]
    fn the_head_going_kills_even_a_healthy_toppled_bot_and_so_does_the_core() {
        let mut b = little_bot();
        break_cube(&mut b, GROUP_TORSO, [0, 2, 0]);
        assert!(!b.is_dead());
        break_cube(&mut b, GROUP_TORSO, [0, 4, 0]);
        assert!(b.is_dead(), "blowing up the head ends the crawling torso");
        let mut c = little_bot();
        break_cube(&mut c, GROUP_TORSO, [0, 3, 0]);
        assert!(c.is_dead(), "the reactor core going also kills");
    }

    #[test]
    fn repair_restores_structure_and_standing() {
        let mut b = little_bot();
        break_cube(&mut b, GROUP_TORSO, [0, 2, 0]);
        b.repair();
        assert!(!b.is_toppled() && !b.is_dead() && b.drop_height() == 0.0 && b.is_attached(GROUP_LEGS, [0, 1, 0]));
        assert!((b.integrity() - 1.0).abs() < 1e-6);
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

    /// Audit: kill every cube of a big solid bot one by one (a nuke's worst case) and time it. It must finish well inside a frame budget.
    #[test]
    fn destruction_budget_audit_killing_a_big_body_cube_by_cube_stays_cheap() {
        let mut cubes = vec![];
        let (nx, ny, nz) = (16, 12, 16);
        for x in 0..nx {
            for y in 0..ny {
                for z in 0..nz {
                    cubes.push(CubeSpec { cell: [x, y, z], group: GROUP_TORSO, hp: 10.0, core: x == 0 && y == 0 && z == 0, head: false });
                }
            }
        }
        let n = cubes.len();
        let mut b = Body::from_spec(&BodySpec { cubes, rig: None, arms: None });
        let t = std::time::Instant::now();
        let mut detached = 0;
        // outside in: the far corner first, the core last, the way a blast eats a body
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by_key(|&i| std::cmp::Reverse(b.cubes[i].cell[0] + b.cubes[i].cell[1] + b.cubes[i].cell[2]));
        for i in order {
            if b.cubes[i].alive {
                detached += b.damage(i, 100.0).detached.len();
            }
        }
        let ms = t.elapsed().as_millis();
        println!("{n} cubes killed one by one in {ms} ms ({detached} reported detached)");
        assert!(b.is_dead());
        assert!(ms < 2000, "{ms} ms for {n} cubes");
    }

    /// The skip in `settle` is exact: on random sparse shapes, a body that only ever floods when the local test says so ends up with exactly the
    /// cubes of one that is flooded in full after every single kill.
    #[test]
    fn the_local_connectivity_skip_never_misses_a_detachment() {
        let mut seed = 12345u64;
        let mut rnd = |m: u64| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) % m
        };
        for _case in 0..60 {
            let mut cubes = vec![CubeSpec { cell: [0, 0, 0], group: GROUP_TORSO, hp: 10.0, core: true, head: false }];
            for x in 0..6 {
                for y in 0..5 {
                    for z in 0..6 {
                        if (x, y, z) != (0, 0, 0) && rnd(100) < 55 {
                            cubes.push(CubeSpec { cell: [x, y, z], group: GROUP_TORSO, hp: 10.0, core: false, head: false });
                        }
                    }
                }
            }
            let spec = BodySpec { cubes, rig: None, arms: None };
            let (mut a, mut b) = (Body::from_spec(&spec), Body::from_spec(&spec));
            // the random shape starts with loose cubes: settle both once, in full, so the bodies begin connected
            a.settle(&mut Damage::default(), None);
            b.settle(&mut Damage::default(), None);
            for _ in 0..40 {
                let i = rnd(a.cubes.len() as u64) as usize;
                if i == a.core_idx.unwrap_or(usize::MAX) || !a.cubes[i].alive {
                    continue;
                }
                a.damage(i, 100.0);
                b.damage(i, 100.0);
                let mut extra = Damage::default();
                b.settle(&mut extra, None);
                assert!(extra.detached.is_empty(), "the full flood found cubes the skip missed: {:?}", extra.detached);
            }
            assert_eq!(a.cubes.iter().map(|c| c.alive).collect::<Vec<_>>(), b.cubes.iter().map(|c| c.alive).collect::<Vec<_>>());
        }
    }

    #[test]
    fn a_bot_left_with_only_its_hip_bridge_falls_and_one_leg_still_holds_it_up() {
        // torso over a three-wide bridge, a leg two cubes long at each end
        let mut cubes = vec![cube([0, 3, 0], GROUP_TORSO, 40.0, true, false)];
        cubes.extend([-1, 0, 1].map(|x| cube([x, 2, 0], GROUP_LEGS, 40.0, false, false)));
        cubes.extend([(-1, 1), (-1, 0), (1, 1), (1, 0)].map(|(x, y)| cube([x, y, 0], GROUP_LEGS, 40.0, false, false)));
        let rig = LegRig { ankle: CUBE * 0.5, knee: CUBE, hip: CUBE * 2.0, pivot_z: 0.0, left_max_x: -1 };
        let mut b = Body::from_spec(&BodySpec { cubes, rig: Some(rig), arms: None });
        let at = |b: &Body, c: Cell| (0..b.cube_count()).find(|&i| b.cube_cell(i).1 == c).unwrap();
        b.damage(at(&b, [-1, 1, 0]), 100.0);
        assert!(!b.is_toppled(), "it hops on the other leg");
        b.damage(at(&b, [1, 1, 0]), 100.0);
        assert!(b.is_toppled() && !b.is_dead() && b.is_attached(GROUP_LEGS, [0, 2, 0]), "both legs gone, the bridge still on");
        assert_eq!(b.drop_height(), CUBE * 2.0, "it lies on its bridge");
    }
}
