//! Pixbots-3D app shell (P0): GL 4.2 core window, fixed-tick sim behind the local transport, action map,
//! frame/tick stats and the DebugRoom-style report.
//!
//! Usage: pixbots [--build NAME|PATH] [--garage] [--hud amber|green] [--tables NxM] [--map l] [--enemies N] [--optics 1.5|2.5|4|8] [--jet] [--topple] [--loot-demo] [--no-editor] [--no-learn] [--no-packets] [--kit MAKER] [--enemy-kit MAKER] [--mute] [--garage-script STEPS] [--terrain FAMILY] [--nests N] [--story] [--story-at WAVE] [--story-beat WAVE] [--difficulty easy|medium|spicy-medium|hard|spicy-hard|why] [--hp-cap X] [--cat] [--cat-now] [--cat-skip SECONDS] [--cat-play SECONDS] [--shelves|--no-shelves] [--stock farsight=0.2,aegis=1] [--stock-wave N] [--shot OUT.ppm] [--seconds N] [--no-vsync] [--warmup N] [--report PATH]
//!        pixbots --sim-bench [--players N] [--ticks N]     (no window, no GPU)
//!        pixbots --calibrate                               (print canary ms, to set CAL_REF_MS)

mod actions;
mod app;
mod archenemy;
mod args;
mod audio;
mod bench;
mod builder;
mod cast;
mod chatter;
mod codex;
mod crash;
mod daily;
mod draft;
mod drivezoom;
mod dronemodels;
mod effects;
mod enemies;
mod feel;
mod flat;
mod font;
mod gamepad;
mod garage;
mod hud;
mod kpi;
mod lan;
mod manual;
mod masochism;
mod menu;
mod modes;
mod newgame;
mod photo;
mod playsession;
mod post;
mod prefs;
mod range;
mod renderer;
mod reps;
mod rivals;
mod runsave;
mod sandbox;
mod savever;
mod scenario;
mod scenery;
mod sculpt;
mod shelves;
mod shotmodels;
mod shots;
mod stage;
mod stats;
mod telemetry;
mod terrain_art;
mod ticker;
mod tournament;
mod training;
mod vehiclemodels;
mod warroom;
use args::*;
use bench::*;
use effects::Effects;
use hud::HudTheme;
use prefs::*;

use actions::{Action, Bindings, HeldActions};
use glow::HasContext;
use glutin::config::ConfigTemplateBuilder;
use glutin::context::{ContextApi, ContextAttributesBuilder, GlProfile, NotCurrentGlContext, PossiblyCurrentContext, Version};
use glutin::display::{GetGlDisplay, GlDisplay};
use glutin::surface::{GlSurface, Surface, SwapInterval, WindowSurface};
use glutin_winit::{DisplayBuilder, GlWindow};
use pixbots_sim::command::{BTN_BRAKE, BTN_FIRE_1, BTN_FIRE_2, BTN_FIRE_MODE, BTN_GROUP_NEXT, BTN_GROUP_PREV, BTN_JUMPJET};
use pixbots_sim::transport::{local_pair, ClientTransport, LocalClient, LocalServer, ServerTransport};
use pixbots_sim::{PlayerCommand, World, TICK_HZ};
use renderer::{BotDraw, CamMode, GpuBot, Renderer, View};
use stats::FrameStats;
use std::collections::{HashMap, HashSet};
use std::num::NonZeroU32;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::PhysicalKey;
use winit::raw_window_handle::HasWindowHandle;
use winit::window::{CursorGrabMode, Window, WindowId};

/// Torso mouse sensitivity in milliradians per pixel of mouse movement (5 = 0.29 degrees per pixel). `[` and `]` adjust it live.
/// Milliradians of turn per mouse count (set it in Esc, Settings). 5 was about four times what a shooter's usual setting turns, and 1.5 was still a bit
/// fast, so the default is 0.8.
const DEFAULT_SENS: f32 = 0.8;
/// Earlier defaults: a saved file holding one of them was never a choice, so it is ignored.
const OLD_DEFAULT_SENS: [f32; 2] = [5.0, 1.5];
/// Right mouse button = hold for the zoom window (an inset magnified view along the aim). Mouse sensitivity drops a little while it is up.
const ZOOM_SENS_DROP: f32 = 0.4;

/// Mouse movement (pixels this tick) to the quantised torso turn the sim receives (milliradians, clamped to the i16 command field).
fn glam_zero() -> glam::Vec3 {
    glam::Vec3::ZERO
}

fn mouse_to_torso(dx: f32, sens: f32) -> i16 {
    (dx * sens).clamp(-30_000.0, 30_000.0) as i16
}

/// Seconds the garage plates take to roll up into the mech (and back).
const GARAGE_ROLL_SECONDS: f32 = 1.6;
/// Seconds a sticky note from Frank stays up (it fades over the last 1.5 s).
const FRANK_NOTE_SECONDS: f32 = 9.0;

/// Headless sim benchmark: no window, no GPU. Prints one ROOM_SUMMARY line.
/// `wave`: the one-player scenario that goes through the director (zones on, wave 10 started): enemies, rules, loot, capture rings. The plain bench
/// never starts a wave, so it cannot see their cost.
/// A boss wave comes every this many waves (the user, 2026-12-15: every five; it was ten).
const BOSS_EVERY: u32 = 5;

/// The GPU side of one bot in the world: its mesh (rebuilt when cubes are destroyed) and the destroyed cells so far.
struct BotView {
    kind: u16,
    revision: u32,
    dead: HashSet<[i32; 3]>,
    gpu: Option<GpuBot>,
    dirty: bool,
}

/// Enemy AI settings by stock build: how close it wants to fight, how much it strafes, how well it aims.
fn role_shape(role: &str) -> &'static str {
    match role.to_ascii_lowercase().as_str() {
        "gunner" | "brute" => "hulk",
        "pyro" => "pyro",
        "assassin" | "skirmisher" => "skirmisher",
        "ranger" | "sniper" => "knight",
        "scout" => "grunt",
        "warden" | "support" => "brawler",
        "jammer" => "titan",
        _ => "standard",
    }
}

fn ai_for(name: &str) -> pixbots_sim::AiParams {
    // a role's fighting numbers come from `config/tables/enemy_roles.json` (the warden's are the default for any other name)
    let r = pixbots_build::tables::role(name).or_else(|| pixbots_build::tables::role("warden"));
    let wariness = match name.to_ascii_lowercase().as_str() {
        "scout" | "assassin" | "ranger" => 0.85,
        "gunner" | "pyro" | "brute" => 0.25,
        _ => 0.5,
    };
    match r {
        Some(r) => pixbots_sim::AiParams {
            preferred_range: r.ai.preferred_range,
            strafe: r.ai.strafe,
            aim_noise: r.ai.aim_noise,
            burst_on: r.ai.burst_on,
            burst_off: r.ai.burst_off,
            lead: 0.0,
            chase_below: 0.0,
            mirror: 0.0,
            focus: 0.0,
            irregular: false,
            wariness,
        },
        None => pixbots_sim::AiParams {
            preferred_range: 150.0,
            strafe: 0.5,
            aim_noise: 0.03,
            burst_on: 40,
            burst_off: 50,
            lead: 0.0,
            chase_below: 0.0,
            mirror: 0.0,
            focus: 0.0,
            irregular: false,
            wariness,
        },
    }
}

/// Whether a cloaked enemy is out of sight of the player (beyond the distance enemies and drones notice a cloak at): it is not drawn.
fn hidden_by_cloak(m: &pixbots_sim::world::MechState, me: Option<&pixbots_sim::world::MechState>) -> bool {
    let Some(me) = me else { return false };
    m.stealth > 0.0 && m.team != me.team && (m.pos[0] - me.pos[0]).hypot(m.pos[2] - me.pos[2]) > pixbots_sim::ai::CLOAK_DETECT
}

/// Every character sheet under `config/characters/<id>/sheet.json` (P3.11), by id: a sheet that does not parse is said out loud and skipped.
fn load_sheets() -> Vec<(String, pixbots_build::character::Sheet)> {
    let mut out = Vec::new();
    for dir in pixbots_build::modfs::list("config/characters").into_iter().filter(|d| d.is_dir()) {
        let id = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let f = pixbots_build::modfs::resolve(&format!("config/characters/{id}/sheet.json"));
        if !f.exists() {
            continue;
        }
        match std::fs::read_to_string(&f).map_err(|e| e.to_string()).and_then(|t| pixbots_build::character::Sheet::parse(&t)) {
            Ok(s) => out.push((id, s)),
            Err(e) => eprintln!("[sheet] {}: {e}", f.display()),
        }
    }
    out
}

/// Every character clip under `config/characters/<actor>/clips/*.json` (P3.11): a clip that does not parse is said out loud and skipped.
/// The marker file (in the data folder) that says Frank's garage welcome has played.
const FRANK_WELCOME_FILE: &str = "frank_welcome_seen.txt";

fn load_clips() -> Vec<(String, pixbots_build::motion::Clip)> {
    let mut out = Vec::new();
    for dir in pixbots_build::modfs::list("config/characters").into_iter().filter(|d| d.is_dir()) {
        let actor = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        for f in pixbots_build::modfs::list(&format!("config/characters/{actor}/clips")).into_iter().filter(|f| f.extension().is_some_and(|e| e == "json")) {
            match std::fs::read_to_string(&f).map_err(|e| e.to_string()).and_then(|t| pixbots_build::motion::Clip::parse(&t)) {
                Ok(c) => out.push((actor.clone(), c)),
                Err(e) => eprintln!("[clip] {}: {e}", f.display()),
            }
        }
    }
    out
}

/// A chassis dressed in the named body kit, if any.
/// What a bot with neither a maker's kit nor any paint wears: deep blue over steel with an amber trim, so it never stands on the table plain grey.
const HOUSE_LIVERY: pixbots_build::Palette = pixbots_build::Palette { primary: [0.20, 0.36, 0.66], secondary: [0.50, 0.54, 0.61], accent: [0.95, 0.66, 0.18] };

fn kitted(c: pixbots_build::Chassis, kit: &pixbots_build::kit::KitSet) -> pixbots_build::Chassis {
    c.with_kits(*kit)
}

/// The kit an enemy of `role` wears: the `--enemy-kit` if one was given, else (in a real run) the role's own, else none.
fn enemy_kit_for(arg: Option<&str>, real_run: bool, role: &str) -> pixbots_build::kit::KitSet {
    match arg {
        Some(a) => pixbots_build::kit::KitSet::parse(a),
        None if real_run => enemies::role_kit(role),
        None => pixbots_build::kit::KitSet::default(),
    }
}

/// A plan with no War Room behind it: one bot a squad, a role each in turn, spread evenly round the player.
/// The enemy radio for a squad on a proven genome: where it comes from and how far back it stays, in the enemy's words.
fn evolved_line(g: &pixbots_director::Genome) -> String {
    let from = match g.approach() {
        "FROM BEHIND YOU" => "Go in behind it. It never checks its back.",
        "ON YOUR LEFT" => "Swing to its left. It turns slow that way.",
        "ON YOUR RIGHT" => "Take its right side. It never covers it.",
        _ => "Straight at it. It folds when you don't blink.",
    };
    let range = match g.distance() {
        "HANGING BACK" => " Stay out of its reach.",
        "UP CLOSE" => " Get in its face.",
        _ => "",
    };
    format!("{from}{range}")
}

fn fallback_plan(wave: u32, bots: usize, kinds: usize) -> pixbots_director::WavePlan {
    let squads = (0..bots)
        .map(|i| pixbots_director::SquadPlan {
            template: (i % kinds.max(1)) as u16,
            count: 1,
            tactic: pixbots_director::Tactic::Swarm,
            bearing: i as f32 * std::f32::consts::TAU / bots.max(1) as f32,
            spread: 14.0,
            per_bot: Vec::new(),
            ..Default::default()
        })
        .collect();
    pixbots_director::WavePlan { wave, squads, boss: None }
}

struct GlState {
    /// None with `--headless-gl` (no window: the frame goes only to the screenshot framebuffer).
    window: Option<Window>,
    surface: Option<Surface<WindowSurface>>,
    ctx: PossiblyCurrentContext,
    gl: glow::Context,
    renderer: String,
    scene: Renderer,
    size: (u32, u32),
}

