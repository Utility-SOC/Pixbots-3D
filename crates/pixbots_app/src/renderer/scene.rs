//! One pass over the table: the floor, what stands on it, the bots and everything in the air, in the order they are drawn.

use super::*;

/// What every part of a scene pass needs.
#[derive(Clone, Copy)]
pub(super) struct Pass<'a> {
    pub gl: &'a Gfx,
    pub vp: &'a Mat4,
    pub eye: Vec3,
    pub bots: &'a [BotDraw<'a>],
    /// The camera is in the player's head: leave that bot out.
    pub hide_first: bool,
    pub garage: bool,
    pub snap: &'a Snapshot,
    pub fx: &'a Effects,
    pub rects: &'a [TableRect],
    /// Seen from high overhead (the carrier commander's view) the room is left out: its ceiling and its haze hid the whole table in white.
    pub overhead: bool,
    /// The sim's clock, in seconds.
    pub time: f32,
}

impl<'a> Pass<'a> {
    pub fn new(gl: &'a Gfx, vp: &'a Mat4, eye: Vec3, bots: &'a [BotDraw<'a>], hide_first: bool, garage: bool, snap: &'a Snapshot, fx: &'a Effects) -> Self {
        let overhead = !garage && eye.y > OVERHEAD_HEIGHT;
        Pass { gl, vp, eye, bots, hide_first, garage, snap, fx, rects: &snap.map.rects, overhead, time: snap.tick as f32 / pixbots_sim::TICK_HZ as f32 }
    }

    /// Close enough to draw.
    fn near(&self, at: [f32; 3]) -> bool {
        (Vec3::from(at) - self.eye).length_squared() <= VIEW_DISTANCE * VIEW_DISTANCE
    }

    /// The same, along the table only.
    fn near2(&self, x: f32, z: f32) -> bool {
        (x - self.eye.x).powi(2) + (z - self.eye.z).powi(2) <= VIEW_DISTANCE * VIEW_DISTANCE
    }
}

impl Renderer {
    /// One full scene pass (clear, floor, pillars, the bots, everything in the air); used for the main view and the zoom window.
    pub(super) fn draw_scene(&self, pass: Pass) {
        let gl = pass.gl;
        self.lay_table(&pass);
        self.draw_surroundings(&pass);
        self.draw_bases(&pass);
        self.draw_marks_and_shadows(&pass);
        self.draw_bots(&pass);
        gl.uniform_1_f32(self.u_flash.as_ref(), 0.0);
        gl.uniform_1_f32(self.u_ghost.as_ref(), 0.0);
        // Shots (stretched tracers along their velocity), muzzle flashes and impact sparks: unlit, cosmetic.
        // The bot's part meshes left their own vertex array bound: rebind the unit cube before drawing boxes again.
        gl.bind_vertex_array(Some(self.vao));
        self.draw_shots(&pass);
        self.draw_drones(&pass);
        self.draw_vehicles(&pass);
        self.draw_power_ups(&pass);
        self.draw_beams(&pass);
        self.draw_water(&pass);
        self.draw_energy(&pass);
        self.draw_artillery(&pass);
        self.draw_ground_features(&pass);
        self.draw_loot(&pass);
        self.draw_effects(&pass);
    }

    /// Clear the picture, set the light, the haze and the night, and lay the tables.
    fn lay_table(&self, p: &Pass) {
        let Pass { gl, vp, eye, snap, rects, overhead, .. } = *p;
        gl.enable(glow::DEPTH_TEST);
        gl.enable(glow::CULL_FACE);
        // Seen from high overhead (the carrier commander's view) the room is left out: its ceiling and its haze hid the whole table in white.
        let sky = if self.look.get().1 == Room::None || overhead { self.look.get().0.fog().0 } else { self.look.get().1.atmosphere().0 }; // the void takes the theme's fog colour (dusty, navy, grey...)
        let night = self.night.get();
        let dark = |c: [f32; 3]| {
            let k = 1.0 - 0.88 * night[3];
            [c[0] * k, c[1] * k, c[2] * (k + 0.05 * night[3])]
        };
        let sky = dark(sky);
        gl.clear_color(sky[0], sky[1], sky[2], 1.0);
        gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        if self.post_active.get() {
            gl.clear_buffer_f32_slice(glow::COLOR, 1, &[0.0, 0.0, 0.0, 0.0]);
            // the glow target starts dark, not sky-coloured
        }
        gl.use_program(Some(self.prog));
        gl.bind_vertex_array(Some(self.vao));
        gl.uniform_matrix_4_f32_slice(self.u_vp.as_ref(), false, &vp.to_cols_array());
        gl.uniform_3_f32(self.u_cam.as_ref(), eye.x, eye.y, eye.z);
        gl.uniform_1_f32(self.u_time.as_ref(), snap.tick as f32 / pixbots_sim::TICK_HZ as f32);
        // The tables: each 8 ft x 4 ft (975 x 488 m), neoprene-mat green-grey with a 20 m grid, pushed together with a visible seam over a
        // dark underlay. Each rectangle has its own centre and yaw, so a table can be turned onto the end of the others (an L).
        let (theme, room) = self.look.get();
        let floor = theme.floor();
        gl.uniform_1_i32(self.u_pattern.as_ref(), floor.pattern);
        gl.uniform_3_f32(self.u_col2.as_ref(), floor.col2[0], floor.col2[1], floor.col2[2]);
        gl.uniform_3_f32(self.u_accent.as_ref(), floor.accent[0], floor.accent[1], floor.accent[2]);
        // inside a room the air is clear: the walls, shelves and ceiling lights stay saturated and only the far corners soften
        let (fog_col, fog_dist, fog_amt) = if room == Room::None || overhead { theme.fog() } else { room.atmosphere() };
        let fog_amt = if overhead { 0.0 } else { fog_amt };
        let fog_col = dark(fog_col);
        gl.uniform_3_f32(self.u_fog_col.as_ref(), fog_col[0], fog_col[1], fog_col[2]);
        gl.uniform_2_f32(self.u_fog.as_ref(), fog_dist, fog_amt);
        gl.uniform_4_f32(self.u_night.as_ref(), night[0], night[1], night[2], night[3]);
        for r in rects {
            let at = |y: f32, grow: f32| {
                Mat4::from_translation(Vec3::new(r.centre[0], y, r.centre[1]))
                    * Mat4::from_rotation_y(-r.yaw)
                    * Mat4::from_scale(Vec3::new(r.half[0] * 2.0 + grow, 1.0, r.half[1] * 2.0 + grow))
            };
            self.draw_box(gl, at(-1.3, 4.0), [0.16, 0.18, 0.20], 0);
            self.draw_box(gl, at(-0.5, -1.2), floor.base, 1);
        }
    }

