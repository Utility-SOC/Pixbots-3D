//! Screen-space HUD drawn after the scene: the aim reticle (zooms in as the torso catches the aim), the torso marker, a line between
//! them, and an optional cockpit frame. Pixel coordinates, origin top-left. One tiny shader, one streamed vertex buffer.

use crate::gfx::Gfx;

mod boards;
mod carrier;
mod fight;
mod garage;
mod messages;
mod range;
mod shapes;
mod sheet;
mod title;

pub use shapes::*;

const VS: &str = r#"#version 330 core
layout(location=0) in vec2 aPos;
void main(){ gl_Position = vec4(aPos, 0.0, 1.0); }"#;

const FS: &str = r#"#version 330 core
uniform vec4 uColor;
out vec4 oColor;
void main(){ oColor = uColor; }"#;

/// HUD colour theme: amber (default) or green phosphor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HudTheme {
    #[default]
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

/// The run status shown while fighting: your core integrity, the wave, enemies left and the score.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GameHud {
    pub wave: u32,
    pub enemies: u32,
    pub score: u32,
    pub integrity: f32,
    /// What is left of each region (torso, head, left arm, right arm, left leg, right leg): the paper doll.
    pub regions: [f32; 6],
    /// Lives left including the one in play (0 = lives are off) and seconds until the core reboots (0 = running).
    pub lives: u32,
    pub reboot: f32,
    /// The shield pool as a fraction left (0..1), when the bot has one.
    pub shield: Option<f32>,
    /// This wave's house rule (name, blurb), None for a plain wave.
    pub rule: Option<(&'static str, &'static str)>,
}

/// The extraction objective: the countdown, then a compass arrow (or an on-screen marker) and the distance.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ExtractHud {
    /// Seconds until the marker appears (0 once it is up).
    pub left: f32,
    /// The marker is the optional exit to the garage (continuous waves), not a wave objective.
    pub optional: bool,
    /// Once up: where to draw the arrow (px), the direction it points (radians, 0 = right), the distance (m), and whether the marker is on screen.
    pub arrow: Option<([f32; 2], f32, f32, bool)>,
}

/// The locked enemy: brackets round it with its name, distance and health, or an arrow at the screen's edge toward it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TargetHud {
    /// Where it is (or the arrow), and half the size of the brackets, in pixels.
    pub at: [f32; 2],
    pub half: f32,
    /// The direction the arrow points (radians, 0 = right), None while the enemy is on the screen.
    pub arrow: Option<f32>,
    pub name: String,
    pub dist: f32,
    pub left: f32,
    /// Seeking missiles can hold it (not a stealthy vehicle).
    pub missiles: bool,
    /// What it is doing, the most telling first.
    pub doing: Vec<String>,
}

/// The shop board during a tournament: the three brackets as columns of names still in (the mark: 0 plain, 1 the player's next opponent, 2 the player), those who
/// are out, the last round's results and a line of what Enter does.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TournamentBoard {
    pub title: String,
    pub columns: Vec<(String, Vec<(String, u8)>)>,
    pub out: Vec<String>,
    pub last: Vec<String>,
    pub footer: String,
}

/// The minimap: the table seen from above, north up.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Minimap {
    /// Half the table size (x, z) in metres.
    pub half: [f32; 2],
    /// The player: x, z, torso yaw.
    pub player: [f32; 3],
    /// Live enemies (x, z).
    pub enemies: Vec<[f32; 2]>,
    /// Your own vehicles and bots (x, z).
    pub friends: Vec<[f32; 2]>,
    /// Capture rings: centre x, z, radius, colour, progress.
    pub zones: Vec<([f32; 2], f32, [f32; 3], f32)>,
    /// The enemy the player has locked.
    pub target: Option<[f32; 2]>,
    /// The extraction marker, once it is up.
    pub marker: Option<[f32; 2]>,
    /// Ground vents: position, lava (else geyser), and whether it is warning or erupting.
    pub vents: Vec<([f32; 2], bool, bool)>,
}

/// Where the minimap is drawn: x, y, width, height (design pixels).
pub fn minimap_rect(w: f32) -> [f32; 4] {
    [w - 24.0 - 150.0, 48.0, 150.0, 150.0]
}

/// Colour of a paper-doll box for what is left of its region.
pub fn doll_rgb(left: f32) -> [f32; 3] {
    if left <= 0.0 {
        [0.30, 0.30, 0.34]
    } else if left < 0.34 {
        [1.0, 0.30, 0.25]
    } else if left < 0.67 {
        [1.0, 0.72, 0.20]
    } else {
        [0.35, 0.85, 0.50]
    }
}

