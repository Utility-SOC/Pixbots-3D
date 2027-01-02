//! The app's state, one struct per system (`App` in main.rs holds one of each).

use crate::*;

/// The keys, the mouse and the gamepad.
pub(crate) struct Input {
    pub(crate) bindings: Bindings,
    pub(crate) held: HeldActions,
    pub(crate) mouse_dx: f32,
    pub(crate) mouse_dy: f32,
    /// Turns the movement into the command's whole steps, keeping the fraction.
    pub(crate) hand: aim::HandTurn,
    pub(crate) sens: f32,
    /// The gamepad, and the actions it held last frame (released when it lets go).
    pub(crate) pad: gamepad::Pad,
    pub(crate) pad_held: Vec<Action>,
    pub(crate) tap_alpha: u8,
    /// Weapon chosen with the number keys, sent with the next command (0 = none pending).
    pub(crate) weapon_req: u8,
    /// Frames left of a pressed Start button (it stands in for Enter).
    pub(crate) confirm_pulse: std::cell::Cell<u8>,
    /// Shop keys pressed since the last command (game modes).
    pub(crate) shop_keys: u32,
    pub(crate) cruise: bool,
    pub(crate) ctrl_down: bool,
    pub(crate) shift_down: bool,
    /// The player wants the mouse captured (F2 toggles); `captured` is whether it is grabbed right now (released while unfocused).
    pub(crate) want_capture: bool,
    pub(crate) captured: bool,
    /// When the mouse was last captured: a focus loss straight after a grab is the grab's own echo on some window managers, not the player leaving.
    pub(crate) captured_at: Option<Instant>,
    pub(crate) mouse_px: [f32; 2],
    /// The pointer is over the window (the screen's edges scroll the commander's view only then).
    pub(crate) cursor_inside: bool,
    pub(crate) cursor_mode: bool,
    /// Free cursor offset from the screen centre, in pixels (the reticle is locked to this).
    pub(crate) cursor: [f32; 2],
    pub(crate) torso_lock: bool,
    pub(crate) pending_pitch: i16,
}

/// Where the player looks from.
pub(crate) struct Camera {
    pub(crate) mode: CamMode,
    pub(crate) zoom_held: bool,
    pub(crate) zoom: f32,
    /// The player's installed optics (zoom lens magnification); the demo build has the 1.5x tier.
    pub(crate) optics: pixbots3d_core::OpticsTier,
    pub(crate) freecam: bool,
    pub(crate) yaw: f32,
    pub(crate) pitch: f32,
    pub(crate) dist: f32,
    /// The outside cameras' zoom, and the ticks an alpha strike from a middle-button tap still fires.
    pub(crate) drive_zoom: drivezoom::DriveZoom,
    pub(crate) orbit: f32,
}

/// What the HUD shows over the fight.
pub(crate) struct HudState {
    pub(crate) on: bool,
    pub(crate) theme: HudTheme,
    pub(crate) show_stats: bool,
    /// Loot: recent pickup toasts (text, rarity, age), the debug grant panel (open, selected tile type, rarity) and queued grants.
    pub(crate) toasts: Vec<(String, u8, f32)>,
    /// "DAILY 2026-11-23" or "SEED n" for a seeded run, shown on the HUD.
    pub(crate) run_label: Option<String>,
    /// The hit marker's seconds left and whether it is for a kill.
    pub(crate) hit_t: f32,
    pub(crate) hit_kill: bool,
    pub(crate) subtitle: Option<(String, f32)>,
}

/// Pictures and films: bursts, scenarios and the buffer they are drawn to.
pub(crate) struct Shooting {
    pub(crate) burst_frame: u32,
    pub(crate) burst_done: u32,
    /// Game time (s) the next `--burst-every` frame is due.
    pub(crate) burst_next: Option<f32>,
    /// Said once: the shot was taken late because game time stood still.
    pub(crate) shot_late: std::cell::Cell<bool>,
    /// The scenario being played, the picture it wants this frame, and whether it has finished.
    pub(crate) scenario: Option<scenario::Run>,
    pub(crate) scenario_shot: Option<(String, bool)>,
    pub(crate) scenario_finished: bool,
    pub(crate) fbo: Option<glow::Framebuffer>,
    pub(crate) fbo_size: (u32, u32),
    pub(crate) topple_done: bool,
}

