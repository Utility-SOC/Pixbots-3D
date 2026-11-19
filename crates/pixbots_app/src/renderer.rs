//! P0 renderer: one shader, one unit-cube mesh, drawn many times (floor grid, pillars, the mech). Enough to see motion and
//! check scale; instancing, the real bot builder and the fluorescent look come in later phases. Conventions:
//! +X right, +Y up, -Z forward, 1 unit = 1 m, positive yaw turns clockwise seen from above.

use crate::effects::Effects;
use glam::{Mat4, Vec3};
use std::cell::{Cell, RefCell};
use glow::HasContext;
use pixbots_sim::world::{TABLE_HALF_X, TABLE_HALF_Z};
use pixbots_sim::MAX_WEAPON_RANGE;
use crate::hud::{GameHud, Hud, HudFrame, HudTheme};
use pixbots_build::PartMesh;
use pixbots_build::BodySlot;
use pixbots_sim::{Pillar, Shot, Snapshot};

const VS: &str = r#"#version 330 core
layout(location=0) in vec3 aPos;
layout(location=1) in vec3 aNormal;
layout(location=2) in vec3 aColor;
uniform mat4 uViewProj;
uniform mat4 uModel;
out vec3 vN;
out vec3 vW;
out vec3 vC;
void main(){
    vC = aColor;
    vec4 w = uModel * vec4(aPos, 1.0);
    vW = w.xyz;
    vN = mat3(uModel) * aNormal;
    gl_Position = uViewProj * w;
}"#;

const FS: &str = r#"#version 330 core
in vec3 vN;
in vec3 vW;
in vec3 vC;
uniform vec3 uColor;
uniform int uKind;      // 0 = solid, 1 = floor grid, 2 = per-vertex colour (bot blocks), 3 = unlit (effects)
uniform vec3 uCam;
out vec4 oColor;
void main(){
    if (uKind == 3) { oColor = vec4(uColor, 1.0); return; }   // unlit (tracers, flashes, sparks)
    vec3 n = normalize(vN);
    // Fluorescent overhead: strong cool-white key from above, bright ambient, no hard shadows.
    float key = max(dot(n, normalize(vec3(0.15, 1.0, 0.25))), 0.0);
    vec3 base = (uKind == 2) ? vC * uColor : uColor;
    if (uKind == 1) {
        vec2 g = vW.xz / 20.0;
        vec2 f = abs(fract(g - 0.5) - 0.5) / max(fwidth(g), vec2(0.0001));
        float line = 1.0 - min(min(f.x, f.y), 1.0);
        base = mix(base, vec3(0.30, 0.42, 0.52), line * 0.7);
    }
    vec3 lit = base * (0.50 + 0.62 * key);
    float fog = clamp(length(vW - uCam) / 1400.0, 0.0, 1.0);
    lit = mix(lit, vec3(0.80, 0.88, 0.95), fog * 0.55);
    oColor = vec4(lit, 1.0);
}"#;

pub struct GpuPart {
    slot: BodySlot,
    vao: glow::VertexArray,
    _vbo: glow::Buffer,
    count: i32,
}

/// A bot's blocks, uploaded once (one draw call per body part).
pub struct GpuBot {
    parts: Vec<GpuPart>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CamMode {
    CenterBehind,
    RightLow,
    LeftLow,
    /// First person from the head, with the cockpit frame.
    FirstCockpit,
    /// First person from the head, no cockpit frame.
    FirstClear,
}

impl CamMode {
    pub fn next(self) -> CamMode {
        match self {
            CamMode::CenterBehind => CamMode::RightLow,
            CamMode::RightLow => CamMode::LeftLow,
            CamMode::LeftLow => CamMode::FirstCockpit,
            CamMode::FirstCockpit => CamMode::FirstClear,
            CamMode::FirstClear => CamMode::CenterBehind,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            CamMode::CenterBehind => "center behind",
            CamMode::RightLow => "right low",
            CamMode::LeftLow => "left low",
            CamMode::FirstCockpit => "first person (cockpit)",
            CamMode::FirstClear => "first person",
        }
    }
    pub fn is_first_person(self) -> bool {
        matches!(self, CamMode::FirstCockpit | CamMode::FirstClear)
    }
}

/// One bot to draw this frame: its uploaded blocks and its pose.
pub struct BotDraw<'a> {
    pub gpu: &'a GpuBot,
    pub pos: [f32; 3],
    pub torso_yaw: f32,
    pub leg_yaw: f32,
    /// A wreck: drawn dark.
    pub dead: bool,
    /// Metres the body has dropped now that its legs are gone (a toppled bot rests on the table).
    pub drop: f32,
    /// The player's own bot (hidden in first person, shown straight in the garage view).
    pub is_player: bool,
}