    /// The pillars or the terrain, the themed dressing, the room, the ticker and Major Tom.
    fn draw_surroundings(&self, pass: &Pass) {
        let Pass { gl, eye, bots, garage, snap, overhead, .. } = *pass;
        let (theme, _) = self.look.get();
        // Pillars: scale references and the shot-blocking obstacles (layout shared with the sim); distance-culled.
        let cull2 = (VIEW_DISTANCE + 20.0) * (VIEW_DISTANCE + 20.0);
        let terrain_mode = snap.terrain.iter().any(|p| p.art != 0);
        // With the garage laid out the scenery is left out: a bot dead against a building still shows every plate (the camera is above the bot, so a wall or a tower would hide the parts).
        let bare = garage && bots.iter().any(|b| b.is_player && b.roll > 0.6);
        if terrain_mode && !bare {
            if let Some((_, Some(mesh))) = self.terrain_mesh.borrow().as_ref() {
                gl.uniform_matrix_4_f32_slice(self.u_model.as_ref(), false, &Mat4::IDENTITY.to_cols_array());
                gl.uniform_3_f32(self.u_color.as_ref(), 1.0, 1.0, 1.0);
                gl.uniform_1_i32(self.u_kind.as_ref(), 4);
                gl.bind_vertex_array(Some(mesh.vao));
                gl.draw_arrays(glow::TRIANGLES, 0, mesh.count);
                gl.bind_vertex_array(Some(self.vao));
            }
        }
        for p in self.pillars.borrow().iter().filter(|_| !theme.restyles_pillars() && !terrain_mode && !bare) {
            let (dx, dz) = (p.center[0] - eye.x, p.center[2] - eye.z);
            if dx * dx + dz * dz > cull2 {
                continue;
            }
            let t = Mat4::from_translation(Vec3::from(p.center)) * Mat4::from_scale(Vec3::new(p.half[0] * 2.0, p.half[1] * 2.0, p.half[2] * 2.0));
            self.draw_box(gl, t, [0.72, 0.66, 0.58], 0);
        }
        // Themed pillars and set dressing, and the room: static vertex-colour meshes, one draw call each.
        if let Some(sc) = self.scenery.borrow().as_ref().filter(|_| !bare) {
            for mesh in [sc.dressing.as_ref(), sc.room.as_ref().filter(|_| !overhead)].into_iter().flatten() {
                gl.uniform_matrix_4_f32_slice(self.u_model.as_ref(), false, &Mat4::IDENTITY.to_cols_array());
                gl.uniform_3_f32(self.u_color.as_ref(), 1.0, 1.0, 1.0);
                gl.uniform_1_i32(self.u_kind.as_ref(), 4);
                gl.bind_vertex_array(Some(mesh.vao));
                gl.draw_arrays(glow::TRIANGLES, 0, mesh.count);
            }
            gl.bind_vertex_array(Some(self.vao));
        }
        self.draw_ticker(gl, snap, eye, snap.tick as f32 / pixbots_sim::TICK_HZ as f32);
        self.draw_cat(gl, snap);
    }

    /// The bases the miniatures stand on.
    fn draw_bases(&self, p: &Pass) {
        let Pass { gl, eye, bots, garage, snap, .. } = *p;
        // a miniature's base under every bot (2026-11-28, from the road map: "a base under every mini"): a dark round slab glued to its feet,
        // with a rim in its side's colour (blue yours, red theirs, grey a wreck); a ghost (cloaked, hidden or a decoy) has none
        let bases = self.bases.get();
        for b in bots.iter().filter(|b| {
            !(garage && b.is_player)
                && b.ghost < 0.5
                && if b.is_player { bases[0] } else { bases[1] }
                && (b.pos[0] - eye.x).powi(2) + (b.pos[2] - eye.z).powi(2) <= VIEW_DISTANCE * VIEW_DISTANCE
        }) {
            let (r, h) = (9.5 * b.scale, 1.0 * b.scale);
            let rim = if b.dead {
                [0.32, 0.32, 0.34]
            } else if b.is_player {
                [0.20, 0.42, 0.86]
            } else {
                [0.74, 0.16, 0.12]
            };
            let y = b.pos[1] - b.drop.min(0.0);
            let turn = Mat4::from_rotation_y(b.leg_yaw);
            // a stepped disc of nine slices (the voxel look); the rim is the same a little wider and lower
            const N: usize = 9;
            for (rad, lift, hh, col) in [(r * 1.07, -h * 0.15, h * 0.6, rim), (r, h * 0.15, h, [0.13, 0.14, 0.16])] {
                let w = 2.0 * rad / N as f32;
                for k in 0..N {
                    let x = -rad + w * (k as f32 + 0.5);
                    let len = 2.0 * (rad * rad - x * x).max(0.0).sqrt();
                    let at = Mat4::from_translation(Vec3::new(b.pos[0], y + lift, b.pos[2])) * turn * Mat4::from_translation(Vec3::new(x, 0.0, 0.0));
                    self.draw_box(gl, at * Mat4::from_scale(Vec3::new(w * 1.02, hh, len)), col, 0);
                }
            }
        }
        // vehicles' bases: a tank on a base like a bot's; a gunship or bomber on a clear flight stand from a base on the table (the way a
        // flying miniature is mounted); ships float, and have none
        if bases[2] {
            for v in snap
                .vehicles
                .iter()
                .filter(|v| v.active() && !v.kind.naval() && (v.pos[0] - eye.x).powi(2) + (v.pos[2] - eye.z).powi(2) <= VIEW_DISTANCE * VIEW_DISTANCE)
            {
                let r = crate::vehiclemodels::radius(v.kind) * 0.75;
                let h = 1.2;
                const N: usize = 9;
                let turn = Mat4::from_rotation_y(-v.yaw);
                let rim = if v.team == 0 { [0.20, 0.42, 0.86] } else { [0.74, 0.16, 0.12] };
                for (rad, lift, hh, col) in [(r * 1.07, -h * 0.15, h * 0.6, rim), (r, h * 0.15, h, [0.13, 0.14, 0.16])] {
                    let w = 2.0 * rad / N as f32;
                    for k in 0..N {
                        let x = -rad + w * (k as f32 + 0.5);
                        let len = 2.0 * (rad * rad - x * x).max(0.0).sqrt();
                        let at = Mat4::from_translation(Vec3::new(v.pos[0], lift, v.pos[2])) * turn * Mat4::from_translation(Vec3::new(x, 0.0, 0.0));
                        self.draw_box(gl, at * Mat4::from_scale(Vec3::new(w * 1.02, hh, len)), col, 0);
                    }
                }
                if v.pos[1] > 12.0 {
                    // the flight stand: a slim pale post from the base to the aircraft's belly
                    let top = v.pos[1] - 3.0;
                    self.draw_box(
                        gl,
                        Mat4::from_translation(Vec3::new(v.pos[0], top * 0.5, v.pos[2])) * Mat4::from_scale(Vec3::new(0.8, top, 0.8)),
                        [0.80, 0.86, 0.90],
                        0,
                    );
                }
            }
        }
    }

