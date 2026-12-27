//! The character sheets: one figure, vehicle, drone or shot on a plain floor in front of a fixed camera (`--lineup`).

use super::*;

impl Renderer {
    /// The character-sheet mode: one character on a plain floor against a plain backdrop, in front of a fixed camera turned by `yaw` (radians).
    /// 0 is Frank, 1 to 8 the makers' reps in wall-ad order, 9 Major Tom happy, 10 Major Tom crouched, 99 everyone.
    pub(super) fn draw_studio(&self, gl: &Gfx, size: (u32, u32), k: usize, yaw: f32) {
        if k == 99 {
            return self.draw_studio_all(gl, size, yaw);
        }
        if k == 98 {
            return self.draw_studio_cast(gl, size, yaw);
        }
        if k == 97 {
            return self.draw_studio_shots(gl, size, yaw);
        }
        if k == 96 {
            return self.draw_studio_drones(gl, size, yaw);
        }
        if k == 95 {
            return self.draw_studio_vehicles(gl, size, yaw);
        }
        if k == 94 {
            return self.draw_studio_fleet(gl, size, yaw);
        }
        let stale = !(9..100).contains(&k) && self.lineup_mesh.borrow().as_ref().is_none_or(|(i, _)| *i != k);
        if stale {
            let mesh = match k {
                0 => scenery::build_figure([0.30, 0.55, 0.83]),
                100.. => crate::cast::build_person(crate::cast::Person::ALL[(k - 100).min(crate::cast::Person::ALL.len() - 1)]),
                _ => crate::reps::build_rep(k - 1),
            };
            *self.lineup_mesh.borrow_mut() = Some((k, self.upload_static(gl, &mesh).ok().flatten()));
        }
        if self.lineup_floor.borrow().is_none() {
            let mut f = scenery::Mesh::new();
            f.place([0.0; 3], 0.0);
            f.cuboid([0.0, -1.0, 0.0], [600.0, 2.0, 600.0], [0.62, 0.64, 0.68]);
            f.cuboid([0.0, 0.05, 0.0], [70.0, 0.2, 70.0], [0.74, 0.76, 0.80]); // a plinth to stand on
            *self.lineup_floor.borrow_mut() = Some(self.upload_static(gl, &f).ok().flatten());
        }
        let aspect = size.0 as f32 / size.1.max(1) as f32;
        let (target, dist) = if (9..=10).contains(&k) { (Vec3::new(0.0, 15.0, 0.0), 230.0) } else { (Vec3::new(0.0, 33.0, 0.0), 170.0) };
        let eye = target + Vec3::new(yaw.sin() * dist, 6.0, yaw.cos() * dist);
        let vp = glam::camera::rh::proj::opengl::perspective(26f32.to_radians(), aspect.max(0.1), 1.0, 3000.0)
            * glam::camera::rh::view::look_at_mat4(eye, target, Vec3::Y);
        gl.enable(glow::DEPTH_TEST);
        gl.enable(glow::CULL_FACE);
        gl.clear_color(0.84, 0.86, 0.90, 1.0);
        gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        gl.use_program(Some(self.prog));
        gl.uniform_matrix_4_f32_slice(self.u_vp.as_ref(), false, &vp.to_cols_array());
        gl.uniform_3_f32(self.u_cam.as_ref(), eye.x, eye.y, eye.z);
        gl.uniform_3_f32(self.u_fog_col.as_ref(), 0.84, 0.86, 0.90);
        gl.uniform_2_f32(self.u_fog.as_ref(), 4000.0, 0.0);
        gl.uniform_3_f32(self.u_color.as_ref(), 1.0, 1.0, 1.0);
        gl.uniform_1_i32(self.u_kind.as_ref(), 4);
        if let Some(Some(floor)) = self.lineup_floor.borrow().as_ref() {
            gl.uniform_matrix_4_f32_slice(self.u_model.as_ref(), false, &Mat4::IDENTITY.to_cols_array());
            gl.bind_vertex_array(Some(floor.vao));
            gl.draw_arrays(glow::TRIANGLES, 0, floor.count);
        }
        if (9..=10).contains(&k) {
            // the cat sits facing +x: turn him to face the camera. 9 is the happy pose, 10 the provoked crouch (the tail caught mid-twitch)
            self.draw_tom(gl, Mat4::from_rotation_y(-std::f32::consts::FRAC_PI_2), k == 10, 0.55, 0.0, false, k == 10);
        } else if let Some((_, Some(mesh))) = self.lineup_mesh.borrow().as_ref() {
            gl.uniform_matrix_4_f32_slice(self.u_model.as_ref(), false, &Mat4::IDENTITY.to_cols_array());
            gl.bind_vertex_array(Some(mesh.vao));
            gl.draw_arrays(glow::TRIANGLES, 0, mesh.count);
        }
        gl.bind_vertex_array(Some(self.vao));
    }

