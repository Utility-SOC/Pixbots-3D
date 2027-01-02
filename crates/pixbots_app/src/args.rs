//! The command line: every switch, its default, and the lesson files that set switches.

use crate::*;

/// Benches and timed runs.
pub(crate) struct BenchArgs {
    pub(crate) seconds: Option<f32>,
    pub(crate) warmup: usize,
    pub(crate) report: Option<String>,
    pub(crate) sim_bench: bool,
    /// With --sim-bench: run the game's own configuration (P1.2).
    pub(crate) game_config: bool,
    /// `--kpi-bench`: the AI flies `--build` through `--kpi-waves` waves and one KPI_SUMMARY line is printed (P2.1).
    pub(crate) kpi_bench: bool,
    /// `--play-session`: no window; play the game one JSON line at a time on stdin and stdout (for coding agents; `playsession.rs`).
    pub(crate) play_session: bool,
    /// `--kpi-learn N`: the learning test (L5): N runs of `--kpi-waves` waves against one learning director; wave 1's damage per run.
    pub(crate) kpi_learn: u32,
    /// `--kpi-counters`: each learned counter forced onto every enemy on its own, against the same autopilot (which counters bite).
    pub(crate) kpi_counters: bool,
    pub(crate) kpi_waves: u32,
    pub(crate) calibrate: bool,
    /// `--bench-wave` with `--sim-bench`: the one-player scenario that runs waves with capture rings (its own perf baseline).
    pub(crate) bench_wave: bool,
    pub(crate) ticks: u32,
    pub(crate) players: usize,
    /// `--validate-mods`: load every mod, print every problem with its file, exit.
    pub(crate) validate_mods: bool,
    pub(crate) lang_collect: bool,
}

impl Default for BenchArgs {
    fn default() -> Self {
        Self {
            seconds: None,
            warmup: 120,
            report: None,
            sim_bench: false,
            game_config: false,
            kpi_bench: false,
            play_session: false,
            kpi_learn: 0,
            kpi_counters: false,
            kpi_waves: 10,
            calibrate: false,
            bench_wave: false,
            ticks: 20_000,
            players: 64,
            validate_mods: false,
            lang_collect: false,
        }
    }
}

/// The window and the picture.
pub(crate) struct GraphicsArgs {
    /// `--size WxH`: the window's size (1280x720 by default; store captures use 1920x1080).
    pub(crate) size: (u32, u32),
    pub(crate) vsync: bool,
    /// `--fixed-fps N`: each frame advances 1/N s of game time (trailer capture).
    pub(crate) fixed_fps: Option<u32>,
    /// `--headless-gl`: render with no window (EGL, no surface) into the screenshot framebuffer; needs `--shot` (`create_gl_headless`).
    pub(crate) headless_gl: bool,
    /// `--shake 0..1`: how much the camera shakes (the report's slider; 1 by default, 0 off). `--no-numbers` hides the damage numbers.
    pub(crate) shake: f32,
    pub(crate) numbers: bool,
    /// `--no-post` draws without post-processing; `--tilt` and `--bloom` set its tilt-shift and bloom strengths.
    pub(crate) post: bool,
    pub(crate) tilt: f32,
    pub(crate) bloom: f32,
    /// Samples a pixel for the scene while SMOOTH EDGES is on.
    pub(crate) samples: i32,
    pub(crate) hud_theme: HudTheme,
    /// Terrain theme and room variants (see scenery.rs): --theme mat|felt|dungeon|gothic|scifi|city|dust, --room none|shop|rails|corner.
    /// `--theme` and `--room` override the stage's look; left alone they come from the stage of the terrain family (`stage.rs`).
    pub(crate) theme: Option<scenery::Theme>,
    pub(crate) room: Option<scenery::Room>,
    /// `--lang CODE` plays in that language; `--lang-collect` notes every text that has no translation.
    pub(crate) lang: Option<String>,
    /// No sound (a screenshot or a benchmark run is always silent).
    pub(crate) mute: bool,
}

impl Default for GraphicsArgs {
    fn default() -> Self {
        Self {
            size: (1280, 720),
            vsync: true,
            fixed_fps: None,
            headless_gl: false,
            shake: 1.0,
            numbers: true,
            post: true,
            tilt: 0.7,
            bloom: 0.35,
            samples: 2,
            hud_theme: HudTheme::Amber,
            theme: None,
            room: None,
            lang: None,
            mute: false,
        }
    }
}

/// Pictures and staged scenes.
pub(crate) struct ShotArgs {
    pub(crate) shot: Option<String>,
    /// Take the screenshot (or start the burst) once this many seconds of game time have run (`--shot-at`); None: about 0.6 s after launch.
    pub(crate) shot_at: Option<f32>,
    pub(crate) burst: u32,
    /// Space burst frames by game seconds instead of frames (`--burst-every`).
    pub(crate) burst_every: Option<f32>,
    pub(crate) span: u32,
    /// A scenario script (`--scenario "STEPS"` or a file): see `scenario.rs`.
    pub(crate) scenario: Option<String>,
    pub(crate) orbit: f32,
    pub(crate) cam: u32,
    /// `--cam-zoom X`: the outside cameras' distance, as a multiple of the standard one (0.45 to 2).
    pub(crate) cam_zoom: Option<f32>,
    pub(crate) zoomed: bool,
    pub(crate) free: Option<[f32; 3]>,
    pub(crate) aim_pitch: f32,
    pub(crate) sens: f32,
    pub(crate) fire: bool,
    pub(crate) jet: bool,
    pub(crate) topple: bool,
    pub(crate) look_enemy: bool,
    /// Debug: draw one character full-length at the player's spot (0 Frank, 1 to 7 the makers' reps in wall-ad order, 8 Major Tom, 9 Tom provoked, `all` for everyone in a row) for screenshots.
    pub(crate) lineup: Option<usize>,
    /// `--fx-demo vortex|lightning|jammer|cloak|smoke`: stage one effect for screenshots.
    pub(crate) fx_demo: Option<u8>,
    /// Play a cutscene file (Pixbots-G scene JSON, plus optional `shot`): --cutscene PATH [--cutscene-at SECONDS to skip ahead, for screenshots].
    pub(crate) cutscene: Option<String>,
    pub(crate) cutscene_at: f32,
    /// Hold the garage roll at this unrolled amount (0 = mech, 1 = flat plates) instead of animating; for screenshots.
    pub(crate) garage_u: Option<f32>,
}

