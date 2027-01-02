//! P0 renderer: one shader, one unit-cube mesh, drawn many times (floor grid, pillars, the mech). Enough to see motion and
//! check scale; instancing, the real bot builder and the fluorescent look come in later phases. Conventions:
//! +X right, +Y up, -Z forward, 1 unit = 1 m, positive yaw turns clockwise seen from above.

mod camera;
mod hud_view;
mod scene;
mod studio;

use crate::effects::Effects;
use crate::gfx::Gfx;
use crate::hud::{GameHud, Hud, HudFrame, HudTheme};
use crate::scenery::{self, Room, Theme};
use glam::{Mat4, Vec3};
use pixbots_build::BodySlot;
use pixbots_build::PartMesh;
use pixbots_sim::world::{TABLE_HALF_X, TABLE_HALF_Z};
use pixbots_sim::MAX_WEAPON_RANGE;
use pixbots_sim::SYNERGIES;
use pixbots_sim::{MapLayout, TableRect};
use pixbots_sim::{Pillar, Snapshot};
use scene::Pass;
use std::cell::{Cell, RefCell};

/// One person on the cutscene stage this frame.
pub struct CutsceneActor {
    /// Normalised viewport position from the scene file (x along the counter, y unused for depth).
    pub pos: [f32; 2],
    pub flipped: bool,
    pub shake: f32,
    /// A motion step's or clip's offsets (`pixbots_build::motion`).
    pub motion: pixbots_build::motion::Motion,
    pub speaking: bool,
    /// The character sheet's idle settings (the stage's own constants without one; reps are perfectly still).
    pub idle: pixbots_build::character::Idle,
    pub colour: [f32; 3],
    pub scale: f32,
    /// A maker's rep (`reps::build_rep_mood`) instead of a bell: brand 0..8 and whether he has turned cold. Reps do not hum or hop.
    pub rep: Option<(usize, bool)>,
    /// A named kid, parent, inspector or prop (`cast::build_person`) instead of a bell.
    pub person: Option<crate::cast::Person>,
    /// A figure from the modtools (`fig:<id>`).
    pub custom: Option<String>,
}

/// Everything the cutscene stage needs for one frame.
pub struct CutsceneFrame {
    /// Major Tom is up on a wall shelf in this scene, not on the counter.
    pub cat_on_shelf: bool,
    pub actors: Vec<CutsceneActor>,
    /// Named camera: wide, two, close, low.
    pub shot: String,
    /// Seconds to move to this shot (0: an instant cut).
    pub glide: f32,
    pub elapsed: f32,
    /// The shop window's look (the story's quiet channel).
    pub window: scenery::WindowSky,
    /// The line on screen: (name, text, characters shown, complete).
    pub line: Option<(String, String, usize, bool)>,
}

struct CutStage {
    cat_on_shelf: bool,
    window: scenery::WindowSky,
    set: Option<StaticMesh>,
    figures: Vec<(([f32; 3], Option<(usize, bool)>, Option<crate::cast::Person>, Option<String>), Option<StaticMesh>)>,
}

/// Static scenery meshes uploaded for one (map, theme, room): the restyled pillars and dressing, and the room.
struct StaticMesh {
    vao: glow::VertexArray,
    _vbo: glow::Buffer,
    count: i32,
}

struct Scenery {
    key: (MapLayout, Theme, Room, Option<[u8; 8]>, bool),
    dressing: Option<StaticMesh>,
    room: Option<StaticMesh>,
}

/// A camera higher than this over the table is looking down from above the room.
const OVERHEAD_HEIGHT: f32 = 150.0;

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
uniform int uKind;      // 0 = solid, 1 = floor pattern, 2 = per-vertex colour (bot blocks), 3 = unlit (effects), 4 = scenery (vertex colour, > 1.0 = emissive)
uniform vec3 uCam;
uniform int uPattern;   // floor pattern for kind 1 (see scenery.rs Theme::floor)
uniform vec3 uCol2;
uniform vec3 uAccent;
uniform vec3 uFogCol;
uniform vec2 uFog;      // x = distance over which fog ramps in, y = strongest mix
uniform vec4 uClipA;    // two world-space half-spaces; fragments with a negative distance to either are dropped (the scrolling ad boards)
uniform vec4 uClipB;
uniform float uFlash;   // a bot's hit flash: how far its colour goes to white (0..1)
uniform float uGhost;   // a cloaked bot: how far it fades into a shimmer (0..1)
uniform float uTime;    // seconds of play (the shimmer moves)
uniform float uAlpha;   // kind 5: the disc's strongest opacity
uniform vec3 uBlob;     // kind 5: the disc's centre (x, z) and radius
uniform vec4 uNight;    // the shop at night (the title screen): a desk lamp's pool at (x, z), its radius, and how far into night (0 = day)
layout(location = 0) out vec4 oColor;
layout(location = 1) out vec4 oGlow;   // the glow target (post.rs): only emissive surfaces write colour here; ignored without post-processing
float hash21(vec2 p){ p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
float vnoise(vec2 p){
    vec2 i = floor(p), f = fract(p); f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash21(i), hash21(i + vec2(1.0, 0.0)), f.x), mix(hash21(i + vec2(0.0, 1.0)), hash21(i + vec2(1.0, 1.0)), f.x), f.y);
}
// 1 on a line of half-width w (metres) repeating every `period`, anti-aliased by the pixel footprint
float band(float x, float period, float w){
    float d = abs(fract(x / period - 0.5) - 0.5) * period;
    float aa = max(fwidth(x), 0.0001);
    return 1.0 - smoothstep(w - aa, w + aa, d);
}
vec3 floorColour(vec2 p, vec3 base){
    if (uPattern == 1) {            // felt with painted roads
        float n = vnoise(p / 3.0) * 0.08 + vnoise(p / 0.9) * 0.05;
        vec3 c = base * (0.92 + n * 2.0);
        float roadH = 1.0 - smoothstep(12.0 - fwidth(p.y), 12.0 + fwidth(p.y), abs(p.y));
        float roadV = band(p.x + 150.0, 300.0, 12.0);
        float road = max(roadH, roadV);
        c = mix(c, uCol2 * (0.95 + n), road);
        float dashH = roadH * (1.0 - smoothstep(0.7, 0.9, abs(p.y))) * step(fract(p.x / 18.0), 0.55);
        float dashV = roadV * band(p.x + 150.0, 300.0, 0.8) * step(fract(p.y / 18.0), 0.55);
        return mix(c, uAccent, max(dashH, dashV));
    }
    if (uPattern == 2) {            // dungeon flagstones
        vec2 id = floor(p / 24.0);
        float tone = 0.82 + 0.3 * hash21(id);
        vec3 c = base * tone * (0.93 + 0.14 * vnoise(p / 1.7));
        float mortar = max(band(p.x, 24.0, 0.6), band(p.y, 24.0, 0.6));
        return mix(c, uCol2, mortar * 0.9);
    }
    if (uPattern == 3) {            // cathedral marble checker with gold inlay
        vec2 cell = floor(p / 30.0);
        vec3 c = mix(base, uCol2, mod(cell.x + cell.y, 2.0));
        c *= 0.95 + 0.08 * vnoise(p / 5.0);
        float inlay = max(band(p.x, 120.0, 0.9), band(p.y, 120.0, 0.9));
        return mix(c, uAccent, inlay * 0.85);
    }
    if (uPattern == 4) {            // sci-fi deck plating with lit seams
        vec2 id = floor(p / 16.0);
        vec3 c = base * (0.85 + 0.3 * hash21(id));
        c = mix(c, uAccent * 0.55, step(0.94, hash21(id + 7.0)) * 0.55);
        float seam = max(band(p.x, 16.0, 0.35), band(p.y, 16.0, 0.35));
        return mix(c, uAccent, seam * 0.6);
    }
    if (uPattern == 5) {            // city blocks: asphalt, centre lines, pavements
        vec2 q = abs(mod(p + 75.0, 150.0) - 75.0);          // distance to the nearest road centre line, per axis
        float roadX = 1.0 - smoothstep(15.0 - fwidth(p.x), 15.0 + fwidth(p.x), q.x);
        float roadY = 1.0 - smoothstep(15.0 - fwidth(p.y), 15.0 + fwidth(p.y), q.y);
        float walk = (1.0 - smoothstep(21.0 - fwidth(p.x), 21.0 + fwidth(p.x), min(q.x, q.y) < 15.0 ? 99.0 : min(q.x, q.y)));
        vec3 c = base * (0.94 + 0.08 * vnoise(p / 4.0));
        c = mix(c, base * 1.12, walk);
        c = mix(c, uCol2, max(roadX, roadY));
        float lineX = roadX * band(p.x + 75.0, 150.0, 0.7) * step(fract(p.y / 14.0), 0.5);
        float lineY = roadY * band(p.y + 75.0, 150.0, 0.7) * step(fract(p.x / 14.0), 0.5);
        return mix(c, uAccent, max(lineX, lineY));
    }
    if (uPattern == 7) {            // farm fields: a patchwork of ploughed earth, crop rows, wheat and pasture, hedgerows between
        vec2 cell = floor(p / 180.0);
        vec2 q = p - cell * 180.0;
        float kind = hash21(cell);
        float across = step(0.5, hash21(cell + 7.0));            // rows run along x or along y, field by field
        float r = mix(q.y, q.x, across);
        float n = vnoise(p / 6.0) * 0.12 + vnoise(p / 30.0) * 0.10;
        vec3 earth = base * (0.85 + n);
        vec3 c;
        if (kind < 0.30) {                                        // ploughed: dark furrows
            c = earth * (0.78 + 0.30 * band(r, 6.0, 2.2));
        } else if (kind < 0.62) {                                 // crop rows: green on earth
            c = mix(earth, uCol2 * (0.9 + n), band(r, 7.0, 3.4));
        } else if (kind < 0.86) {                                 // wheat: gold, swaying shades
            c = uAccent * (0.88 + n + 0.06 * sin(r * 0.9 + vnoise(p / 50.0) * 6.0));
        } else {                                                  // pasture
            c = uCol2 * (0.78 + n * 1.4);
        }
        vec2 e = min(q, 180.0 - q);                               // hedgerows along every field's edge
        float hedge = 1.0 - smoothstep(3.5, 5.0, min(e.x, e.y));
        c = mix(c, vec3(0.16, 0.30, 0.12) * (0.8 + n), hedge);
        return c;
    }
    if (uPattern == 6) {            // dust bowl: sand drifts and furrowed fields
        float n = vnoise(p / 40.0) * 0.6 + vnoise(p / 9.0) * 0.3 + vnoise(p / 2.5) * 0.1;
        vec3 c = mix(base, uCol2, n * 0.8);
        float field = step(0.5, hash21(floor(p / 200.0)));
        c *= 1.0 - 0.22 * field * band(p.y, 7.0, 1.6);
        return c;
    }
    vec2 g = p / 20.0;                // 0: the neoprene mat with a 20 m grid
    vec2 f = abs(fract(g - 0.5) - 0.5) / max(fwidth(g), vec2(0.0001));
    float line = 1.0 - min(min(f.x, f.y), 1.0);
    return mix(base, uAccent, line * 0.7);
}
// night: the room drops to a cool dark blue and a warm desk lamp lights a pool round the bot; emissive signs and lights are left alone
vec3 nightLit(vec3 c, vec3 w) {
    if (uNight.w <= 0.0) return c;
    float d = length(w.xz - uNight.xy) / max(uNight.z, 1.0);
    float pool = exp(-d * d);
    vec3 k = vec3(0.09, 0.11, 0.20) + vec3(1.30, 1.02, 0.70) * pool;
    return mix(c, c * k, uNight.w);
}
void main(){
    oGlow = vec4(0.0, 0.0, 0.0, 1.0);
    if (uKind == 4) {               // static scenery: lit vertex colours; a channel above 1.0 marks an emissive surface
        if (dot(uClipA.xyz, vW) + uClipA.w < 0.0 || dot(uClipB.xyz, vW) + uClipB.w < 0.0) discard;
        float m = max(vC.r, max(vC.g, vC.b));
        vec3 nn = normalize(vN);
        float k = max(dot(nn, normalize(vec3(0.15, 1.0, 0.25))), 0.0);
        vec3 col = (m > 1.0) ? vC / m : nightLit(vC * (0.55 + 0.6 * k), vW);
        if (m > 1.0 && uNight.w > 0.0) {
            // after hours the white ceiling panels are off (a faint glow left); the coloured signs and boards stay lit
            float sat = (max(col.r, max(col.g, col.b)) - min(col.r, min(col.g, col.b))) / max(max(col.r, max(col.g, col.b)), 0.001);
            col *= mix(1.0, mix(0.12, 1.0, smoothstep(0.15, 0.45, sat)), uNight.w);
        }
        float fg = clamp(length(vW - uCam) / uFog.x, 0.0, 1.0);
        oColor = vec4(mix(col, uFogCol, fg * uFog.y), 1.0);
        if (m > 1.0) oGlow = vec4(col * 0.8 * (1.0 - fg * uFog.y), 1.0);
        return;
    }
    if (uKind == 3) { oColor = vec4(uColor, 1.0); oGlow = vec4(uColor * 0.85, 1.0); return; }   // unlit (tracers, flashes, sparks): they glow
    if (uKind == 6) {               // a bot's shadow, flattened onto the table: drawn with the darker-wins blend, so overlaps stay one even tone
        float far = clamp(length(vW - uCam) / uFog.x, 0.0, 1.0);
        oColor = vec4(mix(nightLit(uColor, vW), uFogCol, far * uFog.y), 1.0);
        oGlow = vec4(1.0);
        return;
    }
    if (uKind == 5) {               // a soft disc on the table (contact shadows, scorch marks): uColor at uAlpha in the middle, fading out
        float d = length(vW.xz - uBlob.xy) / max(uBlob.z, 0.001);
        float a = (1.0 - smoothstep(0.45, 1.0, d)) * uAlpha;
        if (a < 0.004) discard;
        oColor = vec4(uColor, a);
        oGlow = vec4(0.0, 0.0, 0.0, a);
        return;
    }
    vec3 n = normalize(vN);
    vec3 base = (uKind == 2) ? vC * uColor : uColor;
    float lamp = (uKind == 2) ? max(vC.r, max(vC.g, vC.b)) : 0.0;   // a bot's own lights: a channel above 1.0, like the scenery's
    if (lamp > 1.0) base /= lamp;
    if (uKind == 1) base = floorColour(vW.xz, base);
    vec3 lit;
    if (uKind == 1) {
        // the table: the fluorescent overhead, as it always was
        float key = max(dot(n, normalize(vec3(0.15, 1.0, 0.25))), 0.0);
        lit = base * (0.50 + 0.62 * key);
    } else {
        // bots and props (the report, item 1): a cool sky above and a warm bounce off the table (hemispheric ambient), a wrapped key so the
        // shading rolls round the boxes, a top lift, and a rim of light on the edges that face away from the camera
        vec3 L = normalize(vec3(0.15, 1.0, 0.25));
        float wrapd = max((dot(n, L) + 0.4) / 1.4, 0.0);
        vec3 amb = mix(vec3(0.62, 0.57, 0.52), vec3(1.0, 1.02, 1.08), n.y * 0.5 + 0.5) * 0.42;
        lit = base * (amb + 0.62 * wrapd) * (1.0 + 0.15 * n.y);
        vec3 V = normalize(uCam - vW);
        float rim = pow(1.0 - max(dot(n, V), 0.0), 4.0) * 0.3;
        lit += rim * (0.35 + 0.65 * base) * vec3(0.9, 0.95, 1.05);
        if (uKind == 2) {
            // painted metal: a tight highlight from the overhead light, stronger toward the edge of sight
            float spec = pow(max(dot(n, normalize(L + V)), 0.0), 36.0);
            lit += spec * 0.22 * (0.4 + 0.6 * base) * uColor;
        }
        // a wreck's lights are out (it is drawn with a dark tint)
        float on = (lamp > 1.0 && uColor.r > 0.5) ? 1.0 : 0.0;
        lit = mix(lit, base, on);
        lit = mix(lit, vec3(1.0), uFlash);
        oGlow = vec4(vec3(uFlash * 0.7) + base * 0.55 * on * (1.0 - uGhost), 1.0);
        if (uGhost > 0.0) {
            // a heat-haze of the room's own colour, with bands of light running up it
            float band = 0.5 + 0.5 * sin(vW.y * 0.7 + vW.x * 0.12 + uTime * 5.0);
            lit = mix(lit, uFogCol, 0.82 * uGhost) + vec3(0.22, 0.28, 0.4) * band * band * 0.35 * uGhost;
        }
    }
    lit = nightLit(lit, vW);
    float fog = clamp(length(vW - uCam) / uFog.x, 0.0, 1.0);
    lit = mix(lit, uFogCol, fog * uFog.y);
    oColor = vec4(lit, 1.0);
}"#;