    /// The six companion drones in a row, each in three-quarter view and turning slowly (`--lineup drones`).
    pub(super) fn draw_studio_drones(&self, gl: &Gfx, size: (u32, u32), yaw: f32) {
        let aspect = size.0 as f32 / size.1.max(1) as f32;
        let (target, dist) = (Vec3::new(0.0, 0.0, 0.0), 78.0);
        let eye = target + Vec3::new(yaw.sin() * dist, 36.0, yaw.cos() * dist);
        let vp = glam::camera::rh::proj::opengl::perspective(24f32.to_radians(), aspect.max(0.1), 1.0, 4000.0)
            * glam::camera::rh::view::look_at_mat4(eye, target, Vec3::Y);
        gl.enable(glow::DEPTH_TEST);
        gl.disable(glow::CULL_FACE);
        gl.clear_color(0.10, 0.11, 0.14, 1.0);
        gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        gl.use_program(Some(self.prog));
        gl.bind_vertex_array(Some(self.vao));
        gl.uniform_matrix_4_f32_slice(self.u_vp.as_ref(), false, &vp.to_cols_array());
        gl.uniform_3_f32(self.u_cam.as_ref(), eye.x, eye.y, eye.z);
        gl.uniform_3_f32(self.u_fog_col.as_ref(), 0.10, 0.11, 0.14);
        gl.uniform_2_f32(self.u_fog.as_ref(), 6000.0, 0.0);
        for (i, kind) in pixbots_sim::DroneKind::ALL.iter().enumerate() {
            let (col, row) = (i % 3, i / 3);
            let x = (col as f32 - 1.0) * 34.0;
            let y = 12.0 - row as f32 * 26.0;
            let base = Mat4::from_translation(Vec3::new(x, y, 0.0)) * Mat4::from_rotation_y(-0.6);
            for q in &crate::dronemodels::parts(*kind, 0.35) {
                let m = base
                    * Mat4::from_translation(Vec3::from(q.c))
                    * Mat4::from_rotation_y(q.yaw)
                    * Mat4::from_rotation_z(q.roll)
                    * Mat4::from_scale(Vec3::from(q.size));
                self.draw_box(gl, m, q.col, if q.glow { 3 } else { 0 });
            }
        }
        gl.enable(glow::CULL_FACE);
    }

