//! The post-processing chain (the research report's items 7, 8, 9 and 23, sized for an Intel HD 4000 at 1366x768, about 2-3 ms):
//!
//! 1. The 3D scene is drawn into an offscreen buffer with two colour targets: the picture, and a **glow** target that only emissive surfaces
//!    write (muzzle flashes, tracers, sparks, warnings, lit windows, a bot's hit flash). Its depth is kept as a texture.
//! 2. **Bloom**: the glow target is shrunk to half, quarter, eighth and sixteenth size with the dual (Kawase) filter, then grown back up,
//!    each level added onto the one above, so glows have a tight core and a wide halo.
//! 3. **Tilt-shift**: the picture is shrunk to quarter size and grown back to half (a soft copy). The final pass mixes it in by how far a pixel
//!    is from the camera's focus (the player's bot) and how near the top or bottom of the screen it is: the toy-on-a-table look.
//! 4. One **final pass** onto the screen: FXAA on the picture, the soft copy for tilt-shift, the bloom added, a colour grade (a little more
//!    saturation and an S-curve), a vignette and fine grain.
//!
//! `--no-post` draws the scene straight to the screen as before; `--tilt` and `--bloom` set the strengths.

use glow::HasContext;

const VS: &str = r#"#version 330 core
out vec2 vUV;
void main(){
    vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
    vUV = p;
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}"#;

const DOWN: &str = r#"#version 330 core
in vec2 vUV;
uniform sampler2D uSrc;
uniform vec2 uHalf;
out vec4 o;
void main(){
    vec4 s = texture(uSrc, vUV) * 4.0;
    s += texture(uSrc, vUV - uHalf);
    s += texture(uSrc, vUV + uHalf);
    s += texture(uSrc, vUV + vec2(uHalf.x, -uHalf.y));
    s += texture(uSrc, vUV - vec2(uHalf.x, -uHalf.y));
    o = s / 8.0;
}"#;

const UP: &str = r#"#version 330 core
in vec2 vUV;
uniform sampler2D uSrc;
uniform vec2 uHalf;
out vec4 o;
void main(){
    vec4 s = texture(uSrc, vUV + vec2(-uHalf.x * 2.0, 0.0));
    s += texture(uSrc, vUV + vec2(-uHalf.x, uHalf.y)) * 2.0;
    s += texture(uSrc, vUV + vec2(0.0, uHalf.y * 2.0));
    s += texture(uSrc, vUV + vec2(uHalf.x, uHalf.y)) * 2.0;
    s += texture(uSrc, vUV + vec2(uHalf.x * 2.0, 0.0));
    s += texture(uSrc, vUV + vec2(uHalf.x, -uHalf.y)) * 2.0;
    s += texture(uSrc, vUV + vec2(0.0, -uHalf.y * 2.0));
    s += texture(uSrc, vUV + vec2(-uHalf.x, -uHalf.y)) * 2.0;
    o = s / 12.0;
}"#;