/// The carrier commander's view, selection and orders.
pub(crate) struct Commander {
    pub(crate) pan: [f32; 2],
    pub(crate) zoom: f32,
    pub(crate) selected: Vec<usize>,
    /// Selected squad bots (indices into the world's mechs).
    pub(crate) squad_sel: Vec<usize>,
    /// The control groups, Ctrl+1..9: vehicle ids and squad bots. `rts_tap` is the last number pressed and when, for the double tap.
    pub(crate) groups: [(Vec<u32>, Vec<usize>); 9],
    pub(crate) tap: (usize, f32),
    /// A was pressed: the next left click is an attack-move.
    pub(crate) attack: bool,
    /// P was pressed: the next left click sets a patrol route.
    pub(crate) patrol: bool,
    /// Where the left button went down on the battlefield (window pixels): a drag from here boxes units.
    pub(crate) press: Option<[f32; 2]>,
    /// The last order's spot on the table, and when (`clock`).
    pub(crate) mark: Option<([f32; 2], f32)>,
    pub(crate) pan_keys: [bool; 4],
}

/// The carrier's setup screen.
pub(crate) struct CarrierBay {
    pub(crate) cfg: pixbots_build::vehicle_bay::CarrierConfig,
    pub(crate) setup_open: bool,
    pub(crate) hover_slot: Option<usize>,
    pub(crate) selected_slot: usize,
    pub(crate) dropdown_slot: Option<usize>,
    pub(crate) editing_slot: Option<usize>,
    /// The bot's own garage session, put aside while a vehicle's grid is open.
    pub(crate) stash: Option<garage::Session>,
}

/// The flat garage screen: its cursor, its panels and what is open.
pub(crate) struct FlatGarage {
    /// The flat garage screen is the garage view (the default); the ` key swaps it for the plates in the world, for this visit.
    pub(crate) on: bool,
    /// The view every garage opens with: the flat screen, unless `--garage-3d`.
    pub(crate) opens: bool,
    /// The flat screen's last layout: what the cursor is over, and what a click does.
    pub(crate) layout: Option<flat::Layout>,
    /// The settings popup of a tile on the flat screen, and a drag in progress (a haul row or a tile).
    pub(crate) popup: Option<garage::Target>,
    /// The tile popup's element picker is open.
    pub(crate) element_pick: bool,
    /// Which drop-up of the garage's action bar is open.
    pub(crate) drawer: Option<u8>,
    /// The Synergy Codex overlay is open on the flat garage screen.
    pub(crate) codex: bool,
    /// The page of the Field Manual showing while `flat_codex` is on.
    pub(crate) manual_page: usize,
    /// Frank's first-garage welcome is playing, and the Field Manual opens when it ends.
    pub(crate) manual_after_welcome: bool,
    /// The parts browser is open over the flat garage, with the library it lists (read from disk when it opens).
    pub(crate) parts: Option<Vec<PartChoice>>,
    /// The shop part that was clicked once and asks for a second click before it is paid for.
    pub(crate) buying: Option<String>,
    /// The first row of the parts list shown.
    pub(crate) parts_first: usize,
    /// The BOTS sheet is open.
    pub(crate) bots: Option<super::bots::BotsOpen>,
    /// The fire groups panel is open over the flat garage.
    pub(crate) groups: bool,
    /// The weapons screen is open over the flat garage, on this tab (0 all weapons, 1 to 6 a fire group).
    pub(crate) weapons: Option<u8>,
    /// The aim dial over the weapons screen, and what it acts on.
    pub(crate) dial: Option<flat::DialTarget>,
    pub(crate) drag: Option<FlatDrag>,
    /// The garage cursor (pixels from the screen centre): the mouse moves it once the plates lie flat; A and D orbit the view then.
    pub(crate) cursor: [f32; 2],
    /// Garage roll: 0 = the folded mech, 1 = flat hex plates on the table. Eases toward 1 while the garage is open and 0 when it closes.
    pub(crate) unroll: f32,
    /// The player's roll (cells with plate info), for picking the plate under the garage crosshair, and the current pick.
    pub(crate) roll: Option<pixbots_build::RollMesh>,
    pub(crate) roll_pick: Option<usize>,
}