/// The paper doll's boxes as (region index, x, y, w, h) in a 60 x 96 cell, the same cell for any size.
pub const DOLL_BOXES: [(usize, f32, f32, f32, f32); 6] = [
    (1, 22.0, 0.0, 16.0, 14.0),
    (0, 18.0, 17.0, 24.0, 32.0),
    (2, 4.0, 17.0, 11.0, 32.0),
    (3, 45.0, 17.0, 11.0, 32.0),
    (4, 16.0, 52.0, 12.0, 40.0),
    (5, 32.0, 52.0, 12.0, 40.0),
];

/// What the HUD needs each frame (screen-space points are `None` when behind the camera).
/// Loot read-out: haul totals, pickup toasts (text, rarity, age in seconds) and the debug grant panel.
#[derive(Clone, Debug, Default)]
pub struct LootHud {
    pub haul: Option<(u32, u32)>,
    pub toasts: Vec<(String, u8, f32)>,
    /// Debug panel lines: (text, selected). Empty when closed.
    pub debug: Vec<(String, bool)>,
    /// The draft's three cards and the pass row while they are up; empty otherwise. And the one under the pointer.
    pub draft: Vec<crate::draft::Card>,
    pub draft_hover: Option<usize>,
    /// What the cards ask.
    pub draft_head: String,
    /// The Training lesson in play (training.rs).
    pub lesson: Option<LessonHud>,
    /// Live-bound drive controls card shown in wave 1 until used or toggled.
    pub controls_card: Vec<String>,
}

/// The lesson panel: the teacher's lines, the goal with a bar, and what to press when it is done.
#[derive(Clone, Debug, Default)]
pub struct LessonHud {
    pub teacher: String,
    pub title: String,
    pub lines: Vec<String>,
    pub goal: String,
    pub progress: f32,
    pub done: Option<String>,
}

/// Rarity colours (shared by the HUD and the pickups on the table): grey, green, blue, gold, magenta.
/// The colour-vision profile in use (Settings): 0 off, 1 deuteranopia, 2 protanopia, 3 tritanopia.
pub static VISION: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
pub const VISION_NAMES: [&str; 4] = ["OFF", "DEUTERANOPIA", "PROTANOPIA", "TRITANOPIA"];

pub fn vision() -> u8 {
    VISION.load(std::sync::atomic::Ordering::Relaxed)
}

/// Grey and four rarities that stay apart for each profile.
const RARITY: [[[f32; 3]; 5]; 3] = [
    // deuteranopia: nothing differs by red against green alone (Okabe-Ito)
    [[0.78, 0.80, 0.84], [0.34, 0.71, 0.91], [0.00, 0.45, 0.70], [0.90, 0.62, 0.00], [0.80, 0.47, 0.65]],
    // protanopia: reds look dark, so the warm end is carried by yellow and a light pink
    [[0.72, 0.74, 0.78], [0.40, 0.80, 1.00], [0.10, 0.35, 0.85], [0.98, 0.85, 0.15], [1.00, 0.65, 0.80]],
    // tritanopia: nothing differs by blue against yellow alone
    [[0.78, 0.80, 0.84], [0.00, 0.72, 0.62], [0.00, 0.42, 0.45], [0.95, 0.35, 0.30], [1.00, 0.70, 0.75]],
];

pub fn rarity_rgb(r: u8) -> [f32; 3] {
    if vision() > 0 {
        return RARITY[(vision() as usize - 1).min(2)][r.min(4) as usize];
    }
    match r {
        0 => [0.78, 0.80, 0.84],
        1 => [0.35, 0.85, 0.40],
        2 => [0.30, 0.55, 1.00],
        3 => [1.00, 0.70, 0.15],
        _ => [0.95, 0.30, 0.95],
    }
}

/// The player's own UI scale on top of the automatic one (Settings / `--ui-scale`), as f32 bits; 1.0 by default.
pub static UI_SCALE_USER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x3f80_0000);

/// How big the HUD is drawn on a screen `h` pixels tall: it is laid out for a 720-pixel-tall screen and scaled up from there (2026-11-27: at
/// 1080p and above it was drawn in fixed pixels and came out tiny), times the player's own setting.
pub fn ui_scale(h: f32) -> f32 {
    let user = f32::from_bits(UI_SCALE_USER.load(std::sync::atomic::Ordering::Relaxed));
    ((h / 720.0).max(1.0) * user).clamp(0.75, 4.0)
}

/// The size the HUD lays itself out in for a real screen of w x h (the screen divided by `ui_scale`).
pub fn logical_size(w: f32, h: f32) -> (f32, f32, f32) {
    let s = ui_scale(h);
    (w / s, h / s, s)
}

