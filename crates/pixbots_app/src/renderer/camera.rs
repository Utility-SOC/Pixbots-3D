//! Where the camera stands for each view. No graphics, so it can be tested.

use super::*;

/// The eye and what it looks at.
pub(super) fn place(view_mode: View, m: &pixbots_sim::MechState, eye_local: [f32; 3]) -> (Vec3, Vec3) {
    let pos = Vec3::from(m.pos);
    let ps = m.s(); // the player's bot is this many times its authored size: the cameras sit as close as it is small
    let torso_yaw = match view_mode {
        View::Drive { hand: true, .. } => m.aim_yaw,
        View::Drive { .. } | View::Free { .. } => m.torso_yaw,
        View::Garage { .. } | View::Cutscene | View::Strategic { .. } => 0.0,
    };
    let torso_rot = Mat4::from_rotation_y(-torso_yaw);
    match view_mode {
        View::Drive { cam, zoom, hand } => match cam {
            CamMode::CenterBehind => (
                pos + torso_rot.transform_vector3(Vec3::new(0.0, 38.0, 78.0) * ps * zoom),
                pos + Vec3::new(0.0, 10.0, 0.0) * ps + torso_rot.transform_vector3(Vec3::new(0.0, 0.0, -50.0)),
            ),
            CamMode::RightLow => (
                pos + torso_rot.transform_vector3(Vec3::new(30.0, 13.0, 62.0) * ps * zoom),
                pos + Vec3::new(0.0, 12.0, 0.0) * ps + torso_rot.transform_vector3(Vec3::new(-6.0, 0.0, -55.0)),
            ),
            CamMode::LeftLow => (
                pos + torso_rot.transform_vector3(Vec3::new(-30.0, 13.0, 62.0) * ps * zoom),
                pos + Vec3::new(0.0, 12.0, 0.0) * ps + torso_rot.transform_vector3(Vec3::new(6.0, 0.0, -55.0)),
            ),
            CamMode::FirstCockpit | CamMode::FirstClear => {
                // the eye sits in the head and turns with the torso; only the look goes ahead with the hand
                let e = pos + Mat4::from_rotation_y(-m.torso_yaw).transform_vector3(Vec3::from(eye_local) * ps);
                let pitch = if hand { m.aim_pitch } else { m.torso_pitch };
                (e, e + torso_rot.transform_vector3(Vec3::new(0.0, 100.0 * pitch.tan(), -100.0)))
            }
        },
        View::Free { yaw, pitch, dist, focus } => {
            // Direction from the bot to the camera; yaw 0 = behind (+Z), positive yaw swings the camera to the bot's right.
            let dir = Vec3::new(-yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos());
            let target = focus.map(Vec3::from).unwrap_or(pos) + Vec3::new(0.0, 11.0, 0.0) * ps;
            (target + dir * dist, target)
        }
        View::Strategic { pan, zoom } => {
            let target = Vec3::new(pan[0], 0.0, pan[1]);
            let eye = Vec3::new(pan[0], zoom, pan[1] + zoom * 0.18);
            (eye, target)
        }
        View::Cutscene => (Vec3::ZERO, Vec3::NEG_Z),
        // the camera rises and looks down as the parts lay out flat, so the whole grid layout is in frame
        View::Garage { orbit, flat: true, .. } => {
            // the flat garage screen (P4.7): the bot, large, turning slowly behind the half see-through hex grid, which sits left of centre
            let s = ps / 0.43;
            let (yaw, pitch, dist) = (orbit + 0.6, 0.10f32, 24.0 * s);
            let back = Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos());
            let right = Vec3::new(yaw.cos(), 0.0, -yaw.sin());
            let focus = pos + Vec3::new(0.0, 4.5 * s, 0.0) + right * (5.5 * s);
            (focus + back * dist, focus)
        }
        View::Garage { orbit, unroll, fit, .. } => {
            let r = fit.max(18.0);
            let (down, back) = (1.39 * r, 0.8 * r); // about 60 degrees down, far enough that the layout's radius fits the frame
            let gs = ps + (1.0 - ps) * unroll; // the folded bot is small, the plates lie flat at full size
            (
                pos + Mat4::from_rotation_y(-orbit).transform_vector3(Vec3::new(
                    0.0,
                    20.0 * gs + (down - 20.0 * gs) * unroll,
                    62.0 * gs + (back - 62.0 * gs) * unroll,
                )),
                pos + Vec3::new(0.0, 14.0 * gs * (1.0 - unroll), 0.2 * r * unroll),
            )
        }
    }
}