impl Default for ShotArgs {
    fn default() -> Self {
        Self {
            shot: None,
            shot_at: None,
            burst: 0,
            burst_every: None,
            span: 15,
            scenario: None,
            orbit: 0.0,
            cam: 0,
            cam_zoom: None,
            zoomed: false,
            free: None,
            aim_pitch: 0.0,
            sens: DEFAULT_SENS,
            fire: false,
            jet: false,
            topple: false,
            look_enemy: false,
            lineup: None,
            fx_demo: None,
            cutscene: None,
            cutscene_at: 0.0,
            garage_u: None,
        }
    }
}

/// The screen to open on.
pub(crate) struct ScreenArgs {
    pub(crate) start_garage: bool,
    /// `--garage-3d`: start with the plates laid out in the world instead of the flat garage screen (the ` key switches).
    pub(crate) garage_3d: bool,
    /// `--popup Q,R`: open the settings popup of that torso hex on the flat garage screen at start (for screenshots); `--search TEXT` fills the haul search box.
    pub(crate) popup: Option<(i32, i32)>,
    /// `--codex`: open the Synergy Codex on the flat garage screen at start (screenshots).
    pub(crate) codex: bool,
    /// `--manual-page N`: open the Field Manual on page N (0 first; screenshots).
    pub(crate) manual_page: usize,
    /// `--parts`: open the parts browser on the flat garage screen at start (screenshots).
    pub(crate) parts: bool,
    /// `--groups`: open the fire groups panel on the flat garage screen at start (screenshots).
    pub(crate) groups: bool,
    /// `--weapons`: open the weapons screen on the flat garage at start (screenshots).
    pub(crate) weapons: bool,
    /// `--dial N`: with --weapons, open the aim dial on weapon N (screenshots).
    pub(crate) dial: Option<usize>,
    /// `--menu pause|settings|keys`: open the pause menu on that page at start; `keys:20` on its row 20 (screenshots).
    pub(crate) menu: Option<String>,
    pub(crate) search: Option<String>,
    /// The garage editor: place, lift, turn and configure tiles from the haul, with the energy view (garage.rs). On by default (approved 2026-11-21); `--no-editor` turns it off.
    pub(crate) editor: bool,
    /// A garage script (see garage.rs) run once at start, for screenshots and tests. Implies --editor.
    pub(crate) garage_script: Option<String>,
    /// Start the garage cursor at this offset (pixels from the screen centre); for screenshots of the inspector.
    pub(crate) garage_cursor: Option<[f32; 2]>,
    /// Open the War Room on this tab (1-3) at start, for screenshots.
    pub(crate) warroom_tab: Option<usize>,
    pub(crate) paint_shop: bool,
    /// `--share`: print the share code of the loaded build at startup.
    pub(crate) share: bool,
    /// With --frank, play Frank's first-garage scene (config/cutscenes/frank_garage_<voice>.json) before the garage opens.
    pub(crate) intro: bool,
    /// Frank's tips (variants): --frank a|b loads config/frank_lines_<a|b>.json; tips appear as sticky notes. Y asks for one, U stamps the last topic "I know this".
    pub(crate) frank: Option<String>,
    /// A bare launch (no switches) or `--new-game` starts at the title screen: Frank's welcome, then you pick your maker and first bot.
    pub(crate) new_game: bool,
    /// `--new-game-at maker|build`: open the flow on a later screen (screenshots).
    pub(crate) new_game_at: Option<String>,
    /// `--new-game-keys enter,skip,down,enter,enter`: press these keys in the new-game flow at the first frame (`skip` ends Frank's welcome), for checking the flow end to end.
    pub(crate) new_game_keys: Option<String>,
    /// `--puzzle N`: routing puzzle number N (config/puzzles, 1-based) in the garage, with its stock in the haul (P3.3).
    pub(crate) puzzle: Option<usize>,
}

impl Default for ScreenArgs {
    fn default() -> Self {
        Self {
            start_garage: false,
            garage_3d: false,
            popup: None,
            codex: false,
            manual_page: 0,
            parts: false,
            groups: false,
            weapons: false,
            dial: None,
            menu: None,
            search: None,
            editor: true,
            garage_script: None,
            garage_cursor: None,
            warroom_tab: None,
            paint_shop: false,
            share: false,
            intro: false,
            frank: None,
            new_game: false,
            new_game_at: None,
            new_game_keys: None,
            puzzle: None,
        }
    }
}