    /// Scorch marks and the soft shadows, blended onto the table, and a boss's warning.
    fn draw_marks_and_shadows(&self, pass: &Pass) {
        let Pass { gl, bots, garage, snap, .. } = *pass;
        let near2 = |x: f32, z: f32| pass.near2(x, z);
        // Scorch marks where blasts went off (kept for the wave), and a soft contact shadow under every bot, vehicle and drone, fading
        // as it rises (the report, items 4 and 6): blended discs on the table, no shadow map.
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        gl.depth_mask(false);
        for s in self.feel.borrow().scorches.iter().filter(|s| near2(s.x, s.z)) {
            let col = if s.nuke { [0.10, 0.12, 0.04] } else { [0.06, 0.05, 0.04] };
            self.draw_disc(gl, s.x, s.z, s.r.min(45.0), col, 0.35, 0.12);
        }
        for b in bots.iter().filter(|b| !(garage && b.is_player) && near2(b.pos[0], b.pos[2])) {
            let h = (b.pos[1] - b.drop).max(0.0);
            let fade = (1.0 - h / 70.0).clamp(0.0, 1.0);
            if fade > 0.02 {
                self.draw_disc(gl, b.pos[0], b.pos[2], 12.5 * b.scale * (1.0 + h / 90.0), [0.0, 0.0, 0.0], 0.30 * fade * (1.0 - 0.6 * b.ghost), 0.2);
            }
        }
        for v in snap.vehicles.iter().filter(|v| v.active() && near2(v.pos[0], v.pos[2])) {
            let fade = (1.0 - v.pos[1] / 90.0).clamp(0.15, 1.0);
            self.draw_disc(gl, v.pos[0], v.pos[2], crate::vehiclemodels::radius(v.kind) * 0.9, [0.0, 0.0, 0.0], 0.4 * fade, 0.22);
        }
        for d in snap.drones.iter().filter(|d| d.alive() && near2(d.pos[0], d.pos[2])) {
            let fade = (1.0 - d.pos[1] / 80.0).clamp(0.15, 1.0);
            self.draw_disc(gl, d.pos[0], d.pos[2], crate::dronemodels::radius(d.kind) * 0.8, [0.0, 0.0, 0.0], 0.35 * fade, 0.22);
        }
        // A boss winding up (the report, item 13): a vermillion warning on the table that fills as the countdown runs. The ring of fire: a
        // disc under the boss; the charge: a lane to the player, locked 0.4 s before it goes; reinforcements: circles where they will stand.
        if let Some((mv, pct)) = snap.game.boss_tell {
            let p = pct as f32 / 100.0;
            let boss = snap.mechs.iter().skip(1).filter(|m| m.team != 0 && !m.dead).max_by(|a, b| a.s().total_cmp(&b.s())).filter(|m| m.s() > 1.2);
            if let (Some(b), Some(me)) = (boss, snap.mechs.first()) {
                let verm = [1.0, 0.30, 0.10];
                let pulse = 0.75 + 0.25 * (snap.tick as f32 * 0.5).sin();
                match pixbots_sim::boss::Move::from_index(mv) {
                    Some(pixbots_sim::boss::Move::Ring) => {
                        let r = 60.0 * b.s().min(3.0);
                        self.draw_disc(gl, b.pos[0], b.pos[2], r, verm, 0.18 * pulse, 0.3);
                        self.draw_disc(gl, b.pos[0], b.pos[2], r * p.max(0.05), verm, 0.45, 0.32);
                    }
                    Some(pixbots_sim::boss::Move::Charge) => {
                        // the lane is the sim's own: the boss runs exactly this
                        let l = snap.game.boss_lane.map_or([b.pos[0], b.pos[2], me.pos[0], me.pos[2]], |l| l.map(|v| v as f32 / 100.0));
                        let (from, to) = ([l[0], l[1]], [l[2], l[3]]);
                        let (dx, dz) = (to[0] - from[0], to[1] - from[1]);
                        let len = dx.hypot(dz).max(1.0);
                        let width = 16.0 * b.s().min(3.0);
                        let steps = (len / (width * 0.7)).ceil().min(60.0) as u32;
                        for k in 0..=steps {
                            let f = k as f32 / steps.max(1) as f32;
                            let a = if f <= p { 0.42 } else { 0.16 * pulse };
                            self.draw_disc(gl, from[0] + dx * f, from[1] + dz * f, width * 0.6, verm, a, 0.3);
                        }
                    }
                    Some(pixbots_sim::boss::Move::Summon) => {
                        for side in [-1.0f32, 1.0] {
                            let x = b.pos[0] + side * 30.0 * b.s().min(3.0);
                            self.draw_disc(gl, x, b.pos[2], 16.0, verm, 0.15 + 0.3 * p, 0.3);
                        }
                    }
                    None => {}
                }
            }
        }
        gl.depth_mask(true);
        gl.disable(glow::BLEND);
    }

    /// The bots and their slanted shadows.
    fn draw_bots(&self, pass: &Pass) {
        let Pass { gl, eye, bots, hide_first, garage, .. } = *pass;
        let floor = self.look.get().0.floor();
        // The bots: the real hex-block meshes, each at its own pose (legs with the leg yaw, everything else with the torso yaw); wrecks dark.
        let bot_cull2 = (VIEW_DISTANCE + 40.0) * (VIEW_DISTANCE + 40.0);
        // First every bot's shadow: the same meshes flattened onto the table along the light. The darker-wins blend keeps a shadow one even tone
        // however many plates overlap in it, which costs no shadow map and no stencil.
        let ground = Mat4::from_cols(
            glam::Vec4::new(1.0, 0.0, 0.0, 0.0),
            glam::Vec4::new(SHADOW_SLANT.0, 0.0, SHADOW_SLANT.1, 0.0),
            glam::Vec4::new(0.0, 0.0, 1.0, 0.0),
            glam::Vec4::new(0.0, 0.16, 0.0, 1.0),
        );
        for (shadow, b) in bots.iter().map(|b| (true, b)).chain(bots.iter().map(|b| (false, b))) {
            if shadow && (garage || b.ghost > 0.3 || b.roll > 0.001) {
                continue;
            }
            if (hide_first && b.is_player) || (b.pos[0] - eye.x).powi(2) + (b.pos[2] - eye.z).powi(2) > bot_cull2 {
                continue;
            }
            if let (true, Some(roll)) = (b.is_player && b.roll > 0.001, b.gpu.roll.as_ref()) {
                // the plates lie flat at the authored size and shrink to the bot's size as they roll up
                self.draw_roll(gl, roll, b.roll, b.pos, b.roll_pick, b.scale + (1.0 - b.scale) * b.roll);
                continue;
            }
            let (ty, ly) = if garage && b.is_player { (0.0, 0.0) } else { (b.torso_yaw, b.leg_yaw) };
            let base = Mat4::from_translation(Vec3::new(b.pos[0], b.pos[1] - b.drop, b.pos[2])) * Mat4::from_scale(Vec3::splat(b.scale));
            let legs = base * Mat4::from_rotation_y(-ly);
            // it leans from the hips, the way it is going
            let posed = !(garage && b.is_player) && !b.dead && !b.toppled;
            let (recoil, lean) = if posed { (b.recoil, b.lean) } else { (0.0, (0.0, 0.0)) };
            let hip = b.gpu.parts.iter().find_map(|p| p.joints).map_or(0.0, |j| j.hip);
            let sway = Mat4::from_translation(Vec3::new(0.0, hip, 0.0))
                * Mat4::from_rotation_y(-ly)
                * Mat4::from_rotation_z(lean.0)
                * Mat4::from_rotation_x(lean.1)
                * Mat4::from_rotation_y(ly)
                * Mat4::from_translation(Vec3::new(0.0, -hip, 0.0));
            let torso = base * sway * Mat4::from_rotation_y(-ty) * Mat4::from_translation(Vec3::new(0.0, 0.0, 0.18 * recoil));
            let tint = if b.dead { [0.28, 0.27, 0.27] } else { [1.0, 1.0, 1.0] };
            gl.uniform_3_f32(self.u_color.as_ref(), tint[0], tint[1], tint[2]);
            gl.uniform_1_f32(self.u_flash.as_ref(), b.flash.clamp(0.0, 1.0));
            gl.uniform_1_f32(self.u_ghost.as_ref(), b.ghost.clamp(0.0, 1.0));
            gl.uniform_1_i32(self.u_kind.as_ref(), if shadow { 6 } else { 2 });
            if shadow {
                let c = floor.base.map(|c| c * 0.66);
                gl.uniform_3_f32(self.u_color.as_ref(), c[0], c[1], c[2]);
                gl.enable(glow::BLEND);
                gl.blend_equation(glow::MIN);
                gl.depth_mask(false);
            }
            for part in &b.gpu.parts {
                let crawling = b.toppled && !(garage && b.is_player);
                let model = if part.slot.is_leg() {
                    legs * Self::leg_pose(part, b, garage)
                } else if crawling {
                    // dragging itself along: the body rocks, and the arms reach ahead and pull, alternately (same phase the sim steps)
                    let rock = Mat4::from_translation(Vec3::new(0.0, 0.5 * b.gait.1 * (b.gait.0 * 2.0).sin(), 0.0));
                    match part.slot {
                        BodySlot::LeftArm | BodySlot::RightArm => {
                            let a = pixbots_sim::gait::crawl_arm_angle(b.gait.0, b.gait.1, part.slot == BodySlot::RightArm);
                            let p = Vec3::from(part.pivot);
                            torso * rock * Mat4::from_translation(p) * Mat4::from_rotation_x(a) * Mat4::from_translation(-p)
                        }
                        _ => torso * rock,
                    }
                } else if matches!(part.slot, BodySlot::LeftArm | BodySlot::RightArm) {
                    torso * Mat4::from_translation(Vec3::new(0.0, 0.0, 0.9 * recoil))
                } else {
                    torso
                };
                let model = if shadow { ground * model } else { model };
                gl.bind_vertex_array(Some(part.vao));
                gl.uniform_matrix_4_f32_slice(self.u_model.as_ref(), false, &model.to_cols_array());
                gl.draw_arrays(glow::TRIANGLES, 0, part.count);
            }
            if shadow {
                gl.blend_equation(glow::FUNC_ADD);
                gl.disable(glow::BLEND);
                gl.depth_mask(true);
            }
        }
    }