    /// The vehicles in a row, the enemy's above and the player's side below, in three-quarter view (`--lineup vehicles`).
    pub(super) fn draw_studio_vehicles(&self, gl: &Gfx, size: (u32, u32), yaw: f32) {
        let aspect = size.0 as f32 / size.1.max(1) as f32;
        let (target, dist) = (Vec3::new(0.0, 0.0, 0.0), 150.0);
        let eye = target + Vec3::new(yaw.sin() * dist, 60.0, yaw.cos() * dist);
        let vp = glam::camera::rh::proj::opengl::perspective(24f32.to_radians(), aspect.max(0.1), 1.0, 4000.0)
            * glam::camera::rh::view::look_at_mat4(eye, target, Vec3::Y);
        gl.enable(glow::DEPTH_TEST);
        gl.disable(glow::CULL_FACE);
        gl.clear_color(0.10, 0.11, 0.14, 1.0);
        gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        gl.use_program(Some(self.prog));
        gl.bind_vertex_array(Some(self.vao));
        gl.uniform_matrix_4_f32_slice(self.u_vp.as_ref(), false, &vp.to_cols_array());
        gl.uniform_3_f32(self.u_cam.as_ref(), eye.x, eye.y, eye.z);
        gl.uniform_3_f32(self.u_fog_col.as_ref(), 0.10, 0.11, 0.14);
        gl.uniform_2_f32(self.u_fog.as_ref(), 6000.0, 0.0);
        for team in [1u8, 0] {
            for (i, kind) in pixbots_sim::vehicle::VehicleKind::ALL.iter().enumerate() {
                let mut v = pixbots_sim::vehicle::Vehicle::new(*kind, team, [0.0, 0.0], 0.0, 10.0, 100.0);
                v.aim = 0.5; // the tank's turret turned a little
                let x = (i as f32 - 1.0) * 46.0;
                let y = if team == 1 { 18.0 } else { -22.0 };
                let base = Mat4::from_translation(Vec3::new(x, y, 0.0)) * Mat4::from_rotation_y(-0.7);
                for q in &crate::vehiclemodels::parts(&v, 0.35) {
                    let m = base
                        * Mat4::from_translation(Vec3::from(q.c))
                        * Mat4::from_rotation_y(q.yaw)
                        * Mat4::from_rotation_z(q.roll)
                        * Mat4::from_scale(Vec3::from(q.size));
                    self.draw_box(gl, m, q.col, if q.glow { 3 } else { 0 });
                }
            }
        }
        gl.enable(glow::CULL_FACE);
    }

    /// The fleet (`--lineup fleet`): frigate, destroyer, cruiser, battleship and carrier side by side on a strip of sea, the enemy's in front, the
    /// player's colours behind, turrets turned toward the camera.
    pub(super) fn draw_studio_fleet(&self, gl: &Gfx, size: (u32, u32), yaw: f32) {
        use pixbots_sim::vehicle::{Vehicle, VehicleKind};
        let aspect = size.0 as f32 / size.1.max(1) as f32;
        let (target, dist) = (Vec3::new(0.0, 0.0, -45.0), 640.0);
        let eye = target + Vec3::new(yaw.sin() * dist, 240.0, yaw.cos() * dist);
        let vp = glam::camera::rh::proj::opengl::perspective(24f32.to_radians(), aspect.max(0.1), 1.0, 4000.0)
            * glam::camera::rh::view::look_at_mat4(eye, target, Vec3::Y);
        let ships = [VehicleKind::Frigate, VehicleKind::Destroyer, VehicleKind::Cruiser, VehicleKind::Battleship, VehicleKind::Carrier];
        gl.enable(glow::DEPTH_TEST);
        gl.disable(glow::CULL_FACE);
        gl.clear_color(0.10, 0.11, 0.14, 1.0);
        gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        gl.use_program(Some(self.prog));
        gl.bind_vertex_array(Some(self.vao));
        gl.uniform_matrix_4_f32_slice(self.u_vp.as_ref(), false, &vp.to_cols_array());
        gl.uniform_3_f32(self.u_cam.as_ref(), eye.x, eye.y, eye.z);
        gl.uniform_3_f32(self.u_fog_col.as_ref(), 0.10, 0.11, 0.14);
        gl.uniform_2_f32(self.u_fog.as_ref(), 6000.0, 0.0);
        // the sea
        self.draw_box(gl, Mat4::from_translation(Vec3::new(0.0, -6.0, -20.0)) * Mat4::from_scale(Vec3::new(560.0, 1.0, 240.0)), [0.08, 0.26, 0.44], 0);
        for (row, team) in [(0.0f32, 1u8), (-95.0, 0)] {
            let mut x = -235.0f32;
            for kind in ships {
                let [hl, _] = kind.hull();
                // ships lie side on in a row, bows to the left
                let mut v = Vehicle::new(kind, team, [0.0, 0.0], 0.0, 10.0, 100.0);
                v.aim = v.yaw + 1.2; // turrets turned toward the camera
                let base = Mat4::from_translation(Vec3::new(x + hl, kind.stats().altitude - 6.0, row)) * Mat4::from_rotation_y(-std::f32::consts::FRAC_PI_2);
                for q in &crate::vehiclemodels::parts(&v, 0.35) {
                    let m = base
                        * Mat4::from_translation(Vec3::from(q.c))
                        * Mat4::from_rotation_y(q.yaw)
                        * Mat4::from_rotation_z(q.roll)
                        * Mat4::from_scale(Vec3::from(q.size));
                    self.draw_box(gl, m, q.col, if q.glow { 3 } else { 0 });
                }
                x += hl * 2.0 + 14.0;
            }
        }
        gl.enable(glow::CULL_FACE);
    }