/// The systems and rules of the run.
pub(crate) struct RuleArgs {
    /// Enemy power follows the player's (P2.3). Off until you have seen the KPI report.
    pub(crate) power_scaling: bool,
    /// Heat (P3.6, docs/HEAT.md): a part whose guns make more heat than it can shed vents and falls silent for two seconds.
    pub(crate) heat: bool,
    /// `--vehicles`: tanks, gunships and fighter-bombers join the waves and bosses call in squadrons (the user, 2026-11-26).
    pub(crate) vehicles: bool,
    /// `--carrier-mode`: play as a Carrier in top-down strategic RTS view, launching and directing helicopters and fighter-bombers.
    pub(crate) carrier_mode: bool,
    pub(crate) carrier_duel: bool,
    /// Enemies take cover behind pieces and peek out (a game system).
    pub(crate) cover: bool,
    /// The per-run draft (`--draft`, a game system): after each wave cleared, keep one of three tiles (draft.rs).
    pub(crate) draft: bool,
    /// Cruel evolution (`--evolve`, a game system): the director breeds squad genomes (where they come from, their range) against you.
    pub(crate) evolve: bool,
    /// `--powerups`: enemies drop power-ups, held until the end of each five-wave block (G uses one, 5 picks the next).
    pub(crate) powerups: bool,
    /// `--masochism N`: the first N opt-in difficulty steps (clamped to what the maker has unlocked; see masochism.rs).
    pub(crate) masochism: u8,
    /// Every enemy component and tile Mythic, with a late wave's routing stock (the Heartwood testbed's opposition).
    pub(crate) mythic_enemies: bool,
    /// A boss every fifth wave (P3.2; the user, 2026-12-15: "five levels"): huge, tough, with support bots from wave 50. On by default (`--no-bosses`).
    pub(crate) bosses: bool,
    /// `--no-zones`: no capture rings (the default game has them from wave 2).
    pub(crate) no_zones: bool,
    /// `--extract-in SECONDS`: shorten the extraction countdown (screenshots).
    pub(crate) extract_in: Option<f32>,
    /// `--vent-in SECONDS`: the ground vents warn after this long (screenshots).
    pub(crate) vent_in: Option<f32>,
    /// `--range`: run the Test Range on the build at start and print the damage per second.
    pub(crate) range: bool,
    /// Difficulty tier (easy|medium|spicy-medium|hard|spicy-hard|why; spicy = enemy tiles one rarity higher) and the cap on enemy hit point growth (1 = off; the default game is unchanged).
    pub(crate) difficulty: pixbots_sim::Difficulty,
    pub(crate) hp_cap: f32,
    /// Packet-driven weapons: every weapon mount fires the shot its energy makes (damage, element), holding fire sends weak shots while a charge meter
    /// fills, a full meter sends a full-damage shot; enemies fight the same way. On by default again, now with the `starter` build (two matched arms, straight shots); `--no-packets` brings back the four hand-made weapons.
    pub(crate) packets: bool,
    /// Debug: start every wave as soon as the garage is ready (for headless runs of many waves).
    pub(crate) auto_waves: bool,
    /// The War Room: waves are planned by the director from what it has learned about you (learned.json), and V opens it in the garage. On by default; `--no-learn` turns it off.
    pub(crate) learn: bool,
    /// Show the vendors' stocked bays on the shop walls (on by default in the shop rooms; `--no-shelves` for the old plain shelving); `--stock` forces levels,
    /// `--stock-wave` looks at another wave.
    pub(crate) shelves: bool,
}

impl Default for RuleArgs {
    fn default() -> Self {
        Self {
            power_scaling: false,
            heat: false,
            vehicles: false,
            carrier_mode: false,
            carrier_duel: false,
            cover: false,
            draft: false,
            evolve: false,
            powerups: false,
            masochism: 0,
            mythic_enemies: false,
            bosses: false,
            no_zones: false,
            extract_in: None,
            vent_in: None,
            range: false,
            difficulty: pixbots_sim::Difficulty::Medium,
            hp_cap: 10_000.0,
            packets: true,
            auto_waves: false,
            learn: true,
            shelves: true,
        }
    }
}

/// The table to play on.
pub(crate) struct TableArgs {
    /// Terrain family (see pixbots_sim::recipes) and nests per table.
    pub(crate) terrain: pixbots_sim::recipes::Family,
    /// `--terrain-file PATH`: play on a hand-made table (`config/terrain/*.json`, the modtool's Terrain tab).
    pub(crate) terrain_file: Option<String>,
    /// `--terrain-budget low|medium|high|ultra|N`: how much terrain a map carries and how big a nest swarm may grow (default 1).
    pub(crate) terrain_budget: pixbots_sim::TerrainBudget,
    /// Let the table change with the waves (`config/tables/stages.json`) in a run that would not otherwise (a screenshot or a timed run).
    pub(crate) stage_plan: bool,
    pub(crate) nests: usize,
    pub(crate) tables: (u32, u32),
    /// Use the L-shaped map (two tables side by side and one turned onto the end) instead of a grid.
    pub(crate) map_l: bool,
    /// `--tournament`: play the stage in its specialist tournament room (farm, crypt, skyline) instead of the shop.
    pub(crate) tournament_look: bool,
}

impl Default for TableArgs {
    fn default() -> Self {
        Self {
            terrain: pixbots_sim::recipes::Family::Mat,
            terrain_file: None,
            terrain_budget: pixbots_sim::TerrainBudget::default(),
            stage_plan: false,
            nests: 0,
            tables: (1, 1),
            map_l: false,
            tournament_look: false,
        }
    }
}

/// The enemies.
pub(crate) struct FoeArgs {
    /// Enemies in every wave (demo default 1); 0 restores the growing waves.
    pub(crate) count: usize,
    /// `--enemies N` was given (otherwise a normal run uses the game's wave sizes).
    pub(crate) count_set: bool,
    /// `--enemy-wave N`: build the enemy roster as it is in wave N (packet mode), to look at late enemies without playing there.
    pub(crate) enemy_wave: u32,
    pub(crate) enemy_kit: Option<String>,
    /// `--start-wave N`: begin at wave N (screenshots and testing).
    pub(crate) start_wave: u32,
    pub(crate) wave: bool,
}