pub struct GpuPart {
    slot: BodySlot,
    /// Which piece of an articulated leg this is (a leg is uploaded as pelvis, thigh, shin and foot), with the joint data for the hinges.
    seg: LegSeg,
    joints: Option<pixbots_build::LegJoints>,
    /// Where an arm hangs from (bbox centre x, top y, centre z): the shoulder the crawl animation swings it about.
    pivot: [f32; 3],
    vao: glow::VertexArray,
    _vbo: glow::Buffer,
    count: i32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LegSeg {
    Whole,
    Pelvis,
    Thigh,
    Shin,
    Foot,
}

/// A bot's blocks, uploaded once (one draw call per body part).
pub struct GpuBot {
    parts: Vec<GpuPart>,
    /// The garage roll for this bot (its cubes and their flat plates), if it has one.
    roll: Option<RollGpu>,
}

/// A bot's roll uploaded: the per-cell records (animated on the CPU each frame) and a dynamic vertex buffer sized for the worst case.
struct RollGpu {
    cells: Vec<pixbots_build::RollCell>,
    radius: f32,
    vao: glow::VertexArray,
    vbo: glow::Buffer,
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
    /// Garage roll: 0 = the folded mech, 1 = flat plates on the table (only the player's bot rolls).
    pub roll: f32,
    /// The plate under the garage crosshair (index into the roll's cells), drawn raised.
    pub roll_pick: Option<usize>,
    /// Walk / crawl cycle from the sim: (phase, amplitude).
    pub gait: (f32, f32),
    /// The legs are gone: the torso lies on the table and drags itself along (arms pull, the body rocks).
    pub toppled: bool,
    /// How big the bot is against the world (the sim's per-bot scale): its meshes are authored at one size and drawn this many times it.
    pub scale: f32,
    /// Its hit flash (0..1): the bot goes white for a moment when hit.
    pub flash: f32,
    /// Cloaked and out of reach (0..1): drawn as a faint shimmer of the room behind it, never fully gone (the report, item 11).
    pub ghost: f32,
    /// How it carries its weight (`feel::Weight`): the arms' recoil (0..1), and its lean sideways and forward (radians).
    pub recoil: f32,
    pub lean: (f32, f32),
}

/// How far a bot's shadow slants across the table for each metre of its height (x, z).
const SHADOW_SLANT: (f32, f32) = (0.42, 0.34);

/// What the client's feel (`feel.rs`) hands the renderer each frame.
#[derive(Clone, Debug, Default)]
pub struct FeelView {
    /// The camera shake: yaw, pitch and roll (radians).
    pub shake: (f32, f32, f32),
    pub scorches: Vec<crate::feel::Scorch>,
    /// Damage numbers: where (world), the text, its scale, alpha, and whether it was the kill.
    pub numbers: Vec<([f32; 3], String, f32, f32, bool)>,
    /// Where the player was hurt from: world bearing and alpha.
    pub hurt: Vec<(f32, f32)>,
    pub hurt_flash: f32,
    pub low_pulse: f32,
    /// The end-of-wave tally while it shows: its title and lines.
    pub tally: Option<(String, Vec<(String, String, [f32; 3], f32)>)>,
    pub reveal: Vec<(String, u8, f32, f32, f32)>,
    /// The boss bar: name, body left, trailing chip, and the intro card's alpha.
    pub boss: Option<(String, f32, f32, f32)>,
    /// How far the camera sits below (metres): the landing dip and the walk's bob (drawn view only, like the shake).
    pub bob: f32,
    /// The death screen: what hurt the player most, while its bot is down.
    pub down: Option<Vec<(String, f32)>>,
    /// The enemy the player has locked, and what it is called.
    pub target: Option<(pixbots_sim::Locked, String)>,
    /// What it is doing.
    pub target_doing: Vec<&'static str>,
}

#[derive(Clone, Copy)]
pub enum View {
    /// Drive camera, one of the five MechWarrior-style views.
    /// `zoom`: how far the outside cameras stand, as a multiple of the usual distance.
    Drive { cam: CamMode, zoom: f32 },
    /// Garage turntable: bot shown with straight legs and torso, camera orbiting by `orbit` radians.
    /// A cutscene: the frame comes from `Renderer::set_cutscene`.
    Cutscene,
    Garage {
        orbit: f32,
        unroll: f32,
        /** radius of the flat layout (m), so the camera frames it */
        fit: f32,
        /** the flat screen: the bot large behind the grid */
        flat: bool,
    },
    /// Free camera: orbit the bot by yaw/pitch (radians) at `dist` metres; the torso is not steered by the mouse.
    Free { yaw: f32, pitch: f32, dist: f32, focus: Option<[f32; 3]> },
    /// Strategic top-down RTS view (Carrier mode): camera looks down at `[pan[0], 0.0, pan[1]]` from height `zoom`.
    Strategic { pan: [f32; 2], zoom: f32 },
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

#[cfg(test)]
#[allow(dead_code)]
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
    u_pattern: Option<glow::UniformLocation>,
    u_col2: Option<glow::UniformLocation>,
    u_accent: Option<glow::UniformLocation>,
    u_fog_col: Option<glow::UniformLocation>,
    u_fog: Option<glow::UniformLocation>,
    u_clip_a: Option<glow::UniformLocation>,
    u_clip_b: Option<glow::UniformLocation>,
    u_flash: Option<glow::UniformLocation>,
    u_ghost: Option<glow::UniformLocation>,
    u_time: Option<glow::UniformLocation>,
    u_alpha: Option<glow::UniformLocation>,
    u_blob: Option<glow::UniformLocation>,
    u_night: Option<glow::UniformLocation>,
    /// The shop at night (`set_night`): the lamp's (x, z), its pool's radius, and how far into night (0 = day).
    night: Cell<[f32; 4]>,
    /// Photo mode is on: nothing of the HUD is drawn.
    photo: Cell<bool>,
    range: RefCell<Option<crate::range::Panel>>,
    sheet: RefCell<Option<crate::garage::sheet::Sheet>>,
    /// The client's feel (`feel.rs`): the camera shake, scorch marks, damage numbers and where the player was hurt, set each frame.
    feel: RefCell<FeelView>,
    /// The post-processing chain (post.rs), made on first use and remade when the window size changes; whether it is on, its strengths
    /// (tilt-shift, bloom), and whether the scene is being drawn into it right now.
    post: RefCell<Option<crate::post::Post>>,
    post_on: Cell<bool>,
    /// Samples a pixel for the scene (1 = off): see `post::Multi`.
    samples: Cell<i32>,
    /// Miniature bases: under the player's bot, under enemy bots, under vehicles (Settings).
    bases: Cell<[bool; 3]>,
    post_k: Cell<(f32, f32)>,
    post_active: Cell<bool>,
    /// The look: terrain theme and room (variants, chosen with --theme / --room), and their static meshes, rebuilt when the map changes.
    look: Cell<(Theme, Room)>,
    /// The shop's stock level per maker (0..1) when the vendors' bays are shown (`--shelves`); quantised to sixteenths so the room is rebuilt only when a bay changes.
    shelves: Cell<Option<[f32; 8]>>,
    scenery: RefCell<Option<Scenery>>,
    /// The terrain pieces' static mesh, with the (generation, piece count) it was built for.
    terrain_mesh: RefCell<Option<((u32, usize), Option<StaticMesh>)>>,
    /// A generated table (recipe pieces) is on the board: the old pillar lattice is gone, so it is not dressed.
    recipe_terrain: Cell<bool>,
    /// The scrolling ad tape: its text, mesh and length (None until the story turns the boards on).
    ticker: RefCell<Option<(String, Option<StaticMesh>, f32)>>,
    ticker_text: RefCell<Option<String>>,
    /// Major Tom: the happy body, the crouched body and the tail (each uploaded once).
    tom: RefCell<Option<[Option<StaticMesh>; 4]>>,
    cut: RefCell<Option<CutsceneFrame>>,
    /// The DIY builder's scene while it is open (builder.rs).
    builder: RefCell<Option<crate::builder::BuilderFrame>>,
    /// The 3D Kit Sculpting studio while it is open (sculpt.rs).
    sculpt: RefCell<Option<crate::sculpt::SculptFrame>>,
    /// The 3D Paint Shop workbench lines while it is open.
    paint_bench: RefCell<Option<Vec<String>>>,
    /// Hobby workbench mesh (uploaded once, reused by DIY builder, Kit Sculpting, and Paint Shop).
    workbench: RefCell<Option<StaticMesh>>,
    /// The garage inspector: what the crosshair is over (title, detail), or None.
    inspector: RefCell<Option<(String, String)>>,
    garage_cursor: Cell<Option<[f32; 2]>>,
    /// The system's pointer is on screen: the garage's own crosshair is not drawn.
    pointer_shown: Cell<bool>,
    note: RefCell<Option<(String, f32)>>,
    loot_ui: RefCell<crate::hud::LootHud>,
    /// The fire groups panel: (line, held) for each group in use.
    fire_groups: RefCell<Vec<(String, bool)>>,
    /// The hit marker on the reticle: (0 to 1 strength, whether it was a kill).
    hit_marker: std::cell::Cell<(f32, bool)>,
    /// The garage editor: plate tints for the energy view (one per roll cell) and the right-hand panel.
    roll_tints: RefCell<Vec<Option<[f32; 3]>>>,
    garage_panel: RefCell<Option<crate::garage::Panel>>,
    /// The flat garage screen (when it is the garage view in use).
    flat: RefCell<Option<crate::flat::Flat>>,
    carrier_setup: RefCell<Option<crate::hud::CarrierSetupView>>,
    carrier_bar: RefCell<Option<crate::hud::CarrierBarView>>,
    menu: RefCell<Option<crate::menu::MenuView>>,
    run_label: RefCell<Option<String>>,
    warroom: RefCell<Option<crate::warroom::WarRoomHud>>,
    board: RefCell<Option<crate::hud::TournamentBoard>>,
    /// Packet-driven weapons: the HUD shows the charge meter instead of the four-weapon roster.
    packet_mode: std::cell::Cell<bool>,
    /// The keys the HUD's hints name, as bound now: use power, next power, drone orders, cloak, smoke, heal.
    hint_keys: RefCell<[String; 6]>,
    /// Debug: draw one character full-length where the player stands (0 Frank, 1 to 7 the makers' reps, 8 Major Tom), for the character sheet.
    lineup: std::cell::Cell<Option<usize>>,
    lineup_mesh: RefCell<Option<(usize, Option<StaticMesh>)>>,
    lineup_floor: RefCell<Option<Option<StaticMesh>>>,
    lineup_all: RefCell<Vec<Option<StaticMesh>>>,
    lineup_cast: RefCell<Vec<Option<StaticMesh>>>,
    lineup_yaw: std::cell::Cell<f32>,
    /// A game mode's status line, shown bottom centre (empty: none).
    pub banner: std::cell::RefCell<String>,
    /// A subtitle for a sound (and Major Tom's mood), drawn near the bottom of the screen.
    subtitle: RefCell<Option<String>>,
    stage: RefCell<Option<CutStage>>,
    cut_cam: Cell<(Vec3, Vec3, f32)>,
    cut_last: Cell<f32>,
    roll_scratch: RefCell<Vec<pixbots_build::Vertex>>,
    hud: Hud,
    pillars: RefCell<Vec<Pillar>>,
    extents: Cell<[f32; 2]>,
    map: RefCell<MapLayout>,
    /// Last frame's camera, for turning a cursor position into a world ray.
    last_vp: Cell<Mat4>,
    last_eye: Cell<Vec3>,
    rts_selected: RefCell<Vec<usize>>,
    /// Bot-local eye position for the first-person views (metres).
    pub eye_local: [f32; 3],
}

/// The colour of a capture ring and its buff chip.
/// A vent's resting crack: dim but visible.
fn hot_dim(hot: [f32; 3], cool: [f32; 3]) -> [f32; 3] {
    [cool[0] * 0.5 + hot[0] * 0.3, cool[1] * 0.5 + hot[1] * 0.3, cool[2] * 0.5 + hot[2] * 0.3]
}

pub fn zone_rgb(k: pixbots_sim::zones::BuffKind) -> [f32; 3] {
    use pixbots_sim::zones::BuffKind::*;
    match k {
        Weapons => [1.0, 0.50, 0.20],
        Armor => [0.30, 0.60, 1.00],
        Speed => [1.0, 0.90, 0.30],
        Regen => [0.30, 1.00, 0.50],
    }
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

impl Renderer {
    pub fn new(gl: &Gfx) -> Result<Self, String> {
        let prog = gl.program(VS, FS)?;
        let verts = cube_vertices();
        let vao = gl.create_vertex_array()?;
        let vbo = gl.create_buffer()?;
        gl.bind_vertex_array(Some(vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
        gl.buffer_data(glow::ARRAY_BUFFER, &verts, glow::STATIC_DRAW);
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
            u_pattern: gl.get_uniform_location(prog, "uPattern"),
            u_col2: gl.get_uniform_location(prog, "uCol2"),
            u_accent: gl.get_uniform_location(prog, "uAccent"),
            u_fog_col: gl.get_uniform_location(prog, "uFogCol"),
            u_fog: gl.get_uniform_location(prog, "uFog"),
            u_clip_a: gl.get_uniform_location(prog, "uClipA"),
            u_clip_b: gl.get_uniform_location(prog, "uClipB"),
            u_flash: gl.get_uniform_location(prog, "uFlash"),
            u_ghost: gl.get_uniform_location(prog, "uGhost"),
            u_time: gl.get_uniform_location(prog, "uTime"),
            u_alpha: gl.get_uniform_location(prog, "uAlpha"),
            u_blob: gl.get_uniform_location(prog, "uBlob"),
            u_night: gl.get_uniform_location(prog, "uNight"),
            night: Cell::new([0.0; 4]),
            photo: Cell::new(false),
            range: RefCell::new(None),
            sheet: RefCell::new(None),
            feel: RefCell::new(FeelView::default()),
            post: RefCell::new(None),
            post_on: Cell::new(true),
            samples: Cell::new(1),
            bases: Cell::new([true; 3]),
            post_k: Cell::new((0.7, 0.35)),
            post_active: Cell::new(false),
            look: Cell::new((Theme::Mat, Room::None)),
            shelves: Cell::new(None),
            scenery: RefCell::new(None),
            terrain_mesh: RefCell::new(None),
            recipe_terrain: Cell::new(false),
            ticker: RefCell::new(None),
            ticker_text: RefCell::new(None),
            tom: RefCell::new(None),
            cut: RefCell::new(None),
            builder: RefCell::new(None),
            sculpt: RefCell::new(None),
            paint_bench: RefCell::new(None),
            workbench: RefCell::new(None),
            inspector: RefCell::new(None),
            garage_cursor: Cell::new(None),
            pointer_shown: Cell::new(false),
            note: RefCell::new(None),
            loot_ui: RefCell::new(Default::default()),
            fire_groups: RefCell::new(Vec::new()),
            hit_marker: std::cell::Cell::new((0.0, false)),
            roll_tints: RefCell::new(Vec::new()),
            garage_panel: RefCell::new(None),
            flat: RefCell::new(None),
            carrier_setup: RefCell::new(None),
            carrier_bar: RefCell::new(None),
            menu: RefCell::new(None),
            run_label: RefCell::new(None),
            warroom: RefCell::new(None),
            board: RefCell::new(None),
            packet_mode: std::cell::Cell::new(false),
            hint_keys: RefCell::new(["G", "5", "N", "B", "CTRL", "Z"].map(String::from)),
            lineup: std::cell::Cell::new(None),
            lineup_mesh: RefCell::new(None),
            lineup_floor: RefCell::new(None),
            lineup_all: RefCell::new(Vec::new()),
            lineup_cast: RefCell::new(Vec::new()),
            lineup_yaw: std::cell::Cell::new(0.0),
            banner: Default::default(),
            subtitle: RefCell::new(None),
            stage: RefCell::new(None),
            cut_cam: Cell::new((Vec3::ZERO, Vec3::ZERO, 0.0)),
            cut_last: Cell::new(0.0),
            roll_scratch: RefCell::new(Vec::new()),
            hud: Hud::new(gl)?,
            pillars: RefCell::new(MapLayout::single().pillars()),
            map: RefCell::new(MapLayout::single()),
            extents: Cell::new([TABLE_HALF_X, TABLE_HALF_Z]),
            last_vp: Cell::new(Mat4::IDENTITY),
            last_eye: Cell::new(Vec3::ZERO),
            rts_selected: RefCell::new(Vec::new()),
            eye_local: [0.0, 22.0, -6.0],
            prog,
            vao,
            _vbo: vbo,
            count: (verts.len() / 6) as i32,
        })
    }

    /// Set (or clear) the garage inspector text shown at the lower left, with a crosshair at the screen centre.
    pub fn set_inspector(&self, text: Option<(String, String)>, cursor: Option<[f32; 2]>) {
        *self.inspector.borrow_mut() = text;
        self.garage_cursor.set(cursor);
    }

    /// Whether the system's own pointer shows; the garage then leaves its crosshair out, so there is one cursor and not two.
    pub fn set_pointer_shown(&self, shown: bool) {
        self.pointer_shown.set(shown);
    }

    /// Frank's sticky note (text, opacity), or None.
    pub fn set_subtitle(&self, text: Option<String>) {
        *self.subtitle.borrow_mut() = text;
    }

    pub fn set_lineup(&self, k: Option<usize>, yaw: f32) {
        self.lineup.set(k);
        self.lineup_yaw.set(yaw);
    }

    pub fn set_hint_keys(&self, keys: [String; 6]) {
        *self.hint_keys.borrow_mut() = keys;
    }

    pub fn set_packet_mode(&self, on: bool) {
        self.packet_mode.set(on);
    }

    /// The tournament board (the shop's wall during a tournament), or none.
    pub fn set_tournament_board(&self, board: Option<crate::hud::TournamentBoard>) {
        *self.board.borrow_mut() = board;
    }

    pub fn set_warroom(&self, hud: Option<crate::warroom::WarRoomHud>) {
        *self.warroom.borrow_mut() = hud;
    }

    pub fn set_run_label(&self, l: Option<String>) {
        *self.run_label.borrow_mut() = l;
    }

    /// Night in the shop (the title screen): a desk lamp's pool at (x, z) with this radius, `amount` 0 (day) to 1.
    pub fn set_night(&self, lamp: [f32; 2], radius: f32, amount: f32) {
        self.night.set([lamp[0], lamp[1], radius, amount.clamp(0.0, 1.0)]);
    }

    /// The Test Range's panel: while it is up it is the whole HUD, with the damage numbers.
    pub fn set_range(&self, p: Option<crate::range::Panel>) {
        *self.range.borrow_mut() = p;
    }

    pub fn set_sheet(&self, s: Option<crate::garage::sheet::Sheet>) {
        *self.sheet.borrow_mut() = s;
    }

    pub fn set_photo(&self, on: bool) {
        self.photo.set(on);
    }

    pub fn set_menu(&self, menu: Option<crate::menu::MenuView>) {
        *self.menu.borrow_mut() = menu;
    }

    pub fn set_flat(&self, flat: Option<crate::flat::Flat>) {
        *self.flat.borrow_mut() = flat;
    }

    pub fn set_carrier_bar(&self, view: Option<crate::hud::CarrierBarView>) {
        *self.carrier_bar.borrow_mut() = view;
    }

    pub fn set_carrier_setup(&self, view: Option<crate::hud::CarrierSetupView>) {
        *self.carrier_setup.borrow_mut() = view;
    }

    pub fn set_garage_editor(&self, tints: Vec<Option<[f32; 3]>>, panel: Option<crate::garage::Panel>) {
        *self.roll_tints.borrow_mut() = tints;
        *self.garage_panel.borrow_mut() = panel;
    }

    /// Post-processing on or off, and the tilt-shift and bloom strengths.
    /// Which miniature bases are drawn: [the player's bot, enemy bots, vehicles].
    pub fn set_bases(&self, on: [bool; 3]) {
        self.bases.set(on);
    }

    pub fn set_samples(&self, n: i32) {
        self.samples.set(n.max(1));
    }

    pub fn set_post(&self, on: bool, tilt: f32, bloom: f32) {
        self.post_on.set(on);
        self.post_k.set((tilt, bloom));
    }

    pub fn set_feel(&self, f: FeelView) {
        *self.feel.borrow_mut() = f;
    }

    /// A soft disc on the table (a contact shadow or a scorch mark), blended over what is there. Call between `blend_begin` and `blend_end`.
    fn draw_disc(&self, gl: &Gfx, x: f32, z: f32, r: f32, col: [f32; 3], alpha: f32, y: f32) {
        gl.uniform_3_f32(self.u_blob.as_ref(), x, z, r);
        gl.uniform_1_f32(self.u_alpha.as_ref(), alpha);
        self.draw_box(gl, Mat4::from_translation(Vec3::new(x, y, z)) * Mat4::from_scale(Vec3::new(r * 2.0, 0.1, r * 2.0)), col, 5);
    }

    pub fn set_hit_marker(&self, strength: f32, kill: bool) {
        self.hit_marker.set((strength, kill));
    }

    pub fn set_fire_groups(&self, groups: Vec<(String, bool)>) {
        *self.fire_groups.borrow_mut() = groups;
    }

    pub fn set_loot_ui(&self, ui: crate::hud::LootHud) {
        *self.loot_ui.borrow_mut() = ui;
    }

    /// Turn the table wall's scrolling ad boards on with this text (one line per notice, separated by newlines), or off with None.
    pub fn set_ticker(&self, text: Option<String>) {
        *self.ticker_text.borrow_mut() = text;
    }

    fn sync_ticker(&self, gl: &Gfx) {
        let want = self.ticker_text.borrow().clone();
        if self.ticker.borrow().as_ref().map(|t| &t.0) == want.as_ref() {
            return;
        }
        let new = want.map(|text| {
            let lines: Vec<String> = text.lines().map(str::to_string).collect();
            let (verts, len) = crate::ticker::build_tape(&crate::ticker::segments_for(&lines), 1.0);
            let mut m = scenery::Mesh::new();
            m.v = verts;
            (text, self.upload_static(gl, &m).ok().flatten(), len)
        });
        if let Some((_, Some(old), _)) = std::mem::replace(&mut *self.ticker.borrow_mut(), new) {
            gl.delete_vertex_array(old.vao);
            gl.delete_buffer(old._vbo);
        }
    }

    /// Draw Major Tom at `base` (his foot on the table, facing +x turned by `base`): the body in a pose, and the tail twitching about its base. `t` is seconds,
    /// `windup` 0..1 the crouch before a pounce, `airborne` is leaping (nose up), `flush` is the provoked colour.
    fn draw_tom(&self, gl: &Gfx, base: Mat4, crouch: bool, t: f32, windup: f32, airborne: bool, flush: bool) {
        self.draw_tom_posed(gl, base, crouch, t, windup, airborne, flush, Mat4::IDENTITY)
    }

    /// `draw_tom` with an extra turn of the body (a lunge, or lying on his back) applied inside `base`.
    #[allow(clippy::too_many_arguments)]
    fn draw_tom_posed(&self, gl: &Gfx, base: Mat4, crouch: bool, t: f32, windup: f32, airborne: bool, flush: bool, turn: Mat4) {
        if self.tom.borrow().is_none() {
            let up = |m: scenery::Mesh| self.upload_static(gl, &m).ok().flatten();
            *self.tom.borrow_mut() = Some([
                up(scenery::build_major_tom(scenery::TomPose::Happy)),
                up(scenery::build_major_tom(scenery::TomPose::Crouch)),
                up(scenery::build_tom_tail(scenery::TomPose::Happy)),
                up(scenery::build_tom_tail(scenery::TomPose::Crouch)),
            ]);
        }
        let guard = self.tom.borrow();
        let Some(meshes) = guard.as_ref() else { return };
        let pose = if crouch { scenery::TomPose::Crouch } else { scenery::TomPose::Happy };
        // the body: a wiggle of the haunches while he winds up to pounce, the nose up in the air
        let body = base * turn * Mat4::from_rotation_y(0.05 * windup * (t * 32.0).sin()) * Mat4::from_rotation_z(if airborne { 0.35 } else { 0.0 });
        let tint = if flush { [1.0, 0.78, 0.72] } else { [1.0, 1.0, 1.0] };
        gl.uniform_3_f32(self.u_color.as_ref(), tint[0], tint[1], tint[2]);
        gl.uniform_1_i32(self.u_kind.as_ref(), 4);
        if let Some(mesh) = &meshes[crouch as usize] {
            gl.uniform_matrix_4_f32_slice(self.u_model.as_ref(), false, &body.to_cols_array());
            gl.bind_vertex_array(Some(mesh.vao));
            gl.draw_arrays(glow::TRIANGLES, 0, mesh.count);
        }
        // the tail: a slow lazy sway when happy. Crouched it is flat and just above the rear feet, and it flips from side to side across the ground in a wide
        // fast sweep (a flail), faster and wider through the windup
        // (the crouched sweep is the sim's, so what the tail touches is what the tail hurts)
        let (sway, lift) = if crouch { (pixbots_sim::cat::tail_sway(t, windup), 0.0) } else { (0.22 * (t * 1.5).sin(), 0.0) };
        let tb = scenery::tom_tail_base(pose);
        let tail = body * Mat4::from_translation(Vec3::new(tb[0], tb[1], tb[2])) * Mat4::from_rotation_y(sway) * Mat4::from_rotation_z(-lift);
        if let Some(mesh) = &meshes[2 + crouch as usize] {
            gl.uniform_matrix_4_f32_slice(self.u_model.as_ref(), false, &tail.to_cols_array());
            gl.bind_vertex_array(Some(mesh.vao));
            gl.draw_arrays(glow::TRIANGLES, 0, mesh.count);
        }
        gl.bind_vertex_array(Some(self.vao));
    }

    /// Major Tom's visit: the landing shadow and a warning ring while he falls, the cat himself, and the swipe arc before a swipe lands.
    fn draw_cat(&self, gl: &Gfx, snap: &Snapshot) {
        let Some(cat) = snap.cat else { return };
        use pixbots_sim::cat::{Phase, LANDING_RADIUS, LEAP_SECONDS, LEAVE_SECONDS, SLAM_RADIUS, SWIPE_RADIUS, TELEGRAPH_SECONDS};
        let ring_at = |this: &Self, at: [f32; 2], r: f32, col: [f32; 3], pulse: f32| {
            for k in 0..28 {
                let a = k as f32 * std::f32::consts::TAU / 28.0;
                let m = Mat4::from_translation(Vec3::new(at[0] + a.cos() * r, 0.4, at[1] + a.sin() * r))
                    * Mat4::from_rotation_y(-a)
                    * Mat4::from_scale(Vec3::new(2.4, 0.5 + pulse, r * 0.23));
                this.draw_box(gl, m, col, 3);
            }
        };
        let t_now = snap.tick as f32 / pixbots_sim::TICK_HZ as f32;
        let ring = |this: &Self, r: f32, col: [f32; 3], pulse: f32| ring_at(this, cat.pos, r, col, pulse);
        let mut y = cat.y;
        let mut x_off = 0.0;
        let (mut crouch, mut shake) = (false, 0.0f32);
        match cat.phase {
            Phase::Telegraph => {
                let k = (cat.t / TELEGRAPH_SECONDS).clamp(0.0, 1.0);
                // a dark shadow disc that sharpens, and a red ring that tightens onto the landing circle
                self.draw_box(
                    gl,
                    Mat4::from_translation(Vec3::new(cat.pos[0], 0.25, cat.pos[1]))
                        * Mat4::from_scale(Vec3::new(LANDING_RADIUS * 1.8, 0.3, LANDING_RADIUS * 1.8)),
                    [0.18 - 0.1 * k, 0.12, 0.12],
                    3,
                );
                ring(self, LANDING_RADIUS, [1.0, 0.25 + 0.5 * (cat.t * 8.0).sin().abs(), 0.2], 0.3);
                y = 400.0 * (1.0 - k) * (1.0 - k); // he drops in from above
            }
            Phase::Sitting => {
                let w = cat.swipe_warning();
                if w > 0.0 {
                    ring(self, SWIPE_RADIUS * (0.4 + 0.6 * w), [1.0, 0.7, 0.15], 0.2);
                }
            }
            // provoked: crouched, flushed, ears back, tail twitching; a red ring grows over the half second before each swat, and an orange one
            // fills at the spot he is leaping to
            Phase::Hostile => {
                crouch = true;
                shake = 0.25;
                let w = cat.swat_windup();
                if w > 0.0 {
                    ring(self, pixbots_sim::cat::SWAT_RADIUS * (0.3 + 0.7 * w), [1.0, 0.2, 0.15], 0.5);
                }
                // the landing spot is rung from the moment he crouches, filling as the leap goes: the player has the whole wind-up and flight to leave it
                if cat.crouch_t > 0.0 {
                    ring_at(self, cat.leap_to, SLAM_RADIUS, [1.0, 0.45, 0.1], 0.2 + 0.4 * (t_now * 14.0).sin().abs());
                } else if cat.leap_t > 0.0 {
                    let p = 1.0 - cat.leap_t / LEAP_SECONDS;
                    ring_at(self, cat.leap_to, SLAM_RADIUS * (0.5 + 0.5 * p), [1.0, 0.3, 0.1], 0.7);
                }
            }
            Phase::Leaving => x_off = (cat.t / LEAVE_SECONDS) * 150.0,
        }
        let t = snap.tick as f32 / pixbots_sim::TICK_HZ as f32;
        let base = Mat4::from_translation(Vec3::new(cat.pos[0] + x_off + (t * 47.0).sin() * shake, y, cat.pos[1] + (t * 53.0).cos() * shake))
            * Mat4::from_rotation_y(-cat.facing);
        // playing with the wreck: a lunge when he bats it; on his back with the hind legs wound up and then snapping when he kicks it
        let smooth = |x: f32| {
            let x = x.clamp(0.0, 1.0);
            x * x * (3.0 - 2.0 * x)
        };
        let mut pose = Mat4::IDENTITY;
        if cat.toy > 0 {
            use pixbots_sim::cat::{PlayAct, KICK_AFTER};
            let sw = cat.swing();
            if sw > 0.0 {
                pose = Mat4::from_translation(Vec3::new(6.0 * sw, 0.0, 0.0)) * Mat4::from_rotation_z(-0.3 * sw);
            }
            if cat.act() == PlayAct::Kick {
                let roll = match cat.play_stage {
                    1 => smooth(cat.play_t / 0.3),
                    2 => 1.0,
                    3 => 1.0 - smooth((cat.play_t - (KICK_AFTER - 0.3)) / 0.3),
                    _ => 0.0,
                };
                if roll > 0.0 {
                    // the back to the table (the air tank is the tallest thing on it), the hind legs wriggling then kicking out
                    let pitch = if cat.play_stage == 1 {
                        0.3 * cat.kick_phase() * (t * 24.0).sin()
                    } else if cat.play_stage == 3 {
                        0.9 * (-cat.play_t * 7.0).exp()
                    } else {
                        0.0
                    };
                    let hip = Vec3::new(-12.0, 12.0, 0.0);
                    pose = Mat4::from_translation(Vec3::new(0.0, 26.0 * roll, 0.0))
                        * Mat4::from_rotation_x(std::f32::consts::PI * roll)
                        * Mat4::from_translation(hip)
                        * Mat4::from_rotation_z(pitch)
                        * Mat4::from_translation(-hip);
                }
            }
        }
        self.draw_tom_posed(gl, base, crouch, t, cat.pounce_windup(), cat.leap_t > 0.0, cat.phase == Phase::Hostile, pose);
    }

    /// Draw the scrolling boards: each free side of each table gets copies of the tape sliding along its inner face, clipped to the side's length.
    fn draw_ticker(&self, gl: &Gfx, snap: &Snapshot, eye: Vec3, time: f32) {
        let t = self.ticker.borrow();
        let Some((_, Some(mesh), len)) = t.as_ref() else { return };
        let wall_h = pixbots_sim::map::TABLE_WALL_HEIGHT;
        gl.uniform_3_f32(self.u_color.as_ref(), 1.0, 1.0, 1.0);
        gl.uniform_1_i32(self.u_kind.as_ref(), 4);
        gl.bind_vertex_array(Some(mesh.vao));
        for s in scenery::wall_sides(&snap.map) {
            let r = TableRect { centre: s.centre, half: s.half, yaw: s.yaw };
            let (hx, hz) = (s.half[0], s.half[1]);
            let (off, rot) = match s.side {
                0 => (Vec3::new(0.0, 0.0, -hz + 0.3), 0.0),
                1 => (Vec3::new(0.0, 0.0, hz - 0.3), std::f32::consts::PI),
                2 => (Vec3::new(-hx + 0.3, 0.0, 0.0), std::f32::consts::FRAC_PI_2),
                _ => (Vec3::new(hx - 0.3, 0.0, 0.0), -std::f32::consts::FRAC_PI_2),
            };
            let base = Mat4::from_translation(Vec3::new(r.centre[0], 0.0, r.centre[1]))
                * Mat4::from_rotation_y(-r.yaw)
                * Mat4::from_translation(off)
                * Mat4::from_rotation_y(rot);
            // skip sides far from the camera
            let mid = base.transform_point3(Vec3::ZERO);
            if (mid.x - eye.x).hypot(mid.z - eye.z) > s.len * 0.5 + VIEW_DISTANCE {
                continue;
            }
            let along = base.transform_vector3(Vec3::X); // the tape runs from board start to end along local x (a half-length either side of the origin)
            let start = base.transform_point3(Vec3::new(-s.len * 0.5, 0.0, 0.0));
            let end = base.transform_point3(Vec3::new(s.len * 0.5, 0.0, 0.0));
            gl.uniform_4_f32(self.u_clip_a.as_ref(), along.x, along.y, along.z, -along.dot(start));
            gl.uniform_4_f32(self.u_clip_b.as_ref(), -along.x, -along.y, -along.z, along.dot(end));
            let scroll = (time * 22.0) % len;
            let copies = (s.len / len).ceil() as i32 + 1;
            for k in 0..=copies {
                let x0 = -s.len * 0.5 - scroll + k as f32 * len;
                let m = base * Mat4::from_translation(Vec3::new(x0, wall_h * 0.5 - 3.5, 0.0));
                gl.uniform_matrix_4_f32_slice(self.u_model.as_ref(), false, &m.to_cols_array());
                gl.draw_arrays(glow::TRIANGLES, 0, mesh.count);
            }
        }
        gl.uniform_4_f32(self.u_clip_a.as_ref(), 0.0, 0.0, 0.0, 1.0);
        gl.uniform_4_f32(self.u_clip_b.as_ref(), 0.0, 0.0, 0.0, 1.0);
        gl.bind_vertex_array(Some(self.vao));
    }

    pub fn set_note(&self, note: Option<(String, f32)>) {
        *self.note.borrow_mut() = note;
    }

    /// Set (or clear) the cutscene to draw when the view is `View::Cutscene`.
    pub fn set_builder(&self, frame: Option<crate::builder::BuilderFrame>) {
        *self.builder.borrow_mut() = frame;
    }

    pub fn set_sculpt(&self, frame: Option<crate::sculpt::SculptFrame>) {
        *self.sculpt.borrow_mut() = frame;
    }

    pub fn set_paint_bench(&self, lines: Option<Vec<String>>) {
        *self.paint_bench.borrow_mut() = lines;
    }

    fn draw_workbench(&self, gl: &Gfx, model: Mat4) {
        if self.workbench.borrow().is_none() {
            let up = self.upload_static(gl, &scenery::build_workbench()).ok().flatten();
            *self.workbench.borrow_mut() = up;
        }
        if let Some(wb) = self.workbench.borrow().as_ref() {
            gl.uniform_3_f32(self.u_color.as_ref(), 1.0, 1.0, 1.0);
            gl.uniform_1_i32(self.u_kind.as_ref(), 4);
            gl.uniform_matrix_4_f32_slice(self.u_model.as_ref(), false, &model.to_cols_array());
            gl.bind_vertex_array(Some(wb.vao));
            gl.draw_arrays(glow::TRIANGLES, 0, wb.count);
            gl.bind_vertex_array(Some(self.vao));
        }
    }

    /// Draw a temporary list of `pixbots_build::mesh::Vertex` triangles.
    fn draw_temp_verts(&self, gl: &Gfx, verts: &[pixbots_build::mesh::Vertex], model: Mat4) {
        if verts.is_empty() {
            return;
        }
        let Ok((vao, vbo)) = gl.vertex_mesh() else { return };
        gl.buffer_data(glow::ARRAY_BUFFER, verts, glow::STREAM_DRAW);
        gl.uniform_3_f32(self.u_color.as_ref(), 1.0, 1.0, 1.0);
        gl.uniform_1_i32(self.u_kind.as_ref(), 4);
        gl.uniform_matrix_4_f32_slice(self.u_model.as_ref(), false, &model.to_cols_array());
        gl.draw_arrays(glow::TRIANGLES, 0, verts.len() as i32);
        gl.bind_vertex_array(Some(self.vao));
        gl.delete_buffer(vbo);
        gl.delete_vertex_array(vao);
    }

    /// The DIY builder: the part's blocks sitting on the hobby workbench, the block a click would place as a faint ghost, and the
    /// builder's text over it.
    fn draw_builder(&self, gl: &Gfx, size: (u32, u32), f: &crate::builder::BuilderFrame) {
        let aspect = size.0 as f32 / size.1.max(1) as f32;
        let (eye, target) = (Vec3::from(f.eye), Vec3::from(f.target));
        let vp = glam::camera::rh::proj::opengl::perspective(40f32.to_radians(), aspect.max(0.1), 1.0, 4000.0)
            * glam::camera::rh::view::look_at_mat4(eye, target, Vec3::Y);
        let b = crate::builder::BLOCK;
        gl.viewport(0, 0, size.0 as i32, size.1 as i32);
        gl.enable(glow::DEPTH_TEST);
        gl.enable(glow::CULL_FACE);
        gl.clear_color(0.14, 0.16, 0.21, 1.0);
        gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        gl.use_program(Some(self.prog));
        gl.uniform_matrix_4_f32_slice(self.u_vp.as_ref(), false, &vp.to_cols_array());
        gl.uniform_3_f32(self.u_cam.as_ref(), eye.x, eye.y, eye.z);
        gl.uniform_3_f32(self.u_fog_col.as_ref(), 0.14, 0.16, 0.21);
        gl.uniform_2_f32(self.u_fog.as_ref(), 5000.0, 0.0);
        gl.uniform_1_f32(self.u_flash.as_ref(), 0.0);
        gl.uniform_1_f32(self.u_ghost.as_ref(), 0.0);
        gl.bind_vertex_array(Some(self.vao));
        let floor = f.blocks.iter().map(|(c, _)| c[1]).fold(f32::MAX, f32::min) - b * 0.5 - 0.5;
        self.draw_workbench(gl, Mat4::from_translation(Vec3::new(target.x, floor, target.z)));
        for (c, col) in &f.blocks {
            self.draw_box(gl, Mat4::from_translation(Vec3::from(*c)) * Mat4::from_scale(Vec3::splat(b * 0.96)), *col, 0);
        }
        if let Some(g) = f.ghost {
            self.draw_box(gl, Mat4::from_translation(Vec3::from(g)) * Mat4::from_scale(Vec3::splat(b * 0.6)), [0.55, 0.95, 0.65], 3);
        }
        let s = crate::hud::ui_scale(size.1 as f32);
        let (lw, lh) = (size.0 as f32 / s, size.1 as f32 / s);
        self.hud.draw_lines(gl, lw, lh, &f.lines);
        if let Some([cx, cy]) = self.garage_cursor.get().filter(|_| !self.pointer_shown.get()) {
            self.hud.draw_garage_cross(gl, lw, lh, [cx / s, cy / s]);
        }
    }

    /// The 3D Kit Sculpting studio on the hobby workbench.
    fn draw_sculpt(&self, gl: &Gfx, size: (u32, u32), f: &crate::sculpt::SculptFrame) {
        let aspect = size.0 as f32 / size.1.max(1) as f32;
        let (eye, target) = (Vec3::from(f.eye), Vec3::from(f.target));
        let vp = glam::camera::rh::proj::opengl::perspective(40f32.to_radians(), aspect.max(0.1), 1.0, 4000.0)
            * glam::camera::rh::view::look_at_mat4(eye, target, Vec3::Y);
        gl.viewport(0, 0, size.0 as i32, size.1 as i32);
        gl.enable(glow::DEPTH_TEST);
        gl.enable(glow::CULL_FACE);
        gl.clear_color(0.14, 0.16, 0.21, 1.0);
        gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        gl.use_program(Some(self.prog));
        gl.uniform_matrix_4_f32_slice(self.u_vp.as_ref(), false, &vp.to_cols_array());
        gl.uniform_3_f32(self.u_cam.as_ref(), eye.x, eye.y, eye.z);
        gl.uniform_3_f32(self.u_fog_col.as_ref(), 0.14, 0.16, 0.21);
        gl.uniform_2_f32(self.u_fog.as_ref(), 5000.0, 0.0);
        gl.uniform_1_f32(self.u_flash.as_ref(), 0.0);
        gl.uniform_1_f32(self.u_ghost.as_ref(), 0.0);
        self.draw_workbench(gl, Mat4::IDENTITY);
        self.draw_temp_verts(gl, &f.base_verts, Mat4::IDENTITY);
        self.draw_temp_verts(gl, &f.piece_verts, Mat4::IDENTITY);
        if let Some(h) = f.hover {
            gl.bind_vertex_array(Some(self.vao));
            self.draw_box(gl, Mat4::from_translation(Vec3::from(h)) * Mat4::from_scale(Vec3::splat(f.brush_radius * 0.25)), [0.45, 0.95, 0.65], 3);
        }
        let s = crate::hud::ui_scale(size.1 as f32);
        let (lw, lh) = (size.0 as f32 / s, size.1 as f32 / s);
        self.hud.draw_lines(gl, lw, lh, &f.lines);
    }

    /// The 3D Paint Shop: the player's bot standing on the hobby workbench cutting mat.
    fn draw_paint_bench(&self, gl: &Gfx, size: (u32, u32), bots: &[BotDraw], lines: &[String], time: f32) {
        let aspect = size.0 as f32 / size.1.max(1) as f32;
        let yaw = 0.45 + time * 0.28;
        let target = Vec3::new(0.0, 12.0, 0.0);
        let eye = target + Vec3::new(yaw.sin() * 44.0, 14.0, yaw.cos() * 44.0);
        let vp = glam::camera::rh::proj::opengl::perspective(40f32.to_radians(), aspect.max(0.1), 1.0, 4000.0)
            * glam::camera::rh::view::look_at_mat4(eye, target, Vec3::Y);
        gl.viewport(0, 0, size.0 as i32, size.1 as i32);
        gl.enable(glow::DEPTH_TEST);
        gl.enable(glow::CULL_FACE);
        gl.clear_color(0.14, 0.16, 0.21, 1.0);
        gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        gl.use_program(Some(self.prog));
        gl.uniform_matrix_4_f32_slice(self.u_vp.as_ref(), false, &vp.to_cols_array());
        gl.uniform_3_f32(self.u_cam.as_ref(), eye.x, eye.y, eye.z);
        gl.uniform_3_f32(self.u_fog_col.as_ref(), 0.14, 0.16, 0.21);
        gl.uniform_2_f32(self.u_fog.as_ref(), 5000.0, 0.0);
        gl.uniform_1_f32(self.u_flash.as_ref(), 0.0);
        gl.uniform_1_f32(self.u_ghost.as_ref(), 0.0);
        self.draw_workbench(gl, Mat4::IDENTITY);
        if let Some(b) = bots.first() {
            let ps = b.scale;
            let m = Mat4::from_translation(Vec3::new(0.0, 0.5, 0.0)) * Mat4::from_scale(Vec3::splat(ps));
            for p in &b.gpu.parts {
                gl.uniform_3_f32(self.u_color.as_ref(), 1.0, 1.0, 1.0);
                gl.uniform_1_i32(self.u_kind.as_ref(), 4);
                gl.uniform_matrix_4_f32_slice(self.u_model.as_ref(), false, &m.to_cols_array());
                gl.bind_vertex_array(Some(p.vao));
                gl.draw_arrays(glow::TRIANGLES, 0, p.count);
            }
            gl.bind_vertex_array(Some(self.vao));
        }
        let s = crate::hud::ui_scale(size.1 as f32);
        let (lw, lh) = (size.0 as f32 / s, size.1 as f32 / s);
        self.hud.draw_lines(gl, lw, lh, lines);
    }

    pub fn set_cutscene(&self, frame: Option<CutsceneFrame>) {
        if frame.is_none() {
            // no scene is playing: the next one starts from its own first shot, not from where the last one left the camera
            self.cut_cam.set((Vec3::ZERO, Vec3::ZERO, 0.0));
            self.cut_last.set(0.0);
        }
        *self.cut.borrow_mut() = frame;
    }

    /// Where the camera wants to be for a named shot: (eye, target, vertical field of view in degrees). Slow push-in and sway on top.
    fn shot_camera(name: &str, elapsed: f32) -> (Vec3, Vec3, f32) {
        // the shots are `config/tables/cameras.json`
        let c = pixbots_build::tables::camera(name);
        let (mut eye, target, fov) = (Vec3::from(c.eye), Vec3::from(c.target), c.fov);
        if c.push_in {
            eye.z -= 10.0 * (1.0 - (-elapsed / 25.0).exp()); // a slow push-in across the scene
            eye.x += 2.0 * (elapsed * 0.5).sin();
        }
        (eye, target, fov)
    }

    /// One frame of the cutscene camera: it glides toward the shot's camera (cuts become short glides), except that a scene that has just started begins
    /// exactly on its first shot. A new scene is told by the camera never having been set (fov 0) or by the scene's clock being earlier than the last frame's,
    /// so a pose left over from the previous scene is never glided away from. Returns the new camera and the clock value to remember.
    /// A change of shot is an instant cut unless the step asked to glide for `glide` seconds (a glide across the shop swept through shelves and
    /// walls, 2026-11-25). Within one shot the camera follows the slow push-in exactly.
    fn cut_cam_step(cur: (Vec3, Vec3, f32), last: f32, want: (Vec3, Vec3, f32), elapsed: f32, glide: f32) -> ((Vec3, Vec3, f32), f32) {
        let (mut eye, mut target, mut fov) = cur;
        if fov == 0.0 || elapsed + 1e-4 < last || glide <= 0.0 {
            (eye, target, fov) = want;
            return ((eye, target, fov), elapsed);
        }
        let dt = (elapsed - last).clamp(0.0, 0.2);
        let k = 1.0 - (-dt * 3.0 / glide).exp(); // about 95% of the way in `glide` seconds
        eye += (want.0 - eye) * k;
        target += (want.1 - target) * k;
        fov += (want.2 - fov) * k;
        ((eye, target, fov), elapsed)
    }

    fn upload_stage_mesh(&self, gl: &Gfx, m: &scenery::Mesh) -> Option<StaticMesh> {
        self.upload_static(gl, m).ok().flatten()
    }

    fn draw_cutscene(&self, gl: &Gfx, size: (u32, u32), f: &CutsceneFrame) {
        if self.stage.borrow().as_ref().is_none_or(|st| st.window != f.window || st.cat_on_shelf != f.cat_on_shelf) {
            let set = self.upload_stage_mesh(gl, &scenery::build_shop_counter_set_sky(&f.window, f.cat_on_shelf));
            let figures = self.stage.borrow_mut().take().map(|st| st.figures).unwrap_or_default();
            *self.stage.borrow_mut() = Some(CutStage { window: f.window, cat_on_shelf: f.cat_on_shelf, set, figures });
        }
        // a figure mesh per shirt colour, built on first use
        for a in &f.actors {
            let key = (a.colour, a.rep, a.person, a.custom.clone());
            let has = self.stage.borrow().as_ref().is_some_and(|st| st.figures.iter().any(|(c, _)| *c == key));
            if !has {
                let custom = a.custom.as_deref().and_then(|id| match crate::cast::figure_mesh(id) {
                    Ok(m) => m,
                    Err(e) => {
                        eprintln!("[figure] {e}");
                        None
                    }
                });
                let mesh = self.upload_stage_mesh(
                    gl,
                    &match (a.rep, a.person) {
                        _ if custom.is_some() => custom.unwrap_or_else(|| scenery::build_figure(a.colour)),
                        (Some((b, cold)), _) => crate::reps::build_rep_mood(b, if cold { crate::reps::Mood::Cold } else { crate::reps::Mood::Friendly }),
                        (None, Some(p)) => crate::cast::build_person(p),
                        (None, None) => scenery::build_figure(a.colour),
                    },
                );
                if let Some(st) = self.stage.borrow_mut().as_mut() {
                    st.figures.push((key, mesh));
                }
            }
        }
        // camera: on the shot (a cut), or moving to it when the step asked for a glide
        let (mut want_eye, mut want_target, want_fov) = Self::shot_camera(&f.shot, f.elapsed);
        if f.shot == "wide" {
            // the wide shot keeps everyone on stage in frame (2026-11-27: five kids along the counter ran off its edge): it backs away
            // along its line of sight until they fit. Actors still walking on from off stage (past 2.2) do not count.
            let aspect = size.0 as f32 / size.1.max(1) as f32;
            let spots: Vec<(f32, f32, f32)> = f
                .actors
                .iter()
                .filter(|a| a.pos[0] >= -0.05 && a.pos[0] <= 2.2)
                .map(|a| {
                    let (x, z, _) = stage_place(a.pos);
                    (x, z, a.scale)
                })
                .collect();
            (want_eye, want_target) = fit_wide(want_eye, want_target, want_fov, aspect, &spots);
        }
        let ((eye, target, fov), last) = Self::cut_cam_step(self.cut_cam.get(), self.cut_last.get(), (want_eye, want_target, want_fov), f.elapsed, f.glide);
        self.cut_last.set(last);
        self.cut_cam.set((eye, target, fov));
        let aspect = size.0 as f32 / size.1.max(1) as f32;
        let vp = glam::camera::rh::proj::opengl::perspective(fov.to_radians(), aspect.max(0.1), 1.0, 2000.0)
            * glam::camera::rh::view::look_at_mat4(eye, target, Vec3::Y);
        gl.enable(glow::DEPTH_TEST);
        gl.enable(glow::CULL_FACE);
        gl.clear_color(0.07, 0.06, 0.08, 1.0);
        gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        gl.use_program(Some(self.prog));
        gl.uniform_matrix_4_f32_slice(self.u_vp.as_ref(), false, &vp.to_cols_array());
        gl.uniform_3_f32(self.u_cam.as_ref(), eye.x, eye.y, eye.z);
        gl.uniform_3_f32(self.u_fog_col.as_ref(), 0.07, 0.06, 0.08);
        gl.uniform_2_f32(self.u_fog.as_ref(), 4000.0, 0.0); // no fog on the stage
        gl.uniform_3_f32(self.u_color.as_ref(), 1.0, 1.0, 1.0);
        gl.uniform_1_i32(self.u_kind.as_ref(), 4);
        if let Some(st) = self.stage.borrow().as_ref() {
            if let Some(set) = &st.set {
                gl.uniform_matrix_4_f32_slice(self.u_model.as_ref(), false, &Mat4::IDENTITY.to_cols_array());
                gl.bind_vertex_array(Some(set.vao));
                gl.draw_arrays(glow::TRIANGLES, 0, set.count);
            }
            for a in &f.actors {
                let Some((_, Some(fig))) = st.figures.iter().find(|(c, _)| *c == (a.colour, a.rep, a.person, a.custom.clone())) else { continue };
                // along the counter by the scene's x; behind it; a slight turn toward the middle, and a bob while talking
                let t = f.elapsed;
                // a bell stands still (a slow breath) unless it is talking or feeling something: it hops once at the start of each phrase as the
                // words type out (`acting`), and a `shake` step is a mood, a wide slow wobble with a tilt; the makers' reps are perfectly still
                use pixbots_build::character::acting;
                let still = a.rep.is_some();
                let hum = if still { 0.0 } else { (t * 83.0 + a.pos[0] * 9.0).sin() * a.idle.hum };
                let (wob, tilt) = acting::shake(t, a.shake);
                let (sx, sz, face) = stage_place(a.pos);
                let x = sx + wob + hum + a.motion.x;
                let yaw = if a.flipped { -face } else { face };
                let (hop, squash) = if still {
                    (0.0, 1.0)
                } else if let (true, Some((_, text, shown, _))) = (a.speaking, f.line.as_ref()) {
                    let h = acting::hop(text, *shown, pixbots_build::cutscene::CPS);
                    let h2 = acting::hop(text, shown.saturating_sub(1), pixbots_build::cutscene::CPS);
                    (h * a.idle.talk_hop, acting::hop_pose(h, (h - h2) * 4.0, a.idle.squash))
                } else {
                    (0.0, acting::breath(t, a.pos[0] * 3.0))
                };
                let (hop, squash) = (hop + a.motion.y, squash * a.motion.squash);
                let s = a.scale / 5.0;
                // an actor entered at a y past the counter's line (0.62, Frank's) stands in front of the counter, so a kid's whole body shows
                let z = sz;
                let m = Mat4::from_translation(Vec3::new(x, hop * s, z))
                    * Mat4::from_rotation_y(yaw)
                    * Mat4::from_rotation_z(a.motion.tilt + if still { 0.0 } else { tilt })
                    * Mat4::from_scale(Vec3::new(s / squash.sqrt(), s * squash, s / squash.sqrt()));
                gl.uniform_matrix_4_f32_slice(self.u_model.as_ref(), false, &m.to_cols_array());
                gl.bind_vertex_array(Some(fig.vao));
                gl.draw_arrays(glow::TRIANGLES, 0, fig.count);
            }
        }
        gl.bind_vertex_array(Some(self.vao));
        let (lw, lh, _) = crate::hud::logical_size(size.0 as f32, size.1 as f32);
        self.hud.draw_cutscene(gl, lw, lh, f.line.as_ref().map(|(n, t, s, c)| (n.as_str(), t.as_str(), *s, *c)), f.elapsed);
    }

    /// Choose the terrain theme and room (variants for approval; the default is the plain mat in the void).
    pub fn set_look(&self, theme: Theme, room: Room) {
        self.look.set((theme, room));
    }

    pub fn set_shelves(&self, levels: Option<[f32; 8]>) {
        self.shelves.set(levels);
    }

    fn upload_static(&self, gl: &Gfx, mesh: &scenery::Mesh) -> Result<Option<StaticMesh>, String> {
        if mesh.v.is_empty() {
            return Ok(None);
        }
        let (vao, vbo) = gl.vertex_mesh()?;
        gl.buffer_data(glow::ARRAY_BUFFER, &mesh.v, glow::STATIC_DRAW);
        Ok(Some(StaticMesh { vao, _vbo: vbo, count: mesh.v.len() as i32 }))
    }

    /// Rebuild the themed dressing and the room when the map, theme or room changed.
    /// Rebuild the terrain mesh when the set of pieces changed (a new recipe, or a piece broke). Plain pillar tables draw the old way.
    fn sync_terrain(&self, gl: &Gfx, snap: &Snapshot) {
        self.recipe_terrain.set(snap.terrain.iter().any(|p| p.art != 0));
        let key = (snap.terrain_gen, snap.terrain.len());
        if self.terrain_mesh.borrow().as_ref().is_some_and(|(k, _)| *k == key) {
            return;
        }
        let mesh =
            if snap.terrain.iter().any(|p| p.art != 0) { self.upload_static(gl, &crate::terrain_art::build(&snap.terrain)).ok().flatten() } else { None };
        if let Some((_, Some(old))) = self.terrain_mesh.borrow_mut().replace((key, mesh)) {
            gl.delete_vertex_array(old.vao);
            gl.delete_buffer(old._vbo);
        }
    }

    /// The screen's distortion lenses: a cloaked bot's shroud first, then vortices as black holes, then jammer fields (2026-11-27).
    fn lenses(&self, snap: &Snapshot, vp: &Mat4, view: &Mat4, (w, h): (f32, f32)) -> (Vec<crate::post::Lens>, Option<crate::post::PlayerMask>) {
        use crate::post::{Lens, LensKind};
        let depth_of = |p: Vec3| -(*view * p.extend(1.0)).z;
        let me = snap.mechs.first().filter(|m| !m.dead).copied();
        let right = Vec3::new(view.x_axis.x, view.y_axis.x, view.z_axis.x);
        let project = |p: Vec3| -> Option<[f32; 2]> {
            let c = *vp * p.extend(1.0);
            (c.w > 0.01).then(|| [(c.x / c.w * 0.5 + 0.5) * w, (1.0 - (c.y / c.w * 0.5 + 0.5)) * h])
        };
        let lens = |at: Vec3, radius: f32, strength: f32, kind: LensKind| -> Option<Lens> {
            let a = project(at)?;
            let b = project(at + right * radius)?;
            let r = (b[0] - a[0]).hypot(b[1] - a[1]);
            let on = a[0] > -r && a[0] < w + r && a[1] > -r && a[1] < h + r && r > 2.0;
            // the player's bot is spared by any distortion it is not inside
            let spare = me.is_some_and(|m| (m.pos[0] - at.x).hypot(m.pos[2] - at.z) > radius);
            on.then_some(Lens { at: a, radius: r.min(h * 0.9), strength, kind, depth: depth_of(at), world_radius: radius, spare_player: spare })
        };
        let mut out = Vec::new();
        for m in snap.mechs.iter().filter(|m| !m.dead && m.stealth > 0.0) {
            // the player always; an enemy only once it is close enough to be seen at all (it is drawn as a ghost from there)
            let seen =
                m.team == 0 || snap.mechs.first().is_some_and(|me| (m.pos[0] - me.pos[0]).hypot(m.pos[2] - me.pos[2]) <= pixbots_sim::ai::detect_range(m));
            if seen {
                out.extend(lens(Vec3::new(m.pos[0], m.pos[1] + m.aim_y.max(4.0), m.pos[2]), 16.0 * m.s(), m.stealth.min(1.0), LensKind::Cloak));
            }
        }
        // a stealthy vehicle (the bomber, and the later low-observable builds) wears the cloak's shroud: the eye can see it, a seeking missile cannot
        for v in snap.vehicles.iter().filter(|v| v.active() && v.stealthy()) {
            out.extend(lens(Vec3::from(v.pos), v.kind.stats().radius * 1.6, 0.7, LensKind::Cloak));
        }
        for c in &snap.clouds {
            let fade = (c.ttl / 0.8).clamp(0.0, 1.0);
            out.extend(lens(Vec3::new(c.pos[0], c.reach() * 0.3, c.pos[2]), c.reach(), fade, LensKind::Smoke));
        }
        for f in &snap.fields {
            let age = (f.life - f.ttl).max(0.0);
            let s = (age / 0.3).min(f.ttl / 0.6).clamp(0.0, 1.0);
            out.extend(lens(Vec3::from(f.pos), f.radius * 0.7, s, LensKind::BlackHole));
        }
        for &(i, r) in &snap.jammers {
            if let Some(m) = snap.mechs.get(i as usize) {
                // the player's own field is fainter (it sits round the middle of the screen, where they aim)
                let k = if i == 0 { 0.45 } else { 1.0 };
                out.extend(lens(Vec3::new(m.pos[0], m.pos[1] + m.aim_y.max(4.0), m.pos[2]), r, k, LensKind::Jammer));
            }
        }
        out.truncate(crate::post::MAX_LENSES);
        let player = me.and_then(|m| {
            let size = 12.0 * m.s();
            let c = Vec3::new(m.pos[0], m.pos[1] + 8.0 * m.s() - m.drop, m.pos[2]);
            let a = project(c)?;
            let b = project(c + right * size)?;
            Some(crate::post::PlayerMask { at: a, radius: (b[0] - a[0]).hypot(b[1] - a[1]) * 1.25, depth: depth_of(c), size })
        });
        (out, player)
    }

    fn sync_scenery(&self, gl: &Gfx, map: &MapLayout) {
        let (theme, room) = self.look.get();
        let q = self.shelves.get().map(|l| l.map(|x| (x.clamp(0.0, 1.0) * 16.0).round() as u8));
        let recipe = self.recipe_terrain.get();
        let key = (map.clone(), theme, room, q, recipe);
        if self.scenery.borrow().as_ref().is_some_and(|s| s.key == key) {
            return;
        }
        // the theme dresses the pillar lattice (farm buildings, towers, trees...), but only where the lattice really stands: on a generated
        // table it is gone, and dressing it anyway left phantom buildings that shots pass through (2026-11-27: houses standing in the sea)
        let pillars = if recipe { Vec::new() } else { map.pillars() };
        let dressing = scenery::build_dressing(theme, map, &pillars);
        let levels = q.map(|l| l.map(|k| k as f32 / 16.0));
        let room_mesh = scenery::build_room_stocked(room, map, levels.as_ref());
        let sc = Scenery {
            dressing: self.upload_static(gl, &dressing).ok().flatten().filter(|_| theme != Theme::Mat || !dressing.v.is_empty()),
            room: self.upload_static(gl, &room_mesh).ok().flatten(),
            key,
        };
        if let Some(old) = self.scenery.borrow_mut().replace(sc) {
            for m in [old.dressing, old.room].into_iter().flatten() {
                gl.delete_vertex_array(m.vao);
                gl.delete_buffer(m._vbo);
            }
        }
    }

    pub fn upload_bot(&self, gl: &Gfx, meshes: &[PartMesh]) -> Result<GpuBot, String> {
        let mut parts = Vec::with_capacity(meshes.len() + 6);
        for m in meshes {
            match m.joints {
                Some(j) => {
                    // An articulated leg: split its triangles by height into pelvis (above the hip, stays put), thigh, shin and foot.
                    let mut segs: [Vec<pixbots_build::Vertex>; 4] = Default::default();
                    for t in m.verts.chunks(3) {
                        let y = t.iter().map(|v| v.pos[1]).sum::<f32>() / t.len() as f32;
                        let k = if y >= j.hip {
                            0
                        } else if y >= j.knee {
                            1
                        } else if y >= j.ankle {
                            2
                        } else {
                            3
                        };
                        segs[k].extend_from_slice(t);
                    }
                    for (verts, seg) in segs.into_iter().zip([LegSeg::Pelvis, LegSeg::Thigh, LegSeg::Shin, LegSeg::Foot]) {
                        if !verts.is_empty() {
                            parts.push(self.upload_part(gl, m.slot, seg, Some(j), &verts)?);
                        }
                    }
                }
                None => parts.push(self.upload_part(gl, m.slot, LegSeg::Whole, None, &m.verts)?),
            }
        }
        Ok(GpuBot { parts, roll: None })
    }

    fn upload_part(
        &self,
        gl: &Gfx,
        slot: BodySlot,
        seg: LegSeg,
        joints: Option<pixbots_build::LegJoints>,
        verts: &[pixbots_build::Vertex],
    ) -> Result<GpuPart, String> {
        let (vao, vbo) = gl.vertex_mesh()?;
        gl.buffer_data(glow::ARRAY_BUFFER, verts, glow::STATIC_DRAW);
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for v in verts {
            for k in 0..3 {
                lo[k] = lo[k].min(v.pos[k]);
                hi[k] = hi[k].max(v.pos[k]);
            }
        }
        let pivot = if verts.is_empty() { [0.0; 3] } else { [(lo[0] + hi[0]) * 0.5, hi[1], (lo[2] + hi[2]) * 0.5] };
        Ok(GpuPart { slot, seg, joints, pivot, vao, _vbo: vbo, count: verts.len() as i32 })
    }

    /// Hinge chain of an articulated leg segment (hip, then knee, then ankle), each about the x axis through the joint's height.
    fn leg_pose(part: &GpuPart, b: &BotDraw, garage: bool) -> Mat4 {
        let Some(j) = part.joints else { return Mat4::IDENTITY };
        if part.seg == LegSeg::Whole || part.seg == LegSeg::Pelvis || (garage && b.is_player) {
            return Mat4::IDENTITY;
        }
        let (hip, knee, ankle) = pixbots_sim::gait::leg_angles(b.gait.0, b.gait.1, part.slot == BodySlot::RightLeg);
        let hinge = |y: f32, a: f32| {
            Mat4::from_translation(Vec3::new(0.0, y, j.pivot_z)) * Mat4::from_rotation_x(a) * Mat4::from_translation(Vec3::new(0.0, -y, -j.pivot_z))
        };
        let mut m = hinge(j.hip, hip);
        if part.seg != LegSeg::Thigh {
            m *= hinge(j.knee, knee);
        }
        if part.seg == LegSeg::Foot {
            m *= hinge(j.ankle, ankle);
        }
        m
    }

    /// Radius of this bot's flat garage layout (0 if it has no roll).
    pub fn roll_radius(bot: &GpuBot) -> f32 {
        bot.roll.as_ref().map_or(0.0, |r| r.radius)
    }

    /// Give a bot its garage roll (call after `upload_bot`). The vertex buffer is sized for every cube and plate at once.
    pub fn upload_roll(&self, gl: &Gfx, bot: &mut GpuBot, roll: &pixbots_build::RollMesh) -> Result<(), String> {
        let (vao, vbo) = gl.vertex_mesh()?;
        gl.buffer_room::<pixbots_build::Vertex>(glow::ARRAY_BUFFER, roll.max_vertices, glow::STREAM_DRAW);
        if let Some(old) = bot.roll.replace(RollGpu { cells: roll.cells.clone(), radius: roll.layout_radius, vao, vbo }) {
            gl.delete_vertex_array(old.vao);
            gl.delete_buffer(old.vbo);
        }
        Ok(())
    }

    /// Animate and draw the roll for `unroll` (0..1) with the bot standing at `pos`.
    fn draw_roll(&self, gl: &Gfx, roll: &RollGpu, unroll: f32, pos: [f32; 3], pick: Option<usize>, scale: f32) {
        let mut scratch = self.roll_scratch.borrow_mut();
        scratch.clear();
        let tints = self.roll_tints.borrow();
        for (i, c) in roll.cells.iter().enumerate() {
            pixbots_build::roll_vertices_tint(c, unroll, pick == Some(i), tints.get(i).copied().flatten(), &mut scratch);
        }
        if scratch.is_empty() {
            return;
        }
        gl.bind_vertex_array(Some(roll.vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(roll.vbo));
        gl.buffer_update(glow::ARRAY_BUFFER, &scratch);
        gl.uniform_matrix_4_f32_slice(
            self.u_model.as_ref(),
            false,
            &(Mat4::from_translation(Vec3::new(pos[0], 0.0, pos[2])) * Mat4::from_scale(Vec3::splat(scale))).to_cols_array(),
        );
        gl.uniform_3_f32(self.u_color.as_ref(), 1.0, 1.0, 1.0);
        gl.uniform_1_i32(self.u_kind.as_ref(), 2);
        gl.draw_arrays(glow::TRIANGLES, 0, scratch.len() as i32);
    }

    pub fn free_bot(&self, gl: &Gfx, bot: GpuBot) {
        if let Some(r) = bot.roll {
            gl.delete_vertex_array(r.vao);
            gl.delete_buffer(r.vbo);
        }
        for p in bot.parts {
            gl.delete_vertex_array(p.vao);
            gl.delete_buffer(p._vbo);
        }
    }

    fn draw_box(&self, gl: &Gfx, model: Mat4, color: [f32; 3], kind: i32) {
        gl.uniform_matrix_4_f32_slice(self.u_model.as_ref(), false, &model.to_cols_array());
        gl.uniform_3_f32(self.u_color.as_ref(), color[0], color[1], color[2]);
        gl.uniform_1_i32(self.u_kind.as_ref(), kind);
        gl.draw_arrays(glow::TRIANGLES, 0, self.count);
    }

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
    /// The camera position of the last drawn frame (sent to the sim so aim rays start there).
    pub fn eye(&self) -> Vec3 {
        self.last_eye.get()
    }

    pub fn set_rts_selected(&self, sel: &[usize]) {
        *self.rts_selected.borrow_mut() = sel.to_vec();
    }

    /// Intersect the cursor ray with the table plane (`y = 0`) using the last rendered view-projection matrix.
    pub fn screen_to_ground(&self, px: [f32; 2], size: (u32, u32)) -> Option<[f32; 2]> {
        let w = size.0.max(1) as f32;
        let h = size.1.max(1) as f32;
        let nx = (px[0] / w) * 2.0 - 1.0;
        let ny = 1.0 - (px[1] / h) * 2.0;
        let inv = self.last_vp.get().inverse();
        let p0 = inv * glam::Vec4::new(nx, ny, -1.0, 1.0);
        let p1 = inv * glam::Vec4::new(nx, ny, 1.0, 1.0);
        if p0.w.abs() < 1e-6 || p1.w.abs() < 1e-6 {
            return None;
        }
        let a = p0.truncate() / p0.w;
        let b = p1.truncate() / p1.w;
        let dy = b.y - a.y;
        if dy.abs() < 1e-5 {
            return None;
        }
        let t = -a.y / dy;
        (t > 0.0).then_some([a.x + (b.x - a.x) * t, a.z + (b.z - a.z) * t])
    }

    /// Where the table point (x, z) at height `y` is on screen, in pixels (None: behind the eye).
    pub fn ground_to_screen(&self, at: [f32; 3], size: (u32, u32)) -> Option<[f32; 2]> {
        let c = self.last_vp.get() * glam::Vec4::new(at[0], at[1], at[2], 1.0);
        (c.w > 0.01).then(|| [(c.x / c.w * 0.5 + 0.5) * size.0 as f32, (0.5 - c.y / c.w * 0.5) * size.1 as f32])
    }

    pub fn cursor_dir(&self, px: [f32; 2], size: (u32, u32)) -> Vec3 {
        self.cursor_dir_for(px, (size.0 as f32, size.1 as f32), &self.last_vp.get(), self.last_eye.get())
    }

    /// The post-processing buffers, made again when the size or the smoothing changed; false when it is off or the card cannot.
    fn ready_post(&self, gl: &Gfx, size: (u32, u32)) -> bool {
        self.post_on.get() && size.0 >= 64 && size.1 >= 64 && {
            let mut slot = self.post.borrow_mut();
            if slot.as_ref().is_some_and(|p| !p.fits(size, self.samples.get())) {
                if let Some(old) = slot.take() {
                    old.free(gl);
                }
            }
            if slot.is_none() {
                match crate::post::Post::new(gl, size, self.samples.get()) {
                    Ok(p) => {
                        eprintln!("[post] {} samples a pixel", p.samples());
                        *slot = Some(p);
                    }
                    Err(e) => {
                        eprintln!("[post] off: {e}");
                        self.post_on.set(false);
                    }
                }
            }
            slot.is_some()
        }
    }

    pub fn draw(
        &self,
        gl: &Gfx,
        size: (u32, u32),
        snap: &Snapshot,
        bots: &[BotDraw],
        view_mode: View,
        hud_on: bool,
        zoom: f32,
        magnification: f32,
        theme: HudTheme,
        cruise: bool,
        fx: &Effects,
        cursor: Option<[f32; 2]>,
    ) {
        if let Some(k) = self.lineup.get() {
            self.draw_studio(gl, size, k, self.lineup_yaw.get());
            return;
        }
        if let Some(f) = self.builder.borrow().as_ref() {
            self.draw_builder(gl, size, f);
            return;
        }
        if let Some(f) = self.sculpt.borrow().as_ref() {
            self.draw_sculpt(gl, size, f);
            return;
        }
        if let Some(lines) = self.paint_bench.borrow().as_ref() {
            self.draw_paint_bench(gl, size, bots, lines, snap.tick as f32 / 60.0);
            return;
        }
        if let View::Cutscene = view_mode {
            if let Some(f) = self.cut.borrow().as_ref() {
                self.draw_cutscene(gl, size, f);
            }
            return;
        }
        let aspect = size.0 as f32 / size.1.max(1) as f32;
        let Some(m) = snap.mechs.first() else { return };
        if *self.map.borrow() != snap.map {
            // The map changed: rebuild the pillar lattice from the table rectangles.
            *self.pillars.borrow_mut() = snap.map.pillars();
            *self.map.borrow_mut() = snap.map.clone();
        }
        self.extents.set(snap.extents);
        self.sync_scenery(gl, &snap.map);
        self.sync_terrain(gl, snap);
        self.sync_ticker(gl);
        let far = match self.look.get().1 {
            Room::None => Self::far_plane(snap.extents),
            _ => Self::far_plane(snap.extents).max(2.0 * ((snap.extents[0] + 4200.0).hypot(snap.extents[1] + 4200.0))), // see the walls, the ceiling and the far skyline
        };
        let pos = Vec3::new(m.pos[0], m.pos[1], m.pos[2]);
        let (eye, target) = camera::place(view_mode, m, self.eye_local);
        // The shop rooms put a wall round the table: a camera below the wall's top that would end up outside the table is held at the edge.
        let walled = matches!(self.look.get().1, Room::Shop | Room::Corner) && !matches!(view_mode, View::Cutscene | View::Garage { .. });
        let eye = if walled { camera::hold_inside(&snap.map, eye, pos) } else { eye };
        let view = glam::camera::rh::view::look_at_mat4(eye, target, Vec3::Y);
        let proj = glam::camera::rh::proj::opengl::perspective(MAIN_FOV.to_radians(), aspect.max(0.1), 1.0, far);
        let vp = proj * view;
        // the camera shake (feel.rs): the scene is drawn through a shaken view, but aim and the cursor ray keep the steady one, so a shake
        // never throws the player's aim; the garage and cutscenes never shake
        let (sy, sp, sr) = if matches!(view_mode, View::Drive { .. }) { self.feel.borrow().shake } else { (0.0, 0.0, 0.0) };
        let bob = if matches!(view_mode, View::Drive { cam, .. } if !cam.is_first_person()) { self.feel.borrow().bob } else { 0.0 };
        let vp_draw = if sy == 0.0 && sp == 0.0 && sr == 0.0 && bob == 0.0 {
            vp
        } else {
            proj * Mat4::from_translation(Vec3::new(0.0, bob, 0.0)) * Mat4::from_rotation_z(sr) * Mat4::from_rotation_x(sp) * Mat4::from_rotation_y(sy) * view
        };
        let first_person = matches!(view_mode, View::Drive { cam, .. } if cam.is_first_person());
        self.last_vp.set(vp);
        self.last_eye.set(eye);
        // post-processing (post.rs): the scene goes into its offscreen buffer, and the finished picture back into whatever was bound (the window,
        // or a screenshot's buffer)
        let out_fb = gl.bound_framebuffer();
        let post_on = self.ready_post(gl, size);
        if post_on {
            if let Some(p) = self.post.borrow().as_ref() {
                p.begin(gl);
            }
            self.post_active.set(true);
        }
        self.draw_scene(Pass::new(gl, &vp_draw, eye, bots, first_person, matches!(view_mode, View::Garage { .. }), snap, fx));

        let (w, h) = (size.0 as f32, size.1 as f32);
        let project = |p: Vec3| -> Option<[f32; 2]> {
            let c = vp_draw * p.extend(1.0);
            if c.w <= 0.01 {
                return None;
            }
            let (nx, ny) = (c.x / c.w, c.y / c.w);
            Some([(nx * 0.5 + 0.5) * w, (1.0 - (ny * 0.5 + 0.5)) * h])
        };
        const RETICLE_RANGE: f32 = 400.0; // any distance gives the same pixel; far keeps it inside the far plane's reach
        const RANGE: f32 = 220.0; // metres ahead where the reticle is drawn until real targets set the range
                                  // The reticle is where the aim points on screen. The sim's aim ray starts at the camera (this eye), so every point along it lands on
                                  // the same pixel: nothing the ray hits, near or far, moves the reticle, and the shots converge exactly under it.
        let ahead = |yaw: f32, pitch: f32| eye + Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), -yaw.cos() * pitch.cos()) * RETICLE_RANGE;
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
                {
                    let (vx, vy) = (ix as i32, (h - iy_top - ih) as i32);
                    gl.enable(glow::SCISSOR_TEST);
                    gl.scissor(vx, vy, iw as i32, ih as i32);
                    gl.viewport(vx, vy, iw as i32, ih as i32);
                }
                self.draw_scene(Pass::new(gl, &ivp, eye, bots, true, matches!(view_mode, View::Garage { .. }), snap, fx));
                gl.disable(glow::SCISSOR_TEST);
                gl.viewport(0, 0, size.0 as i32, size.1 as i32);
                inset = Some([ix, iy_top, iw, ih]);
            }
        }

