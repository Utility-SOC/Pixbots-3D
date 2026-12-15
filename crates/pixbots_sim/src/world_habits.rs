//! The sim's side of the AI learning the player (`docs/archive/EXEC_PLAN.md` L1): plain counters of how the player fights, added up each tick into the
//! wave's telemetry (never hashed, never read back by the sim), for the director's `PlayerProfile` to learn from between waves. Everything is
//! measured from what the bot actually did (its motion against the nearest enemy), so it works the same for every control scheme and for the
//! autopilot.

use super::*;
use pixbots_director::profile::RANGE_BANDS;

/// Metres a second sideways (or backwards) that count as strafing (or backing off).
const MOVING: f32 = 5.0;
/// Ticks of a wave's opening: the first five seconds.
const OPENING_TICKS: u32 = 300;

impl World {
    pub(super) fn record_habits(&mut self) {
        if self.director.phase != Phase::Fighting || self.match_mode || self.mechs.is_empty() {
            return;
        }
        let me = self.mechs[0];
        if me.dead {
            return;
        }
        // how deep the wave cut: the director's measure of whether a counter worked
        self.tel.worst = self.tel.worst.max(1.0 - me.integrity);
        let mut best: Option<(f32, [f32; 2])> = None;
        for m in self.mechs.iter().skip(1).filter(|m| m.team != me.team && !m.dead && m.kind != SWARM_KIND) {
            let (dx, dz) = (m.pos[0] - me.pos[0], m.pos[2] - me.pos[2]);
            let d = dx.dhypot(dz);
            if best.map_or(true, |b| d < b.0) {
                best = Some((d, [dx / d.max(0.01), dz / d.max(0.01)]));
            }
        }
        let Some((dist, to)) = best else { return };
        let firing = self.fire.first().is_some_and(|f| f.trigger || f.alpha) || self.fire_held.first().copied().unwrap_or(false);
        // the opening is timed from the wave's first tick of fighting
        if self.habit_wave != self.director.wave {
            self.habit_wave = self.director.wave;
            self.habit_from = self.tick;
            self.habit_open = dist;
        }
        let since = self.tick.saturating_sub(self.habit_from);
        let h = &mut self.tel.habits;
        if firing {
            h.range[RANGE_BANDS.iter().position(|b| dist < *b).unwrap_or(RANGE_BANDS.len())] += 1;
        }
        // motion against the enemy: along the line to it (closing or backing off) and across it (strafing; left is to the left of facing it)
        let along = me.vel[0] * to[0] + me.vel[1] * to[1];
        let across = me.vel[0] * -to[1] + me.vel[1] * to[0];
        if dist < 300.0 {
            if across < -MOVING {
                h.strafe[0] += 1;
            } else if across > MOVING {
                h.strafe[1] += 1;
            } else {
                h.still += 1;
            }
        }
        let backing = along < -MOVING && dist < 150.0;
        if backing && !self.habit_backing {
            h.retreat_hp += me.integrity;
            h.retreats += 1;
        }
        self.habit_backing = backing;
        if since == OPENING_TICKS {
            h.opening = self.habit_open - dist;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_player_strafing_while_shooting_far_away_is_counted() {
        let mut w = World::new(3, 2);
        // the second bot is the enemy, 250 m to the north
        w.mechs[1].team = 1;
        w.mechs[1].pos = [0.0, 0.0, -250.0];
        w.director.phase = Phase::Fighting;
        w.tel_start = w.tick;
        for _ in 0..120 {
            w.mechs[0].vel = [-20.0, 0.0]; // sliding left while facing the enemy to the north (-z)
            w.fire[0].trigger = true;
            w.record_habits();
            w.tick += 1;
        }
        let h = &w.tel.habits;
        assert!(h.range[3] >= 100, "shooting from 250 m: {:?}", h.range);
        assert!(h.strafe[0] >= 100 && h.strafe[1] == 0, "strafing left: {:?}", h.strafe);
    }
}