const FINAL: &str = r#"#version 330 core
in vec2 vUV;
uniform sampler2D uScene;
uniform sampler2D uBloom;
uniform sampler2D uSoft;
uniform sampler2D uDepth;
uniform vec2 uTexel;
uniform vec2 uNearFar;
uniform float uFocus;
uniform float uTilt;
uniform float uBloomK;
uniform float uTime;
uniform vec4 uNoTilt;   // a screen rectangle (uv) left sharp: the zoom lens
// lenses (2026-11-27, the user: the vortex a black hole bending light toward it, the jammer a distortion field, the cloak a shroud):
// centre (uv), radius (in screen heights), strength 0..1; kind 0 black hole, 1 jammer, 2 cloak
uniform vec4 uLens[8];
uniform float uLensKind[8];
uniform vec4 uLensZ[8];   // the lens centre's distance from the camera (m), its radius (m), 1 to spare the player's bot
uniform vec4 uPlayer;     // the player's bot on screen: centre (uv), radius (screen heights), distance (m); radius 0 when off
uniform float uPlayerSize; // its size in metres (how deep its pixels reach)
uniform int uLensN;
uniform float uAspect;
out vec4 o;
float luma(vec3 c){ return dot(c, vec3(0.299, 0.587, 0.114)); }
// FXAA (the compact PC form of Lottes' FXAA): finds the edge direction from four diagonal neighbours and blends along it
vec3 fxaa(vec2 uv){
    vec3 rgbNW = texture(uScene, uv + vec2(-1.0, -1.0) * uTexel).rgb;
    vec3 rgbNE = texture(uScene, uv + vec2(1.0, -1.0) * uTexel).rgb;
    vec3 rgbSW = texture(uScene, uv + vec2(-1.0, 1.0) * uTexel).rgb;
    vec3 rgbSE = texture(uScene, uv + vec2(1.0, 1.0) * uTexel).rgb;
    vec3 rgbM = texture(uScene, uv).rgb;
    float lNW = luma(rgbNW), lNE = luma(rgbNE), lSW = luma(rgbSW), lSE = luma(rgbSE), lM = luma(rgbM);
    float lMin = min(lM, min(min(lNW, lNE), min(lSW, lSE)));
    float lMax = max(lM, max(max(lNW, lNE), max(lSW, lSE)));
    if (lMax - lMin < max(0.0312, lMax * 0.125)) return rgbM;   // no edge worth smoothing
    vec2 dir = vec2(-((lNW + lNE) - (lSW + lSE)), (lNW + lSW) - (lNE + lSE));
    float reduce = max((lNW + lNE + lSW + lSE) * 0.03125, 1.0 / 128.0);
    float rcp = 1.0 / (min(abs(dir.x), abs(dir.y)) + reduce);
    dir = clamp(dir * rcp, vec2(-8.0), vec2(8.0)) * uTexel;
    vec3 a = 0.5 * (texture(uScene, uv + dir * (1.0 / 3.0 - 0.5)).rgb + texture(uScene, uv + dir * (2.0 / 3.0 - 0.5)).rgb);
    vec3 b = a * 0.5 + 0.25 * (texture(uScene, uv - dir * 0.5).rgb + texture(uScene, uv + dir * 0.5).rgb);
    float lB = luma(b);
    return (lB < lMin || lB > lMax) ? a : b;
}
float hash(vec2 p){ p = fract(p * vec2(443.897, 441.423)); p += dot(p, p.yx + 19.19); return fract((p.x + p.y) * p.x); }
float sq(float x){ return x * x; }
// smooth value noise (bilinear between hashed corners): soft billows instead of blocks
float vnoise(vec2 p){ vec2 i = floor(p), f = fract(p); f = f * f * (3.0 - 2.0 * f);
    float a = hash(i), b = hash(i + vec2(1.0, 0.0)), c = hash(i + vec2(0.0, 1.0)), d = hash(i + vec2(1.0, 1.0));
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y); }
float linz(vec2 uv){ float d = texture(uDepth, uv).r * 2.0 - 1.0; float n = uNearFar.x, f = uNearFar.y; return 2.0 * n * f / (f + n - d * (f - n)); }
// a pixel of the player's own bot (near its spot on the screen and at its depth): a distortion it is not inside leaves it alone
bool isPlayer(vec2 uv){
    if (uPlayer.z <= 0.0) return false;
    vec2 d = (uv - uPlayer.xy) * vec2(uAspect, 1.0);
    return length(d) < uPlayer.z && abs(linz(uv) - uPlayer.w) < uPlayerSize;
}
vec2 rot(vec2 v, float a){ float c = cos(a), s = sin(a); return vec2(c * v.x - s * v.y, s * v.x + c * v.y); }
void main(){
    vec2 uv = vUV;
    float dark = 1.0;
    float haze = 0.0;
    vec3 add = vec3(0.0);
    for (int i = 0; i < 8; i++) {
        if (i >= uLensN) break;
        vec4 L = uLens[i];
        vec2 asp = vec2(uAspect, 1.0);
        vec2 d = (vUV - L.xy) * asp;
        float r = length(d), R = L.z;
        if (r >= R || R <= 0.0) continue;
        float t = 1.0 - r / R;          // 1 at the centre, 0 at the edge
        vec2 dir = r > 1e-5 ? d / r : vec2(0.0);
        int k = int(uLensKind[i] + 0.5);
        vec4 Z = uLensZ[i];
        // what stands in front of a distortion is not seen through it; the player's bot is spared unless it is inside
        float here = linz(vUV);
        if (k != 3 && here < Z.x - Z.y * 0.6) continue;
        if (Z.z > 0.5 && isPlayer(vUV)) continue;
        if (k == 0) {
            // a black hole (2026-11-27, the user: "a large area becomes a point, strong lensing around the point"): each pixel shows what lies
            // further out, so the whole area is squeezed toward the point (what is in it looks smaller) and the lensing is strongest close in;
            // no swirl; a small dark core and a faint ring of trapped light
            float push = L.w * R * R * 0.07 / max(r, R * 0.05) * smoothstep(0.0, 0.5, t);
            vec2 src = L.xy + dir * (r + push) / asp;
            if (!(Z.z > 0.5 && isPlayer(src))) uv += src - vUV;
            float core = 0.11 * R;
            dark *= mix(1.0, smoothstep(core * 0.8, core * 1.3, r), L.w);
            add += vec3(0.7, 0.55, 1.0) * exp(-sq((r - core * 1.5) / (R * 0.03))) * 0.35 * L.w;
        } else if (k == 1) {
            // a jammer: the air inside wobbles and crawls, a shimmering wall at its edge, a little violet static
            float edge = exp(-sq((r / R - 0.95) / 0.025));
            vec2 wob = vec2(sin(d.y * 70.0 + uTime * 9.0 + sin(d.x * 23.0 + uTime * 3.0) * 2.0), cos(d.x * 64.0 - uTime * 7.0)) * 0.002;
            uv += (wob * smoothstep(0.0, 0.2, t) + dir * edge * 0.003 * sin(uTime * 11.0 + r * 140.0)) / asp * L.w;
            add += vec3(0.35, 0.15, 0.5) * (edge * 0.12 + 0.025 * hash(floor(vUV / uTexel / 3.0) + floor(uTime * 20.0))) * L.w;
        } else if (k == 3) {
            // smoke: a grey haze over everything behind the cloud's front, thick in the middle and ragged at the edge, drifting
            vec2 q = d / max(R, 1e-3);
            float n = 0.6 * vnoise(q * 3.0 + vec2(uTime * 0.12, uTime * 0.05)) + 0.4 * vnoise(q * 7.0 - vec2(uTime * 0.2, 0.0));
            float body = smoothstep(0.0, 0.6, t) * (0.55 + 0.6 * n);
            // fades in with depth through the cloud's front instead of stopping at a line; what stands well in front of it is clear
            float deep = smoothstep(Z.x - Z.y * 1.1, Z.x - Z.y * 0.2, here);
            haze = max(haze, clamp(body * deep * L.w, 0.0, 0.85));
        } else {
            // a cloak: a heat-haze shroud round the bot, rippling, with a cold glint at its rim
            float edge = exp(-sq((r / R - 0.85) / 0.08));
            vec2 wob = vec2(sin(d.y * 120.0 + uTime * 13.0), sin(d.x * 110.0 + uTime * 11.0)) * 0.0045 * t;
            uv += (wob + dir * edge * 0.004) / asp * L.w;
            add += vec3(0.3, 0.5, 0.75) * edge * 0.18 * L.w;
        }
    }
    uv = clamp(uv, vec2(0.001), vec2(0.999));
    vec3 col = fxaa(uv) * dark + add;
    col = mix(col, vec3(0.78, 0.78, 0.76) + 0.05 * (vnoise(vUV / uTexel / 40.0 + vec2(uTime * 0.3, 0.0)) - 0.5), haze);
    // tilt-shift: sharp round the focus distance and the middle band of the screen, softer away from both
    if (uTilt > 0.0 && !(vUV.x > uNoTilt.x && vUV.x < uNoTilt.z && vUV.y > uNoTilt.y && vUV.y < uNoTilt.w)) {
        float d = texture(uDepth, vUV).r * 2.0 - 1.0;
        float n = uNearFar.x, f = uNearFar.y;
        float lin = 2.0 * n * f / (f + n - d * (f - n));
        // sharp within about 170 m of the focus (a fifth of the table's length, where the fighting is), soft by 420 m; the top and bottom of
        // the screen a little softer too (the report: a band of 15-20 percent of the table, a 25 percent ramp, and a screen term)
        float byDepth = smoothstep(170.0, 420.0, abs(lin - uFocus));
        float byScreen = smoothstep(0.3, 0.5, abs(vUV.y - 0.48));
        float coc = clamp(max(byDepth, byScreen * 0.6), 0.0, 1.0) * uTilt;
        col = mix(col, texture(uSoft, vUV).rgb, coc);
    }
    col += texture(uBloom, vUV).rgb * uBloomK;
    // the grade: a touch more colour and a gentle S-curve
    float l = luma(col);
    col = mix(vec3(l), col, 1.12);
    col = clamp(col, 0.0, 1.0);
    col = mix(col, col * col * (3.0 - 2.0 * col), 0.18);
    // vignette and grain
    vec2 c = vUV - 0.5;
    col *= 1.0 - 0.3 * pow(clamp(length(c * vec2(1.0, 0.85)) * 1.35, 0.0, 1.0), 2.4);
    col += (hash(vUV / uTexel + fract(uTime * 13.0) * 97.0) - 0.5) * 0.022;
    o = vec4(col, 1.0);
}"#;