        if post_on {
            self.post_active.set(false);
            if let Some(p) = self.post.borrow().as_ref() {
                let (tilt, bloom) = self.post_k.get();
                let tilt = match view_mode {
                    View::Drive { cam, .. } if !cam.is_first_person() => tilt,
                    View::Free { .. } => tilt,
                    View::Strategic { .. } => 0.0,
                    _ => 0.0,
                };
                let (lenses, player) = if matches!(view_mode, View::Garage { .. }) { (Vec::new(), None) } else { self.lenses(snap, &vp_draw, &view, (w, h)) };
                p.finish(
                    gl,
                    out_fb,
                    crate::post::PostParams {
                        near: 1.0,
                        far,
                        focus: (pos - eye).length().max(10.0),
                        tilt,
                        bloom,
                        time: snap.tick as f32 / pixbots_sim::TICK_HZ as f32,
                        no_tilt: inset,
                        lenses,
                        player,
                    },
                );
            }
        }
        let frame = HudFrame {
            range: None,
            sheet: self.sheet.borrow().clone(),
            loot: {
                // a clean picture: photo mode hides the haul counter too (it is drawn whatever the HUD switch says)
                let mut l = self.loot_ui.borrow().clone();
                if self.photo.get() {
                    l.haul = None;
                }
                l
            },
            fire_groups: self.fire_groups.borrow().clone(),
            hit_marker: self.hit_marker.get(),
            aim_px,
            torso_px: project(ahead(m.torso_yaw, m.torso_pitch)),
            lead: if cursor.is_some() { 0.0 } else { (m.aim_yaw - m.torso_yaw).hypot(m.aim_pitch - m.torso_pitch) },
            cockpit: matches!(view_mode, View::Drive { cam: CamMode::FirstCockpit, .. }),
            show_reticle: hud_on && !matches!(view_mode, View::Garage { .. } | View::Strategic { .. }),
            inset,
            theme,
            weapon: if self.packet_mode.get() { None } else { Some(m.weapon as usize) },
            subtitle: self.subtitle.borrow().clone().or_else(|| Some(self.banner.borrow().clone()).filter(|b| !b.is_empty())),
            inspector: self.inspector.borrow().clone(),
            garage_panel: if matches!(view_mode, View::Garage { unroll, .. } if unroll > 0.9 || self.flat.borrow().is_some()) {
                self.garage_panel.borrow().clone()
            } else {
                None
            },
            flat: if matches!(view_mode, View::Garage { .. }) { self.flat.borrow().clone() } else { None },
            carrier_setup: self.carrier_setup.borrow().clone(),
            carrier_bar: self.carrier_bar.borrow().clone(),
            numbers: self
                .feel
                .borrow()
                .numbers
                .iter()
                .filter_map(|(pos, text, scale, alpha, kill)| {
                    let at = project(Vec3::from(*pos))?;
                    let col = if *kill { [1.0, 0.82, 0.25, *alpha] } else { [1.0, 1.0, 1.0, *alpha * 0.92] };
                    Some((at, text.clone(), 13.0 * scale, col))
                })
                .collect(),
            hurt: {
                // where each hit came from, as a point near the screen's edge (straight ahead is the top)
                let f = target - eye;
                let cam = f.x.atan2(f.z);
                self.feel
                    .borrow()
                    .hurt
                    .iter()
                    .map(|(bearing, a)| {
                        let rel = bearing - cam;
                        ([w * 0.5 - rel.sin() * w * 0.42, h * 0.5 - rel.cos() * h * 0.40], *a)
                    })
                    .collect()
            },
            hurt_edge: self.feel.borrow().hurt_flash,
            low_pulse: self.feel.borrow().low_pulse,
            tally: self.feel.borrow().tally.clone(),
            reveal: self.feel.borrow().reveal.clone(),
            boss: self.feel.borrow().boss.clone(),
            down: self.feel.borrow().down.clone(),
            powers: hud_view::powers(snap, &self.hint_keys.borrow()),
            chips: hud_view::chips(snap, &self.hint_keys.borrow()),
            minimap: hud_view::minimap(snap, m, matches!(view_mode, View::Strategic { .. })).map(|mut map| {
                map.target = self.feel.borrow().target.as_ref().map(|(t, _)| [t.pos[0], t.pos[2]]);
                map
            }),
            target: self.feel.borrow().target.as_ref().map(|(t, name)| {
                let doing = self.feel.borrow().target_doing.iter().map(|s| s.to_string()).collect();
                crate::hud::TargetHud { doing, ..hud_view::target(t, name, m, &vp_draw, (w, h)) }
            }),
            jam: if snap.game.jammed > 0 { Some((0.25 + 0.75 * (snap.game.jammed as f32 / 60.0).min(1.0), snap.tick)) } else { None },
            extract: hud_view::extraction(snap, m, &vp, (w, h)),
            capture: hud_view::capture(snap, m),
            menu: self.menu.borrow().clone(),
            run_label: self.run_label.borrow().clone(),
            board: self.board.borrow().clone(),
            warroom: if matches!(view_mode, View::Garage { unroll, flat, .. } if unroll > 0.9 || flat || self.flat.borrow().is_some()) {
                self.warroom.borrow().clone()
            } else {
                None
            },
            note: self.note.borrow().clone(),
            garage_cross: if matches!(view_mode, View::Garage { unroll, .. } if unroll > 0.9 || self.flat.borrow().is_some()) {
                self.garage_cursor.get()
            } else {
                None
            },
            pointer_shown: self.pointer_shown.get(),
            game: hud_view::run_status(snap, m),
            banner: if hud_on { hud_view::banner(snap, self.flat.borrow().is_some(), self.carrier_bar.borrow().is_some()) } else { None },
            fuel: if m.jump_capable { Some(m.fuel) } else { None },
            gauge: if cruise {
                let (sy, cy) = m.leg_yaw.sin_cos();
                let signed = (m.vel[0] * sy + m.vel[1] * -cy) / pixbots_sim::MAX_SPEED;
                Some((m.lever, signed))
            } else {
                None
            },
        };
        // the HUD is laid out for a 720-pixel-tall screen and scaled up (ui_scale): positions given in real pixels come down with it
        let (lw, lh, s) = crate::hud::logical_size(w, h);
        let mut frame = frame;
        if let Some(p) = self.range.borrow().as_ref() {
            frame = HudFrame { range: Some(p.clone()), numbers: frame.numbers, menu: frame.menu, show_reticle: true, theme, ..Default::default() };
        }
        let down = |p: [f32; 2]| [p[0] / s, p[1] / s];
        frame.aim_px = frame.aim_px.map(down);
        frame.torso_px = frame.torso_px.map(down);
        frame.garage_cross = frame.garage_cross.map(down);
        frame.inset = frame.inset.map(|r| [r[0] / s, r[1] / s, r[2] / s, r[3] / s]);
        for n in frame.numbers.iter_mut() {
            n.0 = down(n.0);
        }
        if let Some(t) = frame.target.as_mut() {
            t.at = down(t.at);
            t.half /= s;
        }
        for a in frame.hurt.iter_mut() {
            a.0 = down(a.0);
        }
        self.hud.draw(gl, lw, lh, &frame);
    }
}