/// One slot card in the 5-slot Carrier Setup Garage.
#[derive(Clone, Debug)]
pub struct CarrierSetupSlot {
    pub title: String,
    pub unit_name: String,
    pub unit_tag: String,
    pub stats_line: String,
    pub color: [f32; 3],
    pub selected: bool,
    pub hovered: bool,
    pub configurable: bool,
    pub dropdown_open: bool,
    pub options: Vec<String>,
}

/// The 5-slot Carrier Setup Garage overlay.
#[derive(Clone, Debug)]
pub struct CarrierBarView {
    /// What is going on: supply, the two carriers, how to give orders.
    pub lines: Vec<String>,
    /// The commands, each with whether it can be paid for now.
    pub buttons: Vec<(String, bool)>,
    /// The selection box being dragged (x, y, w, h in design pixels).
    pub drag: Option<[f32; 4]>,
    /// Where the last order was given, while it is still shown (design pixels).
    pub mark: Option<[f32; 2]>,
    /// The selected squad bots on screen (vehicles wear their ring on the table).
    pub picked: Vec<[f32; 2]>,
}

/// The carrier command bar's buttons, centred along the bottom (the lines sit above them).
pub fn carrier_bar_rects(w: f32, h: f32, n: usize) -> Vec<[f32; 4]> {
    let gap = 6.0;
    let bw = ((w - 40.0 - gap * (n.max(1) - 1) as f32) / n.max(1) as f32).min(170.0);
    let x0 = (w - bw * n as f32 - gap * (n.max(1) - 1) as f32) * 0.5;
    (0..n).map(|i| [x0 + i as f32 * (bw + gap), h - 52.0, bw, 36.0]).collect()
}

#[derive(Clone, Debug)]
pub struct CarrierSetupView {
    pub slots: Vec<CarrierSetupSlot>,
    pub hint: String,
}

/// Screen rectangles for one Carrier Setup slot card (shared between drawing and hit testing).
#[derive(Clone, Copy, Debug)]
pub struct CarrierSlotRects {
    pub card: [f32; 4],
    pub hex_center: [f32; 2],
    pub hex_r: f32,
    pub prev_btn: [f32; 4],
    pub dropdown: [f32; 4],
    pub next_btn: [f32; 4],
    pub config: [f32; 4],
}

pub fn carrier_setup_rects(w: f32, h: f32, n: usize) -> (Vec<CarrierSlotRects>, [f32; 4]) {
    let n = n.max(1);
    let margin = 28.0;
    let gap = 14.0;
    let total_w = (w - margin * 2.0).max(400.0);
    let cw = ((total_w - gap * (n as f32 - 1.0)) / n as f32).min(240.0);
    let row_w = cw * n as f32 + gap * (n as f32 - 1.0);
    let x0 = (w - row_w) * 0.5;
    let cy_card = (h * 0.16).max(90.0);
    let card_h = (h * 0.62).clamp(280.0, 400.0);
    let hex_r = (cw * 0.34).clamp(38.0, 62.0);
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let x = x0 + i as f32 * (cw + gap);
        let hex_center = [x + cw * 0.5, cy_card + 44.0 + hex_r];
        let drop_y = hex_center[1] + hex_r + 38.0;
        let arrow_w = 26.0;
        let inner_w = (cw - 24.0 - arrow_w * 2.0 - 8.0).max(60.0);
        let prev_btn = [x + 12.0, drop_y, arrow_w, 32.0];
        let dropdown = [x + 12.0 + arrow_w + 4.0, drop_y, inner_w, 32.0];
        let next_btn = [x + 12.0 + arrow_w + 4.0 + inner_w + 4.0, drop_y, arrow_w, 32.0];
        let config = [x + 12.0, drop_y + 42.0, cw - 24.0, 30.0];
        out.push(CarrierSlotRects { card: [x, cy_card, cw, card_h], hex_center, hex_r, prev_btn, dropdown, next_btn, config });
    }
    let lw = 260.0f32.min(w - 40.0);
    let launch = [(w - lw) * 0.5, (cy_card + card_h + 24.0).min(h - 62.0), lw, 40.0];
    (out, launch)
}

pub fn carrier_dropdown_option_rect(r: &CarrierSlotRects, oi: usize, total: usize) -> [f32; 4] {
    let item_h = 26.0;
    let base_x = r.prev_btn[0];
    let total_w = r.config[2];
    let base_y = r.dropdown[1] + r.dropdown[3] + 2.0;
    if total > 5 {
        let col = oi % 2;
        let row = oi / 2;
        let col_w = (total_w - 4.0) * 0.5;
        [base_x + col as f32 * (col_w + 4.0), base_y + row as f32 * item_h, col_w, item_h]
    } else {
        [base_x, base_y + oi as f32 * item_h, total_w, item_h]
    }
}

