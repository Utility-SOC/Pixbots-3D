//! Procedural walk and crawl cycles, owned by the sim so that hit boxes swing with the legs exactly as drawn. Joints are hinges about the
//! bot's x axis (positive swings the lower part forward, -z). Each bot has a phase that advances with the distance it travels (feet plant
//! instead of skating) and an amplitude that follows its speed. A bot whose legs are gone crawls: a slow, heavy cycle in which the arms
//! reach and pull (the renderer animates them from the same phase).

use crate::body::{LegRig, SEG_FOOT, SEG_SHIN, SEG_THIGH};
use crate::world::MechState;
use pixbots_dmath::Det as _;

const TAU: f32 = std::f32::consts::TAU;
/// Metres travelled per full cycle (two steps).
const CYCLE_M: f32 = 22.0;
/// A crawl cycle is much shorter: each pull moves the torso only a few metres.
const CRAWL_CYCLE_M: f32 = 5.0;
/// Speed (m/s) at which the stride reaches full amplitude.
const FULL_AMP_SPEED: f32 = 10.0;
const CRAWL_FULL_AMP_SPEED: f32 = 3.0;
const HIP_SWING: f32 = 0.45;
const KNEE_FLEX: f32 = 0.75;

/// Advance a bot's (phase, amplitude) by `dt` seconds of its motion. Airborne or dead bots hold still.
pub fn step(m: &mut MechState, dt: f32) {
    if m.dead || m.pos[1] > 0.05 {
        m.gait_amp = 0.0;
        return;
    }
    let speed = m.vel[0].dhypot(m.vel[1]);
    let fwd = [m.leg_yaw.dsin(), -m.leg_yaw.dcos()];
    let dir = if m.vel[0] * fwd[0] + m.vel[1] * fwd[1] >= 0.0 { 1.0 } else { -1.0 }; // backing up runs the cycle backwards
    let (cycle, full) = if m.toppled { (CRAWL_CYCLE_M, CRAWL_FULL_AMP_SPEED) } else { (CYCLE_M, FULL_AMP_SPEED) };
    m.gait_phase = (m.gait_phase + dir * speed * dt * TAU / cycle).rem_euclid(TAU);
    m.gait_amp = (speed / full).clamp(0.0, 1.0);
}

/// (hip, knee, ankle) angles in radians for one leg; the other leg is half a cycle behind.
pub fn leg_angles(phase: f32, amp: f32, right: bool) -> (f32, f32, f32) {
    let p = if right { phase + std::f32::consts::PI } else { phase };
    let hip = HIP_SWING * amp * p.dsin();
    // the knee bends while the leg swings forward (lifting the foot clear), straight when planted
    let knee = -KNEE_FLEX * amp * p.dcos().max(0.0);
    // the ankle keeps the foot roughly level
    let ankle = -(hip + knee) * 0.7;
    (hip, knee, ankle)
}

/// Crawl: the angle (radians, forward positive) of an arm hanging from the shoulder. The arms alternate, reaching ahead and pulling back.
pub fn crawl_arm_angle(phase: f32, amp: f32, right: bool) -> f32 {
    let p = if right { phase + std::f32::consts::PI } else { phase };
    amp * (0.75 + 0.5 * p.dsin())
}

/// Rotate a leg-local point about the hinge through height `y0` (at the leg's z pivot) by `a` radians.
fn hinge(p: [f32; 3], y0: f32, z0: f32, a: f32) -> [f32; 3] {
    let (s, c) = a.dsin_cos();
    let (dy, dz) = (p[1] - y0, p[2] - z0);
    [p[0], y0 + dy * c - dz * s, z0 + dy * s + dz * c]
}

/// Where a point of a leg segment is drawn (and hit) in the posed leg: the hinge chain applied ankle first, then knee, then hip.
pub fn pose(rig: &LegRig, seg: u8, angles: (f32, f32, f32), p: [f32; 3]) -> [f32; 3] {
    let mut q = p;
    if seg == SEG_FOOT {
        q = hinge(q, rig.ankle, rig.pivot_z, angles.2);
    }
    if seg == SEG_SHIN || seg == SEG_FOOT {
        q = hinge(q, rig.knee, rig.pivot_z, angles.1);
    }
    hinge(q, rig.hip, rig.pivot_z, angles.0)
}

/// Where a point of an arm is drawn (and hit) while the bot crawls: the whole arm swings about its shoulder (a hinge about x at height
/// `shoulder_y`, at the arm's z `pivot_z`) by `angle`.
pub fn pose_arm(shoulder_y: f32, pivot_z: f32, angle: f32, p: [f32; 3]) -> [f32; 3] {
    hinge(p, shoulder_y, pivot_z, angle)
}

/// Undo `pose_arm`: the rest position of a point that is now at `p`.
pub fn unpose_arm(shoulder_y: f32, pivot_z: f32, angle: f32, p: [f32; 3]) -> [f32; 3] {
    hinge(p, shoulder_y, pivot_z, -angle)
}