    /// Every shot model, side on: the ten synergies and the bomb in a row, then packets of mixed composition (`--lineup shots`).
    pub(super) fn draw_studio_shots(&self, gl: &Gfx, size: (u32, u32), yaw: f32) {
        let aspect = size.0 as f32 / size.1.max(1) as f32;
        let (target, dist) = (Vec3::new(0.0, -14.0, 0.0), 190.0);
        let eye = target + Vec3::new(yaw.sin() * dist, 0.0, yaw.cos() * dist);
        let vp = glam::camera::rh::proj::opengl::perspective(24f32.to_radians(), aspect.max(0.1), 1.0, 4000.0)
            * glam::camera::rh::view::look_at_mat4(eye, target, Vec3::Y);
        let mut rows: Vec<Vec<Vec<crate::shotmodels::Part>>> = Vec::new();
        let mut singles = Vec::new();
        for e in 0..=10usize {
            let mut mix = [0u8; SYNERGIES];
            mix[e] = 255;
            singles.push(crate::shotmodels::compose(&mix, 0, false, 100.0, 0.7, 1.0, false));
        }
        let second = singles.split_off(6);
        rows.push(singles);
        rows.push(second);
        let mk = |pairs: &[(usize, u8)], nuclear: bool| {
            let mut mix = [0u8; SYNERGIES];
            for (k, v) in pairs {
                mix[*k] = *v;
            }
            crate::shotmodels::compose(&mix, if nuclear { 3 } else { 0 }, nuclear, 100.0, 0.7, 1.0, false)
        };
        rows.push(vec![
            mk(&[(1, 180), (7, 75)], false),
            mk(&[(2, 128), (9, 127)], false),
            mk(&[(3, 150), (5, 105)], false),
            mk(&[(10, 140), (1, 60), (7, 55)], false),
            mk(&[(0, 140), (4, 115)], false),
            mk(&[(6, 170), (8, 85)], false),
        ]);
        gl.enable(glow::DEPTH_TEST);
        gl.disable(glow::CULL_FACE);
        gl.clear_color(0.10, 0.11, 0.14, 1.0);
        gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        gl.use_program(Some(self.prog));
        gl.bind_vertex_array(Some(self.vao));
        gl.uniform_matrix_4_f32_slice(self.u_vp.as_ref(), false, &vp.to_cols_array());
        gl.uniform_3_f32(self.u_cam.as_ref(), eye.x, eye.y, eye.z);
        gl.uniform_3_f32(self.u_fog_col.as_ref(), 0.10, 0.11, 0.14);
        gl.uniform_2_f32(self.u_fog.as_ref(), 6000.0, 0.0);
        for (r, row) in rows.iter().enumerate() {
            let n = row.len() as f32;
            for (i, parts) in row.iter().enumerate() {
                let x = (i as f32 - (n - 1.0) * 0.5) * 34.0;
                let y = 24.0 - r as f32 * 24.0;
                // the shot flies to the left of the picture: its front (local -Z) points toward -X
                let aim = Mat4::from_translation(Vec3::new(x, y, 0.0)) * Mat4::from_rotation_y(-std::f32::consts::FRAC_PI_2);
                for q in parts {
                    let m = aim
                        * Mat4::from_translation(Vec3::from(q.c))
                        * Mat4::from_rotation_y(q.yaw)
                        * Mat4::from_rotation_z(q.roll)
                        * Mat4::from_scale(Vec3::from(q.size));
                    self.draw_box(gl, m, q.col, if q.glow { 3 } else { 0 });
                }
            }
        }
        gl.enable(glow::CULL_FACE);
    }