#[derive(Clone, Copy)]
pub enum View {
    /// Drive camera, one of the five MechWarrior-style views.
    Drive { cam: CamMode },
    /// Garage turntable: bot shown with straight legs and torso, camera orbiting by `orbit` radians.
    Garage { orbit: f32 },
    /// Free camera: orbit the bot by yaw/pitch (radians) at `dist` metres; the torso is not steered by the mouse.
    Free { yaw: f32, pitch: f32, dist: f32, focus: Option<[f32; 3]> },
}

/// Main camera vertical field of view, and the zoom window's (about 4x magnification).
/// Draw distance: everything within this of the camera is drawn (pillars, shots, effects), so projectiles stay visible for their whole
/// flight to the weapon's maximum range, with margin. The far plane is derived from this and the map size.
pub const VIEW_DISTANCE: f32 = MAX_WEAPON_RANGE * 1.6;
pub const MAIN_FOV: f32 = 65.0;
/// Magnification used by the unit tests (the real value comes from the bot's installed optics, see `pixbots3d_core::OpticsTier`).
#[cfg(test)]
const LENS_MAGNIFICATION: f32 = 4.0;

/// Vertical field of view (degrees) for a zoom lens `lens_h` pixels tall on a `screen_h` pixel tall screen, so that it magnifies the main view
/// (vertical FOV `main_fov_deg`) by exactly `magnification` at the centre. A fixed lens FOV would zoom OUT whenever the lens window is small.
pub fn lens_vfov(main_fov_deg: f32, lens_h: f32, screen_h: f32, magnification: f32) -> f32 {
    let half = (main_fov_deg.to_radians() * 0.5).tan() * (lens_h / screen_h) / magnification.max(0.01);
    (2.0 * half.atan()).to_degrees()
}

pub const CLEAR: [f32; 3] = [0.80, 0.88, 0.95];

pub struct Renderer {
    prog: glow::Program,
    vao: glow::VertexArray,
    _vbo: glow::Buffer,
    count: i32,
    u_vp: Option<glow::UniformLocation>,
    u_model: Option<glow::UniformLocation>,
    u_color: Option<glow::UniformLocation>,
    u_kind: Option<glow::UniformLocation>,
    u_cam: Option<glow::UniformLocation>,
    hud: Hud,
    pillars: RefCell<Vec<Pillar>>,
    extents: Cell<[f32; 2]>,
    /// Last frame's camera, for turning a cursor position into a world ray.
    last_vp: Cell<Mat4>,
    last_eye: Cell<Vec3>,
    /// Bot-local eye position for the first-person views (metres).
    pub eye_local: [f32; 3],
}