/// How a blast of current radius `r` is drawn when the camera is `cam` metres from its centre: the fireball's radius (capped at `BLAST_CORE_MAX`,
/// and left out while the camera would be inside it or touching it) and, for a blast wider than the cap, a ground ring at its full reach.
pub const BLAST_CORE_MAX: f32 = 30.0;
fn blast_look(r: f32, cam: f32) -> (Option<f32>, Option<f32>) {
    let core = r.min(BLAST_CORE_MAX);
    // the crossed cubes reach about 2x their radius at the corners (1.15 x sqrt 3); keep the camera clear of them
    let core = (cam > core * 2.1).then_some(core);
    let ring = (r > BLAST_CORE_MAX).then_some(r);
    (core, ring)
}

/// Where a scene actor stands on the cutscene stage and which way it faces (the user, 2026-11-26: "everyone is facing the camera, no one is facing
/// Frank"). The counter runs from the back wall toward the camera down the middle (`scenery::build_shop_counter_set_sky`); the shop's side
/// (a scene's depth up to 0.62, Frank's line) is left of it and the customers' side right of it, and each faces across the counter, cheated
/// about 50 degrees toward the camera the way stage actors play out to the house. A scene's x (0..1, along the old counter) becomes how far
/// out from the counter a customer stands, deeper the further out, so a row of visitors staggers instead of hiding behind one another; off the
/// ends (below 0, past 1) is off stage. Returns (x, z, yaw).
/// Frame the wide shot on the people in it: first pan sideways so the group sits in the middle (2026-11-28, the user: not a straight zoom out;
/// no dead space behind Frank and the counter), then back the camera away along its line of sight until every actor (stage x, z, scale) fits in
/// the middle 90% of the frame, feet to head. It never comes closer than the shot was.
/// Returns the new eye and target.
pub fn fit_wide(eye: Vec3, target: Vec3, fov: f32, aspect: f32, actors: &[(f32, f32, f32)]) -> (Vec3, Vec3) {
    let (eye, target) = fit_pan(eye, target, fov, aspect, actors);
    (fit_back(eye, target, fov, aspect, actors), target)
}