    /// Shots in the air: tracers, or what a packet is made of.
    fn draw_shots(&self, p: &Pass) {
        let Pass { gl, snap, time, .. } = *p;
        let near = |at: [f32; 3]| p.near(at);
        for sh in &snap.shots {
            if !near(sh.pos) {
                continue;
            }
            let v = Vec3::from(sh.vel);
            let dir = v.normalize_or_zero();
            if dir == Vec3::ZERO {
                continue;
            }
            let pos = Vec3::from(sh.pos);
            // every shot except a plain classic bullet is drawn as what it is made of (see `shotmodels`): the classic vortex, shell and warhead as a tiny black
            // hole, a missile and a bomb, and a packet's shot as every synergy in it, each as big as its share
            if sh.kind != 0 || sh.mix.iter().any(|m| *m > 0) {
                let seed = sh.pos[0] * 0.37 + sh.pos[2] * 0.91;
                let parts = crate::shotmodels::compose(&sh.mix, sh.kind, sh.kind == 3, sh.dmg, time, seed, sh.owner != 0);
                let aim = Mat4::from_translation(pos) * Mat4::from_quat(glam::Quat::from_rotation_arc(Vec3::NEG_Z, dir));
                for q in &parts {
                    let m = aim
                        * Mat4::from_translation(Vec3::from(q.c))
                        * Mat4::from_rotation_y(q.yaw)
                        * Mat4::from_rotation_z(q.roll)
                        * Mat4::from_scale(Vec3::from(q.size));
                    self.draw_box(gl, m, q.col, if q.glow { 3 } else { 0 });
                }
                continue;
            }
            match sh.kind {
                // kinetic: your shots are bright unlit tracers; enemy shots are matte, lit and a little fatter, so "shiny is mine, matte is danger".
                // A packet shot takes its element's colour and grows with its damage.
                _ if sh.owner != 0 => {
                    let len = 12.0;
                    let centre = pos - dir * (len * 0.5);
                    let girth = if sh.dmg > 0.0 { (sh.dmg / 30.0).sqrt().clamp(0.8, 2.4) } else { 1.0 };
                    let col = if sh.dmg > 0.0 { crate::garage::element_rgb(Some(sh.elem)).map(|c| c * 0.62) } else { [0.62, 0.22, 0.18] };
                    let m = Mat4::from_translation(centre)
                        * Mat4::from_quat(glam::Quat::from_rotation_arc(Vec3::NEG_Z, dir))
                        * Mat4::from_scale(Vec3::new(0.8 * girth, 0.8 * girth, len));
                    self.draw_box(gl, m, col, 0);
                }
                _ => {
                    let len = 14.0;
                    let centre = pos - dir * (len * 0.5);
                    let girth = if sh.dmg > 0.0 { (sh.dmg / 30.0).sqrt().clamp(0.8, 3.0) } else { 1.0 };
                    let col = if sh.dmg > 0.0 { crate::garage::element_rgb(Some(sh.elem)) } else { [1.0, 0.86, 0.45] };
                    let m = Mat4::from_translation(centre)
                        * Mat4::from_quat(glam::Quat::from_rotation_arc(Vec3::NEG_Z, dir))
                        * Mat4::from_scale(Vec3::new(0.45 * girth, 0.45 * girth, len));
                    self.draw_box(gl, m, col, 3);
                }
            }
        }
    }

    /// The companion drones.
    fn draw_drones(&self, p: &Pass) {
        let Pass { gl, snap, time, .. } = *p;
        let near = |at: [f32; 3]| p.near(at);
        // Companion drones (none unless `--drones`): little box models that bank toward where they are going
        for d in &snap.drones {
            if !d.alive() || !near(d.pos) {
                continue;
            }
            let base = Mat4::from_translation(Vec3::from(d.pos)) * Mat4::from_rotation_y(-d.yaw);
            for q in &crate::dronemodels::parts(d.kind, time + d.phase) {
                let m = base
                    * Mat4::from_translation(Vec3::from(q.c))
                    * Mat4::from_rotation_y(q.yaw)
                    * Mat4::from_rotation_z(q.roll)
                    * Mat4::from_scale(Vec3::from(q.size));
                self.draw_box(gl, m, q.col, if q.glow { 3 } else { 0 });
            }
        }
    }