fn cube_vertices() -> Vec<f32> {
    // 6 faces x 2 triangles x (pos, normal); unit cube centred on the origin.
    let faces: [([f32; 3], [[f32; 3]; 4]); 6] = [
        ([0., 0., 1.], [[-0.5, -0.5, 0.5], [0.5, -0.5, 0.5], [0.5, 0.5, 0.5], [-0.5, 0.5, 0.5]]),
        ([0., 0., -1.], [[0.5, -0.5, -0.5], [-0.5, -0.5, -0.5], [-0.5, 0.5, -0.5], [0.5, 0.5, -0.5]]),
        ([1., 0., 0.], [[0.5, -0.5, 0.5], [0.5, -0.5, -0.5], [0.5, 0.5, -0.5], [0.5, 0.5, 0.5]]),
        ([-1., 0., 0.], [[-0.5, -0.5, -0.5], [-0.5, -0.5, 0.5], [-0.5, 0.5, 0.5], [-0.5, 0.5, -0.5]]),
        ([0., 1., 0.], [[-0.5, 0.5, 0.5], [0.5, 0.5, 0.5], [0.5, 0.5, -0.5], [-0.5, 0.5, -0.5]]),
        ([0., -1., 0.], [[-0.5, -0.5, -0.5], [0.5, -0.5, -0.5], [0.5, -0.5, 0.5], [-0.5, -0.5, 0.5]]),
    ];
    let mut v = Vec::with_capacity(6 * 6 * 6);
    for (n, q) in faces {
        for i in [0usize, 1, 2, 0, 2, 3] {
            v.extend_from_slice(&q[i]);
            v.extend_from_slice(&n);
        }
    }
    v
}

unsafe fn compile(gl: &glow::Context, kind: u32, src: &str) -> Result<glow::Shader, String> {
    let s = gl.create_shader(kind)?;
    gl.shader_source(s, src);
    gl.compile_shader(s);
    if !gl.get_shader_compile_status(s) {
        return Err(gl.get_shader_info_log(s));
    }
    Ok(s)
}