#[derive(Default)]
pub struct HudFrame {
    pub loot: LootHud,
    /// The fire groups in use (only when there are two or more): a line each, lit while that group's button is held.
    pub fire_groups: Vec<(String, bool)>,
    /// A hit marker on the reticle: strength 0 to 1 (fading) and whether it was a kill.
    pub hit_marker: (f32, bool),
    pub aim_px: Option<[f32; 2]>,
    pub torso_px: Option<[f32; 2]>,
    /// Radians the aim leads the torso; drives the reticle zoom (wide while the torso is still catching up).
    pub lead: f32,
    pub cockpit: bool,
    pub show_reticle: bool,
    /// Zoom window rectangle (x, y from the top, width, height) in pixels, when it is up.
    pub inset: Option<[f32; 4]>,
    pub theme: HudTheme,
    /// Engine-power gauge: (lever setting, actual signed speed as a fraction of top speed), both -0.4..1. None when not in cruise mode.
    pub gauge: Option<(f32, f32)>,
    pub game: Option<GameHud>,
    /// Selected weapon (index into the roster); the roster is listed bottom right with this one lit.
    pub weapon: Option<usize>,
    /// A subtitle for a sound, bottom centre.
    pub subtitle: Option<String>,
    /// Garage inspector: (title, detail) for the plate under the crosshair, and whether to draw the crosshair.
    pub inspector: Option<(String, String)>,
    /// The garage editor's panel (the haul, the energy summary, the keys).
    pub garage_panel: Option<crate::garage::Panel>,
    /// The flat garage screen: tabs, the part's hex grid, the action bar.
    pub flat: Option<crate::flat::Flat>,
    /// Timed buffs and statuses running: (label, colour, seconds left, seconds in full).
    pub chips: Vec<(String, [f32; 3], f32, f32)>,
    /// The power-ups held (name, colour, selected) and the line under them (keys and the wave they last until), when power-ups are on.
    pub powers: Option<(Vec<(String, [f32; 3], bool)>, String)>,
    /// Damage numbers on screen: where, the text, its height and colour (feel.rs).
    pub numbers: Vec<([f32; 2], String, f32, [f32; 4])>,
    /// Hits on the player: an arc at the screen's edge toward each (where, alpha); the red edge (0..1); the low-health pulse (0..1).
    pub hurt: Vec<([f32; 2], f32)>,
    pub hurt_edge: f32,
    pub low_pulse: f32,
    /// The end-of-wave tally: title and lines (label, value, colour, alpha).
    pub tally: Option<(String, Vec<(String, String, [f32; 3], f32)>)>,
    /// The crate reveal under the tally: (label, rarity, turned over 0..1, arrival flash 1..0, fade).
    pub reveal: Vec<(String, u8, f32, f32, f32)>,
    /// The boss: name, body left (0..1), the trailing chip, and the intro card's alpha.
    pub boss: Option<(String, f32, f32, f32)>,
    /// The bot is down: what hurt it most (label, share), for the death screen.
    pub down: Option<Vec<(String, f32)>>,
    /// The minimap, while fighting.
    pub minimap: Option<Minimap>,
    pub extract: Option<ExtractHud>,
    pub target: Option<TargetHud>,
    /// An enemy jammer has the player: how badly (0..1) and the tick, which the reticle's disruption runs on.
    pub jam: Option<(f32, u32)>,
    /// The player is standing in a capture ring: (label, colour, progress 0..1).
    pub capture: Option<(String, [f32; 3], f32)>,
    /// The War Room, drawn over everything else in the garage.
    pub warroom: Option<crate::warroom::WarRoomHud>,
    /// The tournament board over the shop table (drawn above everything but the cutscene).
    pub board: Option<TournamentBoard>,
    /// The pause menu, drawn over everything.
    pub menu: Option<crate::menu::MenuView>,
    /// A seeded run's name ("DAILY 2026-11-23", "SEED 42"), top left.
    pub run_label: Option<String>,
    pub garage_cross: Option<[f32; 2]>,
    /// The system's pointer is already at `garage_cross`: the crosshair is left out.
    pub pointer_shown: bool,
    /// A sticky note from Frank: (text, opacity 0..1).
    pub note: Option<(String, f32)>,
    /// Jumpjet fuel (0..1) when the bot has jumpjets.
    pub fuel: Option<f32>,
    /// Big message and a smaller prompt line (garage, wave cleared, game over...).
    pub banner: Option<(String, String)>,
    /// 5-slot Carrier Setup Garage overlay.
    pub carrier_setup: Option<CarrierSetupView>,
    pub carrier_bar: Option<CarrierBarView>,
    /// The Test Range's panel, while the bot stands on it.
    pub range: Option<crate::range::Panel>,
    /// The garage's sheet over everything: the bots, or a question.
    pub sheet: Option<crate::garage::sheet::Sheet>,
}