impl Default for FoeArgs {
    fn default() -> Self {
        Self { count: 1, count_set: false, enemy_wave: 1, enemy_kit: None, start_wave: 1, wave: false }
    }
}

/// The story.
#[derive(Default)]
pub(crate) struct StoryArgs {
    /// The arc-one story: beats queue as waves clear and play when you leave the garage. --story-at N shows the world as it is at wave N.
    pub(crate) on: bool,
    /// `--no-story`: play without the story beats (they are on by default in a normal run).
    pub(crate) off: bool,
    pub(crate) at: u32,
    /// Play one story beat's cinematic at start (for review shots): --story-beat WAVE.
    pub(crate) beat: u32,
    /// Game features the story may teach (`--story-features all|paint_shop,black_market,...`); a scene that needs one that is not on shows its note instead.
    pub(crate) features: Option<String>,
}

/// Major Tom.
#[derive(Default)]
pub(crate) struct CatArgs {
    /// Major Tom's table visits: on with --story or --cat; --cat-now has him land at the first wave (for a look).
    pub(crate) on: bool,
    pub(crate) now: bool,
    /// Debug: Major Tom arrives already hostile (implies --cat-now).
    pub(crate) angry: bool,
    pub(crate) skip: f32,
    /// Debug: the cat has just killed enemy 1 and has been playing with it for this many seconds (for screenshots).
    pub(crate) play: Option<f32>,
}

/// The player's bot and what it owns.
pub(crate) struct BotArgs {
    pub(crate) build: Option<String>,
    /// `--graft CODE` (repeatable): part codes (PXP1-...) swapped into the loaded build, each into its own slot.
    pub(crate) graft: Vec<String>,
    /// A maker's decorative body kit on your bot / on every enemy: aegis, farsight, velocity, keeneye, prime, shadow, gridwork, heartwood (smooth shells, no effect on play).
    pub(crate) kit: Option<String>,
    /// `--drones quad,recon,chinook` (or `all`): companion drones fly with the player (off by default).
    pub(crate) drones: Option<String>,
    /// `--paint main,limbs,trim` (pot ids) wears a scheme free; `--money N` sets the wallet; `--paint-shop` opens the shop before wave 20.
    pub(crate) paint: Option<String>,
    pub(crate) money: Option<u32>,
    pub(crate) stock: Option<String>,
    pub(crate) stock_wave: Option<u32>,
    /// The player's Voxelbots shape and look (see pixbots_build::shapes): --shape standard|knight|grunt|hulk|titan|skirmisher|brawler|nova, --look plain|pins|clay.
    pub(crate) shape: String,
    pub(crate) look: pixbots_build::Look,
    pub(crate) optics: pixbots3d_core::OpticsTier,
    pub(crate) loot_demo: bool,
}

impl Default for BotArgs {
    fn default() -> Self {
        Self {
            build: None,
            graft: Vec::new(),
            kit: None,
            drones: None,
            paint: None,
            money: None,
            stock: None,
            stock_wave: None,
            shape: "standard".to_string(),
            look: pixbots_build::Look::Plain,
            optics: pixbots3d_core::OpticsTier::default(),
            loot_demo: false,
        }
    }
}

/// Which run or lesson to play.
#[derive(Default)]
pub(crate) struct RunArgs {
    /// `--seed N` plays the table of that seed; `--daily` plays today's (the date picks the seed).
    pub(crate) seed: Option<u64>,
    pub(crate) daily: bool,
    /// Pick up a saved run (`--continue`: the newest; `--load NAME`: that one; what LOAD starts): see `runsave.rs`.
    pub(crate) continue_run: bool,
    pub(crate) load_slot: Option<String>,
    /// `--championship N`: start at wave 25 x N, clear it at once and open tournament N (screenshots and testing).
    pub(crate) championship: Option<u32>,
    /// `--championship-auto`: press Enter on the board by itself (testing the whole flow unattended).
    pub(crate) championship_auto: bool,
    /// `--garage-between-waves`: the old flow, back to the garage after every wave (continuous waves are the default).
    pub(crate) garage_between: bool,
    /// `--lesson ID`: play that Training lesson (training.rs); its switches are spliced in after it.
    pub(crate) lesson: Option<String>,
    /// `--training`: open the title at the Training list.
    pub(crate) training: bool,
    /// `--mode SLUG`: play a game mode against CPU bots.
    pub(crate) mode: Option<String>,
}

/// LAN play.
#[derive(Default)]
pub(crate) struct LanArgs {
    /// `--connect HOST[:PORT]` or `--connect lan`: play a LAN match (lan.rs).
    pub(crate) connect: Option<String>,
    /// `--player-name NAME`: the name other players see.
    pub(crate) player_name: Option<String>,
    /// `--host`: run a LAN server inside the game and join it (the server options of `--server` apply).
    pub(crate) host: bool,
}

pub(crate) struct Args {
    /// Pictures and staged scenes.
    pub(crate) shots: ShotArgs,
    /// Benches and timed runs.
    pub(crate) bench: BenchArgs,
    /// The window and the picture.
    pub(crate) gfx: GraphicsArgs,
    /// The screen to open on.
    pub(crate) screens: ScreenArgs,
    /// The table to play on.
    pub(crate) table: TableArgs,
    /// The systems and rules of the run.
    pub(crate) rules: RuleArgs,
    /// The player's bot and what it owns.
    pub(crate) bot: BotArgs,
    /// The story.
    pub(crate) tale: StoryArgs,
    /// The enemies.
    pub(crate) foes: FoeArgs,
    /// Which run or lesson to play.
    pub(crate) run: RunArgs,
    /// Major Tom.
    pub(crate) cat: CatArgs,
    /// LAN play.
    pub(crate) lan: LanArgs,
}