/// Frank's tips and what he has already said.
pub(crate) struct FrankState {
    /// Frank's tip engine, the note on screen (text, seconds since it appeared, topic), the last sim phase and weapon, and a run clock.
    pub(crate) tips: Option<pixbots_build::frank::Frank>,
    pub(crate) note: Option<(String, f32, Option<String>)>,
    pub(crate) phase: Option<pixbots_sim::Phase>,
    /// What Frank says about the phase that just began (taken when he speaks).
    pub(crate) phase_tag: Option<&'static str>,
    /// Frank's garage welcome has played on this save (`FRANK_WELCOME_FILE` in the data folder).
    pub(crate) welcomed: bool,
    pub(crate) toppled: bool,
    pub(crate) nuke_seen: bool,
    /// The how-to-cloak tip was shown this session (the user didn't know how to use the cloak, 2026-11-27).
    pub(crate) cloak_tip_seen: bool,
    /// The phase last seen by the one-time control tips.
    pub(crate) tip_phase: Option<pixbots_sim::Phase>,
    /// Lessons already announced this run (each says so once).
    pub(crate) lessons_told: std::collections::HashSet<&'static str>,
    pub(crate) cat_shown: bool,
    pub(crate) cat_seen: bool,
    /// Seconds fire has been held with no shot of ours going out (the guns-silent log).
    pub(crate) silent_for: f32,
    pub(crate) silent_told: bool,
    /// Seconds the garage has shown an unfed gun, and whether the hint for it has been given (once a run).
    pub(crate) stuck_for: f32,
    pub(crate) stuck_told: bool,
}

/// The story, and the cutscene being played.
pub(crate) struct StoryProgress {
    pub(crate) book: Option<(pixbots_build::story::StoryData, pixbots_build::story::StoryState)>,
    /// The wave the world looks like (window sky, shutters): the last cleared wave, or --story-at.
    pub(crate) wave: u32,
    /// The wave whose breather has already been given its story beat (continuous waves have no Enter-from-the-garage to hang it on).
    pub(crate) gate_wave: u32,
    /// The wave whose break has already had its story beat: a backlog comes out one a wave, and the next press of Start starts it.
    pub(crate) told: Option<u32>,
    pub(crate) training: bool,
    /// The cutscene being played, and a click (Space, Enter, mouse) waiting to advance it.
    pub(crate) cutscene: Option<pixbots_build::cutscene::Player>,
    pub(crate) cutscene_click: bool,
}

/// On the way to a tournament: what the player has been asked, and is doing about it. Only a card lends them a bot (the owner, 2027-01-01: a stray
/// Enter had swapped the bot for the spares a fifth of a second after the garage opened, and it looked wiped).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum WeighIn {
    #[default]
    No,
    /// The bot is too big and the cards are up: fit smaller parts, play on a loaned bot, or skip.
    Ask,
    /// The bot fits and the cards are up: enter, or skip.
    Offer,
    /// They chose to enter.
    Entered,
    /// In the garage, fitting lighter parts: Start goes on when the bot fits, and asks again while it does not.
    Fitting,
}