impl Hud {
    pub fn new(gl: &Gfx) -> Result<Hud, String> {
        let prog = gl.program(VS, FS)?;
        let vao = gl.create_vertex_array()?;
        let vbo = gl.create_buffer()?;
        gl.bind_vertex_array(Some(vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 8, 0);
        Ok(Hud { u_color: gl.get_uniform_location(prog, "uColor"), prog, vao, vbo })
    }

    /// Send a canvas to the screen: one upload, then one draw per colour.
    pub fn submit(&self, gl: &Gfx, canvas: &Canvas) {
        let verts: Vec<f32> = canvas.layers.iter().flat_map(|(b, _)| b.verts.iter().copied()).collect();
        gl.disable(glow::DEPTH_TEST);
        gl.disable(glow::CULL_FACE);
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        gl.use_program(Some(self.prog));
        gl.bind_vertex_array(Some(self.vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo));
        gl.buffer_data(glow::ARRAY_BUFFER, &verts, glow::STREAM_DRAW);
        let mut first = 0;
        for (batch, c) in &canvas.layers {
            let n = (batch.verts.len() / 2) as i32;
            gl.uniform_4_f32(self.u_color.as_ref(), c[0], c[1], c[2], c[3]);
            gl.draw_arrays(glow::TRIANGLES, first, n);
            first += n;
        }
        gl.disable(glow::BLEND);
        gl.enable(glow::DEPTH_TEST);
        gl.enable(glow::CULL_FACE);
    }

    pub fn draw(&self, gl: &Gfx, w: f32, h: f32, f: &HudFrame) {
        self.submit(gl, &paint(w, h, f));
    }

    /// A panel of text lines at the top left (the DIY builder's readout).
    pub fn draw_lines(&self, gl: &Gfx, w: f32, h: f32, lines: &[String]) {
        let mut out = Canvas::new(w, h);
        messages::text_panel(&mut out, lines);
        self.submit(gl, &out);
    }

    /// The garage crosshair at a point (logical HUD coordinates).
    pub fn draw_garage_cross(&self, gl: &Gfx, w: f32, h: f32, at: [f32; 2]) {
        let mut out = Canvas::new(w, h);
        garage::garage_cross(&mut out, at);
        self.submit(gl, &out);
    }

    pub fn draw_cutscene(&self, gl: &Gfx, w: f32, h: f32, line: Option<(&str, &str, usize, bool)>, t: f32) {
        let mut out = Canvas::new(w, h);
        title::cutscene(&mut out, line, t);
        self.submit(gl, &out);
    }

    /// Hit-test a `MenuView` in logical HUD coordinates (`w`, `h`), returning `(row_index, x_fraction)` if over a row.
    pub fn menu_hit(w: f32, h: f32, m: &crate::menu::MenuView, [mx, my]: [f32; 2]) -> Option<(usize, f32)> {
        if m.rows.is_empty() {
            return None;
        }
        if m.splash {
            let x = (w * 0.07).max(36.0);
            let rw = (w * 0.45).max(360.0);
            let logo_h = (h * 0.11).clamp(44.0, 96.0);
            let y_start = h * 0.18 + logo_h * 1.25 + 56.0;
            let row_h = 34.0;
            if mx >= x && mx <= x + rw && my >= y_start {
                let idx = ((my - y_start) / row_h) as usize;
                if idx < m.rows.len() {
                    return Some((idx, ((mx - x) / rw).clamp(0.0, 1.0)));
                }
            }
            None
        } else {
            title::menu_rows(w, h, m)
                .iter()
                .position(|r| mx >= r.rect[0] && mx <= r.rect[0] + r.rect[2] && my >= r.rect[1] && my < r.rect[1] + r.rect[3])
                .map(|i| (i, ((mx - (w - 560.0f32.min(w - 40.0)) * 0.5) / 560.0f32.min(w - 40.0)).clamp(0.0, 1.0)))
        }
    }
}

/// The whole HUD for one frame, bottom to top. No graphics calls: what is on screen can be checked in a test.
pub fn paint(w: f32, h: f32, f: &HudFrame) -> Canvas {
    let mut out = Canvas::new(w, h);
    let panels: &[fn(&mut Canvas, &HudFrame)] = &[
        fight::cockpit_frame,
        fight::zoom_lens,
        messages::banner,
        fight::hit_marker,
        fight::run_status,
        fight::minimap,
        fight::extraction,
        fight::target,
        fight::target_panel,
        fight::fuel_gauge,
        fight::engine_gauge,
        messages::franks_note,
        messages::haul_line,
        messages::toasts,
        messages::lesson,
        messages::debug_grants,
        garage::flat,
        garage::editor_panel,
        boards::tournament_board,
        boards::war_room,
        garage::inspector,
        messages::draft_cards, // over the garage too
        garage::crosshair,
        messages::subtitle,
        fight::hits_and_numbers,
        fight::boss_bar,
        fight::death_report,
        fight::wave_tally,
        fight::powers,
        fight::fire_groups,
        fight::weapon_list,
        fight::reticle,
        range::test_range,
        sheet::sheet,
        title::menu,
        carrier::carrier_bar,
        carrier::carrier_setup,
    ];
    for panel in panels {
        panel(&mut out, f);
    }
    out
}

/// A colour at an opacity.
fn with(c: [f32; 3], a: f32) -> [f32; 4] {
    [c[0], c[1], c[2], a]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The highest and lowest point of everything on a canvas, as x0, y0, x1, y1 in pixels.
    fn bounds(c: &Canvas) -> [f32; 4] {
        c.layers.iter().flat_map(|(b, _)| b.verts.chunks(2)).fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |a, v| {
            let (x, y) = ((v[0] * 0.5 + 0.5) * c.w, (0.5 - v[1] * 0.5) * c.h);
            [a[0].min(x), a[1].min(y), a[2].max(x), a[3].max(y)]
        })
    }