/// The tunable strengths (set from the command line and the view).
#[derive(Clone, Debug)]
pub struct PostParams {
    pub near: f32,
    pub far: f32,
    /// Metres from the camera to what it is looking at (sharp there).
    pub focus: f32,
    /// 0 no tilt-shift .. 1 strong.
    pub tilt: f32,
    pub bloom: f32,
    pub time: f32,
    /// A screen rectangle in pixels (x, y from the top, w, h) kept sharp: the zoom lens.
    pub no_tilt: Option<[f32; 4]>,
    /// Distortion lenses: the vortex's black hole, jammer fields, cloak shrouds (at most `MAX_LENSES`).
    pub lenses: Vec<Lens>,
    pub player: Option<PlayerMask>,
}

pub const MAX_LENSES: usize = 8;

/// The player's bot on the screen (centre in pixels, radius in pixels, distance from the camera and size in metres), so a distortion it
/// is not inside can leave it alone.
#[derive(Clone, Copy, Debug, Default)]
pub struct PlayerMask {
    pub at: [f32; 2],
    pub radius: f32,
    pub depth: f32,
    pub size: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LensKind {
    BlackHole = 0,
    Jammer = 1,
    Cloak = 2,
    Smoke = 3,
}

/// One distortion on the screen: its centre in pixels (from the top left), radius in pixels and strength 0..1.
#[derive(Clone, Copy, Debug)]
pub struct Lens {
    pub at: [f32; 2],
    pub radius: f32,
    /// Its centre's distance from the camera and its radius, in metres; whether the player's bot is outside it (and so spared).
    pub depth: f32,
    pub world_radius: f32,
    pub spare_player: bool,
    pub strength: f32,
    pub kind: LensKind,
}

struct Target {
    fbo: glow::Framebuffer,
    tex: glow::Texture,
    size: (i32, i32),
}

/// The multisampled buffers the scene is drawn into when edges are smoothed (small bright details otherwise crawl and sparkle as the camera
/// moves, which FXAA cannot fix because it only sees one sample a pixel). They are resolved into the ordinary textures before anything reads them.
struct Multi {
    fbo: glow::Framebuffer,
    bufs: [glow::Renderbuffer; 3],
    samples: i32,
}

impl Multi {
    unsafe fn new(gl: &glow::Context, w: i32, h: i32, want: i32) -> Option<Multi> {
        let samples = want.min(gl.get_parameter_i32(glow::MAX_SAMPLES));
        if samples < 2 {
            return None;
        }
        let fbo = gl.create_framebuffer().ok()?;
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
        let mut bufs = Vec::new();
        for (format, at) in [(glow::RGBA8, glow::COLOR_ATTACHMENT0), (glow::RGBA8, glow::COLOR_ATTACHMENT1), (glow::DEPTH_COMPONENT24, glow::DEPTH_ATTACHMENT)]
        {
            if let Ok(b) = gl.create_renderbuffer() {
                gl.bind_renderbuffer(glow::RENDERBUFFER, Some(b));
                gl.renderbuffer_storage_multisample(glow::RENDERBUFFER, samples, format, w, h);
                gl.framebuffer_renderbuffer(glow::FRAMEBUFFER, at, glow::RENDERBUFFER, Some(b));
                bufs.push(b);
            }
        }
        let whole = gl.check_framebuffer_status(glow::FRAMEBUFFER) == glow::FRAMEBUFFER_COMPLETE;
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        match (whole, <[glow::Renderbuffer; 3]>::try_from(bufs)) {
            (true, Ok(bufs)) => Some(Multi { fbo, bufs, samples }),
            (_, left) => {
                gl.delete_framebuffer(fbo);
                for b in left.map_or_else(|v| v, |a| a.to_vec()) {
                    gl.delete_renderbuffer(b);
                }
                None
            }
        }
    }