/// The tournament under way, and the player's bot put aside for it.
pub(crate) struct CupState {
    /// The tournament in progress (after every 25th wave), the last wave one was started for, the last tournament's result (ids, best first) and the run's seed.
    pub(crate) run: Option<tournament::Run>,
    pub(crate) wave_done: u32,
    /// `--championship`: the opening wave has been cleared for the test.
    pub(crate) cleared: bool,
    pub(crate) auto_at: f32,
    pub(crate) match_at: f32,
    pub(crate) last_result: Vec<String>,
    pub(crate) weigh: WeighIn,
    /// The bot's displacement and the most the league allows, while it is being weighed.
    pub(crate) weight: (u32, u32),
    /// Start was pressed in the garage, on the way to a tournament.
    pub(crate) start: bool,
    /// The bot that was on the bench before another was chosen for this tournament: it comes back after.
    pub(crate) level_bot: Option<usize>,
    /// While a tournament is played on the spares: the player's own bot, and what was lent with them.
    pub(crate) loan: Option<crate::garage::loan::Loan>,
}

impl Default for CupState {
    fn default() -> Self {
        Self {
            run: None,
            wave_done: 0,
            cleared: false,
            auto_at: 0.0,
            match_at: 0.0,
            last_result: warroom::data_dir()
                .and_then(|d| std::fs::read_to_string(d.join("tournament_last.txt")).ok())
                .map(|t| t.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect())
                .unwrap_or_default(),
            weigh: WeighIn::No,
            weight: (0, 0),
            start: false,
            level_bot: None,
            loan: None,
        }
    }
}

/// Training: the course, the lesson in play and the controls card.
pub(crate) struct School {
    /// Training (training.rs): the course, what is done, the lesson in play (`--lesson`), and where the lesson's counts started.
    pub(crate) course: training::Course,
    pub(crate) progress: training::Progress,
    pub(crate) lesson: Option<training::Run>,
    pub(crate) lesson_base: Option<LessonBase>,
    pub(crate) controls_card_hidden: bool,
    pub(crate) controls_used: [bool; 4],
}

/// LAN play and game-mode matches.
#[derive(Default)]
pub(crate) struct Matches {
    /// A LAN session (lan.rs): joining, waiting for a match, or in one; and the view kind of each bot of the match.
    pub(crate) lan: Option<lan::Lan>,
    /// A game-mode match against CPU bots (modes.rs), in a world of its own like a LAN match.
    pub(crate) game_mode: Option<modes::ModePlay>,
    /// The Test Range (app/range.rs), in a world of its own too.
    pub(crate) range: Option<app::range::Visit>,
    pub(crate) kinds: Vec<u16>,
    /// Each other LAN player's look, by their view kind: (kit, paint).
    pub(crate) looks: HashMap<u16, (pixbots_build::kit::KitSet, Option<pixbots_build::Palette>)>,
    pub(crate) tried: bool,
    /// The LAN server this game hosts (`--host`).
    pub(crate) server: Option<pixbots_net::server::Handle>,
}

/// The debug grant panel.
pub(crate) struct DebugPanel {
    pub(crate) open: bool,
    pub(crate) sel: (usize, u8),
    /// The maker and the slot the debug panel's part grant will use (None = any, picked from the seed).
    pub(crate) part: (Option<usize>, Option<usize>),
    pub(crate) grants: Vec<pixbots_sim::LootDrop>,
}

impl Default for DebugPanel {
    fn default() -> Self {
        Self { open: false, sel: (0, 2), part: (None, None), grants: Vec::new() }
    }
}

/// What the sounds and the toasts reported last frame, so each change is told once.
#[derive(Default)]
pub(crate) struct Told {
    /// What the sound has heard so far: which bots were already dead, and whether the charge meter was full.
    pub(crate) snd_dead: Vec<bool>,
    /// The phase last frame, for the wave start and wave cleared stings.
    pub(crate) snd_phase: Option<pixbots_sim::Phase>,
    /// The boss move being told last frame (a toast and a sound when a new tell begins).
    pub(crate) boss: Option<u8>,
    /// An enemy jammer was fouling the aim last frame (a toast when it starts).
    pub(crate) jam: bool,
    /// The parts that were venting last frame (a toast when one starts).
    pub(crate) vent: u8,
}