    /// Vehicles, and the line a fighter-bomber is about to fly.
    fn draw_vehicles(&self, p: &Pass) {
        let Pass { gl, eye, snap, time, .. } = *p;
        let near = |at: [f32; 3]| p.near(at);
        // Vehicles (none unless `--vehicles`, or a power-up's air strike or gunship): box models like the drones's; a hit flashes one white
        for (vi, v) in snap.vehicles.iter().enumerate().filter(|(_, v)| v.active()) {
            if !near(v.pos) {
                continue;
            }
            if v.team == 0 {
                let sel = self.rts_selected.borrow().contains(&vi);
                if sel {
                    let r = v.kind.hull()[0].max(v.kind.stats().radius) + 6.0;
                    for k in 0..16u32 {
                        let a = k as f32 / 16.0 * std::f32::consts::TAU + time * 1.2;
                        self.draw_box(
                            gl,
                            Mat4::from_translation(Vec3::new(v.pos[0] + a.cos() * r, 0.8, v.pos[2] + a.sin() * r))
                                * Mat4::from_rotation_y(-a)
                                * Mat4::from_scale(Vec3::new(1.8, 0.6, 4.0)),
                            [0.25, 0.95, 0.65],
                            3,
                        );
                    }
                }
                if let Some([ox, oz]) = v.order_pos {
                    let col = if sel { [0.25, 1.0, 0.7] } else { [0.2, 0.65, 0.85] };
                    self.draw_box(
                        gl,
                        Mat4::from_translation(Vec3::new(ox, 1.5, oz)) * Mat4::from_rotation_y(time * 2.0) * Mat4::from_scale(Vec3::new(4.0, 3.0, 4.0)),
                        col,
                        3,
                    );
                }
            }
            // aircraft bank a little with their orbit, a fighter-bomber leans into its turn; a tank sits flat
            let bank = match v.kind {
                pixbots_sim::vehicle::VehicleKind::Helicopter => (time * 0.7 + v.phase).sin() * 0.08,
                pixbots_sim::vehicle::VehicleKind::Bomber => -(pixbots_sim::vehicle::wrap(v.aim - v.yaw) * 1.2).clamp(-0.6, 0.6),
                _ => 0.0,
            };
            let base = Mat4::from_translation(Vec3::from(v.pos)) * Mat4::from_rotation_y(-v.yaw) * Mat4::from_rotation_z(bank);
            for q in &crate::vehiclemodels::parts(v, time + v.phase) {
                let m = base
                    * Mat4::from_translation(Vec3::from(q.c))
                    * Mat4::from_rotation_y(q.yaw)
                    * Mat4::from_rotation_z(q.roll)
                    * Mat4::from_scale(Vec3::from(q.size));
                self.draw_box(gl, m, q.col, if q.glow { 3 } else { 0 });
            }
            // how hurt it is (2026-11-28, the user: no way to tell how damaged a carrier is): weak spots pulse amber, smoke rises from a
            // damaged one and fire from a wrecked one, and a bar over it shows what is left
            if v.team != 0 {
                let pulse = 0.55 + 0.45 * (time * 5.0 + v.phase).sin().abs();
                for (c, r) in v.weak_points() {
                    let size = (r * 0.55).clamp(1.2, 5.0);
                    self.draw_box(
                        gl,
                        Mat4::from_translation(Vec3::from(c)) * Mat4::from_rotation_y(time * 2.0) * Mat4::from_scale(Vec3::splat(size)),
                        [1.0 * pulse, 0.62 * pulse, 0.12 * pulse],
                        3,
                    );
                }
            }
            let frac = if v.max_hp > 0.0 { (v.hp / v.max_hp).clamp(0.0, 1.0) } else { 1.0 };
            let top = v.pos[1] + if v.kind.naval() { 18.0 } else { 7.0 };
            let span = if v.kind.naval() { v.kind.hull()[0] * 0.5 } else { v.kind.stats().radius };
            if frac < 0.6 {
                let n = if frac < 0.3 { 8 } else { 5 };
                for k in 0..n {
                    let ph = (time * 0.45 + k as f32 / n as f32 + v.phase).fract();
                    let off = ((k as f32 * 2.3).sin() * span * 0.5, (k as f32 * 1.7).cos() * span * 0.3);
                    let at = Vec3::new(v.pos[0] + off.0, top + ph * 22.0, v.pos[2] + off.1);
                    let g = 0.18 + 0.2 * ph;
                    self.draw_box(
                        gl,
                        Mat4::from_translation(at) * Mat4::from_rotation_y(ph * 3.0) * Mat4::from_scale(Vec3::splat(2.0 + ph * 6.0)),
                        [g, g, g],
                        0,
                    );
                }
            }
            if frac < 0.3 {
                for k in 0..4 {
                    let fl = 0.6 + 0.4 * (time * 17.0 + k as f32 * 1.9).sin().abs();
                    let at = Vec3::new(v.pos[0] + (k as f32 * 2.9).sin() * span * 0.4, top - 2.0 + fl * 2.0, v.pos[2] + (k as f32 * 1.3).cos() * span * 0.3);
                    self.draw_box(gl, Mat4::from_translation(at) * Mat4::from_scale(Vec3::new(2.2, 3.5 * fl, 2.2)), [1.0, 0.45 * fl, 0.08], 3);
                }
            }
            if v.team != 0 && frac < 0.999 {
                let face = (eye.x - v.pos[0]).atan2(eye.z - v.pos[2]);
                let w = (span * 1.2).clamp(10.0, 40.0);
                let bar = Mat4::from_translation(Vec3::new(v.pos[0], top + 8.0, v.pos[2])) * Mat4::from_rotation_y(face);
                self.draw_box(gl, bar * Mat4::from_scale(Vec3::new(w + 0.8, 1.6, 0.4)), [0.08, 0.08, 0.1], 3);
                let col = if frac > 0.6 {
                    [0.3, 1.0, 0.4]
                } else if frac > 0.3 {
                    [1.0, 0.85, 0.2]
                } else {
                    [1.0, 0.25, 0.15]
                };
                self.draw_box(
                    gl,
                    bar * Mat4::from_translation(Vec3::new(-w * 0.5 * (1.0 - frac), 0.0, 0.25)) * Mat4::from_scale(Vec3::new(w * frac, 1.0, 0.4)),
                    col,
                    3,
                );
            }
        }
        // A fighter-bomber's line, from a moment before it comes until it has gone: flashing dashes along the table (red: the enemy's, blue: yours)
        for v in snap.vehicles.iter().filter(|v| v.kind == pixbots_sim::vehicle::VehicleKind::Bomber && v.alive && (v.warning() || v.active())) {
            let f = pixbots_sim::vehicle::forward(v.yaw);
            let col = if v.team != 0 { [1.0, 0.22, 0.10] } else { [0.30, 0.62, 1.0] };
            let pulse = 0.45 + 0.4 * (time * 8.0).sin().abs();
            let side = [-f[1], f[0]];
            let half = 16.0; // half the width of the stick of bombs
            for k in 0..120 {
                let d = k as f32 * 12.0;
                let mid = [v.pos[0] + f[0] * d, v.pos[2] + f[1] * d];
                if mid[0].abs() > snap.extents[0] || mid[1].abs() > snap.extents[1] || !near([mid[0], 0.0, mid[1]]) {
                    continue;
                }
                // the lane's two edges: thin dashes
                for s in [-1.0f32, 1.0] {
                    let at = Vec3::new(mid[0] + side[0] * half * s, 0.6, mid[1] + side[1] * half * s);
                    self.draw_box(
                        gl,
                        Mat4::from_translation(at) * Mat4::from_rotation_y(-v.yaw) * Mat4::from_scale(Vec3::new(1.1, 0.3, 6.0)),
                        col.map(|c| c * pulse),
                        3,
                    );
                }
                // a chevron every fourth dash, pointing the way it flies
                if k % 4 == 0 {
                    for s in [-1.0f32, 1.0] {
                        let at = Vec3::new(mid[0] + side[0] * 2.6 * s - f[0] * 2.0, 0.6, mid[1] + side[1] * 2.6 * s - f[1] * 2.0);
                        self.draw_box(
                            gl,
                            Mat4::from_translation(at) * Mat4::from_rotation_y(-v.yaw + s * 0.7) * Mat4::from_scale(Vec3::new(1.0, 0.3, 6.0)),
                            col.map(|c| c * pulse * 0.8),
                            3,
                        );
                    }
                }
            }
        }
    }

    /// Power-ups lying on the table.
    fn draw_power_ups(&self, p: &Pass) {
        let Pass { gl, snap, time, .. } = *p;
        let near = |at: [f32; 3]| p.near(at);
        // Power-ups on the table: a spinning glowing cube in its colour and a beam of light above it, blinking in its last seconds
        for d in &snap.powers.drops {
            if !near(d.pos) {
                continue;
            }
            let left = pixbots_sim::powerup::DROP_LIFE - d.age;
            if left < 8.0 && (time * 6.0).sin() < 0.0 {
                continue;
            }
            let c = d.kind.colour();
            let bob = (time * 3.0 + d.pos[0] * 0.1).sin() * 1.5;
            let spin = Mat4::from_rotation_y(time * 2.0) * Mat4::from_rotation_x(0.6) * Mat4::from_rotation_z(0.6);
            self.draw_box(gl, Mat4::from_translation(Vec3::new(d.pos[0], 7.0 + bob, d.pos[2])) * spin * Mat4::from_scale(Vec3::splat(5.0)), c, 3);
            self.draw_box(gl, Mat4::from_translation(Vec3::new(d.pos[0], 7.0 + bob, d.pos[2])) * spin * Mat4::from_scale(Vec3::splat(2.6)), [1.0, 1.0, 1.0], 3);
            self.draw_box(gl, Mat4::from_translation(Vec3::new(d.pos[0], 40.0, d.pos[2])) * Mat4::from_scale(Vec3::new(0.9, 70.0, 0.9)), c.map(|v| v * 0.7), 3);
        }
    }

    /// The Tractor Beam and Lance beams.
    fn draw_beams(&self, p: &Pass) {
        let Pass { gl, snap, time, .. } = *p;
        // (smoke clouds are drawn as a haze in the final pass: `post.rs`, LensKind::Smoke)
        // a Mythic Tractor Beam's line to the bot it is drawing in: a thin violet ray
        if let Some((a, b)) = snap.tractor {
            let (a, b) = (Vec3::from(a), Vec3::from(b));
            let d = b - a;
            if d.length() > 1.0 {
                let turn = Mat4::from_quat(glam::Quat::from_rotation_arc(Vec3::Z, d.normalize()));
                let w = 0.6 + 0.25 * (time * 18.0).sin().abs();
                self.draw_box(gl, Mat4::from_translation(a + d * 0.5) * turn * Mat4::from_scale(Vec3::new(w, w, d.length())), [0.6, 0.35, 1.0], 3);
            }
        }
        // Lance beams: a white-hot core in a cyan sheath, thinning as they fade
        for l in &snap.lances {
            let (a, b) = (Vec3::from(l.from), Vec3::from(l.to));
            let d = b - a;
            let len = d.length();
            if len < 1.0 {
                continue;
            }
            let k = (l.ttl / pixbots_sim::weapons::LANCE_FX).clamp(0.0, 1.0);
            let turn = Mat4::from_quat(glam::Quat::from_rotation_arc(Vec3::Z, d / len));
            let mid = Mat4::from_translation(a + d * 0.5) * turn;
            self.draw_box(gl, mid * Mat4::from_scale(Vec3::new(3.2 * k, 3.2 * k, len)), [0.3 * k, 0.8 * k, 1.0 * k], 3);
            self.draw_box(gl, mid * Mat4::from_scale(Vec3::new(1.2 * k + 0.2, 1.2 * k + 0.2, len)), [1.0, 1.0, 1.0], 3);
        }
    }