    /// Everyone in the story's cast (`cast::Person::ALL`) in two rows on the plain stage (`--lineup cast`).
    pub(super) fn draw_studio_cast(&self, gl: &Gfx, size: (u32, u32), yaw: f32) {
        if self.lineup_cast.borrow().is_empty() {
            let meshes: Vec<scenery::Mesh> = crate::cast::Person::ALL.iter().map(|p| crate::cast::build_person(*p)).collect();
            *self.lineup_cast.borrow_mut() = meshes.iter().map(|m| self.upload_static(gl, m).ok().flatten()).collect();
        }
        if self.lineup_floor.borrow().is_none() {
            let mut f = scenery::Mesh::new();
            f.place([0.0; 3], 0.0);
            f.cuboid([0.0, -1.0, 0.0], [900.0, 2.0, 600.0], [0.62, 0.64, 0.68]);
            *self.lineup_floor.borrow_mut() = Some(self.upload_static(gl, &f).ok().flatten());
        }
        let aspect = size.0 as f32 / size.1.max(1) as f32;
        let (target, dist) = (Vec3::new(0.0, 30.0, -20.0), 620.0);
        let eye = target + Vec3::new(yaw.sin() * dist, 260.0, yaw.cos() * dist);
        let vp = glam::camera::rh::proj::opengl::perspective(24f32.to_radians(), aspect.max(0.1), 1.0, 4000.0)
            * glam::camera::rh::view::look_at_mat4(eye, target, Vec3::Y);
        gl.enable(glow::DEPTH_TEST);
        gl.enable(glow::CULL_FACE);
        gl.clear_color(0.84, 0.86, 0.90, 1.0);
        gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        gl.use_program(Some(self.prog));
        gl.uniform_matrix_4_f32_slice(self.u_vp.as_ref(), false, &vp.to_cols_array());
        gl.uniform_3_f32(self.u_cam.as_ref(), eye.x, eye.y, eye.z);
        gl.uniform_3_f32(self.u_fog_col.as_ref(), 0.84, 0.86, 0.90);
        gl.uniform_2_f32(self.u_fog.as_ref(), 6000.0, 0.0);
        gl.uniform_3_f32(self.u_color.as_ref(), 1.0, 1.0, 1.0);
        gl.uniform_1_i32(self.u_kind.as_ref(), 4);
        if let Some(Some(floor)) = self.lineup_floor.borrow().as_ref() {
            gl.uniform_matrix_4_f32_slice(self.u_model.as_ref(), false, &Mat4::IDENTITY.to_cols_array());
            gl.bind_vertex_array(Some(floor.vao));
            gl.draw_arrays(glow::TRIANGLES, 0, floor.count);
        }
        for (i, mesh) in self.lineup_cast.borrow().iter().enumerate() {
            let Some(mesh) = mesh else { continue };
            let (row, col) = (i / 8, i % 8);
            let x = (col as f32 - 3.5) * 58.0;
            let z = (row as f32 - 1.5) * -80.0;
            gl.uniform_matrix_4_f32_slice(self.u_model.as_ref(), false, &Mat4::from_translation(Vec3::new(x, 0.0, z)).to_cols_array());
            gl.bind_vertex_array(Some(mesh.vao));
            gl.draw_arrays(glow::TRIANGLES, 0, mesh.count);
        }
        gl.bind_vertex_array(Some(self.vao));
    }

