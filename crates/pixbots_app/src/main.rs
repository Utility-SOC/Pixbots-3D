//! Pixbots-3D app shell (P0): GL 4.2 core window, fixed-tick sim behind the local transport, action map,
//! frame/tick stats and the DebugRoom-style report.
//!
//! Usage: pixbots [--build NAME|PATH] [--garage] [--hud amber|green] [--tables NxM] [--map l] [--enemies N] [--optics 1.5|2.5|4|8] [--jet] [--topple] [--loot-demo] [--no-editor] [--no-learn] [--no-packets] [--kit MAKER] [--enemy-kit MAKER] [--mute] [--garage-script STEPS] [--terrain FAMILY] [--nests N] [--story] [--story-at WAVE] [--story-beat WAVE] [--difficulty easy|medium|spicy-medium|hard|spicy-hard|why] [--hp-cap X] [--cat] [--cat-now] [--cat-skip SECONDS] [--cat-play SECONDS] [--shelves|--no-shelves] [--stock farsight=0.2,aegis=1] [--stock-wave N] [--shot OUT.ppm] [--seconds N] [--no-vsync] [--warmup N] [--report PATH]
//!        pixbots --sim-bench [--players N] [--ticks N]     (no window, no GPU)
//!        pixbots --calibrate                               (print canary ms, to set CAL_REF_MS)

mod actions;
mod playsession;
mod audio;
mod cast;
mod codex;
mod manual;
mod modes;
mod font;
mod daily;
mod drivezoom;
mod draft;
mod builder;
mod sculpt;
mod lan;
mod training;
mod gamepad;
mod archenemy;
mod crash;
mod kpi;
mod masochism;
mod savever;
mod tournament;
mod enemies;
mod dronemodels;
mod feel;
mod chatter;
mod post;
mod vehiclemodels;
mod effects;
mod flat;
mod garage;
mod warroom;
mod telemetry;
mod hud;
mod menu;
mod newgame;
mod photo;
mod range;
mod scenery;
mod renderer;
mod reps;
mod shelves;
mod shotmodels;
mod stage;
mod stats;
mod terrain_art;
mod sandbox;
mod rivals;
mod runsave;
mod scenario;
mod shots;
mod ticker;
use effects::Effects;
use hud::HudTheme;

use actions::{Action, Bindings, HeldActions};
use glow::HasContext;
use glutin::config::ConfigTemplateBuilder;
use glutin::context::{ContextApi, ContextAttributesBuilder, GlProfile, NotCurrentGlContext, PossiblyCurrentContext, Version};
use glutin::display::{GetGlDisplay, GlDisplay};
use glutin::surface::{GlSurface, Surface, SwapInterval, WindowSurface};
use glutin_winit::{DisplayBuilder, GlWindow};
use pixbots_sim::command::{BTN_FIRE_1, BTN_FIRE_2, BTN_FIRE_MODE, BTN_GROUP_NEXT, BTN_GROUP_PREV, BTN_JUMPJET, BTN_BRAKE};
use pixbots_sim::transport::{local_pair, ClientTransport, LocalClient, LocalServer, ServerTransport};
use pixbots_sim::{PlayerCommand, World, TICK_HZ};
use renderer::{BotDraw, CamMode, GpuBot, Renderer, View};
use std::collections::{HashMap, HashSet};
use stats::FrameStats;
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

struct Args {
    /// `--cam-zoom X`: the outside cameras' distance, as a multiple of the standard one (0.45 to 2).
    cam_zoom: Option<f32>,
    seconds: Option<f32>,
    vsync: bool,
    warmup: usize,
    report: Option<String>,
    sim_bench: bool,
    /// With --sim-bench: run the game's own configuration (P1.2).
    game_config: bool,
    /// `--puzzle N`: routing puzzle number N (config/puzzles, 1-based) in the garage, with its stock in the haul (P3.3).
    puzzle: Option<usize>,
    /// `--terrain-file PATH`: play on a hand-made table (`config/terrain/*.json`, the modtool's Terrain tab).
    terrain_file: Option<String>,
    /// `--validate-mods`: load every mod, print every problem with its file, exit.
    validate_mods: bool,
    /// `--kpi-bench`: the AI flies `--build` through `--kpi-waves` waves and one KPI_SUMMARY line is printed (P2.1).
    kpi_bench: bool,
    /// `--play-session`: no window; play the game one JSON line at a time on stdin and stdout (for coding agents; `playsession.rs`).
    play_session: bool,
    /// `--headless-gl`: render with no window (EGL, no surface) into the screenshot framebuffer; needs `--shot` (`create_gl_headless`).
    headless_gl: bool,
    /// `--kpi-learn N`: the learning test (L5): N runs of `--kpi-waves` waves against one learning director; wave 1's damage per run.
    kpi_learn: u32,
    /// `--kpi-counters`: each learned counter forced onto every enemy on its own, against the same autopilot (which counters bite).
    kpi_counters: bool,
    /// `--size WxH`: the window's size (1280x720 by default; store captures use 1920x1080).
    size: (u32, u32),
    /// `--fixed-fps N`: each frame advances 1/N s of game time (trailer capture).
    fixed_fps: Option<u32>,
    /// Enemy power follows the player's (P2.3). Off until you have seen the KPI report.
    power_scaling: bool,
    /// Heat (P3.6, docs/HEAT.md): a part whose guns make more heat than it can shed vents and falls silent for two seconds.
    heat: bool,
    /// `--shake 0..1`: how much the camera shakes (the report's slider; 1 by default, 0 off). `--no-numbers` hides the damage numbers.
    shake: f32,
    /// `--lang CODE` plays in that language; `--lang-collect` notes every text that has no translation.
    lang: Option<String>,
    lang_collect: bool,
    numbers: bool,
    /// `--no-post` draws without post-processing; `--tilt` and `--bloom` set its tilt-shift and bloom strengths.
    post: bool,
    tilt: f32,
    bloom: f32,
    /// Samples a pixel for the scene while SMOOTH EDGES is on.
    samples: i32,
    /// `--vehicles`: tanks, gunships and fighter-bombers join the waves and bosses call in squadrons (the user, 2026-11-26).
    vehicles: bool,
    /// `--carrier-mode`: play as a Carrier in top-down strategic RTS view, launching and directing helicopters and fighter-bombers.
    carrier_mode: bool,
    carrier_duel: bool,
    /// Enemies take cover behind pieces and peek out (a game system).
    cover: bool,
    /// The per-run draft (`--draft`, a game system): after each wave cleared, keep one of three tiles (draft.rs).
    draft: bool,
    /// Cruel evolution (`--evolve`, a game system): the director breeds squad genomes (where they come from, their range) against you.
    evolve: bool,
    /// `--powerups`: enemies drop power-ups, held until the end of each five-wave block (G uses one, 5 picks the next).
    powerups: bool,
    /// `--masochism N`: the first N opt-in difficulty steps (clamped to what the maker has unlocked; see masochism.rs).
    masochism: u8,
    /// Every enemy component and tile Mythic, with a late wave's routing stock (the Heartwood testbed's opposition).
    mythic_enemies: bool,
    kpi_waves: u32,
    /// A boss every fifth wave (P3.2; the user, 2026-12-15: "five levels"): huge, tough, with support bots from wave 50. On by default (`--no-bosses`).
    bosses: bool,
    calibrate: bool,
    build: Option<String>,
    start_garage: bool,
    shot: Option<String>,
    orbit: f32,
    sens: f32,
    cam: u32,
    zoomed: bool,
    fire: bool,
    jet: bool,
    topple: bool,
    loot_demo: bool,
    /// The arc-one story: beats queue as waves clear and play when you leave the garage. --story-at N shows the world as it is at wave N.
    story: bool,
    /// `--no-story`: play without the story beats (they are on by default in a normal run).
    no_story: bool,
    story_at: u32,
    /// `--share`: print the share code of the loaded build at startup.
    share: bool,
    /// `--graft CODE` (repeatable): part codes (PXP1-...) swapped into the loaded build, each into its own slot.
    graft: Vec<String>,
    /// `--garage-3d`: start with the plates laid out in the world instead of the flat garage screen (the ` key switches).
    garage_3d: bool,
    /// `--no-zones`: no capture rings (the default game has them from wave 2).
    no_zones: bool,
    /// `--extract-in SECONDS`: shorten the extraction countdown (screenshots).
    extract_in: Option<f32>,
    /// `--range`: run the Test Range on the build at start and print the damage per second.
    range: bool,
    /// `--vent-in SECONDS`: the ground vents warn after this long (screenshots).
    vent_in: Option<f32>,
    /// `--bench-wave` with `--sim-bench`: the one-player scenario that runs waves with capture rings (its own perf baseline).
    bench_wave: bool,
    /// `--start-wave N`: begin at wave N (screenshots and testing).
    start_wave: u32,
    /// `--popup Q,R`: open the settings popup of that torso hex on the flat garage screen at start (for screenshots); `--search TEXT` fills the haul search box.
    popup: Option<(i32, i32)>,
    /// `--codex`: open the Synergy Codex on the flat garage screen at start (screenshots).
    codex: bool,
    /// `--manual-page N`: open the Field Manual on page N (0 first; screenshots).
    manual_page: usize,
    /// `--parts`: open the parts browser on the flat garage screen at start (screenshots).
    parts: bool,
    /// `--groups`: open the fire groups panel on the flat garage screen at start (screenshots).
    groups: bool,
    /// `--weapons`: open the weapons screen on the flat garage at start (screenshots).
    weapons: bool,
    /// `--championship N`: start at wave 25 x N, clear it at once and open tournament N (screenshots and testing).
    championship: Option<u32>,
    /// `--championship-auto`: press Enter on the board by itself (testing the whole flow unattended).
    championship_auto: bool,
    /// `--garage-between-waves`: the old flow, back to the garage after every wave (continuous waves are the default).
    garage_between: bool,
    /// `--dial N`: with --weapons, open the aim dial on weapon N (screenshots).
    dial: Option<usize>,
    /// `--seed N` plays the table of that seed; `--daily` plays today's (the date picks the seed).
    seed: Option<u64>,
    daily: bool,
    /// `--menu pause|settings|keys`: open the pause menu on that page at start (screenshots).
    menu: Option<String>,
    search: Option<String>,
    /// `--terrain-budget low|medium|high|ultra|N`: how much terrain a map carries and how big a nest swarm may grow (default 1).
    terrain_budget: pixbots_sim::TerrainBudget,
    /// `--enemy-wave N`: build the enemy roster as it is in wave N (packet mode), to look at late enemies without playing there.
    enemy_wave: u32,
    /// Play one story beat's cinematic at start (for review shots): --story-beat WAVE.
    story_beat: u32,
    /// Game features the story may teach (`--story-features all|paint_shop,black_market,...`); a scene that needs one that is not on shows its note instead.
    story_features: Option<String>,
    /// Major Tom's table visits: on with --story or --cat; --cat-now has him land at the first wave (for a look).
    cat: bool,
    cat_now: bool,
    /// Debug: Major Tom arrives already hostile (implies --cat-now).
    cat_angry: bool,
    /// The garage editor: place, lift, turn and configure tiles from the haul, with the energy view (garage.rs). On by default (approved 2026-11-21); `--no-editor` turns it off.
    editor: bool,
    /// The War Room: waves are planned by the director from what it has learned about you (learned.json), and V opens it in the garage. On by default; `--no-learn` turns it off.
    learn: bool,
    /// Debug: start every wave as soon as the garage is ready (for headless runs of many waves).
    auto_waves: bool,
    /// Packet-driven weapons: every weapon mount fires the shot its energy makes (damage, element), holding fire sends weak shots while a charge meter
    /// fills, a full meter sends a full-damage shot; enemies fight the same way. On by default again, now with the `starter` build (two matched arms, straight shots); `--no-packets` brings back the four hand-made weapons.
    packets: bool,
    /// Debug: draw one character full-length at the player's spot (0 Frank, 1 to 7 the makers' reps in wall-ad order, 8 Major Tom, 9 Tom provoked, `all` for everyone in a row) for screenshots.
    lineup: Option<usize>,
    /// `--fx-demo vortex|lightning|jammer|cloak|smoke`: stage one effect for screenshots.
    fx_demo: Option<u8>,
    /// A maker's decorative body kit on your bot / on every enemy: aegis, farsight, velocity, keeneye, prime, shadow, gridwork, heartwood (smooth shells, no effect on play).
    kit: Option<String>,
    /// `--drones quad,recon,chinook` (or `all`): companion drones fly with the player (off by default).
    drones: Option<String>,
    /// `--paint main,limbs,trim` (pot ids) wears a scheme free; `--money N` sets the wallet; `--paint-shop` opens the shop before wave 20.
    paint: Option<String>,
    money: Option<u32>,
    paint_shop: bool,
    enemy_kit: Option<String>,
    /// No sound (a screenshot or a benchmark run is always silent).
    mute: bool,
    /// Open the War Room on this tab (1-3) at start, for screenshots.
    warroom_tab: Option<usize>,
    /// A garage script (see garage.rs) run once at start, for screenshots and tests. Implies --editor.
    garage_script: Option<String>,
    cat_skip: f32,
    /// Debug: the cat has just killed enemy 1 and has been playing with it for this many seconds (for screenshots).
    cat_play: Option<f32>,
    /// Show the vendors' stocked bays on the shop walls (on by default in the shop rooms; `--no-shelves` for the old plain shelving); `--stock` forces levels,
    /// `--stock-wave` looks at another wave.
    shelves: bool,
    stock: Option<String>,
    stock_wave: Option<u32>,
    /// Difficulty tier (easy|medium|spicy-medium|hard|spicy-hard|why; spicy = enemy tiles one rarity higher) and the cap on enemy hit point growth (1 = off; the default game is unchanged).
    difficulty: pixbots_sim::Difficulty,
    hp_cap: f32,
    /// Terrain family (see pixbots_sim::recipes) and nests per table.
    terrain: pixbots_sim::recipes::Family,
    /// Let the table change with the waves (`config/tables/stages.json`) in a run that would not otherwise (a screenshot or a timed run).
    stage_plan: bool,
    nests: usize,
    look_enemy: bool,
    optics: pixbots3d_core::OpticsTier,
    wave: bool,
    tables: (u32, u32),
    /// Use the L-shaped map (two tables side by side and one turned onto the end) instead of a grid.
    map_l: bool,
    /// Frank's tips (variants): --frank a|b loads config/frank_lines_<a|b>.json; tips appear as sticky notes. Y asks for one, U stamps the last topic "I know this".
    frank: Option<String>,
    /// With --frank, play Frank's first-garage scene (config/cutscenes/frank_garage_<voice>.json) before the garage opens.
    intro: bool,
    /// Start the garage cursor at this offset (pixels from the screen centre); for screenshots of the inspector.
    garage_cursor: Option<[f32; 2]>,
    /// Play a cutscene file (Pixbots-G scene JSON, plus optional `shot`): --cutscene PATH [--cutscene-at SECONDS to skip ahead, for screenshots].
    cutscene: Option<String>,
    cutscene_at: f32,
    /// The player's Voxelbots shape and look (see pixbots_build::shapes): --shape standard|knight|grunt|hulk|titan|skirmisher|brawler|nova, --look plain|pins|clay.
    shape: String,
    look: pixbots_build::Look,
    /// Hold the garage roll at this unrolled amount (0 = mech, 1 = flat plates) instead of animating; for screenshots.
    garage_u: Option<f32>,
    /// Terrain theme and room variants (see scenery.rs): --theme mat|felt|dungeon|gothic|scifi|city|dust, --room none|shop|rails|corner.
    /// `--theme` and `--room` override the stage's look; left alone they come from the stage of the terrain family (`stage.rs`).
    theme: Option<scenery::Theme>,
    room: Option<scenery::Room>,
    /// A bare launch (no switches) or `--new-game` starts at the title screen: Frank's welcome, then you pick your maker and first bot.
    new_game: bool,
    /// `--new-game-at maker|build`: open the flow on a later screen (screenshots).
    new_game_at: Option<String>,
    /// `--new-game-keys enter,skip,down,enter,enter`: press these keys in the new-game flow at the first frame (`skip` ends Frank's welcome), for checking the flow end to end.
    new_game_keys: Option<String>,
    /// `--tournament`: play the stage in its specialist tournament room (farm, crypt, skyline) instead of the shop.
    tournament: bool,
    /// Enemies in every wave (demo default 1); 0 restores the growing waves.
    enemies: usize,
    /// `--enemies N` was given (otherwise a normal run uses the game's wave sizes).
    enemies_set: bool,
    burst: u32,
    /// Take the screenshot (or start the burst) once this many seconds of game time have run (`--shot-at`); None: about 0.6 s after launch.
    shot_at: Option<f32>,
    /// A scenario script (`--scenario "STEPS"` or a file): see `scenario.rs`.
    scenario: Option<String>,
    /// Pick up a saved run (`--continue`: the newest; `--load NAME`: that one; what LOAD starts): see `runsave.rs`.
    continue_run: bool,
    load_slot: Option<String>,
    /// Space burst frames by game seconds instead of frames (`--burst-every`).
    burst_every: Option<f32>,
    span: u32,
    free: Option<[f32; 3]>,
    aim_pitch: f32,
    hud_theme: HudTheme,
    players: usize,
    ticks: u32,
    /// `--lesson ID`: play that Training lesson (training.rs); its switches are spliced in after it.
    lesson: Option<String>,
    /// `--training`: open the title at the Training list.
    training: bool,
    /// `--connect HOST[:PORT]` or `--connect lan`: play a LAN match (lan.rs).
    /// `--mode SLUG`: play a game mode against CPU bots.
    mode: Option<String>,
    connect: Option<String>,
    /// `--player-name NAME`: the name other players see.
    player_name: Option<String>,
    /// `--host`: run a LAN server inside the game and join it (the server options of `--server` apply).
    host: bool,
}

/// Where a lesson's counts started (the first frame of the lesson).
struct LessonBase {
    kills: u32,
    fire: (u8, pixbots_sim::weapons::FireMode),
    edits: usize,
    last: [f32; 3],
    build: Option<pixbots_build::model::Build>,
}

/// Splice a lesson's own switches in after `--lesson ID` (and keep the story out of it).
fn with_lesson_args(argv: Vec<String>) -> Vec<String> {
    let Some(i) = argv.iter().position(|a| a == "--lesson") else { return argv };
    let Some(id) = argv.get(i + 1).cloned() else { return argv };
    let course = training::Course::load();
    let Some(l) = course.lesson(&id) else {
        eprintln!("[training] no lesson called {id}");
        return argv;
    };
    let mut out = argv[..i + 2].to_vec();
    out.push("--no-story".into());
    out.extend(l.args.iter().cloned());
    out.extend(argv[i + 2..].iter().cloned());
    out
}

fn parse_args() -> Args {
    let mut a = Args { cam_zoom: None, seconds: None, vsync: true, warmup: 120, report: None, sim_bench: false, game_config: false, puzzle: None, terrain_file: None, validate_mods: false, kpi_bench: false, play_session: false, headless_gl: false, kpi_learn: 0, kpi_counters: false, size: (1280, 720), fixed_fps: None, power_scaling: false, heat: false, vehicles: false, carrier_mode: false, carrier_duel: false, cover: false, draft: false, evolve: false, powerups: false, shake: 1.0, lang: None, lang_collect: false, numbers: true, post: true, tilt: 0.7, bloom: 0.35, samples: 2, masochism: 0, mythic_enemies: false, kpi_waves: 10, bosses: false, calibrate: false, build: None, start_garage: false, shot: None, orbit: 0.0, sens: DEFAULT_SENS, cam: 0, zoomed: false, fire: false, jet: false, topple: false, loot_demo: false, story: false, no_story: false, story_at: 0, share: false, graft: Vec::new(), garage_3d: false, no_zones: false, extract_in: None, range: false, vent_in: None, bench_wave: false, start_wave: 1, popup: None, codex: false, manual_page: 0, parts: false, groups: false, weapons: false, championship: None, championship_auto: false, garage_between: false, dial: None, seed: None, daily: false, menu: None, search: None, terrain_budget: pixbots_sim::TerrainBudget::default(), enemy_wave: 1, story_beat: 0, story_features: None, cat: false, cat_now: false, cat_angry: false, editor: true, learn: true, auto_waves: false, packets: true, lineup: None, fx_demo: None, kit: None, drones: None, paint: None, money: None, paint_shop: false, enemy_kit: None, mute: false, warroom_tab: None, garage_script: None, cat_skip: 0.0, cat_play: None, shelves: true, stock: None, stock_wave: None, difficulty: pixbots_sim::Difficulty::Medium, hp_cap: 10_000.0, terrain: pixbots_sim::recipes::Family::Mat, nests: 0, look_enemy: false, optics: pixbots3d_core::OpticsTier::default(), wave: false, tables: (1, 1), map_l: false, frank: None, intro: false, garage_cursor: None, cutscene: None, cutscene_at: 0.0, shape: "standard".to_string(), look: pixbots_build::Look::Plain, garage_u: None, theme: None, room: None, tournament: false, stage_plan: false, new_game: false, new_game_at: None, new_game_keys: None, enemies: 1, enemies_set: false, burst: 0, shot_at: None, scenario: None, continue_run: false, load_slot: None, burst_every: None, span: 15, free: None, aim_pitch: 0.0, hud_theme: HudTheme::Amber, players: 64, ticks: 20_000, lesson: None, training: false, connect: None, player_name: None, host: false, mode: None };
    a.new_game = std::env::args().count() == 1; // a bare launch is a player's: start at the title
    let mut retail = false;
    // the game systems a player gets by default (the user, 2026-11-27: "turn all features on, by default"); `--no-NAME` turns one off, `--classic` all
    let mut systems_off: Vec<String> = Vec::new();
    let bare = a.new_game;
    let mut it = with_lesson_args(std::env::args().skip(1).collect()).into_iter();
    while let Some(s) = it.next() {
        match s.as_str() {
            "--seconds" => a.seconds = it.next().and_then(|v| v.parse().ok()),
            "--no-vsync" => a.vsync = false,
            "--warmup" => a.warmup = it.next().and_then(|v| v.parse().ok()).unwrap_or(120),
            "--report" => a.report = it.next(),
            "--sim-bench" => a.sim_bench = true,
            "--game-config" => a.game_config = true,
            "--puzzle" => a.puzzle = it.next().and_then(|v| v.parse().ok()),
            "--terrain-file" => a.terrain_file = it.next(),
            "--validate-mods" => a.validate_mods = true,
            "--bosses" => a.bosses = true,
            "--soft-damage" => pixbots_build::shots::SOFT_DAMAGE_K.store(800, std::sync::atomic::Ordering::Relaxed), // P2.2 option B (off until you have seen the KPI report)
            "--kpi-bench" => a.kpi_bench = true,
            "--play-session" => a.play_session = true,
            "--headless-gl" => a.headless_gl = true,
            "--kpi-plain" => kpi::SMART_AI.store(false, std::sync::atomic::Ordering::Relaxed),
            "--kpi-counters" => a.kpi_counters = true,
            "--ui-scale" => {
                if let Some(x) = it.next().and_then(|v| v.parse::<f32>().ok()).filter(|x| x.is_finite()) {
                    hud::UI_SCALE_USER.store(x.clamp(0.5, 2.5).to_bits(), std::sync::atomic::Ordering::Relaxed);
                }
            }
            "--fixed-fps" => a.fixed_fps = it.next().and_then(|v| v.parse::<u32>().ok()).filter(|f| (1..=240).contains(f)),
            "--size" => {
                if let Some((w, h)) = it.next().and_then(|v| v.split_once('x').and_then(|(w, h)| Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?)))) {
                    a.size = (w.clamp(320, 7680), h.clamp(240, 4320));
                }
            }
            "--kpi-style" => {
                let v = it.next().unwrap_or_default();
                match kpi::STYLES.iter().position(|s| *s == v) {
                    Some(k) => kpi::STYLE.store(k as u8, std::sync::atomic::Ordering::Relaxed),
                    None => eprintln!("unknown --kpi-style {v:?}; use {}", kpi::STYLES.join(", ")),
                }
            }
            "--kpi-learn" => a.kpi_learn = it.next().and_then(|v| v.parse().ok()).unwrap_or(5),
            "--power-scaling" => a.power_scaling = true,
            "--heat" => a.heat = true,
            "--vehicles" => a.vehicles = true,
            "--carrier-mode" | "--carrier" => {
                a.carrier_mode = true;
                a.vehicles = true;
            }
            "--carrier-duel" => {
                a.carrier_mode = true;
                a.carrier_duel = true;
                a.vehicles = true;
            }
            "--cover" => a.cover = true,
            "--draft" => a.draft = true,
            "--fullscreen" => {} // read when the window opens
            "--lesson" => a.lesson = it.next(),
            "--connect" => a.connect = it.next(),
            "--player-name" => a.player_name = it.next(),
            "--host" => a.host = true,
            "--mode" => a.mode = it.next(),
            "--training" => {
                a.training = true;
                a.new_game = true;
            }
            "--evolve" => a.evolve = true,
            "--lang" => a.lang = it.next(),
            "--lang-collect" => a.lang_collect = true,
            "--shake" => a.shake = it.next().and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0).clamp(0.0, 1.0),
            "--no-numbers" => a.numbers = false,
            "--no-post" => a.post = false,
            "--tilt" => a.tilt = it.next().and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.7).clamp(0.0, 1.0),
            "--samples" => a.samples = it.next().and_then(|v| v.parse::<i32>().ok()).unwrap_or(2).clamp(1, 8),
            "--bloom" => a.bloom = it.next().and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.35).clamp(0.0, 2.0),
            "--powerups" => a.powerups = true,
            "--masochism" => a.masochism = it.next().and_then(|v| v.parse().ok()).unwrap_or(1).min(masochism::MAX_LEVEL),
            "--mythic-enemies" => a.mythic_enemies = true,
            "--kpi-waves" => a.kpi_waves = it.next().and_then(|v| v.parse().ok()).unwrap_or(10),
            "--calibrate" => a.calibrate = true,
            "--build" => a.build = it.next(),
            "--share" => a.share = true,
            "--garage-3d" => a.garage_3d = true,
            "--no-zones" => a.no_zones = true,
            "--vent-in" => a.vent_in = it.next().and_then(|v| v.parse().ok()),
            "--codex" => a.codex = true,
            "--manual-page" => {
                a.codex = true;
                a.manual_page = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);
            }
            "--parts" => a.parts = true,
            "--groups" => a.groups = true,
            "--weapons" => a.weapons = true,
            "--championship-auto" => a.championship_auto = true,
            "--championship" => {
                let n = it.next().and_then(|v| v.parse::<u32>().ok()).unwrap_or(1).max(1);
                a.championship = Some(n);
                a.start_wave = 25 * n;
                a.wave = true;
            }
            "--no-story" => a.no_story = true,
            "--retail" => retail = true,
            "--classic" => systems_off.extend(DEFAULT_SYSTEMS.iter().map(|s| s.to_string())),
            no if no.starts_with("--no-") && DEFAULT_SYSTEMS.contains(&&no[5..]) => systems_off.push(no[5..].to_string()),
            "--procedural-enemies" => enemies::PROCEDURAL.store(1, std::sync::atomic::Ordering::Relaxed), // the roster's designs from the generator, not config/enemies
            "--garage-between-waves" => a.garage_between = true,
            "--dial" => a.dial = it.next().and_then(|v| v.parse().ok()),
            "--seed" => a.seed = it.next().and_then(|v| v.parse().ok()),
            "--daily" => a.daily = true,
            "--menu" => a.menu = it.next(),
            "--range" => a.range = true,
            "--extract-in" => a.extract_in = it.next().and_then(|v| v.parse().ok()),
            "--bench-wave" => a.bench_wave = true,
            "--start-wave" => a.start_wave = it.next().and_then(|v| v.parse().ok()).unwrap_or(1),
            "--popup" => a.popup = it.next().and_then(|v| v.split_once(',').and_then(|(q, r)| Some((q.parse().ok()?, r.parse().ok()?)))),
            "--search" => a.search = it.next(),
            "--graft" => a.graft.extend(it.next()),
            "--terrain-budget" => a.terrain_budget = it.next().and_then(|v| pixbots_sim::TerrainBudget::parse(&v)).unwrap_or_default(),
            "--garage" => a.start_garage = true,
            "--editor" => a.editor = true,
            "--no-editor" => a.editor = false,
            "--learn" => a.learn = true,
            "--no-learn" => a.learn = false,
            "--no-packets" => a.packets = false,
            "--auto-waves" => a.auto_waves = true,
            "--packets" => a.packets = true,
            "--mute" => a.mute = true,
            "--real-save" | "--copy-save" => {} // read by `sandbox` before anything else
            "--continue" => {
                a.continue_run = true;
                retail = true; // a loaded run is a player's run
            }
            "--load" => {
                a.load_slot = it.next();
                a.continue_run = true;
                retail = true;
            }
            "--kit" => a.kit = it.next(),
            "--drones" => a.drones = it.next(),
            "--paint" => a.paint = it.next(),
            "--money" => a.money = it.next().and_then(|v| v.parse().ok()),
            "--paint-shop" => a.paint_shop = true,
            "--enemy-kit" => a.enemy_kit = it.next(),
            "--fx-demo" => a.fx_demo = it.next().and_then(|v| match v.as_str() { "vortex" => Some(1), "lightning" => Some(2), "jammer" => Some(3), "cloak" => Some(4), "smoke" => Some(5), "dome" => Some(6), "vehicles" => Some(7), "lance" => Some(8), "stealth" => Some(9), _ => None }),
            "--lineup" => a.lineup = it.next().and_then(|v| if v == "all" { Some(99) } else if v == "cast" { Some(98) } else if v == "shots" { Some(97) } else if v == "drones" { Some(96) } else if v == "vehicles" { Some(95) } else if v == "fleet" { Some(94) } else if let Some(id) = v.strip_prefix("kid:") { cast::Person::parse(id).and_then(|p| cast::Person::ALL.iter().position(|q| *q == p)).map(|i| 100 + i) } else { v.parse().ok() }),
            "--warroom-tab" => {
                a.warroom_tab = it.next().and_then(|v| v.parse::<usize>().ok()).map(|t| t.clamp(1, 3) - 1);
                a.learn = true;
                a.start_garage = true;
            }
            "--garage-script" => {
                a.garage_script = it.next();
                a.editor = true;
                a.start_garage = true;
            }
            "--shot" => a.shot = it.next(),
            "--cam-zoom" => a.cam_zoom = it.next().and_then(|v| v.parse().ok()),
            "--sens" => a.sens = it.next().and_then(|v| v.parse().ok()).unwrap_or(DEFAULT_SENS),
            "--cam" => a.cam = it.next().and_then(|v| v.parse().ok()).unwrap_or(0),
            "--zoomed" => a.zoomed = true,
            "--fire" => a.fire = true,
            "--wave" => a.wave = true,
            "--enemy-wave" => a.enemy_wave = it.next().and_then(|v| v.parse().ok()).unwrap_or(1),
            "--jet" => a.jet = true,
            "--topple" => a.topple = true,
            "--loot-demo" => a.loot_demo = true,
            "--story" => a.story = true,
            "--difficulty" => {
                let v = it.next().unwrap_or_default();
                a.difficulty = pixbots_sim::Difficulty::parse(&v).unwrap_or_else(|| {
                    eprintln!("unknown difficulty {v:?}; use casual, normal, hard or why");
                    std::process::exit(2)
                });
            }
            "--hp-cap" => a.hp_cap = it.next().and_then(|v| v.parse().ok()).unwrap_or(1.0),
            "--cat" => a.cat = true,
            "--cat-now" => {
                a.cat = true;
                a.cat_now = true;
            }
            "--cat-angry" => {
                a.cat = true;
                a.cat_now = true;
                a.cat_angry = true;
            }
            "--cat-play" => {
                a.cat_now = true;
                a.cat_angry = true;
                a.cat_play = Some(it.next().and_then(|v| v.parse().ok()).unwrap_or(0.0));
            }
            "--cat-skip" => a.cat_skip = it.next().and_then(|v| v.parse().ok()).unwrap_or(0.0),
            "--story-features" => a.story_features = it.next(),
            "--story-beat" => {
                a.story = true;
                a.story_beat = it.next().and_then(|v| v.parse().ok()).unwrap_or(25);
                a.story_at = a.story_beat;
            }
            "--story-at" => {
                a.story = true;
                a.story_at = it.next().and_then(|v| v.parse().ok()).unwrap_or(1);
            }
            "--terrain" => {
                let v = it.next().unwrap_or_default();
                a.terrain = pixbots_sim::recipes::Family::parse(&v).unwrap_or_else(|| {
                    eprintln!("unknown terrain family {v:?}; use one of: mat farmland industrial gothic desert wetland forest cavern hyper city fort canyon wizard megacity crash aftermath");
                    std::process::exit(2)
                });
            }
            "--nests" => a.nests = it.next().and_then(|v| v.parse().ok()).unwrap_or(1),
            "--look-enemy" => a.look_enemy = true,
            "--optics" => a.optics = it.next().as_deref().and_then(pixbots3d_core::OpticsTier::parse).unwrap_or_default(),
            "--garage-cursor" => {
                let v: Vec<f32> = it.next().unwrap_or_default().split(',').filter_map(|x| x.parse().ok()).collect();
                if v.len() == 2 {
                    a.garage_cursor = Some([v[0], v[1]]);
                }
            }
            "--frank" => a.frank = it.next(),
            "--intro" => a.intro = true,
            "--cutscene" => a.cutscene = it.next(),
            "--cutscene-at" => a.cutscene_at = it.next().and_then(|v| v.parse().ok()).unwrap_or(0.0),
            "--shape" => a.shape = it.next().unwrap_or_default(),
            "--look" => a.look = it.next().as_deref().and_then(pixbots_build::shapes::parse_look).unwrap_or(pixbots_build::Look::Plain),
            "--garage-u" => a.garage_u = it.next().and_then(|v| v.parse().ok()),
            "--theme" => a.theme = it.next().as_deref().and_then(scenery::Theme::parse),
            "--shelves" => a.shelves = true,
            "--no-shelves" => a.shelves = false,
            "--stock" => {
                a.shelves = true;
                a.stock = it.next();
            }
            "--stock-wave" => a.stock_wave = it.next().and_then(|v| v.parse().ok()),
            "--tournament" => a.tournament = true,
            "--stage-plan" => a.stage_plan = true,
            "--new-game" => a.new_game = true,
            "--new-game-keys" => {
                a.new_game = true;
                a.new_game_keys = it.next();
            }
            "--new-game-at" => {
                a.new_game = true;
                a.new_game_at = it.next();
            }
            "--room" => a.room = it.next().as_deref().and_then(scenery::Room::parse),
            "--map" => a.map_l = it.next().is_some_and(|m| m.eq_ignore_ascii_case("l")),
            "--enemies" => {
                a.enemies = it.next().and_then(|x| x.parse().ok()).unwrap_or(1);
                a.enemies_set = true;
            }
            "--tables" => {
                let v = it.next().unwrap_or_default();
                let mut p = v.split(['x', 'X']);
                a.tables = (p.next().and_then(|x| x.parse().ok()).unwrap_or(1), p.next().and_then(|x| x.parse().ok()).unwrap_or(1));
            }
            "--burst" => a.burst = it.next().and_then(|v| v.parse().ok()).unwrap_or(3),
            "--shot-at" => a.shot_at = it.next().and_then(|v| v.parse().ok()),
            "--scenario" => {
                a.scenario = it.next().map(|v| if std::path::Path::new(&v).is_file() { std::fs::read_to_string(&v).unwrap_or_default() } else { v });
                a.wave = true; // a scenario is about the fight: start wave 1 (or --start-wave) by itself
            }
            "--burst-every" => a.burst_every = it.next().and_then(|v| v.parse().ok()),
            "--span" => a.span = it.next().and_then(|v| v.parse().ok()).unwrap_or(15),
            "--free" => {
                let v: Vec<f32> = it.next().unwrap_or_default().split(',').filter_map(|x| x.parse().ok()).collect();
                if v.len() == 3 {
                    a.free = Some([v[0], v[1], v[2]]);
                }
            }
            "--aim-pitch" => a.aim_pitch = it.next().and_then(|v| v.parse().ok()).unwrap_or(0.0),
            "--hud" => a.hud_theme = it.next().as_deref().and_then(HudTheme::parse).unwrap_or(HudTheme::Amber),
            "--orbit" => a.orbit = it.next().and_then(|v| v.parse().ok()).unwrap_or(0.0),
            "--players" => a.players = it.next().and_then(|v| v.parse().ok()).unwrap_or(64),
            "--ticks" => a.ticks = it.next().and_then(|v| v.parse().ok()).unwrap_or(20_000),
            "--help" | "-h" => {
                println!("pixbots [--seconds N] [--no-vsync] [--warmup N] [--report PATH] | --sim-bench [--players N] [--ticks N] | --calibrate\n       looks: [--theme T] [--room R] [--shape S] [--look L] [--map l] [--tables NxM] [--enemies N]\n       terrain: [--terrain mat|farmland|industrial|gothic|desert|wetland|forest|cavern|hyper|city|fort|canyon|wizard|megacity|crash|aftermath] [--nests N]\n       garage: [--garage] [--editor] [--garage-script \"grant Amplifier 2; select Amplifier 2; place torso 1 -1; flow on\"] [--garage-u 0..1] [--garage-cursor X,Y] [--build NAME|PATH]\n       story: [--story] [--story-at WAVE] [--frank a|b] [--intro] [--cutscene PATH] [--cutscene-at S]\n       shots: [--shot OUT.ppm] [--free yaw,pitch,dist] [--orbit R] [--wave] [--fire]\nsee README.md");
                std::process::exit(0);
            }
            other => eprintln!("ignoring unknown argument: {}", other),
        }
    }
    // every game system on unless switched off; the benches keep the old defaults (off) so their numbers stay comparable with the record
    let bench = a.sim_bench || a.kpi_bench || a.play_session || a.kpi_learn > 0 || a.kpi_counters || a.calibrate;
    if !bench {
        let on = |name: &str| !systems_off.iter().any(|s| s == name);
        if on("procedural-enemies") {
            enemies::PROCEDURAL.store(1, std::sync::atomic::Ordering::Relaxed);
        }
        // never in the game (the user, 2026-12-12: weapon damage is uncapped): it was on in every launch and held a 50,000 shot to 3,948.
        // `--soft-damage` stays accepted, so old shortcuts still start, and only the benches act on it
        pixbots_build::shots::SOFT_DAMAGE_K.store(0, std::sync::atomic::Ordering::Relaxed);
        a.bosses |= on("bosses");
        a.power_scaling |= on("power-scaling");
        a.vehicles |= on("vehicles");
        a.cover |= on("cover");
        a.draft |= on("draft");
        a.evolve |= on("evolve");
        a.powerups |= on("powerups");
    }
    for name in &systems_off {
        match name.as_str() {
            "procedural-enemies" => enemies::PROCEDURAL.store(0, std::sync::atomic::Ordering::Relaxed),
            "soft-damage" => pixbots_build::shots::SOFT_DAMAGE_K.store(0, std::sync::atomic::Ordering::Relaxed),
            "bosses" => a.bosses = false,
            "power-scaling" => a.power_scaling = false,
            "vehicles" => a.vehicles = false,
            "cover" => a.cover = false,
            "draft" => a.draft = false,
            "evolve" => a.evolve = false,
            "powerups" => a.powerups = false,
            _ => {}
        }
    }
    // a player's launch (a bare one, or --retail on top of a build and the like): every player-facing feature on. The story, Major Tom, Frank's notes and (when there is
    // no new-game flow to play it) Frank's first-garage scene. Switches given by hand still win: --no-story, --frank b.
    if retail || bare {
        a.story = !a.no_story;
        a.cat = true;
        if a.frank.is_none() {
            a.frank = Some("a".to_string());
        }
        if !bare && !a.continue_run && !a.new_game {
            a.intro = true; // (a loaded run has met Frank already; with the main menu up, his welcome waits for the first garage)
        }
    }
    a
}

/// The game systems a player gets by default (`tools/system_flags.txt`): each has its `--NAME` switch (kept, now a no-op in the game) and a
/// `--no-NAME` to turn it off; `--classic` turns them all off. Benches start with them off.
// heat is left off: the user, 2026-11-27, after a fight where the guns would not fire: "heat might be too buggy to use right now" (`--heat` turns it on)
const DEFAULT_SYSTEMS: [&str; 8] = ["procedural-enemies", "bosses", "power-scaling", "vehicles", "powerups", "cover", "draft", "evolve"];

/// Headless sim benchmark: no window, no GPU. Prints one ROOM_SUMMARY line.
/// `wave`: the one-player scenario that goes through the director (zones on, wave 10 started): enemies, rules, loot, capture rings. The plain bench
/// never starts a wave, so it cannot see their cost.
/// A boss wave comes every this many waves (the user, 2026-12-15: every five; it was ten).
const BOSS_EVERY: u32 = 5;

fn sim_bench(players: usize, ticks: u32, wave: bool, game: bool) {
    let players = if wave || game { 1 } else { players };
    let mut world = World::new(7, players);
    if game {
        // the game's own configuration: every system it runs with, the real roster of enemies, wave 10 (P1.2)
        world.enable_game_systems(pixbots_sim::GameSystems::default());
        let roster = enemies::Roster::load(0, true, 10, true);
        world.set_templates(roster.templates.clone());
        world.set_wave_curve(true);
        world.set_start_wave(10);
    } else if wave {
        world.set_zones_enabled(true);
        world.set_lives_enabled(true);
        world.set_status_enabled(true);
        world.set_vents_enabled(true);
        world.set_ground_enabled(true);
        world.set_extraction_enabled(true);
        world.set_start_wave(10);
    }
    let mut cmds: Vec<PlayerCommand> = Vec::with_capacity(players);
    let mut tick_ms: Vec<f32> = Vec::with_capacity(ticks as usize);
    let start = Instant::now();
    for t in 0..ticks {
        cmds.clear();
        for p in 0..players {
            let confirm = if (wave || game) && t % 600 == 0 { pixbots_sim::command::BTN_CONFIRM } else { 0 };
            cmds.push(PlayerCommand { player: p as u8, seq: t + 1, buttons: confirm, throttle: 90, leg_turn: (((t / 30 + p as u32) % 3) as i8 - 1) * 60, strafe: 20, ..Default::default() });
        }
        let t0 = Instant::now();
        world.tick(&cmds);
        tick_ms.push(t0.elapsed().as_secs_f32() * 1000.0);
    }
    let total = start.elapsed().as_secs_f32();
    tick_ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mean = tick_ms.iter().sum::<f32>() / tick_ms.len().max(1) as f32;
    let p99 = tick_ms[((tick_ms.len().max(1) - 1) as f32 * 0.99) as usize];
    println!(
        "ROOM_SUMMARY {{\"mode\":\"{}\",\"players\":{},\"ticks\":{},\"wall_s\":{:.3},\"tick_mean_ms\":{:.5},\"tick_p99_ms\":{:.5},\"tick_max_ms\":{:.5},\"state_hash\":\"{:016x}\"}}",
        if game { "sim_bench_game" } else if wave { "sim_bench_wave" } else { "sim_bench" }, players, ticks, total, mean, p99, tick_ms.last().copied().unwrap_or(0.0), world.state_hash()
    );
}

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
        Some(r) => pixbots_sim::AiParams { preferred_range: r.ai.preferred_range, strafe: r.ai.strafe, aim_noise: r.ai.aim_noise, burst_on: r.ai.burst_on, burst_off: r.ai.burst_off, lead: 0.0, chase_below: 0.0, mirror: 0.0, focus: 0.0, irregular: false, wariness },
        None => pixbots_sim::AiParams { preferred_range: 150.0, strafe: 0.5, aim_noise: 0.03, burst_on: 40, burst_off: 50, lead: 0.0, chase_below: 0.0, mirror: 0.0, focus: 0.0, irregular: false, wariness },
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
    let squads = (0..bots).map(|i| pixbots_director::SquadPlan { template: (i % kinds.max(1)) as u16, count: 1, tactic: pixbots_director::Tactic::Swarm, bearing: i as f32 * std::f32::consts::TAU / bots.max(1) as f32, spread: 14.0, per_bot: Vec::new(), ..Default::default() }).collect();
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
        (Some(i), true) => if i + 1 >= n { None } else { Some(i + 1) },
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

impl App {
    /// The paint the player's bot is drawn in: the scheme worn, or the house livery when there is neither paint nor a kit.
    fn livery(&self) -> pixbots_build::Palette {
        let p = self.paint.palette();
        if p == pixbots_build::Palette::STEEL && self.kit_pick.is_bare() {
            HOUSE_LIVERY
        } else {
            p
        }
    }

    /// The table's look: the surface and the room of the stage on the table now (`--theme` and `--room` win). A tournament is played in its
    /// stage's specialist room (the skyline, the farm or the crypt).
    fn look(&self) -> (scenery::Theme, scenery::Room) {
        let st = stage::of(self.world.table_family());
        let in_tournament = self.args.tournament || self.tournament.is_some();
        (self.args.theme.unwrap_or(st.theme), self.args.room.unwrap_or(if in_tournament { st.tournament } else { st.room }))
    }

    fn new(args: Args) -> Self {
        let feel0 = load_feel();
        load_prefs(feel0[menu::COLOUR_BLIND], args.lang.as_deref(), args.lang_collect);
        let (juice_shake, juice_numbers) = (if feel0[2] { args.shake } else { 0.0 }, args.numbers && feel0[3]);
        let (server, client) = local_pair();
        let warmup = args.warmup;
        let mut build = resolve_build(args.build.as_deref());
        // each --graft is a part code or a .parts.txt file holding several (the garage's save writes one)
        let codes: Vec<String> = args.graft.iter().flat_map(|g| {
            let text = if g.ends_with(".txt") { std::fs::read_to_string(g).unwrap_or_default() } else { g.clone() };
            text.split_whitespace().filter(|w| w.starts_with(pixbots_build::share::PART_PREFIX)).map(str::to_string).collect::<Vec<_>>()
        }).collect();
        for code in &codes {
            match (pixbots_build::share::decode_part(code), build.as_ref()) {
                (Ok(part), Some(b)) => {
                    println!("[share] grafted {:?} \"{}\" ({} hexes, {} tiles)", part.slot, part.name, part.hexes.len(), part.tiles.len());
                    build = Some(pixbots_build::share::graft(b, &part));
                }
                (Err(e), _) => eprintln!("[share] {e}"),
                (_, None) => eprintln!("[share] nothing to graft onto"),
            }
        }
        if args.range {
            if let Some(b) = &build {
                let chassis = pixbots_build::Chassis::shaped(&args.shape, args.look);
                println!("[range] {}", range::run(b, &chassis, args.packets, 10.0).say());
            }
        }
        if args.share {
            if let Some(b) = &build {
                println!("[share] {}", pixbots_build::share::encode(b));
                for p in &b.parts {
                    println!("[share] part {:?} {}", p.slot, pixbots_build::share::encode_part(p));
                }
            }
        }
        // the story is on in a normal run (not in screenshots, timed runs and benches, which look at one thing); --no-story turns it off
        let interactive = args.shot.is_none() && args.seconds.is_none() && args.report.is_none() && !args.sim_bench;
        let (story_enabled, story_at) = (args.story || (interactive && !args.no_story), args.story_at);
        let stock = {
            let mut st = pixbots_build::stock::Stock::new(1);
            if let Some(spec) = &args.stock {
                if let Err(e) = st.force_from(spec) {
                    eprintln!("[stock] {e}");
                }
            }
            st
        };
        let start_garage = args.start_garage;
        let mut start_paint = load_paint();
        if let Some(n) = args.money {
            start_paint.money = n;
        }
        if args.paint_shop {
            start_paint.open = true;
        }
        if let Some(spec) = args.paint.as_deref() {
            start_paint.force(spec);
        }
        let start_kit = args.kit.as_deref().map(pixbots_build::kit::KitSet::parse).unwrap_or_else(load_kit);
        let packets = args.packets;
        let script = match &args.garage_script {
            Some(t) => garage::parse_script(t).unwrap_or_else(|e| {
                eprintln!("[garage] bad --garage-script: {e}");
                std::process::exit(2)
            }),
            None => Vec::new(),
        };
        let audio = audio::Audio::new(args.mute || args.shot.is_some() || args.report.is_some() || args.seconds.is_some());
        let mut start_volumes = load_volumes();
        if let Some(v) = std::env::var("PIXBOTS3D_VOLUME").ok().and_then(|v| v.parse::<f32>().ok()) {
            start_volumes[0] = v.clamp(0.0, 1.0); // the old stopgap stays as an override
        }
        audio.set_volumes(start_volumes[0], start_volumes[1], start_volumes[2]); // what the player set on the settings page
        let warroom = if args.learn {
            let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
            let w = warroom::WarRoom::new(pixbots_director::Director::default_path(), seed);
            if let Some(n) = &w.load_note {
                eprintln!("[warroom] {n}");
            }
            let mut w = w;
            w.evolve = args.evolve;
            if let Some(t) = args.warroom_tab {
                w.open = true;
                w.tab = t;
            }
            println!("[warroom] learning on: {} waves seen, pressure {:.2}, doctrine {}", w.director.waves_seen, w.director.model.pressure, w.director.active);
            Some(w)
        } else {
            None
        };
        // a routing puzzle (P3.3): its start part is the build, its stock goes in the haul, its lesson is the garage's first message
        let puzzle = args.puzzle.and_then(|n| {
            let mut files = pixbots_build::modfs::list("config/puzzles");
            files.retain(|f| f.extension().is_some_and(|e| e == "json"));
            files.sort();
            let f = files.get(n.saturating_sub(1))?.clone();
            match std::fs::read_to_string(&f).map_err(|e| e.to_string()).and_then(|t| pixbots_build::puzzle::Puzzle::parse(&t)) {
                Ok(p) => {
                    let par = p.best_answer().map_or(0, |s| p.judge(&s).tiles_used);
                    println!("[puzzle] {} of {}: {} (par {par})", n, files.len(), p.name);
                    Some((p, par, false))
                }
                Err(e) => {
                    eprintln!("[puzzle] {}: {e}", f.display());
                    None
                }
            }
        });
        let build = match &puzzle {
            Some((p, _, _)) => Some(pixbots_build::Build { name: p.name.clone(), parts: vec![p.start.clone()] }),
            None => build,
        };
        let session = if args.editor {
            build.clone().map(|b| {
                let mut s = garage::Session::new(b);
                s.show_flow = load_show_flow();
                s.show_shots = args.packets;
                if let Some((p, par, _)) = &puzzle {
                    s.message = Some((format!("{}: {} Par {par}.", p.name.to_uppercase(), p.lesson), 0.0));
                }
                if let Some(t) = &args.search {
                    s.search = t.clone();
                }
                s
            })
        } else {
            None
        };
        let start_orbit = args.orbit;
        let start_sens = args.sens;
        let start_zoom = args.cam_zoom.or(args.shot.is_some().then_some(1.0)); // pictures never depend on the player's own setting
        let start_cam = args.cam;
        let start_zoomed = args.zoomed;
        let start_theme = args.hud_theme;
        let start_fire = args.fire;
        let start_scenario = args.scenario.as_deref().and_then(|t| scenario::parse(t).ok()).map(scenario::Run::new);
        let start_jet = args.jet;
        let start_optics = args.optics;
        let (start_tables, map_l, enemies) = (args.tables, args.map_l, args.enemies);
        let (start_shape, start_look) = (args.shape.clone(), args.look);
        let (start_terrain, start_nests) = (args.terrain, args.nests);
        let (start_diff, start_hp_cap) = (args.difficulty, args.hp_cap);
        let cat_enabled = args.cat || args.story;
        let no_zones = args.no_zones;
        let start_wave = args.start_wave;
        let start_cursor = args.garage_cursor.unwrap_or([0.0, 0.0]);
        let args_garage_3d = args.garage_3d;
        let args_popup = args.popup;
        let args_codex = args.codex;
        let args_manual_page = args.manual_page;
        let args_parts = args.parts;
        let args_groups = args.groups;
        let args_weapons = args.weapons;
        let wave_curve = args.championship.is_some() || !args.enemies_set && args.shot.is_none() && args.seconds.is_none() && args.report.is_none() && !args.sim_bench;
        let args_continuous = !args.garage_between;
        let args_dial = args.dial;
        let args_new_game = args.new_game;
        let args_no_telemetry = args.shot.is_some() || args.seconds.is_some() || args.report.is_some() || args.sim_bench;
        let args_build_name = args.build.clone().unwrap_or_else(|| "default".to_string());
        let (args_diff, args_terrain) = (format!("{:?}", args.difficulty), args.terrain.id());
        let args_new_game_at = if args.training { Some("training".to_string()) } else { args.new_game_at.clone() };
        let args_lesson = args.lesson.clone();
        let day = daily::today();
        let run_seed = if args.daily { daily::seed_for(day) } else { args.seed.unwrap_or(1) };
        // the draft's offers: the daily run's are everyone's; any other run gets its own
        let draft_salt = if args.daily { run_seed } else { run_seed ^ std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64) };
        let run_label = if args.daily { Some(format!("DAILY {}", daily::date_label(day))) } else { args.seed.filter(|s| *s != 1).map(|s| format!("SEED {s}")) };
        if let Some(l) = &run_label {
            println!("[run] {l} (seed {run_seed})");
        }
        let args_menu = args.menu.clone();
        let start_frank = args.frank.as_ref().and_then(|v| {
            let path = format!("config/frank_lines_{}.json", v.to_lowercase());
            match pixbots_build::modfs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| pixbots_build::frank::parse_lines(&t)) {
                Ok(lines) => Some(pixbots_build::frank::Frank::new(lines, 0x5eed)),
                Err(e) => {
                    eprintln!("[frank] {path}: {e}");
                    None
                }
            }
        });
        let intro_path = if args.intro { args.frank.as_ref().map(|v| format!("config/cutscenes/frank_garage_{}.json", v.to_lowercase())) } else { None };
        let beat_scene = if args.story_beat > 0 {
            pixbots_build::modfs::read_to_string("config/story/beats.json").ok().and_then(|t| pixbots_build::story::parse(&t).ok()).and_then(|d| {
                let mut st = pixbots_build::story::StoryState::new();
                st.on_wave_cleared(&d, args.story_beat);
                let mut stock = pixbots_build::stock::Stock::new(1);
                if let Some(spec) = &args.stock {
                    let _ = stock.force_from(spec);
                }
                std::iter::from_fn(|| pixbots_build::story::deliver(&mut st, &d)).find_map(|x| match x {
                    pixbots_build::story::Delivery::Cinematic(b, json) if b.wave == args.story_beat => Some(json),
                    // a review shot shows every scene, whatever features the game has yet
                    pixbots_build::story::Delivery::Scene(b) if b.wave == args.story_beat => resolve_scene(&b, &mut stock, &StoryFeatures::all()).ok().flatten(),
                    _ => None,
                })
            })
        } else {
            None
        };
        let start_cutscene = beat_scene.as_ref().and_then(|json| pixbots_build::cutscene::parse_scene(json).ok()).map(|scene| {
            let mut p = pixbots_build::cutscene::Player::new(scene).with_clips(load_clips());
            let mut t = 0.0;
            while t < args.cutscene_at && !p.done {
                p.update(1.0 / 60.0, false);
                t += 1.0 / 60.0;
            }
            p
        }).or_else(|| args.cutscene.as_ref().or(intro_path.as_ref()).and_then(|path| match std::fs::read_to_string(path).map_err(|e| e.to_string()).and_then(|t| pixbots_build::cutscene::parse_scene(&t)) {
            Ok(scene) => {
                let mut p = pixbots_build::cutscene::Player::new(scene).with_clips(load_clips());
                let mut t = 0.0;
                while t < args.cutscene_at && !p.done {
                    p.update(1.0 / 60.0, false); // skip ahead (for screenshots)
                    t += 1.0 / 60.0;
                }
                Some(p)
            }
            Err(e) => {
                eprintln!("[cutscene] {path}: {e}");
                None
            }
        }));
        let start_aim_pitch = args.aim_pitch;
        let start_free = args.free;
        let start_enemy_wave = args.enemy_wave;
        // a real run's enemies start as plain Common bots and are graded wave by wave; screenshots and timed runs keep the designs as authored
        let roster = enemies::Roster::load(args.enemy_bonus(), args.packets, if args.mythic_enemies { args.enemy_wave.max(100) } else { args.enemy_wave }, wave_curve && !args.mythic_enemies);
        let templates = roster.templates.clone();
        // Mesh every enemy kind now, while the garage is open, so the first wave never stalls on it.
        let mut warm_cache = std::collections::HashMap::new();
        for (i, b) in roster.builds.iter().enumerate() {
            let role = roster.roles.get(i).copied().unwrap_or("");
            let kit = enemy_kit_for(args.enemy_kit.as_deref(), wave_curve, role);
            warm_cache.insert((i as u16 + 1, pixbots_build::MeshMode::Fold as u8), pixbots_build::build_meshes(b, &kitted(pixbots_build::Chassis::shaped(role_shape(role), pixbots_build::Look::Plain), &kit), pixbots_build::MeshMode::Fold));
        }
        let game_enabled = !templates.is_empty();
        let world = {
            let tables = if (args.carrier_mode || args.carrier_duel) && start_tables == (1, 1) { (2, 3) } else { start_tables };
            let layout = if map_l { pixbots_sim::MapLayout::l_shape() } else { pixbots_sim::MapLayout::grid(tables.0, tables.1) };
            let mut w = World::with_layout(run_seed, 1, layout.clone());
            w.enable_game_systems(pixbots_sim::GameSystems { zones: !no_zones, continuous: args_continuous }); // the same systems the benches run with
            w.set_difficulty(start_diff, start_hp_cap);
            w.set_cat_enabled(cat_enabled);
            if let Some(s) = args.vent_in {
                w.set_vent_delay(s);
            }
            if let Some(s) = args.extract_in {
                w.set_extraction_countdown(s);
            }
            if start_wave > 1 {
                w.set_start_wave(start_wave);
            }
            if start_terrain != pixbots_sim::recipes::Family::Mat {
                w.set_terrain_budget(args.terrain_budget);
                w.set_terrain(pixbots_sim::recipes::build_with(start_terrain, &layout, 1, start_nests, &args.terrain_budget));
            }
            // the table changes with the waves in a real run on the default table (not with --terrain, --terrain-file or the lineups)
            let plan = ((wave_curve || args.stage_plan) && start_terrain == pixbots_sim::recipes::Family::Mat && args.terrain_file.is_none() && args.lineup.is_none()).then(|| pixbots_build::tables::stages().plan.clone());
            if plan.is_some() {
                w.set_terrain_budget(args.terrain_budget);
            }
            w.set_table_plan(plan, start_terrain, start_nests);
            if start_terrain == pixbots_sim::recipes::Family::Arena {
                w.set_table_override(Some(pixbots_sim::recipes::Family::Arena)); // the arena comes with its larger table
            }
            if let Some(path) = &args.terrain_file {
                match std::fs::read_to_string(pixbots_build::modfs::resolve(path)).map_err(|e| e.to_string()).and_then(|t| pixbots_build::terrainfile::TerrainFile::parse(&t, layout.half_extents())) {
                    Ok(f) => {
                        println!("[terrain] {}: {} piece(s)", f.name, f.pieces.len());
                        w.set_terrain(f.build());
                    }
                    Err(e) => eprintln!("[terrain] {path}: {e}"),
                }
            }
            w.set_weapon(0, pixbots_sim::WeaponSpec::DEMO);
            // a normal run (not a screenshot, a timed run or a bench) with no --enemies uses the game's own wave sizes
            w.set_wave_curve(wave_curve);
            w.set_fixed_enemies(if enemies == 0 || wave_curve { None } else { Some(enemies) });
            if let Some(b) = &build {
                let chassis = pixbots_build::Chassis::shaped(&start_shape, start_look);
                let mass = pixbots_build::bot_mass(b, &chassis) as f32;
                let torso = b.part(pixbots_build::BodySlot::Torso);
                let cap = pixbots3d_core::torso_capacity(torso.map(|t| t.hexes.len()).unwrap_or(1), torso.map(|t| t.rarity).unwrap_or(0));
                let m = pixbots3d_core::mobility(mass, cap);
                println!("[mobility] mass {mass} cubes, torso capacity {cap:.0}, load {:.2} -> speed x{:.2}, accel x{:.2}, turn x{:.2}", mass / cap, m.speed, m.accel, m.turn);
                w.set_mobility(0, pixbots_sim::Mobility { speed: m.speed, accel: m.accel, turn: m.turn });
                let mz = pixbots_build::muzzles(b, &chassis);
                println!("[weapons] {} muzzle(s) from the build's weapon mounts: {:?}", mz.len(), mz);
                if !mz.is_empty() {
                    w.set_muzzles(0, mz);
                }
                w.set_body(0, &pixbots_build::body_spec(b, &chassis));
                w.set_resists(0, pixbots_build::guards::resists(b, &pixbots_build::simulate_build(b)));
                {
                    let f = pixbots_build::simulate_build(b);
                    w.set_heal_beacon(pixbots_build::heal::beacon(b, &f).map(|p| (p.share, p.interval)));
                    w.set_shield(pixbots_build::shield::pool_share(b, &f));
                    w.set_magnet(pixbots_build::magnet::extra_reach(b, &f));
                    let ck = pixbots_build::cloak::cloak(b, &f);
                    w.set_smoke(pixbots_build::smoke::smoke(b, &f));
                    w.set_gadgets(pixbots_build::gadgets::gadgets(b, &f));
                    w.set_utility(pixbots_build::utility::agility(b, &f), pixbots_build::utility::anchor(b, &f), pixbots_build::utility::reactive(b), pixbots_build::utility::phase(b, &f));
                    w.set_cloak(ck.map(|c| c.seconds));
                    if let Some(c) = ck {
                        w.set_cloak_power(c.recharge, c.detect);
                    }
                    w.set_jumpjets(0, Some(pixbots_build::jumpjet::spec(b, &f)));
                    if let Some(k) = args.fx_demo {
                        w.set_fx_demo(k);
                    }
                    w.set_jammer(pixbots_build::jammer::jammer(b, &f).map(|j| (j.radius, j.strength)));
                }
                if packets {
                    let mounts = pixbots_build::shots::mount_specs(b, &chassis, &pixbots_build::simulate_build(b));
                    println!("[packets] {} weapon mount(s) fire from the energy flow: {}", mounts.len(), mounts.iter().map(|m| format!("{:.0} damage {:?} (element {})", m.damage, m.kind, m.elem)).collect::<Vec<_>>().join(", "));
                    w.set_mounts(0, mounts);
                    if args.heat {
                        w.set_heat(kpi::heat_for(b));
                    }
                }
            }
            if args.vehicles {
                w.set_vehicles_enabled(true);
            }
            if args.carrier_duel {
                w.set_carrier_duel(true);
                if start_terrain == pixbots_sim::recipes::Family::Mat {
                    w.set_table_override(Some(pixbots_sim::recipes::Family::Coast));
                }
            } else if args.carrier_mode {
                w.set_carrier_mode(true);
                if start_terrain == pixbots_sim::recipes::Family::Mat {
                    w.set_table_override(Some(pixbots_sim::recipes::Family::Coast));
                }
            }
            if args.carrier_mode && w.haul().tiles.is_empty() {
                for (name, rarity, count) in [
                    ("Amplifier", 1u8, 4usize),
                    ("Reflector", 1, 4),
                    ("Splitter", 1, 3),
                    ("Weapon Mount", 1, 3),
                    ("Missile Rack", 1, 3),
                    ("Chopper", 1, 2),
                    ("Accumulator", 1, 2),
                    ("Buffer Cell", 1, 2),
                    ("Resonator", 1, 2),
                    ("Passive Tap", 1, 2),
                    ("Elemental Infuser", 1, 3),
                    ("Catalyst", 1, 2),
                    ("Prime Circuit", 1, 2),
                ] {
                    for _ in 0..count {
                        w.haul_mut().give(pixbots_sim::LootTile::new(name, rarity));
                    }
                }
            }
            if args.cover {
                w.set_cover_enabled(true);
            }
            // the game's feel (the user, 2026-11-29): homing shots lead their target and seekers turn harder; the first waves' bots strafe
            // less and change side irregularly. The benches build their own worlds and keep the old behaviour.
            w.set_homing_lead(true);
            w.set_gentle_start(true);
            if args.powerups {
                w.set_powerups_enabled(true);
            }
            if let Some(list) = args.drones.as_deref() {
                let kinds = pixbots_sim::DroneKind::parse_list(list);
                println!("[drones] {}", kinds.iter().map(|k| k.name()).collect::<Vec<_>>().join(", "));
                w.set_drones(&kinds);
            } else if let Some(b) = build.as_ref() {
                let bays = pixbots_build::bay::bays(b, &pixbots_build::simulate_build(b));
                if !bays.is_empty() {
                    println!("[drones] {} from the build's Drone Bay tiles: {}", bays.len(), bays.iter().map(|y| format!("{} x{:.2}", y.kind.name(), y.power)).collect::<Vec<_>>().join(", "));
                    w.set_drone_bays(&bays.iter().map(|y| (y.kind, y.power, y.shot)).collect::<Vec<_>>());
                }
            }
            w.set_templates(templates);
            if let Some((p, _, _)) = &puzzle {
                for line in &p.stock {
                    for _ in 0..line.count {
                        w.haul_mut().give(pixbots_sim::LootTile::new(&line.tile_type, line.rarity));
                    }
                }
            }
            if args.masochism > 0 {
                let lv = masochism::level(args.masochism);
                w.set_modifiers(pixbots_sim::Modifiers { enemy_damage: lv.enemy_damage, enemy_speed: lv.enemy_speed });
                println!("[masochism] level {}: {}", args.masochism, masochism::names(args.masochism).join(", "));
            }
            if args.power_scaling {
                w.set_power_scaling(kpi::power_scaling(start_diff));
            }
            w
        };
        let carrier_mode = args.carrier_mode;
        let carrier_setup_open = carrier_mode && args.shot.is_none() && args.seconds.is_none();
        Self {
            args,
            gl: None,
            bindings: load_keys(),
            volumes: load_volumes(),
            feel: feel0,
            hit_t: 0.0,
            hit_kill: false,
            run_label,
            menu: args_menu.map(|p| {
                let mut m = menu::Menu::new();
                m.page = match p.as_str() {
                    "settings" => menu::Page::Settings,
                    "keys" => menu::Page::Keys,
                    _ => menu::Page::Pause,
                };
                m
            }),
            held: {
                let mut h = HeldActions::default();
                if start_fire {
                    h.set(Action::Fire1, true);
                }
                if start_jet {
                    h.set(Action::Jumpjet, true);
                }
                h
            },
            mouse_dx: 0.0,
            mouse_dy: 0.0,
            sens: if start_sens == DEFAULT_SENS { load_sens().unwrap_or(DEFAULT_SENS) } else { start_sens },
            cam: (0..start_cam).fold(CamMode::CenterBehind, |c, _| c.next()),
            zoom_held: start_zoomed,
            zoom: if start_zoomed { 1.0 } else { 0.0 },
            hud_on: true,
            hud_theme: start_theme,
            cruise: true,
            effects: Effects::default(),
            topple_done: false,
            optics: start_optics,
            views: Vec::new(),
            roster,
            game_enabled,
            want_capture: !carrier_mode,
            mouse_px: [0.0, 0.0],
            captured: false,
            captured_at: None,
            burst_frame: 0,
            burst_done: 0,
            burst_next: None,
            shot_late: std::cell::Cell::new(false),
            scenario: start_scenario,
            scenario_shot: None,
            scenario_finished: false,
            pending_pitch: (start_aim_pitch * 1000.0) as i16,
            cursor_mode: false,
            cursor: [0.0, 0.0],
            torso_lock: false,
            freecam: start_free.is_some(),
            cam_yaw: start_free.map(|f| f[0]).unwrap_or(0.0),
            cam_pitch: start_free.map(|f| f[1]).unwrap_or(0.35),
            drive_zoom: drivezoom::DriveZoom::new(start_zoom.or_else(load_zoom).unwrap_or(1.0)),
            tap_alpha: 0,
            tip_phase: None,
            cam_dist: start_free.map(|f| f[2]).unwrap_or(85.0),
            rts_pan: [0.0, 40.0],
            rts_zoom: if carrier_mode { 800.0 } else { 480.0 },
            rts_selected: Vec::new(),
            rts_squad_sel: Vec::new(),
            rts_groups: Default::default(),
            rts_tap: (usize::MAX, 0.0),
            rts_attack: false,
            rts_patrol: false,
            ctrl_down: false,
            shift_down: false,
            cursor_inside: true,
            rts_press: None,
            rts_mark: None,
            rts_pan_keys: [false; 4],
            carrier_cfg: pixbots_build::vehicle_bay::CarrierConfig::default(),
            carrier_setup_open,
            carrier_hover_slot: None,
            carrier_selected_slot: 1,
            carrier_dropdown_slot: None,
            carrier_editing_slot: None,
            carrier_stash: None,
            carrier_exhibition_active: false,
            carrier_exhibition_done: false,
            build,
            garage: start_garage,
            orbit: start_orbit,
            mode: pixbots_build::MeshMode::Fold,
            mode_dirty: false,
            mesh_cache: warm_cache,
            kit_pick: start_kit,
            juice: feel::Feel::with(juice_shake, juice_numbers),
            chatter: chatter::Chatter::default(),
            menu_anim: menu::MenuAnim::default(),
            lessons_told: std::collections::HashSet::new(),
            arch_enemy: None,
            pad: gamepad::Pad::new(),
            pad_held: Vec::new(),
            arch_hurt: None,
            arch_lives: 0,
            paint: start_paint,
            show_stats: true,
            server,
            client,
            world,
            cmd_buf: Vec::with_capacity(8),
            seq: 0,
            acc: 0.0,
            last: Instant::now(),
            started: Instant::now(),
            stats: FrameStats::new(warmup),
            last_snap: None,
            weapon_req: 0,
            garage_u: 0.0,
            cutscene: start_cutscene,
            cutscene_click: false,
            player_roll: None,
            roll_pick: None,
            garage_cursor: start_cursor,
            flat2d: !args_garage_3d,
            flat_layout: None,
            flat_codex: args_codex,
            flat_manual_page: args_manual_page,
            manual_after_welcome: false,
            owned_shop: load_owned(),
            photo: None,
            autopilot: false,
            clock: 0.0,
            newgame: if args_new_game && !carrier_mode {
                let mut n = newgame::NewGame::at(load_pick(), args_new_game_at.as_deref().unwrap_or("title"));
                n.daily_best = warroom::data_dir().and_then(|d| daily::best(&d, daily::today()));
                n.saved = warroom::data_dir().and_then(|d| runsave::read(&d)).map(|(r, _)| r.wave);
                n.save_count = warroom::data_dir().map_or(0, |d| runsave::list(&d).len());
                n.difficulty = load_pick_difficulty().unwrap_or(1);
                // the Training list: chapter and title, a tick when done, the teacher's name; the note is who teaches and what
                let course = training::Course::load();
                let done = warroom::data_dir().map(|d| training::Progress::load(&d)).unwrap_or_default().done;
                n.lessons = course
                    .lessons
                    .iter()
                    .map(|l| {
                        let ch = course.chapters.iter().find(|c| c.n == l.chapter).map_or(String::new(), |c| c.name.clone());
                        let tick = if done.contains(&l.id) { "DONE" } else { "" };
                        (format!("{}  {}", l.chapter, l.title), tick.to_string(), format!("{ch}: {} TEACHES. {}", course.teacher_of(l).to_uppercase(), training::goal_line(&l.goal, &training::Signals::default()).split("  (").next().unwrap_or("")))
                    })
                    .collect();
                Some(n)
            } else {
                None
            },
            flat_groups: args_groups,
            flat_weapons: args_weapons.then_some(0),
            weapons_dial: args_dial.map(flat::DialTarget::Weapon),
            flat_parts: if args_parts { Some(Self::read_library(&pixbots_sim::Haul::default(), &Default::default())) } else { None },
            flat_popup: args_popup.map(|h| (pixbots_build::BodySlot::Torso, h)),
            flat_element_pick: false,
            flat_drawer: None,
            flat_drag: None,
            confirm_pulse: std::cell::Cell::new(0),
            frank: start_frank,
            frank_note: None,
            frank_phase: None,
            frank_phase_tag: None,
            story: load_story(story_enabled),
            story_wave: story_at,
            story_gate_wave: 0,
            story_told: None,
            tournament: None,
            tournament_wave_done: 0,
            tournament_cleared: false,
            roster_job: None,
            tournament_auto_at: 0.0,
            tournament_match_at: 0.0,
            last_result: warroom::data_dir().and_then(|d| std::fs::read_to_string(d.join("tournament_last.txt")).ok()).map(|t| t.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect()).unwrap_or_default(),
            run_seed,
            wave_curve,
            stock,
            ticker_wave: u32::MAX,
            frank_welcomed: warroom::data_dir().is_some_and(|d| d.join(FRANK_WELCOME_FILE).exists()),
            ticker_tournament: None,
            ticker_table: None,
            cat_shown: false,
            cat_seen: false,
            frank_toppled: false,
            frank_nuke_seen: false,
            cloak_tip_seen: false,
            toasts: if carrier_mode {
                vec![("CARRIER: DRAG TO SELECT, RIGHT-CLICK TO ORDER, Q-T LAUNCH, V PILOT".to_string(), 3, 0.0)]
            } else {
                Vec::new()
            },
            draft_offer: None,
            draft_salt,
            course: training::Course::load(),
            train_progress: warroom::data_dir().map(|d| training::Progress::load(&d)).unwrap_or_default(),
            lesson: args_lesson.as_deref().and_then(|id| training::Run::new(&training::Course::load(), id)),
            lesson_base: None,
            story_training: false,
            controls_card_hidden: false,
            controls_used: [false; 4],
            drafted: false,
            builder: None,
            sculpts: pixbots_build::sculpt::SculptSet::load_default(),
            sculptor: None,
            sculpt_dragging: false,
            sculpt_orbiting: false,
            paint_shop_open: false,
            lan: None,
            game_mode: None,
            lan_kinds: Vec::new(),
            lan_looks: HashMap::new(),
            lan_tried: false,
            lan_server: None,
            diy_announced: 0,
            displacement_told: 0,
            spares_backup: None,
            spares_copies: Vec::new(),
            silent_for: 0.0,
            silent_told: false,
            stuck_for: 0.0,
            stuck_told: false,
            shop_keys: 0,
            debug_open: false,
            debug_sel: (0, 2),
            debug_part: (None, None),
            debug_grants: Vec::new(),
            session,
            puzzle,
            warroom,
            telemetry: if args_no_telemetry { None } else {
                let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
                let mut t = telemetry::Tracker::new(warroom::data_dir().map(|d| telemetry::Tracker::dir_for(&d)), unix);
                t.session_start(args_build_name.as_str(), &args_diff, args_terrain);
                Some(t)
            },
            audio,
            snd_dead: Vec::new(),
            snd_phase: None,
            boss_told: None,
            jam_told: false,
            vent_told: 0,
            subtitle: None,
            plan_armed: false,
            enemy_band: pixbots_build::enemygen::band_of(start_enemy_wave),
            script,
            run_time: 0.0,
            shot_fbo: None,
            shot_fbo_size: (0, 0),
            last_title: Instant::now(),
            done: false,
        }
    }

    /// Enter, or the test option `--wave` which starts wave 1 by itself.
    fn confirm_bits(&self) -> u32 {
        let auto = (self.args.wave && self.last_snap.as_ref().map(|s| s.game.phase == pixbots_sim::Phase::Ready).unwrap_or(true))
            || (self.args.auto_waves && self.last_snap.as_ref().map(|s| s.game.phase != pixbots_sim::Phase::Fighting).unwrap_or(true) && self.run_time > 1.0);
        if self.held.held(Action::Confirm) || auto || self.confirm_pulse.get() > 0 {
            pixbots_sim::command::BTN_CONFIRM
        } else {
            0
        }
    }

    /// Major Tom did something audible: play it and show the subtitle.
    /// The sounds of one sim tick: shots leaving muzzles (each element its own sound; enemies a little quieter and placed by distance), hits on
    /// bots (a cube breaking clangs), shots striking the table or terrain, blasts, deaths, pickups, and the charge meter filling. The mixer
    /// rate-limits and drops what would pile up (G's rules), so this can send everything.
    fn sounds_for(&mut self, snap: &pixbots_sim::Snapshot) {
        use pixbots_audio::sfx::Sfx;
        if !self.audio.available() {
            return;
        }
        let Some(me) = snap.mechs.first() else { return };
        // the listener is the bot (or the vehicle being driven), facing the way the camera looks
        let driven = match self.world.rts_pilot() {
            Some(pixbots_sim::RtsPilot::Vehicle(id)) => snap.vehicles.iter().find(|v| v.id == id).map(|v| v.pos),
            _ => None,
        };
        let ear = driven.unwrap_or(me.pos);
        let ahead = self.gl.as_ref().map(|g| g.scene.eye()).map(|e| [ear[0] - e.x, ear[2] - e.z]).filter(|a| a[0].hypot(a[1]) > 1.0).unwrap_or([0.0, -1.0]);
        let dist = |p: [f32; 3]| (p[0] - ear[0]).hypot(p[2] - ear[2]);
        // radians from dead ahead, positive to the listener's right
        let bearing = |p: [f32; 3]| {
            let d = [p[0] - ear[0], p[2] - ear[2]];
            (-d[0] * ahead[1] + d[1] * ahead[0]).atan2(d[0] * ahead[0] + d[1] * ahead[1])
        };
        for f in &snap.fired {
            let id = if f.kind == pixbots_sim::WeaponKind::Nuclear as u8 { Sfx::Boom } else { Sfx::for_element(f.elem) };
            if f.owner == 0 {
                self.audio.sfx(id, 0.0, None);
            } else {
                self.audio.sfx_from(id, -5.0, dist(f.pos), bearing(f.pos));
            }
        }
        // the wonky exhaust: a looping bot, yours or theirs, bangs as it backfires and spits sparks for as long as it stands open
        for f in &snap.backfires {
            let mine = f.owner == 0;
            if mine {
                self.audio.sfx(Sfx::BoomSmall, -12.0, None);
            } else {
                self.audio.sfx_from(Sfx::BoomSmall, -6.0, dist(f.pos), bearing(f.pos));
            }
        }
        for &i in &snap.coughing {
            let Some(bot) = snap.mechs.get(i as usize) else { continue };
            for k in 0..2 {
                let a = (snap.tick + k * 17 + i as u32) as f32 * 2.4;
                self.effects.sparks.push(effects::Spark { pos: [bot.pos[0], bot.pos[1] + 16.0, bot.pos[2]], vel: [a.cos() * 11.0, 16.0 + (k * 9) as f32, a.sin() * 11.0], age: 0.0 });
            }
        }
        for h in &snap.hits {
            if h.mech != 0 && self.feel[0] {
                self.hit_t = self.hit_t.max(0.2);
            }
            let id = if h.destroyed.is_some() { Sfx::Clang } else { Sfx::MechHit };
            self.audio.sfx_from(id, if h.mech == 0 { 2.0 } else { 0.0 }, dist(h.pos), bearing(h.pos));
        }
        for p in &snap.impacts {
            self.audio.sfx_from(Sfx::Hit, 0.0, dist(*p), bearing(*p));
        }
        // a main battery: each gun booms, with the sub layer under it
        for &(from, _, age, _, _) in &snap.shells {
            if (0.0..1.0 / pixbots_sim::TICK_HZ as f32).contains(&age) {
                self.audio.sfx_from(Sfx::Boom, 3.0, dist(from) * 0.4, bearing(from));
                self.audio.sfx_from(Sfx::Sub, 3.0, dist(from) * 0.4, bearing(from));
            }
        }
        for b in &snap.blasts {
            let nuclear = b.kind == pixbots_sim::WeaponKind::Nuclear;
            let id = if nuclear || b.radius >= 20.0 { Sfx::Boom } else { Sfx::BoomSmall };
            self.audio.sfx_from(id, if nuclear { 4.0 } else { 0.0 }, dist(b.pos), bearing(b.pos));
            // a heavy blast near you: the sub layer under it, felt more than heard
            if (nuclear || b.radius >= 20.0) && dist(b.pos) < b.radius * 4.0 {
                self.audio.sfx_from(Sfx::Sub, if nuclear { 3.0 } else { 0.0 }, dist(b.pos), bearing(b.pos));
            }
        }
        // deaths: a bot that was alive last tick (a new wave resizes the list: start again without sounds)
        if self.snd_dead.len() != snap.mechs.len() {
            self.snd_dead = snap.mechs.iter().map(|m| m.dead).collect();
        } else {
            for (i, m) in snap.mechs.iter().enumerate() {
                if m.dead && !self.snd_dead[i] {
                    if i != 0 && m.team == 1 {
                        if self.feel[0] {
                            self.hit_t = 0.45;
                            self.hit_kill = true;
                        }
                        if self.feel[1] {
                            self.audio.sfx(Sfx::KillSting, 0.0, None); // a kill's own sound (the report, item 16)
                        }
                    }
                    if i == 0 {
                        self.audio.sfx(Sfx::DeathBoss, 0.0, None);
                    } else {
                        self.audio.sfx_from(Sfx::Death, 0.0, dist(m.pos), bearing(m.pos));
                    }
                }
                self.snd_dead[i] = m.dead;
            }
        }
        if !snap.picked.is_empty() {
            self.audio.sfx(Sfx::Pickup, 0.0, None);
        }
        for e in &snap.powers.events {
            match e {
                pixbots_sim::powerup::PowerEvent::Picked(_) => self.audio.sfx(Sfx::Pickup, 2.0, None),
                pixbots_sim::powerup::PowerEvent::Used(_) => self.audio.sfx(Sfx::Charge, 2.0, None),
                _ => {}
            }
        }
        // what cannot be seen is heard from where it is: the nearest cloaked bot or vehicle hums (the report, item 11: a cloak hides who,
        // never that someone is there), and only when there is none, the nearest enemy engine
        let nearest = |it: &mut dyn Iterator<Item = [f32; 3]>| it.map(|p| (dist(p), p)).min_by(|a, b| a.0.total_cmp(&b.0));
        let foes = || snap.mechs.iter().skip(1).filter(|m| !m.dead && m.team != me.team);
        let vehicles = || snap.vehicles.iter().filter(|v| v.alive && v.team != me.team);
        let hidden = nearest(&mut foes().filter(|m| m.stealth > 0.0).map(|m| m.pos).chain(vehicles().filter(|v| v.stealth).map(|v| v.pos)));
        if let Some((d, p)) = hidden.filter(|f| f.0 < 90.0) {
            self.audio.sfx_from(Sfx::CloakHum, -3.0, d, bearing(p));
        } else if let Some((d, p)) = nearest(&mut vehicles().filter(|v| !v.stealth).map(|v| v.pos)).filter(|f| f.0 < 120.0) {
            self.audio.sfx_from(Sfx::Engine, -6.0, d, bearing(p));
        }
        // the table's stings: a wave begins, a wave is cleared (not on the very first frame)
        let phase = snap.game.phase;
        if let Some(prev) = self.snd_phase.filter(|p| *p != phase) {
            match (prev, phase) {
                (_, pixbots_sim::Phase::Fighting) => self.audio.sfx(Sfx::WaveStart, 0.0, None),
                (pixbots_sim::Phase::Fighting, pixbots_sim::Phase::Cleared) => {
                    self.audio.sfx(Sfx::WaveClear, 0.0, None);
                    // clear level n at the act door (wave 25) to unlock n + 1 for the maker you started with
                    if self.args.masochism > 0 && snap.game.wave == 25 {
                        if let (Some(d), Some((maker, _))) = (warroom::data_dir(), load_pick()) {
                            if masochism::record_clear(&d, maker, self.args.masochism) {
                                self.toasts.push((format!("MASOCHISM {} CLEARED: LEVEL {} UNLOCKED", self.args.masochism, (self.args.masochism + 1).min(masochism::MAX_LEVEL)), 2, 0.0));
                            }
                        }
                    }
                }
                (_, pixbots_sim::Phase::GameOver) if self.args.daily => {
                    if let Some(d) = warroom::data_dir() {
                        let fresh = daily::record(&d, daily::today(), snap.game.wave, snap.game.score);
                        self.toasts.push((format!("DAILY: WAVE {}, {} POINTS{}", snap.game.wave, snap.game.score, if fresh { " (YOUR BEST TODAY)" } else { "" }), 2, 0.0));
                    }
                }
                _ => {}
            }
        }
        self.snd_phase = Some(phase);
        let tell = snap.game.boss_tell.map(|t| t.0);
        if tell.is_some() && self.boss_told.is_none() {
            if let Some(m) = tell.and_then(pixbots_sim::boss::Move::from_index) {
                self.toasts.push((format!("BOSS: {}", m.name()), 1, 0.0));
                self.audio.sfx(pixbots_audio::sfx::Sfx::Charge, 3.0, None);
            }
        }
        self.boss_told = tell;
        let jammed = snap.game.jammed > 20;
        if jammed && !self.jam_told {
            self.toasts.push(("JAMMED: YOUR AIM IS FOULED".to_string(), 1, 0.0));
        }
        self.jam_told = jammed;
        let vent = snap.game.venting;
        if vent & !self.vent_told != 0 {
            self.toasts.push(("OVERHEAT: GUNS VENTING".to_string(), 1, 0.0));
            self.audio.sfx(pixbots_audio::sfx::Sfx::Charge, 0.0, None);
        }
        self.vent_told = vent;
    }

    /// The music for the moment: the garage between waves, combat while fighting, keyed by the bot's main element (G: the element picks the key),
    /// the wave tier and the table's voice.
    /// Feed the session log: which screen the player is on, and what the sim just did.
    fn telemetry_frame(&mut self) {
        if self.telemetry.is_none() {
            return;
        }
        let screen = telemetry::current_screen(telemetry::ScreenFlags {
            cutscene: self.cutscene.is_some(),
            menu: self.menu.is_some(),
            newgame: self.newgame.is_some() && (self.newgame_open() || self.newgame.as_ref().is_some_and(|n| n.stage == newgame::Stage::Title)),
            warroom: self.warroom_open(),
            garage: self.in_garage(),
        });
        let Some(snap) = self.last_snap.as_ref() else { return };
        let frame = telemetry::Frame::from_snapshot(snap);
        let t = self.started.elapsed().as_secs_f32();
        if let Some(tr) = self.telemetry.as_mut() {
            tr.observe(t, screen, frame);
        }
    }

    fn music_frame(&mut self) {
        if !self.audio.available() {
            return;
        }
        let Some(sn) = self.last_snap.as_ref() else { return };
        let fighting = sn.game.phase == pixbots_sim::Phase::Fighting && !self.garage;
        let ctx = if fighting && sn.game.boss_alive { pixbots_audio::music::Ctx::Boss } else if fighting { pixbots_audio::music::Ctx::Combat } else { pixbots_audio::music::Ctx::Garage };
        let mut count = [0u32; 11];
        for m in self.world.mounts_of(0) {
            count[(m.elem as usize).min(10)] += 1;
        }
        let synergy = (0..10).max_by_key(|e| (count[*e], *e == 7)).filter(|e| count[*e] > 0).unwrap_or(7) as u8;
        let voice = pixbots_audio::music::Voice::for_terrain(self.args.terrain.id());
        self.audio.music(ctx, synergy, sn.game.wave.max(1), voice);
    }

    fn on_cat_event(&mut self, e: pixbots_sim::cat::CatEvent) {
        use pixbots_sim::cat::{CatEvent, PlayMove};
        println!("[cat] {}", match e {
            CatEvent::Meow { protest: false, .. } => "meow",
            CatEvent::Meow { protest: true, .. } => "protest meow (hit)",
            CatEvent::Hiss { .. } => "hiss: too many hits, he turns hostile",
            CatEvent::Swat { .. } => "swat: bots thrown",
            CatEvent::Calmed { .. } => "calmed",
            CatEvent::Pounce { .. } => "pounce: he leaps",
            CatEvent::Slam { .. } => "slam: he lands on a bot",
            CatEvent::TailHit { .. } => "tail whip: a bot is swept and thrown",
            CatEvent::Thump { .. } => "thump",
            CatEvent::Swipe { .. } => "swipe",
            CatEvent::Petted => "petted",
            CatEvent::Play { act: PlayMove::Bat, .. } => "play: bats the wreck",
            CatEvent::Play { act: PlayMove::Grab, .. } => "play: grabs the wreck in his mouth",
            CatEvent::Play { act: PlayMove::Toss, .. } => "play: tosses the wreck",
            CatEvent::Play { act: PlayMove::Flip, .. } => "play: flops on his back",
            CatEvent::Play { act: PlayMove::Kick, .. } => "play: kicks the wreck",
        });
        let sound = match e {
            CatEvent::Meow { protest: false, .. } => Some(audio::Sound::Meow),
            CatEvent::Meow { protest: true, .. } => Some(audio::Sound::Protest),
            CatEvent::Hiss { .. } => Some(audio::Sound::Hiss),
            CatEvent::Swat { .. } => Some(audio::Sound::Yowl),
            CatEvent::Pounce { .. } => Some(audio::Sound::Hiss),
            CatEvent::Slam { .. } => Some(audio::Sound::Yowl),
            CatEvent::Play { act: PlayMove::Bat, .. } => Some(audio::Sound::Protest),
            CatEvent::Play { act: PlayMove::Grab, .. } => Some(audio::Sound::Hiss),
            CatEvent::Play { act: PlayMove::Kick, .. } => Some(audio::Sound::Yowl),
            _ => None,
        };
        if let CatEvent::Play { act, .. } = e {
            let line = match act {
                PlayMove::Bat => "[MAJOR TOM BATS IT ACROSS THE TABLE]",
                PlayMove::Grab => "[MAJOR TOM SHAKES IT IN HIS TEETH]",
                PlayMove::Toss => "[MAJOR TOM TOSSES IT]",
                PlayMove::Flip => "[MAJOR TOM FLOPS ONTO HIS BACK]",
                PlayMove::Kick => "[MAJOR TOM KICKS IT. HARD.]",
            };
            if let Some(s) = sound {
                self.audio.play(s);
            }
            self.subtitle = Some((line.to_string(), 0.0));
            return;
        }
        if let Some(s) = sound {
            self.audio.play(s);
            self.subtitle = Some((s.subtitle().to_string(), 0.0));
        } else if matches!(e, CatEvent::TailHit { .. }) {
            self.subtitle = Some(("[MAJOR TOM'S TAIL WHIPS IT AWAY]".to_string(), 0.0));
        } else if matches!(e, CatEvent::Calmed { .. }) {
            self.subtitle = Some(("[MAJOR TOM HAS HAD ENOUGH AND LEAVES]".to_string(), 0.0));
        }
    }

    /// The editor takes the keys and clicks: only with --editor, only once the plates lie flat.
    fn editing(&self) -> bool {
        self.session.is_some() && self.garage_u >= 0.98 && self.in_garage() && self.cutscene.is_none() && !self.warroom.as_ref().is_some_and(|w| w.open)
    }

    /// Names for the enemy kinds (the stock builds carry no display name, so fall back to their file names, in the order they load).
    fn enemy_names(&self) -> Vec<String> {
        self.roster.builds.iter().take(self.roster.base_len).enumerate().map(|(i, b)| if b.name.is_empty() { enemies::NAMES.get(i).map_or(String::new(), |s| s.to_string()) } else { b.name.clone() }).collect()
    }

    /// The War Room is open over the garage: it owns the keys.
    fn warroom_open(&self) -> bool {
        self.warroom.as_ref().is_some_and(|w| w.open) && self.garage_u >= 0.98 && self.in_garage() && self.cutscene.is_none()
    }

    /// Championships: start one after every 25th wave, notice when the player's match ends, and show the board.
    fn tournament_frame(&mut self) {
        if self.args.championship.is_some() && !self.tournament_cleared && self.world.mechs().len() > 1 && self.world.director().phase == pixbots_sim::Phase::Fighting {
            self.tournament_cleared = true;
            self.world.debug_kill_enemies(); // the test: the wave is cleared at once
        }
        let Some((wave, phase, in_match, won)) = self.last_snap.as_ref().map(|s| (s.game.wave, s.game.phase, s.game.in_match, s.game.match_won)) else { return };
        if self.carrier_exhibition_active {
            if !in_match {
                if let Some(won) = won {
                    self.carrier_exhibition_active = false;
                    self.args.carrier_mode = false;
                    self.args.carrier_duel = false;
                    self.world.pilot_unit(None);
                    self.world.set_carrier_duel(false);
                    self.world.set_carrier_mode(false);
                    self.world.set_table_override(None);
                    self.want_capture = true;
                    self.set_capture(true);
                    self.world.set_wave_hold(false);
                    if won {
                        self.world.haul_mut().scrap += 500;
                        self.toasts.push(("CARRIER EXHIBITION WON! +500 SCRAP (SPECIAL PRIZE TBD)".to_string(), 4, 0.0));
                    } else {
                        self.toasts.push(("CARRIER EXHIBITION OVER — NO PENALTY, BACK TO THE CAMPAIGN!".to_string(), 2, 0.0));
                    }
                }
            }
            return;
        }
        if self.tournament.is_none() {
            // Story Carrier Exhibition Tournament after wave 15: player and rival each command a Carrier with point defense; losing has no penalty.
            if self.story.is_some() && self.wave_curve && wave == 15 && phase == pixbots_sim::Phase::Cleared && !self.carrier_exhibition_done && !self.args.carrier_mode && self.cutscene.is_none() {
                self.carrier_exhibition_done = true;
                self.carrier_exhibition_active = true;
                self.args.carrier_mode = true;
                self.args.carrier_duel = true;
                self.want_capture = false;
                self.set_capture(false);
                // the fleet's loadouts, as the standalone mode's setup screen would give them
                self.apply_carrier_setup();
                self.world.set_wave_hold(true);
                self.world.set_table_override(Some(pixbots_sim::recipes::Family::Coast));
                self.world.set_carrier_duel(true);
                self.close_garage();
                self.world.start_match();
                self.rts_zoom = 800.0;
                self.rts_pan = self.world.vehicles().iter().find(|v| v.team == 0 && v.kind == pixbots_sim::vehicle::VehicleKind::Carrier).map_or([0.0, 40.0], |v| [v.pos[0], v.pos[2] - 120.0]);
                self.rts_selected.clear();
                self.rts_squad_sel.clear();
                self.rts_groups = Default::default();
                self.rts_attack = false;
                self.rts_patrol = false;
                self.toasts.push(("STORY CARRIER EXHIBITION: SINK THE RIVAL CARRIER! (LOSSES DO NOT END YOUR RUN)".to_string(), 4, 0.0));
                return;
            }
            // only in a real run (not a screenshot, a timed run or a bench), after a wave cleared, once for each 25th wave
            if self.wave_curve && wave > 0 && wave % 25 == 0 && phase == pixbots_sim::Phase::Cleared && self.tournament_wave_done != wave && self.cutscene.is_none() {
                // the league's displacement budget (the user, 2026-11-29): a bot over it waits in the garage until a part is swapped down; a
                // player who cannot make it fit from what they own (or presses Enter) is saddled with the spares for this tournament
                // building out the spares: the tournament waits until the garage is closed
                if self.spares_backup.is_some() && self.garage {
                    return;
                }
                if let (Some(info), Some(b)) = (pixbots_tournament::tournament_after_wave(wave), self.build.clone()) {
                    let (have, cap) = (pixbots_build::displacement::of(&b), pixbots_build::displacement::budget(info.rarity));
                    if have > cap {
                        let slot_of = |s: u8| match s {
                            0 => Some(pixbots_build::BodySlot::Torso),
                            1 => Some(pixbots_build::BodySlot::LeftArm),
                            2 => Some(pixbots_build::BodySlot::RightArm),
                            3 => Some(pixbots_build::BodySlot::LeftLeg),
                            4 => Some(pixbots_build::BodySlot::RightLeg),
                            5 => Some(pixbots_build::BodySlot::Head),
                            7 => Some(pixbots_build::BodySlot::Backpack),
                            _ => None,
                        };
                        let owned: Vec<(pixbots_build::BodySlot, u8)> = self.world.haul().parts.iter().filter_map(|p| slot_of(p.slot).map(|s| (s, p.rarity))).collect();
                        let can = pixbots_build::displacement::can_fit(&b, &owned, info.rarity);
                        let enter = self.displacement_told == wave && (self.held.held(Action::Confirm) || self.confirm_pulse.get() > 0);
                        // never swapped without being asked, even when nothing owned would fit (it looked like the bot had been wiped)
                        if enter {
                            self.saddle_with_spares(info.rarity, wave);
                            return;
                        } else {
                            self.world.set_wave_hold(true);
                            if !self.garage {
                                self.garage = true;
                                self.world.note_garage_visit();
                            }
                            if self.displacement_told != wave {
                                self.displacement_told = wave;
                                let league = pixbots_tournament::schedule::league_name(&info);
                                self.toasts.push((format!("TOURNAMENT ENTRY: YOUR BOT'S DISPLACEMENT IS {have}, THE {} ALLOWS {cap}", league.to_uppercase()), 1, 0.0));
                                let how = if can { "SWAP PARTS DOWN IN THE GARAGE (PARTS): LEAGUE RARITY, ONE A STEP UP. OR PRESS ENTER FOR THE SPARES" } else { "NOTHING YOU OWN FITS: PRESS ENTER TO PLAY ON LOANED SPARES. YOUR BOT COMES BACK AFTER" };
                                self.toasts.push((how.to_string(), 1, 0.0));
                                println!("[tournament] wave {wave}: displacement {have} over the {league}'s {cap}: waiting in the garage");
                            }
                            return;
                        }
                    }
                }
                self.tournament_wave_done = wave;
                if let Some(run) = tournament::Run::start(wave, self.run_seed ^ wave as u64, &self.last_result, 0.5) {
                    println!("[tournament] {} after wave {wave}: {} entrants, sponsored by {}", pixbots_tournament::schedule::league_name(&run.info), run.t.entries.len(), run.info.sponsor);
                    self.world.set_wave_hold(true);
                    // the Mythic league (and the Grand Championship) is fought in the Mythic arena: the maze, the buildings, the stadium
                    let table = if run.info.rarity >= 4 || run.info.grand { pixbots_sim::recipes::Family::Arena } else { pixbots_build::tables::stages().tournament_table(run.info.sponsor, run.info.grand) };
                    self.world.set_table_override(Some(table));
                    self.close_garage();
                    self.toasts.push((format!("TOURNAMENT: {}", pixbots_tournament::schedule::league_name(&run.info)), 4, 0.0));
                    self.tournament = Some(run);
                }
            }
        } else if let Some(run) = self.tournament.as_mut() {
            if run.stage == tournament::Stage::InMatch && !in_match {
                if let Some(won) = won {
                    // remember it: what they say next time depends on how it has gone between you (rivals.rs)
                    if let (Some(o), Some(dir)) = (run.opponent, warroom::data_dir()) {
                        let id = run.t.entries[o].id.clone();
                        let r = rivals::record_match(&dir, &id, won);
                        println!("[rivals] {id}: you {} (you {} - {} them over {} matches)", if won { "won" } else { "lost" }, r.won, r.lost, r.met);
                    }
                    run.match_over(won);
                    self.toasts.push((if won { "MATCH WON" } else { "MATCH LOST" }.to_string(), if won { 3 } else { 1 }, 0.0));
                }
            }
        }
        if self.args.championship_auto && in_match && self.run_time - self.tournament_match_at > 6.0 {
            self.world.debug_kill_enemies(); // the test player cannot win a match: after a few seconds the opponent is cleared
        }
        if self.args.championship_auto && self.run_time - self.tournament_auto_at > 0.7 {
            if let Some(stage) = self.tournament.as_ref().map(|r| r.stage) {
                if stage != tournament::Stage::InMatch {
                    self.tournament_auto_at = self.run_time;
                    self.tournament_confirm();
                }
            }
        }
        let board = self.tournament.as_ref().filter(|r| r.stage != tournament::Stage::InMatch && !self.garage && self.cutscene.is_none()).map(tournament::board_text);
        if let Some(g) = self.gl.as_ref() {
            g.scene.set_tournament_board(board);
        }
    }

    /// Enter during a tournament: play the next round (the player's match, or a round without them), or take the prize at the end.
    fn tournament_confirm(&mut self) {
        let Some(run) = self.tournament.as_mut() else { return };
        match run.stage {
            tournament::Stage::InMatch => {}
            tournament::Stage::Results => {
                let (place, award) = run.players_award();
                let (loot, trophy) = tournament::award_loot(&award, &run.info, self.run_seed as u32 ^ run.info.number);
                println!("[tournament] you placed {place}: {:?}; {} item(s) of loot", award.prize, loot.len());
                for d in loot {
                    self.toasts.push((d.label(), d.rarity(), 0.0));
                    self.world.debug_grant(d);
                }
                // first place: the league's champion kit is yours to keep, and you are wearing it as you leave the podium
                if let Some(k) = tournament::champion_kit(&award, &run.info) {
                    add_champion_kit(&k);
                    self.kit_pick = k;
                    save_kit(&self.kit_pick);
                    for v in self.views.iter_mut().filter(|v| v.kind == 0) {
                        v.dirty = true;
                    }
                    self.toasts.push(("WEARING IT NOW: CHANGE KITS IN THE GARAGE".to_string(), 4, 0.0));
                }
                if let Some(t) = trophy {
                    self.toasts.push((t.clone(), 4, 0.0));
                    if let Some(dir) = warroom::data_dir() {
                        let _ = std::fs::create_dir_all(&dir);
                        use std::io::Write;
                        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("trophies.txt")) {
                            let _ = writeln!(f, "wave {} {}: {t}", run.info.wave, pixbots_tournament::schedule::league_name(&run.info));
                        }
                    }
                }
                if award.prize == pixbots_tournament::Prize::Nothing {
                    self.toasts.push(("YOU LOST EVERY MATCH: NOTHING THIS TIME".to_string(), 1, 0.0));
                }
                self.last_result = run.t.result_ids();
                if let Some(dir) = warroom::data_dir() {
                    let _ = std::fs::create_dir_all(&dir);
                    let _ = std::fs::write(dir.join("tournament_last.txt"), self.last_result.join("\n"));
                }
                self.tournament = None;
                if let Some(own) = self.spares_backup.take() {
                    // the spares go back on the shelf: the tiles on them return to the haul, the copies made for them come back out (a copy
                    // sold meanwhile is paid back from the scrap), and the player's own bot is theirs again
                    let on_spares: Vec<pixbots_sim::LootTile> = self.build.as_ref().map(|b| b.parts.iter().flat_map(|p| p.tiles.iter()).filter(|t| !t.is_fixed && !pixbots_sim::loot::is_plumbing(&t.tile_type) && t.tile_type != "Core Reactor").map(|t| pixbots_sim::LootTile::new(&t.tile_type, t.rarity)).collect()).unwrap_or_default();
                    for t in on_spares {
                        self.world.haul_mut().give(t);
                    }
                    for t in std::mem::take(&mut self.spares_copies) {
                        let h = self.world.haul_mut();
                        if !h.take(&t) {
                            h.scrap = h.scrap.saturating_sub(pixbots_sim::scrap_value(t.rarity));
                        }
                    }
                    if let Some(s) = self.session.as_mut() {
                        s.editor = pixbots_build::editor::Editor::new(own);
                    }
                    self.refresh_player_build();
                    self.toasts.push(("THE SPARES GO BACK ON THE SHELF: YOUR OWN BOT AGAIN".to_string(), 2, 0.0));
                }
                self.world.set_table_override(None); // back to the run's own table
                self.plan_armed = false;
                self.world.set_wave_hold(false); // the breather runs and the next wave (the one after the 25th) follows
                if let Some(g) = self.gl.as_ref() {
                    g.scene.set_tournament_board(None);
                }
            }
            tournament::Stage::Board => match run.advance() {
                tournament::Step::Fight { opponent } => {
                    let (id, name) = (run.t.entries[opponent].id.clone(), run.t.entries[opponent].name.clone());
                    let (wave, rarity) = (self.world.director().wave, run.info.rarity);
                    let packets = self.args.packets;
                    match tournament::match_bot(&self.roster, &id, rarity, wave, packets) {
                        Some((b, t, role)) => {
                            let base = enemies::NAMES.iter().position(|n| *n == role).unwrap_or(0) as u16;
                            self.roster.builds.push(b);
                            self.roster.templates.push(t);
                            self.roster.roles.push(role);
                            self.roster.base_of.push(base);
                            let k_new = self.roster.templates.len() - 1;
                            self.roster.looks.resize(k_new + 1, None);
                            self.roster.looks[k_new] = Some(tournament::look_of(&id, role, rarity));
                            let k = (self.roster.templates.len() - 1) as u16;
                            self.world.set_templates(self.roster.templates.clone());
                            self.world.set_wave_plan(Some(tournament::match_plan(wave, k)));
                            self.mesh_cache.clear();
                            for v in self.views.iter_mut().filter(|v| v.kind != 0) {
                                v.dirty = true;
                            }
                            if let Some(s) = self.session.as_mut() {
                                s.return_held_link();
                            }
                            self.garage = false;
                            self.world.start_match();
                            self.tournament_match_at = self.run_time;
                            self.toasts.push((format!("MATCH: YOU AGAINST {}", name.to_uppercase()), 3, 0.0));
                            // the cutout scene: they step up to the counter and say their piece (the sim waits; Esc skips it)
                            if !self.args.championship_auto {
                                let colour = tournament::scheme_of(&id)[0];
                                if let Ok(sc) = pixbots_build::cutscene::parse_scene(&tournament::intro_scene(&id, &name, role, colour)) {
                                    self.cutscene = Some(pixbots_build::cutscene::Player::new(sc).with_clips(load_clips()));
                                }
                            }
                            println!("[tournament] round {}: you against {name} ({role})", run.t.round);
                        }
                        None => {
                            // no design for that role (a broken install): count the match as won so the tournament goes on
                            eprintln!("[tournament] no enemy design for {id}");
                            run.match_over(true);
                        }
                    }
                }
                tournament::Step::Played | tournament::Step::Over => {}
            },
        }
    }

    /// Between waves: learn from the wave that just ended and plan the next one. Runs on the frame path only when a wave has just finished,
    /// and costs well under a millisecond (it never runs inside the tick).
    fn learn_frame(&mut self, dt: f32) {
        if let Some(wr) = self.warroom.as_mut() {
            wr.tick(dt);
        }
        if let Some(mut tel) = self.world.take_telemetry() {
            // a graded variant counts as its role for what the War Room learns
            for e in tel.enemies.iter_mut() {
                if let Some(base) = self.roster.base_of.get(e.template as usize) {
                    e.template = *base;
                }
            }
            // (a Training lesson teaches the player, not the War Room: it learns nothing from it)
            if let Some(wr) = self.warroom.as_mut().filter(|_| self.lesson.is_none()) {
                println!("{}", wr.after_wave(&tel));
                self.toasts.push((wr.director.trainer_line(&tel).to_uppercase(), 2, 0.0));
            }
            self.plan_armed = false;
        }
        // graded enemies are planned here even with no War Room (--no-learn): the plan is what says which bot has which components
        let graded = self.wave_curve && !self.args.mythic_enemies; // full Mythic enemies are not graded up from Common
        if self.tournament.is_some() {
            return; // the next wave is planned when the tournament is over, not during it
        }
        if self.warroom.is_none() && !graded {
            return;
        }
        // the world is the source of truth (the client's snapshot can lag a frame behind the tick that ended the wave)
        let (phase, wave) = (self.world.director().phase, self.world.director().wave);
        if phase == pixbots_sim::Phase::Fighting {
            self.plan_armed = false;
            // the next wave is in a new stock band: route its roster now, on another thread, so the breather is not a freeze
            let next_band = pixbots_build::enemygen::band_of((wave + 1).max(self.args.enemy_wave));
            if self.args.packets && next_band != self.enemy_band && self.roster_job.as_ref().map_or(true, |(b, _)| *b != next_band) {
                let (bonus, w, graded) = (self.args.enemy_bonus(), (wave + 1).max(self.args.enemy_wave), graded);
                self.roster_job = Some((next_band, std::thread::spawn(move || enemies::Roster::load(bonus, true, w, graded))));
            }
        } else if !self.plan_armed {
            let next = if phase == pixbots_sim::Phase::GameOver { 1 } else { wave + 1 };
            let band = pixbots_build::enemygen::band_of(next.max(self.args.enemy_wave)); // --enemy-wave is a floor, for looking at late enemies
            if self.args.packets && band != self.enemy_band {
                // a new band: the roster is routed again with this band's stock (between waves; it takes well under a second a bot)
                let t0 = std::time::Instant::now();
                let roster = match self.roster_job.take() {
                    Some((b, job)) if b == band => job.join().unwrap_or_else(|_| enemies::Roster::load(self.args.enemy_bonus(), true, next.max(self.args.enemy_wave), graded)),
                    _ => enemies::Roster::load(self.args.enemy_bonus(), true, next.max(self.args.enemy_wave), graded),
                };
                if !roster.templates.is_empty() {
                    println!("[enemy] wave {next}: roster rebuilt for stock band {band} in {} ms", t0.elapsed().as_millis());
                    self.world.set_templates(roster.templates.clone());
                    self.roster = roster;
                    self.mesh_cache.clear();
                    for v in self.views.iter_mut().filter(|v| v.kind != 0) {
                        v.dirty = true;
                    }
                }
                self.enemy_band = band;
            }
            let base = if self.wave_curve { ((self.args.difficulty.curve_in_wave(next) as f32 * masochism::level(self.args.masochism).enemy_count).round() as usize).clamp(1, pixbots_sim::MAX_ENEMIES) } else if self.args.enemies > 0 { self.args.enemies } else { self.args.difficulty.enemies_in_wave(next) };
            let base_len = self.roster.base_len;
            let mut plan = match self.warroom.as_mut() {
                Some(wr) => wr.plan_for(next, base, pixbots_sim::MAX_ENEMIES, &self.roster.templates[..base_len], pixbots_director::exploit_for(enemies::lesson_tier(self.args.difficulty))),
                None => fallback_plan(next, base, base_len),
            };
            // a role that is not unlocked yet (docs/ACT1.md: one new role every second wave from 12) is played by the gunner
            for sq in plan.squads.iter_mut() {
                if let Some(role) = self.roster.roles.get(sq.template as usize) {
                    if !enemies::unlocked(role, next) {
                        sq.template = 1;
                    }
                }
            }
            println!("[warroom] wave {next}: {}", plan.squads.iter().map(|s| format!("{}x type {} {}", s.count, s.template + 1, s.tactic.name().to_lowercase())).collect::<Vec<_>>().join(", "));
            if self.warroom.is_some() && self.tournament.is_none() {
                let tactics: Vec<pixbots_director::Tactic> = plan.squads.iter().map(|s| s.tactic).collect();
                let top = self.warroom.as_ref().and_then(|w| w.director.model.top_style());
                // a role sent because it has hurt you before is said first (the composition learning, out loud)
                let proven = self.warroom.as_ref().and_then(|wr| {
                    plan.squads.iter().filter_map(|sq| wr.director.pool.get(sq.template, sq.tactic).map(|e| (sq.template, e.score, e.trials))).max_by(|a, b| a.1.total_cmp(&b.1))
                });
                let said = proven.and_then(|(t, score, trials)| self.roster.roles.get(t as usize).and_then(|r| self.chatter.proven_role(r, score, trials)));
                // a squad on a genome that has proven itself against you says so (the evolution, out loud; every other wave at most)
                let evolved = self.warroom.as_ref().filter(|_| next % 2 == 0).and_then(|wr| {
                    plan.squads.iter().filter_map(|sq| sq.genome).filter_map(|g| wr.director.genes.genomes.get(g as usize)).filter(|g| g.trials >= pixbots_director::genes::PROVEN && g.fitness >= 130.0).max_by(|a, b| a.fitness.total_cmp(&b.fitness)).map(evolved_line)
                });
                if let Some(line) = said {
                    self.subtitle = Some((line, -2.5));
                } else if let Some(line) = evolved {
                    self.subtitle = Some((line, -2.5));
                } else if let Some(line) = self.chatter.wave_start(next, &tactics, top) {
                    self.subtitle = Some((line, -2.5)); // a radio line stays up four and a half seconds
                }
            }
            if graded && !plan.squads.is_empty() {
                // this wave's components: which bots carry upgraded parts, as templates of their own
                let t0 = std::time::Instant::now();
                let roster = self.roster.with_variants(next, &mut plan);
                let variants = roster.templates.len() - roster.base_len;
                println!("[enemy] wave {next}: {variants} graded variant(s) of grade {} in {} ms", pixbots_build::enemygen::upgrade_grade(next), t0.elapsed().as_millis());
                self.world.set_templates(roster.templates.clone());
                self.roster = roster;
                self.mesh_cache.clear();
                for v in self.views.iter_mut().filter(|v| v.kind != 0) {
                    v.dirty = true;
                }
            }
            if self.args.bosses && next % BOSS_EVERY == 0 && self.tournament.is_none() {
                self.add_boss(next, &mut plan);
            }
            // it comes on its wave, and again on a later one if it lived through it (the player extracted, or the wave ended another way)
            if self.arch_enemy.as_ref().is_some_and(|n| n.due <= next && (n.on_table.is_none() || next > n.due)) && self.tournament.is_none() {
                self.add_arch_enemy(next, &mut plan);
            }
            self.field_lessons(next);
            self.world.set_wave_plan(if plan.squads.is_empty() { None } else { Some(plan) });
            self.plan_armed = true;
        }
    }

    /// The AI learns the player (docs/archive/EXEC_PLAN.md L3, L4): the lessons the War Room has learned about how you fight go to this wave's enemies
    /// (one on the first waves, more later and on harder settings), as changes to how they fight, never to their stats. The first time a lesson
    /// is used in a run, a toast says what it noticed and what they will do.
    fn field_lessons(&mut self, wave: u32) {
        let Some(wr) = self.warroom.as_mut() else { return };
        if self.tournament.is_some() {
            return;
        }
        let lessons = wr.director.profile.field(wave, enemies::lesson_tier(self.args.difficulty));
        if lessons.is_empty() {
            return;
        }
        let mut templates = self.roster.templates.clone();
        enemies::apply_lessons(&mut templates, &lessons);
        self.world.set_templates(templates);
        for l in &lessons {
            println!("[learn] wave {wave}: {} -> {} ({:.0}% sure)", l.noticed, l.answer, l.confidence * 100.0);
            if self.lessons_told.insert(l.id) {
                self.toasts.push((format!("THEY REMEMBER: {} - {}", l.noticed, l.answer), 2, 0.0));
            }
        }
    }

    /// Make wave `wave` a boss wave (P3.2): the boss as a template of its own and its plan a single squad of it, with support bots from wave 50 (the rest of the
    /// War Room's plan, cut down to a few).
    fn add_boss(&mut self, wave: u32, plan: &mut pixbots_director::WavePlan) {
        let t0 = std::time::Instant::now();
        let Some((b, t)) = enemies::boss_template(wave, self.run_seed as u32, self.args.packets) else { return };
        let k = self.roster.templates.len() as u16;
        self.roster.builds.push(b);
        self.roster.templates.push(t);
        self.roster.roles.push("warden");
        self.roster.base_of.push(3);
        self.roster.looks.resize(k as usize + 1, None);
        let supports = if wave >= 50 { 2 + (wave - 50) / 50 } else { 0 };
        let mut kept = Vec::new();
        let mut left = supports;
        for sq in plan.squads.iter_mut() {
            if left == 0 {
                break;
            }
            let n = (sq.count as u32).min(left);
            sq.count = n as _;
            sq.per_bot.clear();
            left -= n;
            kept.push(sq.clone());
        }
        plan.squads = kept;
        plan.squads.insert(0, pixbots_director::SquadPlan { template: k, count: 1, tactic: pixbots_director::Tactic::Swarm, bearing: 0.0, spread: 4.0, per_bot: Vec::new(), ..Default::default() });
        self.world.set_templates(self.roster.templates.clone());
        self.mesh_cache.clear();
        for v in self.views.iter_mut().filter(|v| v.kind != 0) {
            v.dirty = true;
        }
        println!("[boss] wave {wave}: a boss {:.1}x tall with {} support bot(s), made in {} ms", pixbots_build::enemydesign::boss_scale(wave), supports, t0.elapsed().as_millis());
    }

    /// The gamepad, once a frame: what it holds is held (and let go when it lets go), its right stick moves the aim like the mouse, Back
    /// switches the garage.
    fn pad_frame(&mut self) {
        let f = self.pad.poll();
        for a in self.pad_held.iter().filter(|a| !f.held.contains(a)) {
            self.held.set(*a, false);
        }
        for a in &f.held {
            self.held.set(*a, true);
        }
        self.pad_held = f.held;
        if f.look != (0.0, 0.0) {
            self.mouse_dx += f.look.0;
            self.mouse_dy += f.look.1;
            if self.cursor_mode && !self.freecam && !self.in_garage() {
                if let Some(g) = &self.gl {
                    let (hx, hy) = (g.size.0 as f32 * 0.42, g.size.1 as f32 * 0.38);
                    self.cursor[0] = (self.cursor[0] + f.look.0).clamp(-hx, hx);
                    self.cursor[1] = (self.cursor[1] + f.look.1).clamp(-hy, hy);
                }
            }
        }
        if f.garage && self.cutscene.is_none() && self.tournament.is_none() {
            if self.garage {
                self.close_garage();
            } else {
                self.garage = true;
                self.world.note_garage_visit();
            }
        }
    }

    /// The arch-enemy comes back on this wave: its design, boosted for every life it has taken, as a template of its own, one bot in the plan.
    fn add_arch_enemy(&mut self, wave: u32, plan: &mut pixbots_director::WavePlan) {
        let Some(n) = self.arch_enemy.as_mut() else { return };
        let base = n.template as usize;
        let (Some(mut t), Some(b)) = (self.roster.templates.get(base).cloned(), self.roster.builds.get(base).cloned()) else { return };
        archenemy::boost(&mut t, n.level);
        let k = self.roster.templates.len() as u16;
        self.roster.builds.push(b);
        self.roster.templates.push(t);
        let role = self.roster.roles.get(base).copied().unwrap_or("warden");
        self.roster.roles.push(role);
        let bo = self.roster.base_of.get(base).copied().unwrap_or(base as u16);
        self.roster.base_of.push(bo);
        self.roster.looks.resize(k as usize + 1, None);
        plan.squads.push(pixbots_director::SquadPlan { template: k, count: 1, tactic: pixbots_director::Tactic::Swarm, bearing: std::f32::consts::PI, spread: 6.0, per_bot: Vec::new(), ..Default::default() });
        n.on_table = Some(k);
        n.due = wave;
        let msg = format!("ARCH-ENEMY: {} IS BACK. IT TOOK A LIFE ON WAVE {}", n.full_name(), n.took_wave);
        println!("[arch-enemy] wave {wave}: {msg}");
        self.toasts.push((msg, 1, 0.0));
        self.world.set_templates(self.roster.templates.clone());
        self.mesh_cache.clear();
        for v in self.views.iter_mut().filter(|v| v.kind != 0) {
            v.dirty = true;
        }
    }

    /// Who last hurt the player; a life lost to an enemy bot makes it the arch-enemy (or a step up if it already was); the arch-enemy destroyed is
    /// gone, with a fine Splitter for the haul.
    fn arch_enemy_frame(&mut self) {
        if self.tournament.is_some() || !self.game_enabled {
            return;
        }
        let Some(snap) = self.last_snap.as_ref() else { return };
        for (who, _, hp) in &snap.taken {
            let j = *who as usize;
            if *hp > 0.0 && j != 0 && snap.mechs.get(j).is_some_and(|m| m.team == 1 && m.kind > 0) {
                self.arch_hurt = Some(j);
            }
        }
        let (lives, wave) = (snap.game.lives, snap.game.wave);
        let lost = self.arch_lives > 0 && lives < self.arch_lives;
        self.arch_lives = lives;
        if lost {
            if let Some(j) = self.arch_hurt.take() {
                let kind = snap.mechs[j].kind;
                match self.arch_enemy.as_mut() {
                    Some(n) if n.on_table == Some(kind - 1) => {
                        n.struck_again(wave);
                        let msg = format!("{} GOT YOU AGAIN. IT WILL BE BACK STRONGER", n.full_name());
                        self.toasts.push((msg, 1, 0.0));
                    }
                    Some(_) => {}
                    None => {
                        let base = self.roster.base_of.get(kind as usize - 1).copied().unwrap_or(0);
                        let n = archenemy::ArchEnemy::new(self.run_seed as u32, wave, base);
                        self.toasts.push((format!("{} TOOK A LIFE. IT WILL BE BACK", n.full_name()), 1, 0.0));
                        println!("[arch-enemy] wave {wave}: {} took a life (design {base})", n.name);
                        self.arch_enemy = Some(n);
                    }
                }
            }
        }
        // destroyed on the table: gone, and a fine Splitter for the haul
        if let Some(k) = self.arch_enemy.as_ref().and_then(|n| n.on_table) {
            let mine: Vec<&pixbots_sim::MechState> = snap.mechs.iter().filter(|m| m.kind == k + 1).collect();
            if !mine.is_empty() && mine.iter().all(|m| m.dead) {
                let n = self.arch_enemy.take().unwrap();
                let rarity = pixbots_sim::loot::splitter_rarity(wave, 1, 0.5, 0.5);
                self.world.haul_mut().give(pixbots_sim::LootTile::new("Splitter", rarity));
                self.toasts.push((format!("ARCH-ENEMY DOWN: {}. IT LEFT A SPLITTER", n.full_name()), 3, 0.0));
                println!("[arch-enemy] {} destroyed on wave {wave}", n.name);
            }
        }
    }

    /// A routing puzzle in play (P3.3): when the part is solved with legal tiles, say so once, with how many tiles it took against par.
    fn puzzle_frame(&mut self) {
        let Some((p, par, done)) = self.puzzle.as_ref() else { return };
        let Some(part) = self.session.as_ref().and_then(|s| s.editor.build.part(pixbots_build::BodySlot::Torso).cloned()) else { return };
        let v = p.judge(&part);
        let (solved, legal) = (v.solved, p.legal(&part).is_ok());
        if solved && legal && !*done {
            let msg = format!("SOLVED: {} TILE(S), PAR {par}{}", v.tiles_used, if v.tiles_used <= *par { " (PAR OR BETTER)" } else { "" });
            self.toasts.push((msg, 2, 0.0));
            if let Some(pz) = self.puzzle.as_mut() {
                pz.2 = true;
            }
        } else if !solved && *done {
            if let Some(pz) = self.puzzle.as_mut() {
                pz.2 = false;
            }
        }
    }

    /// The hex under the garage cursor, as (part, hex).
    fn garage_target(&self) -> Option<garage::Target> {
        if self.flat2d {
            return match self.flat_layout.as_ref().and_then(|l| l.at(self.garage_point())) {
                Some(flat::Hit::Hex(t)) => Some(t),
                _ => None,
            };
        }
        let roll = self.player_roll.as_ref()?;
        let info = roll.cells.get(self.roll_pick?)?.info.as_ref()?;
        Some((info.slot, info.hex))
    }

    /// The garage's K key (the part under the cursor) and L key (every part): the next body kit, saved for next time, the bot's meshes rebuilt. Every piece
    /// of every kit can be mixed with any other: hover the left arm, press K until it wears the kit you want, then hover the head and do the same.
    fn next_kit(&mut self, all: bool) {
        let tab = self.flat2d.then(|| self.session.as_ref().map(|s| s.tab)).flatten();
        let slot = if all { None } else { self.garage_target().map(|(slot, _)| slot).or(tab).map(|slot| slot as usize - 1) };
        self.step_kit(slot);
    }

    /// The paint shop's keys: P, O and I step the main, limbs and trim pots (buying a new pot on the way), Y wears the next whole livery.
    fn paint_do(&mut self, a: garage::GarageAction) {
        let r = match a {
            garage::GarageAction::Paint(z) => self.paint.cycle_zone(z),
            _ => self.paint.quick_paint(),
        };
        let text = match &r {
            Ok(m) | Err(m) => m.clone(),
        };
        if r.is_ok() {
            save_paint(&self.paint);
            for v in self.views.iter_mut().filter(|v| v.kind == 0) {
                v.dirty = true;
            }
        }
        println!("[paint] {text}  (money {})", self.paint.money);
        if let Some(s) = self.session.as_mut() {
            s.message = Some((text, 0.0));
        } else {
            self.frank_note = Some((text, 0.0, None));
        }
    }

    /// The feel switches into the game: the shake, the damage numbers and the post-processing (the command line can only turn them down).
    fn apply_feel(&mut self) {
        self.juice.shake_scale = if self.feel[2] { self.args.shake } else { 0.0 };
        self.juice.numbers_on = self.feel[3] && self.args.numbers;
        if let Some(g) = self.gl.as_ref() {
            g.scene.set_bases([self.feel[5], self.feel[6], self.feel[7]]);
        }
        if let Some(g) = &self.gl {
            g.scene.set_samples(if self.feel[menu::SMOOTH] { self.args.samples } else { 1 });
            g.scene.set_post(self.args.post && self.feel[4], self.args.tilt, self.args.bloom);
        }
    }

    fn step_kit(&mut self, slot: Option<usize>) {
        match slot {
            // the whole bot: no kit, each maker's kit, then every champion kit you have won
            None => {
                let mut opts = vec![pixbots_build::kit::KitSet::default()];
                opts.extend(pixbots_build::kit::kits().iter().map(|k| pixbots_build::kit::KitSet::all(k.id)));
                opts.extend(champion_kits_owned());
                let at = opts.iter().position(|o| o.encode() == self.kit_pick.encode());
                self.kit_pick = opts[at.map_or(1, |i| (i + 1) % opts.len())];
            }
            // one part: a champion kit is won whole, so mixing parts goes back to the plain kits
            Some(_) => {
                if pixbots_build::kit_tier::league_of(self.kit_pick.tier).is_some() {
                    self.kit_pick.tier = 0;
                }
                self.kit_pick.cycle(slot);
            }
        }
        save_kit(&self.kit_pick);
        for v in self.views.iter_mut().filter(|v| v.kind == 0) {
            v.dirty = true;
        }
        let name = self.kit_pick.describe();
        println!("[kit] {name}");
        if let Some(s) = self.session.as_mut() {
            s.message = Some((format!("body kit: {name}"), 0.0));
        } else {
            self.frank_note = Some((format!("Body kit: {name}"), 0.0, None));
        }
    }

    /// A left click in the garage: on the flat screen it picks a tab, a haul row or a button, starts the wave, or places on the hex under it;
    /// with the plates in the world it places on the plate under the crosshair.
    fn flat_click(&mut self) {
        if !self.flat2d {
            self.garage_do(garage::GarageAction::Place);
            return;
        }
        if let Some(g) = self.gl.as_ref() {
            if !self.captured {
                self.garage_cursor = [self.mouse_px[0] - g.size.0 as f32 * 0.5, self.mouse_px[1] - g.size.1 as f32 * 0.5];
            }
        } else {
            return;
        }
        let at = self.garage_point();
        let hit = self.flat_layout.as_ref().and_then(|l| l.at(at));
        if let Some(s) = self.session.as_mut() {
            s.typing = matches!(hit, Some(flat::Hit::Search));
        }
        // the popup's own buttons act on the tile it is open for
        let pop = self.flat_popup;
        let act = |this: &mut Self, a: garage::GarageAction| {
            if let (Some(t), Some(s)) = (pop, this.session.as_mut()) {
                s.apply(a, Some(t), this.world.haul_mut());
            }
        };
        let changes = matches!(
            hit,
            Some(flat::Hit::Face(_) | flat::Hit::PopTurn | flat::Hit::PickElement(_) | flat::Hit::PickDecoySync(_) | flat::Hit::PopLift | flat::Hit::PopUpgrade | flat::Hit::PopPromote | flat::Hit::PartRow(_) | flat::Hit::GroupMember(..))
        );
        if changes && self.rebuild_locked() {
            return;
        }
        // a press anywhere but on an opener shuts the drop-up (stepping through the energy keeps it: the two buttons are pressed in turns)
        let shut = match hit {
            Some(flat::Hit::Drawer(_)) | Some(flat::Hit::PopPanel) => false,
            Some(flat::Hit::Button(garage::GarageAction::ScrubPrev | garage::GarageAction::ScrubNext)) => false,
            _ => true,
        };
        if shut {
            self.flat_drawer = None;
        }
        match hit {
            Some(flat::Hit::Drawer(d)) => {
                self.audio.sfx(pixbots_audio::sfx::Sfx::Click, 0.0, None);
                self.flat_drawer = (self.flat_drawer != Some(d)).then_some(d);
                self.flat_popup = None;
                self.flat_element_pick = false;
                self.flat_layout = None;
            }
            Some(flat::Hit::Tab(slot)) => {
                if let Some(s) = self.session.as_mut() {
                    if s.held_link.is_some() {
                        s.message = Some(("place the link on the chassis first".to_string(), 0.0));
                        return;
                    }
                    self.flat_popup = None;
                    s.tab = slot;
                }
            }
            Some(flat::Hit::Row(i)) => {
                if let Some(s) = self.session.as_mut() {
                    if s.held_link.is_some() {
                        s.message = Some(("place the link on the chassis first".to_string(), 0.0));
                        return;
                    }
                    s.inv_sel = i;
                }
                self.flat_drag = Some(FlatDrag::Row(i));
            }
            Some(flat::Hit::Search) => {}
            Some(flat::Hit::Button(a)) => {
                self.audio.sfx(pixbots_audio::sfx::Sfx::Click, 0.0, None);
                self.garage_do(a)
            }
            Some(flat::Hit::Face(d)) => act(self, garage::GarageAction::Face(d)),
            Some(flat::Hit::PopTurn) => act(self, garage::GarageAction::Rotate),
            Some(flat::Hit::PopElement) => self.flat_element_pick = !self.flat_element_pick,
            Some(flat::Hit::PickElement(e)) => {
                if let (Some(t), Some(s)) = (pop, self.session.as_mut()) {
                    s.set_element(t, e);
                }
                self.flat_element_pick = false;
            }
            Some(flat::Hit::PickDecoySync(target)) => {
                if let (Some(t), Some(s)) = (pop, self.session.as_mut()) {
                    s.set_decoy_sync(t, target);
                }
                self.flat_element_pick = false;
            }
            Some(flat::Hit::PopLift) => {
                act(self, garage::GarageAction::Remove);
                self.flat_popup = None;
            }
            Some(flat::Hit::PopUpgrade) => act(self, garage::GarageAction::Upgrade),
            Some(flat::Hit::PopPromote) => act(self, garage::GarageAction::Promote),
            Some(flat::Hit::PopPanel) => {}
            Some(flat::Hit::PopClose) => {
                self.flat_popup = None;
                self.flat_element_pick = false;
            }
            Some(flat::Hit::PartRow(i)) => {
                let choice = match (self.flat_parts.as_ref(), self.session.as_ref()) {
                    (Some(lib), Some(s)) => lib.iter().filter(|c| c.part.slot == s.tab).nth(i).cloned(),
                    _ => None,
                };
                if let (Some(choice), Some(s)) = (choice, self.session.as_mut()) {
                    if let Some(buy) = choice.shop.clone() {
                        // the game shop: pay once (prize money), then it is yours to refit; an arm pack fits both arms
                        if !buy.owned && !self.owned_shop.contains(buy.id) {
                            if self.paint.money < buy.cost {
                                s.message = Some((format!("not enough money: {} costs {} and you have {}", choice.part.name, buy.cost, self.paint.money), 0.0));
                                self.flat_parts = None;
                                self.flat_layout = None;
                                return;
                            }
                            self.paint.money -= buy.cost;
                            save_paint(&self.paint);
                            self.owned_shop.insert(buy.id.to_string());
                            save_owned(&self.owned_shop);
                        }
                        for part in buy.parts {
                            s.use_part(part, self.world.haul_mut());
                        }
                        self.refresh_player_build();
                        self.flat_parts = None;
                        self.flat_layout = None;
                        return;
                    }
                    // a found component stays yours once fitted, like a bought one (2026-11-27, the user: it was used up on fitting, so swapping
                    // to another part and back lost it for good): it stays in the list to refit whenever
                    s.use_part(choice.part, self.world.haul_mut());
                    self.refresh_player_build();
                }
                self.flat_parts = None;
                self.flat_layout = None;
            }
            Some(flat::Hit::PartSell(i)) => {
                let choice = match (self.flat_parts.as_ref(), self.session.as_ref()) {
                    (Some(lib), Some(s)) => lib.iter().filter(|c| c.part.slot == s.tab).nth(i).cloned(),
                    _ => None,
                };
                // a bought shop part: back to the shop for half its price (not while any of its parts is worn)
                if let (Some(choice), Some(buy)) = (choice.as_ref(), choice.as_ref().and_then(|c| c.shop.clone())) {
                    let worn_any = self.session.as_ref().is_some_and(|s| buy.parts.iter().any(|p| s.editor.build.part(p.slot).is_some_and(|w| same_part(w, p))));
                    if !(buy.owned || self.owned_shop.contains(buy.id)) {
                    } else if worn_any {
                        if let Some(s) = self.session.as_mut() {
                            s.message = Some(("you are wearing that part: fit another one first, then sell it back".to_string(), 0.0));
                        }
                    } else {
                        self.owned_shop.remove(buy.id);
                        save_owned(&self.owned_shop);
                        let price = buy.cost / 2;
                        self.paint.money = self.paint.money.saturating_add(price);
                        save_paint(&self.paint);
                        if let Some(s) = self.session.as_mut() {
                            s.message = Some((format!("sold {} back for {price} money ({} in the wallet)", choice.part.name, self.paint.money), 0.0));
                        }
                        self.flat_parts = Some(Self::read_library(self.world.haul(), &self.owned_shop));
                        self.flat_layout = None;
                    }
                } else if let (Some(choice), Some(found)) = (choice.as_ref(), choice.as_ref().and_then(|c| c.found.clone())) {
                    let worn = self.session.as_ref().and_then(|s| s.editor.build.part(choice.part.slot).cloned());
                    if worn.as_ref().is_some_and(|w| same_part(w, &choice.part)) {
                        if let Some(s) = self.session.as_mut() {
                            s.message = Some(("you are wearing that part: fit another one first, then sell it".to_string(), 0.0));
                        }
                    } else {
                        let h = self.world.haul_mut();
                        if let Some(at) = h.parts.iter().position(|p| *p == found) {
                            h.parts.remove(at);
                            let price = found.sell_value();
                            self.paint.money = self.paint.money.saturating_add(price);
                            save_paint(&self.paint);
                            // the sale is saved with the run at once, so quitting cannot undo it
                            if self.saves_runs() && self.tournament.is_none() {
                                let _ = self.save_run(true, Some(runsave::AUTO));
                            }
                            if let Some(s) = self.session.as_mut() {
                                s.message = Some((format!("sold {} for {price} money ({} in the wallet)", choice.part.name, self.paint.money), 0.0));
                            }
                            self.flat_parts = Some(Self::read_library(self.world.haul(), &self.owned_shop));
                            self.flat_layout = None;
                        }
                    }
                }
            }
            Some(flat::Hit::GroupWeapon(i)) => self.flat_drag = Some(FlatDrag::Weapon(i)),
            Some(flat::Hit::GroupMember(g, i)) => {
                // a click on a weapon listed under a group takes it out of that group (it keeps at least one)
                if let (Some((slot, hex)), Some(s)) = (self.group_weapons().get(i).copied(), self.session.as_mut()) {
                    s.message = Some(match s.editor.toggle_group(slot, pixbots_build::HexCoord::new(hex.0, hex.1), g) {
                        Ok(_) => (format!("taken out of group {}", g + 1), 0.0),
                        Err(e) => (e.say().to_string(), 0.0),
                    });
                    self.refresh_player_build();
                }
                self.flat_layout = None;
            }
            Some(flat::Hit::GroupBox(_)) => {}
            Some(h @ (flat::Hit::WeaponPattern(..) | flat::Hit::WeaponAim(..) | flat::Hit::WeaponCharge(..) | flat::Hit::GroupCharge(_) | flat::Hit::WeaponGroup(..) | flat::Hit::WeaponTab(_) | flat::Hit::GroupPattern(_) | flat::Hit::GroupAim(_))) => self.weapons_click(h),
            Some(flat::Hit::WeaponDial(i)) => self.weapons_dial = Some(flat::DialTarget::Weapon(i)),
            Some(flat::Hit::GroupDial) => self.weapons_dial = Some(flat::DialTarget::Group),
            Some(flat::Hit::DialDrag) => {
                self.flat_drag = Some(FlatDrag::Dial);
                self.dial_apply(Some(true));
            }
            Some(flat::Hit::DialAuto) => self.dial_apply(Some(false)),
            Some(flat::Hit::DialStep(d)) => match (self.weapons_dial, self.flat_weapons.unwrap_or(0)) {
                (Some(flat::DialTarget::Weapon(i)), _) => self.weapons_click(flat::Hit::WeaponAim(i, d)),
                (Some(flat::DialTarget::Group), _) => self.weapons_click(flat::Hit::GroupAim(d)),
                _ => {}
            },
            Some(flat::Hit::DialClose) => {
                self.weapons_dial = None;
                self.flat_layout = None;
            }
            Some(flat::Hit::WeaponsClose) => {
                self.flat_weapons = None;
                self.flat_layout = None;
            }
            Some(flat::Hit::GroupsClose) => {
                self.flat_groups = false;
                self.flat_layout = None;
            }
            Some(flat::Hit::PartsClose) => {
                self.flat_parts = None;
                self.flat_layout = None;
            }
            Some(flat::Hit::ManualCopy(recipe)) => {
                self.copy_recipe(recipe);
                self.flat_codex = false;
                self.flat_manual_page = 0;
                self.flat_layout = None;
            }
            Some(flat::Hit::CodexClose) => {
                // a click turns the page; past the element codex it closes
                self.flat_manual_page += 1;
                if self.flat_manual_page > manual::count() {
                    self.flat_codex = false;
                    self.flat_manual_page = 0;
                    if let Some(tr) = self.telemetry.as_mut() {
                        tr.log_event(self.run_time, "manual_close", "");
                    }
                } else if let Some(tr) = self.telemetry.as_mut() {
                    tr.log_event(self.run_time, "manual_page", &format!("\"page\":{}", self.flat_manual_page));
                }
                self.flat_layout = None;
            }
            Some(flat::Hit::Deploy) => {
                if self.carrier_editing_slot.is_some() {
                    self.close_garage();
                } else if self.tournament.is_some() {
                    self.close_garage();
                    self.tournament_confirm();
                } else if self.last_snap.as_ref().is_some_and(|s| s.game.phase == pixbots_sim::Phase::Fighting) {
                    self.close_garage();
                } else if self.cutscene.is_none() && !self.story_gate() {
                    self.confirm_pulse.set(4);
                }
            }
            Some(flat::Hit::Hex(t)) => {
                let holding_link = self.session.as_ref().is_some_and(|s| s.held_link.is_some());
                let occupied = self.session.as_ref().is_some_and(|s| s.tile_at(t).is_some());
                if occupied && !holding_link {
                    // a press on a tile may start a drag; the release decides: on the same hex it opens the settings, on another it moves the tile
                    self.flat_drag = Some(FlatDrag::Hex(t));
                } else {
                    self.flat_popup = None;
                    self.garage_do(garage::GarageAction::Place);
                }
            }
            None => {
                self.flat_popup = None;
                self.flat_element_pick = false;
            }
        }
    }

    /// The left button went up: finish a drag. A haul row dropped on a hex places it; a tile dropped on another hex moves it; on its own hex it opens its settings.
    /// The weapon mounts of the bot, one row each: (label, fire groups).
    fn weapon_rows(s: &garage::Session) -> Vec<(String, u8)> {
        let mut out = Vec::new();
        for p in &s.editor.build.parts {
            let mut n = 0;
            for t in p.tiles.iter().filter(|t| matches!(t.tile_type.as_str(), "Weapon Mount" | "Missile Rack")) {
                n += 1;
                let kind = if t.tile_type == "Missile Rack" { "MISSILES" } else { "MOUNT" };
                out.push((format!("{} {} {}", flat::slot_label(p.slot), kind, n), t.groups));
            }
        }
        out
    }

    /// The same list as `weapon_rows`, as the (part, hex) of each weapon.
    fn group_weapons(&self) -> Vec<(pixbots_build::BodySlot, (i32, i32))> {
        let Some(s) = self.session.as_ref() else { return Vec::new() };
        s.editor.build.parts.iter().flat_map(|p| p.tiles.iter().filter(|t| matches!(t.tile_type.as_str(), "Weapon Mount" | "Missile Rack")).map(move |t| (p.slot, (t.coord.q, t.coord.r)))).collect()
    }

    /// The weapons screen's rows, in the same order as `group_weapons`: what each mount is set to and what it would fire.
    fn weapon_infos(s: &garage::Session) -> Vec<flat::WeaponInfo> {
        let previews = pixbots_build::shots::previews(&s.editor.build, &s.flow);
        let mut out = Vec::new();
        for p in &s.editor.build.parts {
            let mut n = 0;
            for t in p.tiles.iter().filter(|t| matches!(t.tile_type.as_str(), "Weapon Mount" | "Missile Rack")) {
                n += 1;
                let rack = t.tile_type == "Missile Rack";
                let pv = previews.iter().find(|v| v.slot == p.slot && v.coord == (t.coord.q, t.coord.r));
                out.push(flat::WeaponInfo {
                    label: format!("{} {} {}", flat::slot_label(p.slot), if rack { "MISSILES" } else { "MOUNT" }, n),
                    info: pv.map_or("NO ENERGY: IT DOES NOT FIRE".to_string(), |v| format!("{:.0} DMG  {:.1} PER S", v.hits_for(), v.rate)),
                    pattern: (!rack).then_some(t.pattern),
                    mode: rack.then_some(t.mode),
                    charge: pixbots_build::shots::effective_charge(p, t),
                    charge_steps: pixbots_build::shots::charge_options(p, t).len() > 1,
                    degrees: pv.map(|v| v.angle_degrees()).or(t.heading.map(|h| ((h as i32 * 15 + 180).rem_euclid(360)) - 180)),
                    groups: t.groups,
                });
            }
        }
        out
    }

    /// Point the weapon(s) under the dial: `Some(true)` at the cursor (a press or a drag on the disc), `Some(false)` back to automatic.
    fn dial_apply(&mut self, at_cursor: Option<bool>) {
        let (Some(t), true) = (self.weapons_dial, self.gl.is_some()) else { return };
        if self.rebuild_locked() {
            return;
        }
        let heading = if at_cursor == Some(true) {
            let Some(center) = self.flat_layout.as_ref().and_then(|l| l.flat.weapons.as_ref()).and_then(|w| w.dial.as_ref()).map(|d| d.center) else { return };
            let at = self.garage_point();
            Some(flat::dial_heading(center, at))
        } else {
            None
        };
        let tab = self.flat_weapons.unwrap_or(0);
        let Some(s) = self.session.as_mut() else { return };
        let idxs = match t {
            flat::DialTarget::Weapon(i) => vec![i],
            flat::DialTarget::Group => garage::group_members(s, tab),
        };
        if garage::set_headings(s, &idxs, heading) > 0 {
            self.refresh_player_build();
        }
    }

    /// A click on the weapons screen. `hit` is one of its own variants.
    fn weapons_click(&mut self, hit: flat::Hit) {
        if let flat::Hit::WeaponTab(t) = hit {
            self.flat_weapons = Some(t);
        } else if self.rebuild_locked() {
            return;
        } else if let Some(s) = self.session.as_mut() {
            let tab = self.flat_weapons.unwrap_or(0);
            if let Some(m) = garage::weapons_edit(s, tab, hit) {
                s.message = Some((m, 0.0));
            }
        }
        self.refresh_player_build();
        self.flat_layout = None;
    }

    fn flat_release(&mut self) {
        let Some(drag) = self.flat_drag.take() else { return };
        if let Some(g) = self.gl.as_ref() {
            if !self.captured {
                self.garage_cursor = [self.mouse_px[0] - g.size.0 as f32 * 0.5, self.mouse_px[1] - g.size.1 as f32 * 0.5];
            }
        } else {
            return;
        }
        let at = self.garage_point();
        let over = self.flat_layout.as_ref().and_then(|l| l.at(at));
        // a press and release on the same tile only opens its settings; everything else a drag does changes the build
        let looks = matches!((&drag, &over), (FlatDrag::Hex(a), Some(flat::Hit::Hex(b))) if a == b);
        if !looks && !matches!(over, None) && self.rebuild_locked() {
            return;
        }
        if let FlatDrag::Weapon(i) = drag {
            // a weapon dropped on a group box joins that group
            if let Some(flat::Hit::GroupBox(g)) = self.flat_layout.as_ref().and_then(|l| l.at(at)) {
                if let (Some((slot, hex)), Some(s)) = (self.group_weapons().get(i).copied(), self.session.as_mut()) {
                    let c = pixbots_build::HexCoord::new(hex.0, hex.1);
                    let already = s.editor.build.part(slot).and_then(|p| p.tiles.iter().find(|t| t.coord == c)).is_some_and(|t| t.groups >> g & 1 != 0);
                    s.message = Some(if already { (format!("already in group {}", g + 1), 0.0) } else {
                        match s.editor.toggle_group(slot, c, g) {
                            Ok(_) => (format!("added to group {}", g + 1), 0.0),
                            Err(e) => (e.say().to_string(), 0.0),
                        }
                    });
                    self.refresh_player_build();
                }
            }
            self.flat_layout = None;
            return;
        }
        let over = match self.flat_layout.as_ref().and_then(|l| l.at(at)) {
            Some(flat::Hit::Hex(t)) => Some(t),
            _ => None,
        };
        match (drag, over) {
            (FlatDrag::Weapon(_) | FlatDrag::Dial, _) => {}
            (FlatDrag::Row(_), Some(t)) => {
                if let Some(s) = self.session.as_mut() {
                    s.apply(garage::GarageAction::Place, Some(t), self.world.haul_mut());
                }
            }
            (FlatDrag::Hex(src), Some(dst)) if src == dst => self.flat_popup = Some(src),
            (FlatDrag::Hex(src), Some(dst)) => {
                self.flat_popup = None;
                if let Some(s) = self.session.as_mut() {
                    s.move_tile(src, dst, self.world.haul_mut());
                }
            }
            _ => {}
        }
    }

    /// Whether the bot cannot be changed now (a wave is on, or about to start), telling the player so. Every way of changing the build asks this first: a
    /// rebuilt bot is a whole one, so a change mid-wave would be a free repair.
    fn rebuild_locked(&mut self) -> bool {
        let locked = self.last_snap.as_ref().is_some_and(|s| s.game.phase == pixbots_sim::Phase::Fighting || s.game.auto_next.is_some());
        if let (true, Some(s)) = (locked, self.session.as_mut()) {
            s.message = Some(("the bot cannot be rebuilt mid-wave".to_string(), 0.0));
        }
        locked
    }

    fn garage_do(&mut self, a: garage::GarageAction) {
        if !matches!(a, garage::GarageAction::Flow | garage::GarageAction::InvNext | garage::GarageAction::InvPrev | garage::GarageAction::TabNext | garage::GarageAction::TabPrev | garage::GarageAction::ToggleFlat) && self.rebuild_locked() {
            return;
        }
        if matches!(a, garage::GarageAction::Kit | garage::GarageAction::KitAll) {
            self.next_kit(a == garage::GarageAction::KitAll);
            return;
        }
        if matches!(a, garage::GarageAction::Paint(_) | garage::GarageAction::QuickPaint) {
            self.paint_do(a);
            return;
        }
        if let Some(s) = self.session.as_mut() {
            if s.held_link.is_some()
                && matches!(
                    a,
                    garage::GarageAction::Parts | garage::GarageAction::Groups | garage::GarageAction::Weapons | garage::GarageAction::Diy
                )
            {
                s.message = Some(("place the link on the chassis first".to_string(), 0.0));
                return;
            }
        }
        if a == garage::GarageAction::Parts {
            self.flat_parts = if self.flat_parts.is_some() { None } else { Some(Self::read_library(self.world.haul(), &self.owned_shop)) };
            self.flat_layout = None;
            return;
        }
        if a == garage::GarageAction::Weapons {
            self.flat_weapons = if self.flat_weapons.is_some() { None } else { Some(0) };
            self.flat_groups = false;
            self.flat_layout = None;
            return;
        }
        if a == garage::GarageAction::Groups {
            self.flat_groups = !self.flat_groups;
            self.flat_weapons = None;
            self.flat_layout = None;
            return;
        }
        if a == garage::GarageAction::Diy {
            // the DIY builder on the part shown: from wave 100 (the expert kit), Legendary from 200, Mythic from 250
            let wave = self.world.director().wave;
            match (pixbots_build::diy::kit_for(wave), self.session.as_ref().map(|s| s.tab)) {
                (Some(cap), Some(slot)) => {
                    let existing = self.session.as_ref().and_then(|s| s.editor.build.part(slot).cloned());
                    self.builder = builder::Builder::new(slot, existing.as_ref(), cap);
                }
                (None, _) => {
                    if let Some(s) = self.session.as_mut() {
                        s.message = Some(("build it yourself comes with the expert kit, at wave 100".to_string(), 0.0));
                    }
                }
                _ => {}
            }
            return;
        }
        if a == garage::GarageAction::Sculpt {
            if let (Some(b), Some(slot)) = (self.session.as_ref().map(|s| &s.editor.build), self.session.as_ref().map(|s| s.tab)) {
                let chassis = kitted(pixbots_build::Chassis::shaped(&self.args.shape, self.args.look), &self.kit_pick).with_palette(self.livery());
                let parts = pixbots_build::build_meshes(b, &chassis, self.mode);
                let verts = parts.into_iter().find(|p| p.slot == slot).map(|p| p.verts).unwrap_or_default();
                self.sculptor = Some(sculpt::Sculptor::new(slot, verts, &self.sculpts, chassis.style.palette));
            }
            return;
        }
        if a == garage::GarageAction::PaintShop {
            self.paint_shop_open = true;
            return;
        }
        if a == garage::GarageAction::Codex {
            self.flat_codex = !self.flat_codex;
            self.flat_manual_page = 0;
            self.flat_layout = None;
            if let Some(tr) = self.telemetry.as_mut() {
                tr.log_event(self.run_time, if self.flat_codex { "manual_open" } else { "manual_close" }, "\"source\":\"button\"");
            }
            return;
        }
        if a == garage::GarageAction::TestRange {
            if let Some(b) = self.session.as_ref().map(|s| s.editor.build.clone()) {
                let chassis = pixbots_build::Chassis::shaped(&self.args.shape, self.args.look);
                let r = range::run(&b, &chassis, self.args.packets, 10.0);
                if let Some(s) = self.session.as_mut() {
                    s.message = Some((r.say(), 0.0));
                }
            }
            return;
        }
        if a == garage::GarageAction::ToggleFlat {
            self.flat2d = !self.flat2d;
            self.flat_layout = None;
            if let Some(s) = self.session.as_mut() {
                s.message = Some((if self.flat2d { "flat garage screen" } else { "plates in the world" }.to_string(), 0.0));
            }
            return;
        }
        let mut target = self.garage_target();
        // on the flat screen the part tab stands in for "the part under the cursor" when the cursor is not over a hex (the action bar, a key press)
        if self.flat2d && target.is_none() && matches!(a, garage::GarageAction::AutoFill | garage::GarageAction::Rebuild | garage::GarageAction::ScrubNext | garage::GarageAction::ScrubPrev | garage::GarageAction::Drone) {
            target = self.session.as_ref().map(|s| (s.tab, (0, 0)));
        }
        if let Some(s) = self.session.as_mut() {
            let before_msg = s.message.clone();
            s.apply(a, target, self.world.haul_mut());
            if let Some(tr) = self.telemetry.as_mut() {
                match a {
                    garage::GarageAction::FixRouting => {
                        let changed = s.message != before_msg;
                        tr.log_event(self.run_time, "fix_routing", &format!("\"changed\":{changed}"));
                    }
                    garage::GarageAction::AutoFill => tr.log_event(self.run_time, "auto_fill", "\"scope\":\"part\""),
                    garage::GarageAction::AutoFillAll => tr.log_event(self.run_time, "auto_fill", "\"scope\":\"all\""),
                    garage::GarageAction::Flow => {
                        save_show_flow(s.show_flow);
                        tr.log_event(self.run_time, "energy_view", &format!("\"on\":{}", s.show_flow));
                    }
                    garage::GarageAction::Undo => tr.log_event(self.run_time, "undo", ""),
                    garage::GarageAction::Redo => tr.log_event(self.run_time, "redo", ""),
                    _ => {}
                }
            }
        }
    }

    /// Per frame: run the garage script once, push an edited build into the meshes and the sim body, save when asked.
    fn garage_editor_frame(&mut self, dt: f32) {
        if self.session.is_none() {
            return;
        }
        if self.last_snap.is_some() && !self.script.is_empty() {
            for step in std::mem::take(&mut self.script) {
                match step {
                    garage::Step::Grant(name, rarity, n) => {
                        for _ in 0..n {
                            self.world.debug_grant(pixbots_sim::LootDrop::Tile(pixbots_sim::LootTile::new(&name, rarity)));
                        }
                    }
                    garage::Step::Scrap(n) => self.world.haul_mut().scrap += n,
                    garage::Step::Select(name, rarity) => {
                        let ok = self.session.as_mut().map_or(false, |s| s.select(self.world.haul(), &name, rarity));
                        if !ok {
                            eprintln!("[garage] script: no {name} (rarity {rarity}) in the haul");
                        }
                    }
                    garage::Step::KitSlot(i) => self.step_kit(Some(i)),
                    garage::Step::Tab(slot) => {
                        if let Some(s) = self.session.as_mut() {
                            s.tab = slot;
                        }
                    }
                    garage::Step::Act(garage::GarageAction::Kit, _) => self.next_kit(true),
                    garage::Step::Act(garage::GarageAction::KitAll, _) => self.next_kit(true),
                    garage::Step::Act(a @ (garage::GarageAction::Paint(_) | garage::GarageAction::QuickPaint), _) => self.paint_do(a),
                    garage::Step::Act(a, t) => {
                        if let Some(s) = self.session.as_mut() {
                            s.apply(a, t, self.world.haul_mut());
                            if let Some((m, _)) = &s.message {
                                println!("[garage] {m}");
                            }
                        }
                    }
                    garage::Step::FlowOn(on) => {
                        if let Some(s) = self.session.as_mut() {
                            s.show_flow = on;
                        }
                    }
                }
            }
        }
        if !self.in_garage() && self.session.as_ref().is_some_and(|s| s.in_drone()) {
            // the garage closed with a drone's field open: put it back in its bay first
            let t = self.garage_target();
            if let Some(s) = self.session.as_mut() {
                s.apply(garage::GarageAction::Drone, t, self.world.haul_mut());
            }
        }
        let Some(s) = self.session.as_mut() else { return };
        s.tick(dt);
        // stuck: an unfed gun left on the grid for half a minute in the garage gets one pointer at the ways out
        if self.garage && !self.stuck_told {
            self.stuck_for = if s.breaks().is_empty() { 0.0 } else { self.stuck_for + dt.min(0.1) };
            if self.stuck_for > 30.0 {
                self.stuck_told = true;
                self.toasts.push(("STUCK? THE RED RING IS WHERE THE POWER STOPS. FIX ROUTING MENDS IT; THE FIELD MANUAL SHOWS WHY".to_string(), 3, 0.0));
            }
        }
        let (changed, save) = (std::mem::take(&mut s.changed), std::mem::take(&mut s.save_requested));
        // every frame, so the first edit has a baseline to compare with (a count is cheap)
        let n = s.editor.build.tile_count();
        let t = self.started.elapsed().as_secs_f32();
        if let Some(tr) = self.telemetry.as_mut() {
            tr.tiles_now(t, n);
        }
        // a vehicle's grid is not the bot: show it, but leave the bot and its saved build alone
        let vehicle = self.carrier_editing_slot.is_some();
        if changed {
            if vehicle || self.session.as_ref().is_some_and(|s| s.in_drone()) {
                self.refresh_drone_view();
            } else {
                self.refresh_player_build();
            }
        }
        if save && !vehicle {
            self.save_player_build();
        }
    }

    /// A drone's field is open: show its plates in place of the bot's (the bot itself, and the sim, are untouched until it is closed).
    fn refresh_drone_view(&mut self) {
        let Some(b) = self.session.as_ref().map(|s| s.editor.build.clone()) else { return };
        self.build = Some(b);
        if let Some(v) = self.views.first_mut() {
            v.dead.clear();
            v.dirty = true;
        }
    }

    /// The edited build becomes the bot: meshes, mass and mobility, muzzles and hit cubes (the next wave start repairs the body anyway).
    fn refresh_player_build(&mut self) {
        let Some(b) = self.session.as_ref().map(|s| s.editor.build.clone()) else { return };
        let chassis = pixbots_build::Chassis::shaped(&self.args.shape, self.args.look);
        let mass = pixbots_build::bot_mass(&b, &chassis) as f32;
        let torso = b.part(pixbots_build::BodySlot::Torso);
        let cap = pixbots3d_core::torso_capacity(torso.map(|t| t.hexes.len()).unwrap_or(1), torso.map(|t| t.rarity).unwrap_or(0));
        let m = pixbots3d_core::mobility(mass, cap);
        self.world.set_mobility(0, pixbots_sim::Mobility { speed: m.speed, accel: m.accel, turn: m.turn });
        let mz = pixbots_build::muzzles(&b, &chassis);
        if !mz.is_empty() {
            self.world.set_muzzles(0, mz);
        }
        self.world.set_body(0, &pixbots_build::body_spec(&b, &chassis));
        self.world.set_resists(0, pixbots_build::guards::resists(&b, &pixbots_build::simulate_build(&b)));
        self.world.set_heal_beacon(pixbots_build::heal::beacon(&b, &pixbots_build::simulate_build(&b)).map(|p| (p.share, p.interval)));
        self.world.set_shield(pixbots_build::shield::pool_share(&b, &pixbots_build::simulate_build(&b)));
        self.world.set_magnet(pixbots_build::magnet::extra_reach(&b, &pixbots_build::simulate_build(&b)));
        {
            let f = pixbots_build::simulate_build(&b);
            let ck = pixbots_build::cloak::cloak(&b, &f);
            self.world.set_smoke(pixbots_build::smoke::smoke(&b, &f));
            self.world.set_gadgets(pixbots_build::gadgets::gadgets(&b, &f));
            self.world.set_utility(pixbots_build::utility::agility(&b, &f), pixbots_build::utility::anchor(&b, &f), pixbots_build::utility::reactive(&b), pixbots_build::utility::phase(&b, &f));
            self.world.set_cloak(ck.map(|c| c.seconds));
            if let Some(c) = ck {
                self.world.set_cloak_power(c.recharge, c.detect);
                if !self.cloak_tip_seen {
                    self.cloak_tip_seen = true;
                    self.toasts.push(("CLOAK FITTED: B TO VANISH, B AGAIN TO SHOW. FIRING BREAKS IT; YOUR FIRST SHOTS OUT HIT 2.5X".to_string(), 3, 0.0));
                }
            }
            self.world.set_jumpjets(0, Some(pixbots_build::jumpjet::spec(&b, &f)));
        }
        if let Some(k) = self.args.fx_demo {
            self.world.set_fx_demo(k);
        }
        self.world.set_jammer(pixbots_build::jammer::jammer(&b, &pixbots_build::simulate_build(&b)).map(|j| (j.radius, j.strength)));
        if self.args.packets {
            self.world.set_mounts(0, pixbots_build::shots::mount_specs(&b, &chassis, &pixbots_build::simulate_build(&b)));
        }
        if self.args.drones.is_none() {
            self.world.set_drone_bays(&pixbots_build::bay::drone_specs(&b, &pixbots_build::simulate_build(&b)));
        }
        self.build = Some(b);
        if let Some(v) = self.views.first_mut() {
            v.dead.clear();
            v.dirty = true;
        }
    }

    /// The Field Manual's COPY THIS BUILD: put the recipe's torso and arms on the bot (in the maker's own shapes); what they replace goes back in the haul.
    fn copy_recipe(&mut self, recipe: usize) {
        if self.rebuild_locked() {
            return;
        }
        let Some(base) = resolve_build(Some("starter")) else { return };
        let Some(s) = self.session.as_mut() else { return };
        let bot = newgame::recipe_bot(&base, recipe, newgame::maker_of(&s.editor.build));
        use pixbots_build::BodySlot::{LeftArm, RightArm, Torso};
        for part in bot.parts.into_iter().filter(|p| matches!(p.slot, Torso | LeftArm | RightArm)) {
            s.use_part(part, self.world.haul_mut());
        }
        s.flow = s.editor.flow();
        s.message = Some((format!("copied {} from the manual. Old tiles are in the haul; Z undoes a part at a time", ["the hunter", "the siege", "frost and flame"][recipe.min(2)]), 0.0));
        self.refresh_player_build();
        if let Some(tr) = self.telemetry.as_mut() {
            tr.log_event(self.run_time, "copy_build", &format!("\"recipe\":{recipe}"));
        }
        println!("[manual] copied recipe {recipe}");
    }

    /// Frank's garage welcome: one of his two scenes, by the run's seed.
    fn frank_garage_scene(&self) -> Option<pixbots_build::cutscene::Player> {
        let v = if self.args.seed.unwrap_or(1) % 2 == 0 { "a" } else { "b" };
        let path = format!("config/cutscenes/frank_garage_{v}.json");
        match pixbots_build::modfs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| pixbots_build::cutscene::parse_scene(&t)) {
            Ok(scene) => Some(pixbots_build::cutscene::Player::new(scene).with_clips(load_clips())),
            Err(e) => {
                eprintln!("[frank] {path}: {e}");
                None
            }
        }
    }

    /// The first time this save's garage is on screen in a player's run (the story is on), Frank's welcome plays once (P1.5); a file in the
    /// data folder remembers it, so it never plays again.
    fn first_garage_welcome(&mut self) {
        // when his welcome has played out, the manual opens on its first page (he said he would)
        if self.manual_after_welcome && self.cutscene.is_none() && self.in_garage() {
            self.manual_after_welcome = false;
            self.flat_codex = true;
            self.flat_manual_page = 0;
            self.flat_layout = None;
            if let Some(tr) = self.telemetry.as_mut() {
                tr.log_event(self.run_time, "frank_scene_end", "");
                tr.log_event(self.run_time, "manual_open", "\"source\":\"auto\"");
            }
        }
        if self.frank_welcomed || self.story.is_none() || self.cutscene.is_some() || self.args.shot.is_some() || self.tournament.is_some() || !self.in_garage() {
            return;
        }
        self.frank_welcomed = true;
        if let Some(dir) = warroom::data_dir() {
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(dir.join(FRANK_WELCOME_FILE), "seen\n");
        }
        if let Some(p) = self.frank_garage_scene() {
            println!("[frank] the first garage: his welcome plays (once on this save)");
            self.cutscene = Some(p);
            self.manual_after_welcome = true;
        }
    }

    /// Is the title or the first-bot pick on screen (not Frank's welcome, which is a cutscene)?
    fn newgame_open(&self) -> bool {
        self.newgame.as_ref().is_some_and(|n| n.stage != newgame::Stage::Intro)
    }

    fn in_ui_menu(&self) -> bool {
        self.menu.is_some() || self.newgame_open()
    }

    /// True whenever the player needs a free OS cursor (menus, flat garage, cutscenes, sculpting, paint shop, carrier command).
    fn needs_free_cursor(&self) -> bool {
        self.in_ui_menu()
            || (self.in_garage() && self.flat2d)
            || self.cutscene.is_some()
            || self.builder.is_some()
            || self.sculptor.is_some()
            || self.paint_shop_open
            || self.carrier_setup_open
            || self.carrier_command_cursor()
    }

    fn handle_menu_outcome(&mut self, outcome: menu::Outcome, el: &ActiveEventLoop) {
        match outcome {
            menu::Outcome::Resume => {
                self.menu = None;
                save_keys(&self.bindings, self.sens);
            }
            menu::Outcome::MainMenu => {
                save_keys(&self.bindings, self.sens);
                self.relaunch("--new-game", el);
            }
            menu::Outcome::Quit if self.lesson.is_some() => {
                save_keys(&self.bindings, self.sens);
                self.relaunch("--training", el);
            }
            menu::Outcome::Quit => {
                save_keys(&self.bindings, self.sens);
                self.finish(el);
            }
            menu::Outcome::Save => {
                let cleared = self.last_snap.as_ref().is_some_and(|sn| sn.game.phase != pixbots_sim::Phase::Fighting);
                let msg = if !self.saves_runs() {
                    "THIS KIND OF RUN IS NOT SAVED (A DAILY, A PUZZLE, A TEST)".to_string()
                } else {
                    match self.save_run(cleared, None) {
                        Ok(w) => format!("SAVED (A NEW SAVE): LOAD PICKS UP AT WAVE {w}"),
                        Err(e) => format!("COULD NOT SAVE: {e}"),
                    }
                };
                self.toasts.push((msg, 2, 0.0));
                self.menu = None;
            }
            menu::Outcome::SaveFeedback => {
                let msg = match (self.telemetry.as_ref().and_then(|t| t.path()), warroom::data_dir()) {
                    (Some(src), Some(dir)) => {
                        let fb = dir.join("feedback");
                        let _ = std::fs::create_dir_all(&fb);
                        let name = src.file_name().unwrap_or_else(|| std::ffi::OsStr::new("session.jsonl"));
                        let dst = fb.join(name);
                        match std::fs::copy(src, &dst) {
                            Ok(_) => format!("FEEDBACK SAVED: {}", dst.display()),
                            Err(e) => format!("COULD NOT COPY LOG: {e}"),
                        }
                    }
                    _ => "NO SESSION FILE TO EXPORT IN THIS RUN".to_string(),
                };
                if let Some(m) = self.menu.as_mut() {
                    m.note = msg;
                }
            }
            menu::Outcome::LoadSlot(i) => {
                if let Some(name) = self.menu.as_ref().and_then(|m| m.saves.get(i)).map(|s| s.0.clone()) {
                    self.relaunch_with(&["--load", &name], el);
                }
            }
            menu::Outcome::DeleteSlot(_) => {
                if let (Some(name), Some(dir)) = (self.menu.as_mut().and_then(|m| m.deleted.take()), warroom::data_dir()) {
                    runsave::delete_slot(&dir, &name);
                    println!("[save] deleted {name}");
                }
            }
            menu::Outcome::KeysChanged => save_keys(&self.bindings, self.sens),
            menu::Outcome::FeelChanged => {
                if let Some(m) = self.menu.as_ref() {
                    self.feel = m.feel;
                }
                save_feel(self.feel);
                self.apply_feel();
                save_prefs();
            }
            menu::Outcome::VolumesChanged => {
                if let Some(m) = self.menu.as_ref() {
                    self.volumes = m.volumes;
                }
                self.audio.set_volumes(self.volumes[0], self.volumes[1], self.volumes[2]);
                save_volumes(self.volumes);
            }
            menu::Outcome::Nothing => {}
        }
    }

    fn newgame_outcome(&mut self, el: &ActiveEventLoop, o: newgame::Outcome) {
        match o {
            newgame::Outcome::Nothing => {}
            newgame::Outcome::Quit => self.finish(el),
            // today's seeded table: start the game again with --daily (the world is built from the seed at launch)
            newgame::Outcome::Daily => self.relaunch("--daily", el),
            newgame::Outcome::CarrierMode => self.relaunch("--carrier-mode", el),
            newgame::Outcome::CarrierDuel => self.relaunch("--carrier-duel", el),
            newgame::Outcome::Mode(i, host) => {
                if let Some((slug, _, _)) = modes::list().get(i) {
                    // your newest saved bot goes in (or the starter, with no save)
                    let build = warroom::data_dir().and_then(|d| runsave::read(&d)).map(|(_, b)| b.to_string_lossy().to_string());
                    match build {
                        Some(b) if host => self.relaunch_with(&["--host", "--mode", slug, "--build", &b], el),
                        None if host => self.relaunch_with(&["--host", "--mode", slug], el),
                        Some(b) => self.relaunch_with(&["--mode", slug, "--build", &b], el),
                        None => self.relaunch_with(&["--mode", slug], el),
                    }
                }
            }
            newgame::Outcome::LanLook => {
                let found = pixbots_net::discover::discover(std::time::Duration::from_millis(700));
                if let Some(n) = self.newgame.as_mut() {
                    n.servers = found
                        .iter()
                        .map(|(a, i)| (a.to_string(), i.name.to_uppercase(), format_lan_row(i)))
                        .collect();
                    n.sel = n.sel.min(n.servers.len() + 1);
                }
            }
            newgame::Outcome::LanJoin(i) => {
                if let Some(addr) = self.newgame.as_ref().and_then(|n| n.servers.get(i)).map(|s| s.0.clone()) {
                    // your newest saved bot goes in (or the starter, with no save)
                    let build = warroom::data_dir().and_then(|d| runsave::read(&d)).map(|(_, b)| b.to_string_lossy().to_string());
                    match build {
                        Some(b) => self.relaunch_with(&["--connect", &addr, "--build", &b], el),
                        None => self.relaunch_with(&["--connect", &addr], el),
                    }
                }
            }
            newgame::Outcome::LanTyped => {
                let typed = self.newgame.as_ref().map(|n| n.typed.clone()).unwrap_or_default();
                let addr = lan::resolve(&typed).unwrap_or(typed);
                if addr.ends_with(&format!(":{}", pixbots_net::LOBBY_PORT)) {
                    // a lobby: its games join the list
                    let listed = pixbots_net::lobby::list(&addr);
                    if let Some(n) = self.newgame.as_mut() {
                        match listed {
                            Ok(v) => {
                                for l in v {
                                    let i = &l.info;
                                    n.servers.push((l.addr.clone(), i.name.to_uppercase(), format_lan_row(i)));
                                }
                                n.typed = format!("{addr}: LISTED");
                            }
                            Err(e) => n.typed = format!("{addr}: {}", e.to_string().to_uppercase()),
                        }
                    }
                } else {
                    let build = warroom::data_dir().and_then(|d| runsave::read(&d)).map(|(_, b)| b.to_string_lossy().to_string());
                    match build {
                        Some(b) => self.relaunch_with(&["--connect", &addr, "--build", &b], el),
                        None => self.relaunch_with(&["--connect", &addr], el),
                    }
                }
            }
            newgame::Outcome::LanHost(kind) => {
                let build = warroom::data_dir().and_then(|d| runsave::read(&d)).map(|(_, b)| b.to_string_lossy().to_string());
                match build {
                    Some(b) => self.relaunch_with(&["--host", "--game-type", kind, "--build", &b], el),
                    None => self.relaunch_with(&["--host", "--game-type", kind], el),
                }
            }
            newgame::Outcome::Lesson(i) => {
                if let Some(id) = self.course.lessons.get(i).map(|l| l.id.clone()) {
                    self.relaunch_with(&["--lesson", &id], el);
                }
            }
            newgame::Outcome::Load => self.menu = Some(menu::Menu::load_only(save_list())),
            newgame::Outcome::Settings => {
                let mut m = menu::Menu::settings_only();
                m.volumes = self.volumes;
                m.feel = self.feel;
                self.menu = Some(m);
            }
            newgame::Outcome::QuickStart => {
                if let Some(((m, b), d)) = self.newgame.as_ref().and_then(|n| n.last.map(|l| (l, n.difficulty))) {
                    self.story_training = false;
                    self.lesson = None;
                    self.lesson_base = None;
                    self.set_difficulty(d);
                    self.apply_pick(m, b);
                }
            }
            newgame::Outcome::Start(m, b, d) => {
                save_pick(m, b, d);
                self.set_difficulty(d);
                self.apply_pick(m, b);
                if let Some(tr) = self.telemetry.as_mut() {
                    let maker = newgame::MAKERS.get(m).map_or("unknown", |mk| mk.name);
                    let diff = format!("{:?}", self.world.difficulty()).to_lowercase();
                    tr.new_game_start(self.run_time, maker, &diff, !self.frank_welcomed);
                }
                if self.story.is_some() {
                    if let Some(first) = self.course.lessons.iter().find(|l| l.chapter == 1 && !self.train_progress.done.contains(&l.id)) {
                        self.story_training = true;
                        self.lesson = training::Run::new(&self.course, &first.id);
                        self.lesson_base = None;
                    }
                }
            }
        }
    }

    /// Start the game again with one more switch (`--daily`, `--continue`), keeping the rest, and close this one.
    fn relaunch(&mut self, switch: &str, el: &ActiveEventLoop) {
        self.relaunch_with(&[switch], el);
    }

    /// The same with several words (`--load NAME`).
    fn relaunch_with(&mut self, extra: &[&str], el: &ActiveEventLoop) {
        let switch = extra.join(" ");
        let Ok(raw_exe) = std::env::current_exe() else { return };
        let exe = match raw_exe.to_str().and_then(|s| s.strip_suffix(" (deleted)")) {
            Some(clean) => std::path::PathBuf::from(clean),
            None => raw_exe,
        };
        let mut args: Vec<String> = Vec::new();
        let mut it = std::env::args().skip(1);
        while let Some(a) = it.next() {
            match a.as_str() {
                "--daily" | "--continue" | "--new-game" | "--training" | "--host" | "--carrier-mode" | "--carrier" | "--carrier-duel" => {}
                "--mode" | "--game-type" | "--load" | "--lesson" | "--connect" => {
                    it.next();
                }
                _ => args.push(a),
            }
        }
        args.extend(extra.iter().map(|s| s.to_string()));
        match std::process::Command::new(&exe).args(args).spawn() {
            Ok(_) => self.finish(el),
            Err(e) => {
                eprintln!("[game] could not start again with {switch} ({}): {e}", exe.display());
                self.toasts.push((format!("COULD NOT RELAUNCH: {e}"), 3, 0.0));
            }
        }
    }

    /// The difficulty picked on the new-game screen (an index into `Difficulty::ALL`), for the sim and for the enemies to come.
    fn set_difficulty(&mut self, d: usize) {
        let d = pixbots_sim::Difficulty::ALL[d.min(pixbots_sim::Difficulty::ALL.len() - 1)];
        if d != self.args.difficulty {
            self.args.difficulty = d;
            self.world.set_difficulty(d, self.args.hp_cap);
            self.enemy_band = u32::MAX; // the roster is built again with the new difficulty's grading before the first wave
            self.plan_armed = false;
        }
        println!("[game] difficulty: {}", d.name());
    }

    /// Runs that are saved: a player's run (not a daily, a puzzle, a tournament test, a lineup or a screenshot).
    fn saves_runs(&self) -> bool {
        self.game_enabled && self.wave_curve && !self.args.daily && self.args.lesson.is_none() && self.args.puzzle.is_none() && self.args.championship.is_none() && self.args.lineup.is_none()
    }

    /// Write the run (`runsave`): the wave it picks up at (the next after a clear, else this one again), the score, lives, stash, bot, difficulty,
    /// maker and story. Returns that wave.
    fn save_run(&mut self, cleared: bool, slot: Option<&str>) -> Result<u32, String> {
        // the loaned spares are not your bot: saving them would replace it
        if self.spares_backup.is_some() {
            return Err("on the loaned spares: save again after the tournament".to_string());
        }
        let dir = warroom::data_dir().ok_or("no data folder")?;
        let build = self.session.as_ref().map(|s| s.editor.build.clone()).or_else(|| self.build.clone()).ok_or("no bot to save")?;
        let g = self.last_snap.as_ref().map(|sn| sn.game).ok_or("the game has not started")?;
        let wave = runsave::resume_wave(g.wave, cleared);
        let (tiles, parts, scrap) = runsave::from_haul(self.world.haul());
        let difficulty = pixbots_sim::Difficulty::ALL.iter().position(|d| *d == self.args.difficulty).unwrap_or(1);
        let upgraded = runsave::upgraded_of(self.world.haul());
        let r = runsave::RunSave { wave, score: g.score, lives: g.lives, difficulty, maker: load_pick().map(|p| p.0), tiles, upgraded, parts, scrap, story_wave: self.story_wave, story: self.story.as_ref().map(|(_, st)| st.clone()), ..Default::default() };
        let name = slot.map(str::to_string).unwrap_or_else(|| runsave::new_name(&dir));
        runsave::write_slot(&dir, &name, &r, &build)?;
        Ok(wave)
    }

    /// Training: count what the lesson asks for and check its goal; in a normal run, offer each new thing's lesson once (a toast).
    fn training_frame(&mut self) {
        let Some(snap) = self.last_snap.as_ref() else { return };
        let Some(me) = snap.mechs.first().copied() else { return };
        if self.lesson.is_none() {
            // first-time offers (never in the title, a tournament or a test of nothing)
            if !self.game_enabled || self.newgame_open() || self.tournament.is_some() {
                return;
            }
            let mut topics: Vec<&str> = Vec::new();
            if snap.vehicles.iter().any(|v| v.active() && v.team != 0) {
                topics.push("vehicle");
            }
            if !snap.statuses.is_empty() {
                topics.push("status");
            }
            if self.draft_offer.is_some() {
                topics.push("draft");
            }
            if !snap.clouds.is_empty() {
                topics.push("smoke");
            }
            if !snap.picked.is_empty() {
                topics.push("loot");
            }
            // the Lance turns up: in the haul or on the bot (Grog's lesson)
            let lance = |t: &str| t == "Lance Mount";
            if self.world.haul().tiles.iter().any(|(t, _)| lance(&t.tile_type)) || self.session.as_ref().is_some_and(|s| s.editor.build.parts.iter().any(|p| p.tiles.iter().any(|t| lance(&t.tile_type)))) {
                topics.push("lance");
            }
            // a DIY kit arrives (waves 100, 200 and 250): say so once, with where to find it
            if let Some(cap) = pixbots_build::diy::kit_for(snap.game.wave) {
                if cap > self.diy_announced {
                    self.diy_announced = cap;
                    self.toasts.push((format!("{} UNLOCKED: BUILD IT YOURSELF (GARAGE, BUILD TOOLS)", pixbots_build::diy::kit_name(cap)), 1, 0.0));
                }
            }
            let mut changed = false;
            for t in topics {
                if let Some(l) = self.course.lesson_for_topic(t) {
                    if !self.train_progress.done.contains(&l.id) && self.train_progress.offer(t) {
                        self.toasts.push((format!("NEW: {}. TRAINING HAS A LESSON ON IT (TITLE MENU)", l.title), 1, 0.0));
                        changed = true;
                    }
                }
            }
            if changed {
                if let Some(d) = warroom::data_dir() {
                    self.train_progress.save(&d);
                }
            }
            return;
        }
        let fire = self.world.fire_state(0);
        let edits = self.session.as_ref().map_or(0, |s| s.editor.edits());
        // a quiet lesson (it asked for no enemies): stand them down and keep the wave open, so nothing interrupts it; the haul lesson
        // lays three tiles on the table ahead to walk over
        if snap.game.phase == pixbots_sim::Phase::Fighting && !self.args.enemies_set && snap.game.enemies_left > 0 {
            self.world.quiet_lesson();
        }
        if self.lesson_base.is_none() && self.lesson.as_ref().is_some_and(|l| l.lesson.goal.kind == "pickup") {
            let (s, c) = me.torso_yaw.sin_cos();
            for (k, (kind, rarity)) in [("Amplifier", 1u8), ("Reflector", 2), ("Splitter", 1)].into_iter().enumerate() {
                let d = 25.0 + 15.0 * k as f32;
                self.world.place_pickup([me.pos[0] + s * d, 0.0, me.pos[2] - c * d], pixbots_sim::LootDrop::Tile(pixbots_sim::LootTile::new(kind, rarity)));
            }
        }
        let snap = self.last_snap.as_ref().unwrap();
        let base = self.lesson_base.get_or_insert_with(|| LessonBase { kills: snap.game.kills, fire, edits, last: me.pos, build: self.session.as_ref().map(|s| s.editor.build.clone()) });
        if base.build.is_none() {
            base.build = self.session.as_ref().map(|s| s.editor.build.clone()); // the garage opened after the lesson began
        }
        let mut sig = self.lesson.as_ref().map(|l| l.signals.clone()).unwrap_or_default();
        let step = (me.pos[0] - base.last[0]).hypot(me.pos[2] - base.last[2]);
        if step < 30.0 {
            sig.walked += step;
        }
        base.last = me.pos;
        let twist = (me.torso_yaw - me.leg_yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        sig.twisted |= twist.abs() > 0.9;
        sig.height = sig.height.max(me.pos[1]);
        sig.kills = snap.game.kills.saturating_sub(base.kills);
        sig.group_changed |= fire.0 != base.fire.0;
        sig.mode_changed |= fire.1 != base.fire.1;
        sig.cleared |= snap.game.phase == pixbots_sim::Phase::Cleared;
        sig.edits = edits.saturating_sub(base.edits) as u32;
        if let (Some(b0), Some(s)) = (base.build.as_ref(), self.session.as_ref()) {
            let elem = |b: &pixbots_build::model::Build| -> Vec<(u8, i32, i32, Option<u8>)> { b.parts.iter().flat_map(|p| p.tiles.iter().map(move |t| (p.slot as u8, t.coord.q, t.coord.r, t.syn))).collect() };
            let before = elem(b0);
            sig.elements_changed = elem(&s.editor.build).iter().filter(|t| before.iter().any(|b| b.0 == t.0 && b.1 == t.1 && b.2 == t.2 && b.3 != t.3)).count() as u32;
        }
        sig.puzzle_solved |= self.puzzle.as_ref().is_some_and(|p| p.2);
        sig.status_seen |= !snap.statuses.is_empty();
        sig.weak_hits += snap.crits.len() as u32;
        sig.smoked |= !snap.clouds.is_empty();
        sig.picked_up += snap.picked.len() as u32;
        sig.drafted |= self.drafted;
        sig.warroom |= self.warroom.as_ref().is_some_and(|w| w.open);
        sig.lanced |= !snap.lances.is_empty();
        let Some(run) = self.lesson.as_mut() else { return };
        run.signals = sig;
        if run.check() {
            let id = run.lesson.id.clone();
            println!("[training] lesson {id} done");
            self.audio.sfx(pixbots_audio::sfx::Sfx::WaveClear, 0.0, None);
            if let Some(d) = warroom::data_dir() {
                if let Some((ch, reward)) = self.train_progress.finish(&self.course, &id) {
                    self.paint.money = self.paint.money.saturating_add(reward);
                    save_paint(&self.paint);
                    let name = self.course.chapters.iter().find(|c| c.n == ch).map_or(String::new(), |c| c.name.clone());
                    self.toasts.push((format!("CHAPTER {ch} DONE: {name}. +{reward} PAINT MONEY"), 3, 0.0));
                }
                self.train_progress.save(&d);
            }
        }
    }

    /// The lesson panel: who teaches, what to do, how far along, and what to press once it is done.
    fn lesson_hud(&self) -> Option<hud::LessonHud> {
        let run = self.lesson.as_ref()?;
        let key = |name: &str| scenario::action_named(name).and_then(|a| self.bindings.key_for(a)).map(menu::key_name);
        let lines: Vec<String> = if run.done { vec![training::with_keys(&run.lesson.done, &key)] } else { run.lesson.say.iter().map(|l| training::with_keys(l, &key)).collect() };
        let last = self.course.next_after(&run.lesson.id).is_none();
        let goal = if self.story_training && !run.done {
            format!("{}   (I: I KNOW THIS — SKIP)", training::goal_line(&run.lesson.goal, &run.signals))
        } else {
            training::goal_line(&run.lesson.goal, &run.signals)
        };
        Some(hud::LessonHud {
            teacher: run.teacher.to_uppercase(),
            title: run.lesson.title.clone(),
            lines,
            goal,
            progress: training::progress(&run.lesson.goal, &run.signals),
            done: run.done.then(|| if last { "DONE.  ENTER: BACK TO TRAINING".to_string() } else { "DONE.  ENTER: NEXT LESSON    ESC, QUIT: BACK TO TRAINING".to_string() }),
        })
    }

    /// Fire held two seconds in a fight and nothing of ours went out: log why (the sim's view and the app's), once until a shot goes out,
    /// and say it on screen. A bug report that cannot be reproduced gets its evidence here (2026-11-29).
    fn guns_silent_frame(&mut self, dt: f32) {
        let Some(sn) = self.last_snap.as_ref() else { return };
        let fighting = sn.game.phase == pixbots_sim::Phase::Fighting && !sn.mechs.first().is_some_and(|m| m.dead);
        let held = self.held.held(Action::Fire1) || self.held.held(Action::Fire2);
        if sn.fired.iter().any(|f| f.owner == 0) || !fighting || !held || self.menu.is_some() {
            if sn.fired.iter().any(|f| f.owner == 0) {
                self.silent_told = false;
            }
            self.silent_for = 0.0;
            return;
        }
        self.silent_for += dt.min(0.1);
        if self.silent_for >= 2.0 && !self.silent_told {
            self.silent_told = true;
            let app = format!("in garage {}, cutscene {}, photo {}, freecam {}, cursor {}, lesson {}", self.in_garage(), self.cutscene.is_some(), self.photo.is_some(), self.freecam, self.cursor_mode, self.lesson.is_some());
            let sim = self.world.guns_report();
            println!("[guns] fire held 2 s and nothing went out. sim: {sim}. app: {app}");
            let toast = self.world.guns_silent_hint().unwrap_or_else(|| "YOUR GUNS ARE NOT FIRING — PRESS TAB TO CHECK ENERGY ROUTING".to_string());
            if let Some(tr) = self.telemetry.as_mut() {
                tr.log_event(self.run_time, "silent_gun_toast", &format!("\"msg\":\"{}\"", telemetry::Tracker::esc_str(&toast)));
            }
            self.toasts.push((toast, 1, 0.0));
        }
    }

    /// "Saddled with the spares" (the user, 2026-11-29): for this tournament the player's bot is a random set of components from different
    /// makers that fits the league; their own bot is kept aside and comes back when the tournament ends.
    fn saddle_with_spares(&mut self, league_rarity: u8, wave: u32) {
        let spares = pixbots_build::displacement::spares(league_rarity, (self.run_seed as u32) ^ wave);
        if self.spares_backup.is_none() {
            self.spares_backup = self.build.clone();
            // the player keeps their hexes: a copy of every movable tile on their bot goes into the haul to build the spares out with
            self.spares_copies = self.build.as_ref().map(|b| b.parts.iter().flat_map(|p| p.tiles.iter()).filter(|t| !t.is_fixed && !pixbots_sim::loot::is_plumbing(&t.tile_type) && t.tile_type != "Core Reactor").map(|t| pixbots_sim::LootTile::new(&t.tile_type, t.rarity)).collect()).unwrap_or_default();
            for t in self.spares_copies.clone() {
                self.world.haul_mut().give(t);
            }
        }
        if let Some(s) = self.session.as_mut() {
            s.editor = pixbots_build::editor::Editor::new(spares);
        }
        self.refresh_player_build();
        // into the garage to build them out; the tournament starts when it is closed
        self.garage = true;
        self.world.note_garage_visit();
        self.world.set_wave_hold(true);
        self.toasts.push(("SADDLED WITH THE SPARES: ODD PARTS FROM EVERY MAKER FOR THIS TOURNAMENT".to_string(), 3, 0.0));
        self.toasts.push(("YOUR TILES ARE IN YOUR HAUL: BUILD THE SPARES OUT, THEN LEAVE THE GARAGE. YOU GET EVERYTHING BACK AFTER".to_string(), 3, 0.0));
        println!("[tournament] wave {wave}: saddled with the spares (displacement {})", pixbots_build::displacement::of(self.build.as_ref().unwrap_or(&pixbots_build::Build { name: String::new(), parts: Vec::new() })));
    }

    /// The LAN session's frame (lan.rs): connect once (`--connect`), then act on what the server says: seats, the start of a match (the
    /// world is replaced by the match's, and the other players' bots get their own models), its end, and the connection going.
    fn lan_frame(&mut self) {
        if self.args.host && self.lan_server.is_none() && !self.lan_tried {
            // host: a server inside this game (answering LAN probes), then join it like anyone else
            let settings = lan::server_settings(&std::env::args().collect::<Vec<_>>()).unwrap_or_default();
            match pixbots_net::server::spawn(settings, Some(pixbots_net::DISCOVERY_PORT), |s| println!("{s}")) {
                Ok(h) => {
                    self.args.connect = Some(format!("127.0.0.1:{}", h.port));
                    self.toasts.push((format!("LAN: HOSTING ON PORT {}. OTHERS FIND YOU UNDER MULTIPLAYER", h.port), 1, 0.0));
                    self.lan_server = Some(h);
                }
                Err(e) => {
                    self.lan_tried = true;
                    self.toasts.push((format!("LAN: COULD NOT HOST: {}", e.to_string().to_uppercase()), 3, 0.0));
                }
            }
        }
        if self.lan.is_none() && !self.lan_tried {
            if let Some(target) = self.args.connect.clone() {
                self.lan_tried = true;
                let name = self.args.player_name.clone().unwrap_or_else(|| "Player".to_string());
                let build = self.build.as_ref().map(pixbots_build::save::to_json).unwrap_or_default();
                let p = self.livery();
                let look = pixbots_net::msg::Look { kit: self.kit_pick.to_text(), paint: Some([p.primary, p.secondary, p.accent]) };
                match lan::Lan::connect(&target, &name, &build, look) {
                    Ok(l) => {
                        println!("[lan] connected to {}", l.addr);
                        self.toasts.push((format!("LAN: JOINING {}", l.addr), 1, 0.0));
                        self.lan = Some(l);
                    }
                    Err(e) => {
                        println!("[lan] {e}");
                        self.toasts.push((format!("LAN: {}", e.to_uppercase()), 3, 0.0));
                    }
                }
            }
        }
        let Some(l) = self.lan.as_mut() else { return };
        for h in l.poll() {
            match h {
                lan::Happening::Say(t) => {
                    println!("[lan] {t}");
                    self.toasts.push((t, 1, 0.0));
                }
                lan::Happening::Start { seed, entrants, you, settings } => {
                    let map_label = if settings.map_type.is_empty() { "bare" } else { settings.map_type.as_str() };
                    println!("[lan] the match begins ({}, map: {map_label}): {} (you are bot {you}, seed {seed})", settings.game_type.label(), entrants.iter().map(|e| e.name.as_str()).collect::<Vec<_>>().join(", "));
                    // the others' bots: their builds join the roster's, and their view kind points at them (the remap draws you first)
                    self.roster.builds.truncate(self.roster.base_len);
                    self.lan_looks.clear();
                    self.lan_kinds = entrants
                        .iter()
                        .enumerate()
                        .map(|(j, e)| {
                            if j == you as usize {
                                0
                            } else {
                                self.roster.builds.push(pixbots_build::load::parse_build(&e.build).unwrap_or_else(|_| pixbots_net::setup::starter()));
                                let kind = self.roster.builds.len() as u16;
                                let paint = e.look.paint.map(|p| pixbots_build::Palette { primary: p[0], secondary: p[1], accent: p[2] });
                                self.lan_looks.insert(kind, (pixbots_build::kit::KitSet::parse(&e.look.kit), paint));
                                kind
                            }
                        })
                        .collect();
                    if let Some(g) = self.gl.as_ref() {
                        for v in self.views.drain(..) {
                            if let Some(old) = v.gpu {
                                g.scene.free_bot(&g.gl, old);
                            }
                        }
                    }
                    self.close_garage();
                    let goal = match settings.game_type {
                        pixbots_net::msg::GameType::Ffa => "LAST ONE STANDING WINS",
                        pixbots_net::msg::GameType::Teams => "2-TEAM MATCH: LAST TEAM STANDING WINS",
                        pixbots_net::msg::GameType::Coop => if settings.boss_run { "CO-OP BOSS RUN: SURVIVE THE WAVES" } else { "CO-OP: SURVIVE THE WAVES" },
                        pixbots_net::msg::GameType::Carrier => "CARRIER RTS: COMMAND YOUR FLEET AND AIR WING",
                    };
                    self.toasts.push((format!("LAN: FIGHT! {} BOTS, {goal}", entrants.len()), 2, 0.0));
                }
                lan::Happening::VoteContinue(wave) => {
                    self.toasts.push((format!("LAN CO-OP WAVE {wave} CLEARED! PRESS Y TO CONTINUE OR N TO LEAVE"), 4, 0.0));
                }
                lan::Happening::Over(name) => {
                    println!("[lan] the match is over: {name} wins");
                    self.toasts.push((format!("LAN: {} WINS. NEXT MATCH IN A MOMENT", name.to_uppercase()), 3, 0.0));
                }
                lan::Happening::Closed(r) => {
                    println!("[lan] {r}");
                    self.toasts.push((format!("LAN: {r}"), 3, 0.0));
                    self.lan = None;
                    return;
                }
            }
        }
    }

    /// A key in the DIY builder: turn the camera, mirror, fit the part (Enter) or put the builder away (Esc).
    fn builder_key(&mut self, code: winit::keyboard::KeyCode) {
        use winit::keyboard::KeyCode as K;
        let Some(b) = self.builder.as_mut() else { return };
        match code {
            K::ArrowLeft | K::KeyA => b.yaw -= 0.15,
            K::ArrowRight | K::KeyD => b.yaw += 0.15,
            K::ArrowUp | K::KeyW => b.pitch = (b.pitch + 0.1).min(1.4),
            K::ArrowDown | K::KeyS => b.pitch = (b.pitch - 0.1).max(-1.2),
            K::KeyM => b.mirror = !b.mirror,
            K::Escape => {
                self.builder = None;
                if let Some(g) = &self.gl {
                    g.scene.set_builder(None);
                }
            }
            K::Enter | K::NumpadEnter => self.builder_finish(),
            _ => {}
        }
    }

    /// Fit the built part to the bot: it replaces the part in its slot, whose tiles go to the haul, and the garage's grid takes it from here.
    fn builder_finish(&mut self) {
        let Some(b) = self.builder.as_ref() else { return };
        let part = match b.finish() {
            Ok(p) => p,
            Err(e) => {
                if let Some(b) = self.builder.as_mut() {
                    b.message = e.to_uppercase();
                }
                return;
            }
        };
        let (slot, rarity, n) = (part.slot, part.rarity, part.hexes.len());
        let saved_part = part.clone();
        let result = self.session.as_mut().map(|s| s.editor.replace_part(part));
        match result {
            Some(Ok(displaced)) => {
                for t in displaced {
                    self.world.haul_mut().give(pixbots_sim::LootTile::new(&t.tile_type, t.rarity));
                }
                Self::save_diy_part(&saved_part);
                self.builder = None;
                if let Some(g) = &self.gl {
                    g.scene.set_builder(None);
                }
                self.refresh_player_build();
                if let Some(s) = self.session.as_mut() {
                    s.flow = s.editor.flow();
                    s.message = Some((format!("your built {:?} is on: {n} hexes, {}. Its old tiles are in the haul", slot, pixbots_sim::loot::RARITY_NAMES[rarity.min(4) as usize].to_lowercase()), 0.0));
                }
                println!("[diy] fitted a built {slot:?}: {n} blocks, rarity {rarity}");
            }
            Some(Err(e)) => {
                if let Some(b) = self.builder.as_mut() {
                    b.message = e.say().to_uppercase();
                }
            }
            None => {}
        }
    }

    fn sculptor_key(&mut self, code: winit::keyboard::KeyCode) {
        use pixbots_build::sculpt::SculptShape as S;
        use winit::keyboard::KeyCode as K;
        let ctrl = self.ctrl_down;
        let shift = self.shift_down;
        let Some(sc) = self.sculptor.as_mut() else { return };
        match code {
            K::KeyZ if ctrl => sc.undo(),
            K::KeyY if ctrl => sc.redo(),
            K::KeyD if shift => sc.duplicate_active(),
            K::Digit1 => sc.spawn(S::Cylinder),
            K::Digit2 => sc.spawn(S::Box),
            K::Digit3 => sc.spawn(S::Sphere),
            K::Digit4 => sc.spawn(S::Cone),
            K::Digit5 => sc.spawn(S::Wedge),
            K::KeyB => sc.cycle_brush(),
            K::KeyX => {
                sc.mirror_x = !sc.mirror_x;
                sc.message = format!("LIVE X-SYMMETRY: {}", if sc.mirror_x { "ON" } else { "OFF" });
            }
            K::KeyU => sc.subdivide_active(),
            K::KeyC => sc.cycle_color(),
            K::KeyF => sc.snap_to_plate(),
            K::KeyR => sc.cycle_scale_axis(),
            K::Comma => sc.adjust_strength(-0.05),
            K::Period => sc.adjust_strength(0.05),
            K::BracketLeft => sc.taper_active(-0.1, -0.1),
            K::BracketRight => sc.taper_active(0.1, 0.1),
            K::KeyW => sc.nudge_active(0.0, 0.0, -0.3),
            K::KeyS => sc.nudge_active(0.0, 0.0, 0.3),
            K::KeyA => sc.nudge_active(-0.3, 0.0, 0.0),
            K::KeyD => sc.nudge_active(0.3, 0.0, 0.0),
            K::ArrowUp => sc.nudge_active(0.0, 0.3, 0.0),
            K::ArrowDown => sc.nudge_active(0.0, -0.3, 0.0),
            K::ArrowLeft | K::KeyQ => {
                let axis = if shift { 0 } else if ctrl { 2 } else { 1 };
                sc.rotate_active(axis, -0.2);
            }
            K::ArrowRight | K::KeyE => {
                let axis = if shift { 0 } else if ctrl { 2 } else { 1 };
                sc.rotate_active(axis, 0.2);
            }
            K::Equal | K::NumpadAdd => sc.scale_active(1.1),
            K::Minus | K::NumpadSubtract => sc.scale_active(0.9),
            K::KeyM => sc.mirror_active(),
            K::Delete | K::Backspace => sc.delete_active(),
            K::Escape => {
                self.sculptor = None;
                self.sculpt_dragging = false;
                self.sculpt_orbiting = false;
                if let Some(g) = &self.gl {
                    g.scene.set_sculpt(None);
                }
            }
            K::Enter | K::NumpadEnter => self.sculptor_finish(),
            _ => {}
        }
    }

    fn sculptor_finish(&mut self) {
        let Some(sc) = self.sculptor.take() else { return };
        self.sculpt_dragging = false;
        self.sculpt_orbiting = false;
        self.sculpts = sc.into_set();
        self.sculpts.save_default();
        if let Some(g) = &self.gl {
            g.scene.set_sculpt(None);
        }
        for v in &mut self.views {
            if v.kind == 0 {
                v.dirty = true;
            }
        }
        if let Some(s) = self.session.as_mut() {
            s.message = Some(("kit sculpts saved and attached".to_string(), 0.0));
        }
    }

    fn paint_shop_key(&mut self, code: winit::keyboard::KeyCode) {
        use winit::keyboard::KeyCode as K;
        match code {
            K::Digit1 | K::KeyP => self.paint_do(garage::GarageAction::Paint(0)),
            K::Digit2 | K::KeyO => self.paint_do(garage::GarageAction::Paint(1)),
            K::Digit3 | K::KeyI => self.paint_do(garage::GarageAction::Paint(2)),
            K::KeyQ => self.paint_do(garage::GarageAction::QuickPaint),
            K::KeyK => self.garage_do(garage::GarageAction::Kit),
            K::KeyL => self.garage_do(garage::GarageAction::KitAll),
            K::Escape | K::Enter | K::NumpadEnter => {
                self.paint_shop_open = false;
                if let Some(g) = &self.gl {
                    g.scene.set_paint_bench(None);
                }
            }
            _ => {}
        }
    }

    fn paint_shop_lines(&self) -> Vec<String> {
        vec![
            format!("PAINT SHOP   WALLET: {} MONEY   KIT: {}", self.paint.money, self.kit_pick.encode().to_uppercase()),
            self.paint.describe().to_uppercase(),
            "1/P MAIN   2/O LIMBS   3/I TRIM   Q QUICK PAINT   K CYCLE KIT   L ALL KITS   ESC/ENTER BACK".to_string(),
        ]
    }

    /// Whether the draft's cards are up: an offer waiting, on the table between waves, nothing else open.
    fn draft_open(&self) -> bool {
        self.draft_offer.is_some()
            && !self.garage
            && self.cutscene.is_none()
            && self.menu.is_none()
            && self.last_snap.as_ref().is_some_and(|s| s.game.phase == pixbots_sim::Phase::Cleared)
    }

    /// Keep card `k` of the draft: the tile goes in the haul.
    fn draft_pick(&mut self, k: usize) {
        if let Some((wave, tiles)) = self.draft_offer.take() {
            let t = tiles[k.min(2)].clone();
            if let Some(tr) = self.telemetry.as_mut() {
                tr.log_event(self.run_time, "draft_pick", &format!("\"wave\":{wave},\"choice\":{k},\"tile\":\"{}\"", telemetry::Tracker::esc_str(&t.tile_type)));
            }
            self.toasts.push((format!("DRAFTED: {} {}", pixbots_sim::loot::RARITY_NAMES[t.rarity.min(4) as usize], t.tile_type).to_uppercase(), t.rarity, 0.0));
            println!("[draft] wave {wave}: kept {} ({})", t.tile_type, t.rarity);
            self.world.haul_mut().give(t);
            self.drafted = true;
            self.world.set_wave_hold(false);
            self.audio.sfx(pixbots_audio::sfx::Sfx::WaveClear, 0.0, None);
        }
    }

    /// Start the run with the pick: the maker's body kit and house livery on the chosen first build, and the maker's signature tile in the haul.
    /// A build named on the command line (a shortcut's testbed) is kept: the pick then brings the maker's kit, livery and tile.
    fn apply_pick(&mut self, maker: usize, build: usize) {
        let Some(base) = resolve_build(Some("starter")) else { return };
        // the maker's first bot has its signature tile seated and fed on it (when it found a place), so the tile only goes in the haul if it did not
        let (b, signature_seated) = if self.args.build.is_some() { (self.build.clone().unwrap_or_else(|| newgame::first_bot(&base, build, maker).0), false) } else { newgame::first_bot(&base, build, maker) };
        let m = &newgame::MAKERS[maker.min(newgame::MAKERS.len() - 1)];
        if self.args.editor {
            let mut s = garage::Session::new(b);
            s.show_flow = load_show_flow();
            s.show_shots = self.args.packets;
            s.message = Some((format!("{}: your first bot is {}. Your signature tile is already on the bot, and spare tiles are in the haul: press J to auto-fill them in.", m.name.to_lowercase(), newgame::BUILDS[build.min(1)].name.to_lowercase()), 0.0));
            self.session = Some(s);
        }
        self.refresh_player_build();
        // the maker's body kit and house colours (the shop's first twelve liveries are the makers', in the same order)
        self.kit_pick = pixbots_build::kit::KitSet::all(m.id);
        save_kit(&self.kit_pick);
        if let Some(l) = pixbots_build::paint::LIVERIES.get(maker) {
            for (z, id) in l.pots.iter().enumerate() {
                let pot = pixbots_build::paint::pot_index(id).filter(|i| *i != 0);
                self.paint.scheme[z] = pot;
                if let Some(p) = pot {
                    if !self.paint.owned.contains(&p) {
                        self.paint.owned.push(p);
                    }
                }
            }
            save_paint(&self.paint);
        }
        if !signature_seated {
            self.world.haul_mut().give(pixbots_sim::LootTile::new(m.tile, 3));
        }
        // spare tiles to experiment with (the playtesters could not improve their build); auto-fill (J) lays them out
        for (name, rarity, count) in newgame::TINKER_KIT {
            for _ in 0..count {
                self.world.haul_mut().give(pixbots_sim::LootTile::new(name, rarity));
            }
        }
        for v in self.views.iter_mut().filter(|v| v.kind == 0) {
            v.dirty = true;
        }
        self.newgame = None;
        println!("[newgame] {} / {}: kit, livery and a {} {}", m.name, newgame::BUILDS[build.min(1)].name, m.tile, if signature_seated { "seated on the bot" } else { "in the haul" });
    }

    /// Save a DIY-built part to the user's parts library so it stays selectable in the Parts browser (and unsellable, like saved parts).
    fn save_diy_part(part: &pixbots_build::model::Part) {
        let Some(dir) = pixbots_build::save::user_dir() else { return };
        let existing = pixbots_build::library::scan(&[dir.as_path()]);
        if existing.iter().any(|e| e.part == *part) {
            return;
        }
        let tag = format!("{:?}", part.slot).to_lowercase();
        let mut idx = 1u32;
        let path = loop {
            let candidate = dir.join(format!("diy_{tag}_{idx}.json"));
            if !candidate.exists() {
                break candidate;
            }
            idx += 1;
        };
        let build = pixbots_build::model::Build { name: part.name.clone(), parts: vec![part.clone()] };
        if let Err(e) = pixbots_build::save::save_build(&build, &path) {
            eprintln!("[diy] could not save part to {}: {e}", path.display());
        }
    }

    /// Close the garage, returning any chassis link held in hand back to its original hex first.
    fn close_garage(&mut self) {
        self.flat_drawer = None;
        if let Some(slot) = self.carrier_editing_slot.take() {
            if let Some(s) = self.session.as_ref() {
                if let Some(mut part) = s.editor.build.parts.first().cloned() {
                    pixbots_build::vehicle_bay::sanitize_loadout(&mut part);
                    if let Some(vs) = self.carrier_cfg.vehicle_slot_mut(slot) {
                        vs.loadout = part;
                    }
                    self.toasts.push(("VEHICLE HEX GRID SAVED (NO NUCLEAR/VORTEX)".to_string(), 2, 0.0));
                }
            }
            self.session = self.carrier_stash.take();
            self.flat_popup = None;
            self.flat_drawer = None;
            self.refresh_player_build();
            self.garage = false;
            return;
        }
        let returned = self.session.as_mut().is_some_and(|s| {
            let had = s.held_link.is_some();
            s.return_held_link();
            had
        });
        if returned {
            self.refresh_player_build();
        }
        self.garage = false;
    }

    fn carrier_kind_label(kind: pixbots_sim::vehicle::VehicleKind) -> (&'static str, &'static str, [f32; 3]) {
        use pixbots_sim::vehicle::VehicleKind;
        match kind {
            VehicleKind::Helicopter => ("GUNSHIP", "HELI", [0.95, 0.72, 0.25]),
            VehicleKind::Bomber => ("FIGHTER-BOMBER", "BOMB", [1.0, 0.42, 0.28]),
            VehicleKind::Tank => ("TANK", "TANK", [0.55, 0.85, 0.45]),
            VehicleKind::Frigate => ("FRIGATE", "FRIG", [0.35, 0.78, 0.98]),
            VehicleKind::Destroyer => ("DESTROYER", "DEST", [0.35, 0.65, 1.0]),
            VehicleKind::Cruiser => ("CRUISER", "CRUS", [0.45, 0.55, 1.0]),
            VehicleKind::Battleship => ("BATTLESHIP", "BB", [0.65, 0.45, 1.0]),
            VehicleKind::Carrier => ("CARRIER", "CV", [0.85, 0.85, 0.9]),
        }
    }

    fn carrier_setup_view(&self) -> hud::CarrierSetupView {
        use pixbots_build::vehicle_bay::{self, LAND_AIR_KINDS, NAVAL_KINDS, SQUAD_ROLES};
        let mut slots = Vec::with_capacity(5);
        let rname = self.carrier_cfg.squad_role_name().to_uppercase();
        slots.push(hud::CarrierSetupSlot {
            title: "BOT SQUAD".to_string(),
            unit_name: rname.clone(),
            unit_tag: rname.chars().take(4).collect(),
            stats_line: "LAND CAPTURE SQUAD".to_string(),
            color: [0.40, 0.88, 0.92],
            selected: self.carrier_selected_slot == 0,
            hovered: self.carrier_hover_slot == Some(0),
            configurable: false,
            dropdown_open: self.carrier_dropdown_slot == Some(0),
            options: SQUAD_ROLES.iter().map(|s| s.to_uppercase()).collect(),
        });
        for i in 0..3usize {
            let vs = &self.carrier_cfg.land_air[i];
            let (name, tag, col) = Self::carrier_kind_label(vs.kind);
            let dmg = vehicle_bay::vehicle_shot(&vs.loadout).map_or(0.0, |s| s.damage);
            slots.push(hud::CarrierSetupSlot {
                title: format!("VEHICLE {}", i + 1),
                unit_name: name.to_string(),
                unit_tag: tag.to_string(),
                stats_line: format!("{} HEXES  •  {:.0} DMG", vs.loadout.hexes.len(), dmg),
                color: col,
                selected: self.carrier_selected_slot == i + 1,
                hovered: self.carrier_hover_slot == Some(i + 1),
                configurable: true,
                dropdown_open: self.carrier_dropdown_slot == Some(i + 1),
                options: LAND_AIR_KINDS.iter().map(|k| Self::carrier_kind_label(*k).0.to_string()).collect(),
            });
        }
        let nv = &self.carrier_cfg.naval;
        let (nname, ntag, ncol) = Self::carrier_kind_label(nv.kind);
        let ndmg = vehicle_bay::vehicle_shot(&nv.loadout).map_or(0.0, |s| s.damage);
        slots.push(hud::CarrierSetupSlot {
            title: "AQUATIC UNIT".to_string(),
            unit_name: nname.to_string(),
            unit_tag: ntag.to_string(),
            stats_line: format!("{} HEXES  •  {:.0} DMG", nv.loadout.hexes.len(), ndmg),
            color: ncol,
            selected: self.carrier_selected_slot == 4,
            hovered: self.carrier_hover_slot == Some(4),
            configurable: true,
            dropdown_open: self.carrier_dropdown_slot == Some(4),
            options: NAVAL_KINDS.iter().map(|k| Self::carrier_kind_label(*k).0.to_string()).collect(),
        });
        hud::CarrierSetupView {
            slots,
            hint: "CLICK DROPDOWN TO PICK UNIT   •   B CONFIGURE HEX GRID (NO NUCLEAR/VORTEX)   •   ENTER LAUNCH".to_string(),
        }
    }

    fn open_carrier_grid(&mut self, slot: usize) {
        let Some(vs) = self.carrier_cfg.vehicle_slot(slot) else { return };
        let b = pixbots_build::Build { name: vs.loadout.name.clone(), parts: vec![vs.loadout.clone()] };
        let mut s = garage::Session::new(b);
        s.show_flow = load_show_flow();
        s.tab = pixbots_build::BodySlot::Torso;
        self.carrier_stash = self.session.take();
        self.flat_popup = None;
        self.session = Some(s);
        self.carrier_editing_slot = Some(slot);
        self.carrier_dropdown_slot = None;
        self.garage = true;
        self.garage_u = 1.0;
        self.flat2d = true;
        self.want_capture = false;
        self.set_capture(false);
        self.toasts.push(("CONFIGURING VEHICLE HEX GRID — B OR DONE TO SAVE (NO NUCLEAR/VORTEX)".to_string(), 3, 0.0));
    }

    fn is_carrier_game(&self) -> bool {
        self.args.carrier_mode || self.lan.as_ref().is_some_and(|l| l.playing() && l.settings.as_ref().is_some_and(|s| s.game_type == pixbots_net::msg::GameType::Carrier))
    }

    fn is_piloting_carrier(&self) -> bool {
        let Some(pixbots_sim::RtsPilot::Vehicle(vid)) = self.world.rts_pilot() else { return false };
        self.world.vehicles().iter().any(|v| v.id == vid && v.team == 0 && v.alive && v.kind == pixbots_sim::vehicle::VehicleKind::Carrier)
    }

    fn carrier_ui_active(&self) -> bool {
        self.is_carrier_game()
            && (self.world.rts_pilot().is_none() || self.is_piloting_carrier())
            && !self.carrier_setup_open
            && !self.in_garage()
            && self.menu.is_none()
            && self.cutscene.is_none()
            && !self.editing()
            && self.carrier_editing_slot.is_none()
    }

    fn carrier_command_cursor(&self) -> bool {
        self.carrier_ui_active() && (self.world.rts_pilot().is_none() || !self.want_capture)
    }

    /// A click on the command bar does that command and nothing else on the table under it.
    fn carrier_bar_click(&mut self) -> bool {
        use winit::keyboard::KeyCode as K;
        const CARRIER_KEYS: [K; 9] = [K::KeyQ, K::KeyW, K::KeyE, K::KeyR, K::KeyT, K::KeyF, K::KeyA, K::KeyP, K::KeyV];
        let Some((w, h)) = self.gl.as_ref().map(|g| (g.size.0 as f32, g.size.1 as f32)) else { return false };
        let s = hud::ui_scale(h);
        let (x, y) = (self.mouse_px[0] / s, self.mouse_px[1] / s);
        let rects = hud::carrier_bar_rects(w / s, h / s, CARRIER_KEYS.len());
        let Some(i) = rects.iter().position(|r| x >= r[0] && x <= r[0] + r[2] && y >= r[1] && y <= r[1] + r[3]) else { return false };
        let k = CARRIER_KEYS[i];
        if matches!(k, K::KeyA | K::KeyP) {
            self.carrier_order_key(k);
        } else {
            self.carrier_command(k);
        }
        true
    }

    /// The left button came up over the battlefield: a drag boxes every unit of yours inside it, a click picks the one nearest.
    /// Holding Shift adds/toggles units to build a mixed group of vehicles and bots.
    fn carrier_select_release(&mut self) {
        let Some(from) = self.rts_press.take() else { return };
        let to = self.mouse_px;
        let Some(g) = self.gl.as_ref() else { return };
        let boxed = (to[0] - from[0]).abs().max((to[1] - from[1]).abs()) > 8.0;
        let within = |p: [f32; 2]| p[0] >= from[0].min(to[0]) && p[0] <= from[0].max(to[0]) && p[1] >= from[1].min(to[1]) && p[1] <= from[1].max(to[1]);
        let at = g.scene.screen_to_ground(to, g.size);
        let squad = self.world.mechs().iter().enumerate().skip(1).filter(|(_, m)| m.team == 0 && !m.dead);
        let mine = self.world.vehicles().iter().enumerate().filter(|(_, v)| v.team == 0 && v.alive);
        if boxed {
            let boxed_squad: Vec<usize> = squad.filter(|(_, m)| g.scene.ground_to_screen(m.pos, g.size).is_some_and(within)).map(|(i, _)| i).collect();
            let boxed_veh: Vec<usize> = mine.filter(|(_, v)| g.scene.ground_to_screen(v.pos, g.size).is_some_and(within)).map(|(i, _)| i).collect();
            if self.shift_down {
                for i in boxed_squad {
                    if !self.rts_squad_sel.contains(&i) {
                        self.rts_squad_sel.push(i);
                    }
                }
                for i in boxed_veh {
                    if !self.rts_selected.contains(&i) {
                        self.rts_selected.push(i);
                    }
                }
            } else {
                self.rts_squad_sel = boxed_squad;
                self.rts_selected = boxed_veh;
            }
        } else if let Some(at) = at {
            let best_bot = squad
                .map(|(i, m)| (i, (m.pos[0] - at[0]).hypot(m.pos[2] - at[1])))
                .filter(|(_, d)| *d <= 30.0)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            let best_veh = mine
                .map(|(i, v)| (i, (v.pos[0] - at[0]).hypot(v.pos[2] - at[1])))
                .filter(|(_, d)| *d <= 45.0)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            enum Pick { Bot(usize), Veh(usize), None }
            let pick = match (best_bot, best_veh) {
                (Some((bi, bd)), Some((vi, vd))) => if bd <= vd { Pick::Bot(bi) } else { Pick::Veh(vi) },
                (Some((bi, _)), None) => Pick::Bot(bi),
                (None, Some((vi, _))) => Pick::Veh(vi),
                (None, None) => Pick::None,
            };
            if self.shift_down {
                match pick {
                    Pick::Bot(bi) => {
                        if let Some(p) = self.rts_squad_sel.iter().position(|&x| x == bi) {
                            self.rts_squad_sel.remove(p);
                        } else {
                            self.rts_squad_sel.push(bi);
                        }
                    }
                    Pick::Veh(vi) => {
                        if let Some(p) = self.rts_selected.iter().position(|&x| x == vi) {
                            self.rts_selected.remove(p);
                        } else {
                            self.rts_selected.push(vi);
                        }
                    }
                    Pick::None => {}
                }
            } else {
                match pick {
                    Pick::Bot(bi) => {
                        self.rts_squad_sel = vec![bi];
                        self.rts_selected.clear();
                    }
                    Pick::Veh(vi) => {
                        self.rts_selected = vec![vi];
                        self.rts_squad_sel.clear();
                    }
                    Pick::None => {
                        self.rts_squad_sel.clear();
                        self.rts_selected.clear();
                    }
                }
            }
        }
    }

    /// A click on the minimap moves the view there. True if the click was on it.
    fn carrier_minimap_click(&mut self) -> bool {
        let Some((w, h)) = self.gl.as_ref().map(|g| (g.size.0 as f32, g.size.1 as f32)) else { return false };
        let s = hud::ui_scale(h);
        let [x, y, bw, bh] = hud::minimap_rect(w / s);
        let p = [self.mouse_px[0] / s, self.mouse_px[1] / s];
        let Some(half) = self.last_snap.as_ref().map(|sn| sn.extents) else { return false };
        if p[0] < x || p[0] > x + bw || p[1] < y || p[1] > y + bh {
            return false;
        }
        self.rts_pan = [((p[0] - x) / bw * 2.0 - 1.0) * half[0], ((p[1] - y) / bh * 2.0 - 1.0) * half[1]];
        true
    }

    /// Send the selection to `pos` (with nothing selected, every aircraft).
    fn carrier_order(&mut self, pos: [f32; 2], attack: bool) {
        self.rts_mark = Some((pos, self.clock));
        if self.rts_selected.is_empty() && self.rts_squad_sel.is_empty() {
            return self.world.order_all_aircraft(pos);
        }
        for &idx in &self.rts_selected {
            if attack {
                self.world.attack_move_vehicle(idx, pos);
            } else {
                self.world.order_vehicle(idx, pos);
            }
        }
        for (k, &i) in self.rts_squad_sel.iter().enumerate() {
            // a little apart, so they do not all walk to the one spot
            self.world.order_squad(i, Some([pos[0] + (k % 3) as f32 * 14.0, pos[1] + (k / 3) as f32 * 14.0]), attack);
        }
    }

    /// Set a patrol route between each selected unit's current position and `pos`.
    fn carrier_patrol(&mut self, pos: [f32; 2]) {
        self.rts_mark = Some((pos, self.clock));
        if self.rts_selected.is_empty() && self.rts_squad_sel.is_empty() {
            self.toasts.push(("CARRIER: SELECT A UNIT FIRST".to_string(), 2, 0.0));
            return;
        }
        for &idx in &self.rts_selected {
            if let Some(a) = self.world.vehicles().get(idx).map(|v| [v.pos[0], v.pos[2]]) {
                self.world.patrol_vehicle(idx, a, pos);
            }
        }
        for (k, &i) in self.rts_squad_sel.iter().enumerate() {
            if let Some(a) = self.world.mechs().get(i).map(|m| [m.pos[0], m.pos[2]]) {
                let b = [pos[0] + (k % 3) as f32 * 14.0, pos[1] + (k / 3) as f32 * 14.0];
                self.world.patrol_squad(i, a, b);
            }
        }
        self.toasts.push(("CARRIER: PATROL ROUTE SET".to_string(), 2, 0.0));
    }

    /// Right-click: if an enemy is under `pos`, issue a target order; otherwise move.
    fn carrier_right_click(&mut self, pos: [f32; 2]) {
        let enemy_veh = self.world.vehicles().iter()
            .filter(|v| v.team != 0 && v.alive)
            .map(|v| (v.id, [v.pos[0], v.pos[2]], (v.pos[0] - pos[0]).hypot(v.pos[2] - pos[1])))
            .filter(|(_, _, d)| *d <= 50.0)
            .min_by(|a, b| a.2.total_cmp(&b.2));
        let enemy_bot = self.world.mechs().iter().enumerate()
            .filter(|(_, m)| m.team != 0 && !m.dead)
            .map(|(i, m)| (i, [m.pos[0], m.pos[2]], (m.pos[0] - pos[0]).hypot(m.pos[2] - pos[1])))
            .filter(|(_, _, d)| *d <= 35.0)
            .min_by(|a, b| a.2.total_cmp(&b.2));
        let target = match (enemy_veh, enemy_bot) {
            (Some((vid, vp, vd)), Some((mi, mp, md))) => if vd <= md {
                Some((pixbots_sim::RtsTarget::Vehicle(vid), vp))
            } else {
                Some((pixbots_sim::RtsTarget::Mech(mi), mp))
            },
            (Some((vid, vp, _)), None) => Some((pixbots_sim::RtsTarget::Vehicle(vid), vp)),
            (None, Some((mi, mp, _))) => Some((pixbots_sim::RtsTarget::Mech(mi), mp)),
            (None, None) => None,
        };
        if let Some((t, tp)) = target {
            self.rts_mark = Some((tp, self.clock));
            if self.rts_selected.is_empty() && self.rts_squad_sel.is_empty() {
                self.toasts.push(("CARRIER: SELECT A UNIT TO TARGET".to_string(), 2, 0.0));
                return;
            }
            for &idx in &self.rts_selected {
                self.world.target_vehicle(idx, t);
            }
            for &i in &self.rts_squad_sel {
                self.world.target_squad(i, t);
            }
            self.toasts.push(("CARRIER: TARGETING ENEMY".to_string(), 2, 0.0));
        } else {
            self.carrier_order(pos, false);
        }
    }

    /// The strategic view's order keys: A attack-move (Ctrl+A select all), P patrol, S hold, 1..9 control groups (Ctrl sets, a second tap looks there).
    fn carrier_order_key(&mut self, code: winit::keyboard::KeyCode) -> bool {
        use winit::keyboard::KeyCode as K;
        const NUMBERS: [K; 9] = [K::Digit1, K::Digit2, K::Digit3, K::Digit4, K::Digit5, K::Digit6, K::Digit7, K::Digit8, K::Digit9];
        let none = self.rts_selected.is_empty() && self.rts_squad_sel.is_empty();
        if code == K::KeyA && self.ctrl_down {
            self.rts_selected = self.world.vehicles().iter().enumerate().filter(|(_, v)| v.team == 0 && v.alive).map(|(i, _)| i).collect();
            self.rts_squad_sel = self.world.mechs().iter().enumerate().skip(1).filter(|(_, m)| m.team == 0 && !m.dead).map(|(i, _)| i).collect();
            self.toasts.push((format!("CARRIER: SELECTED ALL ({} VEHICLES, {} BOTS)", self.rts_selected.len(), self.rts_squad_sel.len()), 2, 0.0));
        } else if code == K::KeyA {
            if none {
                self.toasts.push(("CARRIER: SELECT A UNIT FIRST".to_string(), 2, 0.0));
            } else {
                self.rts_patrol = false;
                self.rts_attack = !self.rts_attack;
            }
        } else if code == K::KeyP {
            if none {
                self.toasts.push(("CARRIER: SELECT A UNIT FIRST".to_string(), 2, 0.0));
            } else {
                self.rts_attack = false;
                self.rts_patrol = !self.rts_patrol;
            }
        } else if code == K::KeyS {
            self.rts_attack = false;
            self.rts_patrol = false;
            for &i in &self.rts_selected {
                self.world.hold_vehicle(i);
            }
            for &i in &self.rts_squad_sel {
                self.world.order_squad(i, None, false);
            }
        } else if let Some(n) = NUMBERS.iter().position(|k| *k == code) {
            if self.ctrl_down {
                let ids = self.rts_selected.iter().filter_map(|i| self.world.vehicles().get(*i).map(|v| v.id)).collect();
                self.rts_groups[n] = (ids, self.rts_squad_sel.clone());
                self.toasts.push((format!("CARRIER: GROUP {} SET", n + 1), 2, 0.0));
            } else {
                let (ids, squad) = self.rts_groups[n].clone();
                self.rts_selected = self.world.vehicles().iter().enumerate().filter(|(_, v)| v.alive && ids.contains(&v.id)).map(|(i, _)| i).collect();
                self.rts_squad_sel = squad.into_iter().filter(|i| self.world.mechs().get(*i).is_some_and(|m| m.team == 0 && !m.dead)).collect();
                if self.world.rts_pilot().is_none() && self.rts_tap.0 == n && self.clock - self.rts_tap.1 < 0.4 {
                    let first = self.rts_selected.first().and_then(|i| self.world.vehicles().get(*i).map(|v| v.pos)).or_else(|| self.rts_squad_sel.first().map(|i| self.world.mechs()[*i].pos));
                    if let Some(p) = first {
                        self.rts_pan = [p[0], p[2]];
                    }
                }
                self.rts_tap = (n, self.clock);
            }
        } else {
            return false;
        }
        true
    }

    /// A carrier command, from its key or its button on the bar: true if `code` was one.
    fn carrier_command(&mut self, code: winit::keyboard::KeyCode) -> bool {
        if code == winit::keyboard::KeyCode::KeyV {
                            if self.world.rts_pilot().is_some() {
                                self.world.pilot_unit(None);
                                self.want_capture = false;
                                self.set_capture(false);
                                self.rts_pan_keys = [false; 4];
                                self.toasts.push(("CARRIER: RETURNED TO STRATEGIC VIEW".to_string(), 2, 0.0));
                            } else {
                                let pick = self.rts_selected.first().copied().or_else(|| {
                                    self.world.vehicles().iter().position(|v| v.team == 0 && v.alive && v.kind != pixbots_sim::vehicle::VehicleKind::Carrier)
                                }).or_else(|| {
                                    self.world.vehicles().iter().position(|v| v.team == 0 && v.alive)
                                });
                                if let Some(idx) = pick {
                                    if self.world.pilot_vehicle_by_index(idx) {
                                        self.rts_pan_keys = [false; 4];
                                        self.want_capture = true;
                                        self.set_capture(true);
                                        let kind = self.world.vehicles().get(idx).map(|v| v.kind);
                                        let how = match kind {
                                            Some(pixbots_sim::vehicle::VehicleKind::Battleship) => "BATTLESHIP — W/S ENGINES, A/D HELM, Q/E OR MOUSE TRAIN THE GUNS, LOOK UP FOR RANGE, L-CLICK SALVO, V EXIT",
                                            Some(pixbots_sim::vehicle::VehicleKind::Carrier) => "PILOTING CARRIER — W/S ENGINES, A/D HELM, L-CLICK FIRE, C COMMAND CURSOR, F1-F5 LAUNCH, V EXIT",
                                            _ => "PILOTING UNIT — WASD MOVE, MOUSE AIM, L-CLICK FIRE, V EXIT",
                                        };
                                        self.toasts.push((how.to_string(), 3, 0.0));
                                    }
                                } else if let Some(mi) = self.world.mechs().iter().enumerate().skip(1).find(|(_, m)| m.team == 0 && !m.dead).map(|(i, _)| i) {
                                    if self.world.pilot_mech(mi) {
                                        self.rts_pan_keys = [false; 4];
                                        self.want_capture = true;
                                        self.set_capture(true);
                                        self.toasts.push(("PILOTING SQUAD BOT — WASD MOVE, MOUSE AIM, L-CLICK FIRE, V EXIT".to_string(), 3, 0.0));
                                    }
                                } else {
                                    self.toasts.push(("CARRIER: NO UNIT TO PILOT".to_string(), 2, 0.0));
                                }
                            }
                            return true;
        }
        if self.is_piloting_carrier() {
            if code == winit::keyboard::KeyCode::KeyC {
                self.want_capture = !self.want_capture;
                let on = self.want_capture;
                self.set_capture(on);
                self.rts_attack = false;
                self.rts_patrol = false;
                self.toasts.push((if on { "CARRIER: HELM & GUNS" } else { "CARRIER: COMMAND CURSOR (C TO RETURN TO HELM)" }.to_string(), 2, 0.0));
                return true;
            }
            let mapped = match code {
                winit::keyboard::KeyCode::F1 => Some(winit::keyboard::KeyCode::KeyQ),
                winit::keyboard::KeyCode::F2 => Some(winit::keyboard::KeyCode::KeyW),
                winit::keyboard::KeyCode::F3 => Some(winit::keyboard::KeyCode::KeyE),
                winit::keyboard::KeyCode::F4 => Some(winit::keyboard::KeyCode::KeyR),
                winit::keyboard::KeyCode::F5 => Some(winit::keyboard::KeyCode::KeyT),
                _ => None,
            };
            if let Some(m) = mapped {
                return self.carrier_launch_key(m);
            }
            if self.want_capture {
                return false;
            }
        } else if self.world.rts_pilot().is_some() {
            return false;
        }
        self.carrier_launch_key(code)
    }

    fn carrier_launch_key(&mut self, code: winit::keyboard::KeyCode) -> bool {
        match code {
                                winit::keyboard::KeyCode::KeyQ => {
                                    match self.world.launch_carrier_slot(0) {
                                        Ok(idx) => {
                                            self.rts_selected = vec![idx];
                                            self.rts_squad_sel.clear();
                                            let name = Self::carrier_kind_label(self.carrier_cfg.land_air[0].kind).0;
                                            self.toasts.push((format!("CARRIER: LAUNCHED {name}"), 2, 0.0));
                                        }
                                        Err(e) => self.toasts.push((format!("CARRIER: {}", e.to_uppercase()), 2, 0.0)),
                                    }
                                    return true;
                                }
                                winit::keyboard::KeyCode::KeyW => {
                                    match self.world.launch_carrier_slot(1) {
                                        Ok(idx) => {
                                            self.rts_selected = vec![idx];
                                            self.rts_squad_sel.clear();
                                            let name = Self::carrier_kind_label(self.carrier_cfg.land_air[1].kind).0;
                                            self.toasts.push((format!("CARRIER: LAUNCHED {name}"), 2, 0.0));
                                        }
                                        Err(e) => self.toasts.push((format!("CARRIER: {}", e.to_uppercase()), 2, 0.0)),
                                    }
                                    return true;
                                }
                                winit::keyboard::KeyCode::KeyE => {
                                    match self.world.launch_carrier_slot(2) {
                                        Ok(idx) => {
                                            self.rts_selected = vec![idx];
                                            self.rts_squad_sel.clear();
                                            let name = Self::carrier_kind_label(self.carrier_cfg.land_air[2].kind).0;
                                            self.toasts.push((format!("CARRIER: LAUNCHED {name}"), 2, 0.0));
                                        }
                                        Err(e) => self.toasts.push((format!("CARRIER: {}", e.to_uppercase()), 2, 0.0)),
                                    }
                                    return true;
                                }
                                winit::keyboard::KeyCode::KeyR => {
                                    match self.world.launch_capture_squad() {
                                        Ok(_) => self.toasts.push((format!("CARRIER: DEPLOYED {} SQUAD", self.carrier_cfg.squad_role_name().to_uppercase()), 2, 0.0)),
                                        Err(e) => self.toasts.push((format!("CARRIER: {}", e.to_uppercase()), 2, 0.0)),
                                    }
                                    return true;
                                }
                                winit::keyboard::KeyCode::KeyT => {
                                    match self.world.launch_carrier_slot(3) {
                                        Ok(idx) => {
                                            self.rts_selected = vec![idx];
                                            self.rts_squad_sel.clear();
                                            let name = Self::carrier_kind_label(self.carrier_cfg.naval.kind).0;
                                            self.toasts.push((format!("CARRIER: LAUNCHED {name}"), 2, 0.0));
                                        }
                                        Err(e) => self.toasts.push((format!("CARRIER: {}", e.to_uppercase()), 2, 0.0)),
                                    }
                                    return true;
                                }
                                winit::keyboard::KeyCode::KeyC => {
                                    self.rts_squad_sel.clear();
                                    self.rts_selected = self.world.vehicles().iter().enumerate()
                                        .filter(|(_, v)| v.team == 0 && v.alive && v.kind == pixbots_sim::vehicle::VehicleKind::Carrier)
                                        .map(|(i, _)| i)
                                        .collect();
                                    return true;
                                }
                                winit::keyboard::KeyCode::KeyF => {
                                    self.rts_squad_sel.clear();
                                    self.rts_selected = self.world.vehicles().iter().enumerate()
                                        .filter(|(_, v)| v.team == 0 && v.alive && matches!(v.kind, pixbots_sim::vehicle::VehicleKind::Helicopter | pixbots_sim::vehicle::VehicleKind::Bomber))
                                        .map(|(i, _)| i)
                                        .collect();
                                    self.toasts.push((format!("CARRIER: SELECTED {} AIRCRAFT", self.rts_selected.len()), 2, 0.0));
                                    return true;
                                }
            _ => false,
        }
    }

    /// What the command bar offers, in the order of the keys in `carrier_bar_click`.
    fn carrier_bar_view(&self) -> hud::CarrierBarView {
        let supply = self.world.rts_resources()[0];
        let hp = |team: u8| self.world.vehicles().iter().find(|v| v.team == team && v.alive && v.kind == pixbots_sim::vehicle::VehicleKind::Carrier).map_or(0.0, |v| v.hp / v.max_hp * 100.0);
        let name = |k| Self::carrier_kind_label(k).1;
        let c = &self.carrier_cfg;
        // each button says its price, and is lit only when the launch would go through
        let offer = |key: &str, slot: usize, label: &str| {
            let (cost, why) = self.world.carrier_slot_offer(slot);
            let note = match why {
                Some("wing full") => " (WING FULL)".to_string(),
                Some("reloading") => " (DECK BUSY)".to_string(),
                _ => format!(" {cost:.0}"),
            };
            (format!("{key} {label}{note}"), why.is_none())
        };
        let mut buttons: Vec<(String, bool)> = (0..3).map(|i| offer(["Q", "W", "E"][i], i, &name(c.land_air[i].kind))).collect();
        let squad = pixbots_sim::world::RTS_COST_SQUAD;
        buttons.push((format!("R SQUAD {squad:.0}"), supply >= squad));
        buttons.push(offer("T", 3, &name(c.naval.kind)));
        buttons.push(("F ALL AIRCRAFT".to_string(), true));
        buttons.push(("A ATK-MOVE".to_string(), !self.rts_selected.is_empty() || !self.rts_squad_sel.is_empty()));
        buttons.push(("P PATROL".to_string(), !self.rts_selected.is_empty() || !self.rts_squad_sel.is_empty()));
        buttons.push((if self.world.rts_pilot().is_some() { "V EXIT".to_string() } else { "V PILOT".to_string() }, true));
        let result = self.last_snap.as_ref().and_then(|s| s.game.match_won);
        let top = match result {
            Some(true) => "VICTORY!  THE ENEMY CARRIER IS SUNK.  ENTER FOR ANOTHER BATTLE".to_string(),
            Some(false) => "DEFEAT.  YOUR CARRIER IS SUNK.  ENTER FOR ANOTHER BATTLE".to_string(),
            None => format!("SUPPLY {supply:.0}   YOUR CARRIER {:.0}%   ENEMY CARRIER {:.0}%   SINK THEIRS, KEEP YOURS", hp(0), hp(1)),
        };
        let scale = self.gl.as_ref().map_or(1.0, |g| hud::ui_scale(g.size.1 as f32));
        let drag = self.rts_press.filter(|p| (p[0] - self.mouse_px[0]).abs().max((p[1] - self.mouse_px[1]).abs()) > 8.0).map(|p| {
            [p[0].min(self.mouse_px[0]) / scale, p[1].min(self.mouse_px[1]) / scale, (p[0] - self.mouse_px[0]).abs() / scale, (p[1] - self.mouse_px[1]).abs() / scale]
        });
        let mark = self.rts_mark.filter(|(_, t)| self.clock - t < 1.2).and_then(|(at, _)| {
            let g = self.gl.as_ref()?;
            g.scene.ground_to_screen([at[0], 0.0, at[1]], g.size).map(|p| [p[0] / scale, p[1] / scale])
        });
        let picked = self.rts_squad_sel.iter().filter_map(|i| {
            let g = self.gl.as_ref()?;
            let m = self.world.mechs().get(*i).filter(|m| !m.dead)?;
            g.scene.ground_to_screen(m.pos, g.size).map(|p| [p[0] / scale, p[1] / scale])
        }).collect();
        let help = if self.rts_attack {
            "ATTACK-MOVE: CLICK WHERE TO GO   (RIGHT-CLICK OR A AGAIN TO CANCEL)".to_string()
        } else if self.rts_patrol {
            "PATROL: CLICK ENDPOINT TO PATROL TO   (RIGHT-CLICK OR P AGAIN TO CANCEL)".to_string()
        } else if self.is_piloting_carrier() {
            if self.want_capture {
                "CARRIER HELM: W/S ENGINES  A/D HELM  L-CLICK FIRE  C COMMAND CURSOR  F1-F5 LAUNCH  CTRL+1-9 GROUP  1-9 RECALL  V EXIT".to_string()
            } else {
                "COMMAND CURSOR: DRAG/SHIFT SELECT  R-CLICK MOVE/TARGET  A ATK-MOVE  P PATROL  S HOLD  X FREE  C HELM  V EXIT".to_string()
            }
        } else {
            "DRAG/SHIFT SELECT  CTRL+A ALL  R-CLICK MOVE/TARGET  A ATK-MOVE  P PATROL  S HOLD  X FREE  CTRL+1-9 GROUP  C CARRIER  WHEEL ZOOM".to_string()
        };
        hud::CarrierBarView {
            picked,
            lines: vec![top, help],
            buttons,
            drag,
            mark,
        }
    }

    /// Put the commander's view over the player's own carrier (the table is far wider than the screen).
    fn look_at_own_carrier(&mut self) {
        if let Some(v) = self.world.vehicles().iter().find(|v| v.team == 0 && v.alive && v.kind == pixbots_sim::vehicle::VehicleKind::Carrier) {
            self.rts_pan = [v.pos[0], v.pos[2]];
        }
    }

    fn apply_carrier_setup(&mut self) {
        use pixbots_build::vehicle_bay;
        let slots = [
            (self.carrier_cfg.land_air[0].kind, vehicle_bay::vehicle_shot(&self.carrier_cfg.land_air[0].loadout)),
            (self.carrier_cfg.land_air[1].kind, vehicle_bay::vehicle_shot(&self.carrier_cfg.land_air[1].loadout)),
            (self.carrier_cfg.land_air[2].kind, vehicle_bay::vehicle_shot(&self.carrier_cfg.land_air[2].loadout)),
            (self.carrier_cfg.naval.kind, vehicle_bay::vehicle_shot(&self.carrier_cfg.naval.loadout)),
        ];
        let role = self.carrier_cfg.squad_role_name();
        let squad = self.roster.roles.iter().position(|r| *r == role).and_then(|ri| {
            self.roster.templates.get(ri).map(|t| (t.spec.clone(), t.mounts.clone(), t.mobility))
        });
        self.world.set_carrier_loadouts(slots, squad);
        self.carrier_setup_open = false;
        self.carrier_dropdown_slot = None;
        self.world.set_wave_hold(false);
        self.toasts.push((format!("FLEET READY: {} SQUAD — 1/2/3 VEHICLES, 4 SQUAD, 5 SHIP, V PILOT", role.to_uppercase()), 3, 0.0));
        self.look_at_own_carrier();
    }

    fn carrier_setup_click(&mut self, px: f32, py: f32) {
        let Some((w, h)) = self.gl.as_ref().map(|g| (g.size.0 as f32, g.size.1 as f32)) else { return };
        let s = hud::ui_scale(h);
        let (ux, uy) = (px / s, py / s);
        let (rects, launch_rect) = hud::carrier_setup_rects(w / s, h / s, 5);
        let hit = |r: [f32; 4]| ux >= r[0] && ux <= r[0] + r[2] && uy >= r[1] && uy <= r[1] + r[3];
        if let Some(ds) = self.carrier_dropdown_slot {
            if let Some(r) = rects.get(ds) {
                let n_opts = match ds {
                    0 => pixbots_build::vehicle_bay::SQUAD_ROLES.len(),
                    1..=3 => pixbots_build::vehicle_bay::LAND_AIR_KINDS.len(),
                    _ => pixbots_build::vehicle_bay::NAVAL_KINDS.len(),
                };
                for oi in 0..n_opts {
                    let orect = hud::carrier_dropdown_option_rect(r, oi, n_opts);
                    if hit(orect) {
                        match ds {
                            0 => self.carrier_cfg.squad_role = oi,
                            1..=3 => self.carrier_cfg.land_air[ds - 1].set_kind(pixbots_build::vehicle_bay::LAND_AIR_KINDS[oi]),
                            4 => self.carrier_cfg.naval.set_kind(pixbots_build::vehicle_bay::NAVAL_KINDS[oi]),
                            _ => {}
                        }
                        self.carrier_dropdown_slot = None;
                        self.carrier_selected_slot = ds;
                        return;
                    }
                }
            }
            self.carrier_dropdown_slot = None;
        }
        if hit(launch_rect) {
            self.apply_carrier_setup();
            return;
        }
        let step_slot = |cfg: &mut pixbots_build::vehicle_bay::CarrierConfig, slot: usize, delta: isize| {
            use pixbots_build::vehicle_bay::{LAND_AIR_KINDS, NAVAL_KINDS, SQUAD_ROLES};
            match slot {
                0 => {
                    let len = SQUAD_ROLES.len() as isize;
                    cfg.squad_role = ((cfg.squad_role as isize + delta).rem_euclid(len)) as usize;
                }
                1..=3 => {
                    let cur = cfg.land_air[slot - 1].kind;
                    let idx = LAND_AIR_KINDS.iter().position(|&k| k == cur).unwrap_or(0) as isize;
                    let next = ((idx + delta).rem_euclid(LAND_AIR_KINDS.len() as isize)) as usize;
                    cfg.land_air[slot - 1].set_kind(LAND_AIR_KINDS[next]);
                }
                4 => {
                    let cur = cfg.naval.kind;
                    let idx = NAVAL_KINDS.iter().position(|&k| k == cur).unwrap_or(0) as isize;
                    let next = ((idx + delta).rem_euclid(NAVAL_KINDS.len() as isize)) as usize;
                    cfg.naval.set_kind(NAVAL_KINDS[next]);
                }
                _ => {}
            }
        };
        for (i, r) in rects.iter().enumerate() {
            if i > 0 && hit(r.config) {
                self.carrier_selected_slot = i;
                self.open_carrier_grid(i);
                return;
            }
            if hit(r.prev_btn) {
                self.carrier_selected_slot = i;
                self.carrier_dropdown_slot = None;
                step_slot(&mut self.carrier_cfg, i, -1);
                return;
            }
            if hit(r.next_btn) {
                self.carrier_selected_slot = i;
                self.carrier_dropdown_slot = None;
                step_slot(&mut self.carrier_cfg, i, 1);
                return;
            }
            if hit(r.dropdown) {
                self.carrier_selected_slot = i;
                self.carrier_dropdown_slot = if self.carrier_dropdown_slot == Some(i) { None } else { Some(i) };
                return;
            }
            if hit(r.card) {
                self.carrier_selected_slot = i;
                return;
            }
        }
    }

    /// Every part of the player's saved builds and the game's stock builds, for the parts browser.
    fn read_library(haul: &pixbots_sim::Haul, owned: &std::collections::HashSet<String>) -> Vec<PartChoice> {
        // components found in the field come first: each is generated now, its hex pattern shaped by the maker that built it
        let mut out: Vec<PartChoice> = haul
            .parts
            .iter()
            .filter_map(|d| {
                let slot = pixbots_build::partgen::slot_of_drop(d.slot)?;
                let part = pixbots_build::kitted::part_for(slot, d.rarity, d.maker(), d.seed, d.kit)?;
                let label = format!("FOUND  {} {}   {} HEXES  {}", ["COMMON", "UNCOMMON", "RARE", "LEGENDARY", "MYTHIC"][d.rarity.min(4) as usize], part.name.to_uppercase(), part.hexes.len(), d.prefix.to_uppercase());
                Some(PartChoice { part, label, found: Some(d.clone()), shop: None })
            })
            .collect();
        // the game shop's components: one row for each slot an item fits (an arm pack shows on both arms and fits both when bought)
        for item in pixbots_build::catalog::all() {
            let have = owned.contains(item.id);
            let tag = match item.kind {
                pixbots_build::catalog::Kind::Backpack => "BACKPACK",
                pixbots_build::catalog::Kind::ArmPack => "ARM PACK",
                pixbots_build::catalog::Kind::Arm => "ARM",
            };
            let price = if have { "OWNED".to_string() } else { format!("{}  {} MONEY", item.price().trim_start_matches('$'), item.cost()) };
            for part in &item.parts {
                let label = format!("SHOP {tag}  {}  {}  {}", item.name.to_uppercase(), price, pixbots_build::catalog::tagline(item.id));
                out.push(PartChoice { part: part.clone(), label, found: None, shop: Some(ShopBuy { id: item.id, cost: item.cost(), parts: item.parts.clone(), owned: have }) });
            }
        }
        let mine = pixbots_build::save::user_dir();
        let stock = std::path::Path::new("config/builds");
        let mut dirs: Vec<&std::path::Path> = Vec::new();
        if let Some(m) = mine.as_deref() {
            dirs.push(m);
        }
        dirs.push(stock);
        let mod_dirs: Vec<std::path::PathBuf> = pixbots_build::modfs::loaded().iter().map(|m| m.dir.join("config/builds")).collect();
        dirs.extend(mod_dirs.iter().map(|d| d.as_path()));
        out.extend(pixbots_build::library::scan(&dirs).into_iter().map(|e| PartChoice { label: e.label(), part: e.part, found: None, shop: None }));
        out
    }

    fn save_player_build(&mut self) {
        let Some(s) = self.session.as_mut() else { return };
        // saved under the name it was launched with, so `--build NAME` finds the edited copy next time
        let launched = self.args.build.as_deref().filter(|b| !pixbots_build::share::looks_like_code(b)).map(|b| std::path::Path::new(b).file_stem().and_then(|x| x.to_str()).unwrap_or(b).to_string()).unwrap_or_else(|| "testbed".to_string());
        let name: String = launched.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
        let name = if name.is_empty() { "build".to_string() } else { name };
        let Some(dir) = pixbots_build::save::user_dir() else {
            s.message = Some(("cannot find a home folder to save in".to_string(), 0.0));
            return;
        };
        let path = dir.join(format!("{name}.json"));
        match pixbots_build::save::save_build(&s.editor.build, &path) {
            Ok(()) => {
                s.unsaved = false;
                println!("[garage] saved {}", path.display());
                // the share code beside it: paste it to a friend, start with --build PXB1-... (or --build name.code.txt)
                let code = pixbots_build::share::encode(&s.editor.build);
                let _ = std::fs::write(dir.join(format!("{name}.code.txt")), &code);
                // one code per part, a line each ("slot name code"): any of them can be grafted into another bot with --graft
                let parts: String = s.editor.build.parts.iter().map(|p| format!("{:?}\t{}\t{}\n", p.slot, p.name, pixbots_build::share::encode_part(p))).collect();
                let _ = std::fs::write(dir.join(format!("{name}.parts.txt")), parts);
                println!("[share] {code}");
                s.message = Some((format!("saved {name}"), 0.0));
            }
            Err(e) => {
                eprintln!("[garage] {e}");
                s.message = Some(("could not save (see the console)".to_string(), 0.0));
            }
        }
    }

    /// The garage view is shown in the pauses between waves (and by Tab).
    fn in_garage(&self) -> bool {
        // a LAN match has no waves and no garage: the world is shared, nobody rebuilds mid-match
        if self.game_mode.is_some() || self.lan.as_ref().is_some_and(|l| l.playing()) {
            return false;
        }
        if self.args.carrier_mode {
            return self.garage;
        }
        // (while the title or the first-bot pick is up the table is just the stage behind it: no garage, no HUD)
        // (a wave cleared in continuous mode is a breather on the table, not the garage)
        !self.newgame_open() && (self.garage || (self.game_enabled && self.tournament.is_none() && self.last_snap.as_ref().map(|s| s.game.phase != pixbots_sim::Phase::Fighting && s.game.auto_next.is_none()).unwrap_or(true)))
    }

    /// Keep one GPU mesh per bot in the snapshot: add new bots, reset when a bot is rebuilt or repaired, and rebuild any mesh whose cubes
    /// were destroyed since the last frame (destroyed cubes vanish and expose the ones behind).
    /// The shop window's look for the current story wave (act one's pale day when the story is off).
    /// The stock level of each maker's bay of shelves at the current wave, or None when the bays are off (`--no-shelves`, or a room that is not the shop).
    fn shop_levels(&self) -> Option<[f32; 8]> {
        if !self.args.shelves || !matches!(self.look().1, scenery::Room::Shop | scenery::Room::Rails | scenery::Room::Corner) {
            return None;
        }
        let wave = self.args.stock_wave.or_else(|| self.last_snap.as_ref().map(|s| s.game.wave)).unwrap_or(1).max(1);
        Some(self.stock.levels(wave))
    }

    fn window_sky(&self) -> scenery::WindowSky {
        match &self.story {
            Some((d, _)) => {
                let l = d.window_at(self.story_wave.max(1));
                scenery::WindowSky { sky: l.sky, haze: l.haze, shutter: l.shutter, figure: l.figure, banner: l.banner }
            }
            None => scenery::WindowSky::DAY,
        }
    }

    /// The player pressed Confirm to leave the garage (start the next wave). If a story beat waits, deliver it: a mini beat becomes a sticky
    /// note and the wave starts as normal; a full beat plays as a short cinematic and swallows the press (press again to start the wave).
    /// Returns whether the press was swallowed.
    fn story_gate(&mut self) -> bool {
        let phase = self.last_snap.as_ref().map(|s| s.game.phase);
        if !matches!(phase, Some(pixbots_sim::Phase::Cleared) | Some(pixbots_sim::Phase::Ready)) {
            return false;
        }
        let wave = self.last_snap.as_ref().map_or(0, |s| s.game.wave);
        if self.story_told == Some(wave) {
            return false;
        }
        let Some((data, state)) = self.story.as_mut() else { return false };
        let Some(delivery) = pixbots_build::story::deliver(state, data) else { return false };
        self.story_told = Some(wave);
        // the autosave was written before this beat was seen: tell it, so quitting or loading does not play it again
        if self.saves_runs() && self.tournament.is_none() {
            if let (Some(dir), Some((_, st))) = (warroom::data_dir(), self.story.as_ref()) {
                if let Err(e) = runsave::mark_story(&dir, runsave::AUTO, st, self.story_wave) {
                    eprintln!("[save] could not record the story beat: {e}");
                }
            }
        }
        match delivery {
            pixbots_build::story::Delivery::Cinematic(beat, json) => {
                println!("[story] wave {}: {} (cinematic)", beat.wave, beat.title);
                match pixbots_build::cutscene::parse_scene(&json) {
                    Ok(scene) => {
                        self.cutscene = Some(pixbots_build::cutscene::Player::new(scene).with_clips(load_clips()));
                        true
                    }
                    Err(e) => {
                        eprintln!("[story] beat {}: {e}", beat.wave);
                        false
                    }
                }
            }
            pixbots_build::story::Delivery::Scene(beat) => {
                println!("[story] wave {}: {} ({})", beat.wave, beat.title, beat.kind);
                let mut features = StoryFeatures::from_args(self.args.editor, self.args.story_features.as_deref());
                if self.paint.open {
                    features.on.push("paint_shop".to_string());
                }
                match resolve_scene(&beat, &mut self.stock, &features).and_then(|t| t.map(|t| pixbots_build::cutscene::parse_scene(&t)).transpose()) {
                    Ok(Some(sc)) => {
                        self.cutscene = Some(pixbots_build::cutscene::Player::new(sc).with_clips(load_clips()));
                        return true;
                    }
                    Ok(None) => println!("[story] the scene waits for the feature '{}'; showing the note", beat.requires),
                    Err(e) => eprintln!("[story] beat {}: {e}", beat.wave),
                }
                let line = beat.lines.first().cloned().unwrap_or_else(|| beat.summary.clone());
                self.frank_note = Some((format!("{}: {}", beat.title, line).chars().take(150).collect(), 0.0, None));
                false
            }
            pixbots_build::story::Delivery::Note(beat, text) => {
                println!("[story] wave {}: {} ({})", beat.wave, beat.title, beat.channel);
                self.frank_note = Some((text, 0.0, None));
                false
            }
        }
    }

    fn sync_views(&mut self) {
        let Some(snap) = self.last_snap.clone() else { return };
        while self.views.len() < snap.mechs.len() {
            let m = &snap.mechs[self.views.len()];
            self.views.push(BotView { kind: m.kind, revision: m.revision, dead: HashSet::new(), gpu: None, dirty: true });
        }
        if self.views.len() > snap.mechs.len() {
            let extra: Vec<BotView> = self.views.drain(snap.mechs.len()..).collect();
            if let Some(g) = self.gl.as_ref() {
                for v in extra {
                    if let Some(old) = v.gpu {
                        g.scene.free_bot(&g.gl, old);
                    }
                }
            }
        }
        for (i, m) in snap.mechs.iter().enumerate() {
            let v = &mut self.views[i];
            if v.kind != m.kind || v.revision != m.revision {
                v.kind = m.kind;
                v.revision = m.revision;
                v.dead.clear();
                v.dirty = true;
            }
        }
        if self.mode_dirty {
            self.mode_dirty = false;
            for v in &mut self.views {
                v.dirty = true;
            }
        }
        let player_chassis = kitted(pixbots_build::Chassis::shaped(&self.args.shape, self.args.look), &self.kit_pick).with_palette(self.livery());
        let Some(g) = self.gl.as_ref() else { return };
        for v in self.views.iter_mut().filter(|v| v.dirty) {
            // an enemy wears the body kit of its role (a real run), or the --enemy-kit if one was given
            let chassis = if v.kind == 0 {
                player_chassis.clone()
            } else if let Some((kit, paint)) = self.lan_looks.get(&v.kind) {
                // another LAN player: their own kit and paint
                let c = kitted(pixbots_build::Chassis::standard(), kit);
                match paint {
                    Some(p) => c.with_palette(*p),
                    None => c,
                }
            } else if let Some(l) = self.roster.look_of(v.kind as usize - 1) {
                // a named character: their own kit, its tier and their paint
                let p = pixbots_build::Palette { primary: l.scheme[0], secondary: l.scheme[1], accent: l.scheme[2] };
                kitted(pixbots_build::Chassis::standard(), &l.kit).with_palette(p)
            } else {
                let role = self.roster.roles.get(v.kind as usize - 1).copied().unwrap_or("");
                kitted(pixbots_build::Chassis::shaped(role_shape(role), pixbots_build::Look::Plain), &enemy_kit_for(self.args.enemy_kit.as_deref(), self.wave_curve, role))
            };
            let build = if v.kind == 0 { self.build.as_ref() } else { self.roster.builds.get(v.kind as usize - 1) };
            let Some(b) = build else {
                v.dirty = false;
                continue;
            };
            let mut meshes = if v.dead.is_empty() || self.mode == pixbots_build::MeshMode::Slab {
                if v.kind != 0 {
                    self.mesh_cache.entry((v.kind, self.mode as u8)).or_insert_with(|| pixbots_build::build_meshes(b, &chassis, self.mode)).clone()
                } else {
                    pixbots_build::build_meshes(b, &chassis, self.mode)
                }
            } else {
                pixbots_build::build_meshes_masked(b, &chassis, &v.dead)
            };
            if v.kind == 0 {
                self.sculpts.append_to_parts(&mut meshes);
            }
            if let Ok(mut new_bot) = g.scene.upload_bot(&g.gl, &meshes) {
                if v.kind == 0 {
                    // the player's bot rolls: its cubes and the flat plates they unroll into
                    let roll = pixbots_build::build_roll(b, &chassis);
                    let _ = g.scene.upload_roll(&g.gl, &mut new_bot, &roll);
                    self.player_roll = Some(roll);
                }
                if let Some(old) = v.gpu.replace(new_bot) {
                    g.scene.free_bot(&g.gl, old);
                }
            }
            v.dirty = false;
        }
    }

    /// Borderless fullscreen on the current screen, or back to a window; the choice is kept in `<data>/fullscreen.txt`.
    fn toggle_fullscreen(&mut self) {
        let Some(g) = &self.gl else { return };
        let Some(win) = &g.window else { return };
        let on = win.fullscreen().is_none();
        win.set_fullscreen(on.then_some(winit::window::Fullscreen::Borderless(None)));
        self.captured_at = Some(Instant::now()); // the switch can echo a focus loss: do not let it drop the mouse
        if let Some(d) = warroom::data_dir() {
            let _ = std::fs::create_dir_all(&d);
            let _ = std::fs::write(d.join("fullscreen.txt"), if on { "1\n" } else { "0\n" });
        }
        println!("[window] fullscreen {}", if on { "on" } else { "off" });
    }

    /// Grab and hide the OS cursor (the reticle is the only cursor while playing), or release it. X11 has no relative "locked" grab, so
    /// fall back to confining the cursor to the window; mouse motion comes from raw device deltas either way.
    fn set_capture(&mut self, on: bool) {
        let Some(win) = self.gl.as_ref().and_then(|g| g.window.as_ref()) else { return };
        if on {
            let res = win.set_cursor_grab(CursorGrabMode::Locked).or_else(|_| win.set_cursor_grab(CursorGrabMode::Confined));
            win.set_cursor_visible(false);
            self.captured = res.is_ok();
            self.captured_at = Some(Instant::now());
            println!("[mouse] captured: {}", if res.is_ok() { "yes" } else { "no (grab refused; cursor hidden only)" });
        } else {
            let _ = win.set_cursor_grab(CursorGrabMode::None);
            win.set_cursor_visible(true);
            self.captured = false;
            println!("[mouse] released");
        }
    }

    /// The garage cursor in the HUD's (scaled) space: where the flat garage screen is laid out and hit-tested.
    fn garage_point(&self) -> [f32; 2] {
        let Some(g) = self.gl.as_ref() else { return [0.0, 0.0] };
        let (w, h) = (g.size.0 as f32, g.size.1 as f32);
        let s = hud::ui_scale(h);
        [(w * 0.5 + self.garage_cursor[0]) / s, (h * 0.5 + self.garage_cursor[1]) / s]
    }

    /// The garage's mouse and A / D, read every frame (not every tick: the game is paused while the garage is open, 2026-11-27). `frames` is
    /// this frame's length in 60ths of a second, so the turns keep the speed they had when they ran per tick.
    fn garage_input(&mut self, frames: f32) {
        if self.garage_u >= 0.98 && self.cutscene.is_none() {
            // plates laid flat: the mouse is a cursor over them, and A / D swing the camera round
            if self.captured {
                let (hw, hh) = self.gl.as_ref().map_or((600.0, 340.0), |g| (g.size.0 as f32 * 0.5, g.size.1 as f32 * 0.5));
                self.garage_cursor[0] = (self.garage_cursor[0] + self.mouse_dx).clamp(-hw, hw);
                self.garage_cursor[1] = (self.garage_cursor[1] + self.mouse_dy).clamp(-hh, hh);
            }
            self.orbit += (self.held.axis(Action::StrafeLeft, Action::StrafeRight) as f32 / 127.0 * 0.02 + if self.flat2d { 0.003 } else { 0.0 }) * frames;
        } else {
            self.orbit += self.mouse_dx * 0.005 + 0.004 * frames; // slow auto-turn so every side of the bot shows
        }
        self.mouse_dx = 0.0;
        self.mouse_dy = 0.0;
    }

    /// Back from photo mode: the game's own tilt-shift again, and the game runs on.
    fn leave_photo(&mut self) {
        self.photo = None;
        self.held = Default::default();
        if let Some(g) = &self.gl {
            g.scene.set_samples(if self.feel[menu::SMOOTH] { self.args.samples } else { 1 });
            g.scene.set_post(self.args.post && self.feel[4], self.args.tilt, self.args.bloom);
            g.scene.set_bases([self.feel[5], self.feel[6], self.feel[7]]);
        }
        println!("[photo] off");
    }

    /// Whether the outside drive cameras are on screen, which the wheel and the middle button zoom.
    fn zoomable(&self) -> bool {
        !self.freecam && !self.in_garage() && !self.args.carrier_mode && self.photo.is_none() && !self.cam.is_first_person()
    }

    /// The middle button: held and slid it zooms the outside cameras, a quick tap fires everything once. With no camera to zoom it fires while held.
    fn middle_button(&mut self, down: bool) {
        if down && self.zoomable() {
            self.drive_zoom.press(Instant::now());
        } else if down {
            self.held.set(Action::Fire2, true);
        } else {
            if self.drive_zoom.release(Instant::now()) {
                self.tap_alpha = 2;
            }
            self.held.set(Action::Fire2, false);
        }
    }

    /// The controls nobody finds by themselves, one after each wave won, each shown once ever.
    fn control_tips(&mut self) {
        let Some(phase) = self.last_snap.as_ref().map(|s| s.game.phase) else { return };
        if self.tip_phase.replace(phase) == Some(phase) || phase != pixbots_sim::Phase::Cleared || self.args.shot.is_some() {
            return;
        }
        let Some(dir) = warroom::data_dir() else { return };
        let path = dir.join("tips.txt");
        let seen = std::fs::read_to_string(&path).unwrap_or_default();
        let key = |a: Action| self.bindings.key_for(a).map(menu::key_name);
        let next = CONTROL_TIPS.iter().filter(|t| !seen.lines().any(|l| l == t.0)).find_map(|t| match t.1 {
            None => Some((t.0, t.2.to_string())),
            Some(a) => key(a).map(|k| (t.0, format!("{k}: {}", t.2))),
        });
        let Some((id, text)) = next else { return };
        self.toasts.push((text, 0, 0.0));
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(&path, format!("{seen}{id}\n"));
    }

    fn make_command(&mut self) -> PlayerCommand {
        self.seq += 1;
        if self.in_garage() {
            // Garage view: the bot stands still and the mouse orbits the camera.
            if self.confirm_pulse.get() > 0 {
                self.confirm_pulse.set(self.confirm_pulse.get() - 1);
            }
            // (the mouse in the garage is read every frame, in `garage_input`: the game is paused there and does not tick)
            return PlayerCommand { player: 0, seq: self.seq, buttons: self.confirm_bits(), ..Default::default() };
        }
        let h = self.held;
        if self.freecam {
            // Mouse swings the camera; the torso keeps its heading. Movement keys still drive the bot.
            self.cam_yaw += self.mouse_dx * 0.005;
            self.cam_pitch = (self.cam_pitch - self.mouse_dy * 0.004).clamp(-0.2, 1.45);
            self.mouse_dx = 0.0;
            self.mouse_dy = 0.0;
        }
        let mut buttons = 0;
        if h.held(Action::Fire1) { buttons |= BTN_FIRE_1; }
        if h.held(Action::Fire2) || self.tap_alpha > 0 { buttons |= BTN_FIRE_2; }
        self.tap_alpha = self.tap_alpha.saturating_sub(1);
        if h.held(Action::GroupPrev) { buttons |= BTN_GROUP_PREV; }
        if h.held(Action::GroupNext) { buttons |= BTN_GROUP_NEXT; }
        if h.held(Action::FireMode) { buttons |= BTN_FIRE_MODE; }
        if h.held(Action::Jumpjet) { buttons |= BTN_JUMPJET; }
        if h.held(Action::Brake) { buttons |= BTN_BRAKE; }
        if h.held(Action::HealPulse) { buttons |= pixbots_sim::command::BTN_HEAL; }
        if h.held(Action::Cloak) { buttons |= pixbots_sim::command::BTN_CLOAK; }
        if h.held(Action::Smoke) { buttons |= pixbots_sim::command::BTN_SMOKE; }
        if h.held(Action::DroneOrders) { buttons |= pixbots_sim::command::BTN_ORDERS; }
        if h.held(Action::UsePower) { buttons |= pixbots_sim::command::BTN_POWER; }
        buttons |= std::mem::take(&mut self.shop_keys);
        if h.held(Action::NextPower) { buttons |= pixbots_sim::command::BTN_POWER_NEXT; }
        if self.cruise {
            buttons |= pixbots_sim::command::BTN_CRUISE;
        }
        buttons |= self.confirm_bits();
        let locked = self.torso_lock;
        if locked {
            buttons |= pixbots_sim::command::BTN_TORSO_LOCK;
        }
        let sens = self.sens * (1.0 - ZOOM_SENS_DROP * self.zoom);
        let (mut torso, mut pitch) = (if self.freecam || locked { 0 } else { mouse_to_torso(self.mouse_dx, sens) }, if self.freecam { 0 } else { mouse_to_torso(-self.mouse_dy, sens) });
        if self.pending_pitch != 0 {
            pitch = pitch.saturating_add(self.pending_pitch);
            self.pending_pitch = 0;
        }
        if self.cursor_mode && !self.freecam && !self.in_garage() {
            // Free cursor: the world ray under the cursor gives the aim. Yaw is sent as an offset from the torso heading, pitch absolute.
            if let (Some(g), Some(snap)) = (self.gl.as_ref(), self.last_snap.as_ref()) {
                let c = [g.size.0 as f32 * 0.5 + self.cursor[0], g.size.1 as f32 * 0.5 + self.cursor[1]];
                let d = g.scene.cursor_dir(c, g.size);
                if d != glam_zero() {
                    let torso_yaw = snap.mechs.first().map(|m| m.torso_yaw).unwrap_or(0.0);
                    let mut off = d.x.atan2(-d.z) - torso_yaw;
                    while off > std::f32::consts::PI {
                        off -= std::f32::consts::TAU;
                    }
                    while off < -std::f32::consts::PI {
                        off += std::f32::consts::TAU;
                    }
                    torso = (off * 1000.0).clamp(-3000.0, 3000.0) as i16;
                    pitch = (d.y.clamp(-1.0, 1.0).asin() * 1000.0) as i16;
                    buttons |= pixbots_sim::command::BTN_CURSOR;
                }
            }
        }
        // The camera's position relative to the bot (cm): aim rays start there, so the on-screen reticle and the shots agree.
        let eye = match (self.gl.as_ref(), self.last_snap.as_ref().and_then(|s| s.mechs.first())) {
            (Some(g), Some(m)) if !self.freecam && !self.in_garage() => {
                let e = g.scene.eye();
                let cm = |v: f32| (v * 100.0).clamp(-32_000.0, 32_000.0) as i16;
                [cm(e.x - m.pos[0]), cm(e.y - m.pos[1]), cm(e.z - m.pos[2])]
            }
            _ => [0; 3],
        };
        self.mouse_dx = 0.0;
        self.mouse_dy = 0.0;
        PlayerCommand {
            player: 0,
            seq: self.seq,
            throttle: h.axis(Action::Back, Action::Forward),
            // Torso lock swaps the pairs: A/D turn the whole bot and Q/E strafe (tank layout).
            strafe: if locked { h.axis(Action::TurnLegsLeft, Action::TurnLegsRight) } else { h.axis(Action::StrafeLeft, Action::StrafeRight) },
            leg_turn: if locked { h.axis(Action::StrafeLeft, Action::StrafeRight) } else { h.axis(Action::TurnLegsLeft, Action::TurnLegsRight) },
            torso_turn: torso,
            torso_pitch: pitch,
            buttons,
            weapon: std::mem::take(&mut self.weapon_req),
            eye,
        }
    }

    /// `--headless-gl`: a GL context on an EGL device with no window and no surface (Mesa's device platform: the GPU's render node, or its
    /// software renderer). Frames go only to the screenshot framebuffer, so nothing appears on the desktop, and a locked screen does not
    /// stall it (GL does not go through the X server).
    fn create_gl_headless(&mut self) -> Result<GlState, String> {
        use glutin::api::egl;
        use glutin::config::ConfigSurfaceTypes;
        use glutin::prelude::*;
        let devices: Vec<egl::device::Device> = egl::device::Device::query_devices().map_err(|e| format!("no EGL devices: {e}"))?.collect();
        // a real GPU first (it has a render node), then whatever is left (Mesa's software device)
        let mut order: Vec<&egl::device::Device> = devices.iter().filter(|d| d.drm_render_device_node_path().is_some()).collect();
        order.extend(devices.iter().filter(|d| d.drm_render_device_node_path().is_none()));
        let mut last = String::from("no EGL device");
        for dev in order {
            let Ok(display) = (unsafe { egl::display::Display::with_device(dev, None) }) else { continue };
            let template = ConfigTemplateBuilder::new().with_depth_size(24).with_surface_type(ConfigSurfaceTypes::empty()).build();
            let Some(config) = (unsafe { display.find_configs(template) }).ok().and_then(|mut c| c.next()) else {
                last = "no EGL config without a surface".into();
                continue;
            };
            let try_ctx = |v: Version| {
                let a = ContextAttributesBuilder::new().with_profile(GlProfile::Core).with_context_api(ContextApi::OpenGl(Some(v))).build(None);
                unsafe { display.create_context(&config, &a) }
            };
            let not_current = match try_ctx(Version::new(4, 2)).or_else(|_| try_ctx(Version::new(3, 3))) {
                Ok(c) => c,
                Err(e) => {
                    last = format!("no GL 4.2/3.3 core context: {e}");
                    continue;
                }
            };
            let ctx = match not_current.make_current_surfaceless() {
                Ok(c) => c,
                Err(e) => {
                    last = format!("make_current_surfaceless: {e}");
                    continue;
                }
            };
            let gl = unsafe { glow::Context::from_loader_function_cstr(|s| display.get_proc_address(s)) };
            let (renderer, version) = unsafe { (gl.get_parameter_string(glow::RENDERER), gl.get_parameter_string(glow::VERSION)) };
            println!("[GL] headless (EGL device {}): renderer: {renderer} | version: {version}", dev.drm_render_device_node_path().map_or("software".to_string(), |p| p.display().to_string()));
            let mut scene = Renderer::new(&gl)?;
            let (theme, room) = self.look();
            scene.set_look(theme, room);
            scene.set_samples(if self.feel[menu::SMOOTH] { self.args.samples } else { 1 });
            scene.set_post(self.args.post && self.feel[4], self.args.tilt, self.args.bloom);
            scene.set_bases([self.feel[5], self.feel[6], self.feel[7]]);
            if let Some(b) = &self.build {
                scene.eye_local = pixbots_build::bot_eye(b, &pixbots_build::Chassis::shaped(&self.args.shape, self.args.look));
                println!("[build] '{}' parts={} tiles={}", b.name, b.parts.len(), b.tile_count());
            }
            let (w, h) = self.args.size;
            unsafe { gl.viewport(0, 0, w as i32, h as i32) };
            return Ok(GlState { window: None, surface: None, ctx: PossiblyCurrentContext::Egl(ctx), gl, renderer: format!("{renderer} / {version} (headless)"), scene, size: (w, h) });
        }
        Err(format!("--headless-gl: {last} (this driver cannot render without a window; run without --headless-gl)"))
    }

    fn create_gl(&mut self, el: &ActiveEventLoop) -> Result<GlState, String> {
        if self.args.headless_gl {
            if self.args.shot.is_none() {
                return Err("--headless-gl draws only into the screenshot framebuffer: add --shot FILE.ppm (or use tools/capture.sh)".into());
            }
            return self.create_gl_headless();
        }
        let attrs = Window::default_attributes().with_title("Pixbots").with_inner_size(winit::dpi::PhysicalSize::new(self.args.size.0, self.args.size.1));
        let template = ConfigTemplateBuilder::new().with_depth_size(24);
        let builder = DisplayBuilder::new().with_window_attributes(Some(attrs));
        let (window, config) = builder
            .build(el, template, |mut configs| configs.next().expect("no GL config"))
            .map_err(|e| format!("display build failed: {e}"))?;
        let window = window.ok_or("no window created")?;
        let raw = window.window_handle().ok().map(|h| h.as_raw());
        let display = config.display();
        let try_ctx = |v: Version| {
            let a = ContextAttributesBuilder::new().with_profile(GlProfile::Core).with_context_api(ContextApi::OpenGl(Some(v))).build(raw);
            unsafe { display.create_context(&config, &a) }
        };
        let not_current = try_ctx(Version::new(4, 2)).or_else(|_| try_ctx(Version::new(3, 3))).map_err(|e| format!("no GL 4.2/3.3 core context: {e}"))?;
        let surf_attrs = window.build_surface_attributes(Default::default()).map_err(|e| format!("surface attrs: {e}"))?;
        let surface = unsafe { display.create_window_surface(&config, &surf_attrs) }.map_err(|e| format!("surface: {e}"))?;
        let ctx = not_current.make_current(&surface).map_err(|e| format!("make_current: {e}"))?;
        let gl = unsafe { glow::Context::from_loader_function_cstr(|s| display.get_proc_address(s)) };
        let interval = if self.args.vsync { SwapInterval::Wait(NonZeroU32::new(1).unwrap()) } else { SwapInterval::DontWait };
        let _ = surface.set_swap_interval(&ctx, interval);
        let (renderer, version) = unsafe { (gl.get_parameter_string(glow::RENDERER), gl.get_parameter_string(glow::VERSION)) };
        let exts: Vec<&str> = ["GL_ARB_buffer_storage", "GL_ARB_timer_query", "GL_ARB_base_instance", "GL_ARB_multi_draw_indirect"]
            .into_iter()
            .filter(|e| gl.supported_extensions().contains(*e))
            .collect();
        println!("[GL] renderer: {renderer} | version: {version} | extensions: {}", exts.join(","));
        let mut scene = Renderer::new(&gl)?;
        let (theme, room) = self.look();
        scene.set_look(theme, room);
        scene.set_samples(if self.feel[menu::SMOOTH] { self.args.samples } else { 1 });
        scene.set_post(self.args.post && self.feel[4], self.args.tilt, self.args.bloom);
        scene.set_bases([self.feel[5], self.feel[6], self.feel[7]]);
        if let Some(b) = &self.build {
            scene.eye_local = pixbots_build::bot_eye(b, &pixbots_build::Chassis::shaped(&self.args.shape, self.args.look));
        }
        if let Some(b) = &self.build {
            println!("[build] '{}' parts={} tiles={}", b.name, b.parts.len(), b.tile_count());
        }
        let sz = window.inner_size();
        unsafe { gl.viewport(0, 0, sz.width as i32, sz.height as i32) };
        Ok(GlState { window: Some(window), surface: Some(surface), ctx, gl, renderer: format!("{renderer} / {version}"), scene, size: (sz.width, sz.height) })
    }

    fn finish(&mut self, el: &ActiveEventLoop) {
        let secs = self.started.elapsed().as_secs_f32();
        if let Some(t) = self.telemetry.as_mut() {
            t.session_end(secs);
        }
        let renderer = self.gl.as_ref().map(|g| g.renderer.clone()).unwrap_or_default();
        let json = self.stats.summary_json(&renderer, secs);
        println!("ROOM_SUMMARY {json}");
        if let Some(path) = &self.args.report {
            if let Err(e) = std::fs::write(path, &json) {
                eprintln!("could not write report {path}: {e}");
            }
        }
        self.done = true;
        el.exit();
    }

    fn frame(&mut self, el: &ActiveEventLoop) {
        if self.needs_free_cursor() && self.captured {
            self.set_capture(false);
        }
        self.first_garage_welcome();
        self.scenario_frame();
        if let Some(keys) = self.args.new_game_keys.take() {
            for tok in keys.split(',').map(str::trim) {
                use winit::keyboard::KeyCode;
                let code = match tok {
                    "enter" => KeyCode::Enter,
                    "esc" => KeyCode::Escape,
                    "up" => KeyCode::ArrowUp,
                    "down" => KeyCode::ArrowDown,
                    "tab" => KeyCode::Tab,
                    "skip" => {
                        self.cutscene = None;
                        if let Some(n) = self.newgame.as_mut() {
                            n.intro_done();
                        }
                        continue;
                    }
                    _ => continue,
                };
                if self.newgame_open() || self.newgame.as_ref().is_some_and(|n| n.stage == newgame::Stage::Title) {
                    let o = self.newgame.as_mut().map(|n| n.key(code)).unwrap_or(newgame::Outcome::Nothing);
                    self.newgame_outcome(el, o);
                }
            }
        }
        let now = Instant::now();
        let dt = now.duration_since(self.last);
        // footage: every frame is the same slice of game time, however long it took to draw (a slow renderer still makes smooth video)
        let dt = self.args.fixed_fps.map_or(dt, |f| std::time::Duration::from_secs_f64(1.0 / f as f64));
        self.clock += dt.as_secs_f32();
        self.last = now;
        self.stats.push_frame(dt.as_secs_f32() * 1000.0);
        self.effects.update(dt.as_secs_f32().min(0.1));
        // masochism's ON A BUDGET: the garage keeps the bot within the coming wave's point budget
        if masochism::level(self.args.masochism).budget {
            let next = self.world.director().wave + 1;
            if let Some(s) = self.session.as_mut() {
                s.editor.budget = Some(pixbots_build::budget::budget(next));
            }
        }
        // The garage roll: plates roll up into the mech when the garage closes, and unroll when it opens (about 1.6 s).
        let (open, step) = (self.in_garage(), dt.as_secs_f32().min(0.1) / GARAGE_ROLL_SECONDS);
        self.garage_u = match self.args.garage_u {
            Some(u) => u,
            None if self.flat2d => if open { 1.0 } else { 0.0 }, // the flat screen needs no roll: it is up at once
            None if open => (self.garage_u + step).min(1.0),
            None => (self.garage_u - step).max(0.0),
        };
        // Frank: a tip when the situation changes (garage, wave cleared, death, losing the legs, the first nuke), and on request.
        self.run_time += dt.as_secs_f32().min(0.1);
        if let Some(n) = self.frank_note.as_mut() {
            n.1 += dt.as_secs_f32().min(0.1);
        }
        if self.frank_note.as_ref().map_or(false, |n| n.1 > FRANK_NOTE_SECONDS) {
            self.frank_note = None;
        }
        // each time a wave ends: queue its story beat and pay the paint money (whether or not Frank is talking)
        if let Some((phase, wave, auto)) = self.last_snap.as_ref().map(|sn| (sn.game.phase, sn.game.wave, sn.game.auto_next.is_some())) {
            if self.frank_phase != Some(phase) {
                if phase == pixbots_sim::Phase::Cleared {
                    // the draft: three tiles to choose from (an unpicked one waits for this breather instead of being replaced)
                    if self.args.draft && self.game_enabled && self.tournament.is_none() && self.draft_offer.is_none() && wave > 0 {
                        self.draft_offer = Some((wave, draft::offer(self.draft_salt, wave)));
                        if let Some(tr) = self.telemetry.as_mut() {
                            tr.log_event(self.run_time, "draft_offer", &format!("\"wave\":{wave}"));
                        }
                        self.world.set_wave_hold(true);
                    }
                    if let Some((data, state)) = self.story.as_mut() {
                        state.on_wave_cleared(data, wave);
                        self.story_wave = self.story_wave.max(wave);
                    }
                    // (a Training lesson's waves pay nothing: the lessons pay by chapter)
                    let (was_open, earned) = (self.paint.open, if self.lesson.is_none() { self.paint.on_wave_cleared(wave) } else { 0 });
                    save_paint(&self.paint);
                    println!("[paint] wave {} cleared: +{earned} money ({} in the wallet){}", wave, self.paint.money, if self.paint.open && !was_open { ", the paint shop is open" } else { "" });
                    // the run is saved at every wave cleared (not during a tournament: its matches are not waves of the run)
                    if self.saves_runs() && self.tournament.is_none() {
                        match self.save_run(true, Some(runsave::AUTO)) {
                            Ok(w) => println!("[save] autosaved: LOAD picks up at wave {w}"),
                            Err(e) => eprintln!("[save] could not save the run: {e}"),
                        }
                    }
                }
                self.frank_phase_tag = Some(match phase {
                    pixbots_sim::Phase::Ready => "first_garage",
                    pixbots_sim::Phase::Cleared if !auto => "garage_return",
                    pixbots_sim::Phase::GameOver => "after_death_core",
                    _ => "",
                });
                self.frank_phase = Some(phase);
            }
        }
        // continuous waves: the story beat that would have played as the garage was left plays in the breather instead (a note, or a short scene that
        // holds the next wave back until it is over or skipped with Esc)
        if let Some((wave, true)) = self.last_snap.as_ref().map(|s| (s.game.wave, s.game.phase == pixbots_sim::Phase::Cleared && s.game.auto_next.is_some())) {
            if self.story_gate_wave != wave && self.cutscene.is_none() {
                self.story_gate_wave = wave;
                self.story_gate();
            }
        }
        if let (Some(frank), Some(sn)) = (self.frank.as_mut(), self.last_snap.as_ref()) {
            let mut tag: Option<&str> = self.frank_phase_tag.take().filter(|t| !t.is_empty());
            let m = &sn.mechs[0];
            if m.toppled && !self.frank_toppled {
                tag = Some("after_topple");
            }
            self.frank_toppled = m.toppled;
            if m.weapon == 3 && !self.frank_nuke_seen {
                self.frank_nuke_seen = true;
                tag = Some("first_nuke");
            }
            if let Some(tag) = tag {
                if let Some(line) = frank.say(tag, self.run_time) {
                    self.frank_note = Some((line.text, 0.0, line.topic));
                }
            }
        }
        self.control_tips();
        if let Some(z) = self.drive_zoom.step(dt.as_secs_f32()) {
            save_zoom(z);
        }
        for t in self.toasts.iter_mut() {
            t.2 += dt.as_secs_f32();
        }
        self.toasts.retain(|t| t.2 < 4.5);
        // the table wall's scrolling ad boards come on in the later waves of the story
        // (a tournament always has them, led by its league and sponsor)
        let tour = self.tournament.as_ref().map(|r| r.info.number);
        let table = self.world.table_family();
        // (the wave on the table counts too: a run started at a later wave has its boards before its first clear)
        let ad_wave = self.story_wave.max(self.last_snap.as_ref().map_or(0, |s| s.game.wave));
        if ad_wave != self.ticker_wave || self.ticker_wave == u32::MAX || tour != self.ticker_tournament || Some(table) != self.ticker_table {
            self.ticker_wave = ad_wave;
            self.ticker_tournament = tour;
            self.ticker_table = Some(table);
            let stages = pixbots_build::tables::stages();
            let table_ads = stages.look(table).and_then(|l| l.ads.clone()).unwrap_or_default();
            let mut lines = self.story.as_ref().and_then(|(d, _)| d.ticker_lines_with(ad_wave, &table_ads));
            if let Some(run) = &self.tournament {
                // a tournament's boards are its sponsor's alone: the league, then the sponsor's name between each of its slogans
                lines = Some(sponsor_boards(&pixbots_tournament::schedule::league_name(&run.info), run.info.sponsor, stages.sponsor_ads(run.info.sponsor)));
            }
            let text = lines.map(|l| l.join("\n"));
            if let Some(g) = self.gl.as_ref() {
                g.scene.set_ticker(text);
            }
        }
        if let Some(g) = self.gl.as_ref() {
            let (tiles, parts) = self.last_snap.as_ref().map_or((0, 0), |s| s.haul);
            let mut debug = Vec::new();
            if self.debug_open {
                use pixbots_sim::loot::{RARITY_NAMES, TILE_TYPES};
                debug.push((format!("DEBUG LOOT   RARITY: {}", RARITY_NAMES[self.debug_sel.1 as usize].to_uppercase()), false));
                debug.push(("UP DOWN TILE   LEFT RIGHT RARITY".to_string(), false));
                debug.push(("INSERT GRANT TILE   BACKSPACE GRANT PART".to_string(), false));
                let maker = self.debug_part.0.map_or("ANY", |m| pixbots_build::partgen::MAKER_NAMES[m]).to_uppercase();
                let slot = self.debug_part.1.map_or("ANY", |s| pixbots_sim::loot::slot_name(DEBUG_SLOTS[s % DEBUG_SLOTS.len()])).to_uppercase();
                debug.push((format!("PAGE UP DOWN MAKER: {maker}   HOME END SLOT: {slot}"), false));
                let n = TILE_TYPES.len();
                for k in 0..9usize {
                    let i = (self.debug_sel.0 + n + k - 4) % n;
                    debug.push((TILE_TYPES[i].to_string(), k == 4));
                }
            }
            // the weapons list (top right): the active group and its mode, every group's own mode, then each weapon with the groups it is in;
            // the weapons of the active group are bright
            let groups: Vec<(String, bool)> = {
                let mounts = self.world.mounts_of(0);
                if mounts.is_empty() {
                    Vec::new()
                } else {
                    let (active, mode) = self.world.fire_state(0);
                    let modes = self.world.group_modes(0);
                    let counts = self.world.group_counts(0);
                    let key = |a: Action| self.bindings.key_for(a).map_or("-".to_string(), menu::key_name);
                    let mut v = vec![(format!("GROUP {}  {}", active + 1, mode.name()), true), (format!("{} {} GROUP   {} MODE", key(Action::GroupPrev), key(Action::GroupNext), key(Action::FireMode)), false)];
                    let used: Vec<String> = (0..pixbots_sim::GROUP_COUNT).filter(|k| counts[*k] > 0).map(|k| format!("{} {}", k + 1, modes[k].name())).collect();
                    if used.len() > 1 {
                        v.push((used.join("  "), false));
                    }
                    for mt in mounts {
                        let gs: String = (0..pixbots_sim::GROUP_COUNT).filter(|g| mt.groups >> g & 1 != 0).map(|g| (g + 1).to_string()).collect::<Vec<_>>().join(" ");
                        let elem = pixbots_build::flow::SYN_NAMES[mt.elem as usize % pixbots_build::flow::SYN_NAMES.len()].to_uppercase();
                        let how = if mt.seek { " SEEKING".to_string() } else if mt.pattern != pixbots_sim::FirePattern::Normal { format!(" {}", mt.pattern.name()) } else { String::new() };
                        v.push((format!("{} {:.0}{}   G {}", elem, mt.damage * pixbots_sim::tune().player_shot, how, gs), mt.groups >> active & 1 != 0));
                    }
                    v
                }
            };
            g.scene.set_fire_groups(groups);
            self.hit_t = (self.hit_t - dt.as_secs_f32()).max(0.0);
            if self.hit_t <= 0.0 {
                self.hit_kill = false;
            }
            g.scene.set_hit_marker(if self.hit_kill { (self.hit_t / 0.45).min(1.0) } else { (self.hit_t / 0.2).min(1.0) }, self.hit_kill);
            self.juice.frame(dt.as_secs_f32().min(0.1));
            // the crate reveal: each card's sound as it turns over, one per rarity tier
            for r in std::mem::take(&mut self.juice.reveal_sounds) {
                self.audio.sfx(pixbots_audio::sfx::Sfx::reveal(r), 0.0, None);
            }
            g.scene.set_feel(renderer::FeelView {
                shake: self.juice.shake(),
                scorches: self.juice.scorches.clone(),
                numbers: self.juice.numbers.iter().map(|d| {
                    let (rise, scale, alpha) = feel::Feel::number_look(d);
                    ([d.pos[0], d.pos[1] + 6.0 + rise, d.pos[2]], feel::short(d.amount), scale, alpha, d.kill)
                }).collect(),
                hurt: self.juice.hurt.iter().map(|(b, age)| (*b, 1.0 - age / feel::HURT_LIFE)).collect(),
                hurt_flash: self.juice.hurt_flash,
                low_pulse: self.juice.low_pulse(),
                tally: self.juice.tally.as_ref().map(|t| ("HOW IT WENT".to_string(), t.lines())),
                reveal: self.juice.tally.as_ref().map_or(Vec::new(), |t| t.shown_cards()),
                bob: self.juice.bob(),
                down: self.last_snap.as_ref().filter(|s| s.mechs.first().is_some_and(|m| m.dead)).map(|_| self.juice.hurt_report()).filter(|r| !r.is_empty()),
                boss: self.juice.boss.as_ref().map(|b| {
                    let card = if b.age < 0.3 { b.age / 0.3 } else if b.age < feel::BOSS_CARD_SECONDS - 0.5 { 1.0 } else { ((feel::BOSS_CARD_SECONDS - b.age) / 0.5).max(0.0) };
                    (b.name.to_string(), b.hp, b.chip, card)
                }),
            });
            let controls_card = {
                let fighting_w1 = self.last_snap.as_ref().is_some_and(|s| s.game.phase == pixbots_sim::Phase::Fighting && s.game.wave == 1);
                if fighting_w1 {
                    if self.held.held(Action::Forward) || self.held.held(Action::Back) || self.held.held(Action::StrafeLeft) || self.held.held(Action::StrafeRight) {
                        self.controls_used[0] = true;
                    }
                    if self.captured && (self.mouse_dx.abs() > 0.5 || self.mouse_dy.abs() > 0.5) {
                        self.controls_used[1] = true;
                    }
                    if self.held.held(Action::Fire1) || self.held.held(Action::Fire2) {
                        self.controls_used[2] = true;
                    }
                    if self.in_garage() {
                        self.controls_used[3] = true;
                    }
                }
                if fighting_w1 && !self.controls_card_hidden && !self.controls_used.iter().all(|&u| u) {
                    let k = |a| self.bindings.key_for(a).map(menu::key_name).unwrap_or_else(|| "?".to_string());
                    vec![
                        format!("MOVE: {}/{}  STRAFE: {}/{}", k(Action::Forward), k(Action::Back), k(Action::StrafeLeft), k(Action::StrafeRight)),
                        format!("TURN: {}/{}  AIM: MOUSE", k(Action::TurnLegsLeft), k(Action::TurnLegsRight)),
                        format!("FIRE: L-CLICK / {}  ZOOM: R-CLICK", k(Action::Fire1)),
                        format!("GARAGE: {}  JETS: {}", k(Action::ToggleGarage), k(Action::Jumpjet)),
                    ]
                } else {
                    Vec::new()
                }
            };
            g.scene.set_loot_ui(hud::LootHud { haul: if tiles + parts > 0 || self.game_enabled { Some((tiles, parts)) } else { None }, toasts: self.toasts.clone(), debug, lesson: self.lesson_hud(), draft: if self.draft_open() { self.draft_offer.as_ref().map(|d| draft::lines(&d.1)).unwrap_or_default() } else { Vec::new() }, controls_card });
            let alpha = self.frank_note.as_ref().map(|n| (((FRANK_NOTE_SECONDS - n.1) / 1.5).clamp(0.0, 1.0), n.0.clone()));
            g.scene.set_note(alpha.map(|(a, t)| (t, a)));
        }
        // A cutscene runs on its own clock; a click advances it, and it ends back in the garage.
        let click = std::mem::take(&mut self.cutscene_click);
        if let Some(cs) = self.cutscene.as_mut() {
            cs.update(dt.as_secs_f32().min(0.1), click);
            if cs.done {
                self.cutscene = None;
                if let Some(n) = self.newgame.as_mut() {
                    n.intro_done(); // Frank has had his say: on to the pick
                }
            }
        }
        // Smooth zoom toward the target (about 0.1 s).
        let target = if self.zoom_held { 1.0 } else { 0.0 };
        self.zoom += (target - self.zoom) * (dt.as_secs_f32() * 14.0).min(1.0);
        self.stats.maybe_canary();

        // Fixed-step sim, driven through the local transport (same path a network host would use).
        // the garage open (Tab) stops the game: in the middle of a wave nothing shoots at you while you look at the build, and in the 5 s breather the countdown to
        // the next wave waits, so a wave never starts under an open garage
        let story_pause = self.last_snap.as_ref().is_some_and(|s| sim_paused(self.garage, self.cutscene.is_some(), s.game.phase, s.game.auto_next.is_some()));
        self.pad_frame();
        // any garage stops the game, the one between waves too (the user, 2026-11-27: "if the simulation could just pause while I'm in the garage"):
        // only a press of Start (Enter, or the garage's button) runs it, so that press reaches the table and the next wave begins
        let starting = self.held.held(Action::Confirm) || self.confirm_pulse.get() > 0;
        let garage_pause = self.in_garage() && self.tournament.is_none() && !starting;
        if (self.menu.is_none() && !self.newgame_open() && !story_pause && !garage_pause && self.photo.is_none()) || self.last_snap.is_none() {
            self.acc += dt.as_secs_f64().min(0.25);
        } else {
            self.acc = 0.0; // the pause menu: the game stands still
        }
        // debug grants (F4 panel) land at once, paused or not: they used to wait for a sim tick, and the garage now stops the sim, so a tile or
        // part granted in the garage never arrived (2026-11-28)
        for d in std::mem::take(&mut self.debug_grants) {
            self.world.debug_grant(d);
        }
        let step = 1.0 / TICK_HZ as f64;
        if self.game_mode.is_none() && self.args.mode.is_some() && !self.args.host && self.args.connect.is_none() {
            if let Some(build) = self.build.clone() {
                let slug = self.args.mode.clone().unwrap_or_default();
                let seed = self.args.seed.unwrap_or_else(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_secs()));
                match modes::ModePlay::new(&slug, build, seed) {
                    Some(m) => self.game_mode = Some(m),
                    None => {
                        self.toasts.push((format!("THERE IS NO GAME MODE CALLED {}", slug.to_uppercase()), 3, 0.0));
                        self.args.mode = None;
                    }
                }
                self.roster.builds.truncate(self.roster.base_len);
                self.close_garage();
            }
        }
        // a LAN match: the server keeps time, so every tick that has arrived runs now (no pause, garage or hit-stop: the world is shared)
        self.lan_frame();
        let lan_you = self.lan.as_ref().and_then(|l| l.you);
        if lan_you.is_some() {
            self.acc = self.lan.as_ref().map_or(0, |l| l.waiting_ticks()) as f64 * step + step * 0.5;
        }
        while self.acc >= step {
            // hit-stop (feel.rs): the world holds still for a few frames after a kill; it runs on after, nothing is lost
            if self.juice.hitstop > 0 && lan_you.is_none() && self.game_mode.is_none() {
                self.juice.hitstop -= 1;
                self.acc -= step;
                continue;
            }
            let c = self.make_command();
            self.client.send_command(c);
            self.cmd_buf.clear();
            self.server.drain_commands(&mut self.cmd_buf);
            if self.autopilot {
                // the AI flies the player's bot (scripted footage): its commands must not be overridden by an idle keyboard's
                self.cmd_buf.retain(|c| c.player != 0 || c.buttons & pixbots_sim::command::BTN_CONFIRM != 0);
            }
            let t0 = Instant::now();
            // a LAN match runs its own world (lan.rs); the game's own stands still meanwhile
            let lan_snap = if lan_you.is_some() { self.lan.as_mut().and_then(|l| l.run_tick(c, &mut self.lan_kinds, &mut self.roster.builds)) } else { None };
            if lan_you.is_some() && lan_snap.is_none() {
                self.acc -= step;
                continue;
            }
            let lan_snap = match self.game_mode.as_mut() {
                Some(m) => {
                    let told = m.step(c, &mut self.roster.builds);
                    self.toasts.extend(told.toasts.into_iter().map(|t| (t, 2, 0.0)));
                    if let Some(g) = self.gl.as_ref() {
                        *g.scene.banner.borrow_mut() = told.banner;
                    }
                    Some(told.snap)
                }
                None => {
                    if let (Some(l), Some(g)) = (self.lan.as_ref(), self.gl.as_ref()) {
                        *g.scene.banner.borrow_mut() = l.banner();
                    }
                    lan_snap
                }
            };
            if lan_snap.is_none() {
                self.world.set_damage_cap(self.feel[menu::DAMAGE_CAP]);
                self.world.tick(&self.cmd_buf);
            }
            for e in self.world.cat_events().to_vec() {
                self.on_cat_event(e);
            }
            if let Some(r) = self.world.take_rescue() {
                // the safety net lifted a pinned player out: say so, and log what the bot and its surroundings were (so the cause can be found)
                println!("[stuck] held {:.0} s trying to move at ({:.0}, {:.0}); lifted to ({:.0}, {:.0}). toppled={} frozen={} legs={:.2}/{:.2} enemies within 20 m={} pillar within 12 m={}", pixbots_sim::world::STUCK_SECONDS, r.from[0], r.from[2], r.to[0], r.to[2], r.toppled, r.frozen, r.regions[4], r.regions[5], r.enemies_within_20, r.pillar_within_12);
                self.toasts.push(("STUCK: LIFTED OUT".to_string(), 2, 0.0));
            }
            self.stats.push_tick(t0.elapsed().as_secs_f32() * 1000.0);
            if self.args.cat_now && !self.cat_shown && self.world.mechs().len() > 1 {
                self.cat_shown = true;
                let p = self.world.mechs()[0].pos;
                self.world.debug_cat_visit([p[0] + 60.0, p[2] - 80.0], self.args.cat_skip);
                if self.args.cat_angry {
                    self.world.debug_cat_hostile();
                }
                if let Some(secs) = self.args.cat_play {
                    self.world.debug_cat_play(1, secs);
                }
            }
            if self.args.loot_demo && !self.topple_done && self.world.mechs().len() > 3 {
                // debug: destroy the wave at once to show the drops, and open the grant panel with a few items already granted
                self.world.debug_kill_enemies();
                self.debug_open = true;
                for (t, r) in [("Amplifier", 3u8), ("Splitter", 1), ("Shield Generator", 4)] {
                    self.world.debug_grant(pixbots_sim::LootDrop::Tile(pixbots_sim::LootTile::new(t, r)));
                }
                self.topple_done = true;
            }
            if self.args.topple && !self.topple_done && self.world.mechs().len() > 3 {
                // debug: cut the spine of every enemy once the wave has spawned
                for j in 1..self.world.mechs().len() {
                    self.world.debug_cut_spine(j);
                }
                self.topple_done = true;
            }
            let snap = lan_snap.unwrap_or_else(|| self.world.snapshot());
            for d in &snap.picked {
                match d {
                    pixbots_sim::LootDrop::Tile(t) if pixbots_sim::loot::is_plumbing(&t.tile_type) => {
                        self.toasts.push((format!("+{} SCRAP ({})", pixbots_sim::world::scrap_value(t.rarity), t.tile_type.to_uppercase()), d.rarity(), 0.0));
                    }
                    _ => self.toasts.push((d.label(), d.rarity(), 0.0)),
                }
            }
            for e in &snap.powers.events {
                use pixbots_sim::powerup::PowerEvent as P;
                let (text, tier) = match e {
                    P::Picked(k) => (format!("POWER-UP: {}  ({})", k.name(), k.blurb().to_uppercase()), 3),
                    P::Used(k) => (format!("{}!", k.name()), 4),
                    P::Full(k) => (format!("POWER-UP SLOTS FULL: USE ONE (G) TO TAKE THE {}", k.name()), 1),
                    P::Expired(n) => (format!("{n} POWER-UP{} UNUSED: GONE WITH THE BLOCK", if *n == 1 { "" } else { "S" }), 1),
                };
                self.toasts.push((text, tier, 0.0));
            }
            if self.toasts.len() > 6 {
                let n = self.toasts.len() - 6;
                self.toasts.drain(..n);
            }
            if snap.cat.is_some() && !self.cat_seen {
                self.toasts.push(("MAJOR TOM IS ON THE TABLE".to_string(), 3, 0.0));
            }
            if let Some(c) = &snap.cat {
                if std::env::var("CATDBG").is_ok() && snap.tick % 30 == 0 {
                    println!("[cat] tick {} phase {:?} t {:.2}", snap.tick, c.phase, c.t);
                }
            }
            self.cat_seen = snap.cat.is_some();
            if snap.cat_events.iter().any(|e| matches!(e, pixbots_sim::cat::CatEvent::Petted)) {
                self.toasts.push(("MAJOR TOM APPROVES. LUCKY FIND.".to_string(), 3, 0.0));
            }
            self.effects.ingest(&snap);
            let bosses: Vec<bool> = snap.mechs.iter().map(|m| self.world.director().templates.get((m.kind as usize).wrapping_sub(1)).is_some_and(|t| t.boss)).collect();
            self.juice.ingest(&snap, &bosses);
            self.sounds_for(&snap);
            for h in &snap.hits {
                if let (Some((_, cell)), Some(v)) = (h.destroyed, self.views.get_mut(h.mech as usize)) {
                    v.dead.insert(cell);
                    v.dirty = true;
                }
            }
            for d in &snap.detached {
                if let Some(v) = self.views.get_mut(d.mech as usize) {
                    v.dead.insert(d.cell); // cubes cut off from the core fall away: gone from the mesh, thrown as debris
                    v.dirty = true;
                }
            }
            self.server.send_snapshot(snap);
            self.acc -= step;
        }
        // Keep the newest snapshot: frames that run between sim ticks must still draw the scene.
        if let Some(n) = self.client.latest_snapshot() {
            self.last_snap = Some(n);
        }
        self.telemetry_frame();
        self.arch_enemy_frame();
        self.tournament_frame();
        self.puzzle_frame();
        self.training_frame();
        if let Some(g) = &self.gl {
            let px = [g.size.0 as f32 * 0.5 + self.garage_cursor[0], g.size.1 as f32 * 0.5 + self.garage_cursor[1]];
            if let Some(b) = self.builder.as_mut() {
                b.pick(px, g.size);
                g.scene.set_builder(Some(b.frame()));
            }
            let (ctrl_down, shift_down) = (self.ctrl_down, self.shift_down);
            if let Some(sc) = self.sculptor.as_mut() {
                if self.sculpt_dragging {
                    sc.stroke(self.mouse_px, g.size, ctrl_down, shift_down);
                } else {
                    sc.pick(self.mouse_px, g.size);
                }
                g.scene.set_sculpt(Some(sc.frame()));
            }
            g.scene.set_paint_bench(self.paint_shop_open.then(|| self.paint_shop_lines()));
        }
        self.guns_silent_frame(dt.as_secs_f32());
        self.music_frame();

        let snap = self.last_snap.clone();

        self.learn_frame(dt.as_secs_f32());
        // the enemy radio is planned with the wave, while you are still in the garage: it keys up when the fight starts, not over the toolbar
        let fighting = snap.as_ref().is_some_and(|s| s.game.phase == pixbots_sim::Phase::Fighting);
        let radio_waits = !fighting && self.subtitle.as_ref().is_some_and(|(t, _)| t.starts_with("ENEMY RADIO"));
        if let Some((_, age)) = self.subtitle.as_mut().filter(|_| !radio_waits) {
            *age += dt.as_secs_f32();
        }
        self.chatter.frame(dt.as_secs_f32());
        if self.in_garage() && self.photo.is_none() {
            self.garage_input((dt.as_secs_f32() * 60.0).min(6.0));
        }
        if let Some(p) = self.photo.as_mut() {
            // only a captured mouse swings it (raw motion arrives even when the window is not in front); A D Q E work either way
            if self.captured {
                p.mouse(self.mouse_dx, self.mouse_dy);
            }
            p.frame(dt.as_secs_f32());
            self.mouse_dx = 0.0;
            self.mouse_dy = 0.0;
        }
        if self.args.carrier_mode {
            if self.world.rts_pilot().is_none() {
                let spd = self.rts_zoom * 0.75 * dt.as_secs_f32();
                if self.rts_pan_keys[0] { self.rts_pan[1] -= spd; }
                if self.rts_pan_keys[1] { self.rts_pan[1] += spd; }
                if self.rts_pan_keys[2] { self.rts_pan[0] -= spd; }
                if self.rts_pan_keys[3] { self.rts_pan[0] += spd; }
                if let Some(size) = self.gl.as_ref().map(|g| g.size).filter(|_| self.cursor_inside && !self.in_garage() && self.menu.is_none() && !self.carrier_setup_open) {
                    let [x, y] = edge_scroll(self.mouse_px, size);
                    self.rts_pan = [self.rts_pan[0] + x * spd, self.rts_pan[1] + y * spd];
                }
                if let Some(half) = self.last_snap.as_ref().map(|s| s.extents) {
                    self.rts_pan = [self.rts_pan[0].clamp(-half[0], half[0]), self.rts_pan[1].clamp(-half[1], half[1])];
                }
            }
        }
        if self.subtitle.as_ref().is_some_and(|(_, a)| *a > 2.0) {
            self.subtitle = None;
        }
        if let Some(g) = &self.gl {
            g.scene.set_packet_mode(self.args.packets);
            g.scene.set_hint_keys([Action::UsePower, Action::NextPower, Action::DroneOrders, Action::Cloak, Action::Smoke, Action::HealPulse].map(|a| self.bindings.key_for(a).map_or("-".to_string(), menu::key_name)));
            let (theme, room) = self.look();
            g.scene.set_look(theme, room); // the table changes with the waves and for tournaments
            g.scene.set_shelves(self.shop_levels());
            g.scene.set_lineup(self.args.lineup, self.args.orbit);
            let hostile = self.last_snap.as_ref().and_then(|s| s.cat).is_some_and(|c| c.phase == pixbots_sim::cat::Phase::Hostile);
            g.scene.set_subtitle(match (&self.subtitle, hostile) {
                _ if self.photo.is_some() => self.photo.as_ref().filter(|p| !p.want).map(|p| p.hint()),
                (Some(_), _) if radio_waits => None,
                (Some((t, _)), _) => Some(t.clone()),
                (None, true) => Some("MAJOR TOM IS NOT HAPPY".to_string()),
                _ => None,
            });
        }
        self.sync_views();
        self.garage_editor_frame(dt.as_secs_f32());
        self.sync_views();
        // The flat garage screen: laid out for this window and cursor, the hex under the cursor described.
        self.flat_layout = None;
        if let (true, Some(g), Some(s)) = (self.flat2d && self.editing(), self.gl.as_ref(), self.session.as_ref()) {
            // laid out where the HUD draws it: in the scaled-down HUD space (hud::logical_size), the cursor too
            let (lw, lh, _) = hud::logical_size(g.size.0 as f32, g.size.1 as f32);
            let size = (lw, lh);
            let cursor = self.garage_point();
            // the next wave's house rule is told here too (the banner is hidden on this screen)
            let told = snap.as_ref().map(|sn| {
                let mut parts: Vec<String> = Vec::new();
                if sn.game.next_rule != pixbots_sim::TableRule::Plain {
                    parts.push(sn.game.next_rule.name().to_string());
                }
                if sn.game.next_extraction {
                    parts.push("EXTRACTION".to_string());
                }
                parts
            }).filter(|p| !p.is_empty()).map(|p| format!("  ({})", p.join(", ")));
            let start = match snap.as_ref().map(|sn| (sn.game.phase, sn.game.wave)) {
                Some((pixbots_sim::Phase::Fighting, _)) => "BACK TO THE FIGHT".to_string(),
                Some((pixbots_sim::Phase::Cleared, wv)) => format!("START WAVE {}{}", wv + 1, told.unwrap_or_default()),
                Some((pixbots_sim::Phase::GameOver, _)) => "RESTART".to_string(),
                // ready: the next wave (wave 1 on a new run, a later one on a loaded run or --start-wave)
                Some((pixbots_sim::Phase::Ready, wv)) => format!("START WAVE {}", wv + 1),
                _ => "START WAVE 1".to_string(),
            };
            let start = if self.carrier_editing_slot.is_some() { "SAVE & BACK".to_string() } else { start };
            let weapon_list: Vec<(String, u8)> = Self::weapon_rows(s);
            let drag = match self.flat_drag {
                Some(FlatDrag::Row(_)) => s.selected(self.world.haul()).map(|t| t.tile_type.to_uppercase()),
                Some(FlatDrag::Hex(t)) => s.tile_at(t).map(|t| t.tile_type.to_uppercase()),
                Some(FlatDrag::Weapon(i)) => weapon_list.get(i).map(|w| w.0.clone()),
                Some(FlatDrag::Dial) => None,
                None => s.held_link.as_ref().map(|(_, _, t)| t.tile_type.to_uppercase()),
            };
            let mut parts_sell: Vec<Option<String>> = Vec::new();
            let parts = self.flat_parts.as_ref().map(|lib| {
                let fits: Vec<&PartChoice> = lib.iter().filter(|c| c.part.slot == s.tab).collect();
                let title = format!("PARTS FOR {}   WALLET {} MONEY", flat::slot_label(s.tab), self.paint.money);
                let rows: Vec<String> = fits.iter().take(11).map(|c| c.label.clone()).collect();
                let worn = s.editor.build.part(s.tab).cloned();
                // found parts sell by rarity; a bought shop part sells back for half what it cost (2026-11-28); never the one worn
                parts_sell = fits
                    .iter()
                    .take(11)
                    .map(|c| {
                        let wearing = worn.as_ref().is_some_and(|w| same_part(w, &c.part));
                        match (&c.found, &c.shop) {
                            (Some(d), _) => Some(if wearing { "WEARING IT".to_string() } else { format!("SELL {}", d.sell_value()) }),
                            (None, Some(b)) if b.owned || self.owned_shop.contains(b.id) => Some(if wearing { "WEARING IT".to_string() } else { format!("SELL BACK {}", b.cost / 2) }),
                            _ => None,
                        }
                    })
                    .collect();
                let note = if fits.len() > 11 { format!("{} MORE NOT SHOWN", fits.len() - 11) } else if fits.is_empty() { "NO SAVED OR STOCK PART FITS THIS SLOT YET: SAVE A BUILD (S) TO ADD ITS PARTS".to_string() } else { "THE OLD PART'S LOOSE TILES GO BACK TO THE HAUL".to_string() };
                (title, rows, note)
            });
            let groups = if self.flat_groups { Some(weapon_list.clone()) } else { None };
            let weapons = self.flat_weapons.map(|tab| {
                let dial = self.weapons_dial.and_then(|t| {
                    let (idxs, title) = match t {
                        flat::DialTarget::Weapon(i) => (vec![i], weapon_list.get(i).map(|w| w.0.clone()).unwrap_or_default()),
                        flat::DialTarget::Group => (garage::group_members(s, tab), format!("GROUP {tab}")),
                    };
                    garage::dial_ui(s, &idxs, title)
                });
                flat::WeaponsUi { rows: Self::weapon_infos(s), tab, dial }
            });
            let ui = flat::Ui { popup: self.flat_popup, element_pick: self.flat_element_pick && self.flat_popup.is_some(), drag, codex: self.flat_codex, manual_page: self.flat_manual_page, parts, parts_sell, groups, weapons, drawer: self.flat_drawer, locked_below: (!self.feel[menu::ALL_BUTTONS] && self.lesson.is_none()).then(|| self.world.director().wave) };
            self.flat_layout = Some(flat::build(s, self.world.haul(), size, cursor, &start, &ui));
        }
        if self.flat_drag == Some(FlatDrag::Dial) {
            self.dial_apply(Some(true)); // the heading follows the cursor while the button is held
        }
        // Garage inspector: with the plates laid flat, whatever the crosshair is over is raised and described.
        self.roll_pick = None;
        if let (Some(g), Some(roll), Some(sn)) = (self.gl.as_ref(), self.player_roll.as_ref(), snap.as_ref()) {
            let mut text = None;
            if self.garage_u >= 0.98 && self.cutscene.is_none() && !self.flat2d {
                let (eye, dir) = (g.scene.eye(), g.scene.cursor_dir([g.size.0 as f32 * 0.5 + self.garage_cursor[0], g.size.1 as f32 * 0.5 + self.garage_cursor[1]], g.size));
                let p = sn.mechs[0].pos;
                self.roll_pick = pixbots_build::pick_plate(roll, [eye.x - p[0], eye.y, eye.z - p[2]], [dir.x, dir.y, dir.z]);
                if let Some(info) = self.roll_pick.and_then(|i| roll.cells[i].info.as_ref()) {
                    text = self.session.as_ref().and_then(|s| s.describe((info.slot, info.hex), self.world.haul())).or_else(|| Some(plate_text(info)));
                }
            }
            let flat = self.garage_u >= 0.98 && self.cutscene.is_none();
            if self.flat2d && flat {
                if let (Some(Some(flat::Hit::Hex(t))), Some(s)) = (self.flat_layout.as_ref().map(|l| l.at(self.garage_point())), self.session.as_ref()) {
                    text = s.describe(t, self.world.haul());
                }
            }
            g.scene.set_flat(self.flat_layout.as_ref().map(|l| l.flat.clone()));
            g.scene.set_run_label(self.run_label.clone());
            let mut mv = self.menu.as_ref().map(|m| m.view(&self.bindings, self.sens)).or_else(|| self.newgame.as_ref().and_then(|n| n.view()));
            match mv.as_mut() {
                Some(v) => self.menu_anim.stamp(v, dt.as_secs_f32()),
                None => self.menu_anim.reset(),
            }
            g.scene.set_menu(mv);
            let names = self.enemy_names();
            g.scene.set_warroom(self.warroom.as_ref().filter(|w| w.open && flat).map(|w| w.hud(&names)));
            match self.session.as_ref() {
                Some(s) if flat => g.scene.set_garage_editor(s.tints(roll), Some(s.panel(self.world.haul()))),
                _ => g.scene.set_garage_editor(Vec::new(), None),
            }
            g.scene.set_inspector(text, if self.garage_u >= 0.98 && self.cutscene.is_none() { Some([g.size.0 as f32 * 0.5 + self.garage_cursor[0], g.size.1 as f32 * 0.5 + self.garage_cursor[1]]) } else { None });
        }
        let carrier_bar = self.carrier_ui_active().then(|| self.carrier_bar_view());
        if let Some(g) = &self.gl {
            let (x, z) = match &snap {
                Some(sn) => {
                    if let Some(cs) = &self.cutscene {
                        g.scene.set_cutscene(Some(cutscene_frame(cs, self.window_sky())));
                    }
                    let title = self.newgame.as_ref().is_some_and(|n| n.stage == newgame::Stage::Title) && self.menu.is_none();
                    if !title {
                        g.scene.set_night([0.0, 0.0], 1.0, 0.0);
                    }
                    g.scene.set_photo(self.photo.is_some() || !self.hud_on); // a clean screen: photo mode, or the HUD switched off (H)
                    if let Some(p) = &self.photo {
                        g.scene.set_samples(if self.feel[menu::SMOOTH] { self.args.samples } else { 1 });
                        g.scene.set_post(self.args.post && self.feel[4], p.tilt_strength(), self.args.bloom);
                    }
                    let view = if self.cutscene.is_some() {
                        View::Cutscene
                    } else if let Some(p) = &self.photo {
                        View::Free { yaw: p.yaw, pitch: p.pitch, dist: p.dist, focus: None }
                    } else if title {
                        // the title screen: a low camera swaying slowly round the bot's front three-quarter view, with the bot held in the right
                        // third so the menu has the left of the screen
                        let t = self.clock;
                        let m0 = sn.mechs[0];
                        let yaw = m0.leg_yaw + 0.55 + 0.45 * (t * 0.11).sin();
                        let (right, dist) = ([yaw.cos(), yaw.sin()], 19.0);
                        let side = 6.0;
                        g.scene.set_night([m0.pos[0], m0.pos[2]], 45.0, 1.0);
                        View::Free { yaw, pitch: 0.06, dist, focus: Some([m0.pos[0] - right[0] * side, m0.pos[1], m0.pos[2] - right[1] * side]) }
                    } else if self.in_garage() || self.garage_u > 0.001 {
                        View::Garage { orbit: self.orbit, unroll: if self.flat2d { 0.0 } else { self.garage_u }, fit: self.views.first().and_then(|v| v.gpu.as_ref()).map_or(0.0, Renderer::roll_radius), flat: self.flat2d }
                    } else if let Some(c) = sn.cat.filter(|c| c.toy > 0) {
                        // a murder scene: the camera swings round Major Tom and his toy (and gives the view back when he is bored)
                        let mid = [(c.pos[0] + c.toy_p[0]) * 0.5, 0.0, (c.pos[1] + c.toy_p[2]) * 0.5];
                        View::Free { yaw: 0.6 + sn.tick as f32 * 0.011, pitch: 0.38, dist: 115.0, focus: Some(mid) }
                    } else if self.args.carrier_mode || self.lan.as_ref().is_some_and(|l| l.playing() && l.settings.as_ref().is_some_and(|s| s.game_type == pixbots_net::msg::GameType::Carrier)) {
                        match self.world.rts_pilot() {
                            Some(pixbots_sim::RtsPilot::Vehicle(vid)) => {
                                if self.is_piloting_carrier() {
                                    g.scene.set_rts_selected(&self.rts_selected);
                                }
                                let focus = sn.vehicles.iter().find(|v| v.id == vid).map(|v| v.pos).unwrap_or(sn.mechs[0].pos);
                                // a battleship is seen from further off and higher, so the fall of shot is in view
                                let big = sn.vehicles.iter().any(|v| v.id == vid && v.kind == pixbots_sim::vehicle::VehicleKind::Battleship);
                                let (pitch, dist) = if big { ((-sn.mechs[0].aim_pitch * 0.4 + 0.42).clamp(0.2, 0.8), 140.0) } else { ((-sn.mechs[0].aim_pitch + 0.25).clamp(-0.2, 1.35), 50.0) };
                                View::Free { yaw: sn.mechs[0].aim_yaw, pitch, dist, focus: Some(focus) }
                            }
                            Some(pixbots_sim::RtsPilot::Mech(idx)) => {
                                let focus = sn.mechs.get(idx).map(|b| b.pos).unwrap_or(sn.mechs[0].pos);
                                View::Free { yaw: sn.mechs[0].aim_yaw, pitch: (-sn.mechs[0].aim_pitch + 0.25).clamp(-0.2, 1.35), dist: 45.0, focus: Some(focus) }
                            }
                            None => {
                                g.scene.set_rts_selected(&self.rts_selected);
                                View::Strategic { pan: self.rts_pan, zoom: self.rts_zoom }
                            }
                        }
                    } else if self.freecam {
                        View::Free { yaw: self.cam_yaw, pitch: self.cam_pitch, dist: self.cam_dist, focus: if self.args.look_enemy { sn.mechs.get(1).map(|m| m.pos) } else { None } }
                    } else {
                        View::Drive { cam: self.cam, zoom: self.drive_zoom.now }
                    };
                    if self.args.shot.is_some() {
                        if self.shot_fbo.is_none() || self.shot_fbo_size != g.size {
                            // Offscreen target so screenshots do not depend on the window being visible or uncovered.
                            unsafe {
                                let (w, h) = (g.size.0 as i32, g.size.1 as i32);
                                let tex = g.gl.create_texture().ok();
                                g.gl.bind_texture(glow::TEXTURE_2D, tex);
                                g.gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, w, h, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(None));
                                g.gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::NEAREST as i32);
                                let depth = g.gl.create_renderbuffer().ok();
                                g.gl.bind_renderbuffer(glow::RENDERBUFFER, depth);
                                g.gl.renderbuffer_storage(glow::RENDERBUFFER, glow::DEPTH_COMPONENT24, w, h);
                                let fbo = g.gl.create_framebuffer().ok();
                                g.gl.bind_framebuffer(glow::FRAMEBUFFER, fbo);
                                g.gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, tex, 0);
                                g.gl.framebuffer_renderbuffer(glow::FRAMEBUFFER, glow::DEPTH_ATTACHMENT, glow::RENDERBUFFER, depth);
                                self.shot_fbo = fbo;
                                self.shot_fbo_size = g.size;
                            }
                        }
                        unsafe { g.gl.bind_framebuffer(glow::FRAMEBUFFER, self.shot_fbo) };
                    }
                    // in the carrier game your own bot only marks where the camera is (on the carrier, or inside what you pilot): never drawn
                    let carrier_view = self.args.carrier_mode || self.lan.as_ref().is_some_and(|l| l.playing() && l.settings.as_ref().is_some_and(|s| s.game_type == pixbots_net::msg::GameType::Carrier));
                    let mut bots: Vec<BotDraw> = sn.mechs.iter().enumerate().filter(|(i, _)| !(*i == 0 && (self.args.lineup.is_some() || carrier_view))).filter_map(|(i, m)| self.views.get(i).and_then(|v| v.gpu.as_ref().map(|gpu| BotDraw { gpu, pos: m.pos, torso_yaw: m.torso_yaw, leg_yaw: m.leg_yaw, dead: m.dead, drop: m.drop, is_player: i == 0, roll: if i == 0 && !self.flat2d { self.garage_u } else { 0.0 }, roll_pick: if i == 0 && !self.flat2d { self.roll_pick } else { None }, gait: (m.gait_phase, m.gait_amp), toppled: m.toppled, scale: m.s(), flash: self.juice.flash_of(i), ghost: if i != 0 && hidden_by_cloak(m, sn.mechs.first()) { 1.0 } else if m.stealth > 0.0 && !m.dead { 0.6 } else { 0.0 }, recoil: self.juice.weight.get(i).map_or(0.0, |w| w.recoil), lean: self.juice.weight.get(i).map_or((0.0, 0.0), |w| w.lean) }))).collect();
                    // the Decoy Projector's holograms: the player's bot, ghostly, walking opposite
                    if let (Some(me), Some(gpu)) = (sn.mechs.first(), self.views.first().and_then(|v| v.gpu.as_ref())) {
                        for &(at, dyaw) in &sn.decoys {
                            bots.push(BotDraw { gpu, pos: at, torso_yaw: dyaw, leg_yaw: dyaw, dead: false, drop: 0.0, is_player: false, roll: 0.0, roll_pick: None, gait: (sn.tick as f32 * 0.2, 0.9), toppled: false, scale: me.s(), flash: 0.0, ghost: 0.5, recoil: 0.0, lean: (0.0, 0.0) });
                        }
                    }
                    g.scene.set_carrier_bar(carrier_bar);
                    g.scene.set_carrier_setup(if self.carrier_setup_open && self.carrier_editing_slot.is_none() && self.menu.is_none() {
                        Some(self.carrier_setup_view())
                    } else {
                        None
                    });
                    g.scene.draw(&g.gl, g.size, sn, &bots, view, self.hud_on && !self.newgame_open() && self.photo.is_none(), self.zoom, self.optics.magnification(), self.hud_theme, self.cruise, &self.effects, if self.cursor_mode && !self.freecam && !self.in_garage() { Some([g.size.0 as f32 * 0.5 + self.cursor[0], g.size.1 as f32 * 0.5 + self.cursor[1]]) } else { None });
                    (sn.mechs[0].pos[0], sn.mechs[0].pos[2])
                }
                None => (0.0, 0.0),
            };
            if let Some(path) = self.args.shot.clone() {
                // Wait until the scene has really been drawn into the offscreen buffer (the first frames can precede the first sim snapshot).
                // Burst mode: capture `burst` frames spread across `span` consecutive frames, as PPM files PATH_0.. (then exit).
                if self.scenario.is_some() || self.scenario_finished {
                    if let (Some((file, append)), Some(fbo)) = (self.scenario_shot.take(), self.shot_fbo) {
                        let _ = std::fs::write(&file, shots::read_ppm(&g.gl, Some(fbo), g.size));
                        self.stamp_shot(&file, &format!("{}.txt", path.trim_end_matches(".ppm")), append);
                    }
                    if self.scenario_finished && self.scenario_shot.is_none() {
                        println!("[scenario] done");
                        self.done = true;
                        el.exit();
                        return;
                    }
                }
                let ready = self.scenario.is_none() && !self.scenario_finished && self.shot_fbo.is_some() && self.shot_ready();
                let burst_active = self.args.burst > 0 && ready;
                if burst_active {
                    let step = (self.args.span / self.args.burst.max(1)).max(1);
                    let due = match self.args.burst_every {
                        Some(_) => self.sim_seconds() >= *self.burst_next.get_or_insert(self.sim_seconds()),
                        None => self.burst_frame % step == 0,
                    };
                    if due && self.burst_done < self.args.burst {
                        let (w, h) = (g.size.0 as usize, g.size.1 as usize);
                        let mut px = vec![0u8; w * h * 4];
                        unsafe {
                            g.gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
                            g.gl.bind_framebuffer(glow::READ_FRAMEBUFFER, self.shot_fbo);
                            g.gl.read_buffer(glow::COLOR_ATTACHMENT0);
                            g.gl.read_pixels(0, 0, w as i32, h as i32, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut px)));
                        }
                        let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
                        for y in (0..h).rev() {
                            for x in 0..w {
                                let i = (y * w + x) * 4;
                                out.extend_from_slice(&px[i..i + 3]);
                            }
                        }
                        if std::env::var_os("PB_DEBUG_FX").is_some() {
                            println!("[fx] frame {}: flashes {:?}", self.burst_done, self.effects.flashes.iter().map(|f| (f.pos, f.size)).collect::<Vec<_>>());
                            if let Some(sn) = &self.last_snap {
                                println!("[fx]   shots {:?}", sn.shots.iter().map(|s| (s.pos, s.vel)).take(6).collect::<Vec<_>>());
                            }
                        }
                        let base = path.trim_end_matches(".ppm");
                        let file = format!("{base}_{}.ppm", self.burst_done);
                        let _ = std::fs::write(&file, out);
                        self.stamp_shot(&file, &format!("{base}.txt"), self.burst_done > 0);
                        if let Some(e) = self.args.burst_every {
                            self.burst_next = Some(self.sim_seconds() + e.max(0.0));
                        }
                        self.burst_done += 1;
                    }
                    self.burst_frame += 1;
                    if self.burst_done >= self.args.burst {
                        self.done = true;
                        el.exit();
                        return;
                    }
                } else if self.args.burst == 0 && ready {
                    // Save the back buffer as a binary PPM (convert with ImageMagick), then exit. Used for visual checks.
                    let (w, h) = (g.size.0 as usize, g.size.1 as usize);
                    let mut px = vec![0u8; w * h * 4];
                    unsafe {
                        g.gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
                        g.gl.bind_framebuffer(glow::READ_FRAMEBUFFER, self.shot_fbo);
                        g.gl.read_buffer(glow::COLOR_ATTACHMENT0);
                        g.gl.finish();
                    }
                    unsafe { g.gl.read_pixels(0, 0, w as i32, h as i32, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut px))) };
                    println!("[shot] fbo_status=0x{:x} fbo_size={:?} win={:?}", unsafe { g.gl.check_framebuffer_status(glow::READ_FRAMEBUFFER) }, self.shot_fbo_size, g.size);
                    println!("[shot] {}x{} sum={} err={}", w, h, px.iter().map(|b| *b as u64).sum::<u64>(), unsafe { g.gl.get_error() });
                    let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
                    for y in (0..h).rev() {
                        for x in 0..w {
                            let i = (y * w + x) * 4;
                            out.extend_from_slice(&px[i..i + 3]);
                        }
                    }
                    let _ = std::fs::write(&path, out);
                    self.stamp_shot(&path, &format!("{}.txt", path.trim_end_matches(".ppm")), false);
                    self.done = true;
                    el.exit();
                    return;
                }
            }
            unsafe { g.gl.bind_framebuffer(glow::FRAMEBUFFER, None) };
            if self.photo.as_ref().is_some_and(|p| p.want) {
                let fbo = if self.args.shot.is_some() { self.shot_fbo } else { None };
                let rgba = shots::read_rgba(&g.gl, fbo, g.size);
                let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
                let note = match photo::photo_dir().ok_or_else(|| "NO HOME FOLDER".to_string()).and_then(|d| photo::encode_png(g.size.0, g.size.1, &rgba).and_then(|png| photo::save(&d, unix, &png))) {
                    Ok(path) => {
                        println!("[photo] saved {}", path.display());
                        format!("SAVED {}", path.file_name().map_or(String::new(), |n| n.to_string_lossy().to_uppercase()))
                    }
                    Err(e) => {
                        eprintln!("[photo] could not save: {e}");
                        format!("COULD NOT SAVE: {}", e.to_uppercase())
                    }
                };
                if let Some(p) = self.photo.as_mut() {
                    p.want = false;
                    p.note = Some((note, 0.0));
                }
            }
            if let Some(surface) = &g.surface {
                let _ = surface.swap_buffers(&g.ctx);
            }
            if self.show_stats && self.last_title.elapsed() > Duration::from_millis(500) {
                let ms = self.stats.frame_ms.last().copied().unwrap_or(0.0);
                let (px, pz) = (x, z);
                let fps = 1000.0 / ms.max(0.001);
                let msg = match self.last_snap.as_ref().map(|s| s.game).filter(|_| self.game_enabled) {
                    Some(gv) => match gv.phase {
                        pixbots_sim::Phase::Ready => format!("GARAGE - press Enter to start wave 1 (Tab views, mouse orbits)"),
                        pixbots_sim::Phase::Fighting => format!("WAVE {} | enemies {} | score {}", gv.wave, gv.enemies_left, gv.score),
                        pixbots_sim::Phase::Cleared => format!("WAVE {} CLEARED | score {} | Enter: wave {}", gv.wave, gv.score, gv.wave + 1),
                        pixbots_sim::Phase::GameOver => format!("CORE DESTROYED on wave {} | score {} | Enter: restart", gv.wave, gv.score),
                    },
                    None => String::new(),
                };
                if let Some(win) = &g.window {
                    win.set_title(&format!("Pixbots-3D | {msg} | {:.0} fps | pos {:.0},{:.0}", fps, px, pz));
                }
                self.last_title = Instant::now();
            }
        }

        if let Some(limit) = self.args.seconds {
            if self.started.elapsed().as_secs_f32() >= limit {
                self.finish(el);
            }
        }
    }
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
                    if event.state == ElementState::Pressed && !event.repeat && code == winit::keyboard::KeyCode::KeyV && self.warroom.is_some() && self.garage_u >= 0.98 && self.in_garage() && self.cutscene.is_none() && !self.warroom_open() {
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
                        && (self.flat_codex || self.flat_parts.is_some() || self.flat_groups || self.flat_weapons.is_some() || self.flat_popup.is_some() || self.flat_drawer.is_some())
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
                        && (self.flat_codex || self.flat_parts.is_some() || self.flat_groups || self.flat_weapons.is_some() || self.flat_popup.is_some() || self.flat_drawer.is_some())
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
                                let mut units: Vec<(pixbots_sim::RtsPilot, &'static str)> = self.world.vehicles().iter()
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
                                let friendly: Vec<usize> = self.world.vehicles().iter().enumerate()
                                    .filter(|(_, v)| v.team == 0 && v.alive)
                                    .map(|(i, _)| i)
                                    .collect();
                                if !friendly.is_empty() {
                                    let cur = self.rts_selected.first().copied();
                                    let next = cur.and_then(|c| friendly.iter().position(|&i| i == c).map(|p| friendly[(p + 1) % friendly.len()])).unwrap_or(friendly[0]);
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
                            if down && !event.repeat && code == winit::keyboard::KeyCode::Enter && !self.carrier_exhibition_active && self.last_snap.as_ref().is_some_and(|s| s.game.match_won.is_some()) {
                                self.relaunch("--carrier-duel", el);
                                return;
                            }
                            match code {
                                winit::keyboard::KeyCode::ArrowUp => { self.rts_pan_keys[0] = down; return; }
                                winit::keyboard::KeyCode::ArrowDown => { self.rts_pan_keys[1] = down; return; }
                                winit::keyboard::KeyCode::ArrowLeft => { self.rts_pan_keys[2] = down; return; }
                                winit::keyboard::KeyCode::ArrowRight => { self.rts_pan_keys[3] = down; return; }
                                _ => {}
                            }
                        }
                    }
                    if event.state == ElementState::Pressed && !event.repeat && code == winit::keyboard::KeyCode::KeyI && self.story_training && self.lesson.is_some() && !self.in_garage() {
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
                                            let next_ch1 = self.lesson.as_ref()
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
                                    Action::DebugUp if self.debug_open => self.debug_sel.0 = (self.debug_sel.0 + pixbots_sim::loot::TILE_TYPES.len() - 1) % pixbots_sim::loot::TILE_TYPES.len(),
                                    Action::DebugDown if self.debug_open => self.debug_sel.0 = (self.debug_sel.0 + 1) % pixbots_sim::loot::TILE_TYPES.len(),
                                    Action::DebugLeft if self.debug_open => self.debug_sel.1 = self.debug_sel.1.saturating_sub(1),
                                    Action::DebugRight if self.debug_open => self.debug_sel.1 = (self.debug_sel.1 + 1).min(4),
                                    Action::DebugGrantTile if self.debug_open => {
                                        let t = pixbots_sim::loot::TILE_TYPES[self.debug_sel.0];
                                        self.debug_grants.push(pixbots_sim::LootDrop::Tile(pixbots_sim::LootTile::new(t, self.debug_sel.1)));
                                    }
                                    Action::DebugMakerPrev | Action::DebugMakerNext | Action::DebugSlotPrev | Action::DebugSlotNext if self.debug_open => {
                                        let forward = matches!(action, Action::DebugMakerNext | Action::DebugSlotNext);
                                        let (cur, n) = if matches!(action, Action::DebugMakerPrev | Action::DebugMakerNext) { (&mut self.debug_part.0, pixbots_build::partgen::MAKER_NAMES.len()) } else { (&mut self.debug_part.1, DEBUG_SLOTS.len()) };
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
                                        println!("[aim] {}", if self.cursor_mode { "joystick cursor: the torso turns for as long as the cursor is off centre" } else { "aim point: the mouse moves a world-locked aim, the torso catches up" });
                                    }
                                    Action::ThrottleMode => {
                                        self.cruise = !self.cruise;
                                        println!("[throttle] {}", if self.cruise { "engine power: W/S set the speed, X = all stop" } else { "direct: hold W/S" });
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
                                        println!("[torso] {} (A/D {} , Q/E {})", if self.torso_lock { "locked" } else { "free" }, if self.torso_lock { "turn" } else { "strafe" }, if self.torso_lock { "strafe" } else { "turn legs" });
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
                        self.carrier_hover_slot = rects.iter().position(|r| ux >= r.card[0] && ux <= r.card[0] + r.card[2] && uy >= r.card[1] && uy <= r.card[1] + r.card[3]);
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
            WindowEvent::MouseInput { state: ElementState::Pressed, button, .. } if self.in_ui_menu() => {
                match button {
                    winit::event::MouseButton::Left => {
                        if let Some((w, h)) = self.gl.as_ref().map(|g| (g.size.0 as f32, g.size.1 as f32)) {
                            let s = hud::ui_scale(h);
                            let mv = self.menu.as_ref().map(|m| m.view(&self.bindings, self.sens)).or_else(|| self.newgame.as_ref().and_then(|n| n.view()));
                            if let Some((row, xf)) = mv.and_then(|v| hud::Hud::menu_hit(w / s, h / s, &v, [self.mouse_px[0] / s, self.mouse_px[1] / s])) {
                                if self.menu.is_some() {
                                    let outcome = self.menu.as_mut().map(|m| m.click(row, xf, &mut self.bindings, &mut self.sens)).unwrap_or(menu::Outcome::Nothing);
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
                            let outcome = self.menu.as_mut().map(|m| m.key(winit::keyboard::KeyCode::Escape, &mut self.bindings, &mut self.sens)).unwrap_or(menu::Outcome::Nothing);
                            self.handle_menu_outcome(outcome, el);
                        } else if self.newgame_open() {
                            let outcome = self.newgame.as_mut().map(|n| n.back()).unwrap_or(newgame::Outcome::Nothing);
                            self.newgame_outcome(el, outcome);
                        }
                    }
                    _ => {}
                }
            }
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
            WindowEvent::MouseInput { state: ElementState::Pressed, button, .. } if self.want_capture && !self.captured && !self.needs_free_cursor() && self.args.shot.is_none() => {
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
        Some((name, cat, rarity)) => (name.to_uppercase(), format!("{slot}  HEX {},{}  {}  {}", info.hex.0, info.hex.1, CATEGORY[(*cat as usize).min(6)], RARITY[(*rarity as usize).min(4)])),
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
    F.get_or_init(|| pixbots_build::modfs::list("config/characters").into_iter().filter(|d| d.join("figure.json").exists()).filter_map(|d| d.file_name().map(|n| n.to_string_lossy().to_string())).collect())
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
                renderer::CutsceneActor { pos: a.pos, flipped: a.flipped, shake: a.shake, motion: a.motion, idle: sheets.iter().find(|(id, _)| *id == a.id).map_or_else(Default::default, |(_, s)| s.idle), speaking: a.speaking, colour: def.map_or([0.3, 0.55, 0.83], |d| d.colour), scale: def.map_or(5.0, |d| d.scale), rep, person, custom }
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
    let code_text = if pixbots_build::share::looks_like_code(name) { Some(name.to_string()) } else if name.ends_with(".txt") { std::fs::read_to_string(name).ok().filter(|t| pixbots_build::share::looks_like_code(t)) } else { None };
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
    let candidates = if name.contains('/') { vec![name.to_string()] } else { vec![format!("{mine}/{name}.json"), pixbots_build::modfs::resolve(&format!("config/builds/{name}.json")).to_string_lossy().to_string(), format!("{root}/loadouts/{name}.json"), format!("{root}/saves/{name}.json")] };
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

/// The paint shop's saved state (`<data>/paint.txt`, `paint::Shop::encode`): money, owned pots, the scheme worn.
/// The key table saved last time (`<data>/keys.txt`: `Action=Key` lines and a `sens=` line), over the defaults.
fn load_keys() -> Bindings {
    let mut b = Bindings::default();
    if let Some(dir) = warroom::data_dir() {
        if let Ok(t) = std::fs::read_to_string(dir.join("keys.txt")) {
            b.apply_text(&t);
        }
    }
    b
}

/// The volumes the player set (`<data>/volumes.txt`: "master music effects", each 0 to 1): full when there is no file.
/// The feel switches (`<data>/feel.txt`: two 0 or 1): on when there is no file.
/// The feel switches (`<data>/feel.txt`, one 0 or 1 each): an older file with fewer switches keeps the new ones on.
fn load_feel() -> [bool; menu::FEEL] {
    let mut out = menu::FEEL_DEFAULTS;
    if let Some(t) = warroom::data_dir().and_then(|d| std::fs::read_to_string(d.join("feel.txt")).ok()) {
        for (i, v) in t.split_whitespace().take(menu::FEEL).enumerate() {
            out[i] = v == "1";
        }
    }
    out
}

fn save_feel(f: [bool; menu::FEEL]) {
    let Some(dir) = warroom::data_dir() else { return };
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("feel.txt"), f.iter().map(|b| (*b as u8).to_string()).collect::<Vec<_>>().join(" ") + "\n");
}

/// The colour-vision profile and the language (`<data>/prefs.txt`: `vision=1`, `lang=de`). An older install with the colour-blind switch on gets
/// the first profile. `lang` from the command line wins for this run.
fn load_prefs(old_colour_blind: bool, lang: Option<&str>, collect: bool) {
    let dir = warroom::data_dir();
    let text = dir.as_ref().and_then(|d| std::fs::read_to_string(d.join("prefs.txt")).ok()).unwrap_or_default();
    let get = |key: &str| text.lines().find_map(|l| l.strip_prefix(key)).map(|v| v.trim().to_string());
    let vision = get("vision=").and_then(|v| v.parse::<u8>().ok()).unwrap_or(u8::from(old_colour_blind)).min(3);
    hud::VISION.store(vision, std::sync::atomic::Ordering::Relaxed);
    if let Some(code) = lang.map(str::to_string).or_else(|| get("lang=")) {
        if let Err(e) = pixbots_build::lang::set(&code) {
            eprintln!("[lang] {code}: {e}");
        }
    }
    if collect {
        // in the game's folder, where the modtools' language page looks for it
        let file = std::path::PathBuf::from("lang_missing.txt");
        println!("[lang] untranslated text is noted in {}", file.display());
        pixbots_build::lang::collect_into(file);
    }
}

fn save_prefs() {
    let Some(dir) = warroom::data_dir() else { return };
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("prefs.txt"), format!("vision={}\nlang={}\n", hud::vision(), pixbots_build::lang::current()));
}

fn load_volumes() -> [f32; 3] {
    let read = || -> Option<[f32; 3]> {
        let t = std::fs::read_to_string(warroom::data_dir()?.join("volumes.txt")).ok()?;
        let v: Vec<f32> = t.split_whitespace().filter_map(|x| x.parse::<f32>().ok()).collect();
        (v.len() == 3).then(|| [v[0].clamp(0.0, 1.0), v[1].clamp(0.0, 1.0), v[2].clamp(0.0, 1.0)])
    };
    read().unwrap_or([1.0; 3])
}

fn save_volumes(v: [f32; 3]) {
    let Some(dir) = warroom::data_dir() else { return };
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("volumes.txt"), format!("{} {} {}\n", v[0], v[1], v[2]));
}

fn load_sens() -> Option<f32> {
    let dir = warroom::data_dir()?;
    let t = std::fs::read_to_string(dir.join("keys.txt")).ok()?;
    t.lines().find_map(|l| l.strip_prefix("sens=")).and_then(|v| v.trim().parse::<f32>().ok()).filter(|v| OLD_DEFAULT_SENS.iter().all(|o| (*v - o).abs() > 1e-3)).map(|v| v.clamp(menu::SENS_MIN, menu::SENS_MAX))
}

/// The outside cameras' zoom from the last run (`<data>/camera.txt`).
fn load_zoom() -> Option<f32> {
    std::fs::read_to_string(warroom::data_dir()?.join("camera.txt")).ok()?.trim().strip_prefix("zoom=")?.parse().ok()
}

fn save_zoom(zoom: f32) {
    let Some(dir) = warroom::data_dir() else { return };
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("camera.txt"), format!("zoom={zoom:.3}\n"));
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

fn save_keys(b: &Bindings, sens: f32) {
    let Some(dir) = warroom::data_dir() else { return };
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("keys.txt"), format!("{}sens={sens}\n", b.encode()));
}

/// The last first-bot pick (`<data>/newgame.txt`: "maker build"), for QUICK START.
fn load_pick() -> Option<(usize, usize)> {
    let dir = warroom::data_dir()?;
    let t = std::fs::read_to_string(dir.join("newgame.txt")).ok()?;
    let mut w = t.split_whitespace().filter_map(|x| x.parse::<usize>().ok());
    let (m, b) = (w.next()?, w.next()?);
    (m < newgame::MAKERS.len() && b < newgame::BUILDS.len()).then_some((m, b))
}

fn save_pick(maker: usize, build: usize, difficulty: usize) {
    let Some(dir) = warroom::data_dir() else { return };
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("newgame.txt"), format!("{maker} {build} {difficulty}\n"));
}

fn load_show_flow() -> bool {
    warroom::data_dir()
        .and_then(|d| std::fs::read_to_string(d.join("garage_flow.txt")).ok())
        .map_or(true, |t| t.trim() != "0")
}

fn save_show_flow(on: bool) {
    let Some(dir) = warroom::data_dir() else { return };
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("garage_flow.txt"), if on { "1\n" } else { "0\n" });
}

/// A tournament's wall boards: the league and the sponsor, then the sponsor's name between each of its slogans (nobody else's name is up).
fn sponsor_boards(league: &str, sponsor: &str, slogans: &[String]) -> Vec<String> {
    let name = pixbots_build::story::MAKER_BOARDS.iter().find(|m| m.to_lowercase().starts_with(&sponsor.to_lowercase())).map_or(sponsor.to_uppercase(), |m| m.to_string());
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

/// The saved runs for the Load page: (slot name, label), newest first.
fn save_list() -> Vec<(String, String)> {
    warroom::data_dir().map(|d| runsave::list(&d).into_iter().map(|s| (s.name.clone(), s.label())).collect()).unwrap_or_default()
}

/// The difficulty last picked on the new-game screen (the third number in newgame.txt; older files have two).
fn load_pick_difficulty() -> Option<usize> {
    let t = std::fs::read_to_string(warroom::data_dir()?.join("newgame.txt")).ok()?;
    t.split_whitespace().nth(2)?.parse::<usize>().ok().filter(|d| *d < pixbots_sim::Difficulty::ALL.len())
}

fn load_owned() -> std::collections::HashSet<String> {
    let Some(dir) = warroom::data_dir() else { return Default::default() };
    std::fs::read_to_string(dir.join("shop.txt")).map(|t| t.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect()).unwrap_or_default()
}

fn save_owned(owned: &std::collections::HashSet<String>) {
    let Some(dir) = warroom::data_dir() else { return };
    let _ = std::fs::create_dir_all(&dir);
    let mut ids: Vec<&String> = owned.iter().collect();
    ids.sort();
    let _ = std::fs::write(dir.join("shop.txt"), ids.iter().map(|i| format!("{i}\n")).collect::<String>());
}

fn load_paint() -> pixbots_build::paint::Shop {
    let Some(dir) = warroom::data_dir() else { return Default::default() };
    std::fs::read_to_string(dir.join("paint.txt")).map(|t| pixbots_build::paint::Shop::parse(&t)).unwrap_or_default()
}

fn save_paint(shop: &pixbots_build::paint::Shop) {
    let Some(dir) = warroom::data_dir() else { return };
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("paint.txt"), shop.encode());
}

/// The body kits the player picked last time (`<data>/kit.txt`, in `KitSet::encode` form).
fn load_kit() -> pixbots_build::kit::KitSet {
    let Some(dir) = warroom::data_dir() else { return Default::default() };
    std::fs::read_to_string(dir.join("kit.txt")).map(|t| pixbots_build::kit::KitSet::parse(&t)).unwrap_or_default()
}

/// The champion kits the player has won (`<data>/champion_kits.txt`, one per line in `KitSet::encode` form), oldest first.
fn champion_kits_owned() -> Vec<pixbots_build::kit::KitSet> {
    let Some(dir) = warroom::data_dir() else { return Vec::new() };
    let text = std::fs::read_to_string(dir.join("champion_kits.txt")).unwrap_or_default();
    text.lines().filter(|l| !l.trim().is_empty()).map(pixbots_build::kit::KitSet::parse).filter(|k| pixbots_build::kit_tier::league_of(k.tier).is_some()).collect()
}

/// Keep a won champion kit (once each).
fn add_champion_kit(k: &pixbots_build::kit::KitSet) {
    let Some(dir) = warroom::data_dir() else { return };
    if champion_kits_owned().iter().any(|o| o.encode() == k.encode()) {
        return;
    }
    let _ = std::fs::create_dir_all(&dir);
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("champion_kits.txt")) {
        let _ = writeln!(f, "{}", k.encode());
    }
}

/// Remember the picked kits (none removes the file). Failures are ignored: it is only a preference.
fn save_kit(kit: &pixbots_build::kit::KitSet) {
    let Some(dir) = warroom::data_dir() else { return };
    let path = dir.join("kit.txt");
    if kit.is_bare() {
        let _ = std::fs::remove_file(path);
    } else {
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(path, kit.encode());
    }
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
        if self.mythic_enemies { 4 } else { self.difficulty.rarity_bonus() }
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
        println!("[scenario] pictures: {}_NN_LABEL.ppm, what each shows: {}.txt", args.shot.as_deref().unwrap_or("").trim_end_matches(".ppm"), args.shot.as_deref().unwrap_or("").trim_end_matches(".ppm"));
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
            println!("[learn] run {} (seed {}): learned {:>2} waves, mean damage {:.3}, wave 1 {:.2} {:?} | control {:>2} waves, mean damage {:.3}", i + 1, 7 + i, r.waves, r.mean, r.wave1, r.lessons, c.waves, c.mean);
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
        println!("[learn] waves survived, learned minus control: {mean:+.2} +/- {se:.2} (all runs), {lmean:+.2} +/- {lse:.2} (second half, once it has learned)");
        let control = kpi::LearnRun { mean: cm, ..Default::default() };
        let w1: Vec<String> = runs.iter().map(|r| format!("{:.3}", r.wave1)).collect();
        let means: Vec<String> = runs.iter().map(|r| format!("{:.3}", r.mean)).collect();
        println!("LEARN_SUMMARY {{\"build\":\"{name}\",\"runs\":{},\"control_mean\":{:.3},\"wave1_damage\":[{}],\"run_mean\":[{}]}}", runs.len(), control.mean, w1.join(","), means.join(","));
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
    let axis = |v: f32, len: u32| if v <= EDGE { -1.0 } else if v >= len as f32 - 1.0 - EDGE { 1.0 } else { 0.0 };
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