/// A camera below the wall's top that would stand outside the table is held at the edge, a little toward the bot at `pos`.
pub(super) fn hold_inside(map: &MapLayout, eye: Vec3, pos: Vec3) -> Vec3 {
    if eye.y >= pixbots_sim::map::TABLE_WALL_HEIGHT + 2.0 || map.contains(eye.x, eye.z) {
        return eye;
    }
    let c = map.clamp(eye.x, eye.z);
    let inward = Vec3::new(pos.x - c[0], 0.0, pos.z - c[1]).normalize_or_zero() * 4.0;
    Vec3::new(c[0] + inward.x, eye.y, c[1] + inward.z)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_zoom_moves_the_drive_camera_along_its_own_line_and_not_the_first_person_one() {
        let m = pixbots_sim::MechState { pos: [10.0, 0.0, 5.0], ..Default::default() };
        let at = |cam, zoom| place(View::Drive { cam, zoom, hand: false }, &m, [0.0, 20.0, 0.0]).0 - Vec3::from(m.pos);
        for cam in [CamMode::CenterBehind, CamMode::RightLow, CamMode::LeftLow] {
            assert!((at(cam, 2.0) - at(cam, 1.0) * 2.0).length() < 1e-3);
        }
        assert_eq!(at(CamMode::FirstCockpit, 2.0), at(CamMode::FirstCockpit, 1.0));
    }

    const STARTER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json");

    /// Play a hand movement (counts a tick at sensitivity 0.5) and give each tick's view heading, aim and torso.
    fn play(build: &str, cam: CamMode, hand: bool, moves: impl Fn(u32) -> f32) -> Vec<[f32; 3]> {
        let build = crate::resolve_build(Some(build)).expect("the build is in config/builds");
        let mut w = crate::kpi::bench_world(7, &build, &crate::enemies::Roster::load(0, true, 1, false), pixbots_sim::Difficulty::Medium, false, false);
        let mut turn = crate::aim::HandTurn::default();
        (0..180)
            .map(|t| {
                let [torso_turn, _] = turn.turn([moves(t), 0.0], 0.5);
                w.tick(&[pixbots_sim::PlayerCommand { torso_turn, ..Default::default() }]);
                let m = w.snapshot().mechs[0];
                let (eye, target) = place(View::Drive { cam, zoom: 1.0, hand }, &m, [0.0, 20.0, 0.0]);
                let d = target - eye;
                [d.x.atan2(-d.z), m.aim_yaw, m.torso_yaw]
            })
            .collect()
    }

    /// A flick: 1200 counts (0.6 rad) in a tenth of a second, then a still hand.
    const FLICK: fn(u32) -> f32 = |t| if (10..16).contains(&t) { 200.0 } else { 0.0 };

    #[test]
    fn the_view_stops_when_the_hand_stops() {
        for cam in [CamMode::CenterBehind, CamMode::FirstCockpit] {
            let swing = |hand| {
                let p = play(STARTER, cam, hand, FLICK);
                (p[179][0] - p[15][0]).abs()
            };
            assert!(swing(true) < 1e-3, "{cam:?}: the view swung {} rad after the hand stopped", swing(true));
            assert!(swing(false) > 0.2, "fixed to the torso it does swing on: {}", swing(false));
        }
    }

    #[test]
    fn the_torso_turns_the_same_whichever_way_the_view_is_set() {
        let torso = |hand| play(STARTER, CamMode::CenterBehind, hand, FLICK).iter().map(|p| p[2].to_bits()).collect::<Vec<_>>();
        assert_eq!(torso(true), torso(false));
    }

    #[test]
    #[ignore = "a measurement, not a check: PIXBOTS_AIM_BUILD=FILE cargo test ... -- --ignored --nocapture measure_the_aim"]
    fn measure_the_aim() {
        let build = std::env::var("PIXBOTS_AIM_BUILD").unwrap_or(STARTER.into());
        let deg = |r: f32| r.to_degrees();
        for (name, moves) in [("steady 3 counts a tick", (|t| if t < 90 { 3.0 } else { 0.0 }) as fn(u32) -> f32), ("flick", FLICK)] {
            let (fixed, hand) = (play(&build, CamMode::CenterBehind, false, moves), play(&build, CamMode::CenterBehind, true, moves));
            println!("{name}: tick, aim, torso, view fixed to the torso, view with the hand (degrees)");
            for t in (0..180).step_by(6) {
                println!("{t:4} {:7.2} {:7.2} {:7.2} {:7.2}", deg(fixed[t][1]), deg(fixed[t][2]), deg(fixed[t][0]), deg(hand[t][0]));
            }
        }
    }

    #[test]
    fn a_low_camera_stays_over_the_table_and_a_high_one_is_left_alone() {
        let map = MapLayout::single();
        let out = Vec3::new(TABLE_HALF_X + 50.0, 10.0, 0.0);
        let held = hold_inside(&map, out, Vec3::ZERO);
        assert!(map.contains(held.x, held.z) && held.y == out.y);
        let high = Vec3::new(TABLE_HALF_X + 50.0, 500.0, 0.0);
        assert_eq!(hold_inside(&map, high, Vec3::ZERO), high);
    }
}
