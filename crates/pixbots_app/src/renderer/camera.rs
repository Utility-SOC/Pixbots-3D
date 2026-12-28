//! Where the camera stands for each view. No graphics, so it can be tested.

use super::*;

/// The eye and what it looks at.
pub(super) fn place(view_mode: View, m: &pixbots_sim::MechState, eye_local: [f32; 3]) -> (Vec3, Vec3) {
    let pos = Vec3::from(m.pos);
    let ps = m.s(); // the player's bot is this many times its authored size: the cameras sit as close as it is small
    let torso_yaw = match view_mode {
        View::Drive { .. } | View::Free { .. } => m.torso_yaw,
        View::Garage { .. } | View::Cutscene | View::Strategic { .. } => 0.0,
    };
    let torso_rot = Mat4::from_rotation_y(-torso_yaw);
    match view_mode {
        View::Drive { cam, zoom } => match cam {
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
                let e = pos + torso_rot.transform_vector3(Vec3::from(eye_local) * ps);
                (e, e + torso_rot.transform_vector3(Vec3::new(0.0, 100.0 * m.torso_pitch.tan(), -100.0)))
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
        let at = |cam, zoom| place(View::Drive { cam, zoom }, &m, [0.0, 20.0, 0.0]).0 - Vec3::from(m.pos);
        for cam in [CamMode::CenterBehind, CamMode::RightLow, CamMode::LeftLow] {
            assert!((at(cam, 2.0) - at(cam, 1.0) * 2.0).length() < 1e-3);
        }
        assert_eq!(at(CamMode::FirstCockpit, 2.0), at(CamMode::FirstCockpit, 1.0));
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