    unsafe fn free(self, gl: &glow::Context) {
        gl.delete_framebuffer(self.fbo);
        for b in self.bufs {
            gl.delete_renderbuffer(b);
        }
    }
}

pub struct Post {
    size: (u32, u32),
    /// Samples asked for (what the card gives may be fewer, or none).
    want: i32,
    multi: Option<Multi>,
    fbo: glow::Framebuffer,
    color: glow::Texture,
    glow: glow::Texture,
    depth: glow::Texture,
    bloom: Vec<Target>,
    soft: Vec<Target>,
    vao: glow::VertexArray,
    down: glow::Program,
    up: glow::Program,
    fin: glow::Program,
}

unsafe fn program(gl: &glow::Context, fs: &str) -> Result<glow::Program, String> {
    let p = gl.create_program()?;
    let mut shaders = Vec::new();
    for (kind, src) in [(glow::VERTEX_SHADER, VS), (glow::FRAGMENT_SHADER, fs)] {
        let s = gl.create_shader(kind)?;
        gl.shader_source(s, src);
        gl.compile_shader(s);
        if !gl.get_shader_compile_status(s) {
            return Err(gl.get_shader_info_log(s));
        }
        gl.attach_shader(p, s);
        shaders.push(s);
    }
    gl.link_program(p);
    if !gl.get_program_link_status(p) {
        return Err(gl.get_program_info_log(p));
    }
    for s in shaders {
        gl.delete_shader(s);
    }
    Ok(p)
}

unsafe fn texture(gl: &glow::Context, w: i32, h: i32, internal: u32, format: u32, ty: u32, filter: u32) -> Result<glow::Texture, String> {
    let t = gl.create_texture()?;
    gl.bind_texture(glow::TEXTURE_2D, Some(t));
    gl.tex_image_2d(glow::TEXTURE_2D, 0, internal as i32, w, h, 0, format, ty, glow::PixelUnpackData::Slice(None));
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, filter as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, filter as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
    Ok(t)
}

unsafe fn target(gl: &glow::Context, w: i32, h: i32) -> Result<Target, String> {
    let tex = texture(gl, w, h, glow::RGBA8, glow::RGBA, glow::UNSIGNED_BYTE, glow::LINEAR)?;
    let fbo = gl.create_framebuffer()?;
    gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
    gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(tex), 0);
    Ok(Target { fbo, tex, size: (w, h) })
}