struct App {
    args: Args,
    gl: Option<GlState>,
    bindings: Bindings,
    /// The pause menu, when it is open (the sim stands still meanwhile).
    menu: Option<menu::Menu>,
    /// Master, music and effects volume (0 to 1), kept in `<data>/volumes.txt` (the settings page).
    volumes: [f32; 3],
    /// The feel switches (hit marker, kill confirm sound), kept in `<data>/feel.txt`.
    feel: [bool; menu::FEEL],
    /// The hit marker's seconds left and whether it is for a kill.
    hit_t: f32,
    hit_kill: bool,
    /// "DAILY 2026-11-23" or "SEED n" for a seeded run, shown on the HUD.
    run_label: Option<String>,
    held: HeldActions,
    mouse_dx: f32,
    mouse_dy: f32,
    sens: f32,
    cam: CamMode,
    zoom_held: bool,
    zoom: f32,
    hud_on: bool,
    hud_theme: HudTheme,
    cruise: bool,
    effects: Effects,
    topple_done: bool,
    /// The player's installed optics (zoom lens magnification); the demo build has the 1.5x tier.
    optics: pixbots3d_core::OpticsTier,
    views: Vec<BotView>,
    /// The enemies: their designs, the base templates (one per role) and this wave's graded variants (see `enemies.rs`).
    roster: enemies::Roster,
    game_enabled: bool,
    /// The player wants the mouse captured (F2 toggles); `captured` is whether it is grabbed right now (released while unfocused).
    want_capture: bool,
    mouse_px: [f32; 2],
    captured: bool,
    /// When the mouse was last captured: a focus loss straight after a grab is the grab's own echo on some window managers, not the player leaving.
    captured_at: Option<Instant>,
    burst_frame: u32,
    burst_done: u32,
    /// Game time (s) the next `--burst-every` frame is due.
    burst_next: Option<f32>,
    /// Said once: the shot was taken late because game time stood still.
    shot_late: std::cell::Cell<bool>,
    /// The scenario being played, the picture it wants this frame, and whether it has finished.
    scenario: Option<scenario::Run>,
    scenario_shot: Option<(String, bool)>,
    scenario_finished: bool,
    pending_pitch: i16,
    cursor_mode: bool,
    /// Free cursor offset from the screen centre, in pixels (the reticle is locked to this).
    cursor: [f32; 2],
    torso_lock: bool,
    freecam: bool,
    cam_yaw: f32,
    cam_pitch: f32,
    cam_dist: f32,
    /// The outside cameras' zoom, and the ticks an alpha strike from a middle-button tap still fires.
    drive_zoom: drivezoom::DriveZoom,
    tap_alpha: u8,
    /// The phase last seen by the one-time control tips.
    tip_phase: Option<pixbots_sim::Phase>,
    rts_pan: [f32; 2],
    rts_zoom: f32,
    rts_selected: Vec<usize>,
    /// Selected squad bots (indices into the world's mechs).
    rts_squad_sel: Vec<usize>,
    /// The control groups, Ctrl+1..9: vehicle ids and squad bots. `rts_tap` is the last number pressed and when, for the double tap.
    rts_groups: [(Vec<u32>, Vec<usize>); 9],
    rts_tap: (usize, f32),
    /// A was pressed: the next left click is an attack-move.
    rts_attack: bool,
    /// P was pressed: the next left click sets a patrol route.
    rts_patrol: bool,
    ctrl_down: bool,
    shift_down: bool,
    /// The pointer is over the window (the screen's edges scroll the commander's view only then).
    cursor_inside: bool,
    /// Where the left button went down on the battlefield (window pixels): a drag from here boxes units.
    rts_press: Option<[f32; 2]>,
    /// The last order's spot on the table, and when (`clock`).
    rts_mark: Option<([f32; 2], f32)>,
    rts_pan_keys: [bool; 4],
    carrier_cfg: pixbots_build::vehicle_bay::CarrierConfig,
    carrier_setup_open: bool,
    carrier_hover_slot: Option<usize>,
    carrier_selected_slot: usize,
    carrier_dropdown_slot: Option<usize>,
    carrier_editing_slot: Option<usize>,
    /// The bot's own garage session, put aside while a vehicle's grid is open.
    carrier_stash: Option<garage::Session>,
    carrier_exhibition_active: bool,
    carrier_exhibition_done: bool,
    build: Option<pixbots_build::Build>,
    garage: bool,
    orbit: f32,
    mode: pixbots_build::MeshMode,
    mode_dirty: bool,
    /// Intact enemy meshes by (kind, mesh mode): every enemy of a kind shares one build, so a wave spawning twelve of them does not mesh twelve times.
    mesh_cache: std::collections::HashMap<(u16, u8), Vec<pixbots_build::PartMesh>>,
    /// The body kit worn by the player's bot: `--kit`, else what the garage picker (K) saved last time.
    kit_pick: pixbots_build::kit::KitSet,
    /// Game feel (feel.rs): hit flashes, camera shake, hit-stop, scorches, damage numbers, the hurt overlay.
    juice: feel::Feel,
    /// Enemy chatter: the squads say what the War Room has them doing (chatter.rs).
    chatter: chatter::Chatter,
    /// The menus' motion (menu.rs `MenuAnim`).
    menu_anim: menu::MenuAnim,
    /// Lessons already announced this run (each says so once).
    lessons_told: std::collections::HashSet<&'static str>,
    /// The arch-enemy (`arch-enemy.rs`): the bot that took a life and is coming back; who last hurt the player, and the lives last frame.
    arch_enemy: Option<archenemy::ArchEnemy>,
    /// The gamepad, and the actions it held last frame (released when it lets go).
    pad: gamepad::Pad,
    pad_held: Vec<Action>,
    arch_hurt: Option<usize>,
    arch_lives: u32,
    /// Money, paint pots and the paint scheme (`<data>/paint.txt`).
    paint: pixbots_build::paint::Shop,
    show_stats: bool,
    // sim + transport (single-player = local host)
    server: LocalServer,
    client: LocalClient,
    world: World,
    cmd_buf: Vec<PlayerCommand>,
    seq: u32,
    acc: f64,
    last: Instant,
    started: Instant,
    stats: FrameStats,
    last_snap: Option<pixbots_sim::Snapshot>,
    /// Weapon chosen with the number keys, sent with the next command (0 = none pending).
    weapon_req: u8,
    /// Garage roll: 0 = the folded mech, 1 = flat hex plates on the table. Eases toward 1 while the garage is open and 0 when it closes.
    garage_u: f32,
    /// The cutscene being played, and a click (Space, Enter, mouse) waiting to advance it.
    cutscene: Option<pixbots_build::cutscene::Player>,
    cutscene_click: bool,
    /// The player's roll (cells with plate info), for picking the plate under the garage crosshair, and the current pick.
    player_roll: Option<pixbots_build::RollMesh>,
    roll_pick: Option<usize>,
    /// The garage cursor (pixels from the screen centre): the mouse moves it once the plates lie flat; A and D orbit the view then.
    garage_cursor: [f32; 2],
    /// The flat garage screen is the garage view (the default); the ` key swaps it for the plates in the world.
    flat2d: bool,
    /// The flat screen's last layout: what the cursor is over, and what a click does.
    flat_layout: Option<flat::Layout>,
    /// The settings popup of a tile on the flat screen, and a drag in progress (a haul row or a tile).
    flat_popup: Option<garage::Target>,
    /// The tile popup's element picker is open.
    flat_element_pick: bool,
    /// Which drop-up of the garage's action bar is open.
    flat_drawer: Option<u8>,
    /// The Synergy Codex overlay is open on the flat garage screen.
    flat_codex: bool,
    /// The page of the Field Manual showing while `flat_codex` is on.
    flat_manual_page: usize,
    /// Frank's first-garage welcome is playing, and the Field Manual opens when it ends.
    manual_after_welcome: bool,
    /// The parts browser is open over the flat garage, with the library it lists (read from disk when it opens).
    flat_parts: Option<Vec<PartChoice>>,
    /// The fire groups panel is open over the flat garage.
    flat_groups: bool,
    /// The weapons screen is open over the flat garage, on this tab (0 all weapons, 1 to 6 a fire group).
    flat_weapons: Option<u8>,
    /// The aim dial over the weapons screen, and what it acts on.
    weapons_dial: Option<flat::DialTarget>,
    /// The shop items bought (kept in `<data>/shop.txt`): refitting one is free.
    owned_shop: std::collections::HashSet<String>,
    /// The title and first-bot pick (None once a game is under way, or when a switch skips it).
    newgame: Option<newgame::NewGame>,
    /// Photo mode (F9, photo.rs): the game stands still and a camera orbits the bot.
    photo: Option<photo::Photo>,
    /// The AI flies the player's bot (the `autopilot` scenario step, for footage).
    autopilot: bool,
    /// Seconds of frames drawn (each frame's dt summed: with `--fixed-fps` it is footage time, not the wall clock).
    clock: f32,
    flat_drag: Option<FlatDrag>,
    /// Frames left of a pressed Start button (it stands in for Enter).
    confirm_pulse: std::cell::Cell<u8>,
    /// Frank's tip engine, the note on screen (text, seconds since it appeared, topic), the last sim phase and weapon, and a run clock.
    frank: Option<pixbots_build::frank::Frank>,
    frank_note: Option<(String, f32, Option<String>)>,
    frank_phase: Option<pixbots_sim::Phase>,
    /// What Frank says about the phase that just began (taken when he speaks).
    frank_phase_tag: Option<&'static str>,
    story: Option<(pixbots_build::story::StoryData, pixbots_build::story::StoryState)>,
    /// The wave the world looks like (window sky, shutters): the last cleared wave, or --story-at.
    story_wave: u32,
    /// The wave whose breather has already been given its story beat (continuous waves have no Enter-from-the-garage to hang it on).
    story_gate_wave: u32,
    /// The wave whose break has already had its story beat: a backlog comes out one a wave, and the next press of Start starts it.
    story_told: Option<u32>,
    /// The tournament in progress (after every 25th wave), the last wave one was started for, the last tournament's result (ids, best first) and the run's seed.
    tournament: Option<tournament::Run>,
    tournament_wave_done: u32,
    /// `--championship`: the opening wave has been cleared for the test.
    tournament_cleared: bool,
    /// The next stock band's roster being routed on another thread during the wave before it is needed (the routing is a second or two): (the band, the job).
    roster_job: Option<(u32, std::thread::JoinHandle<enemies::Roster>)>,
    tournament_auto_at: f32,
    tournament_match_at: f32,
    last_result: Vec<String>,
    run_seed: u64,
    /// Wave sizes follow the game's curve.
    wave_curve: bool,
    /// How full each maker's bay of shop shelves is (`pixbots_build::stock`), and the wave the shelves are drawn at.
    stock: pixbots_build::stock::Stock,
    ticker_wave: u32,
    /// Frank's garage welcome has played on this save (`FRANK_WELCOME_FILE` in the data folder).
    frank_welcomed: bool,
    /// The tournament and the table the ad boards were last written for.
    ticker_tournament: Option<u32>,
    ticker_table: Option<pixbots_sim::recipes::Family>,
    cat_shown: bool,
    cat_seen: bool,
    frank_toppled: bool,
    frank_nuke_seen: bool,
    /// The how-to-cloak tip was shown this session (the user didn't know how to use the cloak, 2026-11-27).
    cloak_tip_seen: bool,
    run_time: f32,
    /// Loot: recent pickup toasts (text, rarity, age), the debug grant panel (open, selected tile type, rarity) and queued grants.
    toasts: Vec<(String, u8, f32)>,
    /// The draft on offer (the wave it came from, its three tiles) and the run's draft salt (the daily run shares one).
    draft_offer: Option<(u32, [pixbots_sim::LootTile; 3])>,
    draft_salt: u64,
    /// Training (training.rs): the course, what is done, the lesson in play (`--lesson`), and where the lesson's counts started.
    course: training::Course,
    train_progress: training::Progress,
    lesson: Option<training::Run>,
    lesson_base: Option<LessonBase>,
    story_training: bool,
    controls_card_hidden: bool,
    controls_used: [bool; 4],
    drafted: bool,
    /// The DIY builder while it is open (builder.rs).
    builder: Option<builder::Builder>,
    /// Saved 3D sculpted kit attachments per body slot.
    sculpts: pixbots_build::sculpt::SculptSet,
    /// The 3D Kit Sculpting studio while it is open (sculpt.rs).
    sculptor: Option<sculpt::Sculptor>,
    sculpt_dragging: bool,
    sculpt_orbiting: bool,
    /// Dedicated 3D Paint Shop workbench view.
    paint_shop_open: bool,
    /// A LAN session (lan.rs): joining, waiting for a match, or in one; and the view kind of each bot of the match.
    lan: Option<lan::Lan>,
    /// A game-mode match against CPU bots (modes.rs), in a world of its own like a LAN match.
    game_mode: Option<modes::ModePlay>,
    lan_kinds: Vec<u16>,
    /// Each other LAN player's look, by their view kind: (kit, paint).
    lan_looks: HashMap<u16, (pixbots_build::kit::KitSet, Option<pixbots_build::Palette>)>,
    lan_tried: bool,
    /// The LAN server this game hosts (`--host`).
    lan_server: Option<pixbots_net::server::Handle>,
    /// The highest DIY kit announced this session (0: none yet).
    diy_announced: u8,
    /// The wave a tournament's displacement refusal was last said on (said once).
    displacement_told: u32,
    /// The player's own bot while they play a tournament on the spares (given back when it ends), and the copies of its tiles put in
    /// the haul for building the spares out (taken back out when it ends).
    spares_backup: Option<pixbots_build::Build>,
    spares_copies: Vec<pixbots_sim::LootTile>,
    /// Seconds fire has been held with no shot of ours going out (the guns-silent log).
    silent_for: f32,
    silent_told: bool,
    /// Seconds the garage has shown an unfed gun, and whether the hint for it has been given (once a run).
    stuck_for: f32,
    stuck_told: bool,
    /// Shop keys pressed since the last command (game modes).
    shop_keys: u32,
    debug_open: bool,
    debug_sel: (usize, u8),
    /// The maker and the slot the debug panel's part grant will use (None = any, picked from the seed).
    debug_part: (Option<usize>, Option<usize>),
    debug_grants: Vec<pixbots_sim::LootDrop>,
    /// The garage editor session (None unless --editor), the script still to run, and the screen position of the haul wheel.
    session: Option<garage::Session>,
    /// The routing puzzle being played (`--puzzle`) and whether it has been solved.
    puzzle: Option<(pixbots_build::puzzle::Puzzle, usize, bool)>,
    /// The War Room (None unless --learn) and whether the next wave already has its plan.
    warroom: Option<warroom::WarRoom>,
    /// The local session log (None for screenshots, benches and timed runs: they are not play).
    telemetry: Option<telemetry::Tracker>,
    /// Sound (Major Tom's meows, hisses and yowls) and the subtitle that goes with each: (text, seconds since it started).
    audio: audio::Audio,
    /// What the sound has heard so far: which bots were already dead, and whether the charge meter was full.
    snd_dead: Vec<bool>,
    /// The phase last frame, for the wave start and wave cleared stings.
    snd_phase: Option<pixbots_sim::Phase>,
    /// The boss move being told last frame (a toast and a sound when a new tell begins).
    boss_told: Option<u8>,
    /// An enemy jammer was fouling the aim last frame (a toast when it starts).
    jam_told: bool,
    /// The parts that were venting last frame (a toast when one starts).
    vent_told: u8,
    subtitle: Option<(String, f32)>,
    plan_armed: bool,
    /// The enemy stock band the current enemy templates were built for (`enemygen::band_of`).
    enemy_band: u32,
    script: Vec<garage::Step>,
    shot_fbo: Option<glow::Framebuffer>,
    shot_fbo_size: (u32, u32),
    last_title: Instant,
    done: bool,
}