/// The part builder, the sculpting studio and the paint shop.
pub(crate) struct Studio {
    /// The DIY builder while it is open (builder.rs).
    pub(crate) builder: Option<builder::Builder>,
    /// Saved 3D sculpted kit attachments per body slot.
    pub(crate) sculpts: pixbots_build::sculpt::SculptSet,
    /// The 3D Kit Sculpting studio while it is open (sculpt.rs).
    pub(crate) sculptor: Option<sculpt::Sculptor>,
    pub(crate) dragging: bool,
    pub(crate) orbiting: bool,
    /// Dedicated 3D Paint Shop workbench view.
    pub(crate) paint_shop_open: bool,
    /// The highest DIY kit announced this session (0: none yet).
    pub(crate) diy_announced: u8,
}

impl Default for Studio {
    fn default() -> Self {
        Self {
            builder: None,
            sculpts: pixbots_build::sculpt::SculptSet::load_default(),
            sculptor: None,
            dragging: false,
            orbiting: false,
            paint_shop_open: false,
            diy_announced: 0,
        }
    }
}

/// The enemy designs in use, the squads' chatter and the arch-enemy.
pub(crate) struct Foes {
    /// The enemies: their designs, the base templates (one per role) and this wave's graded variants (see `enemies.rs`).
    pub(crate) roster: enemies::Roster,
    /// The next stock band's roster being routed on another thread during the wave before it is needed (the routing is a second or two): (the band, the job).
    pub(crate) roster_job: Option<(u32, std::thread::JoinHandle<enemies::Roster>)>,
    /// The enemy stock band the current enemy templates were built for (`enemygen::band_of`).
    pub(crate) enemy_band: u32,
    /// Enemy chatter: the squads say what the War Room has them doing (chatter.rs).
    pub(crate) chatter: chatter::Chatter,
    /// The arch-enemy (`arch-enemy.rs`): the bot that took a life and is coming back; who last hurt the player, and the lives last frame.
    pub(crate) arch_enemy: Option<archenemy::ArchEnemy>,
    pub(crate) arch_hurt: Option<usize>,
    pub(crate) arch_lives: u32,
}

/// The shop's shelves, what was bought and the ad boards.
pub(crate) struct Market {
    /// How full each maker's bay of shop shelves is (`pixbots_build::stock`), and the wave the shelves are drawn at.
    pub(crate) stock: pixbots_build::stock::Stock,
    /// The shop items bought (kept in `<data>/shop.txt`): refitting one is free.
    pub(crate) owned_shop: std::collections::HashSet<String>,
    pub(crate) ticker_wave: u32,
    /// The tournament and the table the ad boards were last written for.
    pub(crate) ticker_tournament: Option<u32>,
    pub(crate) ticker_table: Option<pixbots_sim::recipes::Family>,
}

/// Frame timing.
pub(crate) struct FrameClock {
    pub(crate) acc: f64,
    pub(crate) last: Instant,
    pub(crate) started: Instant,
    pub(crate) stats: FrameStats,
    /// Seconds of frames drawn (each frame's dt summed: with `--fixed-fps` it is footage time, not the wall clock).
    pub(crate) clock: f32,
    pub(crate) run_time: f32,
    pub(crate) last_title: Instant,
}

/// The game's own host and the commands sent to it.
pub(crate) struct HostLink {
    // sim + transport (single-player = local host)
    pub(crate) server: LocalServer,
    pub(crate) client: LocalClient,
    pub(crate) cmd_buf: Vec<PlayerCommand>,
    pub(crate) seq: u32,
    pub(crate) last_snap: Option<pixbots_sim::Snapshot>,
}

/// How the player's bot is drawn.
pub(crate) struct BotLook {
    pub(crate) mesh_mode: pixbots_build::MeshMode,
    pub(crate) mode_dirty: bool,
    /// Intact enemy meshes by (kind, mesh mode): every enemy of a kind shares one build, so a wave spawning twelve of them does not mesh twelve times.
    pub(crate) mesh_cache: std::collections::HashMap<(u16, u8), Vec<pixbots_build::PartMesh>>,
    /// The body kit worn by the player's bot: `--kit`, else what the garage picker (K) saved last time.
    pub(crate) kit_pick: pixbots_build::kit::KitSet,
}