    fn fighting() -> HudFrame {
        HudFrame {
            show_reticle: true,
            aim_px: Some([640.0, 360.0]),
            torso_px: Some([600.0, 380.0]),
            game: Some(GameHud {
                wave: 12,
                enemies: 7,
                score: 123_456,
                integrity: 0.4,
                regions: [0.5; 6],
                lives: 3,
                reboot: 0.0,
                shield: Some(0.5),
                rule: None,
            }),
            fuel: Some(0.5),
            gauge: Some((0.8, 0.6)),
            boss: Some(("THE LANDLORD".into(), 0.5, 0.7, 1.0)),
            minimap: Some(Minimap { half: [100.0, 100.0], enemies: vec![[10.0, 20.0]], ..Default::default() }),
            target: Some(TargetHud {
                at: [640.0, 30.0],
                half: 900.0,
                name: "GUNSHIP".into(),
                dist: 80.0,
                left: 0.5,
                doing: vec!["CIRCLING".into(), "BURNING".into()],
                ..Default::default()
            }),
            jam: Some((1.0, 77)),
            fire_groups: vec![("GROUP 1".into(), true), ("PULSE CANNON".into(), false)],
            subtitle: Some("(A CAT, FAR TOO CLOSE)".into()),
            ..Default::default()
        }
    }

    #[test]
    fn an_empty_frame_paints_nothing_and_a_fight_stays_on_the_screen() {
        assert!(paint(1280.0, 720.0, &HudFrame::default()).layers.is_empty());
        for (w, h) in [(1280.0, 720.0), (960.0, 720.0), (1700.0, 720.0)] {
            let c = paint(w, h, &fighting());
            let [x0, y0, x1, y1] = bounds(&c);
            assert!(c.layers.len() > 20 && x0 >= -1.0 && y0 >= -1.0 && x1 <= w + 1.0 && y1 <= h + 1.0, "{w}x{h}: {x0} {y0} {x1} {y1}");
        }
    }

    #[test]
    fn the_garage_has_one_cursor_not_two() {
        let mut f = HudFrame { garage_cross: Some([300.0, 200.0]), ..Default::default() };
        assert!(!paint(1280.0, 720.0, &f).layers.is_empty(), "no system pointer: the crosshair is the cursor");
        f.pointer_shown = true;
        assert!(paint(1280.0, 720.0, &f).layers.is_empty(), "the system pointer is the cursor");
    }

    #[test]
    fn a_garage_message_is_always_in_view_whatever_the_haul_holds() {
        let long = "picked up the Drone Bay and the drone inside it: ".repeat(4);
        for (w, h) in [(1280.0, 720.0), (960.0, 720.0), (1700.0, 720.0), (800.0, 600.0)] {
            for rows in [0, 5, 200] {
                let panel = |message: Option<String>| crate::garage::Panel {
                    rows: (0..rows).map(|i| (format!("WEAPON MOUNT x{i}"), 2, i == 0, None)).collect(),
                    summary: vec!["FIREPOWER: 1234 DPS   1234 VOLLEY (12 MOUNTS)".into(); 9],
                    stats: (0..30).map(|i| ("CLOAK SEEN FROM 123.4 M".into(), (i % 3 == 0).then(|| ("234.5 M".into(), i % 2 == 0)))).collect(),
                    shots: vec!["L ARM 123 DMG 1.5 PER S LIGHTNING".into(); 12],
                    hints: vec!["Z UNDO   Y REDO".into(); 20],
                    message,
                    unsaved: false,
                };
                let shown = |message: Option<String>| paint(w, h, &HudFrame { garage_panel: Some(panel(message)), ..Default::default() });
                let mut c = shown(Some(long.clone()));
                let [x0, y0, x1, y1] = bounds(&c);
                assert!(x0 >= 0.0 && y0 >= 0.0 && x1 <= w && y1 <= h, "{w}x{h}, {rows} rows: {x0} {y0} {x1} {y1}");
                // the message's lines are painted last, every one of them
                let lines = wrap_line(&long, 12.0, 340.0 - 28.0);
                assert!(lines.len() > 3, "a long one wraps");
                let only = Canvas { layers: c.layers.split_off(c.layers.len() - lines.len()), ..c };
                let [_, top, right, foot] = bounds(&only);
                assert!(foot - top > (lines.len() - 1) as f32 * 17.0 && right <= w - 24.0 - 14.0 + 1.0, "{w}x{h}, {rows} rows: {top} {foot} {right}");
            }
        }
    }

