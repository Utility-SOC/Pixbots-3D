//! P0 renderer: one shader, one unit-cube mesh, drawn many times (floor grid, pillars, the mech). Enough to see motion and
//! check scale; instancing, the real bot builder and the fluorescent look come in later phases. Conventions:
//! +X right, +Y up, -Z forward, 1 unit = 1 m, positive yaw turns clockwise seen from above.

use crate::effects::Effects;
use crate::hud::{GameHud, Hud, HudFrame, HudTheme};
use crate::scenery::{self, Room, Theme};
use glam::{Mat4, Vec3};
use glow::HasContext;
use pixbots_build::BodySlot;
use pixbots_build::PartMesh;
use pixbots_sim::world::{TABLE_HALF_X, TABLE_HALF_Z};
use pixbots_sim::MAX_WEAPON_RANGE;
use pixbots_sim::SYNERGIES;
use pixbots_sim::{MapLayout, TableRect};
use pixbots_sim::{Pillar, Snapshot};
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
    }

    /// Set (or clear) the garage inspector text shown at the lower left, with a crosshair at the screen centre.
    pub fn set_inspector(&self, text: Option<(String, String)>, cursor: Option<[f32; 2]>) {
        *self.inspector.borrow_mut() = text;
        self.garage_cursor.set(cursor);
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
    unsafe fn draw_disc(&self, gl: &glow::Context, x: f32, z: f32, r: f32, col: [f32; 3], alpha: f32, y: f32) {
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

    fn sync_ticker(&self, gl: &glow::Context) {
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
            unsafe {
                gl.delete_vertex_array(old.vao);
                gl.delete_buffer(old._vbo);
            }
        }
    }

    /// The character-sheet mode: one character on a plain floor against a plain backdrop, in front of a fixed camera turned by `yaw` (radians).
    /// 0 is Frank, 1 to 8 the makers' reps in wall-ad order, 9 Major Tom happy, 10 Major Tom crouched, 99 everyone.
    fn draw_studio(&self, gl: &glow::Context, size: (u32, u32), k: usize, yaw: f32) {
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
        let stale = (k < 9 || k >= 100) && self.lineup_mesh.borrow().as_ref().map_or(true, |(i, _)| *i != k);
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
        unsafe {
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
    }

    /// The six companion drones in a row, each in three-quarter view and turning slowly (`--lineup drones`).
    fn draw_studio_drones(&self, gl: &glow::Context, size: (u32, u32), yaw: f32) {
        let aspect = size.0 as f32 / size.1.max(1) as f32;
        let (target, dist) = (Vec3::new(0.0, 0.0, 0.0), 78.0);
        let eye = target + Vec3::new(yaw.sin() * dist, 36.0, yaw.cos() * dist);
        let vp = glam::camera::rh::proj::opengl::perspective(24f32.to_radians(), aspect.max(0.1), 1.0, 4000.0)
            * glam::camera::rh::view::look_at_mat4(eye, target, Vec3::Y);
        unsafe {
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
    }

    /// The vehicles in a row, the enemy's above and the player's side below, in three-quarter view (`--lineup vehicles`).
    fn draw_studio_vehicles(&self, gl: &glow::Context, size: (u32, u32), yaw: f32) {
        let aspect = size.0 as f32 / size.1.max(1) as f32;
        let (target, dist) = (Vec3::new(0.0, 0.0, 0.0), 150.0);
        let eye = target + Vec3::new(yaw.sin() * dist, 60.0, yaw.cos() * dist);
        let vp = glam::camera::rh::proj::opengl::perspective(24f32.to_radians(), aspect.max(0.1), 1.0, 4000.0)
            * glam::camera::rh::view::look_at_mat4(eye, target, Vec3::Y);
        unsafe {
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
    }

    /// The fleet (`--lineup fleet`): frigate, destroyer, cruiser, battleship and carrier side by side on a strip of sea, the enemy's in front, the
    /// player's colours behind, turrets turned toward the camera.
    fn draw_studio_fleet(&self, gl: &glow::Context, size: (u32, u32), yaw: f32) {
        use pixbots_sim::vehicle::{Vehicle, VehicleKind};
        let aspect = size.0 as f32 / size.1.max(1) as f32;
        let (target, dist) = (Vec3::new(0.0, 0.0, -45.0), 640.0);
        let eye = target + Vec3::new(yaw.sin() * dist, 240.0, yaw.cos() * dist);
        let vp = glam::camera::rh::proj::opengl::perspective(24f32.to_radians(), aspect.max(0.1), 1.0, 4000.0)
            * glam::camera::rh::view::look_at_mat4(eye, target, Vec3::Y);
        let ships = [VehicleKind::Frigate, VehicleKind::Destroyer, VehicleKind::Cruiser, VehicleKind::Battleship, VehicleKind::Carrier];
        unsafe {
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
                    let base =
                        Mat4::from_translation(Vec3::new(x + hl, kind.stats().altitude - 6.0, row)) * Mat4::from_rotation_y(-std::f32::consts::FRAC_PI_2);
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
    }

    /// Every shot model, side on: the ten synergies and the bomb in a row, then packets of mixed composition (`--lineup shots`).
    fn draw_studio_shots(&self, gl: &glow::Context, size: (u32, u32), yaw: f32) {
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
        unsafe {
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
    }

    /// Everyone in the story's cast (`cast::Person::ALL`) in two rows on the plain stage (`--lineup cast`).
    fn draw_studio_cast(&self, gl: &glow::Context, size: (u32, u32), yaw: f32) {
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
        unsafe {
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
    }

    /// Everyone in a row on the plain stage: Frank, the eight reps in wall-ad order, Major Tom.
    fn draw_studio_all(&self, gl: &glow::Context, size: (u32, u32), yaw: f32) {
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
        unsafe {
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

    /// Draw Major Tom at `base` (his foot on the table, facing +x turned by `base`): the body in a pose, and the tail twitching about its base. `t` is seconds,
    /// `windup` 0..1 the crouch before a pounce, `airborne` is leaping (nose up), `flush` is the provoked colour.
    unsafe fn draw_tom(&self, gl: &glow::Context, base: Mat4, crouch: bool, t: f32, windup: f32, airborne: bool, flush: bool) {
        self.draw_tom_posed(gl, base, crouch, t, windup, airborne, flush, Mat4::IDENTITY)
    }

    /// `draw_tom` with an extra turn of the body (a lunge, or lying on his back) applied inside `base`.
    #[allow(clippy::too_many_arguments)]
    unsafe fn draw_tom_posed(&self, gl: &glow::Context, base: Mat4, crouch: bool, t: f32, windup: f32, airborne: bool, flush: bool, turn: Mat4) {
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
    fn draw_cat(&self, gl: &glow::Context, snap: &Snapshot) {
        let Some(cat) = snap.cat else { return };
        use pixbots_sim::cat::{Phase, LANDING_RADIUS, LEAP_SECONDS, LEAVE_SECONDS, SLAM_RADIUS, SWIPE_RADIUS, TELEGRAPH_SECONDS};
        let ring_at = |this: &Self, at: [f32; 2], r: f32, col: [f32; 3], pulse: f32| {
            for k in 0..28 {
                let a = k as f32 * std::f32::consts::TAU / 28.0;
                let m = Mat4::from_translation(Vec3::new(at[0] + a.cos() * r, 0.4, at[1] + a.sin() * r))
                    * Mat4::from_rotation_y(-a)
                    * Mat4::from_scale(Vec3::new(2.4, 0.5 + pulse, r * 0.23));
                unsafe { this.draw_box(gl, m, col, 3) };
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
                unsafe {
                    self.draw_box(
                        gl,
                        Mat4::from_translation(Vec3::new(cat.pos[0], 0.25, cat.pos[1]))
                            * Mat4::from_scale(Vec3::new(LANDING_RADIUS * 1.8, 0.3, LANDING_RADIUS * 1.8)),
                        [0.18 - 0.1 * k, 0.12, 0.12],
                        3,
                    )
                };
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
        unsafe { self.draw_tom_posed(gl, base, crouch, t, cat.pounce_windup(), cat.leap_t > 0.0, cat.phase == Phase::Hostile, pose) };
    }

    /// Draw the scrolling boards: each free side of each table gets copies of the tape sliding along its inner face, clipped to the side's length.
    fn draw_ticker(&self, gl: &glow::Context, snap: &Snapshot, eye: Vec3, time: f32) {
        let t = self.ticker.borrow();
        let Some((_, Some(mesh), len)) = t.as_ref() else { return };
        let wall_h = pixbots_sim::map::TABLE_WALL_HEIGHT;
        unsafe {
            gl.uniform_3_f32(self.u_color.as_ref(), 1.0, 1.0, 1.0);
            gl.uniform_1_i32(self.u_kind.as_ref(), 4);
            gl.bind_vertex_array(Some(mesh.vao));
        }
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
            unsafe {
                gl.uniform_4_f32(self.u_clip_a.as_ref(), along.x, along.y, along.z, -along.dot(start));
                gl.uniform_4_f32(self.u_clip_b.as_ref(), -along.x, -along.y, -along.z, along.dot(end));
            }
            let scroll = (time * 22.0) % len;
            let copies = (s.len / len).ceil() as i32 + 1;
            for k in 0..=copies {
                let x0 = -s.len * 0.5 - scroll + k as f32 * len;
                let m = base * Mat4::from_translation(Vec3::new(x0, wall_h * 0.5 - 3.5, 0.0));
                unsafe {
                    gl.uniform_matrix_4_f32_slice(self.u_model.as_ref(), false, &m.to_cols_array());
                    gl.draw_arrays(glow::TRIANGLES, 0, mesh.count);
                }
            }
        }
        unsafe {
            gl.uniform_4_f32(self.u_clip_a.as_ref(), 0.0, 0.0, 0.0, 1.0);
            gl.uniform_4_f32(self.u_clip_b.as_ref(), 0.0, 0.0, 0.0, 1.0);
            gl.bind_vertex_array(Some(self.vao));
        }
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

    unsafe fn draw_workbench(&self, gl: &glow::Context, model: Mat4) {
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
    unsafe fn draw_temp_verts(&self, gl: &glow::Context, verts: &[pixbots_build::mesh::Vertex], model: Mat4) {
        if verts.is_empty() {
            return;
        }
        let Ok(vao) = gl.create_vertex_array() else { return };
        let Ok(vbo) = gl.create_buffer() else {
            gl.delete_vertex_array(vao);
            return;
        };
        gl.bind_vertex_array(Some(vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
        let bytes = std::slice::from_raw_parts(verts.as_ptr() as *const u8, verts.len() * std::mem::size_of::<pixbots_build::Vertex>());
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STREAM_DRAW);
        for (idx, off) in [(0u32, 0i32), (1, 12), (2, 24)] {
            gl.enable_vertex_attrib_array(idx);
            gl.vertex_attrib_pointer_f32(idx, 3, glow::FLOAT, false, 36, off);
        }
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
    fn draw_builder(&self, gl: &glow::Context, size: (u32, u32), f: &crate::builder::BuilderFrame) {
        let aspect = size.0 as f32 / size.1.max(1) as f32;
        let (eye, target) = (Vec3::from(f.eye), Vec3::from(f.target));
        let vp = glam::camera::rh::proj::opengl::perspective(40f32.to_radians(), aspect.max(0.1), 1.0, 4000.0)
            * glam::camera::rh::view::look_at_mat4(eye, target, Vec3::Y);
        let b = crate::builder::BLOCK;
        unsafe {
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
        }
        let s = crate::hud::ui_scale(size.1 as f32);
        let (lw, lh) = (size.0 as f32 / s, size.1 as f32 / s);
        self.hud.draw_lines(gl, lw, lh, &f.lines);
        if let Some([cx, cy]) = self.garage_cursor.get() {
            self.hud.draw_garage_cross(gl, lw, lh, [cx / s, cy / s]);
        }
    }

    /// The 3D Kit Sculpting studio on the hobby workbench.
    fn draw_sculpt(&self, gl: &glow::Context, size: (u32, u32), f: &crate::sculpt::SculptFrame) {
        let aspect = size.0 as f32 / size.1.max(1) as f32;
        let (eye, target) = (Vec3::from(f.eye), Vec3::from(f.target));
        let vp = glam::camera::rh::proj::opengl::perspective(40f32.to_radians(), aspect.max(0.1), 1.0, 4000.0)
            * glam::camera::rh::view::look_at_mat4(eye, target, Vec3::Y);
        unsafe {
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
        }
        let s = crate::hud::ui_scale(size.1 as f32);
        let (lw, lh) = (size.0 as f32 / s, size.1 as f32 / s);
        self.hud.draw_lines(gl, lw, lh, &f.lines);
    }

    /// The 3D Paint Shop: the player's bot standing on the hobby workbench cutting mat.
    fn draw_paint_bench(&self, gl: &glow::Context, size: (u32, u32), bots: &[BotDraw], lines: &[String], time: f32) {
        let aspect = size.0 as f32 / size.1.max(1) as f32;
        let yaw = 0.45 + time * 0.28;
        let target = Vec3::new(0.0, 12.0, 0.0);
        let eye = target + Vec3::new(yaw.sin() * 44.0, 14.0, yaw.cos() * 44.0);
        let vp = glam::camera::rh::proj::opengl::perspective(40f32.to_radians(), aspect.max(0.1), 1.0, 4000.0)
            * glam::camera::rh::view::look_at_mat4(eye, target, Vec3::Y);
        unsafe {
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

    fn upload_stage_mesh(&self, gl: &glow::Context, m: &scenery::Mesh) -> Option<StaticMesh> {
        self.upload_static(gl, m).ok().flatten()
    }

    fn draw_cutscene(&self, gl: &glow::Context, size: (u32, u32), f: &CutsceneFrame) {
        if self.stage.borrow().as_ref().map_or(true, |st| st.window != f.window || st.cat_on_shelf != f.cat_on_shelf) {
            let set = self.upload_stage_mesh(gl, &scenery::build_shop_counter_set_sky(&f.window, f.cat_on_shelf));
            let figures = self.stage.borrow_mut().take().map(|st| st.figures).unwrap_or_default();
            *self.stage.borrow_mut() = Some(CutStage { window: f.window, cat_on_shelf: f.cat_on_shelf, set, figures });
        }
        // a figure mesh per shirt colour, built on first use
        for a in &f.actors {
            let key = (a.colour, a.rep, a.person, a.custom.clone());
            let has = self.stage.borrow().as_ref().map_or(false, |st| st.figures.iter().any(|(c, _)| *c == key));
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
        unsafe {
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
        }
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

    fn upload_static(&self, gl: &glow::Context, mesh: &scenery::Mesh) -> Result<Option<StaticMesh>, String> {
        if mesh.v.is_empty() {
            return Ok(None);
        }
        unsafe {
            let vao = gl.create_vertex_array()?;
            let vbo = gl.create_buffer()?;
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            let bytes: &[u8] = std::slice::from_raw_parts(mesh.v.as_ptr() as *const u8, mesh.v.len() * std::mem::size_of::<pixbots_build::Vertex>());
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STATIC_DRAW);
            for (loc, off) in [(0u32, 0i32), (1, 12), (2, 24)] {
                gl.enable_vertex_attrib_array(loc);
                gl.vertex_attrib_pointer_f32(loc, 3, glow::FLOAT, false, 36, off);
            }
            Ok(Some(StaticMesh { vao, _vbo: vbo, count: mesh.v.len() as i32 }))
        }
    }

    /// Rebuild the themed dressing and the room when the map, theme or room changed.
    /// Rebuild the terrain mesh when the set of pieces changed (a new recipe, or a piece broke). Plain pillar tables draw the old way.
    fn sync_terrain(&self, gl: &glow::Context, snap: &Snapshot) {
        self.recipe_terrain.set(snap.terrain.iter().any(|p| p.art != 0));
        let key = (snap.terrain_gen, snap.terrain.len());
        if self.terrain_mesh.borrow().as_ref().map_or(false, |(k, _)| *k == key) {
            return;
        }
        let mesh =
            if snap.terrain.iter().any(|p| p.art != 0) { self.upload_static(gl, &crate::terrain_art::build(&snap.terrain)).ok().flatten() } else { None };
        if let Some((_, Some(old))) = self.terrain_mesh.borrow_mut().replace((key, mesh)) {
            unsafe {
                gl.delete_vertex_array(old.vao);
                gl.delete_buffer(old._vbo);
            }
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
            let spare = me.map_or(false, |m| (m.pos[0] - at.x).hypot(m.pos[2] - at.z) > radius);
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

    fn sync_scenery(&self, gl: &glow::Context, map: &MapLayout) {
        let (theme, room) = self.look.get();
        let q = self.shelves.get().map(|l| l.map(|x| (x.clamp(0.0, 1.0) * 16.0).round() as u8));
        let recipe = self.recipe_terrain.get();
        let key = (map.clone(), theme, room, q, recipe);
        if self.scenery.borrow().as_ref().map_or(false, |s| s.key == key) {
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
            unsafe {
                for m in [old.dressing, old.room].into_iter().flatten() {
                    gl.delete_vertex_array(m.vao);
                    gl.delete_buffer(m._vbo);
                }
            }
        }
    }

    pub fn upload_bot(&self, gl: &glow::Context, meshes: &[PartMesh]) -> Result<GpuBot, String> {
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
        gl: &glow::Context,
        slot: BodySlot,
        seg: LegSeg,
        joints: Option<pixbots_build::LegJoints>,
        verts: &[pixbots_build::Vertex],
    ) -> Result<GpuPart, String> {
        unsafe {
            let vao = gl.create_vertex_array()?;
            let vbo = gl.create_buffer()?;
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            let bytes: &[u8] = std::slice::from_raw_parts(verts.as_ptr() as *const u8, verts.len() * std::mem::size_of::<pixbots_build::Vertex>());
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STATIC_DRAW);
            for (loc, off) in [(0u32, 0i32), (1, 12), (2, 24)] {
                gl.enable_vertex_attrib_array(loc);
                gl.vertex_attrib_pointer_f32(loc, 3, glow::FLOAT, false, 36, off);
            }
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
    pub fn upload_roll(&self, gl: &glow::Context, bot: &mut GpuBot, roll: &pixbots_build::RollMesh) -> Result<(), String> {
        unsafe {
            let vao = gl.create_vertex_array()?;
            let vbo = gl.create_buffer()?;
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            gl.buffer_data_size(glow::ARRAY_BUFFER, (roll.max_vertices * std::mem::size_of::<pixbots_build::Vertex>()) as i32, glow::STREAM_DRAW);
            for (loc, off) in [(0u32, 0i32), (1, 12), (2, 24)] {
                gl.enable_vertex_attrib_array(loc);
                gl.vertex_attrib_pointer_f32(loc, 3, glow::FLOAT, false, 36, off);
            }
            if let Some(old) = bot.roll.replace(RollGpu { cells: roll.cells.clone(), radius: roll.layout_radius, vao, vbo }) {
                gl.delete_vertex_array(old.vao);
                gl.delete_buffer(old.vbo);
            }
        }
        Ok(())
    }

    /// Animate and draw the roll for `unroll` (0..1) with the bot standing at `pos`.
    unsafe fn draw_roll(&self, gl: &glow::Context, roll: &RollGpu, unroll: f32, pos: [f32; 3], pick: Option<usize>, scale: f32) {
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
        let bytes: &[u8] = std::slice::from_raw_parts(scratch.as_ptr() as *const u8, scratch.len() * std::mem::size_of::<pixbots_build::Vertex>());
        gl.buffer_sub_data_u8_slice(glow::ARRAY_BUFFER, 0, bytes);
        gl.uniform_matrix_4_f32_slice(
            self.u_model.as_ref(),
            false,
            &(Mat4::from_translation(Vec3::new(pos[0], 0.0, pos[2])) * Mat4::from_scale(Vec3::splat(scale))).to_cols_array(),
        );
        gl.uniform_3_f32(self.u_color.as_ref(), 1.0, 1.0, 1.0);
        gl.uniform_1_i32(self.u_kind.as_ref(), 2);
        gl.draw_arrays(glow::TRIANGLES, 0, scratch.len() as i32);
    }

    pub fn free_bot(&self, gl: &glow::Context, bot: GpuBot) {
        unsafe {
            if let Some(r) = bot.roll {
                gl.delete_vertex_array(r.vao);
                gl.delete_buffer(r.vbo);
            }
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
        (t > 0.0).then(|| [a.x + (b.x - a.x) * t, a.z + (b.z - a.z) * t])
    }

    /// Where the table point (x, z) at height `y` is on screen, in pixels (None: behind the eye).
    pub fn ground_to_screen(&self, at: [f32; 3], size: (u32, u32)) -> Option<[f32; 2]> {
        let c = self.last_vp.get() * glam::Vec4::new(at[0], at[1], at[2], 1.0);
        (c.w > 0.01).then(|| [(c.x / c.w * 0.5 + 0.5) * size.0 as f32, (0.5 - c.y / c.w * 0.5) * size.1 as f32])
    }

    pub fn cursor_dir(&self, px: [f32; 2], size: (u32, u32)) -> Vec3 {
        self.cursor_dir_for(px, (size.0 as f32, size.1 as f32), &self.last_vp.get(), self.last_eye.get())
    }

    /// One full scene pass (clear, floor, pillars, the bot) with the given view-projection; used for the main view and the zoom window.
    fn draw_scene(
        &self,
        gl: &glow::Context,
        vp: &Mat4,
        eye: Vec3,
        bots: &[BotDraw],
        hide_first: bool,
        garage: bool,
        snap: &Snapshot,
        fx: &Effects,
        rects: &[TableRect],
    ) {
        unsafe {
            gl.enable(glow::DEPTH_TEST);
            gl.enable(glow::CULL_FACE);
            // Seen from high overhead (the carrier commander's view) the room is left out: its ceiling and its haze hid the whole table in white.
            let overhead = !garage && eye.y > OVERHEAD_HEIGHT;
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
            let _ = room;
            self.draw_ticker(gl, snap, eye, snap.tick as f32 / pixbots_sim::TICK_HZ as f32);
            self.draw_cat(gl, snap);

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
            // Scorch marks where blasts went off (kept for the wave), and a soft contact shadow under every bot, vehicle and drone, fading
            // as it rises (the report, items 4 and 6): blended discs on the table, no shadow map.
            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            gl.depth_mask(false);
            let near2 = |x: f32, z: f32| (x - eye.x).powi(2) + (z - eye.z).powi(2) <= VIEW_DISTANCE * VIEW_DISTANCE;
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

            gl.uniform_1_f32(self.u_flash.as_ref(), 0.0);
            gl.uniform_1_f32(self.u_ghost.as_ref(), 0.0);
            // Shots (stretched tracers along their velocity), muzzle flashes and impact sparks: unlit, cosmetic.
            // The bot's part meshes left their own vertex array bound: rebind the unit cube before drawing boxes again.
            gl.bind_vertex_array(Some(self.vao));
            let fx_cull2 = VIEW_DISTANCE * VIEW_DISTANCE;
            let near = |p: [f32; 3]| (p[0] - eye.x).powi(2) + (p[1] - eye.y).powi(2) + (p[2] - eye.z).powi(2) <= fx_cull2;
            let time = snap.tick as f32 / pixbots_sim::TICK_HZ as f32;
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
                        let at =
                            Vec3::new(v.pos[0] + (k as f32 * 2.9).sin() * span * 0.4, top - 2.0 + fl * 2.0, v.pos[2] + (k as f32 * 1.3).cos() * span * 0.3);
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
                self.draw_box(
                    gl,
                    Mat4::from_translation(Vec3::new(d.pos[0], 7.0 + bob, d.pos[2])) * spin * Mat4::from_scale(Vec3::splat(2.6)),
                    [1.0, 1.0, 1.0],
                    3,
                );
                self.draw_box(
                    gl,
                    Mat4::from_translation(Vec3::new(d.pos[0], 40.0, d.pos[2])) * Mat4::from_scale(Vec3::new(0.9, 70.0, 0.9)),
                    c.map(|v| v * 0.7),
                    3,
                );
            }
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
                self.draw_box(
                    gl,
                    Mat4::from_translation(Vec3::new(v.pos[0], 0.3, v.pos[1])) * Mat4::from_scale(Vec3::new(14.0, 0.8, 14.0)),
                    hot_dim(hot, cool),
                    0,
                );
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
                            Mat4::from_translation(Vec3::new(v.pos[0], 30.0 * f + 4.0, v.pos[1]))
                                * Mat4::from_scale(Vec3::new(r * 1.4, 60.0 * f + 8.0, r * 1.4)),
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
                    Mat4::from_translation(Vec3::from(d.pos))
                        * Mat4::from_rotation_y(d.pos[0] * 0.37 + d.pos[2] * 0.21)
                        * Mat4::from_scale(Vec3::splat(d.size)),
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

    pub fn draw(
        &self,
        gl: &glow::Context,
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
        let ps = m.s(); // the player's bot is this many times its authored size: the cameras sit as close as it is small
        let torso_yaw = match view_mode {
            View::Drive { .. } | View::Free { .. } => m.torso_yaw,
            View::Garage { .. } | View::Cutscene | View::Strategic { .. } => 0.0,
        };
        let torso_rot = Mat4::from_rotation_y(-torso_yaw);
        let (eye, target) = match view_mode {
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
                    let e = pos + torso_rot.transform_vector3(Vec3::from(self.eye_local) * ps);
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
        };
        // The shop rooms put a wall round the table: a camera below the wall's top that would end up outside the table is held at the edge.
        let eye = if matches!(self.look.get().1, Room::Shop | Room::Corner)
            && !matches!(view_mode, View::Cutscene | View::Garage { .. })
            && eye.y < pixbots_sim::map::TABLE_WALL_HEIGHT + 2.0
            && !snap.map.contains(eye.x, eye.z)
        {
            let c = snap.map.clamp(eye.x, eye.z);
            let inward = Vec3::new(pos.x - c[0], 0.0, pos.z - c[1]).normalize_or_zero() * 4.0;
            Vec3::new(c[0] + inward.x, eye.y, c[1] + inward.z)
        } else {
            eye
        };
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
        let out_fb = unsafe { crate::post::bound_framebuffer(gl) };
        let post_on = self.post_on.get() && size.0 >= 64 && size.1 >= 64 && {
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
        };
        if post_on {
            if let Some(p) = self.post.borrow().as_ref() {
                p.begin(gl);
            }
            self.post_active.set(true);
        }
        self.draw_scene(gl, &vp_draw, eye, bots, first_person, matches!(view_mode, View::Garage { .. }), snap, fx, &snap.map.rects);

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
                unsafe {
                    let (vx, vy) = (ix as i32, (h - iy_top - ih) as i32);
                    gl.enable(glow::SCISSOR_TEST);
                    gl.scissor(vx, vy, iw as i32, ih as i32);
                    gl.viewport(vx, vy, iw as i32, ih as i32);
                }
                self.draw_scene(gl, &ivp, eye, bots, true, matches!(view_mode, View::Garage { .. }), snap, fx, &snap.map.rects);
                unsafe {
                    gl.disable(glow::SCISSOR_TEST);
                    gl.viewport(0, 0, size.0 as i32, size.1 as i32);
                }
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
            zoom,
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
            powers: snap.powers.on.then(|| {
                let p = &snap.powers;
                let slots =
                    p.held.iter().enumerate().map(|(i, k)| (k.name().to_string(), k.colour(), i == p.sel.min(p.held.len().saturating_sub(1)))).collect();
                let note = if p.held.is_empty() {
                    format!("POWER-UPS: NONE  (THEY LAST TO WAVE {})", pixbots_sim::powerup::block_end(snap.game.wave))
                } else {
                    format!(
                        "{} USE  {} NEXT  -  USE BY WAVE {}",
                        self.hint_keys.borrow()[0],
                        self.hint_keys.borrow()[1],
                        pixbots_sim::powerup::block_end(snap.game.wave)
                    )
                };
                (slots, note)
            }),
            chips: {
                let mut c: Vec<(String, [f32; 3], f32, f32)> =
                    snap.buffs.iter().map(|b| (b.kind.label().to_string(), zone_rgb(b.kind), b.left, pixbots_sim::zones::BUFF_SECONDS)).collect();
                // power-ups running
                for (k, left) in &snap.powers.active {
                    c.push((k.name().to_string(), k.colour(), *left, k.seconds()));
                }
                if let Some(o) = snap.game.orders {
                    let (label, col) =
                        [("DRONES: FOLLOW", [0.5, 0.7, 0.9]), ("DRONES: GUARD", [0.9, 0.8, 0.3]), ("DRONES: ATTACK", [1.0, 0.45, 0.35])][o.min(2) as usize];
                    c.push((format!("{label}  {}", self.hint_keys.borrow()[2]), col, 1.0, 1.0));
                }
                if let Some((on, ms, full)) = snap.game.cloak {
                    let (left, full) = (ms as f32 / 1000.0, (full as f32 / 1000.0).max(0.1));
                    if on {
                        c.push(("CLOAKED".to_string(), [0.6, 0.55, 1.0], left, full));
                    } else if left >= 1.0 {
                        c.push((format!("CLOAK READY  {}", self.hint_keys.borrow()[3]), [0.5, 0.45, 0.9], left, full));
                    } else {
                        c.push(("CLOAK CHARGING".to_string(), [0.35, 0.32, 0.6], left, full));
                    }
                }
                if let Some(charge) = snap.game.smoke {
                    let k = charge as f32 / 1000.0;
                    if k >= 1.0 {
                        c.push((format!("SMOKE READY  {}", self.hint_keys.borrow()[4]), [0.75, 0.75, 0.7], 1.0, 1.0));
                    } else {
                        c.push(("SMOKE REFILLING".to_string(), [0.45, 0.45, 0.42], k, 1.0));
                    }
                }
                if let Some((left, total)) = snap.game.heal {
                    let total = total.max(1) as f32 / 60.0;
                    if left == 0 {
                        c.push((format!("HEAL READY  {}", self.hint_keys.borrow()[5]), [0.3, 1.0, 0.5], total, total));
                    } else {
                        c.push(("HEAL".to_string(), [0.2, 0.6, 0.35], left as f32 / 60.0, total));
                    }
                }
                if let Some(st) = snap.statuses.first() {
                    use pixbots_sim::status as s;
                    for (on, label, col, full, left) in [
                        (st.burning > 0.0, "BURNING", [1.0, 0.45, 0.15], s::BURN_SECONDS, st.burning),
                        (st.poisoned > 0.0, "POISONED", [0.55, 0.9, 0.2], s::POISON_SECONDS, st.poisoned),
                        (st.frozen > 0.0, "FROZEN", [0.5, 0.85, 1.0], s::FREEZE_SECONDS, st.frozen),
                        (st.paralysed > 0.0, "PARALYSED", [1.0, 0.95, 0.3], s::PARALYSE_SECONDS, st.paralysed),
                    ] {
                        if on {
                            c.push((label.to_string(), col, left, full));
                        }
                    }
                }
                c
            },
            minimap: if matches!(snap.game.phase, pixbots_sim::Phase::Fighting) || matches!(view_mode, View::Strategic { .. }) {
                Some(crate::hud::Minimap {
                    half: snap.extents,
                    player: [m.pos[0], m.pos[2], m.torso_yaw],
                    enemies: snap
                        .mechs
                        .iter()
                        .filter(|e| {
                            e.team != m.team
                                && !e.dead
                                && !(e.stealth > 0.0 && (e.pos[0] - m.pos[0]).hypot(e.pos[2] - m.pos[2]) > pixbots_sim::ai::CLOAK_DETECT)
                        })
                        .map(|e| [e.pos[0], e.pos[2]])
                        .chain(snap.vehicles.iter().filter(|v| v.team != 0 && v.alive).map(|v| [v.pos[0], v.pos[2]]))
                        .collect(),
                    friends: snap
                        .vehicles
                        .iter()
                        .filter(|v| v.team == 0 && v.alive)
                        .map(|v| [v.pos[0], v.pos[2]])
                        .chain(snap.mechs.iter().skip(1).filter(|e| e.team == m.team && !e.dead).map(|e| [e.pos[0], e.pos[2]]))
                        .collect(),
                    zones: snap
                        .zones
                        .iter()
                        .map(|z| {
                            let enemy = z.owner == pixbots_sim::zones::ZoneOwner::Enemy;
                            let col = if enemy { [1.0, 0.2, 0.18] } else { zone_rgb(z.buff) };
                            (z.centre, z.radius, col, if enemy { 1.0 } else { z.progress })
                        })
                        .collect(),
                    marker: snap.extraction.and_then(|e| e.marker),
                    vents: snap
                        .vents
                        .iter()
                        .map(|v| (v.pos, v.kind == pixbots_sim::vents::VentKind::Lava, v.phase != pixbots_sim::vents::Phase::Idle))
                        .collect(),
                })
            } else {
                None
            },
            extract: match (snap.game.phase, snap.extraction) {
                (pixbots_sim::Phase::Fighting, Some(e)) | (pixbots_sim::Phase::Cleared, Some(e))
                    if snap.game.phase == pixbots_sim::Phase::Fighting || snap.game.auto_next.is_some() =>
                {
                    Some(crate::hud::ExtractHud {
                        left: e.left,
                        optional: snap.game.exit_open,
                        arrow: e.marker.map(|mk| {
                            let c = vp * glam::Vec4::new(mk[0], 0.0, mk[1], 1.0);
                            let (mut dx, mut dy) = (c.x, c.y);
                            if c.w < 0.0 {
                                dx = -dx;
                                dy = -dy;
                            }
                            let on = c.w > 0.01 && dx.abs() < c.w * 0.92 && dy.abs() < c.w * 0.85;
                            let len = dx.hypot(dy).max(1e-4);
                            let (ux, uy) = (dx / len, dy / len);
                            let pos_px = if on {
                                [(dx / c.w * 0.5 + 0.5) * w, (1.0 - (dy / c.w * 0.5 + 0.5)) * h]
                            } else {
                                [w * 0.5 + ux * (w * 0.5 - 60.0), h * 0.5 - uy * (h * 0.5 - 60.0)]
                            };
                            (pos_px, (-uy).atan2(ux), (m.pos[0] - mk[0]).hypot(m.pos[2] - mk[1]), on)
                        }),
                    })
                }
                _ => None,
            },
            capture: snap.zones.iter().find(|z| (m.pos[0] - z.centre[0]).hypot(m.pos[2] - z.centre[1]) <= z.radius).map(|z| {
                let verb = if z.owner == pixbots_sim::zones::ZoneOwner::Enemy { "RECAPTURING" } else { "CAPTURING" };
                let col = if z.owner == pixbots_sim::zones::ZoneOwner::Enemy { [1.0, 0.2, 0.18] } else { zone_rgb(z.buff) };
                (format!("{verb} {}", z.buff.label()), col, z.progress)
            }),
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
            game: if matches!(snap.game.phase, pixbots_sim::Phase::Fighting) {
                Some(GameHud {
                    wave: snap.game.wave,
                    enemies: snap.game.enemies_left,
                    score: snap.game.score,
                    integrity: m.integrity,
                    regions: m.regions,
                    lives: snap.game.lives,
                    reboot: snap.game.reboot as f32 / 60.0,
                    shield: snap.game.shield.map(|(l, f)| l as f32 / f.max(1) as f32),
                    rule: if snap.game.rule == pixbots_sim::TableRule::Plain { None } else { Some((snap.game.rule.name(), snap.game.rule.blurb())) },
                })
            } else {
                None
            },
            banner: match snap.game.phase {
                pixbots_sim::Phase::Ready if hud_on && self.flat.borrow().is_none() && self.carrier_bar.borrow().is_none() => {
                    Some(("GARAGE".to_string(), "PRESS ENTER TO START WAVE 1".to_string()))
                }
                pixbots_sim::Phase::Cleared if hud_on && snap.game.auto_next.is_some() => Some((
                    format!("WAVE {} CLEARED", snap.game.wave),
                    format!(
                        "NEXT WAVE IN {}{}",
                        (snap.game.auto_next.unwrap_or(0) + 59) / 60,
                        if snap.game.exit_open { "   THE GARAGE EXIT IS OPEN (OPTIONAL)" } else { "" }
                    ),
                )),
                pixbots_sim::Phase::Cleared if hud_on && self.flat.borrow().is_none() => Some((
                    format!("WAVE {} CLEARED", snap.game.wave),
                    format!(
                        "PRESS ENTER FOR WAVE {}{}{}",
                        snap.game.wave + 1,
                        if snap.game.next_rule == pixbots_sim::TableRule::Plain {
                            String::new()
                        } else {
                            format!("   NEXT HOUSE RULE: {}", snap.game.next_rule.name())
                        },
                        if snap.game.next_extraction { "   EXTRACTION WAVE" } else { "" }
                    ),
                )),
                pixbots_sim::Phase::GameOver if hud_on => {
                    Some(("CORE DESTROYED".to_string(), format!("WAVE {}  SCORE {}   PRESS ENTER TO RESTART", snap.game.wave, snap.game.score)))
                }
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
        // the HUD is laid out for a 720-pixel-tall screen and scaled up (ui_scale): positions given in real pixels come down with it
        let (lw, lh, s) = crate::hud::logical_size(w, h);
        let mut frame = frame;
        let down = |p: [f32; 2]| [p[0] / s, p[1] / s];
        frame.aim_px = frame.aim_px.map(down);
        frame.torso_px = frame.torso_px.map(down);
        frame.garage_cross = frame.garage_cross.map(down);
        frame.inset = frame.inset.map(|r| [r[0] / s, r[1] / s, r[2] / s, r[3] / s]);
        for n in frame.numbers.iter_mut() {
            n.0 = down(n.0);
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
