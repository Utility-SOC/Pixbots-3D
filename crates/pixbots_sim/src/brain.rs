//! Enemy perception and memory (the smart AI, phase 1): an enemy sees only what it has a clear line to, hears gunfire nearby, remembers where it last saw
//! its target for a few seconds, chases that spot, searches round it, and then patrols, so ducking behind terrain makes the enemy deal with uncertainty.
//! Pure functions over plain data; the world owns the state and calls these once per tick. Off unless the world's `ai_smart` is set (benches and tests).

use crate::projectile::{env_hit, Pillar};
use crate::world::MechState;
use pixbots_dmath::Det as _;

/// How far an enemy sees along a clear line (metres): the whole table.
pub const SIGHT_RANGE: f32 = 1200.0;
/// Ticks an enemy goes on straight to the last place it saw its target before it starts searching.
pub const MEMORY_TICKS: u32 = 300;
/// Ticks it searches round that place before giving up and patrolling.
pub const SEARCH_TICKS: u32 = 720;
/// Gunfire is heard this far (metres) for this many ticks after the shot.
pub const HEARD_RANGE: f32 = 260.0;
pub const HEARD_TICKS: u32 = 90;
/// What a squad-mate tells the rest takes this long to arrive (ticks).
pub const RADIO_DELAY: u32 = 20;
/// Ticks between search waypoints, and how close counts as arrived.
pub const WAYPOINT_TICKS: u32 = 200;
pub const ARRIVED: f32 = 22.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Mode {
    /// Nothing known yet.
    #[default]
    Patrol,
    /// The target is in view: the ordinary fight.
    Fight,
    /// Going to where the target was last seen or heard.
    Chase,
    /// There, and it is gone: look round.
    Search,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Mind {
    pub mode: Mode,
    /// The enemy it is fighting (while in `Fight`) and where it last saw or heard one.
    pub target: Option<usize>,
    pub last_seen: Option<[f32; 2]>,
    /// Ticks since it last saw or heard a target.
    pub age: u32,
    /// Ticks spent searching, the search waypoint and ticks since it was set.
    pub searched: u32,
    pub waypoint: Option<[f32; 2]>,
    pub wp_age: u32,
    /// Waypoints taken this search (the spiral's index).
    pub wp_count: u32,
}

/// Whether `me` has a clear line of sight to `o` (and `o` is not hidden by a cloak at that range).
pub fn can_see(me: &MechState, o: &MechState, solid: &[Pillar]) -> bool {
    let d = (o.pos[0] - me.pos[0]).dhypot(o.pos[2] - me.pos[2]);
    if d > SIGHT_RANGE || (crate::ai::hidden(o) && d > crate::ai::detect_range(o)) {
        return false;
    }
    // a standing bot's chest; a fallen one's torso where it lies, never under the table (a small bot falls further than its chest was high, and
    // was then invisible to enemies standing beside it: the wave never ended)
    let eye = |m: &MechState| {
        let up = if m.drop > 0.0 { (m.aim_y * m.s() - m.drop).max(1.0) } else { 12.0 * m.s() };
        [m.pos[0], m.pos[1] + up, m.pos[2]]
    };
    env_hit(eye(me), eye(o), solid).is_none()
}

/// The nearest enemy of `me` that it sees, or hears firing close by (`last_fire[j]` is the tick bot j last fired). The bool is true when seen.
pub fn notice(mechs: &[MechState], me: usize, solid: &[Pillar], last_fire: &[u32], tick: u32) -> Option<(usize, bool)> {
    let m = mechs[me];
    let mut best: Option<(f32, usize, bool)> = None;
    for (j, o) in mechs.iter().enumerate() {
        if j == me || o.dead || o.team == m.team {
            continue;
        }
        let d = (o.pos[0] - m.pos[0]).dhypot(o.pos[2] - m.pos[2]);
        let seen = can_see(&m, o, solid);
        let heard = !seen && d <= HEARD_RANGE && last_fire.get(j).is_some_and(|t| *t > 0 && tick.saturating_sub(*t) <= HEARD_TICKS);
        if (seen || heard) && best.is_none_or(|b| d < b.0) {
            best = Some((d, j, seen));
        }
    }
    best.map(|b| (b.1, b.2))
}

impl Mind {
    /// A mind that starts out knowing roughly where the enemy is (the wave's briefing), so a fresh wave heads for it.
    pub fn briefed(at: [f32; 2]) -> Mind {
        Mind { mode: Mode::Chase, last_seen: Some(at), ..Default::default() }
    }

    /// One tick. `noticed` is what `notice` found. `at` is where this bot is, `pick` draws a patrol point.
    pub fn update(&mut self, at: [f32; 2], noticed: Option<(usize, bool, [f32; 2])>, mut pick: impl FnMut() -> [f32; 2]) {
        if let Some((j, seen, pos)) = noticed {
            self.last_seen = Some(pos);
            self.age = 0;
            self.searched = 0;
            self.waypoint = None;
            self.wp_count = 0;
            if seen {
                self.mode = Mode::Fight;
                self.target = Some(j);
            } else if self.mode != Mode::Fight {
                self.mode = Mode::Chase; // heard it: go and look
            } else {
                self.mode = Mode::Chase;
                self.target = None;
            }
            return;
        }
        self.target = None;
        self.age = self.age.saturating_add(1);
        match self.last_seen {
            None => {
                self.mode = Mode::Patrol;
            }
            Some(ls) => {
                let d = (ls[0] - at[0]).dhypot(ls[1] - at[1]);
                if self.searched == 0 && self.age < MEMORY_TICKS && d > ARRIVED {
                    self.mode = Mode::Chase;
                } else if self.searched < SEARCH_TICKS {
                    self.mode = Mode::Search;
                    self.searched += 1;
                } else {
                    // gave up: forget it and patrol
                    self.last_seen = None;
                    self.mode = Mode::Patrol;
                    self.waypoint = None;
                }
            }
        }
        // a waypoint to walk to: the search spiral round the last place, or a patrol point
        if matches!(self.mode, Mode::Search | Mode::Patrol) {
            self.wp_age += 1;
            let arrived = self.waypoint.is_some_and(|w| (w[0] - at[0]).dhypot(w[1] - at[1]) < ARRIVED);
            if self.waypoint.is_none() || arrived || self.wp_age > WAYPOINT_TICKS {
                self.wp_age = 0;
                self.waypoint = Some(match (self.mode, self.last_seen) {
                    (Mode::Search, Some(c)) => {
                        let k = self.wp_count as f32;
                        self.wp_count += 1;
                        let (r, a) = (35.0 + 22.0 * k, k * 2.4);
                        [c[0] + r * a.dcos(), c[1] + r * a.dsin()]
                    }
                    _ => pick(),
                });
            }
        }
    }

    /// Where it is walking to, if not fighting.
    pub fn goal(&self) -> Option<[f32; 2]> {
        match self.mode {
            Mode::Fight => None,
            Mode::Chase => self.last_seen,
            Mode::Search | Mode::Patrol => self.waypoint,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projectile::Pillar;

    fn mech(x: f32, z: f32, team: u8) -> MechState {
        MechState { pos: [x, 0.0, z], team, integrity: 1.0, ..Default::default() }
    }

    fn wall() -> Vec<Pillar> {
        vec![Pillar { center: [0.0, 40.0, -50.0], half: [40.0, 40.0, 5.0] }]
    }

    #[test]
    fn a_wall_between_two_bots_hides_them_from_each_other_but_gunfire_is_heard() {
        let ms = [mech(0.0, 0.0, 1), mech(0.0, -100.0, 0)];
        assert_eq!(notice(&ms, 0, &[], &[0, 0], 100), Some((1, true)), "open ground: seen");
        assert_eq!(notice(&ms, 0, &wall(), &[0, 0], 100), None, "behind the wall: unseen");
        assert_eq!(notice(&ms, 0, &wall(), &[0, 50], 100), Some((1, false)), "but it fired a second ago: heard");
        assert_eq!(notice(&ms, 0, &wall(), &[0, 50], 400), None, "and the sound fades");
        let far = [mech(0.0, 0.0, 1), mech(0.0, -400.0, 0)];
        assert_eq!(notice(&far, 0, &wall(), &[0, 399], 400), None, "too far to hear");
    }

    #[test]
    fn a_cloaked_bot_is_not_seen_beyond_the_close_range() {
        let mut c = mech(0.0, -100.0, 0);
        c.stealth = 1.0;
        assert_eq!(notice(&[mech(0.0, 0.0, 1), c], 0, &[], &[0, 0], 0), None);
    }

    #[test]
    fn it_chases_the_last_place_then_searches_then_gives_up_and_patrols() {
        let mut mind = Mind::default();
        let mut at = [0.0, 0.0];
        mind.update(at, Some((1, true, [0.0, -200.0])), || [999.0, 999.0]);
        assert_eq!((mind.mode, mind.target), (Mode::Fight, Some(1)));
        // lost: chases the last place
        mind.update(at, None, || [999.0, 999.0]);
        assert_eq!(mind.mode, Mode::Chase);
        assert_eq!(mind.goal(), Some([0.0, -200.0]));
        // arrived: searches, with waypoints spiralling out of the spot
        at = [0.0, -200.0];
        mind.update(at, None, || [999.0, 999.0]);
        assert_eq!(mind.mode, Mode::Search);
        let w1 = mind.goal().unwrap();
        assert!((w1[0] - 0.0).dhypot(w1[1] + 200.0) < 60.0, "the first waypoint is near the spot: {w1:?}");
        for _ in 0..SEARCH_TICKS + 5 {
            mind.update(at, None, || [500.0, 500.0]);
        }
        assert_eq!(mind.mode, Mode::Patrol, "it gave up");
        assert_eq!(mind.last_seen, None);
        assert_eq!(mind.goal(), Some([500.0, 500.0]));
        // and seeing the target again is a fight at once
        mind.update(at, Some((1, true, [10.0, 10.0])), || [0.0, 0.0]);
        assert_eq!(mind.mode, Mode::Fight);
    }

    #[test]
    fn a_fresh_wave_heads_for_the_briefed_spot() {
        let mut m = Mind::briefed([100.0, 100.0]);
        m.update([0.0, 0.0], None, || [0.0, 0.0]);
        assert_eq!((m.mode, m.goal()), (Mode::Chase, Some([100.0, 100.0])));
    }

    #[test]
    fn a_fallen_bot_is_still_seen() {
        // a small bot whose legs are gone: its body lies on the table, lower than its standing chest was high
        let me = MechState { scale: 0.43, ..Default::default() };
        let fallen = MechState { pos: [0.0, 0.0, -10.0], scale: 0.43, toppled: true, drop: 6.0, aim_y: 23.0, ..Default::default() };
        assert!(can_see(&me, &fallen, &[]), "an enemy 10 m away in the open");
        assert!(can_see(&fallen, &me, &[]), "and it still sees");
        let bare = MechState { aim_y: 0.0, ..fallen };
        assert!(can_see(&me, &bare, &[]), "however little is left");
    }
}