    #[test]
    fn the_fight_panels_hide_with_the_reticle() {
        let hidden = HudFrame { show_reticle: false, subtitle: None, ..fighting() };
        assert!(paint(1280.0, 720.0, &hidden).layers.is_empty());
    }

    #[test]
    fn every_key_shows_beside_its_label_and_a_click_lands_on_the_row_drawn() {
        // the owner, 2027-01-02: "some of the labels are longer than the button/too long to see the key mapped"
        let b = crate::actions::Bindings::default();
        let mut m = crate::menu::Menu::new();
        m.page = crate::menu::Page::Keys;
        let mut two = 0;
        for sel in 0..crate::menu::rebindable().len() + 2 {
            m.sel = sel;
            let v = m.view(&b, 5.0);
            let rows = title::menu_rows(1280.0, 720.0, &v);
            for (i, (r, (label, value, _))) in rows.iter().zip(&v.rows).enumerate() {
                let [x, y, w, h] = r.rect;
                for l in &r.lines {
                    assert!(x + 14.0 + Batch::text_width(l, 13.0) + 10.0 < x + w - 14.0 - Batch::text_width(value, 13.0), "{label}: {value}");
                }
                two += usize::from(r.lines.len() == 2);
                assert!(r.lines.len() <= 2, "{label}");
                for at in [y + 1.0, y + h - 1.0] {
                    assert_eq!(Hud::menu_hit(1280.0, 720.0, &v, [x + w * 0.5, at]).map(|h| h.0), Some(i), "{label}");
                }
            }
            let last = rows.last().unwrap().rect;
            assert!(rows[0].rect[1] >= 52.0 && last[1] + last[3] < 690.0, "row {sel}: the page stays on the screen");
        }
        assert!(two > 0);
    }

    #[test]
    fn every_line_of_every_scene_stays_inside_its_box() {
        // the owner, 2027-01-02: "some of the cinematic dialogue still goes out of the box"
        fn texts(v: &serde_json::Value, out: &mut Vec<String>) {
            match v {
                serde_json::Value::Object(o) => o.iter().for_each(|(k, v)| match v.as_str() {
                    Some(t) if k == "text" => out.push(t.to_string()),
                    _ => texts(v, out),
                }),
                serde_json::Value::Array(a) => a.iter().for_each(|v| texts(v, out)),
                _ => {}
            }
        }
        let mut all = vec!["a much longer line than any scene has today ".repeat(12)];
        for dir in ["cutscenes", "story", "g/cutscenes"] {
            for f in std::fs::read_dir(format!("{}/../../config/{dir}", env!("CARGO_MANIFEST_DIR"))).unwrap() {
                let t = std::fs::read_to_string(f.unwrap().path()).unwrap();
                texts(&serde_json::from_str(&t).unwrap(), &mut all);
            }
        }
        assert!(all.len() > 100, "{}", all.len());
        for (w, h) in [(1280.0, 720.0), (960.0, 720.0), (1000.0, 600.0)] {
            for t in &all {
                let mut c = Canvas::new(w, h);
                title::cutscene(&mut c, Some(("Frank", t, t.chars().count(), true)), 0.6);
                let layer = |n: usize| {
                    let mut b = Batch::new(w, h);
                    b.verts.clone_from(&c.layers[n].0.verts);
                    bounds(&Canvas { layers: vec![(b, [1.0; 4])], ..Canvas::new(w, h) })
                };
                // bars, hint, panel, edge, name, words
                let (panel, words) = (layer(2), layer(5));
                assert!(words[0] >= panel[0] && words[2] <= panel[2] && words[1] >= panel[1] && words[3] <= panel[3], "{w}x{h} {words:?} in {panel:?}: {t}");
                assert!(panel[1] > h * 0.115, "{t}");
            }
        }
    }