/// Undo a leg segment's pose: where a point in the posed leg was before it was swung (so a shot can be tested against the cubes at rest).
pub fn unpose(rig: &LegRig, seg: u8, angles: (f32, f32, f32), p: [f32; 3]) -> [f32; 3] {
    // pose = hip * knee * ankle (ankle applied first), so undo the hip first, then the knee, then the ankle
    let mut q = hinge(p, rig.hip, rig.pivot_z, -angles.0);
    if seg == SEG_SHIN || seg == SEG_FOOT {
        q = hinge(q, rig.knee, rig.pivot_z, -angles.1);
    }
    if seg == SEG_FOOT {
        q = hinge(q, rig.ankle, rig.pivot_z, -angles.2);
    }
    let _ = SEG_THIGH;
    q
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moving(speed: f32) -> MechState {
        MechState { vel: [0.0, -speed], ..Default::default() } // leg_yaw 0 faces -z
    }

    #[test]
    fn a_standing_bot_does_not_swing_and_a_running_one_does() {
        let mut m = moving(0.0);
        step(&mut m, 1.0 / 60.0);
        assert_eq!(leg_angles(1.0, m.gait_amp, false), (0.0, 0.0, 0.0));
        let mut m = moving(28.0);
        step(&mut m, 1.0 / 60.0);
        assert!(m.gait_amp > 0.99);
        let (h, _, _) = leg_angles(std::f32::consts::FRAC_PI_2, m.gait_amp, false);
        assert!(h > 0.4, "full forward swing: {h}");
    }

    #[test]
    fn the_cycle_advances_with_distance_and_legs_alternate() {
        let mut m = moving(22.0);
        for _ in 0..60 {
            step(&mut m, 1.0 / 60.0); // 22 m in a second = one full cycle
        }
        assert!(m.gait_phase < 0.05 || (m.gait_phase - TAU).abs() < 0.05, "back to the start after one cycle: {}", m.gait_phase);
        let (l, _, _) = leg_angles(1.0, 1.0, false);
        let (r, _, _) = leg_angles(1.0, 1.0, true);
        assert!((l + r).abs() < 1e-5 && l.abs() > 0.1, "opposite phase");
    }

    #[test]
    fn the_knee_only_bends_one_way_and_reverse_runs_backwards() {
        for k in 0..64 {
            let (_, knee, _) = leg_angles(k as f32 * 0.1, 1.0, false);
            assert!((-KNEE_FLEX - 1e-5..=0.0).contains(&knee));
        }
        let mut back = MechState { vel: [0.0, 10.0], gait_phase: 1.0, ..Default::default() };
        step(&mut back, 0.1);
        assert!(back.gait_phase < 1.0, "phase runs backwards when reversing: {}", back.gait_phase);
    }

    #[test]
    fn airborne_and_dead_bots_hold_still() {
        let mut up = MechState { pos: [0.0, 5.0, 0.0], vel: [0.0, -20.0], gait_amp: 1.0, ..Default::default() };
        step(&mut up, 0.1);
        assert_eq!(up.gait_amp, 0.0);
        let mut dead = MechState { dead: true, vel: [0.0, -20.0], gait_amp: 1.0, ..Default::default() };
        step(&mut dead, 0.1);
        assert_eq!(dead.gait_amp, 0.0);
    }

    #[test]
    fn a_crawl_is_slow_and_short_and_the_arms_alternate() {
        let mut crawl = MechState { toppled: true, vel: [0.0, -3.0], ..Default::default() };
        let mut walk = moving(3.0);
        step(&mut crawl, 1.0);
        step(&mut walk, 1.0);
        assert!(crawl.gait_phase > walk.gait_phase, "a crawl cycles faster per metre (short pulls): {} vs {}", crawl.gait_phase, walk.gait_phase);
        let (l, r) = (crawl_arm_angle(0.5, 1.0, false), crawl_arm_angle(0.5, 1.0, true));
        assert!(l > 0.0 && r > 0.0 && (l - r).abs() > 0.1, "both arms reach forward, one further than the other: {l} {r}");
    }

    #[test]
    fn unpose_undoes_the_hinge_chain() {
        let rig = LegRig { ankle: 2.0, knee: 6.0, hip: 10.0, pivot_z: 0.0, left_max_x: -1 };
        let angles = (0.4, -0.6, 0.2);
        let rest = [1.0, 1.0, 1.0];
        // pose a foot point forward by the chain, then unpose it
        let p = hinge(hinge(hinge(rest, rig.ankle, 0.0, angles.2), rig.knee, 0.0, angles.1), rig.hip, 0.0, angles.0);
        let q = unpose(&rig, SEG_FOOT, angles, p);
        assert!((0..3).all(|k| (q[k] - rest[k]).abs() < 1e-4), "{q:?}");
        let q = unpose(&rig, SEG_THIGH, angles, hinge(rest, rig.hip, 0.0, angles.0));
        assert!((0..3).all(|k| (q[k] - rest[k]).abs() < 1e-4), "{q:?}");
    }
}
