//! Who a homing shot goes for (the owner, 2026-12-31: "I'd like to be able to target enemy units to keep track of them ... so I can tell my seekers
//! who to seek"). The player locks one enemy, bot or vehicle; its homing shots go for that one. Without a lock a missile takes the enemy nearest
//! the crosshair as it is fired. Either way it stays with its target until that is gone: it used to take whatever was nearest to itself, anew
//! every tick, so a gunship passing overhead drew missiles up and away from the bot they were fired at.

use super::*;
use crate::command::{BTN_TARGET, BTN_TARGET_BACK, BTN_TARGET_NEAR};
use crate::projectile::Prey;

/// A press this many ticks or more after the last one starts again with the first enemy (nearest the crosshair, or closest); a quicker one steps on to the next.
const STEP_TICKS: u32 = 2 * TICK_HZ;
/// How much a target's distance counts beside its angle off the aim: one at the edge of the missile's reach counts as this many radians off.
const FAR_COUNTS: f32 = 0.3;

/// The player's lock.
#[derive(Default)]
pub(super) struct Targeting {
    pub(super) lock: Option<Prey>,
    /// The one locked before it.
    pub(super) last: Option<Prey>,
    /// The three keys' last state, the key this round of presses is on, the ones already offered in it, and ticks since the last press.
    prev: u32,
    by: u32,
    offered: Vec<Prey>,
    idle: u32,
}

/// The locked enemy, for the marker on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Locked {
    pub prey: Prey,
    /// The middle of it, and how far it reaches from there (metres).
    pub pos: [f32; 3],
    pub size: f32,
    /// What is left of it, 0..1.
    pub left: f32,
    /// A bot's design number; a vehicle's kind is in `vehicle`.
    pub kind: u16,
    pub vehicle: Option<crate::vehicle::VehicleKind>,
    /// Missiles cannot hold a stealthy vehicle, only you can.
    pub missiles: bool,
}

impl World {
    /// Every enemy of `team` that `eye` can see: which, where its middle is, and whether a missile can hold it.
    fn foes_of(&self, eye: &MechState) -> Vec<(Prey, [f32; 3], bool)> {
        let bots = self.mechs.iter().enumerate().filter(|(_, m)| !m.dead && m.team != eye.team && !crate::ai::unseen_by(m, eye));
        let mut out: Vec<_> = bots.map(|(j, m)| (Prey::Bot(j as u16), [m.pos[0], firing::aim_height(m), m.pos[2]], true)).collect();
        out.extend(self.vehicles.iter().filter(|v| v.active() && v.team != eye.team).map(|v| (Prey::Vehicle(v.id), v.pos, !v.stealthy())));
        out
    }