/// The framebuffer bound now (the window's, or a screenshot's offscreen one), to draw the final picture back into.
pub unsafe fn bound_framebuffer(gl: &glow::Context) -> Option<glow::Framebuffer> {
    let id = gl.get_parameter_i32(glow::FRAMEBUFFER_BINDING);
    std::num::NonZeroU32::new(id as u32).map(glow::NativeFramebuffer)
}

impl Post {
    pub fn new(gl: &glow::Context, size: (u32, u32), samples: i32) -> Result<Post, String> {
        unsafe {
            let (w, h) = (size.0.max(16) as i32, size.1.max(16) as i32);
            let color = texture(gl, w, h, glow::RGBA8, glow::RGBA, glow::UNSIGNED_BYTE, glow::LINEAR)?;
            let glow_t = texture(gl, w, h, glow::RGBA8, glow::RGBA, glow::UNSIGNED_BYTE, glow::LINEAR)?;
            let depth = texture(gl, w, h, glow::DEPTH_COMPONENT24, glow::DEPTH_COMPONENT, glow::UNSIGNED_INT, glow::NEAREST)?;
            let fbo = gl.create_framebuffer()?;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(color), 0);
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT1, glow::TEXTURE_2D, Some(glow_t), 0);
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::DEPTH_ATTACHMENT, glow::TEXTURE_2D, Some(depth), 0);
            if gl.check_framebuffer_status(glow::FRAMEBUFFER) != glow::FRAMEBUFFER_COMPLETE {
                return Err("the post-processing framebuffer is incomplete".into());
            }
            let mut bloom = Vec::new();
            for k in 1..=4 {
                bloom.push(target(gl, (w >> k).max(1), (h >> k).max(1))?);
            }
            let soft = vec![target(gl, (w >> 1).max(1), (h >> 1).max(1))?, target(gl, (w >> 2).max(1), (h >> 2).max(1))?];
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            let vao = gl.create_vertex_array()?;
            let multi = Multi::new(gl, w, h, samples);
            Ok(Post {
                size,
                want: samples,
                multi,
                fbo,
                color,
                glow: glow_t,
                depth,
                bloom,
                soft,
                vao,
                down: program(gl, DOWN)?,
                up: program(gl, UP)?,
                fin: program(gl, FINAL)?,
            })
        }
    }

    /// Whether this was made for this size and this many samples.
    pub fn fits(&self, size: (u32, u32), samples: i32) -> bool {
        self.size == size && self.want == samples
    }

    /// Samples a pixel really drawn (1 when the card cannot, or it is off).
    pub fn samples(&self) -> i32 {
        self.multi.as_ref().map_or(1, |m| m.samples)
    }

    pub fn free(self, gl: &glow::Context) {
        unsafe {
            if let Some(m) = self.multi {
                m.free(gl);
            }
            gl.delete_framebuffer(self.fbo);
            for t in [self.color, self.glow, self.depth] {
                gl.delete_texture(t);
            }
            for t in self.bloom.into_iter().chain(self.soft) {
                gl.delete_framebuffer(t.fbo);
                gl.delete_texture(t.tex);
            }
            gl.delete_vertex_array(self.vao);
            for p in [self.down, self.up, self.fin] {
                gl.delete_program(p);
            }
        }
    }

    /// Draw the scene into the offscreen buffer from here on (both colour targets).
    pub fn begin(&self, gl: &glow::Context) {
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.multi.as_ref().map_or(self.fbo, |m| m.fbo)));
            gl.draw_buffers(&[glow::COLOR_ATTACHMENT0, glow::COLOR_ATTACHMENT1]);
            gl.viewport(0, 0, self.size.0 as i32, self.size.1 as i32);
        }
    }

    unsafe fn pass(&self, gl: &glow::Context, prog: glow::Program, src: glow::Texture, src_size: (i32, i32), dst: &Target, add: bool) {
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(dst.fbo));
        gl.viewport(0, 0, dst.size.0, dst.size.1);
        gl.use_program(Some(prog));
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(src));
        gl.uniform_1_i32(gl.get_uniform_location(prog, "uSrc").as_ref(), 0);
        gl.uniform_2_f32(gl.get_uniform_location(prog, "uHalf").as_ref(), 0.5 / src_size.0 as f32, 0.5 / src_size.1 as f32);
        if add {
            gl.enable(glow::BLEND);
            gl.blend_func(glow::ONE, glow::ONE);
        } else {
            gl.disable(glow::BLEND);
        }
        gl.draw_arrays(glow::TRIANGLES, 0, 3);
    }

    /// Bloom, the soft copy and the final pass into `out` (the framebuffer that was bound before `begin`).
    pub fn finish(&self, gl: &glow::Context, out: Option<glow::Framebuffer>, p: PostParams) {
        unsafe {
            let full = (self.size.0 as i32, self.size.1 as i32);
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);
            gl.disable(glow::SCISSOR_TEST);
            if let Some(m) = &self.multi {
                // average the samples into the ordinary textures, one colour target at a time, and the depth with the first
                gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(m.fbo));
                gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(self.fbo));
                let (w, h) = full;
                for (at, targets, mask) in [
                    (glow::COLOR_ATTACHMENT0, [glow::COLOR_ATTACHMENT0, glow::NONE], glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT),
                    (glow::COLOR_ATTACHMENT1, [glow::NONE, glow::COLOR_ATTACHMENT1], glow::COLOR_BUFFER_BIT),
                ] {
                    gl.read_buffer(at);
                    gl.draw_buffers(&targets);
                    gl.blit_framebuffer(0, 0, w, h, 0, 0, w, h, mask, glow::NEAREST);
                }
                gl.read_buffer(glow::COLOR_ATTACHMENT0);
            }
            gl.bind_vertex_array(Some(self.vao));
            // bloom: down from the glow target to a sixteenth, then back up, adding each level onto the one above
            let mut src = (self.glow, full);
            for t in &self.bloom {
                self.pass(gl, self.down, src.0, src.1, t, false);
                src = (t.tex, t.size);
            }
            for k in (0..self.bloom.len() - 1).rev() {
                let s = &self.bloom[k + 1];
                self.pass(gl, self.up, s.tex, s.size, &self.bloom[k], true);
            }
            // the soft copy for tilt-shift: the picture down to a quarter and back to half
            if p.tilt > 0.0 {
                self.pass(gl, self.down, self.color, full, &self.soft[0], false);
                self.pass(gl, self.down, self.soft[0].tex, self.soft[0].size, &self.soft[1], false);
                self.pass(gl, self.up, self.soft[1].tex, self.soft[1].size, &self.soft[0], false);
            }
            gl.disable(glow::BLEND);
            // the final pass onto the screen (or the screenshot's buffer)
            gl.bind_framebuffer(glow::FRAMEBUFFER, out);
            gl.viewport(0, 0, full.0, full.1);
            let f = self.fin;
            gl.use_program(Some(f));
            let loc = |n: &str| gl.get_uniform_location(f, n);
            for (unit, tex, name) in [(0u32, self.color, "uScene"), (1, self.bloom[0].tex, "uBloom"), (2, self.soft[0].tex, "uSoft"), (3, self.depth, "uDepth")]
            {
                gl.active_texture(glow::TEXTURE0 + unit);
                gl.bind_texture(glow::TEXTURE_2D, Some(tex));
                gl.uniform_1_i32(loc(name).as_ref(), unit as i32);
            }
            gl.uniform_2_f32(loc("uTexel").as_ref(), 1.0 / full.0 as f32, 1.0 / full.1 as f32);
            gl.uniform_2_f32(loc("uNearFar").as_ref(), p.near, p.far);
            gl.uniform_1_f32(loc("uFocus").as_ref(), p.focus);
            gl.uniform_1_f32(loc("uTilt").as_ref(), p.tilt);
            gl.uniform_1_f32(loc("uBloomK").as_ref(), p.bloom);
            gl.uniform_1_f32(loc("uTime").as_ref(), p.time);
            let nt = p.no_tilt.map_or([2.0, 2.0, -1.0, -1.0], |r| {
                let (w, h) = (full.0 as f32, full.1 as f32);
                // pixels from the top to uv from the bottom
                [r[0] / w, 1.0 - (r[1] + r[3]) / h, (r[0] + r[2]) / w, 1.0 - r[1] / h]
            });
            gl.uniform_4_f32(loc("uNoTilt").as_ref(), nt[0], nt[1], nt[2], nt[3]);
            let (w, h) = (full.0 as f32, full.1 as f32);
            let mut lens = [0f32; 4 * MAX_LENSES];
            let mut kinds = [0f32; MAX_LENSES];
            let mut zs = [0f32; 4 * MAX_LENSES];
            let n = p.lenses.len().min(MAX_LENSES);
            for (i, l) in p.lenses.iter().take(n).enumerate() {
                lens[i * 4..i * 4 + 4].copy_from_slice(&[l.at[0] / w, 1.0 - l.at[1] / h, l.radius / h, l.strength.clamp(0.0, 1.0)]);
                kinds[i] = l.kind as u8 as f32;
                zs[i * 4..i * 4 + 4].copy_from_slice(&[l.depth, l.world_radius, l.spare_player as u8 as f32, 0.0]);
            }
            gl.uniform_4_f32_slice(loc("uLensZ").as_ref(), &zs);
            let pm = p.player.unwrap_or_default();
            gl.uniform_4_f32(loc("uPlayer").as_ref(), pm.at[0] / w, 1.0 - pm.at[1] / h, pm.radius / h, pm.depth);
            gl.uniform_1_f32(loc("uPlayerSize").as_ref(), pm.size);
            gl.uniform_4_f32_slice(loc("uLens").as_ref(), &lens);
            gl.uniform_1_f32_slice(loc("uLensKind").as_ref(), &kinds);
            gl.uniform_1_i32(loc("uLensN").as_ref(), n as i32);
            gl.uniform_1_f32(loc("uAspect").as_ref(), w / h);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, None);
            gl.enable(glow::DEPTH_TEST);
        }
    }
}