    /// The sea's moving crests.
    fn draw_water(&self, pass: &Pass) {
        let Pass { gl, eye, snap, time, .. } = *pass;
        // the sea moves: pale wave crests drift across every water tile with the swell and wrap round inside it (the painted ones stay)
        for (n, w) in snap.terrain.iter().filter(|p| p.class == pixbots_sim::terrain::Class::Water).enumerate() {
            if (w.centre[0] - eye.x).powi(2) + (w.centre[2] - eye.z).powi(2) > VIEW_DISTANCE * VIEW_DISTANCE {
                continue;
            }
            let (hx, hz) = (w.half[0], w.half[2]);
            for k in 0..4u32 {
                let seed = ((n as u32).wrapping_mul(2654435761) ^ k.wrapping_mul(40503)) % 1000;
                let f = seed as f32 / 1000.0;
                let len = hx * (0.18 + 0.2 * f);
                let run = (hx * 2.0 - len).max(1.0);
                let x = w.centre[0] - hx + len * 0.5 + ((time * (3.0 + 2.0 * f) + f * run) % run);
                let z = w.centre[2] - hz * 0.85 + (k as f32 + 0.5) / 4.0 * hz * 1.7;
                let bob = 0.05 * (time * 1.7 + f * 6.0).sin();
                self.draw_box(gl, Mat4::from_translation(Vec3::new(x, 0.78 + bob, z)) * Mat4::from_scale(Vec3::new(len, 0.1, 0.9)), [0.72, 0.86, 0.94], 0);
            }
        }
    }

    /// What lingers: a Lance's residue, an Orbiting Array's dome and standing vortices.
    fn draw_energy(&self, p: &Pass) {
        let Pass { gl, snap, time, .. } = *p;
        let near = |at: [f32; 3]| p.near(at);
        // a Lance's residue: a faint cyan seam along the beam's line, fading
        for (a, b, left) in &snap.residue {
            let (a, b) = (Vec3::from(*a), Vec3::from(*b));
            let d = b - a;
            if d.length() < 1.0 {
                continue;
            }
            let k = (left / pixbots_sim::weapons::RESIDUE_SECONDS).clamp(0.0, 1.0);
            let turn = Mat4::from_quat(glam::Quat::from_rotation_arc(Vec3::Z, d.normalize()));
            let w = 0.5 + 0.3 * (time * 9.0).sin().abs() * k;
            self.draw_box(
                gl,
                Mat4::from_translation(a + d * 0.5) * turn * Mat4::from_scale(Vec3::new(w, w, d.length())),
                [0.15 * k + 0.05, 0.45 * k + 0.05, 0.6 * k + 0.08],
                3,
            );
        }
        // an Orbiting Array's dome: small, dull pellets (lit, never glowing) faintly tinted by their element, so a full dome stays out of the way
        for o in &snap.orbs {
            let c = crate::garage::element_rgb(Some(o.elem));
            let g = [0.55 + c[0] * 0.15, 0.55 + c[1] * 0.15, 0.58 + c[2] * 0.15];
            let spin = Mat4::from_rotation_y(time * 1.5 + o.slot as f32) * Mat4::from_rotation_x(time + o.slot as f32 * 0.7);
            let grow = (o.age / 0.4).clamp(0.2, 1.0); // a new one swells into place
            self.draw_box(gl, Mat4::from_translation(Vec3::from(o.pos)) * spin * Mat4::from_scale(Vec3::splat(0.9 * grow)), g, 0);
        }
        // Standing vortices: a dark core, and motes spiralling in and round.
        for f in &snap.fields {
            if !near(f.pos) {
                continue;
            }
            let c = Vec3::from(f.pos);
            let fade = (f.ttl / 0.6).clamp(0.0, 1.0);
            let spin = |t: f32| Mat4::from_rotation_y(time * t) * Mat4::from_rotation_z(time * t * 0.6);
            // a small dark core only (it used to be a box bigger than a bot, hiding whatever was behind it): the lens in the final pass draws the rest
            self.draw_box(gl, Mat4::from_translation(c) * spin(2.0) * Mat4::from_scale(Vec3::splat(f.radius * 0.06 * fade)), [0.03, 0.01, 0.06], 3);
            for n in 0..18u32 {
                let k = n as f32 / 18.0;
                let a = time * (1.6 + 1.4 * ((n * 7) % 5) as f32 / 5.0) + k * std::f32::consts::TAU * 3.0;
                let r = f.radius * (0.3 + 0.7 * ((n * 11) % 18) as f32 / 18.0) * fade;
                let y = ((n * 5) % 9) as f32 - 4.0;
                self.draw_box(
                    gl,
                    Mat4::from_translation(c + Vec3::new(a.cos() * r, y * 1.6, a.sin() * r)) * spin(5.0) * Mat4::from_scale(Vec3::splat(0.9 * fade)),
                    [0.65, 0.45, 1.0],
                    3,
                );
            }
        }
    }

    /// Mortar and battleship shells, and where the next salvo would land.
    fn draw_artillery(&self, p: &Pass) {
        let Pass { gl, snap, time, .. } = *p;
        let near = |at: [f32; 3]| p.near(at);
        // Mortar shells: a ring on the ground marking where each will land (it tightens and brightens as the shell comes down).
        for (at, progress) in &snap.mortars {
            if !near(*at) {
                continue;
            }
            let r = pixbots_sim::WeaponKind::Explosive.stats().radius * 0.55 * (1.2 - 0.3 * progress);
            let glow = 0.4 + 0.6 * progress;
            for n in 0..20u32 {
                let a = n as f32 / 20.0 * std::f32::consts::TAU + time * 0.5;
                self.draw_box(
                    gl,
                    Mat4::from_translation(Vec3::new(at[0] + a.cos() * r, 0.6, at[2] + a.sin() * r))
                        * Mat4::from_rotation_y(-a)
                        * Mat4::from_scale(Vec3::new(1.2, 0.5, 4.0)),
                    [1.0 * glow, 0.35 * glow, 0.1 * glow],
                    3,
                );
            }
            // the shell itself, on its way down
            self.draw_box(
                gl,
                Mat4::from_translation(Vec3::new(at[0], 90.0 * (1.0 - progress) * (1.0 - progress) + 2.0, at[2])) * Mat4::from_scale(Vec3::splat(2.2)),
                [0.9, 0.6, 0.2],
                3,
            );
        }
        // Battleship salvos: fire and smoke at the muzzle, a glowing shell riding a high arc with its trail, a ring where it will land.
        for &(from, to, age, total, side) in &snap.shells {
            if age < 0.0 {
                continue;
            }
            let (from, to) = (Vec3::from(from), Vec3::from(to));
            let flat = Vec3::new(to.x - from.x, 0.0, to.z - from.z);
            let height = flat.length() * 0.2;
            let along = |t: f32| {
                let t = t.clamp(0.0, 1.0);
                from.lerp(to, t) + Vec3::Y * (4.0 * height * t * (1.0 - t))
            };
            let dir = flat.normalize_or_zero();
            if age < 0.28 {
                let k = 1.0 - age / 0.28;
                for n in 0..4 {
                    let size = (9.0 - n as f32 * 1.6) * (0.5 + k);
                    let rot = Mat4::from_rotation_y(n as f32 * 0.8) * Mat4::from_rotation_z(n as f32 * 0.6);
                    self.draw_box(
                        gl,
                        Mat4::from_translation(from + dir * (n as f32 * 5.0)) * rot * Mat4::from_scale(Vec3::splat(size)),
                        [1.0, 0.85 - n as f32 * 0.14, 0.4 - n as f32 * 0.08],
                        3,
                    );
                }
            }
            if age < 1.4 {
                let k = age / 1.4;
                for n in 0..5 {
                    let drift = dir * (6.0 + n as f32 * 4.0 + k * 9.0) + Vec3::Y * (k * (4.0 + n as f32));
                    let size = (2.5 + k * 6.0) * (1.0 - k * k);
                    let grey = 0.55 - 0.05 * n as f32;
                    self.draw_box(
                        gl,
                        Mat4::from_translation(from + drift) * Mat4::from_rotation_y(n as f32 * 1.3 + k) * Mat4::from_scale(Vec3::splat(size)),
                        [grey, grey, grey * 0.95],
                        0,
                    );
                }
            }
            let t = age / total;
            for n in 0..10 {
                let back = t - n as f32 * 0.014;
                if back < 0.0 {
                    break;
                }
                let fade = 1.0 - n as f32 * 0.09;
                let size = if n == 0 { 4.0 } else { 2.2 * fade };
                self.draw_box(
                    gl,
                    Mat4::from_translation(along(back)) * Mat4::from_rotation_y(time * 6.0) * Mat4::from_scale(Vec3::splat(size)),
                    [1.0 * fade, 0.7 * fade * fade, 0.25 * fade * fade],
                    3,
                );
            }
            let col = if side == 0 { [0.3, 0.75, 1.0] } else { [1.0, 0.25, 0.1] };
            let r = 26.0 - 8.0 * t;
            for n in 0..18u32 {
                let a = n as f32 / 18.0 * std::f32::consts::TAU;
                self.draw_box(
                    gl,
                    Mat4::from_translation(Vec3::new(to.x + a.cos() * r, 0.6, to.z + a.sin() * r))
                        * Mat4::from_rotation_y(-a)
                        * Mat4::from_scale(Vec3::new(1.2, 0.5, 4.0)),
                    col,
                    3,
                );
            }
        }
        // the piloted battery's fall of shot: a ring and cross where the next salvo would land
        if let Some(m) = snap.gun_mark {
            for n in 0..24u32 {
                let a = n as f32 / 24.0 * std::f32::consts::TAU;
                self.draw_box(
                    gl,
                    Mat4::from_translation(Vec3::new(m[0] + a.cos() * 22.0, 0.8, m[1] + a.sin() * 22.0))
                        * Mat4::from_rotation_y(-a)
                        * Mat4::from_scale(Vec3::new(1.4, 0.6, 3.6)),
                    [1.0, 0.9, 0.3],
                    3,
                );
            }
            for size in [Vec3::new(16.0, 0.6, 1.4), Vec3::new(1.4, 0.6, 16.0)] {
                self.draw_box(gl, Mat4::from_translation(Vec3::new(m[0], 0.8, m[1])) * Mat4::from_scale(size), [1.0, 0.9, 0.3], 3);
            }
        }
    }