fn fit_pan(eye: Vec3, target: Vec3, _fov: f32, _aspect: f32, actors: &[(f32, f32, f32)]) -> (Vec3, Vec3) {
    if actors.is_empty() {
        return (eye, target);
    }
    let lo = actors.iter().map(|a| a.0 - 2.4 * a.2).fold(f32::MAX, f32::min);
    let hi = actors.iter().map(|a| a.0 + 2.4 * a.2).fold(f32::MIN, f32::max);
    let shift = Vec3::new((lo + hi) * 0.5 - target.x, 0.0, 0.0);
    (eye + shift, target + shift)
}

fn fit_back(eye: Vec3, target: Vec3, fov: f32, aspect: f32, actors: &[(f32, f32, f32)]) -> Vec3 {
    let back = (eye - target).normalize_or_zero();
    let fits = |e: Vec3| {
        let vp = glam::camera::rh::proj::opengl::perspective(fov.to_radians(), aspect.max(0.1), 1.0, 4000.0)
            * glam::camera::rh::view::look_at_mat4(e, target, Vec3::Y);
        // each figure's corners: about 2.4 metres wide and 9 tall per unit of scale
        actors.iter().all(|&(x, z, scale)| {
            [(-2.4, 0.0), (2.4, 0.0), (-2.4, 9.0), (2.4, 9.0)].iter().all(|&(dx, h)| {
                let c = vp * glam::Vec4::new(x + dx * scale, h * scale, z, 1.0);
                c.w > 1.0 && (c.x / c.w).abs() <= 0.9 && (c.y / c.w).abs() <= 0.9
            })
        })
    };
    let mut e = eye;
    for _ in 0..40 {
        if fits(e) {
            break;
        }
        e += back * 12.0;
    }
    e
}