/// The slots the debug panel can grant, in the loot numbering (the backpack is 7).
const DEBUG_SLOTS: [u8; 7] = [0, 1, 2, 3, 4, 5, 7];

/// Step through "any", then 0..n, round again.
fn step_choice(cur: Option<usize>, n: usize, forward: bool) -> Option<usize> {
    match (cur, forward) {
        (None, true) => Some(0),
        (None, false) => Some(n - 1),
        (Some(i), true) => {
            if i + 1 >= n {
                None
            } else {
                Some(i + 1)
            }
        }
        (Some(0), false) => None,
        (Some(i), false) => Some(i - 1),
    }
}

/// The component the debug panel grants: a chosen maker and slot, or whichever the seed gives. (Slots use the loot numbering: 0 torso, 1 and 2 arms, 3 and 4 legs, 5 head.)
/// Two parts are the same component (the one worn and a library entry) when their name and hex pattern match; their tiles may differ.
fn same_part(a: &pixbots_build::model::Part, b: &pixbots_build::model::Part) -> bool {
    a.slot == b.slot && a.name == b.name && a.hexes == b.hexes
}

fn debug_component(seed: u32, rarity: u8, pick: (Option<usize>, Option<usize>)) -> pixbots_sim::ComponentDrop {
    let slot = pick.1.map_or([1, 2, 3, 4, 5, 0][(seed >> 8) as usize % 6], |s| DEBUG_SLOTS[s % DEBUG_SLOTS.len()]);
    let seed = pick.0.map_or(seed, |m| (seed & !0x0007_0000) | ((m as u32) << 16));
    pixbots_sim::ComponentDrop { slot, rarity, seed, prefix: "Debug", kit: 0 }
}

/// One row of the parts browser: a part, its line, and the found component it was generated from (None for a saved or stock part).
#[derive(Clone, Debug)]
struct PartChoice {
    part: pixbots_build::model::Part,
    label: String,
    found: Option<pixbots_sim::ComponentDrop>,
    /// A shop item: what it is, what it costs in prize money, every part it fits (an arm pack fits both arms), and whether it is already yours.
    shop: Option<ShopBuy>,
}

