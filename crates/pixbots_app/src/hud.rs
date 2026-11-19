//! Screen-space HUD drawn after the scene: the aim reticle (zooms in as the torso catches the aim), the torso marker, a line between
//! them, and an optional cockpit frame. Pixel coordinates, origin top-left. One tiny shader, one streamed vertex buffer.

use glow::HasContext;

const VS: &str = r#"#version 330 core
layout(location=0) in vec2 aPos;
void main(){ gl_Position = vec4(aPos, 0.0, 1.0); }"#;

const FS: &str = r#"#version 330 core
uniform vec4 uColor;
out vec4 oColor;
void main(){ oColor = uColor; }"#;

/// HUD colour theme: amber (default) or green phosphor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HudTheme {
    Amber,
    Green,
}

impl HudTheme {
    pub fn next(self) -> HudTheme {
        match self {
            HudTheme::Amber => HudTheme::Green,
            HudTheme::Green => HudTheme::Amber,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            HudTheme::Amber => "amber",
            HudTheme::Green => "green",
        }
    }
    pub fn parse(s: &str) -> Option<HudTheme> {
        match s.to_ascii_lowercase().as_str() {
            "amber" | "orange" => Some(HudTheme::Amber),
            "green" => Some(HudTheme::Green),
            _ => None,
        }
    }
    /// Main reticle / frame colour.
    pub fn accent(self) -> [f32; 3] {
        match self {
            HudTheme::Amber => [1.0, 0.82, 0.30],
            HudTheme::Green => [0.35, 1.0, 0.45],
        }
    }
    /// Torso marker colour (contrasts with the accent).
    pub fn secondary(self) -> [f32; 3] {
        match self {
            HudTheme::Amber => [0.55, 0.95, 1.0],
            HudTheme::Green => [0.85, 1.0, 0.85],
        }
    }
}

pub struct Hud {
    prog: glow::Program,
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    u_color: Option<glow::UniformLocation>,
}

/// Collects triangles in pixel space for one colour.
pub struct Batch {
    w: f32,
    h: f32,
    verts: Vec<f32>,
}

impl Batch {
    pub fn new(w: f32, h: f32) -> Batch {
        Batch { w, h, verts: Vec::with_capacity(512) }
    }

    fn push(&mut self, x: f32, y: f32) {
        self.verts.push(x / self.w * 2.0 - 1.0);
        self.verts.push(1.0 - y / self.h * 2.0);
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32) {
        for (px, py) in [(x, y), (x + w, y), (x + w, y + h), (x, y), (x + w, y + h), (x, y + h)] {
            self.push(px, py);
        }
    }

    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, thick: f32) {
        let (dx, dy) = (x1 - x0, y1 - y0);
        let len = (dx * dx + dy * dy).sqrt().max(1e-3);
        let (nx, ny) = (-dy / len * thick * 0.5, dx / len * thick * 0.5);
        let q = [(x0 + nx, y0 + ny), (x1 + nx, y1 + ny), (x1 - nx, y1 - ny), (x0 - nx, y0 - ny)];
        for i in [0usize, 1, 2, 0, 2, 3] {
            self.push(q[i].0, q[i].1);
        }
    }

    pub fn ring(&mut self, cx: f32, cy: f32, r: f32, thick: f32, segs: u32) {
        for i in 0..segs {
            let a0 = i as f32 / segs as f32 * std::f32::consts::TAU;
            let a1 = (i + 1) as f32 / segs as f32 * std::f32::consts::TAU;
            self.line(cx + r * a0.cos(), cy + r * a0.sin(), cx + r * a1.cos(), cy + r * a1.sin(), thick);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.verts.is_empty()
    }
}

/// What the HUD needs each frame (screen-space points are `None` when behind the camera).
pub struct HudFrame {
    pub aim_px: Option<[f32; 2]>,
    pub torso_px: Option<[f32; 2]>,
    /// Radians the aim leads the torso; drives the reticle zoom (wide while the torso is still catching up).
    pub lead: f32,
    pub cockpit: bool,
    pub show_reticle: bool,
    /// 0 = normal view, 1 = fully zoomed (right mouse button held).
    pub zoom: f32,
    /// Zoom window rectangle (x, y from the top, width, height) in pixels, when it is up.
    pub inset: Option<[f32; 4]>,
    pub theme: HudTheme,
}