    #[test]
    fn the_title_screen_hides_the_haul_line_and_the_subtitle() {
        let mut f = HudFrame { subtitle: Some("HELLO".into()), loot: LootHud { haul: Some((3, 2)), ..Default::default() }, ..Default::default() };
        let shown = paint(1280.0, 720.0, &f).layers.len();
        f.menu = Some(crate::menu::MenuView { splash: true, ..Default::default() });
        let title = paint(1280.0, 720.0, &f).layers.len();
        f.subtitle = None;
        f.loot.haul = None;
        assert!(shown > 0 && title == paint(1280.0, 720.0, &f).layers.len(), "both are left out on the title");
    }

    #[test]
    fn the_hud_scales_up_from_720p_and_never_shrinks_below_it() {
        assert_eq!(ui_scale(720.0), 1.0);
        assert_eq!(ui_scale(600.0), 1.0, "small windows keep full size");
        assert!((ui_scale(1080.0) - 1.5).abs() < 1e-6);
        assert!((ui_scale(2160.0) - 3.0).abs() < 1e-6);
        let (w, h, s) = logical_size(1920.0, 1080.0);
        assert!((w - 1280.0).abs() < 1e-3 && (h - 720.0).abs() < 1e-3 && (s - 1.5).abs() < 1e-6, "1080p lays out like 720p");
    }

    #[test]
    fn the_paper_doll_covers_every_region_once_and_colours_by_damage() {
        let mut seen = [0; 6];
        for (i, ..) in DOLL_BOXES {
            seen[i] += 1;
        }
        assert_eq!(seen, [1; 6]);
        assert!(doll_rgb(1.0)[1] > doll_rgb(1.0)[0], "whole is green");
        assert!(doll_rgb(0.2)[0] > doll_rgb(0.2)[1], "nearly gone is red");
        assert_eq!(doll_rgb(0.0), [0.30, 0.30, 0.34], "lost is grey");
    }

    #[test]
    fn text_draws_every_letter_the_prompts_use_and_has_a_width() {
        let mut b = Batch::new(800.0, 600.0);
        b.text(10.0, 10.0, 20.0, "PRESS ENTER TO START WAVE 1 - CORE DESTROYED / RESTART", 1.0);
        assert!(!b.is_empty());
        for c in "ABCDEFGHIJKLMNOPQRSTUVWXYZ".chars() {
            let mut one = Batch::new(800.0, 600.0);
            one.text(0.0, 0.0, 20.0, &c.to_string(), 1.0);
            assert!(!one.is_empty(), "letter {c} has strokes");
        }
        // dialogue needs lower case (small caps) and punctuation
        for c in "abcdefghijklmnopqrstuvwxyz,!?'\"();_*=<>".chars() {
            let mut one = Batch::new(800.0, 600.0);
            one.text(0.0, 0.0, 20.0, &c.to_string(), 1.0);
            assert!(!one.is_empty(), "glyph {c:?} has strokes");
        }
        assert_eq!(Batch::text_width("hello", 20.0), Batch::text_width("HELLO", 20.0), "small caps keep the advance");
        assert!(Batch::text_width("WAVE", 20.0) > Batch::text_width("W", 20.0));
        assert_eq!(Batch::text_width("", 20.0), 0.0);
    }

    #[test]
    fn other_scripts_draw_from_the_bitmap_font_and_wide_ones_take_two_cells() {
        for c in "ЖжΩωあア中한אﺏกőłč".chars() {
            let mut one = Batch::new(800.0, 600.0);
            one.text(0.0, 0.0, 20.0, &c.to_string(), 1.0);
            assert!(!one.is_empty(), "{c:?} is drawn");
        }
        assert_eq!(Batch::text_width("Ж", 20.0), Batch::text_width("W", 20.0), "one cell");
        assert_eq!(Batch::text_width("中中", 20.0), Batch::text_width("WWWW", 20.0), "two cells each");
        let lines = wrap_line("中中中中中中", 20.0, 100.0);
        assert!(lines.len() > 1 && lines.concat() == "中中中中中中", "{lines:?}");
    }

    #[test]
    fn digits_and_signed_numbers_produce_geometry() {
        let mut b = Batch::new(800.0, 600.0);
        let w = b.number(10.0, 10.0, 14.0, -42, 1.0);
        assert!(w > 20.0 && !b.is_empty());
        let mut one = Batch::new(800.0, 600.0);
        one.digit(0.0, 0.0, 14.0, 1, 1.0);
        let mut eight = Batch::new(800.0, 600.0);
        eight.digit(0.0, 0.0, 14.0, 8, 1.0);
        assert!(eight.verts.len() > one.verts.len(), "8 lights all seven segments, 1 only two");
    }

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