    /// `foes_of`, the ones nearest the line from `from` along `aim` first.
    fn foes_by_aim(&self, eye: &MechState, from: [f32; 3], aim: [f32; 3], reach: f32) -> Vec<(Prey, bool)> {
        let al = (aim[0] * aim[0] + aim[1] * aim[1] + aim[2] * aim[2]).sqrt().max(1e-6);
        let mut v: Vec<(f32, Prey, bool)> = Vec::new();
        for (prey, at, held) in self.foes_of(eye) {
            let d = [at[0] - from[0], at[1] - from[1], at[2] - from[2]];
            let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-6);
            if dist <= reach {
                let cos = ((d[0] * aim[0] + d[1] * aim[1] + d[2] * aim[2]) / (dist * al)).clamp(-1.0, 1.0);
                v.push(((1.0 - cos * cos).max(0.0).sqrt().datan2(cos) + FAR_COUNTS * dist / tune().seek_range.max(1.0), prey, held));
            }
        }
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v.into_iter().map(|(_, p, held)| (p, held)).collect()
    }

    /// The enemy a missile of bot `owner` takes when it looks along `aim` from `from`: the player's lock if there is one, else the nearest to that line.
    pub(super) fn pick_prey(&self, owner: usize, from: [f32; 3], aim: [f32; 3]) -> Option<Prey> {
        if let Some(p) = self.missile_lock(owner) {
            return Some(p);
        }
        let eye = self.mechs.get(owner)?;
        self.foes_by_aim(eye, from, aim, tune().seek_range).into_iter().find(|(_, held)| *held).map(|(p, _)| p)
    }

    /// The player's lock, for its homing shots; none for anyone else, or while it is on something a missile cannot hold.
    pub(super) fn missile_lock(&self, owner: usize) -> Option<Prey> {
        let p = self.targeting.lock.filter(|_| owner == 0)?;
        self.prey_stands(0, p).then_some(p)
    }

    /// Can a missile of bot `owner` still go for `prey`?
    pub(super) fn prey_stands(&self, owner: usize, prey: Prey) -> bool {
        self.mechs.get(owner).is_some_and(|eye| match prey {
            Prey::Bot(j) => self.mechs.get(j as usize).is_some_and(|m| !m.dead && m.team != eye.team && !crate::ai::unseen_by(m, eye)),
            Prey::Vehicle(id) => self.vehicles.iter().any(|v| v.id == id && v.active() && v.team != eye.team && !v.stealthy()),
        })
    }

    /// The enemies of `eye` by their distance from it, the closest first.
    fn foes_by_distance(&self, eye: &MechState) -> Vec<Prey> {
        let from = [eye.pos[0], firing::aim_height(eye), eye.pos[2]];
        let mut v: Vec<(f32, Prey)> =
            self.foes_of(eye).into_iter().map(|(p, at, _)| ((0..3).map(|k| (at[k] - from[k]) * (at[k] - from[k])).sum(), p)).collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v.into_iter().map(|(_, p)| p).collect()
    }

    /// The player's lock, from the buttons held this tick. One key takes the enemy nearest the crosshair and one the closest, and their next
    /// presses step on through the others; the third goes back to the one locked before, or takes the furthest. The lock is lost with the enemy,
    /// when that one hides, and when the player's bot goes down.
    pub(super) fn step_targeting(&mut self, buttons: u32) {
        let held = buttons & (BTN_TARGET | BTN_TARGET_NEAR | BTN_TARGET_BACK);
        let pressed = held & !std::mem::replace(&mut self.targeting.prev, held);
        self.targeting.idle = self.targeting.idle.saturating_add(1);
        let me = self.mechs[0];
        if me.dead {
            (self.targeting.lock, self.targeting.last) = (None, None);
            return;
        }
        if self.targeting.lock.is_some() || self.targeting.last.is_some() {
            let foes = self.foes_of(&me);
            let there = |p: &Prey| foes.iter().any(|(q, ..)| q == p);
            self.targeting.lock = self.targeting.lock.filter(there);
            self.targeting.last = self.targeting.last.filter(there);
        }
        if pressed == 0 {
            return;
        }
        let pick = if pressed & BTN_TARGET_BACK != 0 {
            self.targeting.offered.clear();
            self.targeting.last.or_else(|| self.foes_by_distance(&me).pop())
        } else {
            self.next_target(&me, pressed & BTN_TARGET_NEAR != 0)
        };
        if let Some(p) = pick.filter(|p| self.targeting.lock != Some(*p)) {
            self.targeting.last = self.targeting.lock.or(self.targeting.last).filter(|q| *q != p);
            self.targeting.lock = Some(p);
        }
    }

    /// The next enemy of a round of presses, by distance (`near`) or by the crosshair.
    fn next_target(&mut self, me: &MechState, near: bool) -> Option<Prey> {
        let order: Vec<Prey> = if near {
            self.foes_by_distance(me)
        } else {
            let (sy, cy) = me.aim_yaw.dsin_cos();
            let (sp, cp) = me.aim_pitch.dsin_cos();
            self.foes_by_aim(me, me.eye, [sy * cp, sp, -cy * cp], f32::MAX).into_iter().map(|(p, _)| p).collect()
        };
        let t = &mut self.targeting;
        let by = if near { BTN_TARGET_NEAR } else { BTN_TARGET };
        if t.idle >= STEP_TICKS || t.by != by {
            t.offered.clear();
        }
        (t.idle, t.by) = (0, by);
        if t.offered.is_empty() && t.lock.is_some() && order.first() == t.lock.as_ref() {
            t.offered.extend(t.lock); // the first one is locked already: this press steps on from it
        }
        let next = |t: &Targeting| order.iter().copied().find(|p| !t.offered.contains(p) && Some(*p) != t.lock);
        let pick = next(t).or_else(|| {
            // all of them have been offered: round again
            t.offered.clear();
            next(t)
        });
        t.offered.extend(pick);
        pick
    }

    /// What the locked enemy is doing and what is wrong with it, the most telling first (for the screen).
    pub fn target_doing(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        match self.targeting.lock {
            Some(Prey::Bot(j)) => {
                let j = j as usize;
                let Some(m) = self.mechs.get(j) else { return out };
                let recent = self.tactics.last_fire.get(j).is_some_and(|t| *t > 0 && self.tick.saturating_sub(*t) < TICK_HZ / 2);
                match self.bosses.active.iter().find(|b| b.0 == j).map(|b| b.1.phase) {
                    Some(crate::boss::Phase::Tell(mv, _)) => out.push(match mv {
                        crate::boss::Move::Ring => "WARNING: RING OF FIRE",
                        crate::boss::Move::Charge => "WARNING: ABOUT TO CHARGE",
                        crate::boss::Move::Summon => "WARNING: CALLING HELP",
                    }),
                    Some(crate::boss::Phase::Charging(_)) => out.push("CHARGING"),
                    _ => {}
                }
                use crate::brain::Mode;
                let mode = self.tactics.minds.get(j).map(|x| x.mode).filter(|_| self.tactics.smart);
                let covered = self.tactics.cover.get(j).is_some_and(|c| c.0.is_some());
                out.push(match mode {
                    _ if self.tactics.hold.get(j).is_some_and(|t| *t > 0) => "WAITING TO STRIKE",
                    Some(Mode::Chase) => "HUNTING YOU",
                    Some(Mode::Search) => "SEARCHING FOR YOU",
                    Some(Mode::Patrol) => "PATROLLING",
                    _ if covered => "USING COVER",
                    _ if recent => "FIRING",
                    _ => "ATTACKING",
                });
                let e = self.esys.get(j);
                let s = self.statuses.of.get(j).copied().unwrap_or_default();
                let more = [
                    (m.toppled, "CRAWLING"),
                    (m.jetting, "JUMPING"),
                    (m.stealth > 0.0, "CLOAKED"),
                    (m.smoked, "IN SMOKE"),
                    (e.is_some_and(|e| e.shield > 0.0), "SHIELDED"),
                    (e.is_some_and(|e| e.jam.is_some()), "JAMMING"),
                    (e.is_some_and(|e| e.heal.is_some()), "REPAIRING ALLIES"),
                    (s.paralysed > 0.0, "STUNNED"),
                    (s.frozen > 0.0, "FROZEN"),
                    (s.burning > 0.0, "BURNING"),
                    (s.poisoned > 0.0, "POISONED"),
                    (s.scalded > 0.0, "SCALDED"),
                ];
                out.extend(more.into_iter().filter(|x| x.0).map(|x| x.1));
            }
            Some(Prey::Vehicle(id)) => {
                use crate::vehicle::VehicleKind as V;
                let Some(v) = self.vehicles.iter().find(|v| v.id == id) else { return out };
                out.push(match v.kind {
                    _ if v.burst_left > 0 => "FIRING",
                    V::Helicopter => "CIRCLING",
                    V::Bomber => "ON A BOMBING RUN",
                    V::Tank => "ROLLING IN",
                    V::Carrier => "LAUNCHING AIRCRAFT",
                    _ => "SHELLING THE SHORE",
                });
                if v.stealthy() {
                    out.push("STEALTH");
                }
            }
            None => {}
        }
        out
    }

    /// The enemy the player has locked, for the screen.
    pub fn locked(&self) -> Option<Locked> {
        match self.targeting.lock? {
            prey @ Prey::Bot(j) => self.mechs.get(j as usize).filter(|m| !m.dead).map(|m| Locked {
                prey,
                pos: [m.pos[0], firing::aim_height(m), m.pos[2]],
                size: 16.0 * m.s(),
                left: m.integrity,
                kind: m.kind,
                vehicle: None,
                missiles: true,
            }),
            prey @ Prey::Vehicle(id) => self.vehicles.iter().find(|v| v.id == id && v.active()).map(|v| Locked {
                prey,
                pos: v.pos,
                size: v.kind.stats().radius,
                left: (v.hp / v.max_hp.max(1e-3)).clamp(0.0, 1.0),
                kind: 0,
                vehicle: Some(v.kind),
                missiles: !v.stealthy(),
            }),
        }
    }
}