impl Hud {
    pub fn new(gl: &glow::Context) -> Result<Hud, String> {
        unsafe {
            let compile = |kind, src: &str| -> Result<glow::Shader, String> {
                let s = gl.create_shader(kind)?;
                gl.shader_source(s, src);
                gl.compile_shader(s);
                if !gl.get_shader_compile_status(s) {
                    return Err(gl.get_shader_info_log(s));
                }
                Ok(s)
            };
            let vs = compile(glow::VERTEX_SHADER, VS)?;
            let fs = compile(glow::FRAGMENT_SHADER, FS)?;
            let prog = gl.create_program()?;
            gl.attach_shader(prog, vs);
            gl.attach_shader(prog, fs);
            gl.link_program(prog);
            if !gl.get_program_link_status(prog) {
                return Err(gl.get_program_info_log(prog));
            }
            gl.delete_shader(vs);
            gl.delete_shader(fs);
            let vao = gl.create_vertex_array()?;
            let vbo = gl.create_buffer()?;
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 8, 0);
            Ok(Hud { u_color: gl.get_uniform_location(prog, "uColor"), prog, vao, vbo })
        }
    }

    fn flush(&self, gl: &glow::Context, batch: &Batch, color: [f32; 4]) {
        if batch.is_empty() {
            return;
        }
        unsafe {
            let bytes: &[u8] = std::slice::from_raw_parts(batch.verts.as_ptr() as *const u8, batch.verts.len() * 4);
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STREAM_DRAW);
            gl.uniform_4_f32(self.u_color.as_ref(), color[0], color[1], color[2], color[3]);
            gl.draw_arrays(glow::TRIANGLES, 0, (batch.verts.len() / 2) as i32);
        }
    }

    pub fn draw(&self, gl: &glow::Context, w: f32, h: f32, f: &HudFrame) {
        let (acc, sec) = (f.theme.accent(), f.theme.secondary());
        let with = |c: [f32; 3], a: f32| [c[0], c[1], c[2], a];
        unsafe {
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            gl.use_program(Some(self.prog));
            gl.bind_vertex_array(Some(self.vao));
        }
        if f.cockpit {
            // A plain dark canopy frame: top and bottom bars, side pillars, a thin highlight along the inner edge.
            let mut b = Batch::new(w, h);
            b.rect(0.0, 0.0, w, h * 0.10);
            b.rect(0.0, h * 0.82, w, h * 0.18);
            b.rect(0.0, 0.0, w * 0.06, h);
            b.rect(w * 0.94, 0.0, w * 0.06, h);
            self.flush(gl, &b, [0.10, 0.11, 0.13, 0.96]);
            let mut e = Batch::new(w, h);
            e.line(w * 0.06, h * 0.10, w * 0.94, h * 0.10, 1.0);
            e.line(w * 0.06, h * 0.82, w * 0.94, h * 0.82, 1.0);
            self.flush(gl, &e, [0.45, 0.55, 0.65, 0.9]);
        }
        if let Some([x, y, iw, ih]) = f.inset {
            // Hairline frame and a fine crosshair for the zoom lens (very light line weight).
            let mut edge = Batch::new(w, h);
            edge.line(x, y, x + iw, y, 1.0);
            edge.line(x, y + ih, x + iw, y + ih, 1.0);
            edge.line(x, y, x, y + ih, 1.0);
            edge.line(x + iw, y, x + iw, y + ih, 1.0);
            self.flush(gl, &edge, with(acc, 0.75));
            let (cx, cy) = (x + iw * 0.5, y + ih * 0.5);
            let mut cross = Batch::new(w, h);
            cross.line(cx - 14.0, cy, cx - 4.0, cy, 1.0);
            cross.line(cx + 4.0, cy, cx + 14.0, cy, 1.0);
            cross.line(cx, cy - 14.0, cx, cy - 4.0, 1.0);
            cross.line(cx, cy + 4.0, cx, cy + 14.0, 1.0);
            self.flush(gl, &cross, with(acc, 0.85));
        }
        if f.show_reticle {
            if let (Some(a), Some(t)) = (f.aim_px, f.torso_px) {
                // Zoom: the aim ring is wide while the torso is far behind the aim and contracts to a tight ring as they converge.
                let r = 18.0 + (f.lead * 150.0).clamp(0.0, 80.0);
                let mut ring = Batch::new(w, h);
                ring.ring(a[0], a[1], r, 1.0, 40);
                for k in 0..4 {
                    let ang = k as f32 * std::f32::consts::FRAC_PI_2;
                    let (c, s) = (ang.cos(), ang.sin());
                    ring.line(a[0] + c * (r + 3.0), a[1] + s * (r + 3.0), a[0] + c * (r + 11.0), a[1] + s * (r + 11.0), 1.0);
                }
                if f.inset.is_none() {
                    self.flush(gl, &ring, with(acc, 0.85));
                }
                let mut link = Batch::new(w, h);
                let (dx, dy) = (a[0] - t[0], a[1] - t[1]);
                if (dx * dx + dy * dy).sqrt() > r + 6.0 {
                    link.line(t[0], t[1], a[0], a[1], 1.0);
                }
                self.flush(gl, &link, [1.0, 1.0, 1.0, 0.35]);
                let mut torso = Batch::new(w, h);
                torso.line(t[0] - 8.0, t[1], t[0] + 8.0, t[1], 1.0);
                torso.line(t[0], t[1] - 8.0, t[0], t[1] + 8.0, 1.0);
                self.flush(gl, &torso, with(sec, 0.85));
            }
        }
        unsafe {
            gl.disable(glow::BLEND);
            gl.enable(glow::DEPTH_TEST);
            gl.enable(glow::CULL_FACE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_cycles_parses_and_differs() {
        assert_eq!(HudTheme::Amber.next(), HudTheme::Green);
        assert_eq!(HudTheme::Green.next(), HudTheme::Amber);
        assert_eq!(HudTheme::parse("Green"), Some(HudTheme::Green));
        assert_eq!(HudTheme::parse("amber"), Some(HudTheme::Amber));
        assert_eq!(HudTheme::parse("blue"), None);
        assert_ne!(HudTheme::Amber.accent(), HudTheme::Green.accent());
        assert!(HudTheme::Green.accent()[1] > HudTheme::Green.accent()[0], "green accent is green");
    }
}
