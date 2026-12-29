//! Enemy controller (v0): deterministic, runs inside the sim, and emits ordinary `PlayerCommand`s, so enemies obey exactly the same
//! physics, weight and weapon rules as the player. Behaviour: face the nearest enemy-team bot, close to a preferred range or back off
//! from it, strafe, aim with a little noise, and fire in bursts when roughly aligned and in range.

use crate::command::{PlayerCommand, BTN_FIRE_1};
use crate::projectile::MAX_WEAPON_RANGE;
use crate::world::MechState;
use pixbots_dmath::Det as _;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AiParams {
    /// Distance (m) the bot tries to hold from its target.
    pub preferred_range: f32,
    /// 0..1 strafing strength while holding range.
    pub strafe: f32,
    /// Aim error (radians) applied per aim-refresh; bigger = worse shot.
    pub aim_noise: f32,
    /// Fire in bursts: this many ticks on, then this many off.
    pub burst_on: u32,
    pub burst_off: u32,
    /// Learned from the player (the director's lessons, `pixbots_director::profile`; 0 = not learned, the old behaviour exactly):
    /// how far to lead a moving target (0 aims at it, 1 aims where it will be when the shot arrives), and the target's body share below
    /// which the bot pushes in to half its range (it has seen the player back off when hurt).
    pub lead: f32,
    pub chase_below: f32,
    /// 0..1: strafe the way the target is sliding (seen from this bot), so a strafing player stays in its sights instead of walking out of
    /// them (0 keeps the old back-and-forth weave).
    pub mirror: f32,
    /// Focus fire (metres, 0 off): when the target is this close to one of this bot's teammates, it stops pausing between bursts and pushes in
    /// to two thirds of its range: the player who closes on one bot is met by all of them.
    pub focus: f32,
    /// Change strafing side at irregular moments instead of on a steady beat (the game; the user, 2026-11-29: the early bots were
    /// "predictable AND very successfully evasive"). False keeps the old beat exactly (the benches).
    pub irregular: bool,
    /// 0..1 chance this bot is wary of hazards at spawn (P2.5): wary bots route around vents, slicks, shells and hazard terrain.
    pub wariness: f32,
}

impl Default for AiParams {
    fn default() -> Self {
        AiParams {
            preferred_range: 120.0,
            strafe: 0.5,
            aim_noise: 0.03,
            burst_on: 40,
            burst_off: 50,
            lead: 0.0,
            chase_below: 0.0,
            mirror: 0.0,
            focus: 0.0,
            irregular: false,
            wariness: 0.5,
        }
    }
}

#[cfg(test)]
pub(crate) fn irregular_side_for_test(tick: u32, me: usize) -> f32 {
    irregular_side(tick, me, 45)
}