#[derive(Clone, Debug)]
struct ShopBuy {
    id: &'static str,
    cost: u32,
    parts: Vec<pixbots_build::model::Part>,
    owned: bool,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.gl.is_some() {
            return;
        }
        match self.create_gl(el) {
            Ok(g) => {
                self.gl = Some(g);
                self.started = Instant::now();
                self.last = Instant::now();
                if self.args.shot.is_none() && self.args.seconds.is_none() && self.want_capture {
                    self.set_capture(true);
                }
                if self.args.shot.is_none() && self.args.seconds.is_none() {
                    // start fullscreen if that was the last choice (F11), or with --fullscreen
                    let remembered = warroom::data_dir().and_then(|d| std::fs::read_to_string(d.join("fullscreen.txt")).ok()).is_some_and(|t| t.trim() == "1");
                    if remembered || std::env::args().any(|a| a == "--fullscreen") {
                        if let Some(win) = self.gl.as_ref().and_then(|g| g.window.as_ref()) {
                            win.set_fullscreen(Some(winit::window::Fullscreen::Borderless(None)));
                            self.captured_at = Some(Instant::now());
                        }
                    }
                }
            }
            Err(e) => {
                eprintln!("fatal: {e}");
                el.exit();
            }
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => self.finish(el),
            WindowEvent::Resized(size) => {
                if let (Some(g), Some(w), Some(h)) = (self.gl.as_mut(), NonZeroU32::new(size.width), NonZeroU32::new(size.height)) {
                    g.size = (size.width, size.height);
                    if let Some(surface) = &g.surface {
                        surface.resize(&g.ctx, w, h);
                    }
                    unsafe { g.gl.viewport(0, 0, size.width as i32, size.height as i32) };
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    // F11 (or Alt+Enter style keyboards' F11): fullscreen on and off, anywhere, remembered for the next launch
                    if code == winit::keyboard::KeyCode::F11 {
                        if event.state == ElementState::Pressed && !event.repeat {
                            self.toggle_fullscreen();
                        }
                        return;
                    }
                    // the DIY builder, Kit Sculpting studio, and Paint Shop own the keyboard while open
                    if self.builder.is_some() {
                        if event.state == ElementState::Pressed {
                            self.builder_key(code);
                        }
                        return;
                    }
                    if self.sculptor.is_some() {
                        if event.state == ElementState::Pressed {
                            self.sculptor_key(code);
                        }
                        return;
                    }
                    if self.paint_shop_open {
                        if event.state == ElementState::Pressed && !event.repeat {
                            self.paint_shop_key(code);
                        }
                        return;
                    }
                    if self.newgame_open() && self.menu.is_none() {
                        if event.state == ElementState::Pressed && !event.repeat {
                            let o = self.newgame.as_mut().map(|n| n.key(code)).unwrap_or(newgame::Outcome::Nothing);
                            self.newgame_outcome(el, o);
                        }
                        return; // the title and the pick own the keyboard while they are open
                    }
                    if self.photo.is_some() && self.menu.is_none() {
                        if event.state == ElementState::Pressed && !event.repeat {
                            if self.photo.as_mut().map(|p| p.key(code)) == Some(photo::Key::Exit) {
                                self.leave_photo();
                            }
                        }
                        return; // photo mode owns the keyboard
                    }
                    if self.menu.is_some() {
                        if event.state == ElementState::Pressed {
                            let outcome = self.menu.as_mut().map(|m| m.key(code, &mut self.bindings, &mut self.sens)).unwrap_or(menu::Outcome::Nothing);
                            self.handle_menu_outcome(outcome, el);
                        }
                        return; // the menu owns the keyboard while it is open
                    }
                    if event.state == ElementState::Pressed
                        && !event.repeat
                        && code == winit::keyboard::KeyCode::KeyV
                        && self.warroom.is_some()
                        && self.garage_u >= 0.98
                        && self.in_garage()
                        && self.cutscene.is_none()
                        && !self.warroom_open()
                    {
                        if let Some(w) = self.warroom.as_mut() {
                            w.open = true;
                        }
                        return;
                    }
                    if event.state == ElementState::Pressed && self.warroom_open() {
                        let names = self.enemy_names();
                        let ours = self.warroom.as_mut().is_some_and(|w| w.key(code, &names));
                        if ours {
                            return;
                        }
                    }
                    if event.state == ElementState::Pressed && self.editing() && self.session.as_ref().is_some_and(|s| s.typing) {
                        // the haul search box has the keyboard: letters and digits go in, Backspace takes one out, Enter or Esc leaves it
                        if let Some(s) = self.session.as_mut() {
                            match code {
                                winit::keyboard::KeyCode::Escape | winit::keyboard::KeyCode::Enter => s.typing = false,
                                winit::keyboard::KeyCode::Backspace => {
                                    let mut t = s.search.clone();
                                    t.pop();
                                    s.set_search(t);
                                }
                                _ => {
                                    if let Some(txt) = event.text.as_ref() {
                                        let add: String = txt.chars().filter(|c| c.is_alphanumeric() || *c == ' ').collect();
                                        if !add.is_empty() && s.search.len() < 24 {
                                            let t = format!("{}{}", s.search, add);
                                            s.set_search(t);
                                        }
                                    }
                                }
                            }
                        }
                        return;
                    }
                    if event.state == ElementState::Pressed
                        && !event.repeat
                        && code == winit::keyboard::KeyCode::Escape
                        && self.editing()
                        && (self.flat_codex
                            || self.flat_parts.is_some()
                            || self.flat_groups
                            || self.flat_weapons.is_some()
                            || self.flat_popup.is_some()
                            || self.flat_drawer.is_some())
                    {
                        self.flat_codex = false;
                        self.flat_manual_page = 0;
                        self.flat_parts = None;
                        self.flat_groups = false;
                        self.flat_weapons = None;
                        self.flat_drawer = None;
                        self.flat_popup = None;
                        self.flat_element_pick = false;
                        self.flat_layout = None;
                        return;
                    }
                    if self.carrier_editing_slot.is_some()
                        && event.state == ElementState::Pressed
                        && !event.repeat
                        && matches!(code, winit::keyboard::KeyCode::KeyB | winit::keyboard::KeyCode::Escape)
                    {
                        self.close_garage();
                        return;
                    }
                    if event.state == ElementState::Pressed && self.editing() {
                        if let Some(ga) = garage::key_action(code) {
                            if !event.repeat {
                                self.garage_do(ga);
                            }
                            return; // the garage layer owns this key while the plates are flat
                        }
                    }
                    if event.state == ElementState::Pressed && !event.repeat {
                        if let Some(l) = self.lan.as_mut() {
                            if l.vote_pending.is_some() {
                                match code {
                                    winit::keyboard::KeyCode::KeyY => {
                                        l.vote(true);
                                        self.toasts.push(("LAN: VOTED YES TO CONTINUE".to_string(), 2, 0.0));
                                        return;
                                    }
                                    winit::keyboard::KeyCode::KeyN => {
                                        l.vote(false);
                                        self.toasts.push(("LAN: VOTED NO (LEAVING AFTER WAVE)".to_string(), 2, 0.0));
                                        return;
                                    }
                                    _ => {}
                                }
                            } else if !l.playing()
                                && l.settings.as_ref().is_some_and(|s| s.game_type == pixbots_net::msg::GameType::Teams)
                                && code == winit::keyboard::KeyCode::KeyT
                            {
                                let next = 1 - l.team;
                                l.set_team(next);
                                self.toasts.push((format!("LAN: SWITCHED TO TEAM {}", if next == 0 { "A" } else { "B" }), 2, 0.0));
                                return;
                            }
                        }
                    }
                    if self.args.carrier_mode {
                        let down = event.state == ElementState::Pressed;
                        if event.state == ElementState::Pressed
                            && !event.repeat
                            && code == winit::keyboard::KeyCode::Escape
                            && self.editing()
                            && (self.flat_codex
                                || self.flat_parts.is_some()
                                || self.flat_groups
                                || self.flat_weapons.is_some()
                                || self.flat_popup.is_some()
                                || self.flat_drawer.is_some())
                        {
                            self.flat_codex = false;
                            self.flat_manual_page = 0;
                            self.flat_parts = None;
                            self.flat_groups = false;
                            self.flat_weapons = None;
                            self.flat_drawer = None;
                            self.flat_popup = None;
                            self.flat_element_pick = false;
                            self.flat_layout = None;
                            return;
                        }
                        if self.carrier_editing_slot.is_some() && code == winit::keyboard::KeyCode::KeyB && down && !event.repeat {
                            self.close_garage();
                            return;
                        }
                        if self.carrier_setup_open && self.carrier_editing_slot.is_none() && down && !event.repeat {
                            match code {
                                winit::keyboard::KeyCode::Enter => {
                                    self.apply_carrier_setup();
                                    return;
                                }
                                winit::keyboard::KeyCode::KeyB => {
                                    let slot = self.carrier_hover_slot.unwrap_or(self.carrier_selected_slot).clamp(1, 4);
                                    self.open_carrier_grid(slot);
                                    return;
                                }
                                winit::keyboard::KeyCode::ArrowLeft => {
                                    self.carrier_selected_slot = (self.carrier_selected_slot + 4) % 5;
                                    return;
                                }
                                winit::keyboard::KeyCode::ArrowRight => {
                                    self.carrier_selected_slot = (self.carrier_selected_slot + 1) % 5;
                                    return;
                                }
                                _ => {}
                            }
                            return;
                        }
                        if down && !event.repeat && self.carrier_command(code) {
                            return;
                        }
                        if code == winit::keyboard::KeyCode::Tab && down && !event.repeat {
                            if let Some(cur) = self.world.rts_pilot() {
                                let mut units: Vec<(pixbots_sim::RtsPilot, &'static str)> = self
                                    .world
                                    .vehicles()
                                    .iter()
                                    .filter(|v| v.team == 0 && v.alive)
                                    .map(|v| {
                                        let name = match v.kind {
                                            pixbots_sim::vehicle::VehicleKind::Helicopter => "HELICOPTER",
                                            pixbots_sim::vehicle::VehicleKind::Bomber => "FIGHTER-BOMBER",
                                            pixbots_sim::vehicle::VehicleKind::Frigate => "CAPTURE FRIGATE",
                                            pixbots_sim::vehicle::VehicleKind::Tank => "TANK",
                                            pixbots_sim::vehicle::VehicleKind::Carrier => "CARRIER",
                                            pixbots_sim::vehicle::VehicleKind::Destroyer => "DESTROYER",
                                            pixbots_sim::vehicle::VehicleKind::Cruiser => "CRUISER",
                                            pixbots_sim::vehicle::VehicleKind::Battleship => "BATTLESHIP",
                                        };
                                        (pixbots_sim::RtsPilot::Vehicle(v.id), name)
                                    })
                                    .collect();
                                for (i, m) in self.world.mechs().iter().enumerate().skip(1) {
                                    if m.team == 0 && !m.dead {
                                        units.push((pixbots_sim::RtsPilot::Mech(i), "SQUAD BOT"));
                                    }
                                }
                                if !units.is_empty() {
                                    let pos = units.iter().position(|(u, _)| *u == cur).map_or(0, |p| (p + 1) % units.len());
                                    let (next, label) = units[pos];
                                    self.world.pilot_unit(Some(next));
                                    self.toasts.push((format!("PILOTING {label} (TAB NEXT, V EXIT)"), 2, 0.0));
                                }
                            } else {
                                let friendly: Vec<usize> =
                                    self.world.vehicles().iter().enumerate().filter(|(_, v)| v.team == 0 && v.alive).map(|(i, _)| i).collect();
                                if !friendly.is_empty() {
                                    let cur = self.rts_selected.first().copied();
                                    let next = cur
                                        .and_then(|c| friendly.iter().position(|&i| i == c).map(|p| friendly[(p + 1) % friendly.len()]))
                                        .unwrap_or(friendly[0]);
                                    self.rts_selected = vec![next];
                                    self.toasts.push(("CARRIER: SELECTED NEXT UNIT (V TO PILOT)".to_string(), 2, 0.0));
                                }
                            }
                            return;
                        }
                        if self.carrier_command_cursor() {
                            if down && !event.repeat && code == winit::keyboard::KeyCode::KeyX && self.carrier_editing_slot.is_none() {
                                self.world.clear_orders(&self.rts_selected);
                                self.world.clear_squad_orders(&self.rts_squad_sel);
                                return;
                            }
                            if down && !event.repeat && self.carrier_editing_slot.is_none() && self.carrier_order_key(code) {
                                return;
                            }
                        } else if self.is_piloting_carrier() && down && !event.repeat {
                            // Control groups (1-9 / Ctrl+1-9) still work while at the Carrier's helm.
                            use winit::keyboard::KeyCode as K;
                            if matches!(code, K::Digit1 | K::Digit2 | K::Digit3 | K::Digit4 | K::Digit5 | K::Digit6 | K::Digit7 | K::Digit8 | K::Digit9) {
                                if self.carrier_order_key(code) {
                                    return;
                                }
                            }
                        }
                        if self.world.rts_pilot().is_none() {
                            if down
                                && !event.repeat
                                && code == winit::keyboard::KeyCode::Enter
                                && !self.carrier_exhibition_active
                                && self.last_snap.as_ref().is_some_and(|s| s.game.match_won.is_some())
                            {
                                self.relaunch("--carrier-duel", el);
                                return;
                            }
                            match code {
                                winit::keyboard::KeyCode::ArrowUp => {
                                    self.rts_pan_keys[0] = down;
                                    return;
                                }
                                winit::keyboard::KeyCode::ArrowDown => {
                                    self.rts_pan_keys[1] = down;
                                    return;
                                }
                                winit::keyboard::KeyCode::ArrowLeft => {
                                    self.rts_pan_keys[2] = down;
                                    return;
                                }
                                winit::keyboard::KeyCode::ArrowRight => {
                                    self.rts_pan_keys[3] = down;
                                    return;
                                }
                                _ => {}
                            }
                        }
                    }
                    if event.state == ElementState::Pressed
                        && !event.repeat
                        && code == winit::keyboard::KeyCode::KeyI
                        && self.story_training
                        && self.lesson.is_some()
                        && !self.in_garage()
                    {
                        self.story_training = false;
                        self.lesson = None;
                        self.lesson_base = None;
                        self.toasts.push(("TRAINING SKIPPED".to_string(), 2, 0.0));
                        return;
                    }
                    // game modes: F5 to F8 pick a class and buy upgrades, comma and period buy what the mode sells (sent with the next command)
                    if event.state == ElementState::Pressed && !event.repeat {
                        use winit::keyboard::KeyCode as K;
                        let bit = match code {
                            K::F5 => pixbots_sim::command::BTN_SHOP_1,
                            K::F6 => pixbots_sim::command::BTN_SHOP_2,
                            K::F7 => pixbots_sim::command::BTN_SHOP_3,
                            K::F8 => pixbots_sim::command::BTN_SHOP_4,
                            K::Comma => pixbots_sim::command::BTN_SHOP_5,
                            K::Period => pixbots_sim::command::BTN_SHOP_6,
                            _ => 0,
                        };
                        if bit != 0 && (self.game_mode.is_some() || self.lan.as_ref().is_some_and(|l| l.playing())) {
                            self.shop_keys |= bit;
                        }
                    }
                    if event.state == ElementState::Pressed && !event.repeat && code == winit::keyboard::KeyCode::F10 && !self.in_garage() {
                        self.controls_card_hidden = !self.controls_card_hidden;
                        if !self.controls_card_hidden {
                            self.controls_used = [false; 4];
                        }
                        return;
                    }
                    if let Some(action) = self.bindings.action_for(code) {
                        let down = event.state == ElementState::Pressed;
                        if !event.repeat {
                            self.held.set(action, down);
                            if down {
                                match action {
                                    Action::Quit if self.cutscene.is_some() => {
                                        if let Some(cs) = self.cutscene.as_mut() {
                                            cs.skip(); // Esc skips the scene instead of quitting
                                        }
                                    }
                                    Action::Confirm if self.lesson.as_ref().is_some_and(|l| l.done) && self.cutscene.is_none() => {
                                        self.held.set(action, false);
                                        if self.story_training {
                                            let next_ch1 = self
                                                .lesson
                                                .as_ref()
                                                .and_then(|l| self.course.next_after(&l.lesson.id))
                                                .filter(|l| l.chapter == 1 && !self.train_progress.done.contains(&l.id))
                                                .map(|l| l.id.clone());
                                            if let Some(id) = next_ch1 {
                                                self.lesson = training::Run::new(&self.course, &id);
                                                self.lesson_base = None;
                                            } else {
                                                self.story_training = false;
                                                self.lesson = None;
                                                self.lesson_base = None;
                                                self.toasts.push(("STORY TRAINING COMPLETE — FIGHT ON!".to_string(), 3, 0.0));
                                            }
                                        } else {
                                            // a finished standalone lesson: Enter goes on to the next one (or back to the list after the last)
                                            let next = self.lesson.as_ref().and_then(|l| self.course.next_after(&l.lesson.id)).map(|l| l.id.clone());
                                            match next {
                                                Some(id) => self.relaunch_with(&["--lesson", &id], el),
                                                None => self.relaunch("--training", el),
                                            }
                                        }
                                    }
                                    Action::Confirm if self.tournament.is_some() && self.cutscene.is_none() => {
                                        self.tournament_confirm(); // Enter belongs to the board while a tournament runs
                                        self.held.set(action, false);
                                    }
                                    Action::Confirm if self.cutscene.is_none() && self.story_gate() => {
                                        self.held.set(action, false); // the press started a cinematic instead of the wave
                                    }
                                    Action::Confirm | Action::Fire1 if self.cutscene.is_some() => {
                                        self.cutscene_click = true;
                                        self.held.set(action, false); // the click belongs to the scene, not the game
                                    }
                                    Action::Quit => {
                                        // Esc opens the pause menu; quitting is a row in it
                                        let mut m = menu::Menu::new();
                                        m.saves = save_list();
                                        m.volumes = self.volumes;
                                        m.feel = self.feel;
                                        m.saves = save_list();
                                        self.menu = Some(m);
                                        self.held = Default::default();
                                    }
                                    Action::ToggleStats => self.show_stats = !self.show_stats,
                                    Action::PhotoMode if self.cutscene.is_none() => {
                                        let yaw = self.last_snap.as_ref().and_then(|s| s.mechs.first()).map_or(0.0, |m| m.leg_yaw);
                                        self.photo = Some(photo::Photo::new(yaw, self.args.tilt));
                                        self.held = Default::default();
                                        println!("[photo] on: pictures go to {}", photo::photo_dir().map_or("(nowhere)".into(), |d| d.display().to_string()));
                                    }
                                    Action::TipJar => {
                                        if let Some(frank) = self.frank.as_mut() {
                                            frank.cooldown = 0.0;
                                            if let Some(line) = frank.say("idle", self.run_time).or_else(|| frank.say("garage_return", self.run_time)) {
                                                self.frank_note = Some((line.text, 0.0, line.topic));
                                            }
                                            frank.cooldown = 25.0;
                                        }
                                    }
                                    Action::Stamp => {
                                        if let (Some(frank), Some((_, _, Some(topic)))) = (self.frank.as_mut(), self.frank_note.as_ref()) {
                                            frank.silence(topic);
                                            self.frank_note = Some(("Noted. I'll stop mentioning that one.".to_string(), FRANK_NOTE_SECONDS - 3.0, None));
                                        }
                                    }
                                    Action::Weapon1 | Action::Weapon2 | Action::Weapon3 if self.draft_open() => {
                                        let k = match action {
                                            Action::Weapon1 => 0,
                                            Action::Weapon2 => 1,
                                            _ => 2,
                                        };
                                        self.draft_pick(k);
                                    }
                                    Action::Weapon1 => self.weapon_req = 1,
                                    Action::Weapon2 => self.weapon_req = 2,
                                    Action::Weapon3 => self.weapon_req = 3,
                                    Action::Weapon4 => self.weapon_req = 4,
                                    Action::ToggleGarage if self.tournament.is_some() && !self.garage && tournament::bot_locked(self.args.difficulty) => {
                                        self.toasts.push(("YOUR BOT IS LOCKED FOR THE WHOLE TOURNAMENT".to_string(), 3, 0.0));
                                    }
                                    Action::ToggleGarage => {
                                        if self.garage {
                                            if let Some(s) = self.session.as_mut() {
                                                s.return_held_link();
                                            }
                                            self.garage = false;
                                        } else {
                                            self.garage = true;
                                            self.world.note_garage_visit();
                                        }
                                    }
                                    Action::DebugLoot => self.debug_open = !self.debug_open,
                                    Action::DebugUp if self.debug_open => {
                                        self.debug_sel.0 = (self.debug_sel.0 + pixbots_sim::loot::TILE_TYPES.len() - 1) % pixbots_sim::loot::TILE_TYPES.len()
                                    }
                                    Action::DebugDown if self.debug_open => self.debug_sel.0 = (self.debug_sel.0 + 1) % pixbots_sim::loot::TILE_TYPES.len(),
                                    Action::DebugLeft if self.debug_open => self.debug_sel.1 = self.debug_sel.1.saturating_sub(1),
                                    Action::DebugRight if self.debug_open => self.debug_sel.1 = (self.debug_sel.1 + 1).min(4),
                                    Action::DebugGrantTile if self.debug_open => {
                                        let t = pixbots_sim::loot::TILE_TYPES[self.debug_sel.0];
                                        self.debug_grants.push(pixbots_sim::LootDrop::Tile(pixbots_sim::LootTile::new(t, self.debug_sel.1)));
                                    }
                                    Action::DebugMakerPrev | Action::DebugMakerNext | Action::DebugSlotPrev | Action::DebugSlotNext if self.debug_open => {
                                        let forward = matches!(action, Action::DebugMakerNext | Action::DebugSlotNext);
                                        let (cur, n) = if matches!(action, Action::DebugMakerPrev | Action::DebugMakerNext) {
                                            (&mut self.debug_part.0, pixbots_build::partgen::MAKER_NAMES.len())
                                        } else {
                                            (&mut self.debug_part.1, DEBUG_SLOTS.len())
                                        };
                                        *cur = step_choice(*cur, n, forward);
                                    }
                                    Action::DebugGrantPart if self.debug_open => {
                                        let seed = self.world.tick_count().wrapping_mul(2654435761);
                                        self.debug_grants.push(pixbots_sim::LootDrop::Component(debug_component(seed, self.debug_sel.1, self.debug_part)));
                                    }
                                    Action::SensUp | Action::SensDown => {
                                        let f = if action == Action::SensUp { 1.25 } else { 0.8 };
                                        self.sens = (self.sens * f).clamp(menu::SENS_MIN, menu::SENS_MAX);
                                        println!("[input] torso sensitivity {:.1} mrad/px", self.sens);
                                    }
                                    Action::CameraNext => {
                                        // Choosing a camera view leaves the free camera and the garage view (they override the drive views).
                                        if self.freecam || self.garage {
                                            self.freecam = false;
                                            if let Some(s) = self.session.as_mut() {
                                                s.return_held_link();
                                            }
                                            self.garage = false;
                                        } else {
                                            self.cam = self.cam.next();
                                        }
                                        println!("[camera] {}", self.cam.label());
                                    }
                                    Action::CycleOptics => {
                                        self.optics = self.optics.next();
                                        println!("[optics] {} zoom lens", self.optics.label());
                                    }
                                    Action::MouseCapture => {
                                        self.want_capture = !self.want_capture;
                                        let on = self.want_capture;
                                        self.set_capture(on);
                                    }
                                    Action::AimMode => {
                                        self.cursor_mode = !self.cursor_mode;
                                        self.cursor = [0.0, 0.0];
                                        println!(
                                            "[aim] {}",
                                            if self.cursor_mode {
                                                "joystick cursor: the torso turns for as long as the cursor is off centre"
                                            } else {
                                                "aim point: the mouse moves a world-locked aim, the torso catches up"
                                            }
                                        );
                                    }
                                    Action::ThrottleMode => {
                                        self.cruise = !self.cruise;
                                        println!(
                                            "[throttle] {}",
                                            if self.cruise { "engine power: W/S set the speed, X = all stop" } else { "direct: hold W/S" }
                                        );
                                    }
                                    Action::HudColor => {
                                        self.hud_theme = self.hud_theme.next();
                                        println!("[hud] colour {}", self.hud_theme.label());
                                    }
                                    Action::ToggleHud => {
                                        self.hud_on = !self.hud_on;
                                        println!("[hud] {}", if self.hud_on { "on" } else { "off" });
                                    }
                                    Action::TorsoLock => {
                                        self.torso_lock = !self.torso_lock;
                                        println!(
                                            "[torso] {} (A/D {} , Q/E {})",
                                            if self.torso_lock { "locked" } else { "free" },
                                            if self.torso_lock { "turn" } else { "strafe" },
                                            if self.torso_lock { "strafe" } else { "turn legs" }
                                        );
                                    }
                                    Action::FreeCam => {
                                        self.freecam = !self.freecam;
                                        self.cam_yaw = 0.0;
                                        println!("[camera] free camera {}", if self.freecam { "on" } else { "off" });
                                    }
                                    Action::CycleBlockStyle => {
                                        self.mode = match self.mode {
                                            pixbots_build::MeshMode::Fold => pixbots_build::MeshMode::Slab,
                                            pixbots_build::MeshMode::Slab => pixbots_build::MeshMode::Fold,
                                        };
                                        self.mode_dirty = true;
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }
                }
            }
            WindowEvent::Focused(focused) => {
                self.drive_zoom.cancel();
                // Release the mouse when the window loses focus (alt-tab), take it back when focus returns.
                if focused && self.want_capture && !self.captured && !self.needs_free_cursor() {
                    self.set_capture(true);
                } else if !focused && self.captured {
                    // (a focus loss within half a second of the grab is the grab's echo: releasing on it made every click retake the mouse
                    // and never fire, the user's guns "stopped firing", 2026-11-29)
                    if self.captured_at.is_some_and(|t| t.elapsed().as_secs_f32() < 0.5) {
                        println!("[mouse] focus lost right after the grab: kept");
                    } else {
                        self.set_capture(false);
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let prev_px = self.mouse_px;
                self.mouse_px = [position.x as f32, position.y as f32];
                if self.sculpt_orbiting {
                    if let Some(sc) = self.sculptor.as_mut() {
                        sc.yaw -= (self.mouse_px[0] - prev_px[0]) * 0.008;
                        sc.pitch = (sc.pitch + (self.mouse_px[1] - prev_px[1]) * 0.008).clamp(-0.6, 1.35);
                    }
                }
                if !self.captured {
                    if let Some((w, h)) = self.gl.as_ref().map(|g| (g.size.0 as f32, g.size.1 as f32)) {
                        self.garage_cursor = [self.mouse_px[0] - w * 0.5, self.mouse_px[1] - h * 0.5];
                    }
                }
                if self.carrier_setup_open && self.carrier_editing_slot.is_none() && !self.in_ui_menu() {
                    if let Some((w, h)) = self.gl.as_ref().map(|g| (g.size.0 as f32, g.size.1 as f32)) {
                        let s = hud::ui_scale(h);
                        let (ux, uy) = (self.mouse_px[0] / s, self.mouse_px[1] / s);
                        let (rects, _) = hud::carrier_setup_rects(w / s, h / s, 5);
                        self.carrier_hover_slot =
                            rects.iter().position(|r| ux >= r.card[0] && ux <= r.card[0] + r.card[2] && uy >= r.card[1] && uy <= r.card[1] + r.card[3]);
                    }
                }
                if self.in_ui_menu() {
                    if let Some((w, h)) = self.gl.as_ref().map(|g| (g.size.0 as f32, g.size.1 as f32)) {
                        let s = hud::ui_scale(h);
                        let mv = self.menu.as_ref().map(|m| m.view(&self.bindings, self.sens)).or_else(|| self.newgame.as_ref().and_then(|n| n.view()));
                        if let Some((row, _)) = mv.and_then(|v| hud::Hud::menu_hit(w / s, h / s, &v, [self.mouse_px[0] / s, self.mouse_px[1] / s])) {
                            if let Some(m) = self.menu.as_mut() {
                                m.sel = row;
                            } else if let Some(n) = self.newgame.as_mut() {
                                n.sel = row;
                            }
                        }
                    }
                }
            }
            WindowEvent::MouseInput { state: ElementState::Pressed, button, .. } if self.in_ui_menu() => match button {
                winit::event::MouseButton::Left => {
                    if let Some((w, h)) = self.gl.as_ref().map(|g| (g.size.0 as f32, g.size.1 as f32)) {
                        let s = hud::ui_scale(h);
                        let mv = self.menu.as_ref().map(|m| m.view(&self.bindings, self.sens)).or_else(|| self.newgame.as_ref().and_then(|n| n.view()));
                        if let Some((row, xf)) = mv.and_then(|v| hud::Hud::menu_hit(w / s, h / s, &v, [self.mouse_px[0] / s, self.mouse_px[1] / s])) {
                            if self.menu.is_some() {
                                let outcome =
                                    self.menu.as_mut().map(|m| m.click(row, xf, &mut self.bindings, &mut self.sens)).unwrap_or(menu::Outcome::Nothing);
                                self.handle_menu_outcome(outcome, el);
                            } else if self.newgame_open() {
                                let outcome = self.newgame.as_mut().map(|n| n.click(row)).unwrap_or(newgame::Outcome::Nothing);
                                self.newgame_outcome(el, outcome);
                            }
                        }
                    }
                }
                winit::event::MouseButton::Right => {
                    if self.menu.is_some() {
                        let outcome = self
                            .menu
                            .as_mut()
                            .map(|m| m.key(winit::keyboard::KeyCode::Escape, &mut self.bindings, &mut self.sens))
                            .unwrap_or(menu::Outcome::Nothing);
                        self.handle_menu_outcome(outcome, el);
                    } else if self.newgame_open() {
                        let outcome = self.newgame.as_mut().map(|n| n.back()).unwrap_or(newgame::Outcome::Nothing);
                        self.newgame_outcome(el, outcome);
                    }
                }
                _ => {}
            },
            WindowEvent::MouseInput { state: ElementState::Pressed, button, .. } if self.builder.is_some() => {
                if let Some(b) = self.builder.as_mut() {
                    match button {
                        winit::event::MouseButton::Left => {
                            b.place();
                        }
                        winit::event::MouseButton::Right => {
                            b.remove();
                        }
                        _ => {}
                    }
                }
            }
            WindowEvent::MouseInput { state, button: winit::event::MouseButton::Left, .. } if self.sculptor.is_some() => {
                let was_dragging = self.sculpt_dragging;
                self.sculpt_dragging = state == ElementState::Pressed;
                let (ctrl_down, shift_down) = (self.ctrl_down, self.shift_down);
                if self.sculpt_dragging && !was_dragging {
                    if let (Some(sc), Some(g)) = (self.sculptor.as_mut(), self.gl.as_ref()) {
                        sc.begin_stroke();
                        sc.stroke(self.mouse_px, g.size, ctrl_down, shift_down);
                    }
                } else if !self.sculpt_dragging && was_dragging {
                    if let Some(sc) = self.sculptor.as_mut() {
                        sc.end_stroke();
                    }
                }
            }
            WindowEvent::MouseInput { state, button: winit::event::MouseButton::Right, .. } if self.sculptor.is_some() => {
                self.sculpt_orbiting = state == ElementState::Pressed;
            }
            WindowEvent::MouseInput { state: ElementState::Pressed, button, .. }
                if self.want_capture && !self.captured && !self.needs_free_cursor() && self.args.shot.is_none() =>
            {
                // a click takes the mouse back after it was released, and still does what a click does on the table (it used to be swallowed:
                // with the mouse lost again and again, no click ever reached the trigger)
                self.set_capture(true);
                if !self.editing() && self.menu.is_none() {
                    match button {
                        winit::event::MouseButton::Left => self.held.set(Action::Fire1, true),
                        winit::event::MouseButton::Right => self.zoom_held = true,
                        winit::event::MouseButton::Middle => self.middle_button(true),
                        _ => {}
                    }
                }
            }
            WindowEvent::CursorLeft { .. } => self.cursor_inside = false,
            WindowEvent::CursorEntered { .. } => self.cursor_inside = true,
            WindowEvent::ModifiersChanged(m) => {
                self.ctrl_down = m.state().control_key();
                self.shift_down = m.state().shift_key();
            }
            WindowEvent::MouseInput { state, button: winit::event::MouseButton::Right, .. } => {
                if state == ElementState::Pressed && self.carrier_setup_open && self.carrier_editing_slot.is_none() {
                    self.carrier_setup_click(self.mouse_px[0], self.mouse_px[1]);
                } else if state == ElementState::Pressed && self.carrier_command_cursor() {
                    if let Some(pos) = self.gl.as_ref().and_then(|g| g.scene.screen_to_ground(self.mouse_px, g.size)) {
                        self.rts_attack = false;
                        self.rts_patrol = false;
                        self.carrier_right_click(pos);
                    }
                } else if state == ElementState::Pressed && self.editing() {
                    self.garage_do(garage::GarageAction::Remove);
                } else {
                    self.zoom_held = state == ElementState::Pressed;
                }
            }
            WindowEvent::MouseInput { state, button: winit::event::MouseButton::Left, .. } => {
                if state == ElementState::Pressed && self.carrier_setup_open && self.carrier_editing_slot.is_none() {
                    self.carrier_setup_click(self.mouse_px[0], self.mouse_px[1]);
                } else if state == ElementState::Pressed && self.carrier_command_cursor() {
                    if self.carrier_bar_click() {
                        return;
                    }
                    if self.rts_attack {
                        self.rts_attack = false;
                        if let Some(pos) = self.gl.as_ref().and_then(|g| g.scene.screen_to_ground(self.mouse_px, g.size)) {
                            self.carrier_order(pos, true);
                        }
                    } else if self.rts_patrol {
                        self.rts_patrol = false;
                        if let Some(pos) = self.gl.as_ref().and_then(|g| g.scene.screen_to_ground(self.mouse_px, g.size)) {
                            self.carrier_patrol(pos);
                        }
                    } else if !self.carrier_minimap_click() {
                        self.rts_press = Some(self.mouse_px);
                    }
                } else if state == ElementState::Released && self.rts_press.is_some() {
                    self.carrier_select_release();
                } else if state == ElementState::Pressed && self.editing() {
                    self.flat_click();
                } else if state == ElementState::Released && self.flat_drag.is_some() {
                    self.flat_release();
                } else {
                    self.held.set(Action::Fire1, state == ElementState::Pressed);
                }
            }
            WindowEvent::MouseInput { state, button: winit::event::MouseButton::Middle, .. } => {
                // (the garage has no use for it)
                if !self.editing() {
                    self.middle_button(state == ElementState::Pressed);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let lines = match delta {
                    winit::event::MouseScrollDelta::LineDelta(_, y) => y,
                    winit::event::MouseScrollDelta::PixelDelta(p) => p.y as f32 / 40.0,
                };
                if let Some(b) = self.builder.as_mut() {
                    b.dist = (b.dist * (1.0 - lines * 0.1)).clamp(30.0, 600.0);
                    return;
                }
                if let Some(sc) = self.sculptor.as_mut() {
                    if self.ctrl_down {
                        sc.dist = (sc.dist * (1.0 - lines * 0.1)).clamp(14.0, 120.0);
                    } else {
                        sc.brush_radius = (sc.brush_radius + lines * 0.25).clamp(0.5, 6.0);
                    }
                    return;
                }
                if let Some(p) = self.photo.as_mut() {
                    p.wheel(lines);
                    return;
                }
                if self.editing() {
                    self.garage_do(if lines > 0.0 { garage::GarageAction::InvPrev } else { garage::GarageAction::InvNext });
                    return;
                }
                if self.args.carrier_mode && self.world.rts_pilot().is_none() && !self.editing() && self.carrier_editing_slot.is_none() {
                    self.rts_zoom = (self.rts_zoom * (1.0 - lines * 0.1)).clamp(160.0, 1800.0);
                    return;
                }
                if self.zoomable() {
                    self.drive_zoom.wheel(lines);
                    return;
                }
                self.cam_dist = (self.cam_dist * (1.0 - lines * 0.08)).clamp(25.0, 400.0);
            }
            WindowEvent::RedrawRequested => {
                if !self.done {
                    self.frame(el);
                }
            }
            _ => {}
        }
    }

    fn device_event(&mut self, _el: &ActiveEventLoop, _id: DeviceId, event: DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta } = event {
            if self.drive_zoom.motion(delta.0 as f32, delta.1 as f32) {
                return; // the middle button is down: the slide zooms, the aim stays
            }
            self.mouse_dx += delta.0 as f32;
            self.mouse_dy += delta.1 as f32;
            if self.cursor_mode && !self.freecam && !self.in_garage() {
                // The reticle is locked to the mouse across most of the screen.
                if let Some(g) = &self.gl {
                    let gain = (self.sens / DEFAULT_SENS) * (1.0 - ZOOM_SENS_DROP * self.zoom);
                    let (hx, hy) = (g.size.0 as f32 * 0.42, g.size.1 as f32 * 0.38);
                    self.cursor[0] = (self.cursor[0] + delta.0 as f32 * gain).clamp(-hx, hx);
                    self.cursor[1] = (self.cursor[1] + delta.1 as f32 * gain).clamp(-hy, hy);
                }
            }
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        match self.gl.as_ref().map(|g| g.window.as_ref()) {
            Some(Some(win)) => win.request_redraw(),
            // no window (`--headless-gl`): nothing will ask for a redraw, so draw the next frame now
            Some(None) if !self.done => {
                el.set_control_flow(winit::event_loop::ControlFlow::Poll);
                self.frame(el);
            }
            _ => {}
        }
    }
}

/// `--build NAME|PATH`: a path, or a bare name looked up in G's loadouts/ then saves/. Default: the full_auto loadout.
/// The inspector's two lines for a plate: the tile (or "EMPTY HEX") and where it is, what kind it is, and how rare.
fn plate_text(info: &pixbots_build::PlateInfo) -> (String, String) {
    const CATEGORY: [&str; 7] = ["CONDUIT", "PROCESSOR", "STORAGE", "ROUTER", "CONVERTER", "OUTPUT", "SPECIAL"];
    const RARITY: [&str; 5] = ["COMMON", "UNCOMMON", "RARE", "LEGENDARY", "MYTHIC"];
    let slot = format!("{:?}", info.slot).to_uppercase();
    match &info.tile {
        Some((name, cat, rarity)) => (
            name.to_uppercase(),
            format!("{slot}  HEX {},{}  {}  {}", info.hex.0, info.hex.1, CATEGORY[(*cat as usize).min(6)], RARITY[(*rarity as usize).min(4)]),
        ),
        None => ("EMPTY HEX".to_string(), format!("{slot}  HEX {},{}  ARMOUR PLATE", info.hex.0, info.hex.1)),
    }
}

/// What the renderer needs to draw a cutscene frame from the player's state.
fn load_story(enabled: bool) -> Option<(pixbots_build::story::StoryData, pixbots_build::story::StoryState)> {
    if !enabled {
        return None;
    }
    match pixbots_build::modfs::read_to_string("config/story/beats.json").map_err(|e| e.to_string()).and_then(|t| pixbots_build::story::parse(&t)) {
        Ok(d) => Some((d, pixbots_build::story::StoryState::new())),
        Err(e) => {
            eprintln!("[story] config/story/beats.json: {e}");
            None
        }
    }
}

/// The characters that have a figure file (`config/characters/<id>/figure.json`, through the mod overlay), read once.
fn figure_files() -> &'static Vec<String> {
    static F: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    F.get_or_init(|| {
        pixbots_build::modfs::list("config/characters")
            .into_iter()
            .filter(|d| d.join("figure.json").exists())
            .filter_map(|d| d.file_name().map(|n| n.to_string_lossy().to_string()))
            .collect()
    })
}

fn format_lan_row(i: &pixbots_net::discover::ServerInfo) -> String {
    let mode = if i.mode.is_empty() { "FFA" } else { i.mode.as_str() }.to_uppercase();
    let map = if i.map.is_empty() { "BARE" } else { i.map.as_str() }.to_uppercase();
    let cpu = if i.cpu_bots > 0 { format!(" (+{} CPU)", i.cpu_bots) } else { String::new() };
    let league = ["COMMON", "UNCOMMON", "RARE", "LEGENDARY", "MYTHIC"][i.league.min(4) as usize];
    format!("{mode}  {map}  {}/{}{cpu}{}  {league}  B{}", i.players, i.max_players, if i.playing { " PLAYING" } else { "" }, i.budget)
}

fn cutscene_frame(p: &pixbots_build::cutscene::Player, window: scenery::WindowSky) -> renderer::CutsceneFrame {
    let scene = p.scene();
    static SHEETS: std::sync::OnceLock<Vec<(String, pixbots_build::character::Sheet)>> = std::sync::OnceLock::new();
    let sheets = SHEETS.get_or_init(load_sheets);
    renderer::CutsceneFrame {
        cat_on_shelf: scene.actors.iter().any(|a| a.id == "tom"),
        actors: p
            .actors
            .iter()
            .filter(|a| a.visible && a.id != "tom") // the cat is part of the set, not a standing figure
            .map(|a| {
                let def = scene.actors.iter().find(|d| d.id == a.id);
                let rep = def.and_then(|d| d.figure.as_deref()).and_then(reps::parse_figure).map(|(b, mood)| (b, mood == reps::Mood::Cold));
                let person = def.and_then(|d| d.figure.as_deref()).and_then(cast::parse_figure);
                // a figure file for this character (exported and perhaps edited in the modtools) wins over the code's drawing
                let custom = def.and_then(|d| d.figure.as_deref()).and_then(cast::parse_custom).or_else(|| {
                    let id = cast::figure_id(&a.id, person, rep);
                    figure_files().contains(&id).then_some(id)
                });
                renderer::CutsceneActor {
                    pos: a.pos,
                    flipped: a.flipped,
                    shake: a.shake,
                    motion: a.motion,
                    idle: sheets.iter().find(|(id, _)| *id == a.id).map_or_else(Default::default, |(_, s)| s.idle),
                    speaking: a.speaking,
                    colour: def.map_or([0.3, 0.55, 0.83], |d| d.colour),
                    scale: def.map_or(5.0, |d| d.scale),
                    rep,
                    person,
                    custom,
                }
            })
            .collect(),
        shot: p.shot.clone(),
        glide: p.glide,
        window,
        elapsed: p.elapsed,
        line: p.line.as_ref().map(|l| (l.name.clone(), l.text.clone(), l.shown, l.shown >= l.text.chars().count())),
    }
}

/// A drag on the flat garage screen: a row of the haul, or a tile lifted from a hex.
#[derive(Clone, Copy, Debug, PartialEq)]
enum FlatDrag {
    Row(usize),
    Hex(garage::Target),
    /// A weapon of the fire groups panel (an index into its list).
    Weapon(usize),
    /// The aim dial's disc: the heading follows the cursor while the button is down.
    Dial,
}

/// Whether the sim stands still for what is on screen: the garage open in a wave or in the 5 s breather (a wave never starts, and nothing shoots, under an open
/// garage), or a story scene playing in the breather. (The pause menu and the new-game screens pause it separately.)
fn sim_paused(garage_open: bool, cutscene: bool, phase: pixbots_sim::Phase, breather: bool) -> bool {
    // a cinematic covers the screen: nothing may happen behind it, whatever the phase (a tournament rival's entrance played over a live match)
    cutscene || (garage_open && (phase == pixbots_sim::Phase::Fighting || breather))
}

fn resolve_build(arg: Option<&str>) -> Option<pixbots_build::Build> {
    let home = std::env::var("HOME").ok()?;
    let root = format!("{home}/.local/share/godot/app_userdata/Pixbots-G");
    let name = arg.unwrap_or("testbed"); // the default build is the all-Mythic testbed (config/builds/testbed.json); `--build starter` is the plain one
                                         // a share code (PXB1-...), or a text file holding one: decoded, and its energy worked out again here
    let code_text = if pixbots_build::share::looks_like_code(name) {
        Some(name.to_string())
    } else if name.ends_with(".txt") {
        std::fs::read_to_string(name).ok().filter(|t| pixbots_build::share::looks_like_code(t))
    } else {
        None
    };
    if let Some(text) = code_text {
        return match pixbots_build::share::decode(&text) {
            Ok(s) => {
                println!("[share] code read: {} part(s), {:.0} energy to weapons (worked out here)", s.build.parts.len(), s.weapon_energy());
                Some(s.build)
            }
            Err(e) => {
                eprintln!("[share] {e}");
                None
            }
        };
    }
    // a bare name finds the garage editor's own saved copy first (~/.local/share/pixbots3d/loadouts), then the game's own builds (config/builds: the default `starter`), then G's loadouts and saves
    let mine = pixbots_build::save::user_dir().map(|d| d.display().to_string()).unwrap_or_else(|| format!("{home}/.local/share/pixbots3d/loadouts"));
    let candidates = if name.contains('/') {
        vec![name.to_string()]
    } else {
        vec![
            format!("{mine}/{name}.json"),
            pixbots_build::modfs::resolve(&format!("config/builds/{name}.json")).to_string_lossy().to_string(),
            format!("{root}/loadouts/{name}.json"),
            format!("{root}/saves/{name}.json"),
        ]
    };
    for c in candidates {
        if std::path::Path::new(&c).exists() {
            match pixbots_build::load_build(&c) {
                Ok(b) => return Some(b),
                Err(e) => eprintln!("[build] {e}"),
            }
        }
    }
    eprintln!("[build] no build found for '{name}', using placeholder mech");
    None
}

#[cfg(test)]
use pixbots_sim::Phase;

#[test]
fn an_open_garage_stops_the_game_in_a_wave_and_in_the_breather_but_not_where_nothing_is_running() {
    // in a wave, with the garage open: paused; closed: running
    assert!(sim_paused(true, false, Phase::Fighting, false));
    assert!(!sim_paused(false, false, Phase::Fighting, false));
    // in the breather the countdown waits while the garage is open (a wave must not start under it), and runs when it is shut
    assert!(sim_paused(true, false, Phase::Cleared, true));
    assert!(!sim_paused(false, false, Phase::Cleared, true));
    // the garage between waves with nothing counting down (the exit, the tournament, wave 1): the sim must keep ticking, Enter is read by it
    assert!(!sim_paused(true, false, Phase::Cleared, false));
    assert!(!sim_paused(true, false, Phase::Ready, false));
    // a story scene holds everything: the next wave in the breather, and a fight already started
    assert!(sim_paused(false, true, Phase::Cleared, true));
    assert!(sim_paused(false, true, Phase::Fighting, false));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_proven_genome_tells_its_squad_where_to_go() {
        let g = |bearing: f32, range: f32| pixbots_director::Genome { bearing, range, ..Default::default() };
        assert!(evolved_line(&g(3.0, 1.4)).starts_with("Go in behind it") && evolved_line(&g(3.0, 1.4)).ends_with("Stay out of its reach."));
        assert!(evolved_line(&g(-1.5, 1.0)).contains("left") && !evolved_line(&g(-1.5, 1.0)).contains("reach"));
        assert!(evolved_line(&g(0.1, 0.7)).ends_with("Get in its face."));
    }

    #[test]
    fn a_tournaments_boards_show_only_its_sponsor() {
        let b = sponsor_boards("Common League", "farsight", &["SEE EVERYTHING".to_string(), "WE SAW YOU COMING".to_string()]);
        assert_eq!(b[0], "COMMON LEAGUE  SPONSORED BY FARSIGHT OPTICS");
        assert_eq!(&b[1..], &["FARSIGHT OPTICS", "SEE EVERYTHING", "FARSIGHT OPTICS", "WE SAW YOU COMING"]);
        for other in pixbots_build::story::MAKER_BOARDS.iter().filter(|m| !m.starts_with("FARSIGHT")) {
            assert!(!b.iter().any(|l| l == other), "{other} is not on a Farsight tournament's boards");
        }
    }

    #[test]
    fn higher_sensitivity_turns_the_torso_more_and_is_clamped() {
        assert!(mouse_to_torso(100.0, 5.0) > mouse_to_torso(100.0, 2.0));
        assert_eq!(mouse_to_torso(100.0, 5.0), 500);
        assert_eq!(mouse_to_torso(-100.0, 5.0), -500);
        assert_eq!(mouse_to_torso(1e9, 5.0), 30_000);
    }
}

/// (id, the key it names, what it says) of the one-time control tips.
const CONTROL_TIPS: [(&str, Option<Action>, &str); 6] = [
    ("zoom", None, "ROLL THE WHEEL, OR HOLD THE MIDDLE BUTTON AND SLIDE, TO ZOOM. TAP IT TO FIRE EVERYTHING"),
    ("torso_lock", Some(Action::TorsoLock), "LOCK THE TORSO TO THE LEGS AND DRIVE LIKE A TANK"),
    ("aim_mode", Some(Action::AimMode), "SWITCH BETWEEN AIMING WITH A FREE CURSOR AND STEERING THE AIM"),
    ("throttle", Some(Action::ThrottleMode), "SWITCH THE THROTTLE: ENGINE POWER THAT STAYS SET, OR DIRECT"),
    ("free_camera", Some(Action::FreeCam), "FREE CAMERA: LOOK AROUND YOUR BOT WHILE IT WALKS"),
    ("photo", Some(Action::PhotoMode), "PHOTO MODE: THE GAME STANDS STILL FOR A PICTURE"),
];

/// A tournament's wall boards: the league and the sponsor, then the sponsor's name between each of its slogans (nobody else's name is up).
fn sponsor_boards(league: &str, sponsor: &str, slogans: &[String]) -> Vec<String> {
    let name = pixbots_build::story::MAKER_BOARDS
        .iter()
        .find(|m| m.to_lowercase().starts_with(&sponsor.to_lowercase()))
        .map_or(sponsor.to_uppercase(), |m| m.to_string());
    let mut out = vec![format!("{}  SPONSORED BY {}", league.to_uppercase(), name)];
    for s in slogans {
        out.push(name.clone());
        out.push(s.clone());
    }
    if slogans.is_empty() {
        out.push(name);
    }
    out
}

/// Which game features the story may teach right now. A tutorial scene for a feature the game does not have yet (the paint shop, the black market, the
/// body-kit picker, the contract choice) is held back and its beat shows the note instead; `--story-features all` lifts that (review and dev).
pub struct StoryFeatures {
    all: bool,
    on: Vec<String>,
}

impl StoryFeatures {
    pub fn all() -> StoryFeatures {
        StoryFeatures { all: true, on: Vec::new() }
    }
    /// What exists today: the body-kit picker (the garage's K key) and the garage tile editor when it is on. The rest come with their features.
    pub fn from_args(editor: bool, spec: Option<&str>) -> StoryFeatures {
        let mut f = StoryFeatures { all: false, on: vec!["bodykit_picker".to_string()] };
        if editor {
            f.on.push("editor".to_string());
        }
        for k in spec.unwrap_or("").split(',').map(str::trim).filter(|k| !k.is_empty()) {
            if k == "all" {
                f.all = true;
            } else {
                f.on.push(k.to_string());
            }
        }
        f
    }
    pub fn has(&self, k: &str) -> bool {
        k.is_empty() || self.all || self.on.iter().any(|x| x == k)
    }
}

/// The cutscene text for a delivered scene beat: a rep's follows his bay (and the visit fills it), another is its own file. Ok(None) when the scene needs a
/// feature the game does not have yet (the caller shows the beat's note).
pub fn resolve_scene(beat: &pixbots_build::story::Beat, stock: &mut pixbots_build::stock::Stock, features: &StoryFeatures) -> Result<Option<String>, String> {
    if !features.has(&beat.requires) {
        return Ok(None);
    }
    let file = if beat.channel == "rep" {
        let maker = pixbots_build::stock::maker_index(&beat.maker).ok_or_else(|| format!("beat {}: unknown maker '{}'", beat.wave, beat.maker))?;
        let scene = stock.deliver_rep(maker, beat.wave);
        println!("[story] the {} rep found his bay as {scene:?}; the visit fills it", beat.maker);
        scene.file(maker)
    } else if !beat.scene.is_empty() {
        beat.scene.clone()
    } else {
        return Ok(None);
    };
    pixbots_build::modfs::read_to_string(&file).map_err(|e| format!("{file}: {e}")).map(Some)
}

impl Args {
    /// The rarity steps added to every enemy tile: the difficulty's, or all the way to Mythic with `--mythic-enemies`.
    fn enemy_bonus(&self) -> u8 {
        if self.mythic_enemies {
            4
        } else {
            self.difficulty.rarity_bonus()
        }
    }
}

fn mod_roots() -> Vec<std::path::PathBuf> {
    let mut r = vec![std::path::PathBuf::from("mods")];
    if let Some(d) = warroom::data_dir() {
        r.push(d.join("mods"));
    }
    r
}

/// A released copy is started by double-clicking it, from any folder: if the game's data (`config/`) is not where it was started but sits
/// next to the program, work from there. Returns the folder moved to, if any.
fn find_game_folder() -> Option<std::path::PathBuf> {
    if std::path::Path::new("config/tables").is_dir() {
        return None;
    }
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    if dir.join("config/tables").is_dir() && std::env::set_current_dir(&dir).is_ok() {
        return Some(dir);
    }
    None
}

fn main() {
    if let Some(dir) = find_game_folder() {
        println!("[start] working from {}", dir.display());
    }
    sandbox::apply(&std::env::args().collect::<Vec<_>>()); // first: a test run must never write to the player's save
    crash::install(warroom::data_dir());
    if let Some(d) = warroom::data_dir() {
        match savever::migrate(&d) {
            Ok(m) if m.contains("migrated") || m.contains("newer") => println!("[save] {m}"),
            Ok(_) => {}
            Err(e) => eprintln!("[save] migration failed: {e}"),
        }
    }
    if std::env::args().any(|a| a == "--export-cast") {
        // every character drawn by code, written out as a figure the modtools can edit; the game draws a character from its file once it exists
        // --force rewrites every file; --refresh rewrites only the unedited exports (their parts still match their stamp, or an unstamped file
        // that matches the code now, which gets its stamp)
        let force = std::env::args().any(|a| a == "--force");
        let refresh = std::env::args().any(|a| a == "--refresh");
        // --only ID: just that character (the modtools' refresh button)
        let only: Option<String> = std::env::args().skip_while(|a| a != "--only").nth(1);
        let (mut wrote, mut kept) = (0, 0);
        for id in cast::builtin_ids().into_iter().filter(|i| only.as_ref().map_or(true, |o| o == i)) {
            let path = std::path::Path::new("config/characters").join(&id).join("figure.json");
            let Some(f) = cast::export_builtin(&id) else { continue };
            if path.exists() && !force {
                let unedited = refresh
                    && pixbots_build::figure::load_stamped(&id).is_ok_and(|(file, stamp)| match stamp {
                        Some(s) => file.fingerprint() == s,
                        None => file.fingerprint() == f.fingerprint(),
                    });
                if !unedited {
                    kept += 1;
                    continue;
                }
            }
            let mut v = f.to_json();
            v[pixbots_build::figure::FROM_CODE] = serde_json::Value::from(f.fingerprint());
            v["_comment"] = serde_json::Value::from(format!("{id}: exported from the game's built-in drawing (pixbots --export-cast). Edit it in the modtools (Characters (figures)): once edited, the game draws {id} from this file. While it is unedited (its parts still match the _from_code stamp), a newer drawing in the game's code wins. Delete it to go back to the code's drawing."));
            let _ = std::fs::create_dir_all(path.parent().unwrap());
            match std::fs::write(&path, serde_json::to_string_pretty(&v).unwrap_or_default() + "\n") {
                Ok(_) => wrote += 1,
                Err(e) => eprintln!("[export] {}: {e}", path.display()),
            }
        }
        println!("[export] wrote {wrote} figure(s), kept {kept} (edited or not asked for; --refresh rewrites unedited exports, --force all)");
        return;
    }
    let mut args = parse_args();
    {
        let (now, built) = pixbots_build::tables::fingerprint();
        println!("[tables] fingerprint {now:016x} ({})", if now == built { "the built-in tables" } else { "changed by a mod or an edited table" });
    }
    if let Some(text) = &args.scenario {
        if let Err(e) = scenario::parse(text) {
            eprintln!("[scenario] {e}");
            std::process::exit(2);
        }
        if args.shot.is_none() {
            let dir = std::env::temp_dir().join("pixbots-scenario");
            let _ = std::fs::create_dir_all(&dir);
            args.shot = Some(dir.join("s.ppm").display().to_string());
        }
        println!(
            "[scenario] pictures: {}_NN_LABEL.ppm, what each shows: {}.txt",
            args.shot.as_deref().unwrap_or("").trim_end_matches(".ppm"),
            args.shot.as_deref().unwrap_or("").trim_end_matches(".ppm")
        );
    }
    if args.masochism > 0 && std::env::var("PIXBOTS_MASOCHISM_FORCE").is_err() {
        // a level is played only once the one below it is cleared with the maker you started with
        if let (Some(d), Some((maker, _))) = (warroom::data_dir(), load_pick()) {
            let max = masochism::unlocked(&d, maker);
            if args.masochism > max {
                eprintln!("[masochism] level {} is not unlocked for this maker yet: playing level {max}", args.masochism);
                args.masochism = max;
            }
        } else {
            args.masochism = 1;
        }
    }
    pixbots_build::modfs::init(&mod_roots());
    tournament::load_table();
    pixbots_sim::loot::set_loot_tuning(pixbots_build::tables::loot()); // the drop numbers, from config/tables/loot.json
    pixbots_build::flow::set_flow_tuning(pixbots_build::tables::tiles()); // reactor power and rarity multipliers, from config/tables/tiles.json
    pixbots_build::shots::set_shot_tuning(pixbots_build::tables::shots()); // how a packet becomes a shot, from config/tables/shots.json
    pixbots_sim::set_tuning(pixbots_build::tables::weapons()); // the weapon numbers from config/tables/weapons.json
    pixbots_sim::game::set_wave_tables(pixbots_build::tables::waves()); // the wave sizes from config/tables/waves.json (today's curve unless a mod changes it)
    if args.validate_mods {
        let mut bad = 0;
        for root in mod_roots() {
            for (dir, _) in pixbots_build::modfs::discover(&root) {
                let problems = pixbots_build::modcheck::check_mod(&dir);
                println!("{}: {} problem(s)", dir.display(), problems.len());
                for p in &problems {
                    println!("  {p}");
                }
                bad += problems.len();
            }
        }
        for l in pixbots_build::modfs::log() {
            println!("[mods] {l}");
        }
        println!("{} mod(s) loaded, {bad} problem(s)", pixbots_build::modfs::loaded().len());
        std::process::exit(if bad == 0 { 0 } else { 1 });
    }
    if args.calibrate {
        let mut v: Vec<f32> = (0..20).map(|_| stats::canary_ms()).collect();
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        println!("canary_ms min {:.3} median {:.3} (CAL_REF_MS is {:.3})", v[0], v[v.len() / 2], stats::CAL_REF_MS);
        return;
    }
    if args.kpi_counters {
        let name = args.build.clone().unwrap_or_else(|| "starter".to_string());
        let Some(b) = resolve_build(Some(&name)) else {
            eprintln!("[kpi] no build {name}");
            std::process::exit(2)
        };
        let roster = enemies::Roster::load(args.enemy_bonus(), true, 1, true);
        let seeds = args.kpi_learn.max(1);
        for (c, rs) in kpi::run_counters(&b, &roster, args.kpi_waves, args.difficulty, seeds) {
            let (w, m, sec) = kpi::mean_run(&rs);
            let each: Vec<usize> = rs.iter().map(|r| r.waves).collect();
            println!("[counter] {c:<24} waves survived {w:>4.1} {each:?}, mean damage {m:.3}, {sec:.0} s");
        }
        return;
    }
    if args.kpi_learn > 0 {
        kpi::EVOLVE.store(args.evolve, std::sync::atomic::Ordering::Relaxed);
        let name = args.build.clone().unwrap_or_else(|| "starter".to_string());
        let Some(b) = resolve_build(Some(&name)) else {
            eprintln!("[kpi] no build {name}");
            std::process::exit(2)
        };
        let roster = enemies::Roster::load(args.enemy_bonus(), true, 1, true);
        let pairs = kpi::run_learning(&b, &roster, args.kpi_learn, args.kpi_waves, args.difficulty);
        for (i, (c, r)) in pairs.iter().enumerate() {
            println!(
                "[learn] run {} (seed {}): learned {:>2} waves, mean damage {:.3}, wave 1 {:.2} {:?} | control {:>2} waves, mean damage {:.3}",
                i + 1,
                7 + i,
                r.waves,
                r.mean,
                r.wave1,
                r.lessons,
                c.waves,
                c.mean
            );
        }
        let (controls, runs): (Vec<_>, Vec<_>) = pairs.iter().cloned().unzip();
        let (lw, lm, _) = kpi::mean_run(&runs);
        let (cw, cm, _) = kpi::mean_run(&controls);
        println!("[learn] mean: learned {lw:.1} waves survived, damage {lm:.3} | control {cw:.1} waves, damage {cm:.3}");
        // the paired difference (learned minus control, same seed) and its standard error: the effect, and how sure the bench is of it
        let d: Vec<f32> = pairs.iter().map(|(c, r)| r.waves as f32 - c.waves as f32).collect();
        let n = d.len().max(1) as f32;
        let mean = d.iter().sum::<f32>() / n;
        let se = if d.len() > 1 { (d.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / (n - 1.0) / n).sqrt() } else { 0.0 };
        let later = &d[d.len() / 2..];
        let ln = later.len().max(1) as f32;
        let lmean = later.iter().sum::<f32>() / ln;
        let lse = if later.len() > 1 { (later.iter().map(|x| (x - lmean).powi(2)).sum::<f32>() / (ln - 1.0) / ln).sqrt() } else { 0.0 };
        println!(
            "[learn] waves survived, learned minus control: {mean:+.2} +/- {se:.2} (all runs), {lmean:+.2} +/- {lse:.2} (second half, once it has learned)"
        );
        let control = kpi::LearnRun { mean: cm, ..Default::default() };
        let w1: Vec<String> = runs.iter().map(|r| format!("{:.3}", r.wave1)).collect();
        let means: Vec<String> = runs.iter().map(|r| format!("{:.3}", r.mean)).collect();
        println!(
            "LEARN_SUMMARY {{\"build\":\"{name}\",\"runs\":{},\"control_mean\":{:.3},\"wave1_damage\":[{}],\"run_mean\":[{}]}}",
            runs.len(),
            control.mean,
            w1.join(","),
            means.join(",")
        );
        return;
    }
    if args.play_session {
        let roster = if args.mythic_enemies { enemies::Roster::load(4, true, 100, false) } else { enemies::Roster::load(args.enemy_bonus(), true, 1, true) };
        playsession::serve(&roster);
        return;
    }
    if args.kpi_bench {
        let name = args.build.clone().unwrap_or_else(|| "starter".to_string());
        let Some(b) = resolve_build(Some(&name)) else {
            eprintln!("[kpi] no build {name}");
            std::process::exit(2)
        };
        let roster = if args.mythic_enemies { enemies::Roster::load(4, true, 100, false) } else { enemies::Roster::load(args.enemy_bonus(), true, 1, true) };
        let waves = kpi::run(args.seed.unwrap_or(7), &b, &roster, args.kpi_waves, args.difficulty, 120.0, args.power_scaling, args.heat);
        println!("KPI_SUMMARY {}", kpi::summary_json(&name, &format!("{:?}", args.difficulty).to_lowercase(), &waves));
        return;
    }
    if args.sim_bench {
        sim_bench(args.players, args.ticks, args.bench_wave, args.game_config);
        return;
    }
    // LOAD: the saved run's wave, difficulty and bot go in before the world is built; its score, lives, stash and story after
    let loaded = if args.continue_run {
        warroom::data_dir().and_then(|d| match &args.load_slot {
            Some(name) => runsave::read_slot(&d, name),
            None => runsave::read(&d),
        })
    } else {
        None
    };
    if let Some((r, bp)) = &loaded {
        args.start_wave = r.wave;
        args.difficulty = pixbots_sim::Difficulty::ALL[r.difficulty.min(pixbots_sim::Difficulty::ALL.len() - 1)];
        args.build = Some(bp.to_string_lossy().to_string());
        args.new_game = false;
        args.wave = false;
        println!("[save] loading the saved run: wave {}, score {}, {} lives", r.wave, r.score, r.lives);
    } else if args.continue_run {
        eprintln!("[save] there is no saved run to load");
    }
    // LAN servers run without a window (lan.rs). Here, after the tables and mods are in: a server must play by the same numbers as its
    // clients (the sim's fingerprint, which the server checks, covers them)
    if lan::headless(&std::env::args().collect::<Vec<_>>()) {
        return;
    }
    let el = EventLoop::new().expect("event loop");
    el.set_control_flow(ControlFlow::Poll);
    let mut app = App::new(args);
    if let Some((r, _)) = loaded {
        app.world.restore_progress(r.score, r.lives);
        *app.world.haul_mut() = runsave::to_haul(&r);
        if let (Some((_, st)), Some(saved)) = (app.story.as_mut(), r.story) {
            *st = saved;
        }
        app.story_wave = r.story_wave;
        app.toasts.push((format!("LOADED: WAVE {}", r.wave), 3, 0.0));
    }
    el.run_app(&mut app).expect("run");
}

/// Which way the pointer at `p` scrolls the commander's view: -1, 0 or 1 on each axis, from a few pixels at the window's edges.
fn edge_scroll(p: [f32; 2], size: (u32, u32)) -> [f32; 2] {
    const EDGE: f32 = 8.0;
    let axis = |v: f32, len: u32| {
        if v <= EDGE {
            -1.0
        } else if v >= len as f32 - 1.0 - EDGE {
            1.0
        } else {
            0.0
        }
    };
    [axis(p[0], size.0), axis(p[1], size.1)]
}

#[cfg(test)]
mod debug_part_tests {
    #[test]
    fn the_edges_of_the_window_scroll_the_view_and_the_middle_does_not() {
        assert_eq!(super::edge_scroll([640.0, 360.0], (1280, 720)), [0.0, 0.0]);
        assert_eq!(super::edge_scroll([1.0, 360.0], (1280, 720)), [-1.0, 0.0]);
        assert_eq!(super::edge_scroll([1279.0, 719.0], (1280, 720)), [1.0, 1.0]);
    }

    use super::*;

    #[test]
    fn the_chooser_steps_through_any_then_each_then_round() {
        let mut c = None;
        let mut seen = Vec::new();
        for _ in 0..9 {
            c = step_choice(c, 8, true);
            seen.push(c);
        }
        assert_eq!(seen, vec![Some(0), Some(1), Some(2), Some(3), Some(4), Some(5), Some(6), Some(7), None]);
        assert_eq!(step_choice(None, 8, false), Some(7));
        assert_eq!(step_choice(Some(0), 8, false), None);
        assert_eq!(step_choice(Some(5), 8, false), Some(4));
    }

    #[test]
    fn a_chosen_maker_and_slot_make_exactly_that_component_and_any_leaves_it_to_the_seed() {
        for maker in 0..8 {
            for slot in 0..DEBUG_SLOTS.len() {
                let d = debug_component(0xDEAD_BEEF, 3, (Some(maker), Some(slot)));
                assert_eq!((d.maker(), d.slot, d.rarity), (maker, DEBUG_SLOTS[slot], 3));
                let part = pixbots_build::partgen::generate(pixbots_build::partgen::slot_of_drop(d.slot).unwrap(), d.rarity, d.maker(), d.seed).unwrap();
                assert!(part.name.starts_with(pixbots_build::partgen::MAKER_NAMES[maker]), "{}", part.name);
            }
        }
        let any = debug_component(0x0003_0A00, 1, (None, None));
        assert_eq!((any.maker(), any.seed), (3, 0x0003_0A00));
    }

    #[test]
    fn every_found_component_slot_turns_up_in_the_parts_list_on_its_own_tab() {
        let mut haul = pixbots_sim::Haul::default();
        for slot in DEBUG_SLOTS {
            haul.parts.push(pixbots_sim::ComponentDrop { slot, rarity: 2, seed: 0x0001_0000 * slot as u32, prefix: "Debug", kit: 0 });
        }
        let list = App::read_library(&haul, &Default::default());
        let found: Vec<_> = list.iter().filter(|c| c.found.is_some()).collect();
        assert_eq!(found.len(), 7, "all seven came through");
        let slots: Vec<_> = found.iter().map(|c| c.part.slot).collect();
        use pixbots_build::model::BodySlot::*;
        assert_eq!(slots, vec![Torso, LeftArm, RightArm, LeftLeg, RightLeg, Head, Backpack]);
    }

    #[test]
    fn the_shop_lists_its_components_on_the_right_tabs_marks_what_you_own_and_prices_follow_value() {
        use pixbots_build::model::BodySlot::*;
        let none = std::collections::HashSet::new();
        let list = App::read_library(&pixbots_sim::Haul::default(), &none);
        let shop = |slot| list.iter().filter(|c| c.shop.is_some() && c.part.slot == slot).count();
        assert_eq!(shop(Backpack), 4, "four backpacks");
        assert_eq!(shop(LeftArm), 3 + 2, "three arm packs and two single left arms");
        assert_eq!(shop(RightArm), 3 + 1);
        assert_eq!(shop(Torso), 0);
        let cost = |id: &str| list.iter().find_map(|c| c.shop.as_ref().filter(|b| b.id == id)).unwrap().cost;
        assert!(cost("bulwark_pack") > cost("medic_pack") && cost("medic_pack") > cost("siege_arms") && cost("siege_arms") > cost("rapid_arm"));
        let owned: std::collections::HashSet<String> = ["medic_pack".to_string()].into();
        let list = App::read_library(&pixbots_sim::Haul::default(), &owned);
        let medic = list.iter().find(|c| c.shop.as_ref().is_some_and(|b| b.id == "medic_pack")).unwrap();
        assert!(medic.shop.as_ref().unwrap().owned && medic.label.contains("OWNED"));
    }
}