/// Where a lesson's counts started (the first frame of the lesson).
pub(crate) struct LessonBase {
    pub(crate) kills: u32,
    pub(crate) fire: (u8, pixbots_sim::weapons::FireMode),
    pub(crate) edits: usize,
    pub(crate) last: [f32; 3],
    pub(crate) build: Option<pixbots_build::model::Build>,
}

/// Splice a lesson's own switches in after `--lesson ID` (and keep the story out of it).
pub(crate) fn with_lesson_args(argv: Vec<String>) -> Vec<String> {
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

pub(crate) fn parse_args() -> Args {
    let mut a = Args {
        shots: ShotArgs::default(),
        bench: BenchArgs::default(),
        gfx: GraphicsArgs::default(),
        screens: ScreenArgs::default(),
        table: TableArgs::default(),
        rules: RuleArgs::default(),
        bot: BotArgs::default(),
        tale: StoryArgs::default(),
        foes: FoeArgs::default(),
        run: RunArgs::default(),
        cat: CatArgs::default(),
        lan: LanArgs::default(),
    };
    a.screens.new_game = std::env::args().count() == 1; // a bare launch is a player's: start at the title
    let mut retail = false;
    // the game systems a player gets by default (the user, 2026-11-27: "turn all features on, by default"); `--no-NAME` turns one off, `--classic` all
    let mut systems_off: Vec<String> = Vec::new();
    let bare = a.screens.new_game;
    let mut it = with_lesson_args(std::env::args().skip(1).collect()).into_iter();
    while let Some(s) = it.next() {
        match s.as_str() {
            "--seconds" => a.bench.seconds = it.next().and_then(|v| v.parse().ok()),
            "--no-vsync" => a.gfx.vsync = false,
            "--warmup" => a.bench.warmup = it.next().and_then(|v| v.parse().ok()).unwrap_or(120),
            "--report" => a.bench.report = it.next(),
            "--sim-bench" => a.bench.sim_bench = true,
            "--game-config" => a.bench.game_config = true,
            "--puzzle" => a.screens.puzzle = it.next().and_then(|v| v.parse().ok()),
            "--terrain-file" => a.table.terrain_file = it.next(),
            "--validate-mods" => a.bench.validate_mods = true,
            "--bosses" => a.rules.bosses = true,
            "--soft-damage" => pixbots_build::shots::SOFT_DAMAGE_K.store(800, std::sync::atomic::Ordering::Relaxed), // P2.2 option B (off until you have seen the KPI report)
            "--kpi-bench" => a.bench.kpi_bench = true,
            "--play-session" => a.bench.play_session = true,
            "--headless-gl" => a.gfx.headless_gl = true,
            "--kpi-plain" => kpi::SMART_AI.store(false, std::sync::atomic::Ordering::Relaxed),
            "--kpi-counters" => a.bench.kpi_counters = true,
            "--ui-scale" => {
                if let Some(x) = it.next().and_then(|v| v.parse::<f32>().ok()).filter(|x| x.is_finite()) {
                    hud::UI_SCALE_USER.store(x.clamp(0.5, 2.5).to_bits(), std::sync::atomic::Ordering::Relaxed);
                }
            }
            "--fixed-fps" => a.gfx.fixed_fps = it.next().and_then(|v| v.parse::<u32>().ok()).filter(|f| (1..=240).contains(f)),
            "--size" => {
                if let Some((w, h)) = it.next().and_then(|v| v.split_once('x').and_then(|(w, h)| Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?)))) {
                    a.gfx.size = (w.clamp(320, 7680), h.clamp(240, 4320));
                }
            }
            "--kpi-style" => {
                let v = it.next().unwrap_or_default();
                match kpi::STYLES.iter().position(|s| *s == v) {
                    Some(k) => kpi::STYLE.store(k as u8, std::sync::atomic::Ordering::Relaxed),
                    None => eprintln!("unknown --kpi-style {v:?}; use {}", kpi::STYLES.join(", ")),
                }
            }
            "--kpi-learn" => a.bench.kpi_learn = it.next().and_then(|v| v.parse().ok()).unwrap_or(5),
            "--power-scaling" => a.rules.power_scaling = true,
            "--heat" => a.rules.heat = true,
            "--vehicles" => a.rules.vehicles = true,
            "--carrier-mode" | "--carrier" => {
                a.rules.carrier_mode = true;
                a.rules.vehicles = true;
            }
            "--carrier-duel" => {
                a.rules.carrier_mode = true;
                a.rules.carrier_duel = true;
                a.rules.vehicles = true;
            }
            "--cover" => a.rules.cover = true,
            "--draft" => a.rules.draft = true,
            "--fullscreen" => {} // read when the window opens
            "--lesson" => a.run.lesson = it.next(),
            "--connect" => a.lan.connect = it.next(),
            "--player-name" => a.lan.player_name = it.next(),
            "--host" => a.lan.host = true,
            "--mode" => a.run.mode = it.next(),
            "--training" => {
                a.run.training = true;
                a.screens.new_game = true;
            }
            "--evolve" => a.rules.evolve = true,
            "--lang" => a.gfx.lang = it.next(),
            "--lang-collect" => a.bench.lang_collect = true,
            "--shake" => a.gfx.shake = it.next().and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0).clamp(0.0, 1.0),
            "--no-numbers" => a.gfx.numbers = false,
            "--no-post" => a.gfx.post = false,
            "--tilt" => a.gfx.tilt = it.next().and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.7).clamp(0.0, 1.0),
            "--samples" => a.gfx.samples = it.next().and_then(|v| v.parse::<i32>().ok()).unwrap_or(2).clamp(1, 8),
            "--bloom" => a.gfx.bloom = it.next().and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.35).clamp(0.0, 2.0),
            "--powerups" => a.rules.powerups = true,
            "--masochism" => a.rules.masochism = it.next().and_then(|v| v.parse().ok()).unwrap_or(1).min(masochism::MAX_LEVEL),
            "--mythic-enemies" => a.rules.mythic_enemies = true,
            "--kpi-waves" => a.bench.kpi_waves = it.next().and_then(|v| v.parse().ok()).unwrap_or(10),
            "--calibrate" => a.bench.calibrate = true,
            "--build" => a.bot.build = it.next(),
            "--share" => a.screens.share = true,
            "--garage-3d" => a.screens.garage_3d = true,
            "--no-zones" => a.rules.no_zones = true,
            "--vent-in" => a.rules.vent_in = it.next().and_then(|v| v.parse().ok()),
            "--codex" => a.screens.codex = true,
            "--manual-page" => {
                a.screens.codex = true;
                a.screens.manual_page = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);
            }
            "--parts" => a.screens.parts = true,
            "--groups" => a.screens.groups = true,
            "--weapons" => a.screens.weapons = true,
            "--championship-auto" => a.run.championship_auto = true,
            "--championship" => {
                let n = it.next().and_then(|v| v.parse::<u32>().ok()).unwrap_or(1).max(1);
                a.run.championship = Some(n);
                a.foes.start_wave = 25 * n;
                a.foes.wave = true;
            }
            "--no-story" => a.tale.off = true,
            "--retail" => retail = true,
            "--classic" => systems_off.extend(DEFAULT_SYSTEMS.iter().map(|s| s.to_string())),
            no if no.starts_with("--no-") && DEFAULT_SYSTEMS.contains(&&no[5..]) => systems_off.push(no[5..].to_string()),
            "--procedural-enemies" => enemies::PROCEDURAL.store(1, std::sync::atomic::Ordering::Relaxed), // the roster's designs from the generator, not config/enemies
            "--garage-between-waves" => a.run.garage_between = true,
            "--dial" => a.screens.dial = it.next().and_then(|v| v.parse().ok()),
            "--seed" => a.run.seed = it.next().and_then(|v| v.parse().ok()),
            "--daily" => a.run.daily = true,
            "--menu" => a.screens.menu = it.next(),
            "--range" => a.rules.range = true,
            "--extract-in" => a.rules.extract_in = it.next().and_then(|v| v.parse().ok()),
            "--bench-wave" => a.bench.bench_wave = true,
            "--start-wave" => a.foes.start_wave = it.next().and_then(|v| v.parse().ok()).unwrap_or(1),
            "--popup" => a.screens.popup = it.next().and_then(|v| v.split_once(',').and_then(|(q, r)| Some((q.parse().ok()?, r.parse().ok()?)))),
            "--search" => a.screens.search = it.next(),
            "--graft" => a.bot.graft.extend(it.next()),
            "--terrain-budget" => a.table.terrain_budget = it.next().and_then(|v| pixbots_sim::TerrainBudget::parse(&v)).unwrap_or_default(),
            "--garage" => a.screens.start_garage = true,
            "--editor" => a.screens.editor = true,
            "--no-editor" => a.screens.editor = false,
            "--learn" => a.rules.learn = true,
            "--no-learn" => a.rules.learn = false,
            "--no-packets" => a.rules.packets = false,
            "--auto-waves" => a.rules.auto_waves = true,
            "--packets" => a.rules.packets = true,
            "--mute" => a.gfx.mute = true,
            "--real-save" | "--copy-save" => {} // read by `sandbox` before anything else
            "--continue" => {
                a.run.continue_run = true;
                retail = true; // a loaded run is a player's run
            }
            "--load" => {
                a.run.load_slot = it.next();
                a.run.continue_run = true;
                retail = true;
            }
            "--kit" => a.bot.kit = it.next(),
            "--drones" => a.bot.drones = it.next(),
            "--paint" => a.bot.paint = it.next(),
            "--money" => a.bot.money = it.next().and_then(|v| v.parse().ok()),
            "--paint-shop" => a.screens.paint_shop = true,
            "--enemy-kit" => a.foes.enemy_kit = it.next(),
            "--fx-demo" => {
                a.shots.fx_demo = it.next().and_then(|v| match v.as_str() {
                    "vortex" => Some(1),
                    "lightning" => Some(2),
                    "jammer" => Some(3),
                    "cloak" => Some(4),
                    "smoke" => Some(5),
                    "dome" => Some(6),
                    "vehicles" => Some(7),
                    "lance" => Some(8),
                    "stealth" => Some(9),
                    _ => None,
                })
            }
            "--lineup" => {
                a.shots.lineup = it.next().and_then(|v| {
                    if v == "all" {
                        Some(99)
                    } else if v == "cast" {
                        Some(98)
                    } else if v == "shots" {
                        Some(97)
                    } else if v == "drones" {
                        Some(96)
                    } else if v == "vehicles" {
                        Some(95)
                    } else if v == "fleet" {
                        Some(94)
                    } else if let Some(id) = v.strip_prefix("kid:") {
                        cast::Person::parse(id).and_then(|p| cast::Person::ALL.iter().position(|q| *q == p)).map(|i| 100 + i)
                    } else {
                        v.parse().ok()
                    }
                })
            }
            "--warroom-tab" => {
                a.screens.warroom_tab = it.next().and_then(|v| v.parse::<usize>().ok()).map(|t| t.clamp(1, 3) - 1);
                a.rules.learn = true;
                a.screens.start_garage = true;
            }
            "--garage-script" => {
                a.screens.garage_script = it.next();
                a.screens.editor = true;
                a.screens.start_garage = true;
            }
            "--shot" => a.shots.shot = it.next(),
            "--cam-zoom" => a.shots.cam_zoom = it.next().and_then(|v| v.parse().ok()),
            "--sens" => a.shots.sens = it.next().and_then(|v| v.parse().ok()).unwrap_or(DEFAULT_SENS),
            "--cam" => a.shots.cam = it.next().and_then(|v| v.parse().ok()).unwrap_or(0),
            "--zoomed" => a.shots.zoomed = true,
            "--fire" => a.shots.fire = true,
            "--wave" => a.foes.wave = true,
            "--enemy-wave" => a.foes.enemy_wave = it.next().and_then(|v| v.parse().ok()).unwrap_or(1),
            "--jet" => a.shots.jet = true,
            "--topple" => a.shots.topple = true,
            "--loot-demo" => a.bot.loot_demo = true,
            "--story" => a.tale.on = true,
            "--difficulty" => {
                let v = it.next().unwrap_or_default();
                a.rules.difficulty = pixbots_sim::Difficulty::parse(&v).unwrap_or_else(|| {
                    eprintln!("unknown difficulty {v:?}; use casual, normal, hard or why");
                    std::process::exit(2)
                });
            }
            "--hp-cap" => a.rules.hp_cap = it.next().and_then(|v| v.parse().ok()).unwrap_or(1.0),
            "--cat" => a.cat.on = true,
            "--cat-now" => {
                a.cat.on = true;
                a.cat.now = true;
            }
            "--cat-angry" => {
                a.cat.on = true;
                a.cat.now = true;
                a.cat.angry = true;
            }
            "--cat-play" => {
                a.cat.now = true;
                a.cat.angry = true;
                a.cat.play = Some(it.next().and_then(|v| v.parse().ok()).unwrap_or(0.0));
            }
            "--cat-skip" => a.cat.skip = it.next().and_then(|v| v.parse().ok()).unwrap_or(0.0),
            "--story-features" => a.tale.features = it.next(),
            "--story-beat" => {
                a.tale.on = true;
                a.tale.beat = it.next().and_then(|v| v.parse().ok()).unwrap_or(25);
                a.tale.at = a.tale.beat;
            }
            "--story-at" => {
                a.tale.on = true;
                a.tale.at = it.next().and_then(|v| v.parse().ok()).unwrap_or(1);
            }
            "--terrain" => {
                let v = it.next().unwrap_or_default();
                a.table.terrain = pixbots_sim::recipes::Family::parse(&v).unwrap_or_else(|| {
                    eprintln!("unknown terrain family {v:?}; use one of: mat farmland industrial gothic desert wetland forest cavern hyper city fort canyon wizard megacity crash aftermath");
                    std::process::exit(2)
                });
            }
            "--nests" => a.table.nests = it.next().and_then(|v| v.parse().ok()).unwrap_or(1),
            "--look-enemy" => a.shots.look_enemy = true,
            "--optics" => a.bot.optics = it.next().as_deref().and_then(pixbots3d_core::OpticsTier::parse).unwrap_or_default(),
            "--garage-cursor" => {
                let v: Vec<f32> = it.next().unwrap_or_default().split(',').filter_map(|x| x.parse().ok()).collect();
                if v.len() == 2 {
                    a.screens.garage_cursor = Some([v[0], v[1]]);
                }
            }
            "--frank" => a.screens.frank = it.next(),
            "--intro" => a.screens.intro = true,
            "--cutscene" => a.shots.cutscene = it.next(),
            "--cutscene-at" => a.shots.cutscene_at = it.next().and_then(|v| v.parse().ok()).unwrap_or(0.0),
            "--shape" => a.bot.shape = it.next().unwrap_or_default(),
            "--look" => a.bot.look = it.next().as_deref().and_then(pixbots_build::shapes::parse_look).unwrap_or(pixbots_build::Look::Plain),
            "--garage-u" => a.shots.garage_u = it.next().and_then(|v| v.parse().ok()),
            "--theme" => a.gfx.theme = it.next().as_deref().and_then(scenery::Theme::parse),
            "--shelves" => a.rules.shelves = true,
            "--no-shelves" => a.rules.shelves = false,
            "--stock" => {
                a.rules.shelves = true;
                a.bot.stock = it.next();
            }
            "--stock-wave" => a.bot.stock_wave = it.next().and_then(|v| v.parse().ok()),
            "--tournament" => a.table.tournament_look = true,
            "--stage-plan" => a.table.stage_plan = true,
            "--new-game" => a.screens.new_game = true,
            "--new-game-keys" => {
                a.screens.new_game = true;
                a.screens.new_game_keys = it.next();
            }
            "--new-game-at" => {
                a.screens.new_game = true;
                a.screens.new_game_at = it.next();
            }
            "--room" => a.gfx.room = it.next().as_deref().and_then(scenery::Room::parse),
            "--map" => a.table.map_l = it.next().is_some_and(|m| m.eq_ignore_ascii_case("l")),
            "--enemies" => {
                a.foes.count = it.next().and_then(|x| x.parse().ok()).unwrap_or(1);
                a.foes.count_set = true;
            }
            "--tables" => {
                let v = it.next().unwrap_or_default();
                let mut p = v.split(['x', 'X']);
                a.table.tables = (p.next().and_then(|x| x.parse().ok()).unwrap_or(1), p.next().and_then(|x| x.parse().ok()).unwrap_or(1));
            }
            "--burst" => a.shots.burst = it.next().and_then(|v| v.parse().ok()).unwrap_or(3),
            "--shot-at" => a.shots.shot_at = it.next().and_then(|v| v.parse().ok()),
            "--scenario" => {
                a.shots.scenario = it.next().map(|v| if std::path::Path::new(&v).is_file() { std::fs::read_to_string(&v).unwrap_or_default() } else { v });
                a.foes.wave = true; // a scenario is about the fight: start wave 1 (or --start-wave) by itself
            }
            "--burst-every" => a.shots.burst_every = it.next().and_then(|v| v.parse().ok()),
            "--span" => a.shots.span = it.next().and_then(|v| v.parse().ok()).unwrap_or(15),
            "--free" => {
                let v: Vec<f32> = it.next().unwrap_or_default().split(',').filter_map(|x| x.parse().ok()).collect();
                if v.len() == 3 {
                    a.shots.free = Some([v[0], v[1], v[2]]);
                }
            }
            "--aim-pitch" => a.shots.aim_pitch = it.next().and_then(|v| v.parse().ok()).unwrap_or(0.0),
            "--hud" => a.gfx.hud_theme = it.next().as_deref().and_then(HudTheme::parse).unwrap_or(HudTheme::Amber),
            "--orbit" => a.shots.orbit = it.next().and_then(|v| v.parse().ok()).unwrap_or(0.0),
            "--players" => a.bench.players = it.next().and_then(|v| v.parse().ok()).unwrap_or(64),
            "--ticks" => a.bench.ticks = it.next().and_then(|v| v.parse().ok()).unwrap_or(20_000),
            "--help" | "-h" => {
                println!("pixbots [--seconds N] [--no-vsync] [--warmup N] [--report PATH] | --sim-bench [--players N] [--ticks N] | --calibrate\n       looks: [--theme T] [--room R] [--shape S] [--look L] [--map l] [--tables NxM] [--enemies N]\n       terrain: [--terrain mat|farmland|industrial|gothic|desert|wetland|forest|cavern|hyper|city|fort|canyon|wizard|megacity|crash|aftermath] [--nests N]\n       garage: [--garage] [--editor] [--garage-script \"grant Amplifier 2; select Amplifier 2; place torso 1 -1; flow on\"] [--garage-u 0..1] [--garage-cursor X,Y] [--build NAME|PATH]\n       story: [--story] [--story-at WAVE] [--frank a|b] [--intro] [--cutscene PATH] [--cutscene-at S]\n       shots: [--shot OUT.ppm] [--free yaw,pitch,dist] [--orbit R] [--wave] [--fire]\nsee README.md");
                std::process::exit(0);
            }
            other => eprintln!("ignoring unknown argument: {}", other),
        }
    }
    // every game system on unless switched off; the benches keep the old defaults (off) so their numbers stay comparable with the record
    let bench = a.bench.sim_bench || a.bench.kpi_bench || a.bench.play_session || a.bench.kpi_learn > 0 || a.bench.kpi_counters || a.bench.calibrate;
    if !bench {
        let on = |name: &str| !systems_off.iter().any(|s| s == name);
        if on("procedural-enemies") {
            enemies::PROCEDURAL.store(1, std::sync::atomic::Ordering::Relaxed);
        }
        // never in the game (the user, 2026-12-12: weapon damage is uncapped): it was on in every launch and held a 50,000 shot to 3,948.
        // `--soft-damage` stays accepted, so old shortcuts still start, and only the benches act on it
        pixbots_build::shots::SOFT_DAMAGE_K.store(0, std::sync::atomic::Ordering::Relaxed);
        a.rules.bosses |= on("bosses");
        a.rules.power_scaling |= on("power-scaling");
        a.rules.vehicles |= on("vehicles");
        a.rules.cover |= on("cover");
        a.rules.draft |= on("draft");
        a.rules.evolve |= on("evolve");
        a.rules.powerups |= on("powerups");
    }
    for name in &systems_off {
        match name.as_str() {
            "procedural-enemies" => enemies::PROCEDURAL.store(0, std::sync::atomic::Ordering::Relaxed),
            "soft-damage" => pixbots_build::shots::SOFT_DAMAGE_K.store(0, std::sync::atomic::Ordering::Relaxed),
            "bosses" => a.rules.bosses = false,
            "power-scaling" => a.rules.power_scaling = false,
            "vehicles" => a.rules.vehicles = false,
            "cover" => a.rules.cover = false,
            "draft" => a.rules.draft = false,
            "evolve" => a.rules.evolve = false,
            "powerups" => a.rules.powerups = false,
            _ => {}
        }
    }
    // a player's launch (a bare one, or --retail on top of a build and the like): every player-facing feature on. The story, Major Tom, Frank's notes and (when there is
    // no new-game flow to play it) Frank's first-garage scene. Switches given by hand still win: --no-story, --frank b.
    if retail || bare {
        a.tale.on = !a.tale.off;
        a.cat.on = true;
        if a.screens.frank.is_none() {
            a.screens.frank = Some("a".to_string());
        }
        if !bare && !a.run.continue_run && !a.screens.new_game {
            a.screens.intro = true; // (a loaded run has met Frank already; with the main menu up, his welcome waits for the first garage)
        }
    }
    a
}

/// The game systems a player gets by default (`tools/system_flags.txt`): each has its `--NAME` switch (kept, now a no-op in the game) and a
/// `--no-NAME` to turn it off; `--classic` turns them all off. Benches start with them off.
// heat is left off: the user, 2026-11-27, after a fight where the guns would not fire: "heat might be too buggy to use right now" (`--heat` turns it on)
pub(crate) const DEFAULT_SYSTEMS: [&str; 8] = ["procedural-enemies", "bosses", "power-scaling", "vehicles", "powerups", "cover", "draft", "evolve"];