/// A side (+1 or -1) for this bot that changes at irregular moments: every `block` ticks it is drawn afresh, so it sometimes holds and
/// sometimes switches, and no two bots keep time.
fn irregular_side(tick: u32, me: usize, block: u32) -> f32 {
    let b = (tick + me as u32 * 97) / block.max(1);
    let mut h = (b as u64 ^ (me as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 31;
    if h & 1 == 0 {
        1.0
    } else {
        -1.0
    }
}

fn wrap(mut a: f32) -> f32 {
    while a > std::f32::consts::PI {
        a -= std::f32::consts::TAU;
    }
    while a < -std::f32::consts::PI {
        a += std::f32::consts::TAU;
    }
    a
}

/// A cloaked bot is only noticed this close (metres).
pub const CLOAK_DETECT: f32 = 30.0;

/// How close a foe must come to notice a cloaked bot: its own (a well-powered cloak hides closer in), else the standard.
pub fn detect_range(m: &MechState) -> f32 {
    let cloak = if m.detect > 0.0 { m.detect } else { CLOAK_DETECT };
    match (m.stealth > 0.0, m.smoked) {
        (true, true) => cloak.min(crate::smoke::SMOKE_DETECT),
        (false, true) => crate::smoke::SMOKE_DETECT,
        _ => cloak,
    }
}

/// Hidden from foes further than `detect_range`: cloaked, or inside smoke.
pub fn hidden(m: &MechState) -> bool {
    m.stealth > 0.0 || m.smoked
}

/// Whether `m` is hidden from `eye`: cloaked or smoked, and further off than `eye` could notice it.
pub fn unseen_by(m: &MechState, eye: &MechState) -> bool {
    hidden(m) && (m.pos[0] - eye.pos[0]).powi(2) + (m.pos[2] - eye.pos[2]).powi(2) > detect_range(m).powi(2)
}

/// Index of the nearest living bot on another team, if any. A cloaked bot (`stealth` > 0) is ignored beyond `CLOAK_DETECT`.
pub fn nearest_enemy(mechs: &[MechState], me: usize) -> Option<usize> {
    let m = mechs[me];
    let mut best: Option<(f32, usize)> = None;
    for (j, o) in mechs.iter().enumerate() {
        if j == me || o.dead || o.team == m.team {
            continue;
        }
        let d2 = (o.pos[0] - m.pos[0]).powi(2) + (o.pos[2] - m.pos[2]).powi(2);
        if hidden(o) && d2 > detect_range(o).powi(2) {
            continue;
        }
        if best.is_none_or(|b| d2 < b.0) {
            best = Some((d2, j));
        }
    }
    best.map(|b| b.1)
}

/// Index of the nearest living bot on another team, however well hidden (a fresh wave's briefing).
pub fn nearest_enemy_any(mechs: &[MechState], me: usize) -> Option<usize> {
    let m = mechs[me];
    mechs
        .iter()
        .enumerate()
        .filter(|(j, o)| *j != me && !o.dead && o.team != m.team)
        .min_by(|a, b| {
            let d = |o: &MechState| (o.pos[0] - m.pos[0]).powi(2) + (o.pos[2] - m.pos[2]).powi(2);
            d(a.1).partial_cmp(&d(b.1)).unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|(j, _)| j)
}

/// One tick of the enemy controller for bot `me`. `noise` is the current aim error (yaw, pitch) in radians, refreshed by the caller.
/// `nav` is a unit world direction (x, z) from the flow field when the straight line to the target is blocked: the legs then turn toward
/// it instead of the target (the torso still aims at the target).
pub fn command_for(mechs: &[MechState], me: usize, params: &AiParams, tick: u32, noise: (f32, f32), seq: u32, nav: Option<[f32; 2]>) -> PlayerCommand {
    command_for_floor(mechs, me, params, tick, noise, seq, nav, 0.0)
}

/// `command_for` with a retreat floor (see `command_vs_floor`).
pub fn command_for_floor(
    mechs: &[MechState],
    me: usize,
    params: &AiParams,
    tick: u32,
    noise: (f32, f32),
    seq: u32,
    nav: Option<[f32; 2]>,
    floor: f32,
) -> PlayerCommand {
    let Some(ti) = nearest_enemy(mechs, me) else { return PlayerCommand { player: me as u8, seq, ..Default::default() } };
    command_vs_floor(mechs, me, ti, params, tick, noise, seq, nav, floor)
}

/// Walk to a point without fighting (chasing a last-known position, searching, patrolling): legs toward the goal (or the flow field's step when the way is
/// blocked), the torso swings with them, no shooting. `hurry` is the throttle (0..127).
pub fn command_walk(mechs: &[MechState], me: usize, goal: [f32; 2], hurry: i8, seq: u32, nav: Option<[f32; 2]>) -> PlayerCommand {
    let mut cmd = PlayerCommand { player: me as u8, seq, ..Default::default() };
    let m = mechs[me];
    let (dx, dz) = (goal[0] - m.pos[0], goal[1] - m.pos[2]);
    let bearing = dx.datan2(-dz);
    let walk = nav.map_or(bearing, |d| d[0].datan2(-d[1]));
    cmd.leg_turn = ((wrap(walk - m.leg_yaw) * 3.0).clamp(-1.0, 1.0) * 127.0) as i8;
    // only press on once the legs roughly point the way
    cmd.throttle = if wrap(walk - m.leg_yaw).abs() < 0.9 { hurry } else { 0 };
    // the torso looks where it is going
    cmd.torso_turn = (wrap(walk - m.aim_yaw) * 1000.0).clamp(-50.0, 50.0) as i16;
    cmd.torso_pitch = ((0.0 - m.aim_pitch) * 1000.0).clamp(-40.0, 40.0) as i16;
    cmd
}

/// The fight against bot `ti` (see `command_for`).
pub fn command_vs(
    mechs: &[MechState],
    me: usize,
    ti: usize,
    params: &AiParams,
    tick: u32,
    noise: (f32, f32),
    seq: u32,
    nav: Option<[f32; 2]>,
) -> PlayerCommand {
    command_vs_floor(mechs, me, ti, params, tick, noise, seq, nav, 0.0)
}

/// The fight with a **retreat floor** (P1.7: the KPI bench found a wave-1 ranger kiting the player round the whole table for ever): a bot only backs away while
/// the target is farther than `floor` times its preferred range; closer than that it stands and fights (0 keeps the old, endless retreat).
pub fn command_vs_floor(
    mechs: &[MechState],
    me: usize,
    ti: usize,
    params: &AiParams,
    tick: u32,
    noise: (f32, f32),
    seq: u32,
    nav: Option<[f32; 2]>,
    floor: f32,
) -> PlayerCommand {
    let mut cmd = PlayerCommand { player: me as u8, seq, ..Default::default() };
    let (m, t) = (mechs[me], mechs[ti]);
    let (dx, dz) = (t.pos[0] - m.pos[0], t.pos[2] - m.pos[2]);
    let dist = (dx * dx + dz * dz).sqrt().max(0.01);
    let bearing = dx.datan2(-dz); // yaw convention: forward is (sin yaw, -cos yaw)

    // Legs turn toward the target; throttle holds the preferred range; strafe while holding it.
    let walk_bearing = nav.map_or(bearing, |d| d[0].datan2(-d[1]));
    cmd.leg_turn = ((wrap(walk_bearing - m.leg_yaw) * 3.0).clamp(-1.0, 1.0) * 127.0) as i8;
    let band = 15.0;
    // a learned lesson: the player backs off when hurt, so a hurt target is chased in close
    let mut range = if params.chase_below > 0.0 && t.integrity < params.chase_below { params.preferred_range * 0.5 } else { params.preferred_range };
    // a learned lesson: the target is brawling one of us, so everyone else piles in
    let focused = params.focus > 0.0
        && mechs.iter().enumerate().any(|(j, o)| {
            j != me && j != ti && !o.dead && o.team == m.team && ((o.pos[0] - t.pos[0]).powi(2) + (o.pos[2] - t.pos[2]).powi(2)).sqrt() < params.focus
        });
    if focused {
        range = range.min(params.preferred_range * 0.67);
    }
    let params = &AiParams { preferred_range: range, ..*params };
    cmd.throttle = if dist > params.preferred_range + band {
        127
    } else if dist < params.preferred_range - band && dist >= params.preferred_range * floor {
        -100
    } else {
        0
    };
    // no line of sight (the world gave us a route round a piece): advance along it instead of holding range behind cover
    if nav.is_some() && dist > 40.0 {
        cmd.throttle = 127;
    }
    let phase = (tick / (70 + (me as u32 * 37) % 60)) % 2;
    let side = if params.irregular {
        irregular_side(tick, me, 45)
    } else if phase == 0 {
        1.0
    } else {
        -1.0
    };
    // the target's sideways speed as this bot sees it (positive: sliding to this bot's right)
    let across = t.vel[0] * bearing.dcos() + t.vel[1] * bearing.dsin();
    if params.mirror > 0.0 && across.abs() > 3.0 {
        // a learned lesson: slide with the target so the angle between us barely changes
        let s = across.signum() * (params.strafe.max(0.5) * params.mirror).min(1.0);
        cmd.strafe = (s * 127.0) as i8;
    } else if cmd.throttle == 0 && (dist - params.preferred_range).abs() < 60.0 {
        cmd.strafe = (side * params.strafe * 127.0) as i8;
    } else {
        // while closing in or backing off, weave a little: it dodges fire and slides a bot off a pillar it is pushing against
        // (a slow weave, a few seconds each way: long enough to carry a bot clear of a pillar's width)
        let slow = ((tick + me as u32 * 53) / 300) % 2;
        let way = if params.irregular {
            irregular_side(tick, me + 7, 120)
        } else if slow == 0 {
            1.0
        } else {
            -1.0
        };
        cmd.strafe = (way * params.strafe * 0.7 * 127.0) as i8;
    }

    // Aim at the target's centre (with noise) using the aim-point controls: deltas toward the wanted yaw / pitch.
    // heights scale with the bot (a 0.43-scale bot's chest is 5 m up, not 12): aim from its real chest at the target's real middle
    // (its aim rays start at this height even when it has fallen, see `MechState::eye`: taking the fall off sent every shot over the target's head)
    let chest_y = m.pos[1] + 12.0 * m.s();
    // a learned lesson: lead a strafing player (aim where it will be when the shot arrives)
    let aim_bearing = if params.lead > 0.0 {
        let tt = dist / crate::projectile::SHOT_SPEED * params.lead;
        (t.pos[0] + t.vel[0] * tt - m.pos[0]).datan2(-(t.pos[2] + t.vel[1] * tt - m.pos[2]))
    } else {
        bearing
    };
    let want_yaw = aim_bearing + noise.0;
    let mid = if t.aim_y > 0.0 { t.aim_y } else { 10.0 };
    let want_pitch = ((t.pos[1] + mid * t.s() - t.drop - chest_y).datan2(dist) + noise.1).clamp(-0.45, 0.70);
    cmd.torso_turn = (wrap(want_yaw - m.aim_yaw) * 1000.0).clamp(-50.0, 50.0) as i16;
    cmd.torso_pitch = ((want_pitch - m.aim_pitch) * 1000.0).clamp(-40.0, 40.0) as i16;

    // Fire in bursts when the torso roughly faces the target and it is within range.
    let aligned = wrap(aim_bearing - m.torso_yaw).abs() < 0.10;
    let cycle = (params.burst_on + params.burst_off).max(1);
    let burst = focused || (tick + me as u32 * 17) % cycle < params.burst_on;
    if aligned && burst && dist < MAX_WEAPON_RANGE * 0.85 {
        cmd.buttons |= BTN_FIRE_1;
    }
    cmd
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mech(x: f32, z: f32, team: u8) -> MechState {
        MechState { pos: [x, 0.0, z], team, integrity: 1.0, aim_range: 150.0, ..Default::default() }
    }

    #[test]
    fn picks_the_nearest_living_enemy_and_ignores_teammates_and_the_dead() {
        let mut dead = mech(0.0, -10.0, 0);
        dead.dead = true;
        let ms = [mech(0.0, 0.0, 1), mech(5.0, 0.0, 1), dead, mech(100.0, 0.0, 0), mech(50.0, 0.0, 0)];
        assert_eq!(nearest_enemy(&ms, 0), Some(4));
        assert_eq!(nearest_enemy(&[mech(0.0, 0.0, 1), mech(1.0, 0.0, 1)], 0), None);
    }

    #[test]
    fn with_a_retreat_floor_a_bot_stops_backing_away_once_the_target_is_close() {
        let p = AiParams { preferred_range: 200.0, ..Default::default() };
        let near = |floor: f32| command_for_floor(&[mech(0.0, 0.0, 1), mech(0.0, -60.0, 0)], 0, &p, 0, (0.0, 0.0), 1, None, floor);
        assert!(near(0.0).throttle < 0, "the old rule: it backs away at any distance inside its range");
        assert!(near(0.5).throttle == 0, "with a floor of half its range it stands at 60 m and fights");
        let mid = command_for_floor(&[mech(0.0, 0.0, 1), mech(0.0, -150.0, 0)], 0, &p, 0, (0.0, 0.0), 1, None, 0.5);
        assert!(mid.throttle < 0, "but still backs away from 150 m");
    }

    #[test]
    fn a_cloaked_bot_is_only_noticed_up_close() {
        let mut far = mech(0.0, 100.0, 1);
        far.stealth = 1.0;
        assert_eq!(nearest_enemy(&[mech(0.0, 0.0, 0), far], 0), None, "hidden at 100 m");
        let mut near = mech(0.0, 20.0, 1);
        near.stealth = 1.0;
        assert_eq!(nearest_enemy(&[mech(0.0, 0.0, 0), near], 0), Some(1), "seen at 20 m");
    }

    #[test]
    fn learned_lessons_lead_a_strafing_target_and_chase_a_hurt_one() {
        let me = mech(0.0, 0.0, 1);
        let mut target = mech(0.0, -200.0, 0);
        target.vel = [20.0, 0.0]; // strafing to the right (+x)
        let plain = AiParams::default();
        let a = command_for(&[me, target], 0, &plain, 0, (0.0, 0.0), 1, None);
        let led = command_for(&[me, target], 0, &AiParams { lead: 1.0, ..plain }, 0, (0.0, 0.0), 1, None);
        assert!(led.torso_turn > a.torso_turn, "it turns further toward where the target is going: {} vs {}", led.torso_turn, a.torso_turn);
        // a hurt target at 110 m: the plain bot holds (its range is 120), the one that learned to chase closes in
        let mut hurt = mech(0.0, -110.0, 0);
        hurt.integrity = 0.3;
        assert_eq!(command_for(&[me, hurt], 0, &plain, 0, (0.0, 0.0), 1, None).throttle, 0);
        assert!(command_for(&[me, hurt], 0, &AiParams { chase_below: 0.4, ..plain }, 0, (0.0, 0.0), 1, None).throttle > 0);
    }

    #[test]
    fn a_bot_that_learned_to_mirror_slides_the_way_the_target_slides() {
        let me = mech(0.0, 0.0, 1); // the target is straight ahead (-z): this bot's right is +x
        for (vx, sign) in [(20.0f32, 1i32), (-20.0, -1)] {
            let mut t = mech(0.0, -120.0, 0);
            t.vel = [vx, 0.0];
            let c = command_for(&[me, t], 0, &AiParams { mirror: 1.0, ..AiParams::default() }, 0, (0.0, 0.0), 1, None);
            assert_eq!((c.strafe as i32).signum(), sign, "target sliding {vx}: strafe {}", c.strafe);
            for tick in [0u32, 200, 400] {
                let c = command_for(&[me, t], 0, &AiParams { mirror: 1.0, ..AiParams::default() }, tick, (0.0, 0.0), 1, None);
                assert_eq!((c.strafe as i32).signum(), sign, "it keeps sliding with it at tick {tick}");
            }
        }
    }

    #[test]
    fn focus_fire_piles_in_when_the_target_is_on_a_teammate() {
        let p = AiParams { focus: 70.0, ..AiParams::default() };
        let me = mech(0.0, 0.0, 1);
        let target = mech(0.0, -120.0, 0);
        let mate = mech(10.0, -150.0, 1); // 31 m from the target
        let far_mate = mech(300.0, 0.0, 1);
        // a pause tick of the burst cycle for bot 0 (cycle 90, on for 40)
        let tick = 60;
        let alone = command_for(&[me, target, far_mate], 0, &p, tick, (0.0, 0.0), 1, None);
        assert_eq!(alone.throttle, 0, "no teammate near the target: it holds its range");
        assert_eq!(alone.buttons & BTN_FIRE_1, 0, "and pauses between bursts");
        let piled = command_for(&[me, target, mate], 0, &p, tick, (0.0, 0.0), 1, None);
        assert!(piled.throttle > 0, "a teammate is brawling the target: it pushes in");
        assert_ne!(piled.buttons & BTN_FIRE_1, 0, "and fires without a pause");
    }

    #[test]
    fn closes_in_when_far_backs_off_when_close_and_holds_in_between() {
        let p = AiParams::default();
        let far = command_for(&[mech(0.0, 0.0, 1), mech(0.0, -400.0, 0)], 0, &p, 0, (0.0, 0.0), 1, None);
        let near = command_for(&[mech(0.0, 0.0, 1), mech(0.0, -30.0, 0)], 0, &p, 0, (0.0, 0.0), 1, None);
        let mid = command_for(&[mech(0.0, 0.0, 1), mech(0.0, -120.0, 0)], 0, &p, 0, (0.0, 0.0), 1, None);
        assert!(far.throttle > 0 && near.throttle < 0 && mid.throttle == 0);
    }

    #[test]
    fn with_no_line_of_sight_it_advances_even_inside_its_holding_range() {
        let p = AiParams::default();
        let hold = command_for(&[mech(0.0, 0.0, 1), mech(0.0, -120.0, 0)], 0, &p, 0, (0.0, 0.0), 1, None);
        assert_eq!(hold.throttle, 0, "with a clear view it holds range");
        let blocked = command_for(&[mech(0.0, 0.0, 1), mech(0.0, -120.0, 0)], 0, &p, 0, (0.0, 0.0), 1, Some([1.0, 0.0]));
        assert!(blocked.throttle > 0, "behind cover it moves round it");
    }

    #[test]
    fn fires_only_when_aligned_and_in_range() {
        let p = AiParams { burst_on: 100, burst_off: 0, ..Default::default() };
        let mut facing = mech(0.0, 0.0, 1); // yaw 0 faces -z
        facing.torso_yaw = 0.0;
        let target = mech(0.0, -100.0, 0);
        assert!(command_for(&[facing, target], 0, &p, 0, (0.0, 0.0), 1, None).buttons & BTN_FIRE_1 != 0);
        facing.torso_yaw = 2.0; // turned away
        assert!(command_for(&[facing, target], 0, &p, 0, (0.0, 0.0), 1, None).buttons & BTN_FIRE_1 == 0);
        facing.torso_yaw = 0.0;
        assert!(command_for(&[facing, mech(0.0, -5000.0, 0)], 0, &p, 0, (0.0, 0.0), 1, None).buttons & BTN_FIRE_1 == 0, "out of range");
    }

    #[test]
    fn a_fallen_bot_aims_at_its_target_and_not_over_its_head() {
        let mut me = mech(0.0, 0.0, 1);
        (me.scale, me.drop, me.toppled) = (0.43, 6.0, true);
        let mut foe = mech(0.0, -40.0, 0);
        (foe.scale, foe.aim_y) = (0.43, 12.0);
        // aim rays start at the standing chest's height (`MechState::eye`), and the target's middle is level with it
        let p = AiParams { preferred_range: 40.0, ..Default::default() };
        let cmd = command_vs(&[me, foe], 0, 1, &p, 0, (0.0, 0.0), 1, None);
        assert_eq!(cmd.torso_pitch, 0, "level");
    }
}