impl Renderer {
    pub fn new(gl: &glow::Context) -> Result<Self, String> {
        unsafe {
            let vs = compile(gl, glow::VERTEX_SHADER, VS)?;
            let fs = compile(gl, glow::FRAGMENT_SHADER, FS)?;
            let prog = gl.create_program()?;
            gl.attach_shader(prog, vs);
            gl.attach_shader(prog, fs);
            gl.link_program(prog);
            if !gl.get_program_link_status(prog) {
                return Err(gl.get_program_info_log(prog));
            }
            gl.delete_shader(vs);
            gl.delete_shader(fs);
            let verts = cube_vertices();
            let vao = gl.create_vertex_array()?;
            let vbo = gl.create_buffer()?;
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            let bytes: &[u8] = std::slice::from_raw_parts(verts.as_ptr() as *const u8, verts.len() * 4);
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STATIC_DRAW);
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, 24, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 3, glow::FLOAT, false, 24, 12);
            Ok(Self {
                u_vp: gl.get_uniform_location(prog, "uViewProj"),
                u_model: gl.get_uniform_location(prog, "uModel"),
                u_color: gl.get_uniform_location(prog, "uColor"),
                u_kind: gl.get_uniform_location(prog, "uKind"),
                u_cam: gl.get_uniform_location(prog, "uCam"),
                hud: Hud::new(gl)?,
                pillars: RefCell::new(pixbots_sim::pillars(1, 1)),
                extents: Cell::new([TABLE_HALF_X, TABLE_HALF_Z]),
                last_vp: Cell::new(Mat4::IDENTITY),
                last_eye: Cell::new(Vec3::ZERO),
                eye_local: [0.0, 22.0, -6.0],
                prog,
                vao,
                _vbo: vbo,
                count: (verts.len() / 6) as i32,
            })
        }
    }

    pub fn upload_bot(&self, gl: &glow::Context, meshes: &[PartMesh]) -> Result<GpuBot, String> {
        let mut parts = Vec::with_capacity(meshes.len());
        unsafe {
            for m in meshes {
                let vao = gl.create_vertex_array()?;
                let vbo = gl.create_buffer()?;
                gl.bind_vertex_array(Some(vao));
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
                let bytes: &[u8] = std::slice::from_raw_parts(m.verts.as_ptr() as *const u8, m.verts.len() * std::mem::size_of::<pixbots_build::Vertex>());
                gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STATIC_DRAW);
                for (loc, off) in [(0u32, 0i32), (1, 12), (2, 24)] {
                    gl.enable_vertex_attrib_array(loc);
                    gl.vertex_attrib_pointer_f32(loc, 3, glow::FLOAT, false, 36, off);
                }
                parts.push(GpuPart { slot: m.slot, vao, _vbo: vbo, count: m.verts.len() as i32 });
            }
        }
        Ok(GpuBot { parts })
    }

    pub fn free_bot(&self, gl: &glow::Context, bot: GpuBot) {
        unsafe {
            for p in bot.parts {
                gl.delete_vertex_array(p.vao);
                gl.delete_buffer(p._vbo);
            }
        }
    }

    unsafe fn draw_box(&self, gl: &glow::Context, model: Mat4, color: [f32; 3], kind: i32) {
        gl.uniform_matrix_4_f32_slice(self.u_model.as_ref(), false, &model.to_cols_array());
        gl.uniform_3_f32(self.u_color.as_ref(), color[0], color[1], color[2]);
        gl.uniform_1_i32(self.u_kind.as_ref(), kind);
        gl.draw_arrays(glow::TRIANGLES, 0, self.count);
    }

    /// Draw the scene for the local player (mech 0) from a centre-behind-torso camera.

    /// Far plane for a map of half-extents `e`: the draw distance with margin, or the whole map's diagonal if that is larger.
    fn far_plane(e: [f32; 2]) -> f32 {
        let diag = 2.0 * (e[0] * e[0] + e[1] * e[1]).sqrt();
        (VIEW_DISTANCE * 2.5).max(diag * 1.2)
    }

    /// World direction under a cursor at screen position `px` (pixels, origin top-left) for the given camera.
    fn cursor_dir_for(&self, px: [f32; 2], size: (f32, f32), vp: &Mat4, eye: Vec3) -> Vec3 {
        let (nx, ny) = (px[0] / size.0 * 2.0 - 1.0, 1.0 - px[1] / size.1 * 2.0);
        let far = vp.inverse() * glam::Vec4::new(nx, ny, 1.0, 1.0);
        let p = far.truncate() / far.w;
        (p - eye).normalize_or_zero()
    }

    /// Same, using the camera from the last drawn frame (for building the next sim command from the cursor).
    pub fn cursor_dir(&self, px: [f32; 2], size: (u32, u32)) -> Vec3 {
        self.cursor_dir_for(px, (size.0 as f32, size.1 as f32), &self.last_vp.get(), self.last_eye.get())
    }

    /// One full scene pass (clear, floor, pillars, the bot) with the given view-projection; used for the main view and the zoom window.
    fn draw_scene(&self, gl: &glow::Context, vp: &Mat4, eye: Vec3, bots: &[BotDraw], hide_first: bool, garage: bool, shots: &[Shot], fx: &Effects, extents: [f32; 2]) {
        unsafe {
            gl.enable(glow::DEPTH_TEST);
            gl.enable(glow::CULL_FACE);
            gl.clear_color(CLEAR[0], CLEAR[1], CLEAR[2], 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
            gl.use_program(Some(self.prog));
            gl.bind_vertex_array(Some(self.vao));
            gl.uniform_matrix_4_f32_slice(self.u_vp.as_ref(), false, &vp.to_cols_array());
            gl.uniform_3_f32(self.u_cam.as_ref(), eye.x, eye.y, eye.z);

            // The tables: each 8 ft x 4 ft (975 x 488 m), neoprene-mat green-grey with a 20 m grid, pushed together with a visible seam over a
            // dark underlay (a 1 x 1 map is a single table).
            let (tx, tz) = ((extents[0] / TABLE_HALF_X).round().max(1.0) as i32, (extents[1] / TABLE_HALF_Z).round().max(1.0) as i32);
            self.draw_box(gl, Mat4::from_translation(Vec3::new(0.0, -1.3, 0.0)) * Mat4::from_scale(Vec3::new(extents[0] * 2.0 + 4.0, 1.0, extents[1] * 2.0 + 4.0)), [0.16, 0.18, 0.20], 0);
            for ix in 0..tx {
                for iz in 0..tz {
                    let cx = (ix as f32 - (tx - 1) as f32 * 0.5) * TABLE_HALF_X * 2.0;
                    let cz = (iz as f32 - (tz - 1) as f32 * 0.5) * TABLE_HALF_Z * 2.0;
                    let floor = Mat4::from_translation(Vec3::new(cx, -0.5, cz)) * Mat4::from_scale(Vec3::new(TABLE_HALF_X * 2.0 - 1.2, 1.0, TABLE_HALF_Z * 2.0 - 1.2));
                    self.draw_box(gl, floor, [0.50, 0.58, 0.55], 1);
                }
            }

            // Pillars: scale references and the shot-blocking obstacles (layout shared with the sim); distance-culled.
            let cull2 = (VIEW_DISTANCE + 20.0) * (VIEW_DISTANCE + 20.0);
            for p in self.pillars.borrow().iter() {
                let (dx, dz) = (p.center[0] - eye.x, p.center[2] - eye.z);
                if dx * dx + dz * dz > cull2 {
                    continue;
                }
                let t = Mat4::from_translation(Vec3::from(p.center)) * Mat4::from_scale(Vec3::new(p.half[0] * 2.0, p.half[1] * 2.0, p.half[2] * 2.0));
                self.draw_box(gl, t, [0.72, 0.66, 0.58], 0);
            }

            // The bots: the real hex-block meshes, each at its own pose (legs with the leg yaw, everything else with the torso yaw); wrecks dark.
            let bot_cull2 = (VIEW_DISTANCE + 40.0) * (VIEW_DISTANCE + 40.0);
            for b in bots.iter() {
                if (hide_first && b.is_player) || (b.pos[0] - eye.x).powi(2) + (b.pos[2] - eye.z).powi(2) > bot_cull2 {
                    continue;
                }
                let (ty, ly) = if garage && b.is_player { (0.0, 0.0) } else { (b.torso_yaw, b.leg_yaw) };
                let base = Mat4::from_translation(Vec3::new(b.pos[0], b.pos[1] - b.drop, b.pos[2]));
                let legs = base * Mat4::from_rotation_y(-ly);
                let torso = base * Mat4::from_rotation_y(-ty);
                let tint = if b.dead { [0.28, 0.27, 0.27] } else { [1.0, 1.0, 1.0] };
                gl.uniform_3_f32(self.u_color.as_ref(), tint[0], tint[1], tint[2]);
                gl.uniform_1_i32(self.u_kind.as_ref(), 2);
                for part in &b.gpu.parts {
                    let model = if part.slot.is_leg() { legs } else { torso };
                    gl.bind_vertex_array(Some(part.vao));
                    gl.uniform_matrix_4_f32_slice(self.u_model.as_ref(), false, &model.to_cols_array());
                    gl.draw_arrays(glow::TRIANGLES, 0, part.count);
                }
            }

            // Shots (stretched tracers along their velocity), muzzle flashes and impact sparks: unlit, cosmetic.
            // The bot's part meshes left their own vertex array bound: rebind the unit cube before drawing boxes again.
            gl.bind_vertex_array(Some(self.vao));
            let fx_cull2 = VIEW_DISTANCE * VIEW_DISTANCE;
            let near = |p: [f32; 3]| (p[0] - eye.x).powi(2) + (p[1] - eye.y).powi(2) + (p[2] - eye.z).powi(2) <= fx_cull2;
            for sh in shots {
                if !near(sh.pos) {
                    continue;
                }
                let v = Vec3::from(sh.vel);
                let dir = v.normalize_or_zero();
                if dir == Vec3::ZERO {
                    continue;
                }
                let len = 14.0;
                let centre = Vec3::from(sh.pos) - dir * (len * 0.5);
                let m = Mat4::from_translation(centre) * Mat4::from_quat(glam::Quat::from_rotation_arc(Vec3::NEG_Z, dir)) * Mat4::from_scale(Vec3::new(0.45, 0.45, len));
                self.draw_box(gl, m, [1.0, 0.86, 0.45], 3);
            }
            for f in fx.flashes.iter().filter(|f| near(f.pos)) {
                let sc = f.size * Effects::flash_scale(f);
                self.draw_box(gl, Mat4::from_translation(Vec3::from(f.pos)) * Mat4::from_scale(Vec3::splat(sc)), [1.0, 0.75, 0.30], 3);
            }
            for d in fx.debris.iter().filter(|d| near(d.pos)) {
                let sc = d.size * Effects::debris_scale(d);
                self.draw_box(gl, Mat4::from_translation(Vec3::from(d.pos)) * Mat4::from_rotation_y(d.age * 4.0) * Mat4::from_scale(Vec3::splat(sc)), [0.55, 0.58, 0.64], 0);
            }
            for sp in fx.sparks.iter().filter(|sp| near(sp.pos)) {
                let sc = 0.6 * Effects::spark_scale(sp);
                self.draw_box(gl, Mat4::from_translation(Vec3::from(sp.pos)) * Mat4::from_scale(Vec3::splat(sc)), [1.0, 0.62, 0.22], 3);
            }
        }
    }

    pub fn draw(&self, gl: &glow::Context, size: (u32, u32), snap: &Snapshot, bots: &[BotDraw], view_mode: View, hud_on: bool, zoom: f32, magnification: f32, theme: HudTheme, cruise: bool, fx: &Effects, cursor: Option<[f32; 2]>) {
        let aspect = size.0 as f32 / size.1.max(1) as f32;
        let Some(m) = snap.mechs.first() else { return };
        if self.extents.get() != snap.extents {
            // The map changed size: rebuild the pillar grid from the layout (tables are TABLE_HALF_X x TABLE_HALF_Z each).
            self.extents.set(snap.extents);
            let (tx, tz) = ((snap.extents[0] / TABLE_HALF_X).round().max(1.0) as u32, (snap.extents[1] / TABLE_HALF_Z).round().max(1.0) as u32);
            *self.pillars.borrow_mut() = pixbots_sim::pillars(tx, tz);
        }
        let far = Self::far_plane(snap.extents);
        let pos = Vec3::new(m.pos[0], m.pos[1], m.pos[2]);
        let (torso_yaw, leg_yaw) = match view_mode {
            View::Drive { .. } | View::Free { .. } => (m.torso_yaw, m.leg_yaw),
            View::Garage { .. } => (0.0, 0.0),
        };
        let torso_rot = Mat4::from_rotation_y(-torso_yaw);
        let leg_rot = Mat4::from_rotation_y(-leg_yaw);
        let (eye, target) = match view_mode {
            View::Drive { cam } => match cam {
                CamMode::CenterBehind => (
                    pos + torso_rot.transform_vector3(Vec3::new(0.0, 38.0, 78.0)),
                    pos + Vec3::new(0.0, 10.0, 0.0) + torso_rot.transform_vector3(Vec3::new(0.0, 0.0, -50.0)),
                ),
                CamMode::RightLow => (
                    pos + torso_rot.transform_vector3(Vec3::new(30.0, 13.0, 62.0)),
                    pos + Vec3::new(0.0, 12.0, 0.0) + torso_rot.transform_vector3(Vec3::new(-6.0, 0.0, -55.0)),
                ),
                CamMode::LeftLow => (
                    pos + torso_rot.transform_vector3(Vec3::new(-30.0, 13.0, 62.0)),
                    pos + Vec3::new(0.0, 12.0, 0.0) + torso_rot.transform_vector3(Vec3::new(6.0, 0.0, -55.0)),
                ),
                CamMode::FirstCockpit | CamMode::FirstClear => {
                    let e = pos + torso_rot.transform_vector3(Vec3::from(self.eye_local));
                    (e, e + torso_rot.transform_vector3(Vec3::new(0.0, 100.0 * m.torso_pitch.tan(), -100.0)))
                }
            },
            View::Free { yaw, pitch, dist, focus } => {
                // Direction from the bot to the camera; yaw 0 = behind (+Z), positive yaw swings the camera to the bot's right.
                let dir = Vec3::new(-yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos());
                let target = focus.map(Vec3::from).unwrap_or(pos) + Vec3::new(0.0, 11.0, 0.0);
                (target + dir * dist, target)
            }
            View::Garage { orbit } => (
                pos + Mat4::from_rotation_y(-orbit).transform_vector3(Vec3::new(0.0, 20.0, 62.0)),
                pos + Vec3::new(0.0, 14.0, 0.0),
            ),
        };
        let view = glam::camera::rh::view::look_at_mat4(eye, target, Vec3::Y);
        let proj = glam::camera::rh::proj::opengl::perspective(MAIN_FOV.to_radians(), aspect.max(0.1), 1.0, far);
        let vp = proj * view;
        let first_person = matches!(view_mode, View::Drive { cam } if cam.is_first_person());
        self.last_vp.set(vp);
        self.last_eye.set(eye);
        self.draw_scene(gl, &vp, eye, bots, first_person, matches!(view_mode, View::Garage { .. }), &snap.shots, fx, snap.extents);

        let (w, h) = (size.0 as f32, size.1 as f32);
        let project = |p: Vec3| -> Option<[f32; 2]> {
            let c = vp * p.extend(1.0);
            if c.w <= 0.01 {
                return None;
            }
            let (nx, ny) = (c.x / c.w, c.y / c.w);
            Some([(nx * 0.5 + 0.5) * w, (1.0 - (ny * 0.5 + 0.5)) * h])
        };
        const RANGE: f32 = 220.0; // metres ahead where the reticle is drawn until real targets set the range
        let chest = pos + Vec3::new(0.0, 12.0, 0.0);
        // The reticle sits where the shots converge: the sim's aim range (what the aim ray hits), at any distance.
        let ahead = |yaw: f32, pitch: f32| chest + Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), -yaw.cos() * pitch.cos()) * m.aim_range;
        // In-situ zoom (MechWarrior style): hold right mouse and a framed lens opens right over the aim point, showing a magnified
        // view of what is under the reticle. Same camera position, narrower field of view, looking at the aim point; the rest of the
        // screen is unchanged. A second scene pass into a scissored viewport.
        // Aim point: with the free cursor it is the world ray under the cursor; otherwise the projected aim direction.
        let (aim_world, aim_px) = match cursor {
            Some(px) => (eye + self.cursor_dir_for(px, (w, h), &vp, eye) * RANGE, Some(px)),
            None => {
                let aw = ahead(m.aim_yaw, m.aim_pitch);
                (aw, project(aw))
            }
        };
        let mut inset: Option<[f32; 4]> = None;
        if zoom > 0.05 && !matches!(view_mode, View::Garage { .. }) {
            if let Some(a) = aim_px {
                let iw = (0.075 + 0.035 * zoom) * w; // small lens, right where the reticle is
                let ih = iw * 0.75;
                let ix = (a[0] - iw * 0.5).clamp(0.01 * w, w - iw - 0.01 * w);
                let iy_top = (a[1] - ih * 0.5).clamp(0.01 * h, h - ih - 0.01 * h);
                let iview = glam::camera::rh::view::look_at_mat4(eye, aim_world, Vec3::Y);
                let iproj = glam::camera::rh::proj::opengl::perspective(lens_vfov(MAIN_FOV, ih, h, magnification).to_radians(), iw / ih, 1.0, far);
                let ivp = iproj * iview;
                unsafe {
                    let (vx, vy) = (ix as i32, (h - iy_top - ih) as i32);
                    gl.enable(glow::SCISSOR_TEST);
                    gl.scissor(vx, vy, iw as i32, ih as i32);
                    gl.viewport(vx, vy, iw as i32, ih as i32);
                }
                self.draw_scene(gl, &ivp, eye, bots, first_person, matches!(view_mode, View::Garage { .. }), &snap.shots, fx, snap.extents);
                unsafe {
                    gl.disable(glow::SCISSOR_TEST);
                    gl.viewport(0, 0, size.0 as i32, size.1 as i32);
                }
                inset = Some([ix, iy_top, iw, ih]);
            }
        }

        let frame = HudFrame {
            aim_px,
            torso_px: project(ahead(m.torso_yaw, m.torso_pitch)),
            lead: if cursor.is_some() { 0.0 } else { (m.aim_yaw - m.torso_yaw).hypot(m.aim_pitch - m.torso_pitch) },
            cockpit: matches!(view_mode, View::Drive { cam: CamMode::FirstCockpit }),
            show_reticle: hud_on && !matches!(view_mode, View::Garage { .. }),
            zoom,
            inset,
            theme,
            game: if matches!(snap.game.phase, pixbots_sim::Phase::Fighting) {
                Some(GameHud { wave: snap.game.wave, enemies: snap.game.enemies_left, score: snap.game.score, integrity: m.integrity })
            } else {
                None
            },
            banner: match snap.game.phase {
                pixbots_sim::Phase::Ready if hud_on => Some(("GARAGE".to_string(), "PRESS ENTER TO START WAVE 1".to_string())),
                pixbots_sim::Phase::Cleared if hud_on => Some((format!("WAVE {} CLEARED", snap.game.wave), format!("PRESS ENTER FOR WAVE {}", snap.game.wave + 1))),
                pixbots_sim::Phase::GameOver if hud_on => Some(("CORE DESTROYED".to_string(), format!("WAVE {}  SCORE {}   PRESS ENTER TO RESTART", snap.game.wave, snap.game.score))),
                _ => None,
            },
            fuel: if m.jump_capable { Some(m.fuel) } else { None },
            gauge: if cruise {
                let (sy, cy) = m.leg_yaw.sin_cos();
                let signed = (m.vel[0] * sy + m.vel[1] * -cy) / pixbots_sim::MAX_SPEED;
                Some((m.lever, signed))
            } else {
                None
            },
        };
        self.hud.draw(gl, w, h, &frame);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pixels per radian at the centre of a view with vertical FOV `fov_deg` rendered `px` pixels tall.
    fn px_per_rad(fov_deg: f32, px: f32) -> f32 {
        (px * 0.5) / (fov_deg.to_radians() * 0.5).tan()
    }

    #[test]
    fn the_lens_magnifies_by_the_target_at_every_lens_size() {
        let screen_h = 699.0;
        for lens_h in [60.0, 80.0, 112.0, 200.0, 350.0, 600.0] {
            let fov = lens_vfov(MAIN_FOV, lens_h, screen_h, LENS_MAGNIFICATION);
            let mag = px_per_rad(fov, lens_h) / px_per_rad(MAIN_FOV, screen_h);
            assert!((mag - LENS_MAGNIFICATION).abs() < 1e-3, "lens {lens_h} px: magnification {mag}");
            assert!(mag > 1.0, "a zoom lens never zooms out");
        }
    }

    #[test]
    fn the_old_fixed_fov_did_zoom_out_for_small_lenses() {
        // documents the bug: a fixed 16 degree lens that is 112 px tall magnifies by less than 1
        let mag = px_per_rad(16.0, 112.0) / px_per_rad(MAIN_FOV, 699.0);
        assert!(mag < 1.0, "fixed-FOV lens magnification was {mag}");
    }

    #[test]
    fn a_taller_lens_needs_a_wider_fov_for_the_same_magnification() {
        assert!(lens_vfov(MAIN_FOV, 300.0, 699.0, 4.0) > lens_vfov(MAIN_FOV, 100.0, 699.0, 4.0));
    }
}