    /// Everyone in a row on the plain stage: Frank, the eight reps in wall-ad order, Major Tom.
    pub(super) fn draw_studio_all(&self, gl: &Gfx, size: (u32, u32), yaw: f32) {
        if self.lineup_all.borrow().is_empty() {
            let meshes: Vec<scenery::Mesh> = std::iter::once(scenery::build_figure([0.30, 0.55, 0.83])).chain((0..8).map(crate::reps::build_rep)).collect();
            *self.lineup_all.borrow_mut() = meshes.iter().map(|m| self.upload_static(gl, m).ok().flatten()).collect();
        }
        if self.lineup_floor.borrow().is_none() {
            let mut f = scenery::Mesh::new();
            f.place([0.0; 3], 0.0);
            f.cuboid([0.0, -1.0, 0.0], [900.0, 2.0, 600.0], [0.62, 0.64, 0.68]);
            *self.lineup_floor.borrow_mut() = Some(self.upload_static(gl, &f).ok().flatten());
        }
        let aspect = size.0 as f32 / size.1.max(1) as f32;
        let (target, dist) = (Vec3::new(0.0, 27.0, 0.0), 560.0);
        let eye = target + Vec3::new(yaw.sin() * dist, 70.0, yaw.cos() * dist);
        let vp = glam::camera::rh::proj::opengl::perspective(24f32.to_radians(), aspect.max(0.1), 1.0, 4000.0)
            * glam::camera::rh::view::look_at_mat4(eye, target, Vec3::Y);
        gl.enable(glow::DEPTH_TEST);
        gl.enable(glow::CULL_FACE);
        gl.clear_color(0.84, 0.86, 0.90, 1.0);
        gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        gl.use_program(Some(self.prog));
        gl.uniform_matrix_4_f32_slice(self.u_vp.as_ref(), false, &vp.to_cols_array());
        gl.uniform_3_f32(self.u_cam.as_ref(), eye.x, eye.y, eye.z);
        gl.uniform_3_f32(self.u_fog_col.as_ref(), 0.84, 0.86, 0.90);
        gl.uniform_2_f32(self.u_fog.as_ref(), 6000.0, 0.0);
        gl.uniform_3_f32(self.u_color.as_ref(), 1.0, 1.0, 1.0);
        gl.uniform_1_i32(self.u_kind.as_ref(), 4);
        if let Some(Some(floor)) = self.lineup_floor.borrow().as_ref() {
            gl.uniform_matrix_4_f32_slice(self.u_model.as_ref(), false, &Mat4::IDENTITY.to_cols_array());
            gl.bind_vertex_array(Some(floor.vao));
            gl.draw_arrays(glow::TRIANGLES, 0, floor.count);
        }
        for (i, mesh) in self.lineup_all.borrow().iter().enumerate() {
            let Some(mesh) = mesh else { continue };
            let x = (i as f32 - 4.5) * 42.0;
            gl.uniform_matrix_4_f32_slice(self.u_model.as_ref(), false, &Mat4::from_translation(Vec3::new(x, 0.0, 0.0)).to_cols_array());
            gl.bind_vertex_array(Some(mesh.vao));
            gl.draw_arrays(glow::TRIANGLES, 0, mesh.count);
        }
        // the cat, turned to face the camera
        self.draw_tom(
            gl,
            Mat4::from_translation(Vec3::new(4.5 * 42.0, 0.0, 0.0)) * Mat4::from_rotation_y(-std::f32::consts::FRAC_PI_2),
            false,
            0.55,
            0.0,
            false,
            false,
        );
        gl.bind_vertex_array(Some(self.vao));
    }
}