pub fn stage_place(pos: [f32; 2]) -> (f32, f32, f32) {
    const CLEAR: f32 = 27.0; // half the counter (15) plus half a bell (11) and a little air
    const FACE: f32 = 0.9;
    if pos[1] <= 0.62 + 1e-3 {
        // the shop's side: Frank and anyone behind the counter, along its left flank. Past Frank's spot (0.3) the others step back and to
        // the left of him, a staggered row behind him (they used to stand in front of him, and hid him from the camera: 2026-11-28)
        if pos[0] <= 0.3 {
            ((-CLEAR + (pos[0] - 0.3) * 110.0).min(-CLEAR), -28.0, FACE)
        } else {
            let k = pos[0] - 0.3;
            (-CLEAR - k * 60.0, -28.0 - k * 30.0, FACE)
        }
    } else {
        // the customers' side: further along the old counter is further out and a little deeper
        let x = (CLEAR + (pos[0] - 0.55) * 120.0).max(CLEAR);
        (x, -18.0 - (pos[0] - 0.55).max(0.0) * 70.0 + (pos[1] - 0.8) * 60.0, -FACE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wide_shot_backs_away_until_a_crowd_fits_and_leaves_a_small_one_alone() {
        let c = pixbots_build::tables::camera("wide");
        let (eye, target) = (Vec3::from(c.eye), Vec3::from(c.target));
        let place = |x: f32, y: f32| {
            let (sx, sz, _) = stage_place([x, y]);
            (sx, sz, 5.0)
        };
        let small = [place(0.95, 0.62), place(0.58, 0.8)];
        let (e, t) = fit_wide(eye, target, c.fov, 16.0 / 9.0, &small);
        assert!(((e - t).length() - (eye - target).length()).abs() < 1e-3, "two people: it only pans, no step back");
        let crowd = [place(0.95, 0.62), place(0.58, 0.8), place(0.74, 0.8), place(0.9, 0.8), place(1.06, 0.8), place(1.22, 0.8)];
        let (_, t) = fit_wide(eye, target, c.fov, 16.0 / 9.0, &crowd);
        assert!(t.x > target.x + 20.0, "a crowd to the right of the counter pans the shot that way: {}", t.x);
        let far = [place(0.95, 0.62), place(2.4, 0.8)];
        let (e, t) = fit_wide(eye, target, c.fov, 16.0 / 9.0, &far);
        assert!(t.x > target.x, "it pans toward someone further out");
        assert!((e - t).length() >= (eye - target).length(), "and backs away only as far as it must");
    }

    #[test]
    fn frank_and_the_customers_face_each_other_across_the_counter_and_never_stand_in_it() {
        let (fx, _, fy) = stage_place([0.3, 0.62]);
        let (cx, _, cy) = stage_place([0.68, 0.8]);
        assert!(fx < -26.0 && cx > 26.0, "either side of the counter: {fx} {cx}");
        assert!(fy > 0.5 && cy < -0.5, "turned toward each other (and toward the camera): {fy} {cy}");
        for k in 0..=24 {
            let p = -0.2 + k as f32 * 0.06;
            for depth in [0.62, 0.7, 0.8, 0.9] {
                let (x, _, _) = stage_place([p, depth]);
                assert!(x.abs() >= 27.0, "nobody stands inside the counter: {p} {depth} -> {x}");
            }
        }
        // a row of visitors staggers out and back
        let (a, az, _) = stage_place([0.62, 0.8]);
        let (b, bz, _) = stage_place([0.86, 0.8]);
        assert!(b > a + 20.0 && bz < az, "{a},{az} then {b},{bz}");
        // the off-stage entrances are well off to the sides
        assert!(stage_place([-0.1, 0.62]).0 < -60.0 && stage_place([1.1, 0.8]).0 > 80.0);
    }

    #[test]
    fn a_blast_never_fills_the_screen() {
        // a small blast far away: the fireball at its size, no ring
        assert_eq!(blast_look(12.0, 200.0), (Some(12.0), None));
        // a nuclear shell 300 m wide: the fireball is capped, the reach is a ring on the ground
        assert_eq!(blast_look(300.0, 400.0), (Some(BLAST_CORE_MAX), Some(300.0)));
        // the camera inside or touching the fireball: no solid shell round it (this was the orange slab)
        assert_eq!(blast_look(300.0, 20.0), (None, Some(300.0)));
        assert_eq!(blast_look(12.0, 10.0).0, None);
    }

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

#[cfg(test)]
mod cut_cam_tests {
    use super::*;

    fn cam(x: f32) -> (Vec3, Vec3, f32) {
        (Vec3::new(x, 40.0, 70.0), Vec3::new(x, 37.0, -40.0), 36.0)
    }

    #[test]
    fn a_scene_starts_on_its_first_shot_whatever_the_last_scene_left_behind() {
        let window = cam(-186.0);
        let two = cam(-8.0);
        // never set: snaps
        let (c, last) = Renderer::cut_cam_step((Vec3::ZERO, Vec3::ZERO, 0.0), 0.0, two, 0.0, 0.0);
        assert_eq!((c, last), (two, 0.0));
        // the last scene ended on the window shot at 42 s; the next scene's clock restarts at 0: it must begin on its own shot, not glide from the window
        let (c, last) = Renderer::cut_cam_step(window, 42.0, two, 0.016, 1.0);
        assert_eq!(c, two, "no glide from the old pose");
        assert!((last - 0.016).abs() < 1e-6);
        // inside a scene a change of shot is an instant cut: no sweep across the shop through the shelves
        let (c, _) = Renderer::cut_cam_step(two, 1.0, window, 1.016, 0.0);
        assert_eq!(c, window, "a cut lands on the new shot at once");
        // a glide the scene asked for moves partway each frame, and a long frame never jumps past its cap
        let (c, _) = Renderer::cut_cam_step(two, 1.0, window, 1.016, 2.0);
        assert!(c.0.x < two.0.x && c.0.x > window.0.x, "partway: {}", c.0.x);
        let (c2, _) = Renderer::cut_cam_step(two, 1.0, window, 9.0, 2.0);
        assert!(c2.0.x > window.0.x + 1.0);
    }
}