    /// Capture rings, vents, oil slicks, unexploded shells and the extraction marker.
    fn draw_ground_features(&self, pass: &Pass) {
        let Pass { gl, snap, time, .. } = *pass;
        let near = |at: [f32; 3]| pass.near(at);
        // Capture rings: a ring of posts on the ground in the buff's colour, brighter round the part already held, and a light beam above.
        for z in snap.zones.iter().filter(|z| near([z.centre[0], 0.0, z.centre[1]])) {
            let col = if z.owner == pixbots_sim::zones::ZoneOwner::Enemy { [1.0, 0.2, 0.18] } else { zone_rgb(z.buff) };
            let p = if z.owner == pixbots_sim::zones::ZoneOwner::Enemy { 1.0 } else { z.progress.max(z.enemy_progress) };
            let n = 40u32;
            for k in 0..n {
                let f = k as f32 / n as f32;
                let a = f * std::f32::consts::TAU;
                let lit = if f < p { 1.0 } else { 0.62 };
                self.draw_box(
                    gl,
                    Mat4::from_translation(Vec3::new(z.centre[0] + a.cos() * z.radius, 0.8, z.centre[1] + a.sin() * z.radius))
                        * Mat4::from_rotation_y(-a)
                        * Mat4::from_scale(Vec3::new(2.4, 1.0 + 3.0 * lit, 6.0)),
                    [col[0] * lit, col[1] * lit, col[2] * lit],
                    3,
                );
            }
            let beam = 0.8 + 0.2 * (time * 2.0).sin();
            self.draw_box(
                gl,
                Mat4::from_translation(Vec3::new(z.centre[0], 60.0, z.centre[1])) * Mat4::from_scale(Vec3::new(2.0, 120.0, 2.0)),
                [col[0] * beam, col[1] * beam, col[2] * beam],
                3,
            );
        }
        // Ground vents: a dark crack always; a ring closing in while it warns; a bright column while it bursts.
        for v in snap.vents.iter().filter(|v| near([v.pos[0], 0.0, v.pos[1]])) {
            use pixbots_sim::vents::{Phase, VentKind};
            let (hot, cool) = match v.kind {
                VentKind::Lava => ([1.0, 0.45, 0.1], [0.25, 0.08, 0.04]),
                VentKind::Geyser => ([0.85, 0.93, 1.0], [0.12, 0.16, 0.2]),
            };
            self.draw_box(gl, Mat4::from_translation(Vec3::new(v.pos[0], 0.3, v.pos[1])) * Mat4::from_scale(Vec3::new(14.0, 0.8, 14.0)), hot_dim(hot, cool), 0);
            let r = v.kind.radius();
            match v.phase {
                Phase::Idle => {}
                Phase::Telegraph => {
                    let t = 1.0 - (v.timer / v.kind.telegraph()).clamp(0.0, 1.0);
                    for k in 0..24u32 {
                        let a = k as f32 / 24.0 * std::f32::consts::TAU;
                        let rr = r * (1.0 - 0.3 * t);
                        self.draw_box(
                            gl,
                            Mat4::from_translation(Vec3::new(v.pos[0] + a.cos() * rr, 0.6, v.pos[1] + a.sin() * rr))
                                * Mat4::from_rotation_y(-a)
                                * Mat4::from_scale(Vec3::new(1.2, 0.8 + 1.5 * t, 4.0)),
                            [hot[0] * (0.4 + 0.6 * t), hot[1] * (0.4 + 0.6 * t), hot[2] * (0.4 + 0.6 * t)],
                            3,
                        );
                    }
                }
                Phase::Burst => {
                    let f = (v.timer / v.kind.burst()).clamp(0.0, 1.0);
                    self.draw_box(
                        gl,
                        Mat4::from_translation(Vec3::new(v.pos[0], 30.0 * f + 4.0, v.pos[1])) * Mat4::from_scale(Vec3::new(r * 1.4, 60.0 * f + 8.0, r * 1.4)),
                        [hot[0] * (0.5 + 0.5 * f), hot[1] * (0.5 + 0.5 * f), hot[2] * (0.5 + 0.5 * f)],
                        3,
                    );
                }
            }
        }
        // Oil slicks (dark pools, flaming while lit) and unexploded shells (half buried; red and pulsing once the fuse is lit).
        for sl in snap.ground.slicks.iter().filter(|s| near([s.pos[0], 0.0, s.pos[1]])) {
            let r = pixbots_sim::ground::SLICK_RADIUS;
            if sl.burning > 0.0 {
                for k in 0..16u32 {
                    let a = k as f32 / 16.0 * std::f32::consts::TAU + time;
                    let flick = 0.6 + 0.4 * (time * 9.0 + k as f32 * 1.7).sin();
                    self.draw_box(
                        gl,
                        Mat4::from_translation(Vec3::new(sl.pos[0] + a.cos() * r * 0.8, 2.0 + 3.0 * flick, sl.pos[1] + a.sin() * r * 0.8))
                            * Mat4::from_scale(Vec3::new(3.0, 5.0 * flick + 2.0, 3.0)),
                        [1.0 * flick, 0.45 * flick, 0.1],
                        3,
                    );
                }
            }
            self.draw_box(
                gl,
                Mat4::from_translation(Vec3::new(sl.pos[0], 0.25, sl.pos[1])) * Mat4::from_scale(Vec3::new(r * 2.0, 0.5, r * 2.0)),
                if sl.burning > 0.0 { [0.35, 0.12, 0.05] } else { [0.05, 0.05, 0.07] },
                0,
            );
        }
        for o in snap.ground.ordnance.iter().filter(|o| !o.exploded && near([o.pos[0], 0.0, o.pos[1]])) {
            let lit = o.fuse >= 0.0;
            let pulse = if lit { 0.5 + 0.5 * (time * 30.0).sin() } else { 0.0 };
            self.draw_box(
                gl,
                Mat4::from_translation(Vec3::new(o.pos[0], 2.0, o.pos[1])) * Mat4::from_rotation_z(0.5) * Mat4::from_scale(Vec3::new(5.0, 4.0, 12.0)),
                [0.3 + 0.7 * pulse, 0.32 * (1.0 - pulse), 0.2 * (1.0 - pulse)],
                0,
            );
        }
        // The extraction marker: a green ring of posts and a tall beam.
        if let Some(mk) = snap.extraction.and_then(|e| e.marker) {
            for k in 0..40u32 {
                let a = k as f32 / 40.0 * std::f32::consts::TAU;
                self.draw_box(
                    gl,
                    Mat4::from_translation(Vec3::new(
                        mk[0] + a.cos() * pixbots_sim::extraction::MARKER_RADIUS,
                        0.8,
                        mk[1] + a.sin() * pixbots_sim::extraction::MARKER_RADIUS,
                    )) * Mat4::from_rotation_y(-a)
                        * Mat4::from_scale(Vec3::new(1.6, 4.0, 4.0)),
                    [0.2, 1.0, 0.4],
                    3,
                );
            }
            let beam = 0.8 + 0.2 * (time * 3.0).sin();
            self.draw_box(
                gl,
                Mat4::from_translation(Vec3::new(mk[0], 80.0, mk[1])) * Mat4::from_scale(Vec3::new(2.5, 160.0, 2.5)),
                [0.2 * beam, 1.0 * beam, 0.4 * beam],
                3,
            );
        }
    }

    /// Loot on the table.
    fn draw_loot(&self, pass: &Pass) {
        let Pass { gl, snap, time, .. } = *pass;
        let near = |at: [f32; 3]| pass.near(at);
        // Loot on the table: a spinning, bobbing cube in its rarity colour (parts are bigger); Rare and up get a light beam.
        for pk in snap.pickups.iter().filter(|p| near(p.pos)) {
            let rar = pk.drop.rarity();
            let col = crate::hud::rarity_rgb(rar);
            let part = matches!(pk.drop, pixbots_sim::LootDrop::Component(_));
            let size = if part { 4.2 } else { 2.8 };
            let pop = (pk.age / 0.35).min(1.0);
            let hop = (1.0 - pop) * (1.0 - pop) * 9.0; // a little toss when it drops
            let y = 3.2 + hop + (time * 2.2 + pk.pos[0] * 0.3).sin() * 0.5;
            let c = Vec3::new(pk.pos[0], y, pk.pos[2]);
            self.draw_box(
                gl,
                Mat4::from_translation(c)
                    * Mat4::from_rotation_y(time * 1.6)
                    * Mat4::from_rotation_x(0.5)
                    * Mat4::from_scale(Vec3::splat(size * (0.4 + 0.6 * pop))),
                col,
                if rar >= 2 { 3 } else { 0 },
            );
            if rar >= 2 {
                let beam = 10.0 + 6.0 * (rar - 2) as f32;
                self.draw_box(
                    gl,
                    Mat4::from_translation(Vec3::new(pk.pos[0], beam * 0.5, pk.pos[2])) * Mat4::from_scale(Vec3::new(0.5, beam, 0.5)),
                    [col[0] * 0.8, col[1] * 0.8, col[2] * 0.8],
                    3,
                );
            }
        }
    }

    /// Blasts, flashes, debris, rubble, smoke and sparks.
    fn draw_effects(&self, pass: &Pass) {
        let Pass { gl, eye, fx, .. } = *pass;
        let near = |at: [f32; 3]| pass.near(at);
        // Blasts: a fireball (three crossed cubes read as a sphere) fading from white through orange to dark, and for a blast wider than
        // the fireball may be drawn, a shockwave ring on the ground at its true reach (`blast_look`). A solid shell hundreds of metres wide
        // used to swallow the camera and fill the screen with one orange face (a nuke bursting near the player, 2026-11-26).
        for b in fx.blasts.iter().filter(|b| near(b.pos)) {
            let t = (b.age / b.life).clamp(0.0, 1.0);
            let e = 1.0 - (1.0 - t) * (1.0 - t);
            let r = b.radius * (0.15 + 0.85 * e);
            let col = if t < 0.25 {
                [1.0, 0.95, 0.8]
            } else {
                let u = (t - 0.25) / 0.75;
                [1.0 - 0.7 * u, 0.55 - 0.45 * u, 0.15 - 0.1 * u]
            };
            let cam = eye.distance(Vec3::from(b.pos));
            let (core, ring) = blast_look(r, cam);
            if let Some(c) = core {
                for (k, ang) in [0.0f32, 0.6, 1.2].iter().enumerate() {
                    let rot = Mat4::from_rotation_y(*ang) * Mat4::from_rotation_x(*ang * 0.8) * Mat4::from_rotation_z(k as f32 * 0.5);
                    self.draw_box(gl, Mat4::from_translation(Vec3::from(b.pos)) * rot * Mat4::from_scale(Vec3::splat(c * 1.15)), col, 3);
                }
            }
            if let Some(rr) = ring {
                let n = 40;
                let seg = rr * std::f32::consts::TAU / n as f32;
                for k in 0..n {
                    let a = k as f32 / n as f32 * std::f32::consts::TAU;
                    let p = Vec3::new(b.pos[0] + a.cos() * rr, 1.0, b.pos[2] + a.sin() * rr);
                    self.draw_box(
                        gl,
                        Mat4::from_translation(p) * Mat4::from_rotation_y(-a) * Mat4::from_scale(Vec3::new(1.6, 2.0 * (1.0 - t) + 0.4, seg * 1.05)),
                        col,
                        3,
                    );
                }
            }
        }
        for f in fx.flashes.iter().filter(|f| near(f.pos)) {
            let sc = f.size * Effects::flash_scale(f);
            self.draw_box(gl, Mat4::from_translation(Vec3::from(f.pos)) * Mat4::from_scale(Vec3::splat(sc)), [1.0, 0.75, 0.30], 3);
        }
        for d in fx.debris.iter().filter(|d| near(d.pos)) {
            let sc = d.size * Effects::debris_scale(d);
            self.draw_box(
                gl,
                Mat4::from_translation(Vec3::from(d.pos)) * Mat4::from_rotation_y(d.age * 4.0) * Mat4::from_scale(Vec3::splat(sc)),
                [0.55, 0.58, 0.64],
                0,
            );
        }
        for d in fx.rubble.iter().filter(|d| near(d.pos)) {
            // resting chunks, a little darker for the scorch, each turned its own way
            self.draw_box(
                gl,
                Mat4::from_translation(Vec3::from(d.pos)) * Mat4::from_rotation_y(d.pos[0] * 0.37 + d.pos[2] * 0.21) * Mat4::from_scale(Vec3::splat(d.size)),
                [0.40, 0.42, 0.46],
                0,
            );
        }
        for p in fx.smoke.iter().filter(|p| near(p.pos)) {
            let k = p.age / crate::effects::SMOKE_LIFE;
            let grey = 0.16 + 0.22 * k;
            self.draw_box(
                gl,
                Mat4::from_translation(Vec3::from(p.pos))
                    * Mat4::from_rotation_y(p.age * 1.7 + p.pos[0])
                    * Mat4::from_scale(Vec3::splat((0.7 + 1.5 * k) * (1.0 - k * k))),
                [grey; 3],
                0,
            );
        }
        for sp in fx.sparks.iter().filter(|sp| near(sp.pos)) {
            let sc = 0.6 * Effects::spark_scale(sp);
            self.draw_box(gl, Mat4::from_translation(Vec3::from(sp.pos)) * Mat4::from_scale(Vec3::splat(sc)), [1.0, 0.62, 0.22], 3);
        }
    }
}
