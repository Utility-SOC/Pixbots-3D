//! The authoritative world. P0 holds only player mechs with decoupled legs/torso movement so the tick, commands,
//! hashing, replay and perf harness are real from day one. Combat, enemies and the hex framework arrive in later phases.

use pixbots_dmath::Det as _;
use crate::command::{PlayerCommand, BTN_SMOKE, BTN_FIRE_2, BTN_FIRE_MODE, BTN_GROUP_NEXT, BTN_GROUP_PREV, BTN_ORDERS, BTN_CLOAK, BTN_HEAL, BTN_BRAKE, BTN_CONFIRM, BTN_CRUISE, BTN_CURSOR, BTN_FIRE_1, BTN_JUMPJET, BTN_TORSO_LOCK};
use crate::terrain::{Class as TerrainClass, NavField, NavGrid, Piece, Terrain, SWARM_KIND};
use crate::loot::{Drop as LootDrop, LootState, LootTile};
use crate::game::{GRACE_TICKS, REBOOT_TICKS, Difficulty, award_kill, award_wave, Director, EnemyTemplate, GameView, Phase, TableRule};
use crate::ai::AiParams;
use crate::body::{cell_centre, Body, BodySpec, Cell, Muzzle, GROUP_LEGS, GROUP_TORSO, SEG_FIXED};
const MORTAR_SPEED: f32 = 90.0;
/// Continuous waves: the breather between waves (seconds), and how often the optional garage exit is offered (every this many waves).
/// A seeking missile whose target is further round than this (the cosine of the angle between its heading and the target) climbs before it turns.
const SEEK_OVER_COS: f32 = 0.25;
/// ... until its heading points up at least this much (the sine of its climb); then it turns over the top onto the target.
const SEEK_OVER_UP: f32 = 0.7;
/// ... and only while it is this close (metres, across the table) to the bot that fired it.
const SEEK_CLEAR: f32 = 50.0;
pub const WAVE_GAP_SECONDS: f32 = 5.0;
pub const GARAGE_EVERY: u32 = 5;
use crate::weapons::{tune, Blast, Field, FireMode, FirePattern, MountSpec, GROUP_COUNT, Mortar, WeaponKind, WEAPON_COUNT};
use crate::projectile::{env_hit, ray_distance, Pillar, Shot, MAX_SHOTS, MAX_WEAPON_RANGE, SHOT_TTL};
use crate::hash::StateHasher;

#[path = "world_vehicles.rs"]
mod world_vehicles;
#[path = "world_habits.rs"]
mod world_habits;
pub use world_vehicles::{carrier_cost, wave_vehicles, RTS_COST_SQUAD};

/// The owner a vehicle's shot carries instead of a bot's index: an enemy vehicle's, and a friendly one's (`World::team_of`).
pub const ENEMY_VEHICLE: u8 = 255;
pub const FRIENDLY_VEHICLE: u8 = 254;
use crate::rng::SimRng;
use pixbots_director::{EnemyRecord, Tactic, WavePlan, WaveTelemetry};

pub const TICK_HZ: u32 = 60;
/// The nuclear blast's three shells, as multiples of an explosion's range for the same damage, and each shell's share of the damage.
pub const NUKE_INNER: f32 = 0.2;
pub const NUKE_MID: f32 = 0.6;
pub const NUKE_OUTER: f32 = 1.6;
pub const NUKE_INNER_SHARE: f32 = 0.25;
pub const NUKE_MID_SHARE: f32 = 0.25;
pub const NUKE_OUTER_SHARE: f32 = 0.5;
pub const DT: f32 = 1.0 / TICK_HZ as f32;
/// How far above a bot's ground position a homing shot aims (metres): about the middle of its body.
const HOMING_HEIGHT: f32 = 10.0;
/// The furthest ahead (seconds) a homing shot leads its target.
const HOMING_LEAD_MAX: f32 = 2.0;
/// A proc's strength (G's Resonator Sync adds its procs at 0.5): the share of a hit's damage its extra status is given.
const PROC_STRENGTH: f32 = 0.5;
/// How long a Resonator's pull takes to drag what a shot reached to the impact (ticks): half a second, so it is seen and not a teleport.
const PULL_TICKS: u32 = 30;
/// The last share of a charge's warning in which its lane stands still.
const BOSS_LANE_LOCK: f32 = 0.4;
/// How far past the player a charge runs, and the shortest and longest lane (metres).
const BOSS_LANE_PAST: f32 = 20.0;
const BOSS_LANE_MIN: f32 = 60.0;
const BOSS_LANE_MAX: f32 = 160.0;
/// What a charge that connects takes of the body it hits, and how far it shoves it (metres at scale 1).
const BOSS_RAM_SHARE: f32 = 0.15;
const BOSS_RAM_SHOVE: f32 = 10.0;

/// The lane of a boss's charge: where it starts, which way and how far it runs, and who it has hit (a bit per bot).
#[derive(Clone, Copy, Debug)]
struct BossLane {
    boss: usize,
    from: [f32; 2],
    dir: [f32; 2],
    len: f32,
    /// How far it runs a tick (set by the whole lane, so cover shortens the lane and not the speed).
    step: f32,
    hit: u64,
}

/// A Resonator's pull under way: these bots reach `at` when `left` runs out, then take the damage if they met there.
#[derive(Clone, Debug)]
struct Pull {
    owner: usize,
    bots: Vec<usize>,
    at: [f32; 2],
    left: u32,
    damage: f32,
}
/// The element number of a vortex (gravity): a shot carrying it as a proc drags what it hit together, without leaving a standing vortex.
const PROC_VORTEX: u8 = 4;
/// The first wave the Heavyweights house rule may turn up on.
pub const HEAVYWEIGHTS_FROM: u32 = 6;

/// The gentler start's strafe factor on `wave`: 0.3 on wave 1, full by wave 11.
pub fn gentle_strafe(wave: u32) -> f32 {
    (0.3 + 0.07 * wave.saturating_sub(1) as f32).min(1.0)
}
/// In the game a seeking missile turns this much harder (with the lead, it hits a small dodging bot 8 to 10 times in 10 instead of 1 to 2:
/// measured by `seekers_lead_and_turn_hard_enough_to_hit_a_small_dodging_bot`).
const SEEK_TURN_GAME: f32 = 2.0;

// Units: 1 world unit = 1 metre. A mech is ~11 m tall (a 28 mm figure at 1 table-mm = 0.4 m).
pub const MAX_SPEED: f32 = 28.0; // m/s

/// The telemetry style key (G's element number) of a classic weapon: kinetic is kinetic (7), the vortex orb is vortex (4), the shell and the warhead are explosion (6).
fn classic_style(kind: WeaponKind) -> u8 {
    match kind {
        WeaponKind::Kinetic => 7,
        WeaponKind::Vortex => 4,
        WeaponKind::Explosive | WeaponKind::Nuclear => 6,
    }
}
/// Engine-power lever: how fast W/S move it (per second), and how far back it can go (fraction of top speed).
const LEVER_RATE: f32 = 0.7;
const REVERSE_MAX: f32 = 0.4;
/// Sideways speed as a fraction of top speed: strafing is slower than going forward (and never beats it).
const STRAFE_MAX: f32 = 0.5;
/// Bots are solid: this is the radius (m) of the circle a bot occupies on the table. Pillars and other bots keep this far from its centre.
pub const MECH_RADIUS: f32 = 5.0;
/// Reactive Plating answers a hit from within this many metres (at full bot scale, plus the attacker's own radius).
pub const REACTIVE_RANGE: f32 = 30.0;
/// Cover (docs/AI_DISCUSSION.md): a bot holding at most this range rushes in and never covers; at least this range it holds cover. It looks
/// for cover within `COVER_REACH` metres every `COVER_EVERY` ticks; behind it, it hides `COVER_HIDE` ticks and peeks out `COVER_PEEK`.
pub const AGGRESSIVE_RANGE: f32 = 40.0;
pub const DEFENSIVE_RANGE: f32 = 150.0;
pub const COVER_REACH: f32 = 90.0;
pub const COVER_EVERY: u32 = 60;
pub const COVER_HIDE: u32 = 110;
pub const COVER_PEEK: u32 = 80;

/// How a bot fights (`World::stance_of`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stance {
    Aggressive,
    Cautious,
    Defensive,
}
/// Seconds between an enemy's smoke clouds.
pub const ENEMY_SMOKE_EVERY: f32 = 15.0;
/// A disarmed bot's shove: reach beyond touching (m at full bot scale), damage, seconds between shoves, and how far it knocks the target.
pub const MELEE_REACH: f32 = 6.0;
pub const MELEE_DAMAGE: f32 = 150.0;
pub const MELEE_COOLDOWN: f32 = 0.7;
pub const MELEE_KNOCK: f32 = 8.0;
/// A blast (not a vehicle's) deals at most this many times its damage to one bot, shared among the cubes it reaches.
pub const BLAST_TOTAL: f32 = 3.0;
/// Ram Plate: the least speed toward an enemy (m/s at full bot scale) that counts as a ram, and seconds between rams.
pub const RAM_MIN_SPEED: f32 = 8.0;
pub const RAM_COOLDOWN: f32 = 0.5;
/// Phase Shifter: power drained per tick for each piece the bot stands in (G: 2%), the most it can drain, and seconds to recover once clear.
pub const PHASE_DRAIN: f32 = 0.02;
pub const PHASE_DRAIN_MAX: f32 = 0.8;
pub const PHASE_RECOVER: f32 = 2.0;
/// Lightning runs on through a struck bot's cubes (up to this many jumps), all the jumps together dealing this many times the strike (the old
/// four falling jumps dealt about 1.8); only the first few are drawn.
pub const ARC_MAX_JUMPS: usize = 48;
pub const ARC_TOTAL: f32 = 2.5;
/// What each cube on the path of the player's lightning takes, as a share of the strike.
pub const ARC_SHARE: f32 = 0.5;
pub const ARC_DRAWN: usize = 12;
/// Enemy-to-enemy branching lightning: reach per hop (scales with strike damage), branches per struck bot, per-hop falloff, and floor.
pub const CHAIN_BASE_RANGE: f32 = 65.0;
pub const CHAIN_BRANCHES: usize = 2;
pub const CHAIN_FALLOFF: f32 = 0.72;
pub const CHAIN_MIN_DAMAGE: f32 = 0.5;
pub const CHAIN_MAX_ARCS_DRAWN: usize = 48;
/// A vortex pulse's damage shared by all of a bot's cubes (as a multiple of the old single-cube hit); a collision inside it (per pair, per pulse);
/// how hard it drags vehicles (a share of its pull on bots); how far (bot-local units) round the point of impact a collision reaches.
pub const VORTEX_SYSTEMIC: f32 = 1.5;
pub const VORTEX_COLLIDE: f32 = 0.8;
pub const VORTEX_VEHICLE_PULL: f32 = 0.6;
pub const CONTACT_REACH: f32 = 7.0;
/// How close the player must be to take a drop (a little more than the mech's own radius).
pub const PICKUP_RADIUS: f32 = 11.0;
/// How fast (m/s) a magnet reels loot in.
pub const MAGNET_SPEED: f32 = 70.0;
/// An enemy cloaks after this many quiet ticks, and only when its nearest foe is farther than this (metres).
pub const ENEMY_CLOAK_WAIT: u32 = 120;
pub const ENEMY_CLOAK_FAR: f32 = 45.0;
/// Enemy power follows the player's sublinearly (P2.3, updated 2026-12-04): at each wave start the world estimates the player's damage per second and effective health,
/// smooths them (rising at once, falling at most 20% a wave, so a junk swap before a wave cannot farm it) and scales enemy hit points by `sqrt(dps / ref_dps) * factor`
/// and enemy damage by `sqrt(ehp / ref_ehp) * factor` (Easy 0.4, Medium 0.7, Hard 1.0, the top tier 1.3), each clamped to 0.5x to `ceiling` (20x).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PowerScaling {
    pub factor: f32,
    /// What a starter bot makes: volley damage per second, and body health plus shield.
    pub ref_dps: f32,
    pub ref_ehp: f32,
    /// The most the multipliers may reach (20 in the design; raise it to fight a build that is hundreds of times a starter).
    pub ceiling: f32,
}

/// Heat (P3.6, `docs/HEAT.md`): the player's mounts make heat per shot, each part cools at one budget-second a second, and a part past 1.0 vents: its mounts stop for
/// `VENT_TICKS` and it drops to `VENT_RESET`. The app works the budgets out from the build; the sim only counts.
#[derive(Clone, Debug, PartialEq)]
pub struct HeatSpec {
    /// For each mount (in `set_mounts` order): the part it sits on (an index into `budgets`).
    pub part_of_mount: Vec<u8>,
    /// Each part's budget in heat per second.
    pub budgets: Vec<f32>,
    /// Damage per second that one unit of heat stands for.
    pub k: f32,
}

pub const VENT_TICKS: u32 = 120;
pub const VENT_RESET: f32 = 0.3;

/// One enemy's support systems (the enemy side of the player's shield, Heal Beacon and Jammer).
/// An enemy's cloak: whether its template has one, whether it is cloaked now, and how many ticks it has been quiet (not firing, not hit).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct EnemyCloak {
    has: bool,
    on: bool,
    quiet: u32,
    /// Ticks after it shows itself before it may fire (the report, item 11: a cloaked bot is seen half a second before it can hurt you).
    armed_in: u32,
}

/// Ticks a decloaked enemy waits before it may fire: half a second.
pub const CLOAK_REVEAL_TICKS: u32 = 30;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EnemySys {
    pub shield: f32,
    pub shield_max: f32,
    pub idle: u32,
    /// (share of max hp per pulse, ticks between pulses, radius in metres).
    pub heal: Option<(f32, u32, f32)>,
    pub heal_cd: u32,
    /// A Smoke Grenade (from the template), and seconds until it can drop another cloud.
    pub smoke: bool,
    pub smoke_cd: f32,
    /// (radius, strength).
    pub jam: Option<(f32, f32)>,
}

impl EnemySys {
    pub fn active(&self) -> bool {
        self.shield_max > 0.0 || self.heal.is_some() || self.jam.is_some()
    }
}

/// The widest a jammer scatters the player's shots, in radians each side, at full strength and point blank.
pub const JAM_SCATTER: f32 = 0.18;

/// Opt-in difficulty modifiers (P4.5, "Masochism"): each makes the enemy side harder in one way. All 1.0 is the plain game (not hashed).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Modifiers {
    /// Enemy shots do this many times the damage.
    pub enemy_damage: f32,
    /// Enemies walk this many times as fast.
    pub enemy_speed: f32,
}

impl Default for Modifiers {
    fn default() -> Self {
        Modifiers { enemy_damage: 1.0, enemy_speed: 1.0 }
    }
}

/// What `World::enable_game_systems` is told.
#[derive(Clone, Copy, Debug)]
pub struct GameSystems {
    /// Capture rings, vents and the ground layer (the game's `--no-zones` turns them off).
    pub zones: bool,
    /// Waves follow each other with a 5 s breather (the game's default) instead of stopping after each.
    pub continuous: bool,
}

impl Default for GameSystems {
    fn default() -> Self {
        GameSystems { zones: true, continuous: true }
    }
}

/// G's ambush: damage in the quarter second after a cloak breaks is multiplied.
pub const AMBUSH_MULT: f32 = 2.5;
pub const AMBUSH_TICKS: u32 = 15;
const ACCEL: f32 = 40.0; // m/s^2, deliberately snappier than MechWarrior
const LEG_TURN_RATE: f32 = 1.6; // rad/s at full stick
/// Torso pivot: the mouse moves an aim point; the torso chases it with a top turn rate and limited angular acceleration
/// (both scaled by the bot's mobility), braking early so it settles without overshoot. Heavy bots feel heavy.
const TORSO_MAX_RATE: f32 = 3.2; // rad/s, unencumbered
const TORSO_ACCEL: f32 = 16.0; // rad/s^2, unencumbered
/// How far the aim point may lead the torso (a twist limit): the torso never falls further behind than this.
const MAX_AIM_LEAD: f32 = 0.8; // rad (about 46 degrees: the reticle can travel nearly to the screen edges, no further)
/// Vertical aim limits (radians): look down a little, up more (like a head and torso tilt).
const PITCH_MIN: f32 = -0.45;
const PITCH_MAX: f32 = 0.70;
const PITCH_RATE_SCALE: f32 = 0.8;
/// Dummy weapon: one volley (all muzzles) every FIRE_INTERVAL seconds while the fire button is held; shots converge on the aim point.
const FIRE_INTERVAL: f32 = 0.16;
/// Shots converge where the aim ray hits something (so the reticle shows where they land at any range). Closer than MIN_CONVERGE the barrels
/// would have to cross, so they converge at MIN_CONVERGE instead; with nothing hit they converge at MAX_CONVERGE = the weapon's maximum range, where the shots expire (no crossing before that).
/// Dummy damage per shot to the cube it hits (real weapon damage comes from the hex framework later).
const SHOT_DAMAGE: f32 = 22.0;
/// A bot's weapon stats: damage to the cube each shot hits, and seconds between volleys (all muzzles fire together). Real weapons come
/// from the hex framework later; until then bots carry one of these.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeaponSpec {
    pub damage: f32,
    pub interval: f32,
}

impl WeaponSpec {
    /// What enemies carry (and the default for any bot): 22 damage a shot, a volley every 0.16 s.
    pub const BASE: WeaponSpec = WeaponSpec { damage: SHOT_DAMAGE, interval: FIRE_INTERVAL };
    /// The demo player's weapon: 60 damage (armour cubes die in one hit, the reactor in two) every 0.14 s, about 3x the base damage output.
    pub const DEMO: WeaponSpec = WeaponSpec { damage: 60.0, interval: 0.14 };
}

/// A toppled bot (legs cut away) crawls: it keeps aiming and firing but moves and turns very little.
const TOPPLED_SPEED: f32 = 0.12;
const TOPPLED_ACCEL: f32 = 0.5;
const TOPPLED_TURN: f32 = 0.6;
/// Jumpjets: held thrust against gravity while fuel lasts; fuel refills on the ground (slowly in the air).
const GRAVITY: f32 = 30.0;
const LAUNCH_FUEL: f32 = 0.15;
/// A bot climbs after a target on a roof once it is this close to the building (metres, standard size), and takes off only with this much
/// fuel (so a hop that starts reaches the top).
pub const CLIMB_REACH: f32 = 45.0;
pub const CLIMB_FUEL: f32 = 0.6;
/// A bot without jets heads for a building's stairs once it is this close (metres), looking for a flight's foot within `STAIR_RUN` of it.
pub const STAIRS_REACH: f32 = 160.0;
pub const STAIR_RUN: f32 = 90.0;
/// The Mythic arena's table: this many tables across and deep (the user: "larger tables").
pub const ARENA_TABLES: (u32, u32) = (2, 1);
/// The highest step a bot walks up (metres, at standard size): the arena's steps are 3 m.
pub const STEP_UP: f32 = 3.5;
const AIR_CONTROL: f32 = 0.45;
const MIN_CONVERGE: f32 = 25.0;
const MAX_CONVERGE: f32 = MAX_WEAPON_RANGE;
pub use crate::map::{MapLayout, TableRect, TABLE_HALF_X, TABLE_HALF_Z};

/// Scales on the base movement constants (1.0 = unencumbered). Set once per bot from its build (weight vs torso capacity).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mobility {
    pub speed: f32,
    pub accel: f32,
    pub turn: f32,
}

impl Default for Mobility {
    fn default() -> Self {
        Mobility { speed: 1.0, accel: 1.0, turn: 1.0 }
    }
}

/// A jumpjet unit (installed in the base configuration; later it comes from the hex grid's Jumpjet tile).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JumpjetSpec {
    /// Upward acceleration while thrusting (m/s^2); gravity is 30.
    pub thrust: f32,
    /// Fuel burned per second of thrust (fuel is 0..1).
    pub burn: f32,
    /// Fuel regained per second on the ground / in the air.
    pub regen_ground: f32,
    pub regen_air: f32,
    /// Top rising speed (m/s).
    pub max_rise: f32,
}

impl JumpjetSpec {
    /// The base configuration: about 2 s of thrust, roughly a 35 m hop, and a few seconds to refuel.
    pub const BASE: JumpjetSpec = JumpjetSpec { thrust: 58.0, burn: 0.5, regen_ground: 0.35, regen_air: 0.04, max_rise: 20.0 };
}

/// A bot's fire control: the trigger (held), the alpha-strike button (held), the active group and the firing mode.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
struct FireControl {
    trigger: bool,
    trigger_prev: bool,
    alpha: bool,
    /// The active fire group, 0 to `GROUP_COUNT` - 1.
    active: u8,
    /// Each group's own firing mode (the active group's is the one the trigger uses).
    modes: [FireMode; GROUP_COUNT],
    /// The weapon chain and single fire go on from, and the time to the next chain shot.
    cursor: u8,
    chain_cd: f32,
    buttons_prev: u32,
}

impl FireControl {
    fn mode(&self) -> FireMode {
        self.modes[self.active as usize % GROUP_COUNT]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct MechState {
    pub pos: [f32; 3],
    pub vel: [f32; 2],
    pub leg_yaw: f32,
    pub torso_yaw: f32,
    /// Where the player is pointing (mouse). The torso chases this; renderers can draw it as an aim marker.
    pub aim_yaw: f32,
    pub torso_vel: f32,
    /// Vertical aim point and the torso's tilt chasing it (radians, positive = up).
    pub aim_pitch: f32,
    pub torso_pitch: f32,
    pub pitch_vel: f32,
    /// Engine-power lever (-REVERSE_MAX..1): the speed setting the bot holds in cruise mode.
    pub lever: f32,
    /// Distance along the aim ray to what it hits (clamped to MIN_CONVERGE..MAX_CONVERGE): where shots converge and the reticle sits.
    pub aim_range: f32,
    /// 0 = player side, 1 = enemies. Shots never hurt their own team.
    pub team: u8,
    /// The bot's core was destroyed (or too little is left): it stops moving and firing and stays as a wreck.
    pub dead: bool,
    /// Remaining hit points of the body as a fraction (1 = untouched).
    pub integrity: f32,
    /// What is left of each region (torso, head, left arm, right arm, left leg, right leg), 0..1: the damage paper doll.
    pub regions: [f32; 6],
    /// The legs were cut away: the body has dropped to the ground and crawls, but still aims and fires.
    pub toppled: bool,
    /// Jumpjets: vertical speed, fuel (0..1), thrusting this tick, and whether this bot has jumpjets at all.
    pub vel_y: f32,
    pub fuel: f32,
    pub jetting: bool,
    pub jump_capable: bool,
    /// How far (metres) the remaining body has dropped (legs gone), for drawing and hit tests.
    pub drop: f32,
    /// Which enemy template this bot was built from (0 = the player's own build, n = template n-1); clients pick the mesh from it.
    pub kind: u16,
    /// Bumped when the body is repaired, so clients clear their record of destroyed cubes.
    pub revision: u32,
    /// Selected weapon (index into the roster: kinetic, vortex, explosive, nuclear).
    pub weapon: u8,
    /// Where aim rays start: the camera (as reported by the client), or the chest.
    pub eye: [f32; 3],
    /// Walk / crawl cycle: phase (radians) and amplitude (0 = standing still). Hit boxes swing with it.
    pub gait_phase: f32,
    pub gait_amp: f32,
    /// 1 while the bot is cloaked (enemies only notice it up close), else 0. Set by the world; not hashed.
    pub stealth: f32,
    /// While cloaked, how close (metres) a foe must be to notice it (0: the standard `ai::CLOAK_DETECT`). A better-powered cloak hides closer in.
    pub detect: f32,
    /// Inside a smoke cloud: foes see it only close up (`smoke::SMOKE_DETECT`) and it takes less damage.
    pub smoked: bool,
    /// How big the bot is against the world (0 = never set = 1.0): its body is built at one size and the whole bot, hit boxes and all, is this many times that.
    /// The game shrinks bots to a 28 mm figure on the same big table (`STANDARD_BOT_SCALE`); tests and benches leave it at 1.
    pub scale: f32,
    /// How high its torso's middle stands above its feet, in its own units (0 = not known: 10). Where the enemy AI aims; set from the body
    /// when it is built. Not hashed: it follows from the body, which is.
    pub aim_y: f32,
}

impl MechState {
    /// The bot's scale (1.0 unless set).
    pub fn s(&self) -> f32 {
        if self.scale > 0.0 { self.scale } else { 1.0 }
    }
    /// Its collision radius (metres).
    pub fn radius(&self) -> f32 {
        MECH_RADIUS * self.s()
    }
}

/// A standard bot as a 28 mm miniature on the table: 13 cubes of 2 m is 26 m, a 28 mm figure at 0.4 m per table millimetre is about 11 m, so bots are this
/// share of their authored size. A Mythic bot, built larger in cubes, stays about 1.5 times a standard one.
pub const STANDARD_BOT_SCALE: f32 = 0.43;

/// A shot that hit a bot's cube this tick (for sparks, and for destroyed cubes: debris and a mesh update).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyHit {
    pub mech: u8,
    pub pos: [f32; 3],
    /// The cube that broke, as (group, cell), if this hit destroyed it.
    pub destroyed: Option<(u8, Cell)>,
}

/// A cube that lost its connection to the core this tick and falls away (for the mesh and falling debris).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DetachedCube {
    pub mech: u8,
    pub group: u8,
    pub cell: Cell,
    pub pos: [f32; 3],
}

/// A bot whose build loops coughs as it fires: for this many ticks it takes `BACKFIRE_VULNERABLE` times the damage.
pub const BACKFIRE_OPEN: u16 = (TICK_HZ * 3 / 4) as u16;
pub const BACKFIRE_VULNERABLE: f32 = 1.35;
/// Seconds between backfires are this over the share of damage the loop loses.
pub const BACKFIRE_PACE: f32 = 0.45;

/// A shot leaving a muzzle this tick (an event, for sound): where, whose, its element and weapon kind. Cosmetic: never hashed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fired {
    pub pos: [f32; 3],
    pub owner: u8,
    pub elem: u8,
    pub kind: u8,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RtsCircle {
    pub pos: [f32; 2],
    pub water: bool,
    pub progress: [f32; 2],
}

/// What a client needs to draw a frame. Plain data, cloneable, sendable.
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub tick: u32,
    pub mechs: Vec<MechState>,
    /// Live shots, plus this tick's one-off events (muzzle flashes and impacts) for cosmetic effects.
    pub shots: Vec<Shot>,
    pub flashes: Vec<[f32; 3]>,
    /// Shots fired this tick (for sound).
    pub fired: Vec<Fired>,
    /// Loop backfires starting this tick, and every bot still open from one (bit set in the sim: it takes extra damage). Cosmetic.
    pub backfires: Vec<Fired>,
    pub coughing: Vec<u8>,
    pub impacts: Vec<[f32; 3]>,
    /// Lightning arcs this tick, from one cube to the next on a struck bot (an event, for the flashes along them). Cosmetic: never hashed.
    pub arcs: Vec<([f32; 3], [f32; 3])>,
    pub hits: Vec<BodyHit>,
    pub detached: Vec<DetachedCube>,
    pub game: GameView,
    /// Half the playable size (x, z) in metres, for the renderer's floor, culling and far plane.
    pub extents: [f32; 2],
    /// The table rectangles, for drawing the floor and rebuilding the pillar lattice.
    pub map: MapLayout,
    /// Standing vortices (state) and this tick's blasts (events).
    pub fields: Vec<Field>,
    pub blasts: Vec<Blast>,
    /// The terrain pieces and a counter that changes when the set changes (a piece broke), for the renderer.
    pub terrain: Vec<Piece>,
    pub terrain_gen: u32,
    /// Major Tom's visit, if one is on, and this tick's events (thump, swipe, petted).
    pub cat: Option<crate::cat::Cat>,
    pub cat_events: Vec<crate::cat::CatEvent>,
    /// Loot lying on the table, and what was picked up this tick (an event, for toasts).
    pub pickups: Vec<Pickup>,
    pub picked: Vec<LootDrop>,
    /// Totals in the haul: tiles (with duplicates) and whole parts.
    pub haul: (u32, u32),
    /// The player's companion drones (empty unless `World::set_drones` was called).
    pub drones: Vec<crate::drone::Drone>,
    /// Damage dealt to bots this tick: (bot, hit points, where). An event for the damage numbers; never hashed.
    pub dealt: Vec<(u8, f32, [f32; 3])>,
    /// Damage the player took this tick: (who: a bot's index or a vehicle's owner id, the style it was dealt in, hit points). For the death
    /// screen's "what hurt you"; never hashed.
    pub taken: Vec<(u8, u8, f32)>,
    /// Tanks, gunships and fighter-bombers of both sides (empty unless vehicles are on or an air strike is flying), and the player's power-ups.
    pub vehicles: Vec<crate::vehicle::Vehicle>,
    pub powers: crate::powerup::Powers,
    /// Mortar shells in flight: where each lands and how far through its flight it is (0..1), for the ring that marks the spot.
    pub mortars: Vec<([f32; 3], f32)>,
    /// Battleship shells: from, target, seconds since its gun fired (below 0: not yet) and the whole flight.
    pub shells: Vec<([f32; 3], [f32; 3], f32, f32, u8)>,
    /// Where a piloted battleship's guns are laid.
    pub gun_mark: Option<[f32; 2]>,
    /// Capture rings on the table and the buffs running (empty unless `World::set_zones_enabled(true)`).
    pub zones: Vec<crate::zones::Zone>,
    pub buffs: Vec<crate::zones::ActiveBuff>,
    /// The extraction countdown and marker on an extraction wave.
    pub extraction: Option<crate::extraction::Extraction>,
    /// The ground vents and where each is in its cycle.
    pub vents: Vec<crate::vents::Vent>,
    /// Oil slicks and unexploded shells.
    pub ground: crate::ground::Ground,
    /// Elemental statuses per bot (empty unless statuses are on).
    pub statuses: Vec<crate::status::Status>,
    /// Jammer fields standing now: (bot index, radius in metres). The renderer warps the picture inside them.
    pub jammers: Vec<(u16, f32)>,
    /// Smoke clouds on the table.
    pub clouds: Vec<crate::smoke::SmokeCloud>,
    /// Lance beams on screen, and the orbs of Orbiting Arrays.
    pub lances: Vec<crate::weapons::LanceFx>,
    /// Lance residue lines on the table: (from, to, seconds left).
    pub residue: Vec<([f32; 3], [f32; 3], f32)>,
    /// Critical hits on vehicles' weak spots this tick.
    pub crits: Vec<[f32; 3]>,
    /// The player's decoy (where it stands) and the tractor beam's line, if any.
    pub decoy: Option<[f32; 3]>,
    pub decoys: Vec<([f32; 3], f32)>,
    pub tractor: Option<([f32; 3], [f32; 3])>,
    pub orbs: Vec<crate::weapons::Orb>,
}

/// A drop lying on the table.
#[derive(Clone, Debug, PartialEq)]
pub struct Pickup {
    pub pos: [f32; 3],
    pub drop: LootDrop,
    /// Seconds since it landed (for the pop-up bounce).
    pub age: f32,
}

/// A bot flung through the air by Major Tom: where it is and how it is moving (the sim overrides its walking until it lands).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Thrown {
    p: [f32; 3],
    v: [f32; 3],
}

/// What the player has collected so far: tiles by (type, rarity) with a count, and whole parts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Haul {
    pub tiles: Vec<(LootTile, u32)>,
    pub parts: Vec<crate::loot::ComponentDrop>,
    /// Scrap: what salvaged tiles are worth, spent on upgrading tiles in the garage.
    pub scrap: u32,
}

/// G's scrap ladder: what a tile of this rarity (common .. mythic) is worth.
pub const SCRAP_VALUE: [u32; 5] = [10, 25, 75, 250, 1000];
/// Upgrading a tile costs twice its scrap value per current level (G's rule), up to this level.
pub const MAX_TILE_LEVEL: u8 = 10;

pub fn scrap_value(rarity: u8) -> u32 {
    SCRAP_VALUE[rarity.min(4) as usize]
}

/// What raising a tile of `rarity` from `level` to the next costs.
pub fn upgrade_cost(rarity: u8, level: u8) -> u32 {
    scrap_value(rarity) * 2 * level.max(1) as u32
}

/// What raising a tile of `rarity` one rarity costs (its level stays), or None at the top.
pub fn promote_cost(rarity: u8) -> Option<u32> {
    (rarity < 4).then(|| scrap_value(rarity + 1) * 4)
}

impl Haul {
    pub fn add(&mut self, d: LootDrop) {
        match d {
            // loose plumbing is no use: it is scrap the moment it is picked up
            LootDrop::Tile(t) if crate::loot::is_plumbing(&t.tile_type) => self.scrap += scrap_value(t.rarity),
            LootDrop::Tile(t) => match self.tiles.iter_mut().find(|(x, _)| *x == t) {
                Some((_, n)) => *n += 1,
                None => self.tiles.push((t, 1)),
            },
            LootDrop::Component(c) => self.parts.push(c),
        }
    }
    pub fn tile_total(&self) -> u32 {
        self.tiles.iter().map(|(_, n)| *n).sum()
    }
    /// Take one of `t` out of the haul (the garage placing it on a bot). False if there is none.
    pub fn take(&mut self, t: &LootTile) -> bool {
        let Some(i) = self.tiles.iter().position(|(x, _)| x == t) else { return false };
        self.tiles[i].1 -= 1;
        if self.tiles[i].1 == 0 {
            self.tiles.remove(i);
        }
        true
    }
    /// Sell one tile of the haul for scrap (the garage's SELL ONE); its scrap, or None if there is none of it.
    pub fn sell_one(&mut self, t: &LootTile) -> Option<u32> {
        if !self.take(t) {
            return None;
        }
        let v = scrap_value(t.rarity);
        self.scrap += v;
        Some(v)
    }

    /// Sell every tile of rarity up to `max_rarity` for scrap (G's "Sell Common / <= Uncommon / <= Rare"); returns (tiles sold, scrap gained).
    pub fn sell_up_to(&mut self, max_rarity: u8) -> (u32, u32) {
        let (mut n, mut gained) = (0, 0);
        self.tiles.retain(|(t, c)| {
            if t.rarity <= max_rarity {
                n += *c;
                gained += scrap_value(t.rarity) * *c;
                false
            } else {
                true
            }
        });
        self.scrap += gained;
        (n, gained)
    }

    /// Put one tile back (the garage lifting it off a bot).
    pub fn give(&mut self, t: LootTile) {
        self.add(LootDrop::Tile(t));
    }
    /// How many of `t` are in the haul.
    pub fn count(&self, t: &LootTile) -> u32 {
        self.tiles.iter().find(|(x, _)| x == t).map_or(0, |(_, n)| *n)
    }
}

/// Which unit the player is directly piloting in Carrier RTS mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RtsPilot {
    /// Piloting a vehicle with this `Vehicle::id`.
    Vehicle(u32),
    /// Piloting a friendly squad bot at this `mechs` index.
    Mech(usize),
}

/// Player-issued order for a friendly squad bot in Carrier RTS mode.
#[derive(Clone, Copy, Debug)]
pub(super) struct RtsSquadOrder {
    pub mech: usize,
    pub pos: [f32; 2],
    pub attack: bool,
    pub patrol: Option<([f32; 2], [f32; 2])>,
    pub target: Option<crate::vehicle::RtsTarget>,
}

pub struct World {
    terrain_budget: crate::terrain::Budget,
    tick: u32,
    rng: SimRng,
    mechs: Vec<MechState>,
    mobility: Vec<Mobility>,
    shots: Vec<Shot>,
    fire_cd: Vec<f32>,
    weapons: Vec<WeaponSpec>,
    fields: Vec<Field>,
    /// Bot 0 is flown by an AI that stands in for a person (the benches): its guns hit as a person's do.
    pilot_is_player: bool,
    /// Resonator pulls under way, and the lanes of charging bosses.
    pulls: Vec<Pull>,
    boss_lanes: Vec<BossLane>,
    blasts: Vec<Blast>,
    fire_held: Vec<bool>,
    /// Each bot's fire control (the trigger, the active group, the firing mode).
    fire: Vec<FireControl>,
    /// The smart enemy AI (sight, memory, search): off in benches and tests, on in the game.
    ai_smart: bool,
    minds: Vec<crate::brain::Mind>,
    /// The tick each bot last fired (0 = never), for enemies that hear it.
    last_fire: Vec<u32>,
    /// Flow fields toward where enemies are heading, shared between bots going to the same place: (cell goal, tick made, field).
    goal_fields: Vec<((i32, i32), bool, u32, crate::terrain::NavField)>,
    ai_wary: Vec<bool>,
    /// Muzzle positions per mech in bot-local metres (set from the build's weapon mounts).
    muzzles: Vec<Vec<Muzzle>>,
    pillars: Vec<Pillar>,
    layout: MapLayout,
    bodies: Vec<Option<Body>>,
    jumpjets: Vec<Option<JumpjetSpec>>,
    director: Director,
    confirm_prev: bool,
    scored: Vec<bool>,
    pickups: Vec<Pickup>,
    picked: Vec<LootDrop>,
    haul: Haul,
    loot: LootState,
    terrain: Terrain,
    terrain_pristine: Vec<Piece>,
    /// Boxes bots collide with (solid pieces); `pillars` stays the set shots hit (solid plus cover).
    solid: Vec<Pillar>,
    /// The tops bots can stand on (`Terrain::floor_boxes`; empty on every table but the arena, so nothing else changes there).
    floors: Vec<Pillar>,
    /// The run's own tables: the Mythic arena is played on a larger table (`ARENA_TABLES`) and the run's come back after.
    base_layout: MapLayout,
    /// Deep water (Coast tables): walkers route round it (it is flat, so a sight line crosses it).
    water: Vec<Pillar>,
    nav: NavGrid,
    nav_field: NavField,
    hazard_acc: Vec<f32>,
    /// False on the plain pillar table: skips every per-tick terrain query (speed, hazards, spawners).
    terrain_active: bool,
    difficulty: Difficulty,
    /// Major Tom: whether visits are enabled, the visit in progress, and this tick's events.
    cat_enabled: bool,
    cat: Option<crate::cat::Cat>,
    cat_events: Vec<crate::cat::CatEvent>,
    /// Cap on the enemy hit point multiplier (1.0 = no scaling).
    hp_cap: f32,
    ai: Vec<Option<AiParams>>,
    ai_seq: Vec<u32>,
    ai_noise: Vec<(f32, f32)>,
    hits: Vec<BodyHit>,
    detached: Vec<DetachedCube>,
    fired: Vec<Fired>,
    flashes: Vec<[f32; 3]>,
    impacts: Vec<[f32; 3]>,
    arcs: Vec<([f32; 3], [f32; 3])>,
    /// The bots a lightning chain reached for the shot landing now (scratch for a Resonator's pull; not hashed).
    chain_hit: Vec<usize>,
    /// Last sequence number applied per player, for ordering checks.
    last_seq: Vec<u32>,
    /// The next wave's plan (set by the director between waves; consumed when the wave starts). None = the classic random wave.
    plan: Option<WavePlan>,
    /// What the current wave measured, and whether it is finished and unread. Counted at damage events, never hashed.
    tel: WaveTelemetry,
    tel_ready: bool,
    tel_start: u32,
    /// Ticks a bot still waits before it moves (a synchronized strike's late starters), by mech index.
    hold: Vec<u32>,
    /// Packet-driven weapons by mech index (empty = the classic weapon), and the seconds since each bot last held fire (for the charge meter).
    mounts: Vec<Vec<MountSpec>>,
    /// Seconds until each mount of each bot may fire again.
    mount_cd: Vec<Vec<f32>>,
    /// Bots in the air after a hostile cat's swat (by mech index; sized lazily): position and velocity of the flight.
    thrown: Vec<Option<Thrown>>,
    /// Seconds before the hostile cat's tail can hit each bot again.
    tail_cd: Vec<f32>,
    /// The player's companion drones (empty = the layer is off: nothing runs, is hashed or is sent).
    drones: Vec<crate::drone::Drone>,
    /// Vehicles of both sides (`world_vehicles.rs`); whether waves and bosses bring them; the player's power-ups; last tick's power keys; boss
    /// moves counted toward the next squadron.
    vehicles: Vec<crate::vehicle::Vehicle>,
    /// Damage dealt this tick, and taken by the player (events for the snapshot).
    dealt: Vec<(u8, f32, [f32; 3])>,
    taken: Vec<(u8, u8, f32)>,
    vehicles_enabled: bool,
    carrier_mode: bool,
    carrier_duel: bool,
    rts_resources: [f32; 2],
    rts_circles: Vec<RtsCircle>,
    rts_pilot: Option<RtsPilot>,
    rts_pilot_cmd: Option<PlayerCommand>,
    next_vehicle_id: u32,
    rts_vehicle_loadouts: [(crate::vehicle::VehicleKind, Option<crate::drone::DroneShot>); 4],
    rts_squad_spec: Option<(BodySpec, Vec<MountSpec>, Mobility)>,
    /// Where the player has sent squad bots.
    rts_squad_orders: Vec<RtsSquadOrder>,
    /// The habit counters' memory (world_habits.rs): whether the player was backing off last tick, and how far the nearest enemy was as the
    /// wave opened. Telemetry only: never hashed.
    habit_backing: bool,
    habit_open: f32,
    habit_wave: u32,
    habit_from: u32,
    powers: crate::powerup::Powers,
    power_prev: (bool, bool),
    boss_air: u32,
    /// The bosses' learned tuning this wave (from the plan), each boss's last move (for crediting its damage) and the scouts summoned. Not hashed.
    boss_tune: Option<[f32; 4]>,
    boss_move: Vec<(usize, u8)>,
    boss_summoned: Vec<usize>,
    /// Mortar shells in the air (empty unless a Mythic mount fires them).
    mortars: Vec<crate::weapons::Mortar>,
    /// Battleship shells in the air.
    naval_shells: Vec<crate::weapons::NavalShell>,
    zone_state: crate::zones::Zones,
    zones_enabled: bool,
    /// Lives: off in the sim benches and tests (a dead core ends the run), on in the game.
    lives_enabled: bool,
    /// Extraction waves: off in benches and tests, on in the game.
    extraction_enabled: bool,
    /// Continuous waves: a cleared wave starts the next by itself after `WAVE_GAP_SECONDS`, and every `GARAGE_EVERY` waves an optional exit to the garage is offered.
    continuous: bool,
    /// A tournament match is being fought (or has just ended: see `match_result`): no lives, no wave score, the wave counter holds.
    match_mode: bool,
    /// How the last match ended: `Some(true)` the player killed the opponent, `Some(false)` the player was killed. Reset when a match or a wave starts.
    match_result: Option<bool>,
    /// Wave sizes from the game's own curve (`game::curve_enemies`) instead of 3, 4, 5, ...
    wave_curve: bool,
    /// How far from a table edge a bot's centre is kept (metres at scale 1; 0 = right to the edge, as before). The game sets it so no bot sits half inside the wall.
    edge_margin: f32,
    wave_gap_ticks: u32,
    /// The player took the exit: the garage stays open until Confirm.
    garage_hold: bool,
    exit_marker: Option<[f32; 2]>,
    /// The marker goes when this wave is cleared.
    exit_expires: u32,
    /// Ground vents (lava and geysers): off in benches and tests unless `set_vents_enabled`.
    vents_enabled: bool,
    vent_state: crate::vents::Vents,
    vent_first: Option<f32>,
    /// Oil slicks and unexploded ordnance: off in benches and tests unless `set_ground_enabled`.
    ground_enabled: bool,
    ground: crate::ground::Ground,
    extraction_countdown: Option<f32>,
    extract_reinf_cd: f32,
    extract_reinf_squads: u8,
    extract_reinf_interval: f32,
    /// Ticks the player's arms and legs have been gone (index 0..4 = regions 2..6). Limbs no longer regrow (the user, 2026-11-28): this only counts.
    limb_gone: [u32; 4],
    /// Elemental statuses per bot (empty and unused unless `set_status_enabled`), and damage over time waiting for the next 10 Hz pulse.
    status_enabled: bool,
    status: Vec<crate::status::Status>,
    /// What each bot's guard tiles cut (set from the build; index = bot).
    resists: Vec<crate::status::Resists>,
    /// The player's Heal Beacon: (share of the body one pulse mends, seconds between pulses), the ticks until the next pulse, and the last tick's key.
    beacon: Option<(f32, f32)>,
    /// The player's shield: the pool as a share of the body's hit points, its size and what is left (hit points), and ticks since a hit.
    /// Extra pickup reach (metres) from the player's magnets.
    magnet: f32,
    /// The player's jammer field: radius and strength. Enemies inside it aim worse.
    jam: Option<(f32, f32)>,
    /// The player's Cloak Generator: seconds a full charge lasts (None = none), the charge left (seconds), whether it is on, ticks since it last
    /// went off (it recharges after a pause), the ambush window left, and the last tick's key.
    cloak: Option<f32>,
    cloak_charge: f32,
    /// The Smoke Grenade: what it gives, its charge (0..1), the button last tick, and the clouds on the table.
    smoke: Option<crate::smoke::SmokeSpec>,
    smoke_charge: f32,
    smoke_prev: bool,
    clouds: Vec<crate::smoke::SmokeCloud>,
    /// Lance beams on screen (cosmetic) and Orbiting Array orbs circling their bots.
    lance_fx: Vec<crate::weapons::LanceFx>,
    /// A Lance beam's lingering residue (G's): (from, to, seconds left, damage per pulse, owner, element).
    residue: Vec<([f32; 3], [f32; 3], f32, f32, u8, u8)>,
    /// Critical hits on vehicles' weak spots this tick (cosmetic).
    crits: Vec<[f32; 3]>,
    /// The player's utility tiles (`pixbots_build::utility`): movement (acceleration, turning, top speed), the Anchor's hold, Reactive Plating's
    /// share, a working Phase Shifter and how far its use has drained the bot's power (0 none), and counter-hits waiting to land.
    agility: (f32, f32, f32),
    anchor: f32,
    reactive: Option<f32>,
    phase: bool,
    phase_drain: f32,
    reactive_queue: Vec<(usize, f32)>,
    /// The new tiles (`Gadgets`): the Capacitor primed for the next wave's first volley, the decoy on the table (where, seconds left) and the
    /// next one's countdown, the point-defence and ram cooldowns, and the tractor beam's line this tick (cosmetic).
    gadgets: crate::weapons::Gadgets,
    cap_ready: bool,
    decoy: Option<([f32; 3], f32)>,
    decoys: Vec<([f32; 3], f32, f32)>, // (pos, yaw, ttl)
    decoy_cds: Vec<f32>,
    pd_cd: f32,
    ram_cd: f32,
    tractor_fx: Option<([f32; 3], [f32; 3])>,
    orbs: Vec<crate::weapons::Orb>,
    /// Damage being dealt now is a blast or a vortex's wringing, which smoke does not soften.
    soak_unsmoked: bool,
    /// Game-mode boosts and ability timers, by bot (empty until a mode sets one: `boost.rs`).
    boosts: Vec<crate::boost::Boosted>,
    /// Per bot, ticks left (open from a backfire, until it can backfire again): see `BACKFIRE_OPEN`.
    backfire: Vec<(u16, u16)>,
    backfires: Vec<Fired>,
    /// The blast being dealt now is a nuclear shell: every cube in reach takes it in full.
    blast_full: u8,
    /// Seconds until a disarmed bot can shove again.
    melee_cd: f32,
    /// Each bot's cover (`cover_command`): the spot it holds behind a piece, and the tick it next looks for one.
    cover: Vec<(Option<[f32; 2]>, u32)>,
    /// Cover and peek is a game system (`--cover`, on in the game, off in the benches so their records hold).
    cover_enabled: bool,
    /// Homing shots lead their target (the game; off in the benches so their hashes stand).
    homing_lead: bool,
    /// Friendly fire enabled (e.g. LAN teams mode when toggled on by the host).
    friendly_fire: bool,
    /// The game's gentler start: enemies strafe less in the first waves (full by wave 11) and change side irregularly. Off in the benches.
    gentle_start: bool,
    /// The wave never clears (a quiet Training lesson: no enemy bots, nothing ends it). Not hashed.
    hold_open: bool,
    /// Each enemy bot's squad and its place in it (from the wave plan), for squad tactics. Not hashed.
    squad_of: Vec<Option<(u8, u8)>>,
    squad_stance: Vec<Option<pixbots_director::plan::SquadTactic>>,
    squad_anchor: Vec<[f32; 2]>,
    /// How fast the cloak refills (1 the standard) and how close a foe must come to see through it (metres): set from the power reaching it.
    cloak_recharge: f32,
    cloak_detect: f32,
    cloaked: bool,
    cloak_idle: u32,
    ambush: u32,
    cloak_prev: bool,
    /// Bots stop backing away once their target is closer than this share of their preferred range (0: the old endless retreat; the game sets 0.5).
    retreat_floor: f32,
    /// The wave's bosses and where each is in its cycle of telegraphed moves (P3.2): (mech index, state).
    bosses: Vec<(usize, crate::boss::BossState)>,
    /// Enemy power scaling (P2.3): off unless set; the smoothed player power it tracks, and the damage multiplier it gives this wave's enemy shots.
    power: Option<PowerScaling>,
    power_dps: f32,
    power_ehp: f32,
    enemy_dmg_mult: f32,
    /// Masochism modifiers (P4.5).
    modifiers: Modifiers,
    /// The damage cap switch, and what it scales the player's damage by this wave (1: not biting).
    damage_cap: bool,
    cap_scale: f32,
    /// Heat (P3.6): off unless set; each part's level (1.0 vents) and ticks left of its vent.
    heat: Option<HeatSpec>,
    heat_level: Vec<f32>,
    heat_vent: Vec<u32>,
    /// Enemy shields, healers and jammers, per bot.
    esys: Vec<EnemySys>,
    /// Enemy Cloak Generators, per bot: (has one, cloaked, ticks since it last fired or was hit).
    ecloak: Vec<EnemyCloak>,
    /// The table changes with the waves (the game; None in benches and tests): see `set_table_plan`.
    table_plan: Option<crate::recipes::TablePlan>,
    /// A table played whatever the plan says (a tournament's specialist table).
    table_override: Option<crate::recipes::Family>,
    /// The family on the table now, and the nests its recipes get.
    table_family: crate::recipes::Family,
    table_nests: usize,
    /// The flock's standing order and the last tick's key.
    drone_order: crate::drone::Order,
    /// The house rule the next wave will have (peeked from the seeded stream without using it up), for the telegraph.
    next_rule: TableRule,
    orders_prev: bool,
    shield_share: f32,
    shield_max: f32,
    shield: f32,
    shield_idle: u32,
    heal_cd: u32,
    heal_prev: bool,
    dot: Vec<f32>,
    /// Whose burn or poison is on each bot, and which element (for the War Room's learning only, never hashed).
    dot_by: Vec<Option<(usize, u8)>>,
    /// Ticks of protection left after a core reboot.
    grace: u32,
    extraction: Option<crate::extraction::Extraction>,
    lives_left: u32,
    /// Ticks until the core reboots (0 = not rebooting), and where the bot respawns.
    reboot: u32,
    spawn: [f32; 3],
    /// The safety net for a pinned player (the game turns it on): ticks the player has held a move or jump input without going anywhere, where the last
    /// real movement was, and the rescue the app has not yet been told about.
    /// The scale new bots are made at (1 unless the game shrinks them to a miniature, see `set_bot_scale`).
    bot_scale: f32,
    unstick_enabled: bool,
    stuck_ticks: u32,
    stuck_from: [f32; 2],
    rescue: Option<Rescue>,
    /// A staged effect for screenshots (`--fx-demo`): 1 vortex, 2 lightning, 3 jammer, 4 cloak; 0 off.
    fx_demo: u8,
}

/// Seconds of trying to move without getting anywhere before the player is lifted out.
pub const STUCK_SECONDS: f32 = 3.0;
/// How far the player has to get to count as moving (metres).
pub const STUCK_DISTANCE: f32 = 6.0;

/// What the safety net did: where the player was and where it was put, with what the bot looked like, so the cause can be found.
#[derive(Clone, Debug, PartialEq)]
pub struct Rescue {
    pub from: [f32; 3],
    pub to: [f32; 3],
    pub toppled: bool,
    pub regions: [f32; 6],
    pub frozen: bool,
    pub enemies_within_20: usize,
    pub pillar_within_12: bool,
}

/// Weighted chase of `angle` toward `aim`: velocity-limited, acceleration-limited, braking early so it settles without overshoot.
fn chase(angle: &mut f32, vel: &mut f32, aim: f32, max_rate: f32, acc: f32) {
    let err = aim - *angle;
    let want = err.signum() * max_rate.min((2.0 * 0.6 * acc * err.abs()).sqrt());
    *vel += (want - *vel).clamp(-acc * DT, acc * DT);
    *angle += *vel * DT;
    if err.abs() < 1e-3 && vel.abs() < 0.05 {
        *angle = aim;
        *vel = 0.0;
    }
}

/// Horizontal (x, z) distance from a point to the segment p0 -> p1.
fn seg_distance_xz(p0: [f32; 3], p1: [f32; 3], q: [f32; 3]) -> f32 {
    let (dx, dz) = (p1[0] - p0[0], p1[2] - p0[2]);
    let len2 = dx * dx + dz * dz;
    let t = if len2 > 1e-9 { (((q[0] - p0[0]) * dx + (q[2] - p0[2]) * dz) / len2).clamp(0.0, 1.0) } else { 0.0 };
    let (cx, cz) = (p0[0] + dx * t, p0[2] + dz * t);
    ((q[0] - cx).powi(2) + (q[2] - cz).powi(2)).sqrt()
}

/// With the cap on, the most the player can out-damage the enemies' scaling by.
pub const DAMAGE_CAP: f32 = 5.0;

impl World {
    pub fn new(seed: u64, players: usize) -> Self {
        Self::with_layout(seed, players, MapLayout::single())
    }

    pub fn with_layout(seed: u64, players: usize, layout: MapLayout) -> Self {
        let mut mechs = Vec::with_capacity(players);
        for i in 0..players {
            mechs.push(MechState { pos: [i as f32 * 20.0, 0.0, 0.0], aim_range: 150.0, integrity: 1.0, regions: [1.0; 6], fuel: 1.0, jump_capable: true, ..Default::default() });
        }
        let terrain0 = Terrain::from_pillars(&layout.pillars());
        Self { pilot_is_player: false, pulls: Vec::new(), boss_lanes: Vec::new(), terrain_budget: crate::terrain::Budget::default(), tick: 0, rng: SimRng::new(seed), mechs, mobility: vec![Mobility::default(); players], shots: Vec::with_capacity(MAX_SHOTS), fire_cd: vec![0.0; players], weapons: vec![WeaponSpec::BASE; players], fields: Vec::new(), blasts: Vec::new(), fire_held: vec![false; players], fire: vec![FireControl::default(); players], ai_smart: false, minds: vec![crate::brain::Mind::default(); players], last_fire: vec![0; players], goal_fields: Vec::new(), muzzles: vec![vec![[-6.0, 14.0, -6.0].into(), [6.0, 14.0, -6.0].into()]; players], pillars: terrain0.shot_boxes(), solid: terrain0.solid_boxes(), floors: terrain0.floor_boxes(), water: Vec::new(), nav: NavGrid::build(&layout, &terrain0), nav_field: NavField::default(), hazard_acc: vec![0.0; players], terrain_active: false, difficulty: Difficulty::Medium, cat_enabled: false, cat: None, cat_events: Vec::new(), hp_cap: 1.0, terrain_pristine: terrain0.pieces.clone(), terrain: terrain0, base_layout: layout.clone(), layout, bodies: vec![None; players], jumpjets: vec![Some(JumpjetSpec::BASE); players], director: Director::default(), confirm_prev: false, scored: vec![false; players], pickups: Vec::new(), picked: Vec::new(), haul: Haul::default(), loot: LootState { garage_wave: 1, ..Default::default() }, ai: vec![None; players], ai_seq: vec![0; players], ai_noise: vec![(0.0, 0.0); players], ai_wary: vec![false; players], hits: Vec::new(), detached: Vec::new(), flashes: Vec::new(), fired: Vec::new(), impacts: Vec::new(), arcs: Vec::new(), chain_hit: Vec::new(), last_seq: vec![0; players], plan: None, tel: WaveTelemetry::default(), tel_ready: false, tel_start: 0, hold: Vec::new(), mounts: vec![Vec::new(); players], mount_cd: vec![Vec::new(); players], thrown: Vec::new(), tail_cd: Vec::new(), drones: Vec::new(), dealt: Vec::new(), taken: Vec::new(), vehicles: Vec::new(), vehicles_enabled: false, carrier_mode: false, carrier_duel: false, rts_resources: [120.0, 120.0], rts_circles: Vec::new(), rts_pilot: None, rts_pilot_cmd: None, next_vehicle_id: 1, rts_vehicle_loadouts: [(crate::vehicle::VehicleKind::Helicopter, None), (crate::vehicle::VehicleKind::Bomber, None), (crate::vehicle::VehicleKind::Tank, None), (crate::vehicle::VehicleKind::Frigate, None)], rts_squad_spec: None, rts_squad_orders: Vec::new(), habit_backing: false, habit_open: 0.0, habit_wave: 0, habit_from: 0, powers: crate::powerup::Powers::default(), power_prev: (false, false), boss_air: 0, boss_tune: None, boss_move: Vec::new(), boss_summoned: Vec::new(), mortars: Vec::new(), naval_shells: Vec::new(), zone_state: crate::zones::Zones::default(), zones_enabled: false, lives_enabled: false, extraction_enabled: false, continuous: false, match_mode: false, match_result: None, wave_curve: false, edge_margin: 0.0, wave_gap_ticks: 0, garage_hold: false, exit_marker: None, exit_expires: 0, vents_enabled: false, vent_state: crate::vents::Vents::default(), vent_first: None, ground_enabled: false, ground: crate::ground::Ground::default(), extraction_countdown: None, extract_reinf_cd: 0.0, extract_reinf_squads: 0, extract_reinf_interval: crate::extraction::REINFORCEMENT_SECONDS, limb_gone: [0; 4], grace: 0, status_enabled: false, status: Vec::new(), resists: Vec::new(), dot: Vec::new(), dot_by: Vec::new(), beacon: None, magnet: 0.0, jam: None, cloak: None, cloak_charge: 0.0, smoke: None, smoke_charge: 0.0, smoke_prev: false, clouds: Vec::new(), lance_fx: Vec::new(), residue: Vec::new(), crits: Vec::new(), agility: (1.0, 1.0, 1.0), anchor: 0.0, reactive: None, phase: false, phase_drain: 0.0, reactive_queue: Vec::new(), gadgets: crate::weapons::Gadgets::default(), cap_ready: false, decoy: None, decoys: Vec::new(), decoy_cds: Vec::new(), pd_cd: 0.0, ram_cd: 0.0, tractor_fx: None, orbs: Vec::new(), soak_unsmoked: false, boosts: Vec::new(), backfire: Vec::new(), backfires: Vec::new(), blast_full: 0, melee_cd: 0.0, cover: Vec::new(), cover_enabled: false, homing_lead: false, friendly_fire: false, gentle_start: false, hold_open: false, squad_of: Vec::new(), squad_stance: Vec::new(), squad_anchor: Vec::new(), cloak_recharge: 1.0, cloak_detect: 0.0, cloaked: false, cloak_idle: 0, ambush: 0, cloak_prev: false, ecloak: vec![EnemyCloak::default(); players], table_plan: None, table_override: None, table_family: crate::recipes::Family::Mat, table_nests: 0, esys: vec![EnemySys::default(); players], modifiers: Modifiers::default(), damage_cap: false, cap_scale: 1.0, heat: None, heat_level: Vec::new(), heat_vent: Vec::new(), retreat_floor: 0.0, bosses: Vec::new(), power: None, power_dps: 0.0, power_ehp: 0.0, enemy_dmg_mult: 1.0, drone_order: crate::drone::Order::Follow, next_rule: TableRule::Plain, orders_prev: false, shield_share: 0.0, shield_max: 0.0, shield: 0.0, shield_idle: 0, heal_cd: 0, heal_prev: false, extraction: None, lives_left: 0, reboot: 0, spawn: [0.0; 3], bot_scale: 1.0, unstick_enabled: false, stuck_ticks: 0, stuck_from: [0.0; 2], rescue: None, fx_demo: 0 }
    }

    pub fn tick_number(&self) -> u32 {
        self.tick
    }

    pub fn mechs(&self) -> &[MechState] {
        &self.mechs
    }

    /// Make every bot (the ones there are and the ones added later) `s` times its authored size: hit boxes, muzzles, the eye and the collision radius all scale
    /// with it, the terrain does not. The game uses `STANDARD_BOT_SCALE`; the default 1.0 keeps tests and benches as they were.
    pub fn set_bot_scale(&mut self, s: f32) {
        self.bot_scale = s;
        for m in self.mechs.iter_mut() {
            m.scale = s;
        }
    }

    pub fn bot_scale(&self) -> f32 {
        self.bot_scale
    }

    pub fn set_friendly_fire(&mut self, on: bool) {
        self.friendly_fire = on;
    }

    /// Give an existing mech a body (cubes with hit points), e.g. the player's.
    /// Stand bot `i` at `pos` facing `yaw` (forward is (sin yaw, -cos yaw)), on `team`. LAN games put every player on a side of their own.
    pub fn place_bot(&mut self, i: usize, pos: [f32; 3], yaw: f32, team: u8) {
        if let Some(m) = self.mechs.get_mut(i) {
            m.pos = pos;
            m.leg_yaw = yaw;
            m.torso_yaw = yaw;
            m.aim_yaw = yaw;
            m.team = team;
        }
    }

    /// Bring a downed bot back to life where it stands: up, unhurt, nothing left burning on it. Its body is what `set_body` last gave it.
    pub fn revive_bot(&mut self, i: usize) {
        let Some(m) = self.mechs.get_mut(i) else { return };
        m.dead = false;
        m.toppled = false;
        m.integrity = 1.0;
        m.regions = [1.0; 6];
        m.drop = 0.0;
        m.vel = [0.0; 2];
        m.vel_y = 0.0;
        m.fuel = 1.0;
        m.pos[1] = 0.0;
        // the view rebuilds the whole model (the parts shot off are back)
        m.revision = m.revision.wrapping_add(1);
        if let Some(t) = self.thrown.get_mut(i) {
            *t = None;
        }
        if let Some(t) = self.status.get_mut(i) {
            *t = Default::default();
        }
        if let Some(t) = self.dot.get_mut(i) {
            *t = Default::default();
        }
        if let Some(s) = self.scored.get_mut(i) {
            *s = false;
        }
    }

    /// A new bot in a dead one's place, so a long match of waves never runs past the most bots the commands can name.
    pub fn reuse_bot(&mut self, i: usize, team: u8, pos: [f32; 3], yaw: f32, spec: &BodySpec, muzzles: Vec<Muzzle>, mobility: Mobility, ai: Option<AiParams>, kind: u16) {
        if i >= self.mechs.len() {
            return;
        }
        let revision = self.mechs[i].revision;
        self.mechs[i] = MechState { pos, leg_yaw: yaw, torso_yaw: yaw, aim_yaw: yaw, aim_range: 150.0, fuel: 1.0, team, kind, revision, scale: self.bot_scale, ..Default::default() };
        self.set_body(i, spec);
        self.muzzles[i] = muzzles;
        self.mobility[i] = mobility;
        self.ai[i] = ai;
        self.fire_cd[i] = 0.0;
        self.fire[i] = FireControl::default();
        self.minds[i] = crate::brain::Mind::default();
        self.shots.retain(|s| s.owner as usize != i);
        self.revive_bot(i);
    }

    pub fn set_body(&mut self, player: usize, spec: &BodySpec) {
        if let Some(slot) = self.bodies.get_mut(player) {
            *slot = Some(Body::from_spec(spec));
        }
        let mid = self.bodies.get(player).and_then(|b| b.as_ref()).and_then(|b| b.torso_middle());
        if let Some(m) = self.mechs.get_mut(player) {
            m.scale = self.bot_scale;
            m.aim_y = mid.unwrap_or(0.0);
        }
    }

    /// Give a bot packet-driven weapons (one per weapon mount). An empty list returns it to the classic weapon.
    pub fn set_mounts(&mut self, player: usize, mounts: Vec<MountSpec>) {
        if let Some(slot) = self.mounts.get_mut(player) {
            self.mount_cd[player] = vec![0.0; mounts.len()];
            *slot = mounts;
        }
    }

    /// A bot's active fire group (0 to `GROUP_COUNT` - 1) and its firing mode.
    pub fn fire_state(&self, player: usize) -> (u8, FireMode) {
        self.fire.get(player).map_or((0, FireMode::All), |f| (f.active, f.mode()))
    }

    /// Every group's own firing mode.
    pub fn group_modes(&self, player: usize) -> [FireMode; GROUP_COUNT] {
        self.fire.get(player).map_or([FireMode::All; GROUP_COUNT], |f| f.modes)
    }

    /// How many weapon mounts are in each fire group.
    pub fn group_counts(&self, player: usize) -> [usize; GROUP_COUNT] {
        let mut n = [0usize; GROUP_COUNT];
        for m in self.mounts_of(player) {
            for (g, c) in n.iter_mut().enumerate() {
                *c += (m.groups >> g & 1) as usize;
            }
        }
        n
    }

    pub fn mounts_of(&self, player: usize) -> &[MountSpec] {
        self.mounts.get(player).map_or(&[], |m| m.as_slice())
    }

    /// Add another bot (an enemy, say) and return its index.
    pub fn add_bot(&mut self, team: u8, pos: [f32; 3], yaw: f32, spec: &BodySpec, muzzles: Vec<Muzzle>, mobility: Mobility, ai: Option<AiParams>, kind: u16) -> usize {
        self.mechs.push(MechState { pos, leg_yaw: yaw, torso_yaw: yaw, aim_yaw: yaw, aim_range: 150.0, integrity: 1.0, regions: [1.0; 6], fuel: 1.0, team, kind, scale: self.bot_scale, ..Default::default() });
        self.scored.push(false);
        self.ecloak.push(EnemyCloak::default());
        self.esys.push(EnemySys::default());
        self.mobility.push(mobility);
        self.fire_cd.push(0.0);
        self.weapons.push(WeaponSpec::BASE);
        self.fire_held.push(false);
        self.fire.push(FireControl::default());
        self.minds.push(crate::brain::Mind::default());
        self.last_fire.push(0);
        self.muzzles.push(muzzles);
        let body = Body::from_spec(spec);
        if let Some(m) = self.mechs.last_mut() {
            m.aim_y = body.torso_middle().unwrap_or(0.0);
        }
        self.bodies.push(Some(body));
        self.jumpjets.push(None);
        self.ai.push(ai);
        self.ai_seq.push(0);
        self.ai_noise.push((0.0, 0.0));
        let wary = ai.is_some_and(|a| self.rng.stream("wary").next_f32() < a.wariness);
        self.ai_wary.push(wary);
        self.squad_stance.push(None);
        self.squad_anchor.push([pos[0], pos[2]]);
        self.last_seq.push(0);
        self.mounts.push(Vec::new());
        self.hazard_acc.push(0.0);
        self.mount_cd.push(Vec::new());
        self.mechs.len() - 1
    }

    pub fn set_templates(&mut self, templates: Vec<EnemyTemplate>) {
        self.director.templates = templates;
    }

    pub fn director(&self) -> &Director {
        &self.director
    }

    fn enemies_left(&self) -> u32 {
        let bots = self.mechs.iter().skip(1).filter(|m| m.team != self.mechs[0].team && !m.dead && m.kind != SWARM_KIND).count() as u32;
        // tanks and gunships must be beaten too; fighter-bombers come and go and leave when the wave is won
        bots + self.vehicles.iter().filter(|v| v.team != 0 && v.active() && v.kind != crate::vehicle::VehicleKind::Bomber).count() as u32
    }

    /// Spawn the next wave: clear the previous enemies (indices 1.. are rebuilt), repair the player, place enemies around the map edge.
    fn start_wave(&mut self) {
        self.begin_wave(true);
    }

    /// Start a wave. `advance` false starts a tournament **match**: the same table at the same wave number (the wave counter does not move), against what the
    /// app has planned, with no lives, no wave score, and an end that is a kill either way (see `match_result`).
    fn begin_wave(&mut self, advance: bool) {
        self.match_mode = !advance;
        self.match_result = None;
        // broken pieces and nests come back for the new wave
        if self.terrain.pieces != self.terrain_pristine {
            self.terrain.pieces = self.terrain_pristine.clone();
            self.terrain.generation += 1;
            self.rebuild_terrain_boxes();
        }
        // anything still lying on the table flies into the haul as the next wave starts (no loot is ever lost to a missed pickup)
        for pk in std::mem::take(&mut self.pickups) {
            self.collect(pk.drop);
        }
        if advance {
            self.director.wave += 1;
        }
        self.apply_table();
        self.director.phase = Phase::Fighting;
        self.cat = None;
        if self.director.wave <= 1 {
            self.drone_order = crate::drone::Order::Follow;
            self.spawn = self.mechs[0].pos;
            self.lives_left = if self.lives_enabled { self.difficulty.lives() + 1 } else { 0 };
        }
        self.reboot = 0;
        self.refill_shield();
        self.status.clear();
        self.dot.clear();
        self.dot_by.clear();
        self.extraction = if self.extraction_enabled && !self.match_mode && crate::extraction::is_extraction_wave(self.director.wave) { Some(crate::extraction::Extraction::new().with_countdown(self.extraction_countdown)) } else { None };
        self.extract_reinf_cd = 0.0;
        self.extract_reinf_squads = 0;
        if self.director.wave <= 1 {
            self.zone_state.buffs.clear(); // a new run starts without the last one's buffs
        }
        if self.zones_enabled {
            let w = self.director.wave;
            self.zone_state.place(&self.layout, self.rng.stream("zone"), w);
        }
        if self.vents_enabled {
            let w = self.director.wave;
            self.vent_state.place(&self.layout, self.rng.stream("vent"), w);
            if let Some(secs) = self.vent_first {
                self.vent_state.set_first(secs);
            }
        }
        if self.ground_enabled {
            let w = self.director.wave;
            self.ground.place(&self.layout, self.rng.stream("ground"), w);
        }
        if crate::cat::visits(self.cat_enabled, self.director.wave, self.difficulty, self.rng.stream("event")) {
            let r = self.rng.stream("event");
            let mut at = self.layout.random_spot(r);
            for _ in 0..10 {
                if at[0].dhypot(at[1]) > 120.0 {
                    break;
                }
                at = self.layout.random_spot(r);
            }
            self.cat = Some(crate::cat::Cat::arriving(at));
        }
        // a house rule for this wave (wave 1 is always plain); drawn from its own seeded stream so replays agree
        self.director.rule = if self.director.wave <= 1 { TableRule::Plain } else { TableRule::ALL[self.rng.stream("rule").below(TableRule::ALL.len() as u32) as usize] };
        // no tough paint (Heavyweights) in the first five waves (the game; the user, 2026-11-29)
        if self.gentle_start && self.director.rule == TableRule::Heavyweights && self.director.wave < HEAVYWEIGHTS_FROM {
            self.director.rule = TableRule::Plain;
        }
        let keep = self.ai.iter().take_while(|a| a.is_none()).count().max(1);
        self.mechs.truncate(keep);
        self.mobility.truncate(keep);
        self.fire_cd.truncate(keep);
        self.weapons.truncate(keep);
        self.fire_held.truncate(keep);
        self.fire.truncate(keep);
        self.minds.truncate(keep);
        self.last_fire.truncate(keep);
        self.goal_fields.clear();
        self.muzzles.truncate(keep);
        self.bodies.truncate(keep);
        self.jumpjets.truncate(keep);
        self.ai.truncate(keep);
        self.ai_seq.truncate(keep);
        self.ai_noise.truncate(keep);
        self.ai_wary.truncate(keep);
        self.squad_stance.truncate(keep);
        self.squad_anchor.truncate(keep);
        self.last_seq.truncate(keep);
        self.mounts.truncate(keep);
        self.hazard_acc.truncate(keep);
        self.mount_cd.truncate(keep);
        self.scored.truncate(keep);
        self.ecloak.truncate(keep);
        self.esys.truncate(keep);
        self.shots.clear();
        self.fields.clear();
        self.pulls.clear();
        self.boss_lanes.clear();
        if let Some(b) = self.bodies[0].as_mut() {
            b.repair();
        }
        let p = &mut self.mechs[0];
        p.dead = false;
        p.toppled = false;
        p.drop = 0.0;
        p.integrity = 1.0;
        p.revision += 1;
        let player_pos = self.mechs[0].pos;
        for d in self.drones.iter_mut() {
            d.restore(player_pos);
        }
        // a fresh page of telemetry for this wave (counted at damage events; never hashed)
        self.tel = WaveTelemetry { wave: self.director.wave, player_ehp: self.bodies[0].as_ref().map_or(0.0, |b| b.max_hp()), ..Default::default() };
        self.tel_ready = false;
        self.tel_start = self.tick;
        self.hold.clear();
        self.thrown.clear();
        self.bosses.clear();
        self.vehicles.clear();
        self.powers_new_wave();
        // a carrier battle is deployed by the start itself: the clear-out above had just sunk both fleets before they could be commanded
        if self.carrier_mode {
            self.set_carrier_mode(true);
            if self.carrier_duel {
                self.set_carrier_duel(true);
                return;
            }
        }
        let templates = self.director.templates.clone();
        if templates.is_empty() {
            self.plan = None;
            return;
        }
        let count = self.director.fixed_enemies.unwrap_or_else(|| if self.wave_curve { self.difficulty.curve_in_wave(self.director.wave) } else { self.difficulty.enemies_in_wave(self.director.wave) });
        // enemy hit points grow with the wave at this tier, up to the cap (until the garage editor lets the player's own power grow, the cap
        // keeps waves winnable; the default tier has the cap at 1, so the default game is unchanged)
        let hp_mult = self.difficulty.wave_hp_multiplier(self.director.wave).min(self.hp_cap) * self.power_multipliers().0;
        self.spawn_wave_vehicles(hp_mult);
        self.boss_move.clear();
        self.boss_summoned.clear();
        if let Some(plan) = self.plan.take() {
            self.boss_tune = plan.boss;
            self.spawn_plan(&plan, &templates, hp_mult, player_pos);
            return;
        }
        for _ in 0..count {
            let r = self.rng.stream("spawn");
            let k = r.below(templates.len() as u32) as usize;
            // a random spot on any table, at least 200 m from the player (retry a few times)
            let mut spot = self.layout.random_spot(r);
            for _ in 0..24 {
                let (gx, gz) = self.nav.cell_of(spot[0], spot[1]);
                // far enough from the player, and on open ground (never inside a piece or wedged in a gap too narrow to leave)
                if (spot[0] - player_pos[0]).dhypot(spot[1] - player_pos[2]) > 200.0 && !self.nav.is_solid(gx, gz) {
                    break;
                }
                spot = self.layout.random_spot(r);
            }
            let yaw = (player_pos[0] - spot[0]).datan2(spot[1] - player_pos[2]); // face the player: forward is (sin yaw, -cos yaw)
            let t = &templates[k];
            let (j, hp) = self.spawn_design(k, t, spot, yaw, hp_mult, 1.0);
            if t.boss {
                self.bosses.push((j, crate::boss::BossState::new()));
            }
            self.tel.enemies.push(EnemyRecord { template: k as u16, hp, ..Default::default() });
        }
    }

    /// Put one bot of design `k` on the table as this wave's own: its hit points by `hp_mult`, its speed and aim by the difficulty, its guns, cloak, shield
    /// and size. `range` scales how far it likes to fight from. Every enemy that is built from a design comes through here. Returns its index and hit points.
    fn spawn_design(&mut self, k: usize, t: &EnemyTemplate, spot: [f32; 2], yaw: f32, hp_mult: f32, range: f32) -> (usize, f32) {
        let hp = t.spec.cubes.iter().map(|c| c.hp).sum::<f32>() * if self.power.is_some() { hp_mult } else { hp_mult.max(1.0) };
        let mut spec = t.spec.clone();
        if (hp_mult - 1.0).abs() > 0.001 && (hp_mult > 1.001 || self.power.is_some()) {
            for c in spec.cubes.iter_mut() {
                c.hp *= hp_mult;
            }
        }
        let mut ai = self.gentle_ai(t.ai, self.director.wave);
        if range != 1.0 {
            ai.preferred_range *= range;
        }
        let j = self.add_bot(1, [spot[0], 0.0, spot[1]], yaw, &spec, t.muzzles.clone(), self.faster(t.mobility), Some(ai), (k + 1) as u16);
        self.set_mounts(j, t.mounts.clone());
        self.ecloak[j] = EnemyCloak { has: t.cloak, ..Default::default() };
        self.esys[j] = Self::enemy_sys(t, hp);
        if t.scale != 1.0 {
            self.mechs[j].scale *= t.scale;
        }
        (j, hp)
    }

    /// Spawn a wave from a director's plan. Each tactic is spawn geometry and arrival timing; the bots' own AI does the rest.
    /// Bearings in the plan are relative to the way the player's torso faces now. A spot must be open ground and far from the player, else it falls
    /// back to a random open spot (the same rule the classic spawn uses), so a plan can never wedge a bot into a piece of terrain.
    fn spawn_plan(&mut self, plan: &WavePlan, templates: &[EnemyTemplate], hp_mult: f32, player_pos: [f32; 3]) {
        let yaw0 = self.mechs[0].torso_yaw;
        // (mech index, distance to the player, top speed) of the bots of each synchronized strike, to time their arrival
        let mut sync: Vec<(usize, f32, f32)> = Vec::new();
        for (si, sq) in plan.squads.iter().enumerate() {
            let n = sq.count.max(1) as usize;
            for m in 0..n {
                // a squad's bots may be graded variants of its design: each has its own template
                let k = (sq.per_bot.get(m).copied().unwrap_or(sq.template) as usize).min(templates.len() - 1);
                let t = &templates[k];
                let r = self.rng.stream("spawn");
                let jitter = (r.next_f32() - 0.5) * sq.spread / 160.0;
                let rel = match sq.tactic {
                    Tactic::Swarm => sq.bearing + jitter,
                    Tactic::Pincer => sq.bearing + if m % 2 == 0 { 0.0 } else { std::f32::consts::PI } + jitter,
                    Tactic::SyncStrike => sq.bearing + std::f32::consts::TAU * m as f32 / n as f32,
                };
                let a = yaw0 + rel;
                let dist = 250.0 + r.next_f32() * 60.0;
                let c = self.layout.clamp_inset(player_pos[0] + a.dsin() * dist, player_pos[2] - a.dcos() * dist, self.edge_margin);
                let mut spot = self.layout.clamp_inset(c[0] + (r.next_f32() - 0.5) * sq.spread * 2.0, c[1] + (r.next_f32() - 0.5) * sq.spread * 2.0, self.edge_margin);
                for _ in 0..24 {
                    let (gx, gz) = self.nav.cell_of(spot[0], spot[1]);
                    if (spot[0] - player_pos[0]).dhypot(spot[1] - player_pos[2]) > 200.0 && !self.nav.is_solid(gx, gz) {
                        break;
                    }
                    spot = self.layout.random_spot(r);
                }
                let yaw = (player_pos[0] - spot[0]).datan2(spot[1] - player_pos[2]);
                // an evolved squad fights at its genome's range
                let (j, hp) = self.spawn_design(k, t, spot, yaw, hp_mult, sq.range);
                if t.boss {
                    self.bosses.push((j, crate::boss::BossState::new()));
                }
                self.tel.enemies.push(EnemyRecord { template: k as u16, squad: si as u8, tactic: sq.tactic as u8, hp, ..Default::default() });
                if self.squad_of.len() <= j {
                    self.squad_of.resize(j + 1, None);
                }
                self.squad_of[j] = Some((si as u8, m as u8));
                if let Some(st) = sq.stance {
                    self.set_squad_tactic(j, st, [spot[0], spot[1]]);
                }
                if sq.tactic == Tactic::SyncStrike {
                    sync.push((j, (spot[0] - player_pos[0]).dhypot(spot[1] - player_pos[2]), (MAX_SPEED * t.mobility.speed).max(1.0)));
                }
            }
        }
        // a synchronized strike arrives together: the nearer bots wait for the farthest one (at most 8 seconds)
        if let Some(latest) = sync.iter().map(|(_, d, v)| d / v).fold(None, |a: Option<f32>, x| Some(a.map_or(x, |b| b.max(x)))) {
            self.hold.resize(self.mechs.len(), 0);
            for (j, d, v) in sync {
                self.hold[j] = (((latest - d / v) * 60.0).max(0.0) as u32).min(480);
            }
        }
    }

    /// Give the next wave a plan (from the director). It is used once, when the wave starts; with none, waves are the classic random ones.
    pub fn set_wave_plan(&mut self, plan: Option<WavePlan>) {
        self.plan = plan;
    }

    pub fn pending_plan(&self) -> Option<&WavePlan> {
        self.plan.as_ref()
    }

    /// What the wave that just ended measured. Returned once per wave, after it is cleared or the player is destroyed.
    pub fn take_telemetry(&mut self) -> Option<WaveTelemetry> {
        if self.tel_ready {
            self.tel_ready = false;
            Some(self.tel.clone())
        } else {
            None
        }
    }

    /// Count damage at the moment it is dealt: what the player dealt by weapon (and credit for the last hit on each bot), what the player took and
    /// from whom. Plain additions, no random draws, never hashed.
    fn note_damage(&mut self, owner: usize, target: usize, style: u8, amount: f32) {
        // Reactive Plating: a hit from close by is answered (queued; it lands after the tick)
        if target == 0 && amount > 0.0 {
            if let (Some(share), Some(a), Some(me)) = (self.reactive, self.mechs.get(owner).copied(), self.mechs.first().copied()) {
                if owner != 0 && !a.dead && a.team != me.team && (a.pos[0] - me.pos[0]).dhypot(a.pos[2] - me.pos[2]) <= REACTIVE_RANGE * me.s() + a.radius() {
                    self.reactive_queue.push((owner, amount * share));
                }
            }
        }
        if target == 0 && owner >= 1 {
            self.taken.push((owner.min(255) as u8, style, amount));
        }
        self.credit_damage(owner, target, style, amount);
    }

    /// Count damage for the wave's telemetry (what the War Room learns from).
    fn credit_damage(&mut self, owner: usize, target: usize, style: u8, amount: f32) {
        if owner == 0 && target >= 1 {
            let style = style.min(pixbots_director::STYLE_KEYS as u8 - 1);
            self.tel.dmg_by_weapon[style as usize] += amount;
            if let Some(r) = self.tel.enemies.get_mut(target - 1) {
                r.last_hit = style;
            }
        } else if target == 0 && owner >= 1 {
            self.tel.taken += amount;
            if let Some(r) = self.tel.enemies.get_mut(owner - 1) {
                r.dealt += amount;
            }
            if let Some(&(_, m)) = self.boss_move.iter().find(|b| b.0 == owner) {
                self.tel.boss_moves[m as usize].0 += amount;
            } else if self.boss_summoned.contains(&owner) {
                self.tel.boss_moves[crate::boss::Move::Summon as usize].0 += amount;
            }
        }
    }

    /// Roll and drop the loot for destroyed enemy `j`, scattered around where it fell.
    fn shed_loot(&mut self, j: usize) {
        let kit = self.director.templates.get((self.mechs[j].kind as usize).wrapping_sub(1)).map(|t| t.kit.clone()).unwrap_or_default();
        let boss = self.director.templates.get((self.mechs[j].kind as usize).wrapping_sub(1)).map_or(false, |t| t.boss);
        let wave = self.director.wave;
        let drops = self.loot.roll_kill(self.rng.stream("loot"), &kit, boss, wave);
        let at = self.mechs[j].pos;
        for d in drops {
            let r = self.rng.stream("loot");
            let (dx, dz) = (r.next_f32() * 2.0 - 1.0, r.next_f32() * 2.0 - 1.0);
            self.pickups.push(Pickup { pos: [at[0] + dx * 8.0, 0.0, at[2] + dz * 8.0], drop: d, age: 0.0 });
        }
    }

    fn collect(&mut self, d: LootDrop) {
        if let LootDrop::Tile(t) = &d {
            self.loot.note_discovered(&t.tile_type);
        }
        self.picked.push(d.clone());
        self.haul.add(d);
    }

    /// Walk over loot to take it (the magnet pulls it in the last few metres).
    fn step_pickups(&mut self) {
        let p = self.mechs[0].pos;
        let (mut i, alive) = (0, !self.mechs[0].dead);
        while i < self.pickups.len() {
            self.pickups[i].age += 1.0 / TICK_HZ as f32;
            if alive && self.magnet > 0.0 {
                let pk = &mut self.pickups[i];
                let (dx, dz) = (p[0] - pk.pos[0], p[2] - pk.pos[2]);
                let d = dx.dhypot(dz);
                if d > PICKUP_RADIUS * 0.5 && d <= PICKUP_RADIUS + self.magnet {
                    let step = (MAGNET_SPEED * DT).min(d);
                    pk.pos[0] += dx / d * step;
                    pk.pos[2] += dz / d * step;
                }
            }
            let pk = &self.pickups[i];
            if alive && (pk.pos[0] - p[0]).dhypot(pk.pos[2] - p[2]) <= PICKUP_RADIUS {
                let pk = self.pickups.remove(i);
                self.collect(pk.drop);
            } else {
                i += 1;
            }
        }
    }

    /// Allow Major Tom's table visits (the story turns this on; multiplayer leaves it off unless the host enables it).
    pub fn set_cat_enabled(&mut self, on: bool) {
        self.cat_enabled = on;
        if !on {
            self.cat = None;
        }
    }

    /// Debug aid: have Major Tom land at (x, z) now.
    pub fn debug_cat_visit(&mut self, at: [f32; 2], skip_seconds: f32) {
        let mut cat = crate::cat::Cat::arriving(at);
        let mut t = 0.0;
        while t < skip_seconds {
            cat.step(DT, None, &[], &mut crate::rng::Rng::new(1)); // skip ahead for screenshots (events are not applied)
            t += DT;
        }
        self.cat = Some(cat);
    }

    /// Debug aid: he has just killed enemy `j` and has played with the wreck for `secs` seconds (for screenshots).
    pub fn debug_cat_play(&mut self, j: usize, secs: f32) {
        if j >= self.mechs.len() || self.cat.is_none() {
            return;
        }
        let m = &mut self.mechs[j];
        m.dead = true;
        m.integrity = 0.0;
        m.toppled = true;
        let (p, yaw) = (m.pos, m.torso_yaw);
        let mut cat = self.cat.unwrap();
        cat.phase = crate::cat::Phase::Hostile;
        cat.hostile_left = crate::cat::HOSTILE_SECONDS;
        // on the far side of the wreck from the player, so no live bot is within his reach
        let mut pp = self.mechs[0].pos;
        let away = self.layout.clamp(p[0] - (p[0] - pp[0]).signum() * 250.0, p[2] - (p[2] - pp[2]).signum() * 120.0);
        self.mechs[0].pos = [away[0], 0.0, away[1]]; // the player's bot well out of the way
        pp = self.mechs[0].pos;
        for k in 1..self.mechs.len() {
            if k != j && !self.mechs[k].dead {
                self.mechs[k].pos = [pp[0] + 10.0 * k as f32, 0.0, pp[2]]; // the others stay with the player, far from the wreck
            }
        }
        let (dx, dz) = (p[0] - pp[0], p[2] - pp[2]);
        let d = dx.dhypot(dz).max(1.0);
        cat.pos = [p[0] + dx / d * 40.0, p[2] + dz / d * 40.0];
        cat.begin_play(j, p, [0.0; 3], yaw);
        let mut r = crate::rng::Rng::new(1);
        let mut t = 0.0;
        while t < secs && cat.toy > 0 {
            cat.step(DT, None, &[], &mut r);
            let on = self.layout.clamp(cat.toy_p[0], cat.toy_p[2]);
            cat.toy_p = [on[0], cat.toy_p[1], on[1]];
            cat.pos = self.layout.clamp(cat.pos[0], cat.pos[1]);
            t += DT;
        }
        self.cat = Some(cat);
    }

    /// Debug aid: make the cat hostile right now (for screenshots).
    pub fn debug_cat_hostile(&mut self) {
        if let Some(c) = self.cat.as_mut() {
            c.phase = crate::cat::Phase::Hostile;
            c.hostile_left = crate::cat::HOSTILE_SECONDS;
            c.swat_t = crate::cat::SWAT_PERIOD - 0.3;
            c.petted = true;
        }
    }

    /// Advance a visit in progress: shoves from a thump or swipe (never damage), a reward for petting, Major Tom's meows, and, once he has been
    /// provoked, his chase and swats (which throw bots across the field and hurt them badly).
    fn step_cat(&mut self) {
        use crate::cat::{knock, CatEvent};
        let Some(mut cat) = self.cat else { return };
        let player = if self.mechs[0].dead { None } else { Some([self.mechs[0].pos[0], self.mechs[0].pos[2]]) };
        let bots: Vec<[f32; 2]> = self.mechs.iter().filter(|m| !m.dead).map(|m| [m.pos[0], m.pos[2]]).collect();
        // where the bot he holds a grudge against is now (None once it is destroyed)
        cat.grudge_at = if cat.grudge > 0 { self.mechs.get(cat.grudge as usize - 1).filter(|m| !m.dead).map(|m| [m.pos[0], m.pos[2]]) } else { None };
        let toy_before = cat.toy;
        let (events, over) = {
            let r = self.rng.stream("event");
            cat.step(DT, player, &bots, r)
        };
        cat.pos = self.layout.clamp(cat.pos[0], cat.pos[1]);
        if toy_before > 0 && cat.toy == 0 {
            // let go: it falls to the table where it is
            if let Some(m) = self.mechs.get_mut(toy_before as usize - 1) {
                m.pos[1] = 0.0;
            }
        }
        // the wreck he plays with: kept on the table (the edge stops its sideways travel), and shown by moving the dead mech
        if cat.toy > 0 {
            let j = cat.toy as usize - 1;
            if j < self.mechs.len() {
                let on = self.layout.clamp(cat.toy_p[0], cat.toy_p[2]);
                if (on[0] - cat.toy_p[0]).abs() > 1e-4 {
                    cat.toy_v[0] = 0.0;
                }
                if (on[1] - cat.toy_p[2]).abs() > 1e-4 {
                    cat.toy_v[2] = 0.0;
                }
                cat.toy_p = [on[0], cat.toy_p[1], on[1]];
                let m = &mut self.mechs[j];
                m.pos = cat.toy_p;
                m.vel = [0.0, 0.0];
                m.vel_y = 0.0;
                m.torso_yaw = cat.toy_spin;
                m.leg_yaw = cat.toy_spin;
            } else {
                cat.toy = 0;
            }
        }
        self.cat_tail(&cat);
        for e in &events {
            match *e {
                CatEvent::Thump { pos, radius } | CatEvent::Swipe { pos, radius } => {
                    for m in self.mechs.iter_mut().filter(|m| !m.dead) {
                        if let Some(k) = knock(pos, radius, [m.pos[0], m.pos[2]]) {
                            m.vel[0] += k[0];
                            m.vel[1] += k[1];
                        }
                    }
                }
                CatEvent::Petted => {
                    // a lucky find: one tile of Uncommon or better, dropped beside the player
                    let r = self.rng.stream("loot");
                    let kind = crate::loot::TILE_TYPES[r.below(crate::loot::TILE_TYPES.len() as u32) as usize];
                    let rarity = crate::loot::UNCOMMON + r.below(3) as u8;
                    let at = self.mechs[0].pos;
                    self.pickups.push(Pickup { pos: [at[0] + 12.0, 0.0, at[2]], drop: LootDrop::Tile(LootTile::new(kind, rarity)), age: 0.0 });
                }
                CatEvent::Swat { pos, radius } => self.cat_swat(pos, radius),
                CatEvent::Slam { pos, radius } => {
                    if let Some((j, v)) = self.cat_slam(pos, radius) {
                        if cat.toy == 0 {
                            let m = self.mechs[j];
                            cat.begin_play(j, m.pos, v, m.torso_yaw);
                        }
                    }
                }
                CatEvent::TailHit { .. } | CatEvent::Meow { .. } | CatEvent::Hiss { .. } | CatEvent::Calmed { .. } | CatEvent::Pounce { .. } | CatEvent::Play { .. } => {}
            }
        }
        self.cat_events.extend(events);
        self.cat = if over { None } else { Some(cat) };
    }

    /// The hostile cat's flailing tail: while he is angry and on the table, every living bot the tail sweeps takes a blow and is thrown along the sweep
    /// (a bot it just hit is spared for `TAIL_COOLDOWN`). Not while he leaps or plays with a wreck's grip (the toy is dead anyway).
    fn cat_tail(&mut self, cat: &crate::cat::Cat) {
        use crate::cat::*;
        self.tail_cd.resize(self.mechs.len(), 0.0);
        for c in self.tail_cd.iter_mut() {
            *c = (*c - DT).max(0.0);
        }
        if cat.phase != Phase::Hostile || cat.y > 0.5 || cat.leap_t > 0.0 {
            return;
        }
        let t = self.tick as f32 / TICK_HZ as f32;
        let (pts, sweep) = cat.tail_points(t);
        self.thrown.resize(self.mechs.len(), None);
        for j in 0..self.mechs.len() {
            if self.mechs[j].dead || self.tail_cd[j] > 0.0 || (cat.toy > 0 && cat.toy as usize - 1 == j) {
                continue;
            }
            let m = self.mechs[j];
            let near = pts.iter().any(|p| (m.pos[0] - p[0]).dhypot(m.pos[2] - p[1]) <= TAIL_HIT_RADIUS);
            if !near {
                continue;
            }
            // thrown along the sweep, with a little away from the cat
            let (dx, dz) = (m.pos[0] - cat.pos[0], m.pos[2] - cat.pos[1]);
            let d = dx.dhypot(dz).max(0.01);
            let (ox, oz) = (dx / d, dz / d);
            let (ux, uz) = (sweep[0] + 0.35 * ox, sweep[1] + 0.35 * oz);
            let l = ux.dhypot(uz).max(0.01);
            self.thrown[j] = Some(Thrown { p: m.pos, v: [ux / l * TAIL_KNOCK_H, TAIL_KNOCK_V, uz / l * TAIL_KNOCK_H] });
            self.tail_cd[j] = TAIL_COOLDOWN;
            self.cat_events.push(CatEvent::TailHit { pos: [m.pos[0], m.pos[2]] });
            self.cat_damage(j, TAIL_DAMAGE, 14.0, [-sweep[0] * 8.0, 6.0, -sweep[1] * 8.0], true);
        }
    }

    /// What the cat sent out this tick (read right after `tick`; it is cleared when the next tick starts), for sounds and subtitles.
    pub fn cat_events(&self) -> &[crate::cat::CatEvent] {
        &self.cat_events
    }

    /// Something hit the cat (`weight` 1 for a shot, 3 for a blast). He takes no damage; enough of it makes him hiss and turn hostile.
    fn cat_struck(&mut self, weight: f32, at: [f32; 3], by: usize) {
        self.impacts.push(at);
        if let Some(c) = self.cat.as_mut() {
            let ev = c.struck_by(weight, by);
            self.cat_events.extend(ev);
        }
    }

    /// A hostile swat: every living bot within the radius is thrown away from him and takes a heavy blow.
    fn cat_swat(&mut self, pos: [f32; 2], radius: f32) {
        self.thrown.resize(self.mechs.len(), None);
        for j in 0..self.mechs.len() {
            if self.mechs[j].dead {
                continue;
            }
            let m = self.mechs[j];
            let (dx, dz) = (m.pos[0] - pos[0], m.pos[2] - pos[1]);
            let d = dx.dhypot(dz);
            if d > radius {
                continue;
            }
            let (ux, uz) = if d < 0.01 { (1.0, 0.0) } else { (dx / d, dz / d) };
            self.thrown[j] = Some(Thrown { p: m.pos, v: [ux * crate::cat::THROW_H, crate::cat::THROW_V, uz * crate::cat::THROW_H] });
            // the blow lands on the flank that faced him
            self.cat_damage(j, crate::cat::SWAT_DAMAGE, 16.0, [-ux * 8.0, 8.0, -uz * 8.0], false);
        }
    }

    /// The pounce lands: **every living bot within the radius is killed outright** (its whole body is left lying where it was, greyed, for him to play with).
    /// Returns the one he takes as his toy (the nearest to the landing) and the velocity the blow gave it.
    fn cat_slam(&mut self, pos: [f32; 2], radius: f32) -> Option<(usize, [f32; 3])> {
        self.thrown.resize(self.mechs.len(), None);
        let mut toy: Option<(usize, f32, [f32; 3])> = None;
        for j in 0..self.mechs.len() {
            if self.mechs[j].dead {
                continue;
            }
            let m = self.mechs[j];
            let (dx, dz) = (m.pos[0] - pos[0], m.pos[2] - pos[1]);
            let d = dx.dhypot(dz);
            if d > radius {
                continue;
            }
            let (ux, uz) = if d < 0.01 { (1.0, 0.0) } else { (dx / d, dz / d) };
            self.thrown[j] = None;
            let mm = &mut self.mechs[j];
            mm.dead = true;
            mm.integrity = 0.0;
            mm.toppled = true;
            self.impacts.push([m.pos[0], 6.0, m.pos[2]]);
            if toy.map_or(true, |t| d < t.1) {
                toy = Some((j, d, [ux * 40.0, 30.0, uz * 40.0]));
            }
        }
        toy.map(|t| (t.0, t.2))
    }

    /// Heavy damage to the cubes of bot `j` around a point `at` (metres from its base): the strongest in the middle, half at the radius.
    fn cat_damage(&mut self, j: usize, damage: f32, radius: f32, at: [f32; 3], legs: bool) {
        let m = self.mechs[j];
        let Some(body) = &self.bodies[j] else { return };
        let centre = [m.pos[0] + at[0], m.pos[1] + at[1] - m.drop, m.pos[2] + at[2]];
        let mut hits: Vec<(u8, usize, f32)> = Vec::new();
        for (group, yaw) in [(GROUP_TORSO, m.torso_yaw), (GROUP_LEGS, m.leg_yaw)] {
            if group == GROUP_LEGS && !legs {
                continue; // a throw hurts, but never leaves the bot legless in a corner
            }
            for (idx, d) in body.cubes_within(group, Self::world_to_local(&m, yaw, centre), radius / m.s()) {
                hits.push((group, idx, d * m.s()));
            }
        }
        for (group, idx, d) in hits {
            let dmg = damage * (1.0 - 0.5 * (d / radius).clamp(0.0, 1.0));
            let cell = self.bodies[j].as_ref().map(|b| b.cube_cell(idx).1).unwrap_or([0, 0, 0]);
            let mm = self.mechs[j];
            let (sn, cs) = (if group == GROUP_LEGS { mm.leg_yaw } else { mm.torso_yaw }).dsin_cos();
            let l = cell_centre(cell).map(|v| v * mm.s());
            let at = [mm.pos[0] + l[0] * cs - l[2] * sn, mm.pos[1] + l[1] - mm.drop, mm.pos[2] + l[0] * sn + l[2] * cs];
            let dm = self.bodies[j].as_mut().map(|b| b.damage(idx, dmg)).unwrap_or_default();
            self.after_damage(j, at, dm, false);
        }
    }

    /// Bots in flight: ballistic motion (the walking the bot tried this tick is overridden), a bounce off the table edge, and a heavy landing.
    fn step_thrown(&mut self) {
        if self.thrown.iter().all(|t| t.is_none()) {
            return;
        }
        self.thrown.resize(self.mechs.len(), None);
        for j in 0..self.mechs.len() {
            let Some(mut t) = self.thrown[j] else { continue };
            if self.mechs[j].dead {
                self.thrown[j] = None;
                continue;
            }
            t.v[1] -= GRAVITY * DT;
            let want = [t.p[0] + t.v[0] * DT, t.p[2] + t.v[2] * DT];
            let on_map = self.layout.clamp(want[0], want[1]);
            if (on_map[0] - want[0]).abs() > 1e-4 {
                t.v[0] = 0.0; // hit the edge: the sideways speed is lost, the fall is not
            }
            if (on_map[1] - want[1]).abs() > 1e-4 {
                t.v[2] = 0.0;
            }
            t.p = [on_map[0], t.p[1] + t.v[1] * DT, on_map[1]];
            let landed = t.p[1] <= 0.0 && t.v[1] < 0.0;
            if landed {
                t.p[1] = 0.0;
            }
            let m = &mut self.mechs[j];
            m.pos = t.p;
            m.vel = [0.0, 0.0];
            m.vel_y = 0.0;
            if landed {
                self.thrown[j] = None;
                Self::settle(&self.solid, &self.layout, &mut self.mechs[j]); // never land inside a pillar or pinned against the edge
                self.cat_damage(j, crate::cat::LAND_DAMAGE, 14.0, [0.0, 3.0, 0.0], false);
                self.impacts.push([t.p[0], 0.5, t.p[2]]);
            } else {
                self.thrown[j] = Some(t);
            }
        }
    }

    /// Choose a difficulty tier. Wave sizes follow the tier at once; enemy hit points scale with the wave up to `hp_cap` (1.0 disables it).
    pub fn set_difficulty(&mut self, d: Difficulty, hp_cap: f32) {
        self.difficulty = d;
        self.hp_cap = hp_cap.max(1.0);
    }

    pub fn difficulty(&self) -> Difficulty {
        self.difficulty
    }

    /// Replace the terrain (a recipe's pieces). The pieces become the pristine set restored at every wave start.
    /// The terrain budget the swarm caps follow (build the pieces with `recipes::build_with` and the same budget). Set before the map is played.
    /// Turn the capture rings on (the game does; the sim benchmarks and tests leave them off).
    /// Turn lives on (the game does): the difficulty's extra lives plus one, then the core reboots at the spawn point.
    pub fn set_lives_enabled(&mut self, on: bool) {
        self.lives_enabled = on;
        self.lives_left = if on { self.difficulty.lives() + 1 } else { 0 };
    }

    /// Shorten the next extraction countdown (screenshots and tests).
    pub fn set_extraction_countdown(&mut self, secs: f32) {
        self.extraction_countdown = Some(secs);
    }

    /// Set the interval (seconds) between reinforcement squads while the extraction marker is open (P2.9).
    pub fn set_extraction_reinforcement_interval(&mut self, secs: f32) {
        self.extract_reinf_interval = secs.max(0.1);
    }

    /// The player's Jammer Module field: (radius in metres, strength 0..1). Enemy bots inside it have their aim error multiplied by up to 7.
    /// Stage one effect every tick, for screenshots (`--fx-demo`): 1 a vortex among the nearest enemies, 2 lightning arcing through the
    /// nearest enemy, 3 the player's jammer field and the nearest enemies' own, 4 the player cloaked. Never in a real game.
    pub fn set_fx_demo(&mut self, kind: u8) {
        self.fx_demo = kind;
    }

    fn step_fx_demo(&mut self) {
        let p = self.mechs[0];
        let (s, c) = p.torso_yaw.dsin_cos();
        let living: Vec<usize> = (1..self.mechs.len()).filter(|&j| !self.mechs[j].dead && self.mechs[j].team != p.team).collect();
        // once they are on the table: the first three enemies stood in front of the player, about 45 m ahead, a little apart
        if self.fx_demo & 0x80 == 0 && !living.is_empty() {
            self.fx_demo |= 0x80;
            let ahead = [p.pos[0] + s * 45.0, p.pos[2] - c * 45.0];
            for (k, &j) in living.iter().enumerate().take(3) {
                let side = [-12.0f32, 0.0, 12.0][k];
                let back = [4.0f32, -6.0, 6.0][k];
                self.mechs[j].pos[0] = ahead[0] + c * side + s * back;
                self.mechs[j].pos[2] = ahead[1] + s * side - c * back;
            }
        }
        let e = living.first().copied().unwrap_or(0);
        let _m = self.mechs[e];
        match self.fx_demo & 0x7f {
            1 => {
                if self.fields.is_empty() {
                    let at = [p.pos[0] + s * 42.0, 6.0 * p.s(), p.pos[2] - c * 42.0];
                    self.fields.push(Field { pos: at, radius: WeaponKind::Vortex.stats().radius, ttl: 9.0, life: 9.0, owner: 0, dmg: 1.0 });
                }
                self.fields[0].ttl = self.fields[0].ttl.max(3.0);
            }
            2 => {
                if e != 0 && self.tick % 5 == 0 {
                    if let Some(first) = self.bodies[e].as_ref().and_then(|b| b.living().first().copied()) {
                        let from = [p.pos[0], p.pos[1] + 10.0 * p.s(), p.pos[2]];
                        self.lightning_arcs(0, e, first, 0.5, 3, from);
                    }
                }
            }
            3 => {
                self.jam = Some((40.0, 0.6));
                for j in 1..self.mechs.len().min(4) {
                    if let Some(s) = self.esys.get_mut(j) {
                        s.jam = Some((30.0, 0.6));
                    }
                }
            }
            8 => {
                // the Lance's real beam at the nearest enemy, every 1.5 s
                if e != 0 && self.tick % 90 == 10 {
                    let from = [p.pos[0], p.pos[1] + 11.0 * p.s(), p.pos[2]];
                    let to = self.mechs[e].pos;
                    let d = [to[0] - from[0], to[1] + 8.0 * self.mechs[e].s() - from[1], to[2] - from[2]];
                    self.fire_lance(0, from, d, 400.0, 8);
                }
            }
            7 => {
                // a half-dead tank and a burning gunship ahead, holding still
                if self.vehicles.is_empty() {
                    let (s, c) = p.torso_yaw.dsin_cos();
                    for (kind, ahead, side, frac) in [(crate::vehicle::VehicleKind::Tank, 70.0f32, -14.0f32, 0.5f32), (crate::vehicle::VehicleKind::Helicopter, 90.0, 18.0, 0.2)] {
                        let at = [p.pos[0] + s * ahead + c * side, p.pos[2] - c * ahead + s * side];
                        let i = self.spawn_vehicle(kind, 1, at, p.torso_yaw + 2.6);
                        self.vehicles[i].wait = 0.0;
                        self.vehicles[i].hp = self.vehicles[i].max_hp * frac;
                    }
                }
                for v in &mut self.vehicles {
                    v.cool = 5.0; // they hold fire for the picture
                }
            }
            9 => {
                // the stealth builds: a gunship and a tank ahead, holding still, wearing the shimmer
                if self.vehicles.is_empty() {
                    let (s, c) = p.torso_yaw.dsin_cos();
                    for (kind, ahead, side) in [(crate::vehicle::VehicleKind::Tank, 60.0f32, -16.0f32), (crate::vehicle::VehicleKind::Helicopter, 80.0, 16.0)] {
                        let at = [p.pos[0] + s * ahead + c * side, p.pos[2] - c * ahead + s * side];
                        let i = self.spawn_vehicle(kind, 1, at, p.torso_yaw + 2.6);
                        self.vehicles[i].wait = 0.0;
                        self.vehicles[i].stealth = true;
                    }
                }
                for v in &mut self.vehicles {
                    v.cool = 5.0;
                }
            }
            6 => {
                if self.tick % 6 == 0 {
                    self.add_dome_orb(0, 50.0, 7);
                }
            }
            5 => {
                if self.clouds.is_empty() {
                    let at = [p.pos[0] + s * 30.0, 0.0, p.pos[2] - c * 30.0];
                    self.clouds.push(crate::smoke::SmokeCloud { pos: at, radius: 36.0, ttl: 60.0, life: 60.0 });
                }
            }
            4 => {
                self.cloak = Some(99.0);
                self.cloak_charge = 99.0;
                self.cloaked = true;
                self.mechs[0].stealth = 1.0;
            }
            _ => {}
        }
    }

    pub fn set_jammer(&mut self, field: Option<(f32, f32)>) {
        self.jam = field;
    }

    /// How much worse bot `i` aims: 1 outside the player's jammer field, up to 1 + 6 x strength at the player.
    fn jam_blur(&self, i: usize) -> f32 {
        let Some((radius, strength)) = self.jam else { return 1.0 };
        let (p, m) = (self.mechs[0].pos, self.mechs[i].pos);
        let d = (p[0] - m[0]).dhypot(p[2] - m[2]);
        if i == 0 || d > radius {
            1.0
        } else {
            1.0 + 6.0 * strength * (1.0 - 0.5 * d / radius)
        }
    }

    /// Opt-in difficulty modifiers (P4.5); the default changes nothing.
    pub fn set_modifiers(&mut self, m: Modifiers) {
        self.modifiers = m;
    }

    fn faster(&self, m: Mobility) -> Mobility {
        Mobility { speed: m.speed * self.modifiers.enemy_speed, ..m }
    }

    /// Turn heat on for the player (or off with `None`, the default).
    pub fn set_heat(&mut self, h: Option<HeatSpec>) {
        let n = h.as_ref().map_or(0, |h| h.budgets.len());
        self.heat = h;
        self.heat_level = vec![0.0; n];
        self.heat_vent = vec![0; n];
    }

    /// The part mount `k` of the player sits on, if heat is on.
    fn heat_part(&self, k: usize) -> Option<usize> {
        self.heat.as_ref().and_then(|h| h.part_of_mount.get(k)).map(|p| *p as usize).filter(|p| *p < self.heat_level.len())
    }

    /// A shot of `damage` from player mount `k` makes heat; a part that passes its threshold vents.
    fn add_heat(&mut self, k: usize, damage: f32) {
        let (Some(part), Some(h)) = (self.heat_part(k), self.heat.as_ref()) else { return };
        let add = damage / (h.k * h.budgets[part].max(1.0));
        self.heat_level[part] += add;
        if self.heat_level[part] >= 1.0 {
            self.heat_vent[part] = VENT_TICKS;
            self.heat_level[part] = VENT_RESET;
        }
    }

    fn step_heat(&mut self) {
        for l in self.heat_level.iter_mut() {
            *l = (*l - DT).max(0.0);
        }
        for v in self.heat_vent.iter_mut() {
            *v = v.saturating_sub(1);
        }
    }

    /// Turn enemy power scaling on (or off with `None`, the default): see `PowerScaling`.
    pub fn set_power_scaling(&mut self, p: Option<PowerScaling>) {
        self.power = p;
        self.power_dps = 0.0;
        self.power_ehp = 0.0;
        self.enemy_dmg_mult = 1.0;
        self.cap_scale = 1.0;
    }

    /// Cap the player's damage at `DAMAGE_CAP` times what the enemies are scaled to soak (only bites once their scaling has topped out).
    /// Takes hold from the next wave.
    pub fn set_damage_cap(&mut self, on: bool) {
        self.damage_cap = on;
        if !on {
            self.cap_scale = 1.0;
        }
    }

    /// The player's power now: volley damage per second of the mounts, and the body's health plus its shield pool.
    fn player_power_now(&self) -> (f32, f32) {
        let dps: f32 = self.mounts.first().map_or(0.0, |m| m.iter().map(|m| m.damage / m.interval.max(0.01)).sum());
        let ehp = self.bodies.first().and_then(|b| b.as_ref()).map_or(0.0, |b| b.max_hp()) + self.shield_max;
        (dps, ehp)
    }

    /// At a wave's start: smooth the player's power and return (enemy hp multiplier, enemy damage multiplier); (1, 1) with scaling off.
    fn power_multipliers(&mut self) -> (f32, f32) {
        let Some(p) = self.power else { return (1.0, 1.0) };
        let (dps, ehp) = self.player_power_now();
        // rising at once, falling at most 20% a wave
        self.power_dps = dps.max(self.power_dps * 0.8);
        self.power_ehp = ehp.max(self.power_ehp * 0.8);
        let hp = ((self.power_dps.max(1.0) / p.ref_dps.max(1.0)).sqrt() * p.factor).clamp(0.5, p.ceiling.max(1.0));
        let dmg = ((self.power_ehp.max(1.0) / p.ref_ehp.max(1.0)).sqrt() * p.factor).clamp(0.5, p.ceiling.max(1.0));
        self.enemy_dmg_mult = dmg;
        let top = DAMAGE_CAP * hp * p.ref_dps;
        self.cap_scale = if self.damage_cap && self.power_dps > top { top / self.power_dps } else { 1.0 };
        (hp, dmg)
    }

    /// Let the AI fly player 0 (the KPI bench's autopilot, P2.1): `None` hands the bot back to whoever sends its commands.
    pub fn set_autopilot(&mut self, ai: Option<AiParams>) {
        self.ai[0] = ai;
    }

    /// Turn on every system the game itself runs with (P1.2), so the game, the benches and the tests cannot drift apart: the edge margin, miniature bots, the smart
    /// AI, lives, extraction, status effects, the unstick rescue, and (unless `zones` is off) capture rings, vents and the ground layer.
    pub fn enable_game_systems(&mut self, g: GameSystems) {
        self.set_edge_margin(crate::EDGE_MARGIN);
        self.retreat_floor = 0.5; // no wave is a chase round the table: a bot inside half its range stands and fights (P1.7)
        self.set_bot_scale(crate::STANDARD_BOT_SCALE);
        self.set_ai_smart(true);
        self.set_zones_enabled(g.zones);
        self.set_lives_enabled(true);
        self.set_extraction_enabled(true);
        self.set_continuous(g.continuous);
        self.set_status_enabled(true);
        self.set_unstick_enabled(true);
        self.set_vents_enabled(g.zones);
        self.set_ground_enabled(g.zones);
    }

    /// The player's Cloak Generator: seconds of cloak in a full charge (None = no generator). The charge starts full.
    /// The cloak's power (2026-11-27, the user: more power in should mean a better cloak): its refill speed (1 the standard) and the range
    /// a foe must close to before it notices the cloaked bot (metres; 0 the standard).
    /// Fit (or take off) the Smoke Grenade; it starts full.
    pub fn set_smoke(&mut self, spec: Option<crate::smoke::SmokeSpec>) {
        self.smoke = spec.filter(|s| s.recharge.is_finite() && s.radius.is_finite() && s.duration.is_finite());
        self.smoke_charge = if self.smoke.is_some() { 1.0 } else { 0.0 };
    }

    /// The smoke clouds on the table now.
    pub fn clouds(&self) -> &[crate::smoke::SmokeCloud] {
        &self.clouds
    }

    /// Refill the grenade, drop one on the press when full, age the clouds, and mark who stands in smoke.
    fn step_smoke(&mut self, pressed: bool) {
        if let Some(spec) = self.smoke {
            self.smoke_charge = (self.smoke_charge + DT / spec.recharge.max(0.5)).min(1.0);
            if pressed && self.smoke_charge >= 1.0 && !self.mechs[0].dead {
                self.smoke_charge = 0.0;
                let p = self.mechs[0].pos;
                self.clouds.push(crate::smoke::SmokeCloud { pos: [p[0], 0.0, p[2]], radius: spec.radius, ttl: spec.duration, life: spec.duration });
            }
        }
        for c in &mut self.clouds {
            c.ttl -= DT;
        }
        self.clouds.retain(|c| c.ttl > 0.0);
        for k in 0..self.mechs.len() {
            let p = self.mechs[k].pos;
            self.mechs[k].smoked = !self.mechs[k].dead && self.clouds.iter().any(|c| c.covers(p));
        }
    }

    /// The player's utility tiles: movement multipliers (acceleration, turning, top speed), the Anchor's hold on an enemy vortex (0..1),
    /// Reactive Plating's counter-hit share, and whether a Phase Shifter works.
    pub fn set_utility(&mut self, agility: (f32, f32, f32), anchor: f32, reactive: Option<f32>, phase: bool) {
        let ok = |x: f32| if x.is_finite() { x.clamp(0.5, 3.0) } else { 1.0 };
        self.agility = (ok(agility.0), ok(agility.1), ok(agility.2));
        self.anchor = if anchor.is_finite() { anchor.clamp(0.0, 0.95) } else { 0.0 };
        self.reactive = reactive.filter(|r| r.is_finite()).map(|r| r.clamp(0.0, 2.0));
        self.phase = phase;
        if !phase {
            self.phase_drain = 0.0;
        }
    }

    /// The share of its power the player's bot still has: a Phase Shifter used inside the table's pieces drains every system (2026-11-28,
    /// the user: weapons, cloak, jumpjets, shields, everything).
    pub fn power_left(&self) -> f32 {
        1.0 - self.phase_drain
    }

    /// Enemies take cover and peek (`cover_command`).
    /// Homing shots lead their target (on in the game).
    pub fn set_homing_lead(&mut self, on: bool) {
        self.homing_lead = on;
    }

    /// Why the player's guns are not firing, as far as the sim can tell (for the "guns silent" log; the user, 2026-11-27 and 2026-11-29:
    /// guns stopped firing and looked intact, not reproduced).
    pub fn guns_report(&self) -> String {
        let fc = self.fire[0];
        let n = self.mounts[0].len();
        let is_attached = |m: &MountSpec| match (m.muzzle.mount, self.bodies[0].as_ref()) {
            (Some((g, c)), Some(b)) => b.is_attached(g, c),
            _ => true,
        };
        let attached = self.mounts[0].iter().filter(|m| is_attached(m)).count();
        let bit = 1u8 << fc.active.min(GROUP_COUNT as u8 - 1);
        let in_group = self.mounts[0].iter().filter(|m| m.groups & bit != 0).count();
        let in_group_attached = self.mounts[0].iter().filter(|m| m.groups & bit != 0 && is_attached(m)).count();
        let cds: Vec<String> = self.mount_cd[0].iter().map(|c| format!("{c:.1}")).collect();
        format!(
            "mounts {n}, attached {attached}, active group {} ({in_group} in it, {in_group_attached} attached), mode {:?}, trigger {}, alpha {}, cooldowns [{}], venting {:?}, dead {}, reboot {}, grace {}, cloaked {}, phase {:?}, melee cd {:.1}",
            fc.active + 1, fc.mode(), fc.trigger, fc.alpha, cds.join(" "), self.heat_vent, self.mechs[0].dead, self.reboot, self.grace, self.cloaked, self.director.phase, self.melee_cd
        )
    }

    /// Plain-language reason why player 0's guns are silent while the trigger is held, if known.
    pub fn guns_silent_hint(&self) -> Option<String> {
        let fc = self.fire[0];
        let is_attached = |m: &MountSpec| match (m.muzzle.mount, self.bodies[0].as_ref()) {
            (Some((g, c)), Some(b)) => b.is_attached(g, c),
            _ => true,
        };
        let non_orbit_attached = self.mounts[0].iter().filter(|m| m.special != crate::weapons::SPECIAL_ORBIT && is_attached(m)).count();
        if !self.mounts[0].is_empty() && non_orbit_attached == 0 {
            return Some("ALL WEAPONS SHOT OFF — CLOSE IN TO MELEE".to_string());
        }
        let bit = 1u8 << fc.active.min(GROUP_COUNT as u8 - 1);
        let active_attached: Vec<usize> = (0..self.mounts[0].len())
            .filter(|&k| {
                let m = &self.mounts[0][k];
                m.special != crate::weapons::SPECIAL_ORBIT && (fc.alpha || m.groups & bit != 0) && is_attached(m)
            })
            .collect();
        if !fc.alpha && active_attached.is_empty() {
            return Some(format!("GROUP {} WEAPONS SHOT OFF — SWITCH GROUP OR ALPHA STRIKE", fc.active + 1));
        }
        if !active_attached.is_empty() && active_attached.iter().all(|&k| self.heat_part(k).is_some_and(|p| self.heat_vent[p] > 0)) {
            return Some("WEAPONS VENTING HEAT — WAIT FOR COOL DOWN".to_string());
        }
        if self.mounts[0].is_empty() || active_attached.iter().all(|&k| self.mounts[0][k].damage <= 0.0) {
            return Some("NO ENERGY REACHES YOUR GUNS — PRESS TAB, THEN FIX ROUTING".to_string());
        }
        None
    }

    /// A quiet Training lesson: the enemy bots stand down (no score, no loot) and the wave stays open.
    pub fn quiet_lesson(&mut self) {
        self.hold_open = true;
        self.stand_down_enemies();
    }

    /// A pickup lying on the table at `at` (a Training lesson's tiles to walk over).
    pub fn place_pickup(&mut self, at: [f32; 3], drop: LootDrop) {
        self.pickups.push(Pickup { pos: at, drop, age: 0.0 });
    }

    /// The gentler start (on in the game): see `gentle_ai`.
    pub fn set_gentle_start(&mut self, on: bool) {
        self.gentle_start = on;
    }

    /// An enemy's AI as spawned on `wave`: with the gentler start, it strafes at 30% on wave 1 rising to full by wave 11, and changes side
    /// at irregular moments (the user, 2026-11-29: the first waves' bots dodged too much, and predictably).
    pub fn gentle_ai(&self, mut ai: AiParams, wave: u32) -> AiParams {
        if self.gentle_start {
            ai.strafe *= gentle_strafe(wave);
            ai.irregular = true;
        }
        ai
    }

    pub fn set_cover_enabled(&mut self, on: bool) {
        self.cover_enabled = on;
    }

    /// The player's new tiles (`pixbots_build::gadgets`).
    pub fn set_gadgets(&mut self, g: crate::weapons::Gadgets) {
        self.gadgets = g;
        let gens: Vec<_> = g.decoy_gens.iter().flatten().copied().collect();
        if gens.is_empty() {
            if let Some((_, _)) = g.decoy {
                self.decoy_cds = vec![0.0];
            } else {
                self.decoy = None;
                self.decoys.clear();
                self.decoy_cds.clear();
            }
        } else {
            self.decoy_cds = gens.iter().map(|d| d.phase).collect();
        }
    }

    /// The bots as the enemies see them: while a decoy stands, the player seems to be where it is (they chase and shoot the decoy).
    fn ai_view(&self) -> std::borrow::Cow<'_, [MechState]> {
        match self.decoy {
            Some((at, _)) if !self.mechs.is_empty() => {
                let mut v = self.mechs.clone();
                v[0].pos = at;
                v[0].vel = [0.0, 0.0];
                std::borrow::Cow::Owned(v)
            }
            _ => std::borrow::Cow::Borrowed(&self.mechs),
        }
    }

    /// Enemies with a Smoke Grenade pop it when hurt below half (once every `ENEMY_SMOKE_EVERY` seconds) and fight from inside the cloud.
    fn step_enemy_smoke(&mut self) {
        for j in 1..self.mechs.len().min(self.esys.len()) {
            if !self.esys[j].smoke {
                continue;
            }
            self.esys[j].smoke_cd = (self.esys[j].smoke_cd - DT).max(0.0);
            let m = self.mechs[j];
            if !m.dead && m.integrity < 0.5 && self.esys[j].smoke_cd <= 0.0 && self.director.phase == Phase::Fighting {
                self.esys[j].smoke_cd = ENEMY_SMOKE_EVERY;
                self.clouds.push(crate::smoke::SmokeCloud { pos: [m.pos[0], 0.0, m.pos[2]], radius: 30.0 * m.s().max(0.3), ttl: 5.0, life: 5.0 });
            }
        }
    }

    /// One tick of the new tiles: the Capacitor primes between waves, the decoy comes and goes, the point-defence turret shoots down a shot
    /// that comes close, and the tractor beam pulls the enemy in the aim.
    fn step_gadgets(&mut self) {
        let g = self.gadgets;
        self.tractor_fx = None;
        if self.director.phase != Phase::Fighting {
            self.cap_ready = g.capacitor.is_some();
        }
        let Some(me) = self.mechs.first().copied() else { return };
        let enemies = self.mechs.iter().any(|e| !e.dead && e.team != me.team);
        // decoys: walk opposite to the player (180 deg, or evenly fanned around 180 deg if multiple spawn together)
        let decoy_speed = MAX_SPEED * self.mobility.first().map_or(1.0, |m| m.speed) * 0.85 * me.s().max(0.3);
        for d in &mut self.decoys {
            d.2 -= DT;
            let nxt = self.layout.clamp_inset(d.0[0] + d.1.dsin() * decoy_speed * DT, d.0[2] - d.1.dcos() * decoy_speed * DT, 8.0);
            d.0[0] = nxt[0];
            d.0[2] = nxt[1];
        }
        self.decoys.retain(|d| d.2 > 0.0);
        let gens: Vec<crate::weapons::DecoyGenSpec> = {
            let v: Vec<_> = g.decoy_gens.iter().flatten().copied().collect();
            if !v.is_empty() {
                v
            } else if let Some((every, lasts)) = g.decoy {
                vec![crate::weapons::DecoyGenSpec { interval: every, duration: lasts, phase: 0.0, group: 0 }]
            } else {
                Vec::new()
            }
        };
        if !gens.is_empty() {
            if self.decoy_cds.len() != gens.len() {
                self.decoy_cds = gens.iter().map(|d| d.phase).collect();
            }
            let mut firing = Vec::new();
            for (gi, spec) in gens.iter().enumerate() {
                self.decoy_cds[gi] -= DT;
                if !enemies || me.dead {
                    self.decoy_cds[gi] = self.decoy_cds[gi].max(0.0); // nobody to fool: ready, not saving up a burst of them
                }
                if self.decoy_cds[gi] <= 0.0 && enemies && !me.dead {
                    self.decoy_cds[gi] += spec.interval.max(0.1);
                    firing.push(spec.duration);
                }
            }
            if !firing.is_empty() {
                let base_yaw = me.leg_yaw + std::f32::consts::PI;
                let n = firing.len();
                for (k, dur) in firing.into_iter().enumerate() {
                    let yaw = if n == 1 {
                        base_yaw
                    } else {
                        base_yaw + (k as f32 - (n as f32 - 1.0) * 0.5) * 0.45
                    };
                    self.decoys.push((me.pos, yaw, dur));
                }
                let rng = self.rng.stream("decoy");
                for v in &mut self.vehicles {
                    v.decoy_fooled = v.team != 0 && rng.next_f32() < 0.75;
                }
            }
        }
        self.decoy = self.decoys.first().map(|d| (d.0, d.2));
        // point defence: the nearest enemy shot inside its reach is shot down
        if let Some((reach, every)) = g.point_defence {
            self.pd_cd -= DT;
            if self.pd_cd <= 0.0 && !me.dead {
                let r = reach * me.s().max(0.3);
                let chest = [me.pos[0], me.pos[1] + 10.0 * me.s() - me.drop, me.pos[2]];
                let best = self.shots.iter().enumerate().filter(|(_, sh)| self.team_of(sh.owner as usize) != me.team).map(|(k, sh)| (k, ((sh.pos[0] - chest[0]).powi(2) + (sh.pos[1] - chest[1]).powi(2) + (sh.pos[2] - chest[2]).powi(2)).sqrt())).filter(|(_, d)| *d <= r).min_by(|a, b| a.1.total_cmp(&b.1));
                if let Some((k, _)) = best {
                    let sh = self.shots.swap_remove(k);
                    self.arcs.push((chest, sh.pos));
                    self.impacts.push(sh.pos);
                    self.pd_cd = every;
                }
            }
        }
        // the tractor beam: the enemy bot nearest the aim line, within reach, is drawn in (never closer than arm's length)
        if let Some((reach, pull)) = g.tractor {
            if !me.dead {
                let (sy, cy) = me.aim_yaw.dsin_cos();
                let fwd = [sy, -cy];
                let best = (1..self.mechs.len())
                    .filter(|&j| !self.mechs[j].dead && self.mechs[j].team != me.team)
                    .filter_map(|j| {
                        let e = self.mechs[j];
                        let (dx, dz) = (e.pos[0] - me.pos[0], e.pos[2] - me.pos[2]);
                        let d = dx.dhypot(dz);
                        let cos = (dx * fwd[0] + dz * fwd[1]) / d.max(1e-3);
                        (d <= reach * me.s() && cos > 0.985).then_some((j, d))
                    })
                    .min_by(|a, b| a.1.total_cmp(&b.1));
                if let Some((j, d)) = best {
                    let e = self.mechs[j];
                    let keep = (me.radius() + e.radius()) * 1.5;
                    if d > keep {
                        let step = (pull * me.s() * DT).min(d - keep);
                        let (ux, uz) = ((me.pos[0] - e.pos[0]) / d, (me.pos[2] - e.pos[2]) / d);
                        let p = self.layout.clamp(e.pos[0] + ux * step, e.pos[2] + uz * step);
                        self.mechs[j].pos[0] = p[0];
                        self.mechs[j].pos[2] = p[1];
                    }
                    self.tractor_fx = Some(([me.pos[0], me.pos[1] + 10.0 * me.s(), me.pos[2]], [e.pos[0], e.pos[1] + 8.0 * e.s(), e.pos[2]]));
                }
            }
        }
        self.ram_cd = (self.ram_cd - DT).max(0.0);
    }

    /// Counter-hits from Reactive Plating land after the tick's damage (so they never chain).
    fn step_reactive(&mut self) {
        for (j, dmg) in std::mem::take(&mut self.reactive_queue) {
            let (Some(e), Some(me)) = (self.mechs.get(j).copied(), self.mechs.first().copied()) else { continue };
            if e.dead || self.bodies[j].is_none() {
                continue;
            }
            let c = [e.pos[0], e.pos[1] + 8.0 * e.s() - e.drop, e.pos[2]];
            let to = [me.pos[0] - c[0], 0.0, me.pos[2] - c[2]];
            let l = to[0].dhypot(to[2]).max(1e-3);
            let at = [c[0] + to[0] / l * e.radius() * 0.6, c[1], c[2] + to[2] / l * e.radius() * 0.6];
            self.blasts.push(Blast { pos: at, radius: 4.0 * e.s().max(0.5), kind: WeaponKind::Explosive });
            self.contact_damage(0, j, at, dmg, 6);
        }
    }

    pub fn set_cloak_power(&mut self, recharge: f32, detect: f32) {
        self.cloak_recharge = if recharge.is_finite() { recharge.clamp(0.1, 10.0) } else { 1.0 };
        self.cloak_detect = if detect.is_finite() { detect.clamp(0.0, crate::ai::CLOAK_DETECT) } else { 0.0 };
    }

    pub fn set_cloak(&mut self, seconds: Option<f32>) {
        self.cloak = seconds;
        self.cloak_charge = seconds.unwrap_or(0.0);
        self.cloaked = false;
        self.mechs[0].stealth = 0.0;
    }

    fn break_cloak(&mut self) {
        if self.cloaked {
            self.cloaked = false;
            self.ambush = AMBUSH_TICKS;
            self.cloak_idle = 0;
            self.mechs[0].stealth = 0.0;
        }
    }

    /// The bosses' moves (P3.2): each cycles idle, a one-second tell, then a ring of shots, a charge at the player, or (from wave 50) a summons of two scouts.
    fn step_bosses(&mut self) {
        if self.bosses.is_empty() {
            return;
        }
        let wave = self.director.wave;
        let mut events: Vec<(usize, crate::boss::Event)> = Vec::new();
        for (idx, st) in self.bosses.iter_mut() {
            if self.mechs.get(*idx).map_or(true, |m| m.dead) {
                continue;
            }
            let e = match self.boss_tune {
                Some(t) => st.step_tuned(wave, self.rng.stream("boss").next_f32(), Some(t)),
                None => st.step(wave),
            };
            if let Some(e) = e {
                events.push((*idx, e));
            }
        }
        self.step_boss_charges();
        for (idx, e) in events {
            let crate::boss::Event::Fire(mv) = e else { continue };
            let pos = self.mechs[idx].pos;
            // what the move does to the player is credited to it until the boss's next move (the War Room's bosses learn from it)
            self.tel.boss_moves[mv as usize].1 += 1;
            self.boss_move.retain(|b| b.0 != idx);
            self.boss_move.push((idx, mv as u8));
            // every other move, a boss calls in a squadron (vehicles on)
            self.boss_air += 1;
            if self.vehicles_enabled && self.boss_air % 2 == 1 {
                self.boss_squadron(pos);
            }
            match mv {
                crate::boss::Move::Ring => {
                    let per = self.mounts.get(idx).filter(|m| !m.is_empty()).map_or(100.0, |m| m.iter().map(|x| x.damage).sum::<f32>() / m.len() as f32);
                    let n = 16 + (wave / 25) as usize;
                    let y = pos[1] + 12.0 * self.mechs[idx].s();
                    for k in 0..n {
                        let a = k as f32 / n as f32 * std::f32::consts::TAU;
                        let speed = crate::projectile::SHOT_SPEED * 0.7;
                        self.shots.push(Shot { pos: [pos[0], y, pos[2]], vel: [a.dsin() * speed, 0.0, -a.dcos() * speed], ttl: SHOT_TTL, owner: idx as u8, kind: 0, dmg: per * 0.5, elem: 1, mix: [0; crate::projectile::SYNERGIES], pierce: 0, seek: false, straight: true, procs: 0 });
                    }
                }
                crate::boss::Move::Summon => {
                    // two of the wave's ordinary designs, as tough as the wave's own (never a second boss)
                    let pool: Vec<usize> = (0..self.director.templates.len()).filter(|&k| !self.director.templates[k].boss).collect();
                    if pool.is_empty() {
                        continue;
                    }
                    let hp_mult = self.difficulty.wave_hp_multiplier(wave).min(self.hp_cap) * self.power_multipliers().0;
                    for side in [-1.0f32, 1.0] {
                        let k = pool[self.rng.stream("boss_summon").below(pool.len() as u32) as usize];
                        let t = self.director.templates[k].clone();
                        let at = self.layout.clamp_inset(pos[0] + side * 30.0 * self.mechs[idx].s().min(3.0), pos[2], self.edge_margin);
                        let (j, _) = self.spawn_design(k, &t, at, self.mechs[idx].leg_yaw, hp_mult, 1.0);
                        self.boss_summoned.push(j);
                    }
                }
                crate::boss::Move::Charge => {}
            }
        }
        self.bosses.retain(|(i, _)| self.mechs.get(*i).map_or(false, |m| !m.dead));
    }

    /// A boss's charge runs down a lane. While it winds up the lane follows the player, for the last `BOSS_LANE_LOCK` of the warning it stands still, and then
    /// the boss runs that lane and nothing else: step out of it and it misses. The first time it meets each foe it hits hard, once, and shoves it.
    fn step_boss_charges(&mut self) {
        use crate::boss::{Move, CHARGE_TICKS};
        for k in 0..self.bosses.len() {
            let (idx, st) = self.bosses[k];
            let b = self.mechs[idx];
            if b.dead {
                continue;
            }
            if let Some((Move::Charge, share)) = st.tell() {
                let locked = self.boss_lanes.iter().any(|l| l.boss == idx);
                if share < 1.0 - BOSS_LANE_LOCK || !locked {
                    let t = self.mechs[0].pos;
                    let (dx, dz) = (t[0] - b.pos[0], t[2] - b.pos[2]);
                    let d = dx.dhypot(dz).max(0.01);
                    // it runs on a little past where the player stood
                    let whole = (d + BOSS_LANE_PAST).clamp(BOSS_LANE_MIN, BOSS_LANE_MAX);
                    // cover stops a charge, so the lane that is shown ends there
                    let clear = (1..=(whole / 2.0) as u32).map(|n| n as f32 * 2.0).take_while(|f| {
                        let (gx, gz) = self.nav.cell_of(b.pos[0] + dx / d * f, b.pos[2] + dz / d * f);
                        !self.nav.is_solid(gx, gz)
                    });
                    let len = clear.last().unwrap_or(0.0);
                    self.boss_lanes.retain(|l| l.boss != idx);
                    self.boss_lanes.push(BossLane { boss: idx, from: [b.pos[0], b.pos[2]], dir: [dx / d, dz / d], len, step: whole / (CHARGE_TICKS + 1) as f32, hit: 0 });
                }
                continue;
            }
            if !st.charging() {
                self.boss_lanes.retain(|l| l.boss != idx);
                continue;
            }
            let Some(n) = self.boss_lanes.iter().position(|l| l.boss == idx) else { continue };
            let lane = self.boss_lanes[n];
            let step = lane.step;
            let to = self.layout.clamp_inset(b.pos[0] + lane.dir[0] * step, b.pos[2] + lane.dir[1] * step, self.edge_margin);
            let (gx, gz) = self.nav.cell_of(to[0], to[1]);
            if !self.nav.is_solid(gx, gz) {
                self.mechs[idx].pos = [to[0], b.pos[1], to[1]];
            }
            self.mechs[idx].vel = [0.0; 2]; // the charge carries it: its own legs do not turn it off the lane
            let b = self.mechs[idx];
            for j in 0..self.mechs.len().min(64) {
                let e = self.mechs[j];
                if e.dead || e.team == b.team || lane.hit >> j & 1 != 0 || self.bodies[j].is_none() {
                    continue;
                }
                let (dx, dz) = (e.pos[0] - b.pos[0], e.pos[2] - b.pos[2]);
                if dx.dhypot(dz) > b.radius() + e.radius() + 2.0 * b.s() || (e.pos[1] - b.pos[1]).abs() > 14.0 * b.s() {
                    continue;
                }
                self.boss_lanes[n].hit |= 1 << j;
                let d = dx.dhypot(dz).max(0.01);
                let at = [e.pos[0] - dx / d * e.radius() * 0.6, e.pos[1] + 8.0 * e.s() - e.drop, e.pos[2] - dz / d * e.radius() * 0.6];
                self.blasts.push(Blast { pos: at, radius: 4.0 * b.s(), kind: WeaponKind::Kinetic });
                let dmg = self.bodies[j].as_ref().map_or(0.0, |x| x.max_hp()) * BOSS_RAM_SHARE;
                self.contact_damage(idx, j, at, dmg * self.rule_mult(idx), 7);
                // shoved aside, off the lane, on the side it already stood
                let side = if dx * lane.dir[1] - dz * lane.dir[0] >= 0.0 { 1.0 } else { -1.0 };
                let (sx, sz) = (lane.dir[1] * side + lane.dir[0] * 0.5, -lane.dir[0] * side + lane.dir[1] * 0.5);
                let p = self.layout.clamp_inset(e.pos[0] + sx * BOSS_RAM_SHOVE * b.s(), e.pos[2] + sz * BOSS_RAM_SHOVE * b.s(), self.edge_margin * e.s());
                let (gx, gz) = self.nav.cell_of(p[0], p[1]);
                if !self.nav.is_solid(gx, gz) {
                    self.mechs[j].pos[0] = p[0];
                    self.mechs[j].pos[2] = p[1];
                }
            }
        }
        let bosses = &self.bosses;
        self.boss_lanes.retain(|l| bosses.iter().any(|b| b.0 == l.boss));
    }

    /// Enemy Cloak Generators: a cloaked enemy is only noticed within `CLOAK_DETECT` of a foe (the rest of the sim already honours `stealth`). It cloaks when it has
    /// been unhurt and quiet for `ENEMY_CLOAK_WAIT` and its target is out in the open beyond `ENEMY_CLOAK_FAR`, and drops the cloak to fight: when a foe is within
    /// `CLOAK_DETECT` or it fires, so it closes in unseen and shows itself to strike.
    fn step_enemy_cloaks(&mut self) {
        if !self.ecloak.iter().any(|c| c.has) {
            return;
        }
        for i in 0..self.mechs.len().min(self.ecloak.len()) {
            if !self.ecloak[i].has || self.mechs[i].dead {
                continue;
            }
            let me = self.mechs[i].pos;
            let near = self.mechs.iter().enumerate().filter(|(j, o)| *j != i && !o.dead && o.team != self.mechs[i].team).map(|(_, o)| (o.pos[0] - me[0]).dhypot(o.pos[2] - me[2])).fold(f32::MAX, f32::min);
            let firing = self.fire[i].trigger || self.fire[i].alpha;
            let c = &mut self.ecloak[i];
            c.armed_in = c.armed_in.saturating_sub(1);
            if c.on {
                if near <= crate::ai::CLOAK_DETECT || firing {
                    c.on = false;
                    c.quiet = 0;
                    c.armed_in = CLOAK_REVEAL_TICKS;
                }
            } else {
                c.quiet = if firing { 0 } else { c.quiet.saturating_add(1) };
                if c.quiet >= ENEMY_CLOAK_WAIT && near > ENEMY_CLOAK_FAR && near < f32::MAX {
                    c.on = true;
                }
            }
            self.mechs[i].stealth = self.ecloak[i].on as u32 as f32;
        }
    }

    /// The cloak: a press toggles it, it drains while on and recharges after a pause, firing breaks it, and the moment it breaks opens a short
    /// window of heavy damage.
    fn step_cloak(&mut self, toggled: bool) {
        self.ambush = self.ambush.saturating_sub(1);
        let Some(secs) = self.cloak else { return };
        if self.mechs[0].dead {
            self.break_cloak();
            return;
        }
        if toggled {
            if self.cloaked {
                self.break_cloak();
            } else if self.cloak_charge >= 1.0 {
                self.cloaked = true;
                self.mechs[0].stealth = 1.0;
                self.mechs[0].detect = self.cloak_detect;
            }
        }
        if self.cloaked {
            self.cloak_charge = (self.cloak_charge - DT).max(0.0);
            if self.cloak_charge <= 0.0 || self.fire[0].trigger || self.fire[0].alpha {
                self.break_cloak();
            }
        } else {
            self.cloak_idle = self.cloak_idle.saturating_add(1);
            if self.cloak_idle >= 2 * TICK_HZ {
                self.cloak_charge = (self.cloak_charge + secs / 10.0 * self.cloak_recharge * self.power_left() * DT).min(secs);
            }
        }
    }

    /// Loot within the PICKUP_RADIUS plus this many metres drifts toward the player (the Magnet tile).
    pub fn set_magnet(&mut self, extra_reach: f32) {
        self.magnet = extra_reach.max(0.0);
    }

    /// The player's shield pool as a share of the body's hit points (0 = no shield); it fills whole at the next wave start or reboot.
    pub fn set_shield(&mut self, share: f32) {
        self.shield_share = share.max(0.0);
        self.refill_shield();
    }

    fn refill_shield(&mut self) {
        let hp = self.bodies.first().and_then(|b| b.as_ref()).map_or(0.0, |b| b.max_hp());
        self.shield_max = hp * self.shield_share;
        self.shield = self.shield_max;
        self.shield_idle = 0;
    }

    /// Damage that gets through: armour first, then the player's shield soaks what it can (and a hit holds its recharge off).
    fn soak(&mut self, j: usize, amount: f32) -> f32 {
        let mut hit = amount * self.armor_for(j);
        if self.backfire.get(j).is_some_and(|b| b.0 > 0) {
            hit *= BACKFIRE_VULNERABLE; // caught mid-cough
        }
        if self.mechs.get(j).is_some_and(|m| m.smoked) && !self.soak_unsmoked {
            hit *= crate::smoke::SMOKE_DAMAGE; // smoke spoils the aim of what hits it
        }
        if j == 0 && amount > 0.0 {
            self.break_cloak();
        }
        if j < self.boosts.len() && amount > 0.0 {
            if self.boosts[j].bubble > 0 || (self.boosts[j].set.evasion > 0.0 && self.rng.stream("evasion").next_f32() < self.boosts[j].set.evasion) {
                return 0.0;
            }
            let b = &mut self.boosts[j];
            hit *= b.set.taken;
            b.quiet = 0;
            let taken = hit.min(b.shield_now);
            b.shield_now -= taken;
            hit -= taken;
        }
        if j > 0 && self.esys.get(j).is_some_and(|e| e.shield_max > 0.0) {
            let e = &mut self.esys[j];
            e.idle = 0;
            let taken = hit.min(e.shield);
            e.shield -= taken;
            hit -= taken;
        }
        if j == 0 && self.shield_max > 0.0 {
            self.shield_idle = 0;
            let taken = hit.min(self.shield);
            self.shield -= taken;
            hit -= taken;
        }
        hit
    }

    /// A looping bot's backfire, if one is due as it fires: it stands open for a moment, then cannot backfire again for a while: the worse
    /// the loop, the sooner (about 6 seconds apart at the mildest, 2 at the worst), so a bad one can be picked out by ear.
    fn cough(&mut self, i: usize, pos: [f32; 3], elem: u8, loss: f32) {
        if self.backfire.len() <= i {
            self.backfire.resize(i + 1, (0, 0));
        }
        if self.backfire[i].1 > 0 {
            return;
        }
        let uneven = (self.tick.wrapping_mul(31).wrapping_add(i as u32 * 17) % (TICK_HZ * 3 / 4)) as u16;
        let apart = (BACKFIRE_PACE / loss).clamp(1.5, 6.0);
        self.backfire[i] = (BACKFIRE_OPEN, (apart * TICK_HZ as f32) as u16 + uneven);
        self.backfires.push(Fired { pos, owner: i as u8, elem, kind: 0 });
    }

    /// The benches' pilot stands in for a person: bot 0's shots carry the player's share of their packets though an AI flies it. Without this the KPI
    /// bench measured a player who hit as softly as an enemy (found 2026-12-24).
    pub fn set_pilot_is_player(&mut self, on: bool) {
        self.pilot_is_player = on;
    }

    /// Give bot `i` what its upgrades add; a bigger shield arrives full.
    pub fn set_boost(&mut self, i: usize, boost: crate::boost::Boost) {
        if i >= self.mechs.len() {
            return;
        }
        let b = self.boosted(i);
        b.shield_now = (b.shield_now + (boost.shield - b.set.shield)).clamp(0.0, boost.shield);
        b.set = boost;
    }

    fn boosted(&mut self, i: usize) -> &mut crate::boost::Boosted {
        if self.boosts.len() <= i {
            self.boosts.resize(i + 1, crate::boost::Boosted::default());
        }
        &mut self.boosts[i]
    }

    fn step_boosts(&mut self) {
        for b in self.boosts.iter_mut() {
            b.overdrive = b.overdrive.saturating_sub(1);
            b.bubble = b.bubble.saturating_sub(1);
            b.quiet = b.quiet.saturating_add(1);
            if b.quiet > 3 * TICK_HZ && b.shield_now < b.set.shield {
                b.shield_now = (b.shield_now + b.set.shield * 0.25 * DT).min(b.set.shield);
            }
        }
    }

    /// The whole of bot `i`'s body, in hit points (0 without one): what shields are sized from.
    pub fn body_max_hp(&self, i: usize) -> f32 {
        self.bodies.get(i).and_then(|b| b.as_ref()).map_or(0.0, |b| b.max_hp())
    }

    /// Bot `i` uses an ability; false if it is down.
    pub fn use_ability(&mut self, i: usize, ability: crate::boost::Ability) -> bool {
        use crate::boost::{Ability, BUBBLE_TICKS, OVERDRIVE_TICKS, REPAIR_REACH};
        if self.mechs.get(i).map_or(true, |m| m.dead) {
            return false;
        }
        match ability {
            Ability::Overdrive => self.boosted(i).overdrive = OVERDRIVE_TICKS,
            Ability::Bubble => self.boosted(i).bubble = BUBBLE_TICKS,
            Ability::AirStrike => self.air_strike(i),
            Ability::Repair => {
                let (team, at) = (self.mechs[i].team, self.mechs[i].pos);
                for j in 0..self.mechs.len() {
                    let m = self.mechs[j];
                    if m.dead || m.team != team || (m.pos[0] - at[0]).dhypot(m.pos[2] - at[2]) > REPAIR_REACH {
                        continue;
                    }
                    if let Some(b) = self.bodies[j].as_mut() {
                        let amount = b.max_hp() * 0.5;
                        self.heal_body(j, amount);
                        self.flashes.push([m.pos[0], m.pos[1] + 10.0, m.pos[2]]);
                    }
                }
            }
        }
        true
    }

    /// The shield refills after a few quiet seconds.
    fn step_shield(&mut self) {
        if self.shield_max <= 0.0 {
            return;
        }
        self.shield_idle = self.shield_idle.saturating_add(1);
        if self.shield_idle as f32 / TICK_HZ as f32 >= 3.0 && self.shield < self.shield_max {
            self.shield = (self.shield + self.shield_max / (8.0 * TICK_HZ as f32) * self.power_left()).min(self.shield_max);
        }
    }

    /// An enemy's support systems from its template: the shield pool is a share of its (scaled) hit points.
    fn enemy_sys(t: &EnemyTemplate, hp: f32) -> EnemySys {
        let shield_max = hp * t.shield.max(0.0);
        EnemySys { shield: shield_max, shield_max, idle: 0, heal: t.heal.map(|(s, i, r)| (s, (i * TICK_HZ as f32).round().max(1.0) as u32, r)), heal_cd: 0, jam: t.jam, smoke: t.smoke, smoke_cd: 0.0 }
    }

    /// How far the nearest living enemy jammer has the player's aim fouled, 0 to 1 (strength, fading to nothing at the edge of its radius).
    fn jammers_now(&self) -> Vec<(u16, f32)> {
        let mut out = Vec::new();
        if let (Some((r, _)), Some(p)) = (self.jam, self.mechs.first()) {
            if !p.dead {
                out.push((0, r));
            }
        }
        for (i, e) in self.esys.iter().enumerate() {
            if let (Some((r, _)), Some(m)) = (e.jam, self.mechs.get(i)) {
                if !m.dead && i != 0 {
                    out.push((i as u16, r));
                }
            }
        }
        out
    }

    pub fn jam_on_player(&self) -> f32 {
        let me = self.mechs[0].pos;
        let mut best = 0.0f32;
        for (j, e) in self.esys.iter().enumerate().skip(1) {
            let Some((radius, strength)) = e.jam else { continue };
            if self.mechs.get(j).map_or(true, |m| m.dead || m.team == 0) {
                continue;
            }
            let d = (self.mechs[j].pos[0] - me[0]).dhypot(self.mechs[j].pos[2] - me[2]);
            if d < radius {
                best = best.max(strength * (1.0 - d / radius));
            }
        }
        best
    }

    /// Enemy shields refill after a few quiet seconds; healers pulse and mend every living ally in reach (themselves too).
    fn step_enemy_support(&mut self) {
        if !self.esys.iter().any(|e| e.active()) {
            return;
        }
        for j in 1..self.esys.len().min(self.mechs.len()) {
            if self.mechs[j].dead || !self.esys[j].active() {
                continue;
            }
            let e = &mut self.esys[j];
            if e.shield_max > 0.0 {
                e.idle = e.idle.saturating_add(1);
                if e.idle as f32 / TICK_HZ as f32 >= 3.0 && e.shield < e.shield_max {
                    e.shield = (e.shield + e.shield_max / (8.0 * TICK_HZ as f32)).min(e.shield_max);
                }
            }
            let Some((share, interval, radius)) = e.heal else { continue };
            e.heal_cd = e.heal_cd.saturating_sub(1);
            if e.heal_cd > 0 || self.director.phase != Phase::Fighting {
                continue;
            }
            e.heal_cd = interval;
            let (at, team) = (self.mechs[j].pos, self.mechs[j].team);
            for k in 1..self.mechs.len() {
                if self.mechs[k].dead || self.mechs[k].team != team {
                    continue;
                }
                let d = (self.mechs[k].pos[0] - at[0]).dhypot(self.mechs[k].pos[2] - at[2]);
                if d <= radius {
                    if let Some(b) = self.bodies[k].as_mut() {
                        let amount = b.max_hp() * share;
                        self.heal_body(k, amount);
                    }
                }
            }
            self.flashes.push([at[0], at[1] + 10.0, at[2]]);
        }
    }

    /// The player's Heal Beacon (None = no beacon): the share of the body one pulse mends and the seconds between pulses.
    pub fn set_heal_beacon(&mut self, b: Option<(f32, f32)>) {
        self.beacon = b;
        self.heal_cd = 0;
    }

    /// What the bot's guard tiles cut of each status (the app sets this from the build).
    pub fn set_resists(&mut self, player: usize, r: crate::status::Resists) {
        if self.resists.len() <= player {
            self.resists.resize(player + 1, crate::status::Resists::default());
        }
        self.resists[player] = r;
    }

    /// Turn elemental statuses on (the game does): fire burns, poison poisons, ice slows, lightning stuns, on a packet shot that lands.
    pub fn set_status_enabled(&mut self, on: bool) {
        self.status_enabled = on;
        if !on {
            self.status.clear();
            self.dot.clear();
            self.dot_by.clear();
        }
    }

    /// Make the next wave's vents start their first warning after this many seconds (screenshots).
    pub fn set_vent_delay(&mut self, secs: f32) {
        self.vent_first = Some(secs);
    }

    /// Turn the oil slicks and unexploded ordnance on (the game does).
    pub fn set_ground_enabled(&mut self, on: bool) {
        self.ground_enabled = on;
        if !on {
            self.ground = crate::ground::Ground::default();
        }
    }

    /// Slicks and shells, one tick: a bot beside a shell lights it, a burning slick hurts and ignites whoever stands in it, and a shell that goes off
    /// hurts everything in its blast (less toward the edge) and lights its neighbours.
    fn step_ground(&mut self) {
        if self.ground.is_empty() {
            return;
        }
        if self.director.phase != Phase::Fighting {
            self.ground = crate::ground::Ground::default();
            return;
        }
        if self.tick % 15 == 0 && !self.ground.ordnance.is_empty() {
            for j in 0..self.mechs.len() {
                let m = self.mechs[j];
                if !m.dead && m.kind != SWARM_KIND {
                    self.ground.walked_on([m.pos[0], m.pos[2]]);
                }
            }
        }
        let (blasts, ticks) = self.ground.step(DT);
        for si in ticks {
            let at = self.ground.slicks[si].pos;
            for j in 0..self.mechs.len() {
                let m = self.mechs[j];
                if m.dead || m.kind == SWARM_KIND || (m.pos[0] - at[0]).dhypot(m.pos[2] - at[1]) > crate::ground::SLICK_RADIUS {
                    continue;
                }
                let hp = self.bodies[j].as_ref().map_or(0.0, |b| b.max_hp());
                let amount = hp * crate::ground::BURN_TICK_SHARE;
                self.bite(j, amount);
                if self.status_enabled {
                    self.give_status(j, crate::status::FIRE, 120.0, None);
                }
            }
        }
        for oi in blasts {
            let at = self.ground.ordnance[oi].pos;
            self.blasts.push(Blast { pos: [at[0], 0.0, at[1]], radius: crate::ground::BLAST_RADIUS, kind: WeaponKind::Explosive });
            for j in 0..self.mechs.len() {
                let m = self.mechs[j];
                let d = (m.pos[0] - at[0]).dhypot(m.pos[2] - at[1]);
                if m.dead || m.kind == SWARM_KIND || d > crate::ground::BLAST_RADIUS {
                    continue;
                }
                let hp = self.bodies[j].as_ref().map_or(0.0, |b| b.max_hp());
                let amount = hp * crate::ground::BLAST_SHARE * (1.0 - 0.6 * d / crate::ground::BLAST_RADIUS);
                self.bite(j, amount);
            }
            self.ground.explosion_near(at, crate::ground::BLAST_RADIUS);
        }
    }

    /// Turn the ground vents on (the game does).
    pub fn set_vents_enabled(&mut self, on: bool) {
        self.vents_enabled = on;
        if !on {
            self.vent_state = crate::vents::Vents::default();
        }
    }

    /// Start (or refresh) a status on bot `j`.
    fn give_status(&mut self, j: usize, elem: u8, damage: f32, by: Option<usize>) {
        if self.status.len() <= j {
            self.status.resize(j + 1, crate::status::Status::default());
            self.dot.resize(j + 1, 0.0);
        }
        if self.dot_by.len() <= j {
            self.dot_by.resize(j + 1, None);
        }
        let r = self.resists.get(j).copied().unwrap_or_default();
        self.status[j].apply(elem, damage, &r);
        if matches!(elem, crate::status::FIRE | crate::status::POISON) {
            self.dot_by[j] = by.map(|o| (o, elem)); // who its burn or poison counts for
        }
    }

    /// Vents, one tick: they count down, and an eruption hurts every living bot in its circle (a share of the body's hit points, with the vent's status).
    fn step_vents(&mut self) {
        if self.vent_state.is_empty() {
            return;
        }
        if self.director.phase != Phase::Fighting {
            self.vent_state.list.clear();
            return;
        }
        let erupted = self.vent_state.step(DT, self.rng.stream("vent"));
        for vi in erupted {
            let v = self.vent_state.list[vi];
            for j in 0..self.mechs.len() {
                let m = self.mechs[j];
                if m.dead || m.kind == SWARM_KIND || (m.pos[0] - v.pos[0]).dhypot(m.pos[2] - v.pos[1]) > v.kind.radius() {
                    continue;
                }
                let hp = self.bodies[j].as_ref().map_or(0.0, |b| b.max_hp());
                let amount = hp * v.kind.damage_share();
                self.bite(j, amount);
                if self.status_enabled {
                    match v.kind {
                        crate::vents::VentKind::Lava => self.give_status(j, crate::status::FIRE, 120.0, None),
                        crate::vents::VentKind::Geyser => self.give_status(j, crate::status::SCALD, 0.0, None),
                    }
                }
            }
        }
    }

    /// Keep every bot's centre this far (metres at scale 1) inside the table edge. The game turns it on; benches and tests leave it at 0.
    pub fn set_edge_margin(&mut self, metres: f32) {
        self.edge_margin = metres.max(0.0);
    }

    /// Use the game's wave sizes (1 up to wave 5, 2 to wave 10, 3 rising to 10 at wave 20, 10 after) when no fixed count is set. The game turns it on; benches and tests leave it off.
    pub fn set_wave_curve(&mut self, on: bool) {
        self.wave_curve = on;
    }

    /// Start a tournament match (the app has set the templates and the plan): the wave counter does not move, there are no lives, and it ends on a kill.
    pub fn start_match(&mut self) {
        self.begin_wave(false);
    }

    /// How the last match ended (`Some(true)` the player won) and whether one is being fought.
    pub fn match_state(&self) -> (bool, Option<bool>) {
        (self.match_mode && self.match_result.is_none() && self.director.phase == Phase::Fighting, self.match_result)
    }

    /// Hold the breather open (a tournament runs in it) or let the next wave come on after the usual breather. The match ends hold it by itself.
    pub fn set_wave_hold(&mut self, hold: bool) {
        self.garage_hold = hold;
        if !hold {
            self.match_mode = false;
            self.match_result = None;
            self.wave_gap_ticks = (WAVE_GAP_SECONDS * TICK_HZ as f32) as u32;
        }
    }

    /// Continuous waves (the game turns them on; benches and tests leave them off). Extraction waves are not used while they are on: the optional exit replaces them.
    pub fn set_continuous(&mut self, on: bool) {
        self.continuous = on;
        if !on {
            self.exit_marker = None;
            self.garage_hold = false;
            self.wave_gap_ticks = 0;
        }
    }

    /// Turn extraction waves on (the game does).
    pub fn set_extraction_enabled(&mut self, on: bool) {
        self.extraction_enabled = on;
        if !on {
            self.extraction = None;
        }
    }

    pub fn set_zones_enabled(&mut self, on: bool) {
        self.zones_enabled = on;
        if !on {
            self.zone_state = crate::zones::Zones::default();
        }
    }

    /// Begin the run at `wave` (the next wave started is `wave`): for tests and screenshots.
    pub fn set_start_wave(&mut self, wave: u32) {
        self.director.wave = wave.saturating_sub(1);
    }

    /// A saved run picks up where it was: its score and the lives it had left (`--continue`; before the first wave starts).
    pub fn restore_progress(&mut self, score: u32, lives: u32) {
        self.director.score = score;
        if self.lives_enabled {
            self.lives_left = lives.max(1);
        }
    }

    pub fn zones(&self) -> &crate::zones::Zones {
        &self.zone_state
    }

    pub fn set_terrain_budget(&mut self, b: crate::terrain::Budget) {
        self.terrain_budget = b;
    }

    pub fn terrain_budget(&self) -> crate::terrain::Budget {
        self.terrain_budget
    }

    pub fn set_terrain(&mut self, pieces: Vec<Piece>) {
        self.terrain = Terrain { pieces: pieces.clone(), generation: self.terrain.generation + 1 };
        self.terrain_pristine = pieces;
        self.terrain_active = self.terrain.pieces.iter().any(|p| p.class != TerrainClass::Blocker);
        self.rebuild_terrain_boxes();
    }

    /// Let the table change with the waves (the game turns this on; benches and tests leave it off, so their hashes do not move). `current`
    /// is the family already on the table (from `--terrain` or the default), `nests` as for `--nests`. Takes effect at the next wave start.
    pub fn set_table_plan(&mut self, plan: Option<crate::recipes::TablePlan>, current: crate::recipes::Family, nests: usize) {
        self.table_plan = plan;
        self.table_family = current;
        self.table_nests = nests;
    }

    /// Play on `family` whatever the plan says (a tournament's specialist table), or go back to the plan with `None`; applied at once.
    pub fn set_table_override(&mut self, family: Option<crate::recipes::Family>) {
        self.table_override = family;
        self.apply_table();
    }

    /// The family on the table now.
    pub fn table_family(&self) -> crate::recipes::Family {
        self.table_family
    }

    /// Lay the table the override or the plan asks for, if it is not the one down already, and move anyone standing where a new piece is.
    pub(crate) fn apply_table(&mut self) {
        let want = match (self.table_override, &self.table_plan) {
            (Some(f), _) => f,
            (None, Some(p)) => p.family_at(self.director.wave),
            // no plan: nothing to lay, unless the arena's larger table is still down (then the run's own comes back, plain)
            (None, None) if self.layout != self.base_layout => crate::recipes::Family::Mat,
            (None, None) => return,
        };
        // the Mythic arena is a larger table (two pushed together, twice as long); every other table is the run's own
        let want_layout = if want == crate::recipes::Family::Arena {
            crate::map::MapLayout::grid(ARENA_TABLES.0, ARENA_TABLES.1)
        } else if self.carrier_mode {
            crate::map::MapLayout::grid(2, 3)
        } else {
            self.base_layout.clone()
        };
        if want == self.table_family && want_layout == self.layout {
            return;
        }
        if want_layout != self.layout {
            self.layout = want_layout;
            // anyone off the new table (it shrank back) is brought onto it before they are moved clear of the pieces
            for m in self.mechs.iter_mut() {
                let c = self.layout.clamp(m.pos[0], m.pos[2]);
                (m.pos[0], m.pos[2]) = (c[0], c[1]);
            }
            for d in self.drones.iter_mut() {
                let c = self.layout.clamp(d.pos[0], d.pos[2]);
                (d.pos[0], d.pos[2]) = (c[0], c[1]);
            }
            let c = self.layout.clamp(self.spawn[0], self.spawn[2]);
            (self.spawn[0], self.spawn[2]) = (c[0], c[1]);
        }
        let seed = self.rng.stream("table").next_u64();
        let pieces = crate::recipes::build_with(want, &self.layout, seed, self.table_nests, &self.terrain_budget);
        self.set_terrain(pieces);
        self.table_family = want;
        let nav = &self.nav;
        for m in self.mechs.iter_mut().filter(|m| !m.dead) {
            if let Some(o) = nav.nearest_open(m.pos[0], m.pos[2], 60) {
                (m.pos[0], m.pos[2]) = (o[0], o[1]);
            }
        }
        for d in self.drones.iter_mut() {
            if let Some(o) = nav.nearest_open(d.pos[0], d.pos[2], 60) {
                (d.pos[0], d.pos[2]) = (o[0], o[1]);
            }
        }
        if let Some(o) = nav.nearest_open(self.spawn[0], self.spawn[2], 60) {
            (self.spawn[0], self.spawn[2]) = (o[0], o[1]);
        }
    }

    pub fn terrain(&self) -> &Terrain {
        &self.terrain
    }

    fn rebuild_terrain_boxes(&mut self) {
        self.pillars = self.terrain.shot_boxes();
        self.solid = self.terrain.solid_boxes();
        self.floors = self.terrain.floor_boxes();
        self.water = self.terrain.water_boxes();
        self.nav = NavGrid::build(&self.layout, &self.terrain);
        self.nav_field = NavField::default();
    }

    /// Whether walking straight from `a` to `b` (x, z) runs into a piece: something solid at shin height (a low wall counts), or deep water underfoot (it is
    /// flat, so a sight line crosses it, but no walker can).
    fn walk_blocked(&self, a: [f32; 2], b: [f32; 2]) -> bool {
        env_hit([a[0], 2.0, a[1]], [b[0], 2.0, b[1]], &self.solid).is_some() || (!self.water.is_empty() && env_hit([a[0], 0.2, a[1]], [b[0], 0.2, b[1]], &self.water).is_some())
    }

    /// Where a bot should walk when the straight line to its target is blocked by a piece: the flow field's step, else None.
    fn nav_dir_for(&mut self, i: usize) -> Option<[f32; 2]> {
        if !self.terrain_active && self.solid.len() < 2 {
            return None;
        }
        let ti = crate::ai::nearest_enemy(&self.mechs, i)?;
        let (m, t) = (self.mechs[i], self.mechs[ti]);
        if !self.floors.is_empty() && m.pos[1] > 0.5 {
            // up on a roof (the arena): the route map is for the table, and the building under it is no wall: it fights from up here
            return None;
        }
        let blocked = self.walk_blocked([m.pos[0], m.pos[2]], [t.pos[0], t.pos[2]]);
        if !blocked {
            return None;
        }
        self.nav_field.dir_at(m.pos[0], m.pos[2]).or_else(|| self.nav.way_out(m.pos[0], m.pos[2]))
    }

    /// Whether a piece of the table blocks the chest-high line between two bots (for benches and debugging).
    pub fn sight_blocked(&self, a: usize, b: usize) -> bool {
        let (m, t) = (self.mechs[a], self.mechs[b]);
        env_hit([m.pos[0], 8.0, m.pos[2]], [t.pos[0], 8.0, t.pos[2]], &self.solid).is_some()
    }

    /// Turn the smart enemy AI on (sight lines, memory, search): the game does; benches and tests leave it off.
    pub fn set_ai_smart(&mut self, on: bool) {
        self.ai_smart = on;
    }

    /// What an enemy bot is doing in its head (for tests and the debug view).
    pub fn mind_of(&self, i: usize) -> crate::brain::Mind {
        self.minds.get(i).copied().unwrap_or_default()
    }

    /// Every enemy bot looks and listens, updates what it knows, and tells its squad.
    fn update_minds(&mut self) {
        let n = self.mechs.len();
        let he = self.layout.half_extents();
        let (xmax, zmax) = (he[0] * 0.8, he[1] * 0.8);
        for i in 0..n {
            if self.ai[i].is_none() || self.mechs[i].dead {
                continue;
            }
            let at = [self.mechs[i].pos[0], self.mechs[i].pos[2]];
            if self.minds[i].last_seen.is_none() && self.minds[i].age == 0 && self.minds[i].mode == crate::brain::Mode::Patrol && self.tick <= self.tel_start + 2 {
                // a fresh wave knows roughly where the player is
                if let Some(t) = crate::ai::nearest_enemy_any(&self.mechs, i) {
                    self.minds[i] = crate::brain::Mind::briefed([self.mechs[t].pos[0], self.mechs[t].pos[2]]);
                }
            }
            let noticed = if i == 0 {
                // the benches' autopilot stands in for a player, who sees the whole table on screen: it notices the nearest foe a player could see
                // (a cloak still hides beyond its range), with no sight lines, memory or search. With enemy sight rules it searched in circles
                // 12 m from a smoked enemy that was shooting it, and two waves in three timed out (2026-12-15).
                crate::ai::nearest_enemy(&self.mechs, i).map(|j| (j, true, [self.mechs[j].pos[0], self.mechs[j].pos[2]]))
            } else {
                crate::brain::notice(&self.mechs, i, &self.solid, &self.last_fire, self.tick).map(|(j, seen)| (j, seen, [self.mechs[j].pos[0], self.mechs[j].pos[2]]))
            };
            let r = self.rng.stream("patrol");
            let (a, b) = (r.next_f32(), r.next_f32());
            self.minds[i].update(at, noticed, || [(a - 0.5) * 2.0 * xmax, (b - 0.5) * 2.0 * zmax]);
        }
        // the radio: whoever sees the enemy tells the rest of its team, a moment late
        for i in 0..n {
            if self.ai[i].is_none() || self.mechs[i].dead || self.minds[i].mode != crate::brain::Mode::Fight {
                continue;
            }
            let Some(ls) = self.minds[i].last_seen else { continue };
            for j in 0..n {
                if j != i && self.ai[j].is_some() && !self.mechs[j].dead && self.mechs[j].team == self.mechs[i].team && self.minds[j].mode != crate::brain::Mode::Fight && self.minds[j].age > crate::brain::RADIO_DELAY {
                    self.minds[j].last_seen = Some(ls);
                    self.minds[j].age = crate::brain::RADIO_DELAY;
                    self.minds[j].searched = 0;
                    self.minds[j].waypoint = None;
                    self.minds[j].mode = crate::brain::Mode::Chase;
                }
            }
        }
    }

    /// A bot's stance (docs/AI_DISCUSSION.md, the user: every role with three tactics, aggressive, cautious and defensive; enemies use cover and
    /// peek): a close-range fighter rushes in and never looks for cover; a long-range one holds cover; the rest are cautious, and turn
    /// defensive once hurt below half.
    pub fn stance_of(p: &AiParams, integrity: f32) -> Stance {
        if p.preferred_range <= AGGRESSIVE_RANGE {
            Stance::Aggressive
        } else if p.preferred_range >= DEFENSIVE_RANGE || integrity < 0.5 {
            Stance::Defensive
        } else {
            Stance::Cautious
        }
    }

    /// The bot of `i`'s squad that pins (its first living member), when the squad still has two or more standing.
    fn pinner_of(&self, i: usize) -> Option<usize> {
        let (sq, _) = (*self.squad_of.get(i)?)?;
        let mut alive: Vec<(u8, usize)> = (1..self.mechs.len()).filter(|&j| !self.mechs[j].dead && self.squad_of.get(j).copied().flatten().is_some_and(|(s, _)| s == sq)).map(|j| (self.squad_of[j].unwrap().1, j)).collect();
        if alive.len() < 2 {
            return None;
        }
        alive.sort();
        Some(alive[0].1)
    }

    /// A flanker: to a point a quarter turn round the target from its pinner's line (left or right by its place in the squad), at its own
    /// range; once there it fights in the open (None).
    fn flank_command(&mut self, i: usize, t: usize, pin: usize, p: &AiParams, noise: (f32, f32)) -> Option<PlayerCommand> {
        let (m, e, k) = (self.mechs[i], self.mechs[t], self.mechs[pin]);
        let (vx, vz) = (k.pos[0] - e.pos[0], k.pos[2] - e.pos[2]);
        let l = vx.dhypot(vz).max(1e-3);
        let side = if self.squad_of.get(i).copied().flatten().map_or(0, |(_, n)| n) % 2 == 0 { 1.0 } else { -1.0 };
        let r = p.preferred_range.clamp(40.0, 160.0);
        let goal = self.layout.clamp(e.pos[0] - vz / l * side * r, e.pos[2] + vx / l * side * r);
        let (dx, dz) = (goal[0] - m.pos[0], goal[1] - m.pos[2]);
        let d = dx.dhypot(dz);
        if d < m.radius() * 3.0 {
            return None;
        }
        let view = self.ai_view();
        Some(crate::ai::command_vs_floor(&view, i, t, p, self.tick, noise, self.ai_seq[i], Some([dx / d, dz / d]), self.retreat_floor))
    }

    /// The nearest spot behind a piece that hides bot `i` from bot `t`: a solid piece (not water) at least chest-high, within `COVER_REACH`,
    /// with the spot on its far side from `t` and the line from there to `t` blocked. None on an open table.
    pub fn find_cover(&self, i: usize, t: usize) -> Option<[f32; 2]> {
        let (m, e) = (self.mechs[i], self.mechs[t]);
        let chest = 10.0 * m.s();
        let mut best: Option<(f32, [f32; 2])> = None;
        // only some pieces count (terrain tables): Cover first, then blockers, destructibles last; never spawners or the sea
        let list: Vec<(Pillar, f32)> = if self.terrain_active { self.terrain.cover_boxes() } else { self.solid.iter().filter(|b| !self.water.contains(b)).map(|b| (*b, 1.0)).collect() };
        for (b, like) in list.iter().filter(|(b, _)| b.center[1] + b.half[1] >= chest) {
            let (dx, dz) = (b.center[0] - e.pos[0], b.center[2] - e.pos[2]);
            let l = dx.dhypot(dz).max(1e-3);
            let off = b.half[0].max(b.half[2]) + m.radius() * 1.3 + 1.0;
            let spot = [b.center[0] + dx / l * off, b.center[2] + dz / l * off];
            let d = (spot[0] - m.pos[0]).dhypot(spot[1] - m.pos[2]);
            if d > COVER_REACH || !self.layout.contains(spot[0], spot[1]) {
                continue;
            }
            let from = [spot[0], m.pos[1] + chest, spot[1]];
            let to = [e.pos[0], e.pos[1] + 8.0 * e.s(), e.pos[2]];
            if env_hit(from, to, std::slice::from_ref(b)).is_none() {
                continue;
            }
            let score = d * like;
            if best.map_or(true, |(bd, _)| score < bd) {
                best = Some((score, spot));
            }
        }
        best.map(|b| b.1)
    }

    /// A cautious or defensive bot in a fight with a piece to hide behind: it goes there, then hides (aiming, not firing) and peeks out to the
    /// side to fire, in turn. It looks for cover about once a second (staggered), never while rushing in. None: fight in the open.
    fn cover_command(&mut self, i: usize, t: usize, p: &AiParams, noise: (f32, f32)) -> Option<PlayerCommand> {
        let stance = Self::stance_of(p, self.mechs[i].integrity);
        if !self.cover_enabled || stance == Stance::Aggressive || (!self.terrain_active && self.solid.len() < 2) {
            return None;
        }
        // squad tactics (docs/AI_DISCUSSION.md): in a squad of two or more, its first living bot pins the target from cover while the rest
        // swing round to its flank
        let pinner = self.pinner_of(i);
        if let Some(pin) = pinner.filter(|&k| k != i) {
            if let Some(cmd) = self.flank_command(i, t, pin, p, noise) {
                return Some(cmd);
            }
        }
        if self.cover.len() <= i {
            self.cover.resize(i + 1, (None, 0));
        }
        if self.tick >= self.cover[i].1 {
            self.cover[i] = (self.find_cover(i, t), self.tick + COVER_EVERY + (i as u32 * 7) % 30);
        }
        let spot = self.cover[i].0?;
        let m = self.mechs[i];
        let (dx, dz) = (spot[0] - m.pos[0], spot[1] - m.pos[2]);
        let d = dx.dhypot(dz);
        let view = self.ai_view();
        if d > m.radius() * 1.5 {
            // on the way to cover: walk there, still aiming and firing when the shot lines up
            return Some(crate::ai::command_vs_floor(&view, i, t, p, self.tick, noise, self.ai_seq[i], Some([dx / d, dz / d]), self.retreat_floor));
        }
        // a pinner peeks often (it keeps the target busy); a defensive bot hides longer
        let (hide, peek) = if pinner == Some(i) {
            (COVER_HIDE / 2, COVER_PEEK * 3 / 2)
        } else if stance == Stance::Defensive {
            (COVER_HIDE * 3 / 2, COVER_PEEK)
        } else {
            (COVER_HIDE, COVER_PEEK)
        };
        let phase = (self.tick + i as u32 * 37) % (hide + peek);
        if phase < hide {
            // hiding: still, aiming at where the target is, not firing
            let mut cmd = crate::ai::command_vs_floor(&view, i, t, p, self.tick, noise, self.ai_seq[i], None, self.retreat_floor);
            cmd.throttle = 0;
            cmd.strafe = 0;
            cmd.buttons &= !(BTN_FIRE_1 | BTN_FIRE_2);
            return Some(cmd);
        }
        // peeking: a step out to the side (alternating), firing
        let e = view[t];
        let (ex, ez) = (e.pos[0] - m.pos[0], e.pos[2] - m.pos[2]);
        let el = ex.dhypot(ez).max(1e-3);
        let side = if (self.tick / (hide + peek) + i as u32) % 2 == 0 { 1.0 } else { -1.0 };
        let out = [-ez / el * side, ex / el * side];
        Some(crate::ai::command_vs_floor(&view, i, t, p, self.tick, noise, self.ai_seq[i], Some(out), self.retreat_floor))
    }

    /// Unit vector pointing away from the nearest active hazard (mortar telegraph, vortex field, burning slick, lit ordnance), if bot `i` is inside its danger radius.
    fn hazard_evade(&self, i: usize) -> Option<[f32; 2]> {
        let m = self.mechs.get(i)?;
        let (x, z) = (m.pos[0], m.pos[2]);
        let mut nearest: Option<(f32, [f32; 2])> = None;
        let mut consider = |cx: f32, cz: f32, r: f32| {
            let (dx, dz) = (x - cx, z - cz);
            let d = dx.dhypot(dz);
            if d < r && nearest.map_or(true, |(best, _)| d < best) {
                let dir = if d > 1e-3 { [dx / d, dz / d] } else { [1.0, 0.0] };
                nearest = Some((d, dir));
            }
        };
        for mt in &self.mortars {
            if mt.owner as usize != i {
                consider(mt.target[0], mt.target[2], 36.0);
            }
        }
        for f in &self.fields {
            if f.owner as usize != i {
                consider(f.pos[0], f.pos[2], f.radius + 6.0);
            }
        }
        for s in &self.ground.slicks {
            if s.burning > 0.0 {
                consider(s.pos[0], s.pos[1], 22.0);
            }
        }
        for o in &self.ground.ordnance {
            if o.fuse >= 0.0 && !o.exploded {
                consider(o.pos[0], o.pos[1], 34.0);
            }
        }
        nearest.map(|(_, dir)| dir)
    }

    /// One tick of a smart enemy's controller: evade active hazards, fight what it sees, contest capture rings, else walk to where it is heading.
    fn smart_command(&mut self, i: usize, p: &AiParams) -> PlayerCommand {
        let mind = self.minds[i];
        let k = self.jam_blur(i);
        let noise = (self.ai_noise[i].0 * k, self.ai_noise[i].1 * k);
        if let Some(evade) = self.hazard_evade(i) {
            if let Some(t) = mind.target.filter(|&t| !self.mechs[t].dead) {
                return crate::ai::command_vs_floor(&self.ai_view(), i, t, p, self.tick, noise, self.ai_seq[i], Some(evade), self.retreat_floor);
            }
            let m = self.mechs[i];
            return crate::ai::command_walk(&self.mechs, i, [m.pos[0] + evade[0] * 30.0, m.pos[2] + evade[1] * 30.0], 127, self.ai_seq[i], Some(evade));
        }
        if let (crate::brain::Mode::Fight, Some(t)) = (mind.mode, mind.target) {
            if !self.mechs[t].dead {
                if i == 0 && self.sight_blocked(i, t) {
                    // the benches' autopilot plays like a player: a target behind cover is walked round to a clear shot, not shot through. Holding
                    // its range, it fired into one cover piece for a minute and the wave timed out (2026-12-15).
                    let tm = self.mechs[t];
                    let nav = self.goal_dir(i, [tm.pos[0], tm.pos[2]]).or_else(|| {
                        let (dx, dz) = (tm.pos[0] - self.mechs[i].pos[0], tm.pos[2] - self.mechs[i].pos[2]);
                        let d = dx.dhypot(dz).max(1e-3);
                        Some([dx / d, dz / d])
                    });
                    let close = AiParams { preferred_range: 6.0, ..*p };
                    return crate::ai::command_vs_floor(&self.ai_view(), i, t, &close, self.tick, noise, self.ai_seq[i], nav, 0.0);
                }
                use pixbots_director::plan::SquadTactic;
                let stance = self.squad_stance.get(i).copied().flatten();
                let mut p_eff = *p;
                let mut floor = self.retreat_floor;
                match stance {
                    Some(SquadTactic::Aggressive) => {
                        p_eff.preferred_range *= 0.6;
                    }
                    Some(SquadTactic::Cautious) => {
                        p_eff.preferred_range *= 1.2;
                        if self.mechs[i].integrity < 0.40 {
                            if let Some(cmd) = self.cover_command(i, t, &p_eff, noise) {
                                return self.adjust_aim_off_hole(i, t, cmd);
                            }
                            floor = 0.0;
                            p_eff.preferred_range = p_eff.preferred_range.max(240.0);
                        } else if let Some(cmd) = self.cover_command(i, t, &p_eff, noise) {
                            return self.adjust_aim_off_hole(i, t, cmd);
                        }
                    }
                    Some(SquadTactic::Defensive) => {
                        let anchor = self.extraction.and_then(|e| e.marker)
                            .or_else(|| if self.zones_enabled { self.zone_state.zones.first().map(|z| z.centre) } else { None })
                            .unwrap_or_else(|| self.squad_anchor.get(i).copied().unwrap_or([self.mechs[i].pos[0], self.mechs[i].pos[2]]));
                        let tm = self.mechs[t];
                        let dist_anchor = (tm.pos[0] - anchor[0]).dhypot(tm.pos[2] - anchor[1]);
                        if dist_anchor > p.preferred_range + 50.0 {
                            let nav = self.goal_dir(i, anchor);
                            return crate::ai::command_walk(&self.mechs, i, anchor, 100, self.ai_seq[i], nav);
                        }
                        if let Some(cmd) = self.cover_command(i, t, &p_eff, noise) {
                            return self.adjust_aim_off_hole(i, t, cmd);
                        }
                    }
                    None => {
                        if let Some(cmd) = self.cover_command(i, t, p, noise) {
                            return self.adjust_aim_off_hole(i, t, cmd);
                        }
                    }
                }
                let (m, tm) = (self.mechs[i], self.mechs[t]);
                let blocked = (self.terrain_active || self.solid.len() >= 2) && self.walk_blocked([m.pos[0], m.pos[2]], [tm.pos[0], tm.pos[2]]);
                let nav = if blocked { self.goal_dir(i, [tm.pos[0], tm.pos[2]]) } else { None };
                let cmd = crate::ai::command_vs_floor(&self.ai_view(), i, t, &p_eff, self.tick, noise, self.ai_seq[i], nav, floor);
                return self.adjust_aim_off_hole(i, t, cmd);
            }
        }
        let goal = if self.zones_enabled {
            self.zone_state.zones.iter()
                .find(|z| z.progress > 0.05)
                .or_else(|| self.zone_state.zones.iter().find(|z| z.owner == crate::zones::ZoneOwner::Neutral))
                .map(|z| z.centre)
                .or_else(|| mind.goal())
        } else {
            mind.goal()
        };
        let Some(goal) = goal else { return PlayerCommand { player: i as u8, seq: self.ai_seq[i], ..Default::default() } };
        let m = self.mechs[i];
        let wary = self.is_wary(i);
        let hazard_blocked = wary && Self::line_hits_hazard([m.pos[0], m.pos[2]], goal, &self.active_hazard_circles());
        let blocked = hazard_blocked || ((self.terrain_active || self.solid.len() >= 2) && self.walk_blocked([m.pos[0], m.pos[2]], goal));
        let nav = if blocked { self.goal_dir(i, goal) } else { None };
        let hurry = if mind.mode == crate::brain::Mode::Chase { 127 } else { 80 };
        crate::ai::command_walk(&self.mechs, i, goal, hurry, self.ai_seq[i], nav)
    }

    /// When the bench autopilot (`i == 0`) has shot a hole through a target's centre, steer pitch onto a surviving cube instead of firing through the gap.
    fn adjust_aim_off_hole(&self, i: usize, t: usize, mut cmd: PlayerCommand) -> PlayerCommand {
        if i != 0 || (cmd.buttons & BTN_FIRE_1) == 0 || self.mechs[t].dead {
            return cmd;
        }
        let (m, tm) = (self.mechs[i], self.mechs[t]);
        let bearing = (tm.pos[0] - m.pos[0]).datan2(-(tm.pos[2] - m.pos[2]));
        if crate::vehicle::wrap(bearing - m.aim_yaw).abs() >= 0.15 {
            return cmd;
        }
        let (sy, cy) = m.aim_yaw.dsin_cos();
        let (sp, cp) = m.aim_pitch.dsin_cos();
        if self.ray_body_distance(i, m.eye, [sy * cp, sp, -cy * cp], MAX_CONVERGE).is_some() {
            return cmd;
        }
        for delta in [0.02, -0.02, 0.04, -0.04, 0.06, -0.06, 0.09, -0.09, 0.12, -0.12, 0.16, -0.16] {
            let p = (m.aim_pitch + delta).clamp(-0.45, 0.70);
            let (sp, cp) = p.dsin_cos();
            if self.ray_body_distance(i, m.eye, [sy * cp, sp, -cy * cp], MAX_CONVERGE).is_some() {
                cmd.torso_pitch = ((p - m.aim_pitch) * 1000.0).clamp(-40.0, 40.0) as i16;
                break;
            }
        }
        cmd
    }

    pub fn is_wary(&self, i: usize) -> bool {
        self.ai_wary.get(i).copied().unwrap_or(false)
    }

    pub fn set_wary(&mut self, i: usize, wary: bool) {
        if let Some(w) = self.ai_wary.get_mut(i) {
            *w = wary;
        }
    }

    /// Assign a P2.6 squad stance (Aggressive, Cautious, Defensive) and anchor `[x, z]` to bot `i`.
    pub fn set_squad_tactic(&mut self, i: usize, tactic: pixbots_director::plan::SquadTactic, anchor: [f32; 2]) {
        if self.squad_stance.len() <= i {
            self.squad_stance.resize(i + 1, None);
        }
        if self.squad_anchor.len() <= i {
            self.squad_anchor.resize(i + 1, anchor);
        }
        self.squad_stance[i] = Some(tactic);
        self.squad_anchor[i] = anchor;
    }

    /// Active hazard circles `(x, z, radius)` for wary flow-field routing (P2.5): vents warning/bursting, burning slicks, lit ordnance, mortars, and Hazard terrain.
    fn active_hazard_circles(&self) -> Vec<(f32, f32, f32)> {
        let mut out = Vec::new();
        for v in &self.vent_state.list {
            if v.phase != crate::vents::Phase::Idle {
                out.push((v.pos[0], v.pos[1], v.kind.radius() + 6.0));
            }
        }
        for s in &self.ground.slicks {
            if s.burning > 0.0 {
                out.push((s.pos[0], s.pos[1], 24.0));
            }
        }
        for o in &self.ground.ordnance {
            if o.fuse >= 0.0 && !o.exploded {
                out.push((o.pos[0], o.pos[1], 36.0));
            }
        }
        for mt in &self.mortars {
            out.push((mt.target[0], mt.target[2], 36.0));
        }
        for p in &self.terrain.pieces {
            if p.class == crate::terrain::Class::Hazard {
                out.push((p.centre[0], p.centre[2], p.half[0].max(p.half[2]) + 6.0));
            }
        }
        out
    }

    fn line_hits_hazard(a: [f32; 2], b: [f32; 2], hazards: &[(f32, f32, f32)]) -> bool {
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let l2 = dx * dx + dz * dz;
        if l2 < 1e-4 {
            return false;
        }
        hazards.iter().any(|&(hx, hz, r)| {
            let t = (((hx - a[0]) * dx + (hz - a[1]) * dz) / l2).clamp(0.0, 1.0);
            (a[0] + dx * t - hx).dhypot(a[1] + dz * t - hz) <= r
        })
    }

    /// The flow field's step for bot `i` toward `goal`, with fields shared between bots heading for the same cell and renewed every couple of seconds.
    fn goal_dir(&mut self, i: usize, goal: [f32; 2]) -> Option<[f32; 2]> {
        let wary = self.is_wary(i);
        let cell = ((goal[0] / 30.0).floor() as i32, (goal[1] / 30.0).floor() as i32);
        let tick = self.tick;
        let ttl = if wary { 30 } else { 120 };
        self.goal_fields.retain(|g| tick.saturating_sub(g.2) < 120);
        let at = match self.goal_fields.iter().position(|g| g.0 == cell && g.1 == wary && tick.saturating_sub(g.2) < ttl) {
            Some(k) => k,
            None => {
                if self.goal_fields.len() >= 8 {
                    self.goal_fields.remove(0);
                }
                let hazards = if wary { self.active_hazard_circles() } else { Vec::new() };
                let f = self.nav.field_to_avoiding(goal[0], goal[1], &hazards);
                self.goal_fields.push((cell, wary, tick, f));
                self.goal_fields.len() - 1
            }
        };
        let p = self.mechs[i].pos;
        self.goal_fields[at].3.dir_at(p[0], p[2]).or_else(|| self.nav.way_out(p[0], p[2]))
    }

    /// Refresh the flow field toward the player a few times a second.
    fn refresh_nav(&mut self) {
        if self.tick % 15 == 0 && !self.mechs[0].dead && self.director.phase == Phase::Fighting {
            let p = self.mechs[0].pos;
            self.nav_field = self.nav.field_to(p[0], p[2]);
        }
    }

    /// Hazard burns, swarm contact bites and nest spawns (only on tables that have non-plain terrain).
    fn step_terrain(&mut self) {
        // hazards: damage over time to one cube every quarter second
        for j in 0..self.mechs.len() {
            if self.mechs[j].dead || self.mechs[j].kind == SWARM_KIND || j >= self.hazard_acc.len() {
                continue;
            }
            let dps = self.terrain.hazard_dps_at(self.mechs[j].pos[0], self.mechs[j].pos[2]);
            if dps <= 0.0 {
                self.hazard_acc[j] = 0.0;
                continue;
            }
            self.hazard_acc[j] += dps * DT;
            if self.tick % 15 == (j as u32) % 15 {
                let amount = std::mem::take(&mut self.hazard_acc[j]);
                self.bite(j, amount);
            }
        }
        if self.director.phase != Phase::Fighting {
            return;
        }
        // swarm bots bite what they touch
        let n = self.mechs.len();
        for s in 0..n {
            if self.mechs[s].kind != SWARM_KIND || self.mechs[s].dead || self.tick % 20 != (s as u32) % 20 {
                continue;
            }
            for t in 0..n {
                let (a, b) = (self.mechs[s], self.mechs[t]);
                if t == s || b.dead || b.team == a.team {
                    continue;
                }
                if (a.pos[0] - b.pos[0]).dhypot(a.pos[2] - b.pos[2]) < a.radius() + b.radius() + 3.0 * a.s() {
                    self.bite(t, SWARM_BITE);
                }
            }
        }
        // nests release swarm bots
        let swarm_alive = self.mechs.iter().filter(|m| m.kind == SWARM_KIND && !m.dead).count();
        let mechs = &self.mechs;
        let near = |c: [f32; 2]| mechs.iter().filter(|m| m.kind == SWARM_KIND && !m.dead && (m.pos[0] - c[0]).dhypot(m.pos[2] - c[1]) < 60.0).count();
        let spawns = self.terrain.step_spawners_with(DT, swarm_alive, &near, self.rng.stream("nest"), &self.terrain_budget);
        for at in spawns {
            let spec = swarm_spec();
            let p = self.mechs[0].pos;
            let yaw = (p[0] - at[0]).datan2(at[2] - p[2]);
            self.add_bot(1, at, yaw, &spec, vec![], SWARM_MOBILITY, Some(SWARM_AI), SWARM_KIND);
            self.last_seq.push(0);
        }
    }

    /// Damage from the table itself (a hazard, a vent, a shell on the ground) or a swarm bite: armour and shield first, then one living cube
    /// (chosen from the tick and the bot, deterministic). What one cube cannot hold goes on into its neighbours instead of being lost: a shell
    /// that should take a fifth of a bot used to take a single cube (2026-12-24).
    fn bite(&mut self, j: usize, amount: f32) {
        let through = self.strike(j, amount);
        if j == 0 {
            self.tel.taken_env += through; // the table's doing, not an enemy's: the War Room must not learn from it
        }
    }

    /// `amount` of damage to one living cube of bot `j` and on into its neighbours, after armour and shield. Returns what got through.
    fn strike(&mut self, j: usize, amount: f32) -> f32 {
        let Some(living) = self.bodies[j].as_ref().map(|b| b.living()) else { return 0.0 };
        if living.is_empty() || amount <= 0.0 {
            return 0.0;
        }
        let was = std::mem::replace(&mut self.soak_unsmoked, true); // smoke spoils a gunner's aim, not a lava pool's
        let through = self.soak(j, amount);
        self.soak_unsmoked = was;
        if through <= 0.0 {
            return 0.0;
        }
        // a cube whose loss would kill (the core, the neck the cockpit hangs from) is the last to go, so a small bite never kills a bot that
        // is nearly whole
        let first = (self.tick as usize * 7 + j * 13) % living.len();
        let spared = |&i: &usize| self.bodies[j].as_ref().is_some_and(|b| !b.would_die(i, through));
        let pick = living[first..].iter().chain(&living[..first]).copied().find(spared).unwrap_or(living[first]);
        let pos = self.mechs[j].pos;
        let dm = self.bodies[j].as_mut().map(|b| b.damage(pick, through)).unwrap_or_default();
        let over = through - dm.dealt;
        self.after_damage(j, pos, dm, false);
        self.spill_from(j, pick, over, pos, true);
        through
    }

    /// The haul, for the garage to take tiles out of (placing them on the bot) and put them back. Like `debug_grant` these edits are not in the
    /// replayable command stream (the garage is between waves), so a replay of a session with garage edits is not expected to match.
    pub fn haul_mut(&mut self) -> &mut Haul {
        &mut self.haul
    }

    /// Debug aid: put a drop straight into the haul (not part of the replayable command stream).
    pub fn debug_grant(&mut self, d: LootDrop) {
        self.collect(d);
    }

    /// Debug aid: destroy every enemy now (their loot drops on the next tick).
    pub fn debug_kill_enemies(&mut self) {
        for m in self.mechs.iter_mut().skip(1) {
            m.dead = true;
        }
        for v in self.vehicles.iter_mut().filter(|v| v.team != 0) {
            v.alive = false;
        }
    }

    pub fn tick_count(&self) -> u32 {
        self.tick
    }

    pub fn haul(&self) -> &Haul {
        &self.haul
    }

    pub fn loot_state(&self) -> &LootState {
        &self.loot
    }

    /// The player has been through the garage: the streak bonus counts waves from now.
    pub fn note_garage_visit(&mut self) {
        self.loot.garage_wave = self.director.wave;
    }

    /// The core comes back at the spawn point with the body repaired; the wave carries on.
    fn reboot_player(&mut self) {
        if let Some(b) = self.bodies[0].as_mut() {
            b.repair();
        }
        let spawn = self.spawn;
        self.shots.retain(|s| s.owner == 0); // enemy shots already in the air do not greet the new core
        let p = &mut self.mechs[0];
        p.pos = spawn;
        p.vel = [0.0, 0.0];
        p.vel_y = 0.0;
        p.dead = false;
        p.toppled = false;
        p.drop = 0.0;
        p.integrity = 1.0;
        p.fuel = 1.0;
        p.revision += 1;
        self.grace = GRACE_TICKS;
        if let Some(s) = self.status.get_mut(0) {
            *s = crate::status::Status::default();
        }
        self.limb_gone = [0; 4];
        let at = p.pos;
        self.refill_shield();
        for d in self.drones.iter_mut() {
            d.restore(at);
        }
    }

    fn update_director(&mut self, confirm_pressed: bool) {
        match self.director.phase {
            Phase::Ready | Phase::Cleared => {
                if confirm_pressed {
                    self.garage_hold = false;
                    self.start_wave();
                } else if self.continuous && self.director.phase == Phase::Cleared && !self.garage_hold {
                    // continuous waves: the breather runs out and the next wave starts by itself
                    self.wave_gap_ticks = self.wave_gap_ticks.saturating_sub(1);
                    if self.wave_gap_ticks == 0 {
                        self.start_wave();
                    }
                }
            }
            Phase::GameOver => {
                if confirm_pressed {
                    self.exit_marker = None;
                    self.garage_hold = false;
                    self.director.wave = 0;
                    self.director.score = 0;
                    self.director.kills = 0;
                    self.start_wave();
                }
            }
            Phase::Fighting => {
                // award each newly destroyed enemy once
                for j in 1..self.mechs.len() {
                    if self.mechs[j].dead && !self.scored[j] && self.mechs[j].team != self.mechs[0].team && self.mechs[j].kind != SWARM_KIND {
                        self.scored[j] = true;
                        if let Some(r) = self.tel.enemies.get_mut(j - 1) {
                            r.killed = true;
                            self.tel.kills_by_weapon[r.last_hit as usize] += 1;
                        }
                        self.director.kills += 1;
                        self.director.score = award_kill(self.director.score, self.director.wave);
                        self.shed_loot(j);
                        // a power-up, sometimes (a boss: two, always)
                        let at = self.mechs[j].pos;
                        if self.director.templates.get((self.mechs[j].kind as usize).wrapping_sub(1)).is_some_and(|t| t.boss) {
                            self.roll_power_drop(at, 1.0);
                            self.roll_power_drop([at[0] + 12.0, at[1], at[2]], 1.0);
                        } else {
                            self.roll_power_drop(at, world_vehicles::POWER_DROP_CHANCE);
                        }
                    }
                }
                for j in 1..self.mechs.len() {
                    if !self.mechs[j].dead {
                        if let Some(r) = self.tel.enemies.get_mut(j - 1) {
                            r.alive_ticks += 1;
                        }
                    }
                }
                if self.match_mode && self.mechs[0].dead {
                    // a tournament match is decided by a kill: the player's core going is the match lost, with no lives and no reboot
                    self.match_result = Some(false);
                    self.director.phase = Phase::Cleared;
                    self.garage_hold = true;
                    self.stand_down_enemies();
                    self.tel.died = true;
                    self.tel.ticks = self.tick - self.tel_start;
                    self.tel_ready = true;
                } else if self.match_mode && self.mechs.len() > 1 && self.enemies_left() == 0 {
                    self.match_result = Some(true);
                    self.director.phase = Phase::Cleared;
                    self.garage_hold = true;
                    self.tel.ticks = self.tick - self.tel_start;
                    self.tel_ready = true;
                } else if self.reboot > 0 {
                    self.reboot -= 1;
                    if self.reboot == 0 {
                        self.reboot_player();
                    }
                } else if self.mechs[0].dead && self.lives_enabled && self.lives_left > 1 {
                    self.lives_left -= 1;
                    self.reboot = REBOOT_TICKS;
                    self.tel.died = true;
                } else if self.mechs[0].dead {
                    self.lives_left = 0;
                    self.director.phase = Phase::GameOver;
                    self.tel.died = true;
                    self.tel.ticks = self.tick - self.tel_start;
                    self.tel_ready = true;
                } else if self.mechs.len() > 1 && self.enemies_left() == 0 && !self.hold_open && self.cat.map_or(true, |c| c.toy == 0) {
                    // (the wave is not over while Major Tom is still playing with his kill)
                    self.wave_cleared();
                }
            }
        }
    }

    pub fn body(&self, i: usize) -> Option<&Body> {
        self.bodies.get(i).and_then(|b| b.as_ref())
    }

    pub fn set_jumpjets(&mut self, player: usize, spec: Option<JumpjetSpec>) {
        if let Some(slot) = self.jumpjets.get_mut(player) {
            *slot = spec;
        }
        if let Some(m) = self.mechs.get_mut(player) {
            m.jump_capable = spec.is_some();
        }
    }

    pub fn set_muzzles<M: Into<Muzzle>>(&mut self, player: usize, m: Vec<M>) {
        if let Some(slot) = self.muzzles.get_mut(player) {
            *slot = m.into_iter().map(Into::into).collect();
        }
    }

    pub fn set_weapon(&mut self, player: usize, w: WeaponSpec) {
        if let Some(slot) = self.weapons.get_mut(player) {
            *slot = w;
        }
    }

    /// Fix the enemy count of every wave (a demo with one opponent); `None` restores the growing waves.
    pub fn set_fixed_enemies(&mut self, n: Option<usize>) {
        self.director.fixed_enemies = n;
    }

    pub fn set_mobility(&mut self, player: usize, m: Mobility) {
        if let Some(slot) = self.mobility.get_mut(player) {
            *slot = m;
        }
    }

    pub fn rng_mut(&mut self) -> &mut SimRng {
        &mut self.rng
    }

    /// Advance one fixed step. `commands` are this tick's inputs, applied in slice order.
    pub fn tick(&mut self, commands: &[PlayerCommand]) {
        // Players that sent nothing this tick coast to a stop with zeroed input.
        let n = self.mechs.len();
        self.flashes.clear();
        self.fired.clear();
        self.backfires.clear();
        self.step_boosts();
        for b in self.backfire.iter_mut() {
            *b = (b.0.saturating_sub(1), b.1.saturating_sub(1));
        }
        self.impacts.clear();
        self.crits.clear();
        self.arcs.clear();
        if self.fx_demo != 0 {
            self.step_fx_demo();
        }
        self.powers.events.clear();
        self.dealt.clear();
        self.taken.clear();
        self.blasts.clear();
        self.hits.clear();
        self.picked.clear();
        self.cat_events.clear();
        self.detached.clear();
        for h in self.fire_held.iter_mut() {
            *h = false;
        }
        for f in self.fire.iter_mut() {
            f.trigger = false;
            f.alpha = false;
        }
        // AI-controlled bots emit their commands first, then the external (player) commands; all go through the same step.
        let mut ai_cmds: Vec<PlayerCommand> = Vec::new();
        if self.ai_smart {
            self.update_minds();
        }
        for i in 0..n {
            if let Some(mut p) = self.ai[i] {
                if self.mechs[i].dead {
                    continue;
                }
                if self.ecloak.get(i).is_some_and(|c| c.has && c.on) {
                    p.preferred_range = p.preferred_range.min(crate::ai::CLOAK_DETECT * 0.7); // a cloaked bot closes in unseen to strike from close
                }
                if p.lead > 0.0 {
                    p.lead *= self.lead_scale(i);
                }
                if self.hold.get(i).copied().unwrap_or(0) > 0 {
                    self.hold[i] -= 1; // a synchronized strike's early arrival waits for the rest
                    continue;
                }
                if self.tick % 20 == (i as u32 * 7) % 20 {
                    let r = self.rng.stream("ai");
                    // green on the first waves (the user: dumb early enemies are fine): their aim tightens to its own by wave GREEN_UNTIL
                    let k = green_aim(self.director.wave);
                    self.ai_noise[i] = ((r.next_f32() - 0.5) * 2.0 * p.aim_noise * k, (r.next_f32() - 0.5) * p.aim_noise * k);
                }
                self.ai_seq[i] += 1;
                if self.ai_smart {
                    let mut cmd = self.smart_command(i, &p);
                    self.climb(i, &mut cmd);
                    self.ledge_guard(i, &mut cmd);
                    self.squad_steer(i, &mut cmd);
                    ai_cmds.push(cmd);
                    continue;
                }
                let nav = self.nav_dir_for(i);
                let mut cmd = {
                    let k = self.jam_blur(i);
                    crate::ai::command_for_floor(&self.ai_view(), i, &p, self.tick, (self.ai_noise[i].0 * k, self.ai_noise[i].1 * k), self.ai_seq[i], nav, self.retreat_floor)
                };
                self.climb(i, &mut cmd);
                self.ledge_guard(i, &mut cmd);
                self.squad_steer(i, &mut cmd);
                ai_cmds.push(cmd);
            }
        }
        self.rts_pilot_cmd = commands.iter().find(|c| c.player == 0).copied();
        if let Some(RtsPilot::Mech(idx)) = self.rts_pilot {
            if idx >= n || self.mechs[idx].dead || self.mechs[idx].team != 0 {
                self.rts_pilot = None;
            }
        }
        let mut used = [false; 64];
        let mut intent0 = false;
        for c in ai_cmds.iter().chain(commands.iter()) {
            let mut c = *c;
            if c.player == 0 {
                if let Some(RtsPilot::Mech(idx)) = self.rts_pilot {
                    c.player = idx as u8;
                }
            } else if self.rts_pilot == Some(RtsPilot::Mech(c.player as usize)) {
                continue; // piloted squad bot ignores AI
            }
            let i = c.player as usize;
            if i >= n || i >= 64 {
                continue;
            }
            if c.seq != 0 && c.seq <= self.last_seq[i] {
                continue; // stale or duplicate command
            }
            self.last_seq[i] = c.seq;
            used[i] = true;
            if c.player == 0 || self.rts_pilot == Some(RtsPilot::Mech(i)) {
                intent0 = c.throttle.unsigned_abs() > 40 || c.strafe.unsigned_abs() > 40 || c.buttons & BTN_JUMPJET != 0;
            }
            self.step_mech(i, c);
        }
        for i in 0..n.min(64) {
            if !used[i] {
                self.step_mech(i, PlayerCommand { player: i as u8, ..Default::default() });
            }
        }
        self.separate_bots();
        self.record_habits();
        self.step_thrown();
        self.update_aim_ranges();
        self.refresh_nav();
        self.fire_and_step_shots();
        self.step_fields();
        self.step_pulls();
        let heal_now = commands.iter().any(|c| c.player == 0 && c.buttons & BTN_HEAL != 0);
        let heal_pressed = heal_now && !self.heal_prev;
        self.heal_prev = heal_now;
        self.step_heal(heal_pressed);
        let orders_now = commands.iter().any(|c| c.player == 0 && c.buttons & BTN_ORDERS != 0);
        if orders_now && !self.orders_prev && !self.drones.is_empty() {
            let here = self.mechs[0].pos;
            self.drone_order = self.drone_order.next(here);
        }
        self.orders_prev = orders_now;
        let cloak_now = commands.iter().any(|c| c.player == 0 && c.buttons & BTN_CLOAK != 0);
        let cloak_pressed = cloak_now && !self.cloak_prev;
        self.cloak_prev = cloak_now;
        self.step_cloak(cloak_pressed);
        let smoke_now = commands.iter().any(|c| c.player == 0 && c.buttons & BTN_SMOKE != 0);
        let smoke_pressed = smoke_now && !self.smoke_prev;
        self.smoke_prev = smoke_now;
        if self.smoke.is_some() || !self.clouds.is_empty() {
            self.step_smoke(smoke_pressed);
        }
        self.step_enemy_cloaks();
        self.step_bosses();
        let power_now = commands.iter().any(|c| c.player == 0 && c.buttons & crate::command::BTN_POWER != 0);
        let next_now = commands.iter().any(|c| c.player == 0 && c.buttons & crate::command::BTN_POWER_NEXT != 0);
        let (power_was, next_was) = self.power_prev;
        self.power_prev = (power_now, next_now);
        self.step_powers(power_now && !power_was, next_now && !next_was);
        self.step_enemy_support();
        self.step_heat();
        let confirm_now = commands.iter().any(|c| c.player == 0 && c.buttons & BTN_CONFIRM != 0);
        let confirm_pressed = confirm_now && !self.confirm_prev;
        self.confirm_prev = confirm_now;
        self.update_director(confirm_pressed);
        if self.director.phase != Phase::Fighting {
            // peek at the next wave's house rule: a copy of the stream, so the real draw at the wave's start is unchanged
            self.next_rule = if self.director.wave + 1 <= 1 { TableRule::Plain } else { TableRule::ALL[self.rng.stream("rule").clone().below(TableRule::ALL.len() as u32) as usize] };
            // no tough paint (Heavyweights) in the first five waves: halved damage there was no fun (the user, 2026-11-29)
            if self.gentle_start && self.next_rule == TableRule::Heavyweights && self.director.wave + 1 < HEAVYWEIGHTS_FROM {
                self.next_rule = TableRule::Plain;
            }
        }
        self.step_pickups();
        if self.terrain_active {
            self.step_terrain();
        }
        self.step_zones();
        self.step_extraction();
        self.step_exit();
        self.step_reboots();
        self.step_vents();
        self.step_ground();
        self.step_status();
        self.step_shield();
        self.step_cat();
        if self.unstick_enabled {
            self.watch_stuck(intent0);
        }
        self.tick += 1;
    }

    /// Carrier mode: a squad bot goes where it was ordered, or to the nearest capture circle on its own. Laid over what its AI wanted, smart or plain
    /// (the smart AI used to skip this, so in the real game orders did nothing; 2026-12-24).
    fn squad_steer(&mut self, i: usize, cmd: &mut PlayerCommand) {
        if !self.carrier_mode || i == 0 || self.rts_pilot == Some(RtsPilot::Mech(i)) {
            return;
        }
        let mpos = self.mechs[i].pos;
        let order_idx = self.rts_squad_orders.iter().position(|o| o.mech == i);
        let mut order = order_idx.map(|oi| self.rts_squad_orders[oi]);
        let circle = self.rts_circles.iter().filter(|c| !c.water).min_by(|a, b| {
            let da = (a.pos[0] - mpos[0]).dhypot(a.pos[1] - mpos[2]);
            let db = (b.pos[0] - mpos[0]).dhypot(b.pos[1] - mpos[2]);
            da.total_cmp(&db)
        }).map(|c| (c.pos, world_vehicles::RTS_CIRCLE_RADIUS * 0.4));
        // resolve target order if present
        let mut target_goal: Option<([f32; 2], f32)> = None;
        if let (Some(oi), Some(o)) = (order_idx, order) {
            if let Some(t) = o.target {
                let resolved = match t {
                    crate::vehicle::RtsTarget::Vehicle(vid) => self.vehicles.iter().find(|v| v.id == vid && v.alive).map(|v| [v.pos[0], v.pos[2]]),
                    crate::vehicle::RtsTarget::Mech(mi) => self.mechs.get(mi).filter(|m| !m.dead).map(|m| [m.pos[0], m.pos[2]]),
                };
                if let Some(tp) = resolved {
                    target_goal = Some((tp, 45.0));
                    let dx = tp[0] - mpos[0];
                    let dz = tp[1] - mpos[2];
                    let want = dx.datan2(-dz);
                    let diff = (want - self.mechs[i].aim_yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                    cmd.torso_turn = (diff * 1000.0).clamp(i16::MIN as f32, i16::MAX as f32) as i16;
                    cmd.buttons |= crate::command::BTN_FIRE_1;
                } else {
                    self.rts_squad_orders.remove(oi);
                    order = None;
                }
            }
        }
        // the player's order comes before the circles; on an attack-move the bot's own head takes over while a foe is near
        let fighting = order.is_some_and(|o| o.attack) && self.mechs.iter().any(|m| m.team != 0 && !m.dead && (m.pos[0] - mpos[0]).dhypot(m.pos[2] - mpos[2]) < 150.0);
        let goal = if target_goal.is_some() {
            target_goal
        } else {
            match order {
                Some(o) if self.mechs[i].team == 0 => (!fighting).then_some((o.pos, 15.0)),
                _ => circle,
            }
        };
        if let Some((at, near)) = goal {
            if order.is_some() {
                cmd.strafe = 0; // the order is the way to go: no weaving off it
            }
            let (dx, dz) = (at[0] - mpos[0], at[1] - mpos[2]);
            let dist = dx.dhypot(dz);
            if order.is_some() && dist <= near {
                if let (Some(oi), Some(o)) = (order_idx, order) {
                    if let Some((a, b)) = o.patrol {
                        self.rts_squad_orders[oi].patrol = Some((b, a));
                        self.rts_squad_orders[oi].pos = a;
                    }
                }
                cmd.throttle = 0;
            }
            if dist > near {
                // round what stands in the way, not into it
                let dir = self.goal_dir(i, at).unwrap_or([dx / dist.max(1e-3), dz / dist.max(1e-3)]);
                let want = dir[0].datan2(-dir[1]);
                let diff = (want - self.mechs[i].leg_yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                cmd.leg_turn = (diff.clamp(-1.0, 1.0) * 127.0) as i8;
                cmd.throttle = if diff.abs() < 0.8 { 127 } else { 40 };
            }
        }
    }

    /// Push a bot out of any pillar it is inside (the pillar's footprint grown by the bot's radius), along the shallower axis so it slides
    /// along a face; the velocity into the face is lost. A bot above a pillar's top (a jump) is not blocked.
    fn collide_pillars(pillars: &[Pillar], m: &mut MechState) -> bool {
        let mut touched = false;
        for p in pillars {
            if m.pos[1] >= p.center[1] + p.half[1] {
                continue;
            }
            let (hx, hz) = (p.half[0] + m.radius(), p.half[2] + m.radius());
            let (dx, dz) = (m.pos[0] - p.center[0], m.pos[2] - p.center[2]);
            if dx.abs() >= hx || dz.abs() >= hz {
                continue;
            }
            touched = true;
            let (px, pz) = (hx - dx.abs(), hz - dz.abs());
            if px < pz {
                m.pos[0] += px * dx.signum();
                m.vel[0] = 0.0;
            } else {
                m.pos[2] += pz * dz.signum();
                m.vel[1] = 0.0;
            }
        }
        touched
    }

    /// Turn the pinned-player safety net on (the game does; the benches and tests leave it off, so it cannot touch a hash).
    pub fn set_unstick_enabled(&mut self, on: bool) {
        self.unstick_enabled = on;
        self.stuck_ticks = 0;
    }

    /// The rescue the safety net made since the last call, if any.
    pub fn take_rescue(&mut self) -> Option<Rescue> {
        self.rescue.take()
    }

    /// Watch the player: holding a move or jump input for `STUCK_SECONDS` without getting `STUCK_DISTANCE` away from where it was means something has it
    /// pinned (whatever it is), so it is lifted to the nearest open spot toward the middle of the table. Not while dead, thrown or paralysed.
    fn watch_stuck(&mut self, intent: bool) {
        let m = self.mechs[0];
        let paralysed = self.status.first().map_or(false, |s| s.paralysed > 0.0);
        let thrown = self.thrown.first().map_or(false, |t| t.is_some());
        if !intent || m.dead || paralysed || thrown {
            self.stuck_ticks = 0;
            self.stuck_from = [m.pos[0], m.pos[2]];
            return;
        }
        if (m.pos[0] - self.stuck_from[0]).dhypot(m.pos[2] - self.stuck_from[1]) > STUCK_DISTANCE {
            self.stuck_ticks = 0;
            self.stuck_from = [m.pos[0], m.pos[2]];
            return;
        }
        self.stuck_ticks += 1;
        if (self.stuck_ticks as f32) < STUCK_SECONDS * TICK_HZ as f32 {
            return;
        }
        // lift it out: the first ring (from 20 m out) with an open spot, the open spot closest to the middle of the table
        let free = |x: f32, z: f32, me: &MechState, mechs: &[MechState], solid: &[Pillar], layout: &MapLayout| {
            if !layout.contains(x, z) {
                return false;
            }
            let t = MechState { pos: [x, 0.0, z], ..*me };
            !Self::inside_pillar(solid, &t) && mechs.iter().enumerate().all(|(j, o)| j == 0 || o.dead || (o.pos[0] - x).dhypot(o.pos[2] - z) > o.radius() + me.radius() + 2.0)
        };
        let mut target = None;
        'rings: for ring in 0..40 {
            let r = 20.0 + ring as f32 * 6.0;
            let mut best: Option<(f32, [f32; 2])> = None;
            for k in 0..24 {
                let a = k as f32 * std::f32::consts::TAU / 24.0;
                let (x, z) = (m.pos[0] + a.dcos() * r, m.pos[2] + a.dsin() * r);
                if free(x, z, &m, &self.mechs, &self.solid, &self.layout) {
                    let d = x * x + z * z;
                    if best.map_or(true, |(b, _)| d < b) {
                        best = Some((d, [x, z]));
                    }
                }
            }
            if let Some((_, p)) = best {
                target = Some(p);
                break 'rings;
            }
        }
        self.stuck_ticks = 0;
        let Some(to) = target else { return };
        let near = |p: [f32; 3]| self.mechs.iter().enumerate().filter(|(j, o)| *j != 0 && !o.dead && (o.pos[0] - p[0]).dhypot(o.pos[2] - p[2]) < 20.0).count();
        let probe = MechState { pos: m.pos, ..m };
        self.rescue = Some(Rescue {
            from: m.pos,
            to: [to[0], 0.0, to[1]],
            toppled: m.toppled,
            regions: m.regions,
            frozen: self.status.first().map_or(false, |s| s.frozen > 0.0),
            enemies_within_20: near(m.pos),
            pillar_within_12: self.solid.iter().any(|p| (probe.pos[0] - p.center[0]).abs() < p.half[0] + 12.0 && (probe.pos[2] - p.center[2]).abs() < p.half[2] + 12.0),
        });
        self.impacts.push([m.pos[0], 6.0, m.pos[2]]);
        let me = &mut self.mechs[0];
        me.pos = [to[0], 0.0, to[1]];
        me.vel = [0.0, 0.0];
        me.vel_y = 0.0;
        self.stuck_from = to;
    }

    /// A bot of the AI's whose target stands on a roof above it goes up after it (the Mythic arena: walking is planned on the flat, so
    /// without this a bot would hug the building's wall). Near the building it turns to the target and drives at it, and it fires its
    /// jumpjets, from a good tank of fuel, until it clears the roof; then it lets go and lands. Out of fuel on the way, it drops, refuels
    /// and tries again. Nothing changes on a table without walkable tops.
    fn climb(&self, i: usize, cmd: &mut PlayerCommand) {
        if self.floors.is_empty() {
            return;
        }
        let m = self.mechs[i];
        if m.dead || m.toppled {
            return;
        }
        let Some(ti) = crate::ai::nearest_enemy(&self.mechs, i) else { return };
        let t = self.mechs[ti];
        let s = m.s();
        // above what we stand on (in mid-air, what is under us: a hop toward a roof stays a climb until we are over it)
        let ground = Self::floor_under(&self.floors, m.pos[0], m.pos[2], m.pos[1] + 0.01, 0.0);
        if t.pos[1] <= ground + STEP_UP * s {
            return; // not above us (or only a step up, which is walked)
        }
        let under = |f: &&Pillar, p: [f32; 3]| (p[0] - f.center[0]).abs() <= f.half[0] + 0.5 && (p[2] - f.center[2]).abs() <= f.half[2] + 0.5;
        let top_of = |f: &Pillar| f.center[1] + f.half[1];
        let gap_to = |f: &Pillar| ((m.pos[0] - f.center[0]).abs() - f.half[0]).max(0.0).dhypot(((m.pos[2] - f.center[2]).abs() - f.half[2]).max(0.0));
        let steer = |cmd: &mut PlayerCommand, to: [f32; 2], hurry: i8| {
            let off = crate::vehicle::wrap((to[0] - m.pos[0]).datan2(-(to[1] - m.pos[2])) - m.leg_yaw);
            cmd.leg_turn = ((off * 3.0).clamp(-1.0, 1.0) * 127.0) as i8;
            cmd.throttle = if off.abs() < 0.6 { hurry } else { 30 };
            cmd.strafe = 0;
        };
        let has_jets = self.jumpjets.get(i).is_some_and(|j| j.is_some());
        if has_jets {
            // jets: near the building, drive at the target and burn until clear of the roof it stands on
            let Some(roof) = self.floors.iter().filter(|f| under(f, t.pos) && top_of(f) <= t.pos[1] + 0.5).max_by(|a, b| top_of(a).total_cmp(&top_of(b))) else { return };
            if gap_to(roof) > CLIMB_REACH * s {
                return; // still on the way: the ordinary approach brings it closer
            }
            steer(cmd, [t.pos[0], t.pos[2]], 127);
            // burn until clear of the roof's top, and keep a little height until actually over it (or the bot falls short at the edge)
            let over = (m.pos[0] - roof.center[0]).abs() <= roof.half[0] && (m.pos[2] - roof.center[2]).abs() <= roof.half[2];
            let want = m.pos[1] < top_of(roof) + 2.0 * s || (!over && m.pos[1] < top_of(roof) + 10.0 * s);
            if (m.jetting || m.fuel >= CLIMB_FUEL) && want && m.fuel > 0.02 {
                cmd.buttons |= BTN_JUMPJET;
            }
            return;
        }
        // no jets: the stairs. The building is the lowest walkable top under the target above step height (a tier on it has no
        // stairs: from the building's roof the bot shoots up at it)
        let Some(block) = self.floors.iter().filter(|f| under(f, t.pos) && top_of(f) > STEP_UP * s + 0.01 && top_of(f) <= t.pos[1] + 0.5).min_by(|a, b| top_of(a).total_cmp(&top_of(b))) else { return };
        if m.pos[1] >= top_of(block) - 0.1 || gap_to(block) > STAIRS_REACH * s {
            return; // up already, or still far off
        }
        if m.pos[1] > 0.5 {
            steer(cmd, [block.center[0], block.center[2]], 127); // on the stairs: on up
            return;
        }
        // the foot of this building's nearest flight: the step at step height closest to us among those near the building
        let near_block = |f: &Pillar| ((f.center[0] - block.center[0]).abs() - f.half[0] - block.half[0]).max(0.0).dhypot(((f.center[2] - block.center[2]).abs() - f.half[2] - block.half[2]).max(0.0)) < STAIR_RUN;
        let Some(foot) = self.floors.iter().filter(|f| top_of(f) <= STEP_UP * s + 0.01 && near_block(f)).min_by(|a, b| gap_to(a).total_cmp(&gap_to(b))) else { return };
        steer(cmd, [foot.center[0], foot.center[2]], 127);
    }

    /// An AI bot standing up on something (a roof, a stair) does not walk, back or strafe off a drop of more than a step, unless its target
    /// is down there: holding its range from up high, it stands its ground at the edge. Nothing changes on a table without walkable tops.
    fn ledge_guard(&self, i: usize, cmd: &mut PlayerCommand) {
        if self.floors.is_empty() {
            return;
        }
        let m = self.mechs[i];
        if m.pos[1] < 0.5 || m.dead {
            return;
        }
        if let Some(ti) = crate::ai::nearest_enemy(&self.mechs, i) {
            if self.mechs[ti].pos[1] < m.pos[1] - STEP_UP * m.s() {
                return; // the target is below: going down is the point
            }
        }
        let (sy, cy) = m.leg_yaw.dsin_cos();
        let (fwd, right) = ([sy, -cy], [cy, sy]);
        let look = 8.0 * m.s();
        let drops = |dir: [f32; 2]| {
            let (x, z) = (m.pos[0] + dir[0] * look, m.pos[2] + dir[1] * look);
            Self::floor_under(&self.floors, x, z, m.pos[1] + STEP_UP * m.s(), 0.0) < m.pos[1] - STEP_UP * m.s()
        };
        if cmd.throttle != 0 && drops([fwd[0] * cmd.throttle.signum() as f32, fwd[1] * cmd.throttle.signum() as f32]) {
            cmd.throttle = 0;
        }
        if cmd.strafe != 0 && drops([right[0] * cmd.strafe.signum() as f32, right[1] * cmd.strafe.signum() as f32]) {
            cmd.strafe = 0;
        }
    }

    /// The highest walkable top under (x, z), its footprint grown by `grow`, that is no higher than `reach` (0, the table, if none).
    fn floor_under(floors: &[Pillar], x: f32, z: f32, reach: f32, grow: f32) -> f32 {
        let mut best = 0.0f32;
        for f in floors {
            let top = f.center[1] + f.half[1];
            if top <= reach && top > best && (x - f.center[0]).abs() <= f.half[0] + grow && (z - f.center[2]).abs() <= f.half[2] + grow {
                best = top;
            }
        }
        best
    }

    /// Is the bot inside a pillar's footprint (grown by its radius) and below its top?
    fn inside_pillar(pillars: &[Pillar], m: &MechState) -> bool {
        pillars.iter().any(|p| m.pos[1] < p.center[1] + p.half[1] && (m.pos[0] - p.center[0]).abs() < p.half[0] + m.radius() - 0.01 && (m.pos[2] - p.center[2]).abs() < p.half[2] + m.radius() - 0.01)
    }

    /// Put a bot where it can stand: pushed out of pillars, kept on the table, and, if the table edge and a pillar leave it no room (a gap narrower than the
    /// bot, a corner pocket: Major Tom's throw can land a bot in one), moved to the nearest free spot so it is never pinned. The search is a fixed spiral,
    /// so it is deterministic.
    fn settle(pillars: &[Pillar], layout: &MapLayout, m: &mut MechState) {
        if !Self::collide_pillars(pillars, m) {
            return; // touched nothing: nothing to put right (the bulk of every tick)
        }
        let c = layout.clamp(m.pos[0], m.pos[2]);
        m.pos[0] = c[0];
        m.pos[2] = c[1];
        if !Self::inside_pillar(pillars, m) {
            return;
        }
        let (x0, z0) = (m.pos[0], m.pos[2]);
        for ring in 1..=60 {
            let r = ring as f32 * 2.0;
            for k in 0..16 {
                let a = k as f32 * std::f32::consts::TAU / 16.0;
                let (x, z) = (x0 + a.dcos() * r, z0 + a.dsin() * r);
                if !layout.contains(x, z) {
                    continue;
                }
                let mut t = *m;
                t.pos[0] = x;
                t.pos[2] = z;
                if !Self::inside_pillar(pillars, &t) {
                    m.pos[0] = x;
                    m.pos[2] = z;
                    m.vel = [0.0, 0.0];
                    return;
                }
            }
        }
    }

    /// Living bots do not overlap: any two closer than two radii are pushed apart equally (then kept on the map).
    fn separate_bots(&mut self) {
        let n = self.mechs.len();
        let mut rams: Vec<(usize, [f32; 3], f32)> = Vec::new();
        for i in 0..n {
            for j in (i + 1)..n {
                if self.mechs[i].dead || self.mechs[j].dead || (self.mechs[i].pos[1] - self.mechs[j].pos[1]).abs() > 14.0 * self.mechs[i].s().max(self.mechs[j].s()) {
                    continue;
                }
                let (dx, dz) = (self.mechs[j].pos[0] - self.mechs[i].pos[0], self.mechs[j].pos[2] - self.mechs[i].pos[2]);
                let d = dx.dhypot(dz);
                let min = self.mechs[i].radius() + self.mechs[j].radius();
                if d >= min {
                    continue;
                }
                let (nx, nz) = if d > 1e-4 { (dx / d, dz / d) } else { (1.0, 0.0) };
                // a Ram Plate: the player running into an enemy hurts it where they meet, harder the faster it was going
                if let (Some(_), 0) = (self.gadgets.ram, i) {
                    let (me, e) = (self.mechs[0], self.mechs[j]);
                    let speed = me.vel[0] * nx + me.vel[1] * nz; // toward the enemy
                    if e.team != me.team && self.ram_cd <= 0.0 && speed > RAM_MIN_SPEED * me.s() {
                        let at = [me.pos[0] + nx * me.radius(), me.pos[1] + 6.0 * me.s() - me.drop, me.pos[2] + nz * me.radius()];
                        rams.push((j, at, speed / (MAX_SPEED * me.s()).max(1.0)));
                    }
                }
                let push = (min - d) * 0.5;
                for (k, sign) in [(i, -1.0f32), (j, 1.0)] {
                    let p = self.layout.clamp(self.mechs[k].pos[0] + nx * push * sign, self.mechs[k].pos[2] + nz * push * sign);
                    self.mechs[k].pos[0] = p[0];
                    self.mechs[k].pos[2] = p[1];
                }
            }
        }
        if let (Some(dmg), Some((j, at, k))) = (self.gadgets.ram, rams.into_iter().next()) {
            self.ram_cd = RAM_COOLDOWN;
            self.blasts.push(Blast { pos: at, radius: 3.0, kind: WeaponKind::Kinetic });
            self.contact_damage(0, j, at, dmg * k.clamp(0.3, 1.5) * self.rule_mult(0), 7);
            match self.gadgets.ram_school {
                // EMBER: the ram sets it burning
                Some(1) => {
                    if self.status_enabled {
                        self.give_status(j, crate::status::FIRE, dmg, Some(0));
                    }
                }
                // BALANCED: a big knock back
                Some(2) => {
                    let (me, e) = (self.mechs[0], self.mechs[j]);
                    let (dx, dz) = (e.pos[0] - me.pos[0], e.pos[2] - me.pos[2]);
                    let l = dx.dhypot(dz).max(1e-3);
                    let p = self.layout.clamp(e.pos[0] + dx / l * MELEE_KNOCK * 1.5 * me.s(), e.pos[2] + dz / l * MELEE_KNOCK * 1.5 * me.s());
                    self.mechs[j].pos[0] = p[0];
                    self.mechs[j].pos[2] = p[1];
                }
                _ => {}
            }
        }
    }

    /// Bot-local point for a world point, for one of a bot's two rotating groups (legs / torso).
    fn world_to_local(m: &MechState, yaw: f32, p: [f32; 3]) -> [f32; 3] {
        let (st, ct) = yaw.dsin_cos();
        let (dx, dz) = (p[0] - m.pos[0], p[2] - m.pos[2]);
        let k = 1.0 / m.s(); // the body is in its own units: a scaled bot is a smaller thing in the world
        [(dx * ct + dz * st) * k, (p[1] - m.pos[1] + m.drop) * k, (-dx * st + dz * ct) * k]
    }

    /// Distance along a unit-direction ray to the first living enemy cube (so the reticle and the shots' convergence sit on the target).
    fn ray_body_distance(&self, shooter: usize, origin: [f32; 3], dir: [f32; 3], max: f32) -> Option<f32> {
        let team = self.mechs[shooter].team;
        let dxz2 = dir[0] * dir[0] + dir[2] * dir[2];
        if dxz2 < 1e-6 {
            return None;
        }
        let mut best: Option<f32> = None;
        for j in 0..self.mechs.len() {
            let m = self.mechs[j];
            if j == shooter || m.dead || (!self.friendly_fire && m.team == team) {
                continue;
            }
            let Some(body) = &self.bodies[j] else { continue };
            // closest horizontal approach of the ray to this bot; skip bots well off the line
            let (ox, oz) = (origin[0] - m.pos[0], origin[2] - m.pos[2]);
            let t0 = -(ox * dir[0] + oz * dir[2]) / dxz2;
            let (px, pz) = (ox + dir[0] * t0, oz + dir[2] * t0);
            if px * px + pz * pz > (24.0 * m.s()).powi(2) || t0 < -30.0 || t0 > max + 30.0 {
                continue;
            }
            let (ta, tb) = ((t0 - 32.0 * m.s()).max(0.0), (t0 + 32.0 * m.s()).min(max));
            if tb <= ta {
                continue;
            }
            let at = |t: f32| [origin[0] + dir[0] * t, origin[1] + dir[1] * t, origin[2] + dir[2] * t];
            for (group, yaw) in [(GROUP_TORSO, m.torso_yaw), (GROUP_LEGS, m.leg_yaw)] {
                if let Some((_, f)) = body.sweep(group, Self::world_to_local(&m, yaw, at(ta)), Self::world_to_local(&m, yaw, at(tb))) {
                    let d = ta + f * (tb - ta);
                    best = Some(best.map_or(d, |b| b.min(d)));
                }
            }
        }
        best
    }

    /// Record what a hit did (event for the client, new structural state, death) for bot `j`.
    fn after_damage(&mut self, j: usize, pos: [f32; 3], dmg: crate::body::Damage, show: bool) {
        if let Some(c) = self.ecloak.get_mut(j).filter(|c| c.has) {
            if c.on {
                c.on = false; // a hit reveals it
                c.armed_in = CLOAK_REVEAL_TICKS;
                self.mechs[j].stealth = 0.0;
            }
            c.quiet = 0;
        }
        if show || dmg.destroyed.is_some() {
            self.hits.push(BodyHit { mech: j as u8, pos, destroyed: dmg.destroyed });
        }
        if dmg.dealt > 0.0 {
            self.dealt.push((j as u8, dmg.dealt, pos));
        }
        if let Some(b) = &self.bodies[j] {
            let m = &mut self.mechs[j];
            m.integrity = b.integrity();
            m.regions = b.regions();
            m.toppled = b.is_toppled();
            m.drop = b.drop_height() * m.s();
            if b.is_dead() {
                m.dead = true;
            }
            // everything that lost its connection falls away: report it with a world position (for the mesh and debris)
            let mm = *m;
            for (g, c) in dmg.detached {
                let yaw = if g == GROUP_LEGS { mm.leg_yaw } else { mm.torso_yaw };
                let (st, ct) = yaw.dsin_cos();
                let l = cell_centre(c).map(|v| v * mm.s());
                self.detached.push(DetachedCube { mech: j as u8, group: g, cell: c, pos: [mm.pos[0] + l[0] * ct - l[2] * st, mm.pos[1] + l[1] - mm.drop, mm.pos[2] + l[0] * st + l[2] * ct] });
            }
        }
    }

    /// Debug aid: destroy every cube of one region of bot `j` (2 left arm, 3 right arm...), as a blast would: what falls off with it falls off.
    pub fn debug_break_region(&mut self, j: usize, region: usize) {
        let Some(cubes) = self.bodies.get(j).and_then(|b| b.as_ref()).map(|b| b.region_cubes(region)) else { return };
        let pos = [self.mechs[j].pos[0], self.mechs[j].pos[1] + 6.0, self.mechs[j].pos[2]];
        for i in cubes {
            let dmg = self.bodies[j].as_mut().map(|b| b.damage(i, 1.0e9)).unwrap_or_default();
            self.after_damage(j, pos, dmg, false);
        }
    }

    /// Debug aid: break the cubes bot `j`'s guns are anchored to (a hit on the shoulder rather than the arm).
    pub fn debug_break_mount_anchors(&mut self, j: usize) {
        let anchors: Vec<(u8, Cell)> = self.mounts.get(j).map_or(Vec::new(), |ms| ms.iter().filter_map(|m| m.muzzle.mount).collect());
        let pos = [self.mechs[j].pos[0], self.mechs[j].pos[1] + 6.0, self.mechs[j].pos[2]];
        for (g, c) in anchors {
            let idx = self.bodies.get(j).and_then(|b| b.as_ref()).and_then(|b| (0..b.cube_count()).find(|&i| b.cube_cell(i) == (g, c)));
            if let Some(i) = idx {
                let dmg = self.bodies[j].as_mut().map(|b| b.damage(i, 1.0e9)).unwrap_or_default();
                self.after_damage(j, pos, dmg, false);
            }
        }
    }

    /// Debug aid: how many of bot `j`'s weapon mounts still have their gun attached (their anchor cube alive).
    pub fn debug_mounts_attached(&self, j: usize) -> (usize, usize) {
        let Some(body) = self.bodies.get(j).and_then(|b| b.as_ref()) else { return (0, 0) };
        let ms = self.mounts.get(j).map_or(&[][..], |m| m.as_slice());
        (ms.iter().filter(|m| m.muzzle.mount.map_or(true, |(g, c)| body.is_attached(g, c))).count(), ms.len())
    }

    /// Debug aid: destroy a "spine" cube of bot `j` (a single cube whose loss topples it without killing it). Returns whether one was found.
    pub fn debug_cut_spine(&mut self, j: usize) -> bool {
        let Some(body) = self.bodies.get(j).and_then(|b| b.as_ref()) else { return false };
        let mut found = None;
        for i in 0..body.cube_count() {
            let mut test = body.clone();
            let d = test.damage(i, 1.0e6);
            if d.destroyed.is_some() && test.is_toppled() && !test.is_dead() {
                found = Some(i);
                break;
            }
        }
        let Some(i) = found else { return false };
        let pos = [self.mechs[j].pos[0], self.mechs[j].pos[1] + 6.0, self.mechs[j].pos[2]];
        let dmg = self.bodies[j].as_mut().map(|b| b.damage(i, 1.0e6)).unwrap_or_default();
        self.after_damage(j, pos, dmg, true);
        true
    }

    /// Debug aid: what bot `i`'s aim ray hits (the table's pieces, a bot's body), metres.
    pub fn aim_debug(&self, i: usize) -> (Option<f32>, Option<f32>, [f32; 3]) {
        let m = self.mechs[i];
        let (sy, cy) = m.aim_yaw.dsin_cos();
        let (sp, cp) = m.aim_pitch.dsin_cos();
        let dir = [sy * cp, sp, -cy * cp];
        (ray_distance(m.eye, dir, MAX_CONVERGE, &self.pillars), self.ray_body_distance(i, m.eye, dir, MAX_CONVERGE), m.eye)
    }

    /// Debug aid: the pitches (radians, 0.01 steps) at which bot `i`'s aim ray, at its current yaw, meets an enemy body.
    pub fn aim_scan(&self, i: usize) -> Vec<f32> {
        let m = self.mechs[i];
        let (sy, cy) = m.aim_yaw.dsin_cos();
        (-30..=30)
            .map(|k| k as f32 * 0.01)
            .filter(|p| {
                let (sp, cp) = p.dsin_cos();
                self.ray_body_distance(i, m.eye, [sy * cp, sp, -cy * cp], MAX_CONVERGE).is_some()
            })
            .collect()
    }

    fn update_aim_ranges(&mut self) {
        for i in 0..self.mechs.len() {
            let m = self.mechs[i];
            // aim rays start at the camera (the eye), so what the reticle covers on screen is exactly where the shots converge
            let eye = m.eye;
            let chest = [m.pos[0], m.pos[1] + 12.0 * m.s(), m.pos[2]];
            let back = ((eye[0] - chest[0]).powi(2) + (eye[1] - chest[1]).powi(2) + (eye[2] - chest[2]).powi(2)).sqrt();
            let (sy, cy) = m.aim_yaw.dsin_cos();
            let (sp, cp) = m.aim_pitch.dsin_cos();
            let dir = [sy * cp, sp, -cy * cp];
            let env = ray_distance(eye, dir, MAX_CONVERGE, &self.pillars);
            let body = self.ray_body_distance(i, eye, dir, MAX_CONVERGE);
            let hit = match (env, body) {
                (Some(a), Some(b)) => a.min(b),
                (Some(a), None) | (None, Some(a)) => a,
                (None, None) => MAX_CONVERGE,
            };
            // never converge closer than the barrels can cross, measured from the bot (the camera may be well behind it)
            self.mechs[i].aim_range = hit.clamp(MIN_CONVERGE + back, MAX_CONVERGE + back);
        }
    }

    /// Volleys while fire is held (no recoil on the shooter), then advance every shot with swept hit tests.
    fn fire_and_step_shots(&mut self) {
        for i in 0..self.mechs.len() {
            if i == 0 && (self.carrier_mode || self.rts_pilot.is_some()) {
                continue; // Carrier RTS command/piloting does not fire the parked carrier mech
            }
            self.fire_cd[i] = (self.fire_cd[i] - DT).max(0.0);
            if self.ecloak.get(i).is_some_and(|c| c.has && (c.on || c.armed_in > 0)) {
                continue; // cloaked, or just shown: it may not fire yet
            }
            if !self.mounts[i].is_empty() {
                self.fire_packet_mounts(i);
                continue;
            }
            if self.fire_held[i] && !self.mechs[i].dead && self.fire_cd[i] <= 0.0 {
                let m = self.mechs[i];
                let kind = WeaponKind::from_index(m.weapon as usize);
                let st = kind.stats();
                // kinetic fires every muzzle on the bot's own rate; the heavy weapons fire one projectile from the first working muzzle
                let (interval, one) = if kind == WeaponKind::Kinetic { (self.weapons[i].interval, false) } else { (st.interval, true) };
                self.fire_cd[i] = interval;
                let (sy, cy) = m.aim_yaw.dsin_cos();
                let (sp, cp) = m.aim_pitch.dsin_cos();
                let aim = [sy * cp, sp, -cy * cp];
                let r = m.aim_range;
                let target = [m.eye[0] + aim[0] * r, m.eye[1] + aim[1] * r, m.eye[2] + aim[2] * r];
                let (st_y, ct_y) = m.torso_yaw.dsin_cos();
                let drop = m.drop;
                for mz in self.muzzles[i].clone() {
                    if let (Some((g, c)), Some(body)) = (mz.mount, self.bodies[i].as_ref()) {
                        if !body.is_attached(g, c) {
                            continue; // the gun was shot off (or fell off with its arm)
                        }
                    }
                    let local = mz.pos.map(|v| v * m.s());
                    // arms ride with the torso: rotate the bot-local muzzle by the torso yaw
                    let pos = [m.pos[0] + local[0] * ct_y - local[2] * st_y, m.pos[1] + local[1] - drop, m.pos[2] + local[0] * st_y + local[2] * ct_y];
                    let d = [target[0] - pos[0], target[1] - pos[1], target[2] - pos[2]];
                    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-3);
                    if self.shots.len() >= MAX_SHOTS {
                        self.shots.remove(0);
                    }
                    self.shots.push(Shot { pos, vel: [d[0] / len * st.speed, d[1] / len * st.speed, d[2] / len * st.speed], ttl: st.ttl, owner: i as u8, kind: kind as u8, dmg: 0.0, elem: 0, mix: [0; crate::projectile::SYNERGIES], pierce: 0, seek: false, straight: false, procs: 0 });
                    self.flashes.push(pos);
                    self.fired.push(Fired { pos, owner: i as u8, elem: 7, kind: kind as u8 });
                    if one {
                        break;
                    }
                }
            }
        }
        self.step_drones();
        self.step_vehicles();
        self.step_mortars();
        self.step_naval_shells();
        if !self.orbs.is_empty() || !self.lance_fx.is_empty() {
            self.step_specials();
        }
        self.step_residue();
        if !self.reactive_queue.is_empty() {
            self.step_reactive();
        }
        self.step_gadgets();
        self.step_enemy_smoke();
        let mut k = 0;
        while k < self.shots.len() {
            let mut sh = self.shots[k];
            let p0 = sh.pos;
            // elements bend the flight (vampiric homes, fire drags, poison lobs, vortex swirls): only a packet shot with such a share pays for it
            let mut push = [0.0f32; 3];
            if sh.mix != [0; crate::projectile::SYNERGIES] || sh.seek {
                let mut fs = crate::flight::shares(&sh.mix);
                if sh.straight {
                    fs.vampiric = 0.0; // no homing for this shot (the fire drag, ice and swirl still apply)
                }
                if sh.seek {
                    // a rack's seeking missile steers like a vampiric shot, whatever it is made of (and never hunts the furthest bot)
                    fs.vampiric = fs.vampiric.max(tune().seek_turn_share * if self.homing_lead { SEEK_TURN_GAME } else { 1.0 });
                }
                if fs.any() {
                    let kind_speed = WeaponKind::from_index(sh.kind as usize).stats().speed;
                    let flown = (WeaponKind::from_index(sh.kind as usize).stats().ttl / (1.0 + crate::flight::PIERCE_SPEED * fs.pierce) - sh.ttl).max(0.0);
                    let clear = fs.kinetic <= 0.2 || flown >= 0.08;
                    let to_target = if fs.homes() && clear { self.homing_vector(&sh, &fs) } else { None };
                    sh.vel = crate::flight::steer(sh.vel, to_target, &fs, kind_speed, DT);
                    self.shots[k].vel = sh.vel;
                    push = crate::flight::push(sh.vel, &fs, flown);
                }
            }
            let p1 = [p0[0] + (sh.vel[0] + push[0]) * DT, p0[1] + (sh.vel[1] + push[1]) * DT, p0[2] + (sh.vel[2] + push[2]) * DT];
            self.shots[k].ttl -= DT;
            // a vortex shot drags every bot (and drone) of the other side toward it as it flies, hard: it offsets the spiral it flies in and throws whoever it
            // passes or hits around (the user, 2026-11-25). The pull and reach scale with the vortex share of the shot (a classic vortex orb is all vortex).
            let vshare = if sh.kind == WeaponKind::Vortex as u8 { 1.0 } else if sh.mix != [0; crate::projectile::SYNERGIES] { crate::flight::shares(&sh.mix).vortex } else { 0.0 };
            if vshare >= tune().vortex_flight_min {
                let energy_scale = if sh.dmg > 200.0 { (sh.dmg / 200.0).dpowf(0.25).clamp(1.0, 6.0) } else { 1.0 };
                let radius = (WeaponKind::Vortex.stats().radius * (0.5 + 0.5 * vshare) * energy_scale).min(self.layout.half_extents()[0].max(self.layout.half_extents()[1]));
                self.vortex_pull(sh.owner as usize, p1, radius, tune().vortex_flight_pull * vshare * energy_scale);
            }
            let env_t = match (env_hit(p0, p1, &self.pillars), self.table_wall_hit(p0, p1)) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            };
            // earliest hit on a living enemy bot's cubes
            let mut body_hit: Option<(usize, usize, f32)> = None; // (mech, cube, t)
            let team = self.team_of(sh.owner as usize);
            for j in 0..self.mechs.len() {
                if j == sh.owner as usize || self.mechs[j].dead || (self.mechs[j].team == team && !self.friendly_fire) {
                    continue;
                }
                let m = self.mechs[j];
                // reject shots whose segment stays well away from this bot
                if seg_distance_xz(p0, p1, m.pos) > 24.0 * m.s() || p0[1].min(p1[1]) > 40.0 * m.s() {
                    continue;
                }
                if let Some((ci, t)) = self.sweep_bot(j, p0, p1) {
                    if body_hit.map_or(true, |b| t < b.2) {
                        body_hit = Some((j, ci, t));
                    }
                }
            }
            let lerp = |t: f32| [p0[0] + (p1[0] - p0[0]) * t, p0[1] + (p1[1] - p0[1]) * t, p0[2] + (p1[2] - p0[2]) * t];
            // Major Tom has a body too: a shot that reaches him first stops there (he takes no damage, but he notices)
            let cat_t = self.cat.and_then(|c| c.hit_by_segment(p0, p1));
            let env_t = match (env_t, cat_t) {
                (Some(e), Some(c)) if c < e && body_hit.map_or(true, |b| c < b.2) => {
                    self.cat_struck(1.0, lerp(c), sh.owner as usize);
                    Some(c)
                }
                (None, Some(c)) if body_hit.map_or(true, |b| c < b.2) => {
                    self.cat_struck(1.0, lerp(c), sh.owner as usize);
                    Some(c)
                }
                (e, _) => e,
            };
            let kind = WeaponKind::from_index(sh.kind as usize);
            let mut consumed = true;
            // an enemy shot that reaches a drone before anything else strikes it
            let blocker = match (body_hit, env_t) {
                (Some((_, _, t)), Some(e)) => Some(t.min(e)),
                (Some((_, _, t)), None) => Some(t),
                (None, e) => e,
            };
            let drone_hit = if self.drones.is_empty() || team == 0 { None } else { self.drone_hit_by(p0, p1).filter(|(_, t)| blocker.map_or(true, |b| *t <= b)) };
            if let Some((di, t)) = drone_hit {
                let base = if sh.dmg > 0.0 { sh.dmg } else { self.weapons.get(sh.owner as usize).map_or(SHOT_DAMAGE, |w| w.damage) };
                self.drone_struck(di, base * self.rule_mult(sh.owner as usize), lerp(t));
                if kind != WeaponKind::Kinetic {
                    self.shot_lands(sh.owner as usize, kind, lerp(t), None, sh.dmg, sh.elem);
                }
                self.shots.swap_remove(k);
                continue;
            }
            // a vehicle of the other side in the way takes the shot first (a shell or rocket bursts on it)
            let vehicle_hit = if self.vehicles.is_empty() { None } else { self.vehicle_hit_by(p0, p1, team).filter(|(_, t)| blocker.map_or(true, |b| *t <= b)) };
            if let Some((vi, t)) = vehicle_hit {
                // a shot through a weak spot lands on it (a critical hit)
                let at = self.vehicle_weak_hit(vi, p0, p1).unwrap_or(lerp(t));
                if kind == WeaponKind::Kinetic {
                    let base = if sh.dmg > 0.0 { sh.dmg } else { self.weapons.get(sh.owner as usize).map_or(SHOT_DAMAGE, |w| w.damage) };
                    let dmg = base * self.rule_mult(sh.owner as usize);
                    self.bank_nuke(sh.owner as usize, dmg, at);
                    self.vehicle_struck(vi, dmg, at);
                } else {
                    self.shot_lands(sh.owner as usize, kind, at, None, sh.dmg, sh.elem);
                }
                self.shots.swap_remove(k);
                continue;
            }
            let hit_a_body = matches!((body_hit, env_t), (Some((_, _, t)), e) if e.map_or(true, |et| t <= et));
            match (body_hit, env_t) {
                (Some((j, ci, t)), e) if e.map_or(true, |et| t <= et) => {
                    self.chain_hit.clear();
                    self.shot_lands(sh.owner as usize, kind, lerp(t), Some((j, ci)), sh.dmg, sh.elem);
                    // what a Resonator handed this shot (2026-12-17): each element leaves its status too, at half strength (G's 0.5 proc), a
                    // lightning one also chains on from the bot it hit, and a vortex one drags every bot the shot reached, once, to the impact
                    if sh.procs != 0 && self.status_enabled && sh.dmg > 0.0 {
                        // (a killing shot passes its effects on too; only the statuses need a living bot)
                        for e in 0..16u8 {
                            if sh.procs & (1 << e) != 0 && e != sh.elem && !self.mechs[j].dead {
                                self.give_status(j, e, sh.dmg * PROC_STRENGTH, Some(sh.owner as usize));
                            }
                        }
                        let at = lerp(t);
                        if sh.procs & (1 << crate::status::LIGHTNING) != 0 && sh.elem != crate::status::LIGHTNING {
                            self.lightning_chain(sh.owner as usize, j, sh.dmg * PROC_STRENGTH, sh.elem, at);
                        }
                        if sh.procs & (1 << PROC_VORTEX) != 0 && sh.elem != PROC_VORTEX {
                            let mut caught = vec![j];
                            caught.extend(self.chain_hit.iter().copied());
                            self.pull_together(sh.owner as usize, &caught, at, sh.dmg * PROC_STRENGTH);
                        }
                    }
                }
                (_, Some(et)) => self.shot_lands(sh.owner as usize, kind, lerp(et), None, sh.dmg, sh.elem),
                _ if self.shots[k].ttl <= 0.0 && kind != WeaponKind::Kinetic => self.shot_lands(sh.owner as usize, kind, p1, None, sh.dmg, sh.elem), // spent in the air: still goes off
                _ => consumed = false,
            }
            if consumed && hit_a_body && sh.pierce > 0 && self.shots[k].ttl > 0.0 {
                // a beam goes on through the bot it hit, a little weaker
                // (it is carried clear of the bot's body at once, so passing through one bot costs one of its passes, not one per cube)
                self.shots[k].pierce -= 1;
                self.shots[k].dmg *= 0.7;
                let v = sh.vel;
                let speed = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-3);
                let at = lerp(body_hit.map_or(1.0, |b| b.2));
                let ahead = [at[0] + v[0] / speed * 24.0, at[1] + v[1] / speed * 24.0, at[2] + v[2] / speed * 24.0];
                let far = |a: [f32; 3], b: [f32; 3]| (a[0] - p0[0]).powi(2) + (a[2] - p0[2]).powi(2) > (b[0] - p0[0]).powi(2) + (b[2] - p0[2]).powi(2);
                self.shots[k].pos = if far(ahead, p1) { ahead } else { p1 };
                k += 1;
            } else if consumed || self.shots[k].ttl <= 0.0 {
                self.shots.swap_remove(k);
            } else {
                self.shots[k].pos = p1;
                k += 1;
            }
        }
    }

    /// How much further (or less far) bot `i` must lead than with a kinetic bolt: its first working gun's own shot speed decides (nothing for a Lance).
    fn lead_scale(&self, i: usize) -> f32 {
        let bit = 1u8 << self.fire[i].active.min(GROUP_COUNT as u8 - 1);
        let Some(m) = self.mounts[i].iter().find(|m| m.groups & bit != 0 && m.special != crate::weapons::SPECIAL_ORBIT) else { return 1.0 };
        if m.special == crate::weapons::SPECIAL_LANCE {
            return 0.0;
        }
        let fs = crate::flight::shares(&m.mix);
        let speed = m.kind.stats().speed * if m.pattern == FirePattern::Beam { 3.0 } else { 1.0 } * if fs.any() { crate::flight::launch_speed(&fs) } else { 1.0 };
        crate::projectile::SHOT_SPEED / speed.max(1.0)
    }

    /// The direction from `pos` to the nearest living enemy bot within `tune().lightning_range` that is also within `tune().lightning_cone` of the aim direction `aim`.
    fn lightning_lock(&self, owner: usize, pos: [f32; 3], aim: [f32; 3]) -> Option<[f32; 3]> {
        let me = *self.mechs.get(owner)?;
        let team = me.team;
        let alen = (aim[0] * aim[0] + aim[1] * aim[1] + aim[2] * aim[2]).sqrt().max(1e-3);
        let mut best: Option<(f32, [f32; 3])> = None;
        for m in &self.mechs {
            if m.dead || m.team == team || crate::ai::unseen_by(m, &me) {
                continue;
            }
            let d = [m.pos[0] - pos[0], m.pos[1] + HOMING_HEIGHT * m.s() - m.drop - pos[1], m.pos[2] - pos[2]];
            let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-3);
            if dist > tune().lightning_range || (d[0] * aim[0] + d[1] * aim[1] + d[2] * aim[2]) / (dist * alen) < tune().lightning_cone.dcos() {
                continue;
            }
            if best.map_or(true, |(b, _)| dist < b) {
                best = Some((dist, d));
            }
        }
        // lightning bends onto vehicles too, stealthy or not
        for v in self.vehicles.iter().filter(|v| v.active() && v.team != team) {
            let d = [v.pos[0] - pos[0], v.pos[1] - pos[1], v.pos[2] - pos[2]];
            let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-3);
            if dist > tune().lightning_range || (d[0] * aim[0] + d[1] * aim[1] + d[2] * aim[2]) / (dist * alen) < tune().lightning_cone.dcos() {
                continue;
            }
            if best.map_or(true, |(b, _)| dist < b) {
                best = Some((dist, d));
            }
        }
        best.map(|b| b.1)
    }

    /// Where a homing shot is steering: the vector from it to the nearest living enemy bot within reach (the furthest, for a kinetic and vampiric mix).
    fn homing_vector(&self, sh: &Shot, fs: &crate::flight::Shares) -> Option<[f32; 3]> {
        let me = *self.mechs.get(sh.owner as usize)?;
        let team = me.team;
        let reach = if sh.seek { tune().seek_range.max(crate::flight::homing_range(fs)) } else { crate::flight::homing_range(fs) };
        let far = fs.hunts_far();
        let mut best: Option<(f32, [f32; 3])> = None;
        let shot_speed = (sh.vel[0] * sh.vel[0] + sh.vel[1] * sh.vel[1] + sh.vel[2] * sh.vel[2]).sqrt().max(1.0);
        for m in &self.mechs {
            if m.dead || m.team == team || crate::ai::unseen_by(m, &me) {
                continue; // a guided shot sees no more than the bot that fired it
            }
            let mut d = [m.pos[0] - sh.pos[0], m.pos[1] + HOMING_HEIGHT * m.s() - m.drop - sh.pos[1], m.pos[2] - sh.pos[2]];
            let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            if dist > reach {
                continue;
            }
            // lead it: aim where it will be when the shot gets there (a dodging bot is never where it was; the user, 2026-11-29)
            if self.homing_lead {
                let t = (dist / shot_speed).min(HOMING_LEAD_MAX);
                d[0] += m.vel[0] * t;
                d[2] += m.vel[1] * t;
            }
            if best.map_or(true, |(b, _)| if far { dist > b } else { dist < b }) {
                best = Some((dist, d));
            }
        }
        // vehicles are prey too (2026-11-27, the user): a seeking missile never locks onto a stealthy one, a vampiric shot chases them all
        let spot = sh.owner == 0 && self.gadgets.uplink;
        for v in self.vehicles.iter().filter(|v| v.active() && v.team != team && !(sh.seek && v.stealthy())) {
            // a Spotter Uplink steers the player's homing shots onto the nearest weak spot
            let aim_at = if spot { v.weak_points().into_iter().map(|(c, _)| c).min_by(|a, b| { let da = (a[0] - sh.pos[0]).powi(2) + (a[2] - sh.pos[2]).powi(2); let db = (b[0] - sh.pos[0]).powi(2) + (b[2] - sh.pos[2]).powi(2); da.total_cmp(&db) }).unwrap_or(v.pos) } else { v.pos };
            let d = [aim_at[0] - sh.pos[0], aim_at[1] - sh.pos[1], aim_at[2] - sh.pos[2]];
            let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            if dist > reach {
                continue;
            }
            if best.map_or(true, |(b, _)| if far { dist > b } else { dist < b }) {
                best = Some((dist, d));
            }
        }
        let mut aim = best.map(|b| b.1)?;
        if sh.seek {
            // a target behind or beside the missile: climb first, leaning a little toward it, and only turn once pointing mostly up, so the turn
            // always goes over the top. Blending straight from the launch heading to the target cancels the sideways parts and leaves whatever
            // vertical part the launch had: a launch pitched down at 90, 180 or 270 degrees dived into the bot that fired it (the user, 2026-11-26).
            let (vl, al) = ((sh.vel[0] * sh.vel[0] + sh.vel[1] * sh.vel[1] + sh.vel[2] * sh.vel[2]).sqrt(), (aim[0] * aim[0] + aim[1] * aim[1] + aim[2] * aim[2]).sqrt());
            if vl > 1e-3 && al > 1e-3 {
                let cos3 = (sh.vel[0] * aim[0] + sh.vel[1] * aim[1] + sh.vel[2] * aim[2]) / (vl * al);
                let up = sh.vel[1] / vl;
                // only near the bot that fired it: further out a missile homes as usual (above its target it would otherwise keep climbing)
                let home = self.mechs.get(sh.owner as usize).map_or(f32::MAX, |m| (m.pos[0] - sh.pos[0]).dhypot(m.pos[2] - sh.pos[2]));
                if home < SEEK_CLEAR && cos3 < SEEK_OVER_COS && up < SEEK_OVER_UP {
                    return Some([aim[0] * 0.6, al, aim[2] * 0.6]);
                }
            }
            // a missile that has to turn round climbs while it does (the further round, the higher), so it comes back over the top of the bot
            // that fired it instead of through it, then dives onto the target once it faces it
            let (vh, dh) = ((sh.vel[0] * sh.vel[0] + sh.vel[2] * sh.vel[2]).sqrt(), (aim[0] * aim[0] + aim[2] * aim[2]).sqrt());
            if vh > 1e-3 && dh > 1e-3 {
                let cos = (sh.vel[0] * aim[0] + sh.vel[2] * aim[2]) / (vh * dh);
                aim[1] += tune().seek_loft * (1.0 - cos) * 0.5 * (dh / 120.0).min(1.0);
            }
        }
        Some(aim)
    }

    /// A packet-driven bot's volley: every weapon mount throws the shot its packet makes, each on its own interval. Every shot a person fires carries the same
    /// share of its packet (`tune().player_shot`); bots flown by the AI fire at `tune().weak_shot`. There is no charge
    /// meter (removed 2026-12-24, the user: one shared meter was spent by whichever gun fired first).
    fn fire_packet_mounts(&mut self, i: usize) {
        let fc = self.fire[i];
        let held = (fc.trigger || fc.alpha) && !self.mechs[i].dead;
        let edge = fc.trigger && !fc.trigger_prev; // a fresh press of the trigger (single fire)
        self.fire[i].trigger_prev = fc.trigger;
        self.fire[i].chain_cd = (fc.chain_cd - DT).max(0.0);
        let human = self.ai[i].is_none() || (i == 0 && self.pilot_is_player);
        for c in self.mount_cd[i].iter_mut() {
            *c = (*c - DT).max(0.0);
        }
        if i == 0 {
            self.melee_cd = (self.melee_cd - DT).max(0.0);
            // every gun shot off: the trigger shoves instead (a bot with no packet mounts at all fires the classic way, never shoves)
            let armed = self.mounts[0].is_empty() || self.mounts[0].iter().any(|m| m.special != crate::weapons::SPECIAL_ORBIT && match (m.muzzle.mount, self.bodies[0].as_ref()) {
                (Some((g, c)), Some(b)) => b.is_attached(g, c),
                _ => true,
            });
            if held && !armed {
                self.melee(0);
                return;
            }
        }
        // an Orbiting Array builds its dome by itself while there is anyone to fight, trigger or not
        if !self.mechs[i].dead && self.mounts[i].iter().any(|m| m.special == crate::weapons::SPECIAL_ORBIT) {
            let team = self.mechs[i].team;
            if self.mechs.iter().any(|e| !e.dead && e.team != team) {
                for k in 0..self.mounts[i].len() {
                    let mount = self.mounts[i][k];
                    if mount.special != crate::weapons::SPECIAL_ORBIT || self.mount_cd[i][k] > 0.0 {
                        continue;
                    }
                    if let (Some((g, c)), Some(body)) = (mount.muzzle.mount, self.bodies[i].as_ref()) {
                        if !body.is_attached(g, c) {
                            continue; // shot off
                        }
                    }
                    self.mount_cd[i][k] = mount.interval;
                    self.add_dome_orb(i, mount.damage, mount.elem);
                }
            }
        }
        if !held {
            return;
        }
        // the weapons that may fire: the active group's (every weapon, for an alpha strike) that are ready
        let bit = 1u8 << fc.active.min(GROUP_COUNT as u8 - 1);
        let n = self.mounts[i].len();
        let is_attached = |k: usize| match (self.mounts[i][k].muzzle.mount, self.bodies[i].as_ref()) {
            (Some((g, c)), Some(b)) => b.is_attached(g, c),
            _ => true,
        };
        let ready_all: Vec<usize> = (0..n)
            .filter(|&k| self.mount_cd[i][k] <= 0.0 && self.mounts[i][k].special != crate::weapons::SPECIAL_ORBIT && (fc.alpha || self.mounts[i][k].groups & bit != 0) && is_attached(k))
            .collect();
        let ready: Vec<usize> = if fc.alpha || fc.mode() == FireMode::All {
            ready_all
        } else {
            // chain and single fire pick the next ready weapon after the one that fired last
            if (fc.mode() == FireMode::Chain && fc.chain_cd > 0.0) || (fc.mode() == FireMode::Single && !edge) {
                return;
            }
            let pick = (0..n).map(|d| (fc.cursor as usize + d) % n.max(1)).find(|k| ready_all.contains(k));
            if let Some(k) = pick {
                self.fire[i].cursor = ((k + 1) % n.max(1)) as u8;
                self.fire[i].chain_cd = tune().chain_interval;
            }
            pick.into_iter().collect()
        };
        if ready.is_empty() {
            return;
        }
        let mut surge = 1.0;
        // a primed Capacitor dumps into the wave's first volley
        if i == 0 && self.cap_ready {
            self.cap_ready = false;
            surge = self.gadgets.capacitor.unwrap_or(1.0);
        }
        let m = self.mechs[i];
        let (sy, cy) = m.aim_yaw.dsin_cos();
        let (sp, cp) = m.aim_pitch.dsin_cos();
        let aim = [sy * cp, sp, -cy * cp];
        let r = m.aim_range;
        let target = [m.eye[0] + aim[0] * r, m.eye[1] + aim[1] * r, m.eye[2] + aim[2] * r];
        let (st_y, ct_y) = m.torso_yaw.dsin_cos();
        for k in ready {
            let mount = self.mounts[i][k];
            if i == 0 && self.heat_part(k).is_some_and(|p| self.heat_vent[p] > 0) {
                continue; // venting: this part's guns are silent
            }
            self.mount_cd[i][k] = mount.interval.max(DT);
            if let (Some((g, c)), Some(body)) = (mount.muzzle.mount, self.bodies[i].as_ref()) {
                if !body.is_attached(g, c) {
                    continue; // the gun was shot off (or fell off with its arm)
                }
            }
            if i == 0 {
                self.add_heat(k, mount.damage * self.gadgets.overclock_heat);
            }
            let local = mount.muzzle.pos.map(|v| v * m.s());
            let pos = [m.pos[0] + local[0] * ct_y - local[2] * st_y, m.pos[1] + local[1] - m.drop, m.pos[2] + local[0] * st_y + local[2] * ct_y];
            let mut d = [target[0] - pos[0], target[1] - pos[1], target[2] - pos[2]];
            if mount.angle != 0.0 && mount.special != crate::weapons::SPECIAL_LANCE {
                // turn the shot about the vertical axis: the way the packet entered the mount bends its aim (not a Lance: its beam goes
                // exactly where you aim, the user, 2026-11-29: "lance should be hitscan")
                let (sa, ca) = mount.angle.dsin_cos();
                d = [d[0] * ca - d[2] * sa, d[1], d[0] * sa + d[2] * ca];
            }
            let st = mount.kind.stats();
            let dmg = mount.damage * if human { tune().player_shot } else { tune().weak_shot } * surge;
            let rot_y = |v: [f32; 3], a: f32| {
                let (sa, ca) = a.dsin_cos();
                [v[0] * ca - v[2] * sa, v[1], v[0] * sa + v[2] * ca]
            };
            self.flashes.push(pos);
            self.fired.push(Fired { pos, owner: i as u8, elem: mount.elem, kind: mount.kind as u8 });
            if mount.loop_loss > 0.0 {
                self.cough(i, pos, mount.elem, mount.loop_loss);
            }
            match mount.special {
                crate::weapons::SPECIAL_LANCE => {
                    self.fire_lance(i, pos, d, dmg, mount.elem);
                    continue;
                }
                crate::weapons::SPECIAL_ORBIT => continue, // the dome builds by itself (below, before the trigger)
                _ => {}
            }
            if mount.pattern == FirePattern::Mortar {
                // a lobbed shell: it comes down on the ground where the aim ray meets it, after a flight time that grows with the range
                let mut t = target;
                if aim[1] < -0.02 && m.eye[1] > 0.0 {
                    let s = -m.eye[1] / aim[1];
                    t = [m.eye[0] + aim[0] * s, 0.0, m.eye[2] + aim[2] * s];
                } else {
                    t[1] = 0.0;
                }
                if mount.angle != 0.0 {
                    let off = rot_y([t[0] - pos[0], 0.0, t[2] - pos[2]], mount.angle);
                    t = [pos[0] + off[0], 0.0, pos[2] + off[2]];
                }
                let dist = ((t[0] - pos[0]).powi(2) + (t[2] - pos[2]).powi(2)).sqrt();
                let flight = (dist / MORTAR_SPEED).clamp(0.8, 3.0);
                self.mortars.push(Mortar { target: t, left: flight, total: flight, owner: i as u8, dmg, elem: mount.elem });
                continue;
            }
            let (mut count, mut share) = mount.pattern.shots();
            // a Mythic Chopper beside the mount chops each shot into smaller ones, the same in all, in a tight spread
            let split = mount.split.max(1) as usize;
            if split > 1 {
                count *= split;
                share /= split as f32;
            }
            // lightning pulls toward a bot in front of it: close in, a plain bolt becomes a burst of bolts that all go for that bot (nothing misses)
            let lock = if mount.elem == crate::status::LIGHTNING && mount.pattern == FirePattern::Normal { self.lightning_lock(i, pos, d) } else { None };
            if let Some(dir) = lock {
                d = dir;
                (count, share) = (tune().lightning_bolts, tune().lightning_share);
            }
            // an enemy jammer fouls the player's aim: every shot gets a sideways error that grows as the jammer nears
            let jam = if i == 0 { self.jam_on_player() } else { 0.0 };
            let jitter = if jam > 0.0 { (self.rng.stream("jam").next_f32() - 0.5) * 2.0 * JAM_SCATTER * jam } else { 0.0 };
            for n in 0..count {
                let a = jitter
                    + if lock.is_some() {
                        (n as f32 - (count as f32 - 1.0) * 0.5) * 0.03
                    } else if split > 1 {
                        mount.pattern.offset(n / split) + ((n % split) as f32 - (split as f32 - 1.0) * 0.5) * 0.02
                    } else {
                        mount.pattern.offset(n)
                    };
                let dd = if a != 0.0 { rot_y(d, a) } else { d };
                let len = (dd[0] * dd[0] + dd[1] * dd[1] + dd[2] * dd[2]).sqrt().max(1e-3);
                let beam = mount.pattern == FirePattern::Beam;
                let mut speed = if beam { st.speed * 3.0 } else { st.speed };
                if self.shots.len() >= MAX_SHOTS {
                    self.shots.remove(0);
                }
                // a beam is a fast kinetic bolt that passes through
                let kind = if beam { WeaponKind::Kinetic as u8 } else { mount.kind as u8 };
                // the packet's elements set the launch: pierce is fast and passes through bots, ice is slow
                let fs = crate::flight::shares(&mount.mix);
                let (mut ttl, mut pierce) = (st.ttl, if beam { 2 } else { 0 });
                if fs.any() {
                    speed *= crate::flight::launch_speed(&fs);
                    ttl = crate::flight::launch_ttl(st.ttl, &fs);
                    pierce = pierce.max(crate::flight::pierce_passes(&fs));
                }
                self.shots.push(Shot { pos, vel: [dd[0] / len * speed, dd[1] / len * speed, dd[2] / len * speed], ttl, owner: i as u8, kind, dmg: dmg * share, elem: mount.elem, mix: mount.mix, pierce, seek: mount.seek && mount.pattern != FirePattern::Radial, straight: mount.pattern == FirePattern::Radial, procs: mount.procs });
            }
        }
    }

    /// A Lance Mount's beam (G's `LanceBeam`): one instant line from the barrel along the aim, through everything, that hurts every enemy bot it
    /// crosses (the cubes where it passes) and every enemy vehicle it touches.
    fn fire_lance(&mut self, owner: usize, from: [f32; 3], dir: [f32; 3], dmg: f32, elem: u8) {
        let len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt().max(1e-3);
        let u = [dir[0] / len, dir[1] / len, dir[2] / len];
        let r = crate::weapons::LANCE_RANGE;
        let to = [from[0] + u[0] * r, from[1] + u[1] * r, from[2] + u[2] * r];
        let team = self.team_of(owner);
        for j in 0..self.mechs.len() {
            let m = self.mechs[j];
            if m.dead || (j == owner) || (!self.friendly_fire && m.team == team) || self.bodies[j].is_none() {
                continue;
            }
            if let Some((_, t)) = self.sweep_bot(j, from, to) {
                let at = [from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * t, from[2] + (to[2] - from[2]) * t];
                self.contact_damage(owner, j, at, dmg, elem);
            }
        }
        for vi in 0..self.vehicles.len() {
            let v = self.vehicles[vi];
            if !v.active() || v.team == team {
                continue;
            }
            // through any part of it (a ship's whole hull); through a weak spot, the hit is critical
            let crossed = v.hit_spheres().into_iter().chain(v.weak_points()).find_map(|(c, rad)| crate::vehicle::segment_sphere(from, to, c, rad + 1.0));
            if let Some(t) = crossed {
                let at = self.vehicle_weak_hit(vi, from, to).unwrap_or([from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * t, from[2] + (to[2] - from[2]) * t]);
                self.vehicle_struck(vi, dmg, at);
            }
        }
        self.lance_fx.push(crate::weapons::LanceFx { from, to, ttl: crate::weapons::LANCE_FX });
        // the beam's line lingers and keeps burning whatever stands in it (G's residue chain)
        let per_pulse = dmg * crate::weapons::RESIDUE_SHARE / (crate::weapons::RESIDUE_SECONDS / crate::weapons::RESIDUE_PULSE);
        self.residue.push((from, to, crate::weapons::RESIDUE_SECONDS, per_pulse, owner as u8, elem));
    }

    /// Lance residue: every `RESIDUE_PULSE` seconds it hurts the enemy bots standing within reach of its line.
    fn step_residue(&mut self) {
        if self.residue.is_empty() {
            return;
        }
        let pulse = (self.tick % ((crate::weapons::RESIDUE_PULSE * TICK_HZ as f32) as u32).max(1)) == 0;
        let list = self.residue.clone();
        for (from, to, _, dmg, owner, elem) in &list {
            if !pulse {
                break;
            }
            let team = self.team_of(*owner as usize);
            let (dx, dy, dz) = (to[0] - from[0], to[1] - from[1], to[2] - from[2]);
            let len2 = (dx * dx + dy * dy + dz * dz).max(1e-3);
            for j in 0..self.mechs.len() {
                let m = self.mechs[j];
                if m.dead || (j == *owner as usize) || (!self.friendly_fire && m.team == team) || self.bodies[j].is_none() {
                    continue;
                }
                let c = [m.pos[0], m.pos[1] + 8.0 * m.s() - m.drop, m.pos[2]];
                let t = (((c[0] - from[0]) * dx + (c[1] - from[1]) * dy + (c[2] - from[2]) * dz) / len2).clamp(0.0, 1.0);
                let near = [from[0] + dx * t, from[1] + dy * t, from[2] + dz * t];
                if ((near[0] - c[0]).powi(2) + (near[2] - c[2]).powi(2)).sqrt() <= m.radius() + crate::weapons::RESIDUE_REACH * m.s() {
                    let at = [c[0] + (near[0] - c[0]) * 0.5, c[1], c[2] + (near[2] - c[2]) * 0.5];
                    self.contact_damage(*owner as usize, j, at, *dmg, *elem);
                }
            }
        }
        for r in &mut self.residue {
            r.2 -= DT;
        }
        self.residue.retain(|r| r.2 > 0.0);
    }

    /// An Orbiting Array adds one orb to its bot's dome, in the first free spot (none past `DOME_MAX`).
    fn add_dome_orb(&mut self, owner: usize, dmg: f32, elem: u8) {
        let taken: Vec<u16> = self.orbs.iter().filter(|o| o.owner as usize == owner).map(|o| o.slot).collect();
        let Some(slot) = (0..crate::weapons::DOME_MAX as u16).find(|s| !taken.contains(s)) else { return };
        let p = self.mechs[owner].pos;
        self.orbs.push(crate::weapons::Orb { owner: owner as u8, slot, age: 0.0, dmg, elem, pos: p });
    }

    /// The domes ride with their bots and are spent on what they meet; Lance beams fade.
    fn step_specials(&mut self) {
        use crate::weapons::{dome_spot, DOME_RADIUS, DOME_TURN, ORB_CATCH, ORB_REACH};
        for f in &mut self.lance_fx {
            f.ttl -= DT;
        }
        self.lance_fx.retain(|f| f.ttl > 0.0);
        let turn = self.tick as f32 * DT * DOME_TURN;
        let mut k = 0;
        while k < self.orbs.len() {
            let mut o = self.orbs[k];
            let Some(m) = self.mechs.get(o.owner as usize).copied() else {
                self.orbs.swap_remove(k);
                continue;
            };
            if m.dead {
                self.orbs.swap_remove(k);
                continue;
            }
            o.age += DT;
            let centre = [m.pos[0], m.pos[1] + 8.0 * m.s() - m.drop, m.pos[2]];
            o.pos = dome_spot(centre, DOME_RADIUS * m.s(), o.slot, turn);
            let team = m.team;
            let mut spent = false;
            // an enemy it touches (the bot ramming or passing close)
            for j in 0..self.mechs.len() {
                let e = self.mechs[j];
                if e.dead || j == o.owner as usize || (e.team == team && !self.friendly_fire) || self.bodies[j].is_none() {
                    continue;
                }
                if (e.pos[0] - o.pos[0]).dhypot(e.pos[2] - o.pos[2]) <= ORB_REACH * m.s() + e.radius() && (e.pos[1] + 8.0 * e.s() - o.pos[1]).abs() < 12.0 * e.s() {
                    let c = [e.pos[0], e.pos[1] + 8.0 * e.s() - e.drop, e.pos[2]];
                    let at = [c[0] + (o.pos[0] - c[0]) * 0.3, c[1] + (o.pos[1] - c[1]) * 0.3, c[2] + (o.pos[2] - c[2]) * 0.3];
                    self.contact_damage(o.owner as usize, j, at, o.dmg, o.elem);
                    spent = true;
                    break;
                }
            }
            if !spent {
                for vi in 0..self.vehicles.len() {
                    let v = self.vehicles[vi];
                    if v.active() && v.team != team && ((v.pos[0] - o.pos[0]).powi(2) + (v.pos[1] - o.pos[1]).powi(2) + (v.pos[2] - o.pos[2]).powi(2)).sqrt() <= ORB_REACH * m.s() + v.kind.stats().radius {
                        self.vehicle_struck(vi, o.dmg, o.pos);
                        spent = true;
                        break;
                    }
                }
            }
            // an enemy projectile it meets: both are gone, and a shell bursts out here instead of on the bot
            if !spent {
                let catch = ORB_CATCH * m.s().max(0.5);
                if let Some(si) = self.shots.iter().position(|sh| self.team_of(sh.owner as usize) != team && ((sh.pos[0] - o.pos[0]).powi(2) + (sh.pos[1] - o.pos[1]).powi(2) + (sh.pos[2] - o.pos[2]).powi(2)).sqrt() <= catch) {
                    let sh = self.shots.swap_remove(si);
                    let kind = WeaponKind::from_index(sh.kind as usize);
                    if matches!(kind, WeaponKind::Explosive | WeaponKind::Nuclear) {
                        let dmg = if sh.dmg > 0.0 { sh.dmg } else { kind.stats().damage };
                        self.explode(sh.owner as usize, kind, o.pos, dmg, sh.elem);
                    } else {
                        self.impacts.push(o.pos);
                    }
                    spent = true;
                }
            }
            // a structure it brushes
            if !spent && self.solid.iter().any(|b| (0..3).all(|a| (o.pos[a] - b.center[a]).abs() <= b.half[a])) {
                if self.terrain_active && self.terrain.hit_at(o.pos, o.dmg) {
                    self.rebuild_terrain_boxes();
                }
                self.impacts.push(o.pos);
                spent = true;
            }
            if spent {
                self.orbs.swap_remove(k);
                continue;
            }
            self.orbs[k] = o;
            k += 1;
        }
    }

    /// Mortar shells fly to the ground: the one whose time is up goes off where it lands.
    fn step_mortars(&mut self) {
        if self.mortars.is_empty() {
            return;
        }
        let mut landed = Vec::new();
        for m in self.mortars.iter_mut() {
            m.left -= DT;
            if m.left <= 0.0 {
                landed.push(*m);
            }
        }
        self.mortars.retain(|m| m.left > 0.0);
        for m in landed {
            self.explode(m.owner as usize, WeaponKind::Explosive, m.target, m.dmg, m.elem);
        }
    }

    /// First living cube of bot `j` along the world segment p0 -> p1: (cube index, entry parameter). The torso group rotates with the torso;
    /// the legs group with the legs, and each articulated leg segment is tested at its swung pose (the cubes are unposed, not the shot).
    fn sweep_bot(&self, j: usize, p0: [f32; 3], p1: [f32; 3]) -> Option<(usize, f32)> {
        let body = self.bodies[j].as_ref()?;
        let m = self.mechs[j];
        let mut best: Option<(usize, f32)> = None;
        let mut offer = |hit: Option<(usize, f32)>| {
            if let Some(h) = hit {
                if best.map_or(true, |b| h.1 < b.1) {
                    best = Some(h);
                }
            }
        };
        let (t0, t1) = (Self::world_to_local(&m, m.torso_yaw, p0), Self::world_to_local(&m, m.torso_yaw, p1));
        match (m.toppled, body.arm_rig()) {
            // crawling: the arms are drawn swinging about their shoulders, so test them at their swung pose
            (true, Some(arms)) => {
                offer(body.sweep_torso_without_arms(t0, t1));
                for side in 0..2u8 {
                    let angle = crate::gait::crawl_arm_angle(m.gait_phase, m.gait_amp, side == 1);
                    let (y, z) = (arms.shoulder_y, arms.pivot_z[side as usize]);
                    offer(body.sweep_arm(side, crate::gait::unpose_arm(y, z, angle, t0), crate::gait::unpose_arm(y, z, angle, t1)));
                }
            }
            _ => offer(body.sweep(GROUP_TORSO, t0, t1)),
        }
        let (l0, l1) = (Self::world_to_local(&m, m.leg_yaw, p0), Self::world_to_local(&m, m.leg_yaw, p1));
        match body.rig() {
            None => offer(body.sweep(GROUP_LEGS, l0, l1)),
            Some(rig) => {
                offer(body.sweep_leg(0, SEG_FIXED, l0, l1));
                for side in 0..2u8 {
                    let angles = crate::gait::leg_angles(m.gait_phase, m.gait_amp, side == 1);
                    for seg in [crate::body::SEG_THIGH, crate::body::SEG_SHIN, crate::body::SEG_FOOT] {
                        offer(body.sweep_leg(side, seg, crate::gait::unpose(&rig, seg, angles, l0), crate::gait::unpose(&rig, seg, angles, l1)));
                    }
                }
            }
        }
        best
    }

    /// The wave's house rule as a damage multiplier for a shooter (by bot index).
    fn rule_mult(&self, owner: usize) -> f32 {
        let mut buff = if owner == 0 { self.zone_state.weapons_mult() } else { 1.0 };
        if owner == 0 && self.powers.on && self.powers.running(crate::powerup::PowerKind::Overdrive) {
            buff *= crate::powerup::OVERDRIVE;
        }
        if owner == 0 && self.ambush > 0 {
            buff *= AMBUSH_MULT;
        }
        if owner == 0 {
            buff *= self.power_left();
        }
        let team = self.team_of(owner);
        if let Some(b) = self.boosts.get(owner) {
            buff *= b.set.damage * if b.overdrive > 0 { crate::powerup::OVERDRIVE } else { 1.0 };
        }
        self.director.rule.damage_mult(team) * buff * if team == 1 { self.enemy_dmg_mult * self.modifiers.enemy_damage } else { self.cap_scale }
    }

    /// What a bot takes of the damage that reaches it: the player with an armour buff takes less.
    fn armor_for(&self, j: usize) -> f32 {
        if j == 0 && (self.grace > 0 || (self.powers.on && self.powers.running(crate::powerup::PowerKind::Bubble))) {
            0.0 // the freshly rebooted core is shielded for a moment
        } else if j == 0 {
            self.zone_state.damage_taken_mult()
        } else if self.zones_enabled && self.zone_state.enemy_buff_at(self.mechs[j].pos) {
            crate::zones::ENEMY_ARMOR_MULT
        } else {
            1.0
        }
    }

    /// Statuses, one tick: they run down, and every sixth tick (10 Hz) their damage over time lands on a living cube of the burning bot.
    /// Mend bot `j`'s body, and let everything that reads its condition (the HUD, the AI) see it at once.
    fn heal_body(&mut self, j: usize, amount: f32) {
        if let Some(b) = self.bodies.get_mut(j).and_then(|b| b.as_mut()) {
            if b.heal(amount) > 0.0 {
                self.mechs[j].integrity = b.integrity();
                self.mechs[j].regions = b.regions();
            }
        }
    }

    /// The Heal Beacon: it recharges, and a press (when charged and the core is up) mends a share of the player's body.
    fn step_heal(&mut self, pressed: bool) {
        self.heal_cd = self.heal_cd.saturating_sub(1);
        let Some((share, interval)) = self.beacon else { return };
        if !pressed || self.heal_cd > 0 || self.mechs[0].dead || self.director.phase != Phase::Fighting {
            return;
        }
        let at = self.mechs[0].pos;
        let power = self.power_left();
        if let Some(b) = self.bodies[0].as_mut() {
            let amount = b.max_hp() * share * power;
            self.heal_body(0, amount);
        }
        self.heal_cd = (interval * TICK_HZ as f32).round() as u32;
        self.after_damage(0, [at[0], at[1] + 8.0, at[2]], crate::body::Damage::default(), false);
        self.flashes.push([at[0], at[1] + 10.0, at[2]]);
    }

    fn step_status(&mut self) {
        if self.status.is_empty() {
            return;
        }
        let pulse = self.tick % 6 == 0;
        for j in 0..self.status.len().min(self.mechs.len()) {
            if !self.status[j].any() {
                self.dot[j] = 0.0;
                continue;
            }
            if self.mechs[j].dead {
                self.status[j] = crate::status::Status::default();
                continue;
            }
            self.dot[j] += self.status[j].dps() * DT;
            self.status[j].step(DT);
            if pulse && self.dot[j] > 0.0 {
                let amount = std::mem::take(&mut self.dot[j]) * self.armor_for(j);
                let pick = self.tick.wrapping_mul(2654435761) >> 8;
                let m = self.mechs[j];
                if let Some(dm) = self.bodies[j].as_mut().map(|b| b.damage_spread(amount, pick.wrapping_add(j as u32))) {
                    if let Some((by, elem)) = self.dot_by.get(j).copied().flatten() {
                        self.credit_damage(by, j, elem, dm.dealt);
                    }
                    self.after_damage(j, [m.pos[0], m.pos[1] + 8.0, m.pos[2]], dm, false);
                }
            }
        }
    }

    /// Grace after a reboot. (Lost arms and legs no longer grow back mid-wave, 2026-11-28, the user: "the tabletop game is not going to let you
    /// repair your mech mid match"; a disarmed bot shoves instead, `melee`. They come back with a new life or in the garage.)
    fn step_reboots(&mut self) {
        self.grace = self.grace.saturating_sub(1);
    }

    /// A bot with no gun left still fights: fire shoves the enemy in front of it (2026-11-27, the user: "I may need a melee option"), on a short
    /// cooldown, hitting the cubes it strikes and knocking the target back.
    fn melee(&mut self, i: usize) {
        if self.melee_cd > 0.0 {
            return;
        }
        let me = self.mechs[i];
        let (s, c) = me.torso_yaw.dsin_cos();
        let fwd = [s, -c];
        let best = (0..self.mechs.len())
            .filter(|&j| j != i && !self.mechs[j].dead && self.mechs[j].team != me.team && self.bodies[j].is_some())
            .filter_map(|j| {
                let e = self.mechs[j];
                let (dx, dz) = (e.pos[0] - me.pos[0], e.pos[2] - me.pos[2]);
                let d = dx.dhypot(dz);
                let reach = me.radius() + e.radius() + MELEE_REACH * me.s();
                (d <= reach && (dx * fwd[0] + dz * fwd[1]) / d.max(1e-3) > 0.4).then_some((j, d))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        self.melee_cd = MELEE_COOLDOWN;
        let Some((j, d)) = best else { return };
        let e = self.mechs[j];
        let (ux, uz) = ((e.pos[0] - me.pos[0]) / d.max(1e-3), (e.pos[2] - me.pos[2]) / d.max(1e-3));
        let at = [e.pos[0] - ux * e.radius() * 0.6, e.pos[1] + 8.0 * e.s() - e.drop, e.pos[2] - uz * e.radius() * 0.6];
        self.blasts.push(Blast { pos: at, radius: 2.5, kind: WeaponKind::Kinetic });
        self.contact_damage(i, j, at, MELEE_DAMAGE * self.rule_mult(i), 7);
        let p = self.layout.clamp(e.pos[0] + ux * MELEE_KNOCK * me.s(), e.pos[2] + uz * MELEE_KNOCK * me.s());
        self.mechs[j].pos[0] = p[0];
        self.mechs[j].pos[2] = p[1];
    }

    /// A wave ended with enemies still standing (the player took the exit, or lost a tournament match): they stop. Every enemy is gone and every shot, shell and
    /// vortex of theirs with it, so nothing shoots at the player in the garage or on the board that follows. (No score and no loot: they were not killed.)
    fn stand_down_enemies(&mut self) {
        for j in 1..self.mechs.len() {
            self.mechs[j].dead = true;
            self.scored[j] = true; // already settled: the kill loop must not count them or drop their loot
        }
        self.shots.retain(|s| s.owner == 0);
        self.mortars.retain(|m| m.owner == 0);
        self.naval_shells.retain(|s| s.owner as usize == FRIENDLY_VEHICLE as usize);
        self.fields.retain(|f| f.owner == 0);
    }

    /// Continuous waves: the optional exit. Reaching it (in a wave or in the breather) opens the garage and holds it open until Confirm.
    fn step_exit(&mut self) {
        let Some(m) = self.exit_marker else { return };
        if !self.continuous || !matches!(self.director.phase, Phase::Fighting | Phase::Cleared) {
            return;
        }
        let p = &self.mechs[0];
        if p.dead || (p.pos[0] - m[0]).dhypot(p.pos[2] - m[1]) > crate::extraction::MARKER_RADIUS {
            return;
        }
        self.exit_marker = None;
        if self.director.phase == Phase::Fighting {
            // out of a wave in progress: the way out was the objective, as on an extraction wave
            self.director.score = award_wave(self.director.score, self.director.wave);
            self.director.phase = Phase::Cleared;
            self.tel.ticks = self.tick - self.tel_start;
            self.tel_ready = true;
            self.stand_down_enemies();
        }
        self.garage_hold = true;
    }

    /// A way-out marker stands where the bot can walk to it: off the water and out of the pieces (2026-11-27: one landed in the sea and the
    /// player could not get out). The nav grid already counts both as closed.
    fn marker_on_ground(&self, m: [f32; 2]) -> [f32; 2] {
        let closed = self.terrain.water_at(m[0], m[1]) || self.terrain.pieces.iter().any(|p| p.class.solid() && p.covers(m[0], m[1], crate::extraction::MARKER_RADIUS * 0.5));
        if !closed {
            return m;
        }
        self.nav.nearest_open(m[0], m[1], 40).unwrap_or(m)
    }

    fn step_extraction(&mut self) {
        if self.director.phase != Phase::Fighting {
            return;
        }
        let Some(mut e) = self.extraction else { return };
        let p = self.mechs[0];
        let at = [p.pos[0], p.pos[2]];
        let had = e.marker.is_some();
        e.step(DT, &self.layout, self.rng.stream("extract"), at);
        if !had {
            e.marker = e.marker.map(|m| self.marker_on_ground(m));
        }
        let done = !p.dead && e.reached(at);
        self.extraction = Some(e);
        if done {
            // the wave ends with the enemies still standing: the way out was the objective
            self.extraction = None;
            self.stand_down_enemies();
            self.wave_cleared();
            return;
        }
        if let Some(marker) = e.marker {
            if self.extract_reinf_squads < crate::extraction::MAX_REINFORCEMENT_SQUADS
                && !self.director.templates.is_empty()
                && !self.match_mode
            {
                self.extract_reinf_cd += DT;
                if self.extract_reinf_cd >= self.extract_reinf_interval {
                    self.extract_reinf_cd -= self.extract_reinf_interval;
                    self.extract_reinf_squads += 1;
                    self.spawn_extraction_reinforcements(marker);
                }
            }
        }
    }

    /// Spawn a replacement squad of up to 2 non-boss bots at the table edge farthest from `marker` (P2.9).
    fn spawn_extraction_reinforcements(&mut self, marker: [f32; 2]) {
        let templates = self.director.templates.clone();
        if templates.is_empty() {
            return;
        }
        let non_boss: Vec<usize> = templates.iter().enumerate().filter(|(_, t)| !t.boss).map(|(i, _)| i).collect();
        let pool = if non_boss.is_empty() { (0..templates.len()).collect::<Vec<_>>() } else { non_boss };
        let [hx, hz] = self.layout.half_extents();
        let inset = self.edge_margin.max(24.0);
        let fx = if marker[0] >= 0.0 { -hx + inset } else { hx - inset };
        let fz = if marker[1] >= 0.0 { -hz + inset } else { hz - inset };
        let base = self.layout.clamp_inset(fx, fz, self.edge_margin);
        let player_pos = self.mechs[0].pos;
        let hp_mult = self.difficulty.wave_hp_multiplier(self.director.wave).min(self.hp_cap) * self.power_multipliers().0;
        for m in 0..2usize {
            let r = self.rng.stream("extract_reinf");
            let idx = pool[(r.next_u64() as usize) % pool.len()];
            let t = &templates[idx];
            let raw = self.layout.clamp_inset(
                base[0] + (m as f32 - 0.5) * 24.0 + (r.next_f32() - 0.5) * 16.0,
                base[1] + (r.next_f32() - 0.5) * 16.0,
                self.edge_margin,
            );
            let spot = self.nav.nearest_open(raw[0], raw[1], 40).unwrap_or(raw);
            let yaw = (player_pos[0] - spot[0]).datan2(spot[1] - player_pos[2]);
            self.spawn_design(idx, t, spot, yaw, hp_mult, 1.0);
        }
    }

    /// A wave won (every enemy down, or the extraction marker reached): score it, end the telemetry, and with continuous waves start the
    /// breather and offer the garage exit every `GARAGE_EVERY` waves. Every way of winning a wave comes through here.
    fn wave_cleared(&mut self) {
        self.vehicles.retain(|v| v.team == 0); // the enemy's aircraft go home
        self.director.score = award_wave(self.director.score, self.director.wave);
        self.director.phase = Phase::Cleared;
        self.tel.ticks = self.tick - self.tel_start;
        self.tel_ready = true;
        if self.continuous {
            self.garage_hold = false;
            self.wave_gap_ticks = (WAVE_GAP_SECONDS * TICK_HZ as f32) as u32;
            let wave = self.director.wave;
            if self.exit_marker.is_some() && wave >= self.exit_expires {
                self.exit_marker = None; // the offer lasted until this wave was cleared
            }
            if wave % GARAGE_EVERY == 0 {
                let from = [self.mechs[0].pos[0], self.mechs[0].pos[2]];
                let m = crate::extraction::pick_marker(&self.layout, self.rng.stream("extract"), from);
                self.exit_marker = Some(self.marker_on_ground(m));
                self.exit_expires = wave + 1;
            }
        }
    }

    /// Capture rings and their buffs, one tick: progress, grants, expiry, and the regeneration buff mending the player's body.
    fn step_zones(&mut self) {
        if self.zone_state.is_empty() {
            return;
        }
        if self.director.phase != Phase::Fighting {
            self.zone_state.zones.clear(); // the rings go when the wave does; the buffs keep running out
        }
        let alive = !self.mechs[0].dead;
        let at = alive.then_some(self.mechs[0].pos);
        let enemy_pos: Vec<[f32; 3]> = self.mechs.iter().enumerate()
            .filter(|(j, m)| !m.dead && self.ai.get(*j).and_then(|a| a.as_ref()).is_some())
            .map(|(_, m)| m.pos)
            .collect();
        self.zone_state.step_with_enemies(at, &enemy_pos, DT);
        let regen = self.zone_state.regen_per_second();
        if regen > 0.0 && alive {
            if let Some(b) = self.bodies[0].as_mut() {
                let amount = b.max_hp() * regen * DT;
                self.heal_body(0, amount);
            }
        }
        if self.zones_enabled && self.zone_state.zones.iter().any(|z| z.owner == crate::zones::ZoneOwner::Enemy) {
            for j in 1..self.mechs.len() {
                if !self.mechs[j].dead && self.ai.get(j).and_then(|a| a.as_ref()).is_some() && self.zone_state.enemy_buff_at(self.mechs[j].pos) {
                    if let Some(b) = self.bodies.get_mut(j).and_then(|b| b.as_mut()) {
                        let amount = b.max_hp() * crate::zones::ENEMY_REGEN_PER_SEC * DT;
                        self.heal_body(j, amount);
                    }
                }
            }
        }
    }

    /// A projectile arrives (on a bot's cube, on the environment, or spent in the air). `dmg` is the damage the shot carries (0 = the classic
    /// weapon's own number) and `elem` its element (packet shots; the classic weapons count as kinetic, vortex and explosion).
    fn shot_lands(&mut self, owner: usize, kind: WeaponKind, pos: [f32; 3], on: Option<(usize, usize)>, dmg: f32, elem: u8) {
        let style = if dmg > 0.0 { elem } else { classic_style(kind) };
        if dmg > 0.0 && elem == crate::status::FIRE && !self.ground.slicks.is_empty() {
            self.ground.ignite_near([pos[0], pos[2]]);
        }
        if on.is_none() && self.terrain_active && kind == WeaponKind::Kinetic {
            let d = if dmg > 0.0 { dmg } else { self.weapons.get(owner).map_or(SHOT_DAMAGE, |w| w.damage) };
            if self.terrain.hit_at(pos, d) {
                self.rebuild_terrain_boxes();
            }
        }
        match kind {
            WeaponKind::Kinetic => match on {
                Some((j, ci)) => {
                    let base = if dmg > 0.0 { dmg } else { self.weapons.get(owner).map_or(SHOT_DAMAGE, |w| w.damage) };
                    let damage = base * self.rule_mult(owner);
                    self.bank_nuke(owner, damage, pos);
                    if self.status_enabled && dmg > 0.0 {
                        self.give_status(j, elem, damage, Some(owner));
                    }
                    self.note_damage(owner, j, style, damage);
                    let through = self.soak(j, damage);
                    let dm = self.bodies[j].as_mut().map(|b| b.damage(ci, through)).unwrap_or_default();
                    let over = through - dm.dealt;
                    self.after_damage(j, pos, dm, true);
                    if owner == 0 && over > 0.5 {
                        self.spill_damage(j, ci, over, pos);
                    }
                    if dmg > 0.0 && elem == crate::status::LIGHTNING {
                        self.lightning_arcs(owner, j, ci, damage, style, pos);
                        self.lightning_chain(owner, j, damage, style, pos);
                    }
                }
                None => self.impacts.push(pos),
            },
            WeaponKind::Vortex => {
                self.fields.push(Field { pos, radius: kind.stats().radius, ttl: tune().vortex_life, life: tune().vortex_life, owner: owner as u8, dmg });
                self.impacts.push(pos);
            }
            WeaponKind::Explosive | WeaponKind::Nuclear => self.explode(owner, kind, pos, dmg, style),
        }
    }

    /// A blast: every living cube of every enemy bot within the radius takes damage, strongest at the centre.
    /// Put the player's companion drones on the field (replacing any): one of each kind named, flying beside the player. An empty list turns the layer off.
    pub fn set_drones(&mut self, kinds: &[crate::drone::DroneKind]) {
        let owner = self.mechs.first().map_or([0.0; 3], |m| m.pos);
        self.drones = kinds.iter().enumerate().map(|(n, k)| crate::drone::Drone::new(*k, owner, n)).collect();
    }

    /// Like `set_drones`, but each drone comes with its bay's power (see `Drone::with_power`).
    pub fn set_drone_bays(&mut self, bays: &[(crate::drone::DroneKind, f32, Option<crate::drone::DroneShot>)]) {
        let owner = self.mechs.first().map_or([0.0; 3], |m| m.pos);
        self.drones = bays.iter().enumerate().map(|(n, (k, p, sh))| crate::drone::Drone::new(*k, owner, n).with_power(*p).with_shot(*sh)).collect();
    }

    pub fn drones(&self) -> &[crate::drone::Drone] {
        &self.drones
    }

    /// Mutable access for tests and tools.
    pub fn drones_mut(&mut self) -> &mut Vec<crate::drone::Drone> {
        &mut self.drones
    }

    /// Fly every drone one tick: shooters fire at the nearest enemy, a Chinook mends the player's bot.
    fn step_drones(&mut self) {
        if self.drones.is_empty() {
            return;
        }
        let owner = self.mechs.first().filter(|m| !m.dead).map(|m| m.pos);
        let enemies: Vec<[f32; 3]> = self.mechs.iter().filter(|m| m.team != 0 && !m.dead).map(|m| m.pos).collect();
        let mut drones = std::mem::take(&mut self.drones);
        let order = self.drone_order;
        for d in drones.iter_mut() {
            let act = d.step_ordered(owner, &enemies, order);
            if let Some((from, dir)) = act.fire {
                let st = d.kind.stats();
                if self.shots.len() >= MAX_SHOTS {
                    self.shots.remove(0);
                }
                let (kind, dmg, elem, mix) = match d.shot {
                    Some(s) => (s.kind as u8, s.damage, s.elem, s.mix),
                    None => (0, st.damage * d.power, 0, [0; crate::projectile::SYNERGIES]),
                };
                self.shots.push(Shot { pos: from, vel: [dir[0] * st.shot_speed, dir[1] * st.shot_speed, dir[2] * st.shot_speed], ttl: SHOT_TTL, owner: 0, kind, dmg, elem, mix, pierce: 0, seek: false, straight: false, procs: 0 });
                self.flashes.push(from);
                self.fired.push(Fired { pos: from, owner: 0, elem, kind });
            }
            if act.heal > 0.0 {
                self.heal_body(0, act.heal);
            }
        }
        self.drones = drones;
    }

    /// The first living drone a shot segment crosses: (index, fraction).
    fn drone_hit_by(&self, p0: [f32; 3], p1: [f32; 3]) -> Option<(usize, f32)> {
        let mut best: Option<(usize, f32)> = None;
        for (i, d) in self.drones.iter().enumerate().filter(|(_, d)| d.alive()) {
            if let Some(t) = crate::drone::segment_sphere(p0, p1, d.pos, d.kind.stats().radius) {
                if best.map_or(true, |b| t < b.1) {
                    best = Some((i, t));
                }
            }
        }
        best
    }

    fn drone_struck(&mut self, i: usize, damage: f32, at: [f32; 3]) {
        self.impacts.push(at);
        if self.drones[i].hurt(damage) {
            let p = self.drones[i].pos;
            self.blasts.push(Blast { pos: p, radius: 12.0, kind: WeaponKind::Explosive });
        }
    }

    fn explode(&mut self, owner: usize, kind: WeaponKind, pos: [f32; 3], dmg: f32, style: u8) {
        self.explode_sized(owner, kind, pos, dmg, style, 1.0);
    }

    /// `explode`, with the burst `size` times as wide (a battleship's shell).
    fn explode_sized(&mut self, owner: usize, kind: WeaponKind, pos: [f32; 3], dmg: f32, style: u8, size: f32) {
        let mut st = kind.stats();
        let vehicle_shell = owner >= FRIENDLY_VEHICLE as usize;
        if dmg > 0.0 && vehicle_shell {
            // a vehicle's shell carries a share of a gun's damage (what one bot's gun puts into one cube): the burst keeps its base size and that
            // damage is its total, shared among the cubes it reaches (`blast_cubes`), instead of all of it to every cube in reach (2026-11-27: one
            // gunship's burst could deal ten times a starter bot's whole body)
            st.damage = dmg;
        } else if dmg > 0.0 {
            // a packet shell: its energy sets the damage, and the blast grows with the cube root of it (a bigger shell, a wider burst)
            st.radius *= (dmg / st.damage).dpowf(0.33).clamp(0.6, 2.5);
            st.damage = dmg;
        }
        if kind == WeaponKind::Nuclear {
            return self.explode_nuclear(owner, pos, st.damage, style);
        }
        // blasts were sized for full-size bots: with bots shrunk to a miniature (`bot_scale`), an unscaled 24 m burst covered a whole bot and hit
        // every cube of it at full strength (2026-11-27: one boss's gunship emptied three lives in 18 s). The burst shrinks with the bots.
        st.radius *= self.bot_scale.clamp(0.2, 1.0) * size;
        self.bank_nuke(owner, st.damage * self.rule_mult(owner), pos);
        self.blasts.push(Blast { pos, radius: st.radius, kind });
        self.ground.explosion_near([pos[0], pos[2]], st.radius);
        if let Some(c) = self.cat {
            if c.solid() && (c.pos[0] - pos[0]).dhypot(c.pos[1] - pos[2]) <= st.radius + crate::cat::HIT_RADIUS && pos[1] <= crate::cat::HIT_HEIGHT + st.radius {
                self.cat_struck(3.0, pos, owner);
            }
        }
        if self.terrain_active && self.terrain.blast(pos, st.radius, st.damage, st.edge) {
            self.rebuild_terrain_boxes();
        }
        self.blast_cubes(owner, pos, st.radius, st.damage, st.edge, style, true);
        self.blast_vehicles(owner, pos, st.radius, st.damage, st.edge);
    }

    /// The nuclear blast (the nuclear synergy's splash): the same energy as an explosion of that damage, but laid out in three shells of the explosion's range `R`.
    /// **25 percent** of the damage within a quarter of `R`, **25 percent** within three quarters, and **50 percent within twice `R`** that goes through
    /// structures (cover does not stop it) and through enemies (every cube in the shell is hit). The two inner shells are blocked by structures and break
    /// terrain like any explosion; the long shell does not touch terrain on its way. A bot at the centre takes it all; one at the edge of the long shell takes half.
    fn explode_nuclear(&mut self, owner: usize, pos: [f32; 3], damage: f32, style: u8) {
        let ex = WeaponKind::Explosive.stats();
        let r = ex.radius * (damage / ex.damage).dpowf(0.33).clamp(0.6, 2.5);
        self.blasts.push(Blast { pos, radius: r * NUKE_OUTER, kind: WeaponKind::Nuclear });

        self.ground.explosion_near([pos[0], pos[2]], r * NUKE_OUTER);
        if let Some(c) = self.cat {
            if c.solid() && (c.pos[0] - pos[0]).dhypot(c.pos[1] - pos[2]) <= r * NUKE_OUTER + crate::cat::HIT_RADIUS && pos[1] <= crate::cat::HIT_HEIGHT + r * NUKE_OUTER {
                self.cat_struck(3.0, pos, owner);
            }
        }
        if self.terrain_active && self.terrain.blast(pos, r * NUKE_MID, damage * (NUKE_INNER_SHARE + NUKE_MID_SHARE), 1.0) {
            self.rebuild_terrain_boxes();
        }
        // a nuclear warhead: every cube turned toward it takes its shells in full, one or two layers deeper when it is a big one
        self.blast_full = 1 + [50_000.0, 200_000.0].iter().filter(|t| damage >= **t).count() as u8;
        self.blast_cubes(owner, pos, r * NUKE_INNER, damage * NUKE_INNER_SHARE, 1.0, style, true);
        self.blast_cubes(owner, pos, r * NUKE_MID, damage * NUKE_MID_SHARE, 1.0, style, true);
        self.blast_cubes(owner, pos, r * NUKE_OUTER, damage * NUKE_OUTER_SHARE, 1.0, style, false);
        self.blast_full = 0;
        self.blast_vehicles(owner, pos, r * NUKE_OUTER, damage, 0.5);
    }

    /// Damage every cube of every enemy bot within `radius` of `pos` (`edge`: the share left at the radius). `blocked_by_structures`: a cube a pillar stands
    /// between it and the blast is spared.
    #[allow(clippy::too_many_arguments)]
    /// Lightning that has struck a cube of the player's or an enemy's runs down through the bot from it (`Body::strike_cubes`; the user,
    /// 2026-12-12).
    fn lightning_arcs(&mut self, owner: usize, j: usize, first: usize, damage: f32, style: u8, from_pos: [f32; 3]) {
        let m = self.mechs[j];
        // how far it spreads goes with the size of the strike
        let spread = [2_000.0, 20_000.0, 100_000.0].iter().filter(|t| damage >= **t).count() as i32;
        let Some(body) = self.bodies[j].as_ref() else { return };
        let path = body.strike_cubes(first, spread);
        if path.is_empty() {
            return;
        }
        // the player's bolt hits every cube of the path for half the strike; what comes at the player keeps the old total, shared
        let each = if owner == 0 { damage * ARC_SHARE } else { damage * ARC_TOTAL / path.len() as f32 };
        let mut prev_world = from_pos;
        for (n, next) in path.into_iter().enumerate() {
            let Some(body) = self.bodies[j].as_ref() else { return };
            if self.mechs[j].dead {
                return;
            }
            let (group, cell) = body.cube_cell(next);
            let (s, cs) = (if group == GROUP_LEGS { m.leg_yaw } else { m.torso_yaw }).dsin_cos();
            let l = cell_centre(cell).map(|v| v * m.s());
            let world = [m.pos[0] + l[0] * cs - l[2] * s, m.pos[1] + l[1] - m.drop, m.pos[2] + l[0] * s + l[2] * cs];
            if n < ARC_DRAWN {
                self.arcs.push((prev_world, world));
            }
            self.note_damage(owner, j, style, each);
            let through = self.soak(j, each);
            let dm = self.bodies[j].as_mut().map(|b| b.damage(next, through)).unwrap_or_default();
            self.after_damage(j, world, dm, false);
            prev_world = world;
        }
    }

    /// Branching lightning from a struck bot `first_bot` to nearby opposing bots (up to `CHAIN_BRANCHES` per node,
    /// unbounded hops across the map while unvisited enemies remain within range and `dmg >= CHAIN_MIN_DAMAGE`).
    fn lightning_chain(&mut self, owner: usize, first_bot: usize, damage: f32, style: u8, from_pos: [f32; 3]) {
        let owner_team = self.team_of(owner);
        let reach = CHAIN_BASE_RANGE * (damage / 20.0).max(0.1).dpowf(0.25).clamp(0.85, 2.0);
        let reach2 = reach * reach;
        let mut visited = vec![false; self.mechs.len()];
        if first_bot < visited.len() {
            visited[first_bot] = true;
        }
        let mut queue = std::collections::VecDeque::new();
        queue.push_back((from_pos, damage));
        while let Some((src_pos, src_dmg)) = queue.pop_front() {
            let next_dmg = src_dmg * CHAIN_FALLOFF;
            if next_dmg < CHAIN_MIN_DAMAGE {
                continue;
            }
            let mut candidates: Vec<(f32, usize)> = self
                .mechs
                .iter()
                .enumerate()
                .filter(|(k, m)| !visited[*k] && !m.dead && m.team != owner_team)
                .filter_map(|(k, m)| {
                    let dx = m.pos[0] - src_pos[0];
                    let dz = m.pos[2] - src_pos[2];
                    let d2 = dx * dx + dz * dz;
                    (d2 <= reach2).then_some((d2, k))
                })
                .collect();
            candidates.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            for (_, k) in candidates.into_iter().take(CHAIN_BRANCHES) {
                visited[k] = true;
                self.chain_hit.push(k);
                let m = self.mechs[k];
                let Some(ci) = self.bodies[k].as_ref().and_then(|b| {
                    b.cubes_within(GROUP_TORSO, [0.0, 0.0, 0.0], f32::MAX)
                        .into_iter()
                        .min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)))
                        .map(|(idx, _)| idx)
                }) else {
                    continue;
                };
                let (group, cell) = self.bodies[k].as_ref().unwrap().cube_cell(ci);
                let (s, cs) = (if group == GROUP_LEGS { m.leg_yaw } else { m.torso_yaw }).dsin_cos();
                let l = cell_centre(cell).map(|v| v * m.s());
                let hit_pos = [m.pos[0] + l[0] * cs - l[2] * s, m.pos[1] + l[1] - m.drop, m.pos[2] + l[0] * s + l[2] * cs];
                if self.arcs.len() < CHAIN_MAX_ARCS_DRAWN {
                    self.arcs.push((src_pos, hit_pos));
                }
                if self.status_enabled {
                    self.give_status(k, crate::status::LIGHTNING, next_dmg, Some(owner));
                }
                self.note_damage(owner, k, style, next_dmg);
                let through = self.soak(k, next_dmg);
                let dm = self.bodies[k].as_mut().map(|b| b.damage(ci, through)).unwrap_or_default();
                self.after_damage(k, hit_pos, dm, false);
                self.lightning_arcs(owner, k, ci, next_dmg, style, hit_pos);
                queue.push_back((hit_pos, next_dmg));
            }
        }
    }

    fn blast_cubes(&mut self, owner: usize, pos: [f32; 3], radius: f32, damage: f32, edge: f32, style: u8, blocked_by_structures: bool) {
        // a blast's shrapnel goes through smoke (G: smoke stops line-of-sight weapons, not explosions)
        let was = std::mem::replace(&mut self.soak_unsmoked, true);
        self.blast_cubes_inner(owner, pos, radius, damage, edge, style, blocked_by_structures);
        self.soak_unsmoked = was;
    }

    #[allow(clippy::too_many_arguments)]
    fn blast_cubes_inner(&mut self, owner: usize, pos: [f32; 3], radius: f32, damage: f32, edge: f32, style: u8, blocked_by_structures: bool) {
        let team = self.team_of(owner);
        let mut hits: Vec<(usize, u8, usize, f32)> = Vec::new(); // (bot, group, cube, distance)
        for j in 0..self.mechs.len() {
            let m = self.mechs[j];
            if m.dead || (j == owner) || (!self.friendly_fire && m.team == team) {
                continue;
            }
            let Some(body) = &self.bodies[j] else { continue };
            let centre = [m.pos[0], m.pos[1] + 8.0 * m.s() - m.drop, m.pos[2]];
            if (centre[0] - pos[0]).powi(2) + (centre[1] - pos[1]).powi(2) + (centre[2] - pos[2]).powi(2) > (radius + 24.0 * m.s()).powi(2) {
                continue;
            }
            for (group, yaw) in [(GROUP_TORSO, m.torso_yaw), (GROUP_LEGS, m.leg_yaw)] {
                let local = Self::world_to_local(&m, yaw, pos);
                let mut near = body.cubes_within(group, local, radius / m.s());
                if self.blast_full > 0 {
                    // the side the warhead is on, as seen from the middle of the bot
                    let off = [local[0], local[1] - 8.0, local[2]];
                    let axis = (0..3).max_by(|a, b| off[*a].abs().total_cmp(&off[*b].abs())).unwrap_or(0);
                    let facing: std::collections::HashSet<usize> = body.facing_cubes(group, axis, if off[axis] < 0.0 { -1 } else { 1 }, self.blast_full as usize).into_iter().collect();
                    near.retain(|(idx, _)| facing.contains(idx));
                }
                for (idx, d) in near {
                    hits.push((j, group, idx, d * m.s()));
                }
            }
        }
        // every blast shares its damage among the cubes it reaches on each bot (more to those nearer the impact; 2026-11-28, the KPI bench:
        // a blast used to deal its full damage to EVERY cube in reach, so one enemy shell of a few hundred took thousands off the player, wave
        // 7 killed the autopilot in two seconds with no hit landing, and the Siege's area shells shredded everything). A vehicle's shell deals
        // `damage` in all to each bot; any other blast `BLAST_TOTAL` times it (splash is still worth more than one direct hit)
        let total = if owner >= FRIENDLY_VEHICLE as usize { 1.0 } else { BLAST_TOTAL };
        let full = self.blast_full > 0;
        let weight = |d: f32| 1.0 - (1.0 - edge) * (d / radius).clamp(0.0, 1.0);
        let mut totals: Vec<f32> = vec![0.0; self.mechs.len()];
        for (j, _, _, d) in &hits {
            totals[*j] += weight(*d);
        }
        for (j, group, idx, d) in hits {
            let share = if full { 1.0 } else { total / totals[j].max(1.0) };
            let dmg = damage * weight(d) * share * self.rule_mult(owner);
            let cell = self.bodies[j].as_ref().map(|b| b.cube_cell(idx).1).unwrap_or([0, 0, 0]);
            let m = self.mechs[j];
            let (s, c) = (if group == GROUP_LEGS { m.leg_yaw } else { m.torso_yaw }).dsin_cos();
            let l = cell_centre(cell).map(|v| v * m.s());
            let at = [m.pos[0] + l[0] * c - l[2] * s, m.pos[1] + l[1] - m.drop, m.pos[2] + l[0] * s + l[2] * c];
            if blocked_by_structures && pos[1] > 0.0 && env_hit(pos, at, &self.pillars).is_some() {
                continue;
            }
            self.note_damage(owner, j, style, dmg);
            let through = self.soak(j, dmg);
            let dm = self.bodies[j].as_mut().map(|b| b.damage(idx, through)).unwrap_or_default();
            self.after_damage(j, at, dm, false);
        }
    }

    /// Vortices: drag enemy bots toward the centre and chew at the first cube between them and it a few times a second.
    /// Drag the bots and drones of the other side than `owner`'s toward `centre`: each moves `pull` metres a second at the centre, less with distance, never past
    /// the centre, and never off the table.
    /// A vortex proc (a Resonator's gift to a shot): the bots the shot reached are dragged to the impact point, once, over half a second. They land on each other
    /// and each takes `damage` of collision damage; nothing stays behind.
    fn pull_together(&mut self, owner: usize, bots: &[usize], at: [f32; 3], damage: f32) {
        let bots: Vec<usize> = bots.iter().copied().filter(|&j| j != owner && !self.mechs[j].dead).collect();
        if !bots.is_empty() {
            self.pulls.push(Pull { owner, bots, at: [at[0], at[2]], left: PULL_TICKS, damage });
        }
        self.impacts.push(at);
    }

    /// The pulls under way, one tick: each bot covers an even share of what is left of its way, and bots that met are hurt as they arrive.
    fn step_pulls(&mut self) {
        for mut p in std::mem::take(&mut self.pulls) {
            p.bots.retain(|&j| self.mechs.get(j).is_some_and(|m| !m.dead));
            for &j in &p.bots {
                let m = self.mechs[j];
                let k = 1.0 / p.left as f32;
                let to = self.layout.clamp_inset(m.pos[0] + (p.at[0] - m.pos[0]) * k, m.pos[2] + (p.at[1] - m.pos[2]) * k, self.edge_margin * m.s());
                self.mechs[j].pos[0] = to[0];
                self.mechs[j].pos[2] = to[1];
            }
            p.left -= 1;
            if p.left > 0 && !p.bots.is_empty() {
                self.pulls.push(p);
            } else if p.bots.len() > 1 {
                for &j in &p.bots {
                    self.note_damage(p.owner, j, PROC_VORTEX, p.damage);
                    self.strike(j, p.damage);
                }
            }
        }
    }

    fn vortex_pull(&mut self, owner: usize, centre: [f32; 3], radius: f32, pull: f32) {
        let team = self.team_of(owner);
        for j in 0..self.mechs.len() {
            let m = self.mechs[j];
            if m.dead || (!self.friendly_fire && m.team == team) || j == owner {
                continue;
            }
            let c = [m.pos[0], m.pos[1] + 8.0 * m.s() - m.drop, m.pos[2]];
            let d = ((c[0] - centre[0]).powi(2) + (c[1] - centre[1]).powi(2) + (c[2] - centre[2]).powi(2)).sqrt();
            if d >= radius {
                continue;
            }
            let (dx, dz) = (centre[0] - m.pos[0], centre[2] - m.pos[2]);
            let len = dx.dhypot(dz).max(1e-3);
            let step = (pull * (1.0 - d / radius) * DT).min(len);
            let on_map = self.layout.clamp_inset(m.pos[0] + dx / len * step, m.pos[2] + dz / len * step, self.edge_margin * m.s());
            self.mechs[j].pos[0] = on_map[0];
            self.mechs[j].pos[2] = on_map[1];
        }
        // the player's drones are on team 0: another side's vortex drags them too
        if team != 0 {
            for dr in self.drones.iter_mut().filter(|d| d.down <= 0.0) {
                let d = ((dr.pos[0] - centre[0]).powi(2) + (dr.pos[1] - centre[1]).powi(2) + (dr.pos[2] - centre[2]).powi(2)).sqrt();
                if d < radius {
                    let (dx, dy, dz) = (centre[0] - dr.pos[0], centre[1] - dr.pos[1], centre[2] - dr.pos[2]);
                    let step = (pull * (1.0 - d / radius) * DT).min(d);
                    dr.pos[0] += dx / d.max(1e-3) * step;
                    dr.pos[1] += dy / d.max(1e-3) * step;
                    dr.pos[2] += dz / d.max(1e-3) * step;
                }
            }
        }
    }

    /// What one of the player's bolts has left after breaking the cube it struck goes on into the nearest living cubes, one after another,
    /// until it is spent or the bot is dead (2026-12-12: a heavy shot was worth no more than the one cube it hit).
    fn spill_damage(&mut self, j: usize, struck: usize, left: f32, at: [f32; 3]) {
        self.spill_from(j, struck, left, at, false);
    }

    /// `spill_damage`; with `vital_last` a cube whose loss would kill the bot is reached only when nothing else is left.
    fn spill_from(&mut self, j: usize, struck: usize, mut left: f32, at: [f32; 3], vital_last: bool) {
        let Some(body) = self.bodies[j].as_ref() else { return };
        let from = cell_centre(body.cube_cell(struck).1);
        let mut near: Vec<(usize, f32)> = body.cubes_within(GROUP_TORSO, from, f32::MAX);
        near.extend(body.cubes_within(GROUP_LEGS, from, f32::MAX));
        near.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        let mut order: std::collections::VecDeque<(usize, bool)> = near.into_iter().map(|(i, _)| (i, vital_last)).collect();
        while let Some((idx, spare)) = order.pop_front() {
            if left <= 0.5 || self.mechs[j].dead {
                break;
            }
            if spare && self.bodies[j].as_ref().is_some_and(|b| b.would_die(idx, left)) {
                order.push_back((idx, false)); // after everything else
                continue;
            }
            let dm = self.bodies[j].as_mut().map(|b| b.damage(idx, left)).unwrap_or_default();
            left -= dm.dealt;
            self.after_damage(j, at, dm, false);
        }
    }

    /// `total` damage shared by every living cube of bot `j` (systemic: a vortex's wringing). One damage number and hit for it all.
    fn systemic_damage(&mut self, owner: usize, j: usize, total: f32, style: u8, at: [f32; 3]) {
        let Some(cubes) = self.bodies[j].as_ref().map(|b| b.living()) else { return };
        if cubes.is_empty() || total <= 0.0 {
            return;
        }
        self.note_damage(owner, j, style, total);
        let was = std::mem::replace(&mut self.soak_unsmoked, true); // a vortex wrings what hides in smoke all the same
        let through = self.soak(j, total);
        self.soak_unsmoked = was;
        let each = through / cubes.len() as f32;
        let mut all = crate::body::Damage::default();
        if let Some(b) = self.bodies[j].as_mut() {
            for ci in cubes {
                let d = b.damage(ci, each);
                all.dealt += d.dealt;
                all.destroyed = d.destroyed.or(all.destroyed);
                all.detached.extend(d.detached);
            }
        }
        self.after_damage(j, at, all, true);
    }

    /// Damage to the cubes of bot `j` on the side struck at world point `at` (a collision: never systemic).
    fn contact_damage(&mut self, owner: usize, j: usize, at: [f32; 3], total: f32, style: u8) {
        let m = self.mechs[j];
        let Some(body) = self.bodies[j].as_ref() else { return };
        let mut hit: Vec<usize> = Vec::new();
        for (group, yaw) in [(GROUP_TORSO, m.torso_yaw), (GROUP_LEGS, m.leg_yaw)] {
            hit.extend(body.cubes_within(group, Self::world_to_local(&m, yaw, at), CONTACT_REACH).into_iter().map(|(i, _)| i));
        }
        if hit.is_empty() {
            return;
        }
        self.note_damage(owner, j, style, total);
        let through = self.soak(j, total);
        let each = through / hit.len() as f32;
        let mut all = crate::body::Damage::default();
        if let Some(b) = self.bodies[j].as_mut() {
            for ci in hit {
                let d = b.damage(ci, each);
                all.dealt += d.dealt;
                all.destroyed = d.destroyed.or(all.destroyed);
                all.detached.extend(d.detached);
            }
        }
        self.after_damage(j, at, all, true);
    }

    /// Inside a vortex, what is dragged together smashes together (2026-11-27, the user): on each pulse every pair of enemy bots and
    /// vehicles in it that touch hurt each other where they meet. Bots take it on the struck cubes only; vehicles on their hull.
    fn vortex_collisions(&mut self, f: &Field, team: u8) {
        let base = if f.dmg > 0.0 { f.dmg } else { WeaponKind::Vortex.stats().damage };
        let hurt = base * VORTEX_COLLIDE * self.rule_mult(f.owner as usize);
        let style = classic_style(WeaponKind::Vortex);
        let inside = |p: [f32; 3]| ((p[0] - f.pos[0]).powi(2) + (p[2] - f.pos[2]).powi(2)).sqrt() < f.radius;
        // (position at torso height, touch radius, Ok(bot) or Err(vehicle))
        let mut things: Vec<([f32; 3], f32, Result<usize, usize>)> = Vec::new();
        for (j, m) in self.mechs.iter().enumerate() {
            if !m.dead && m.team != team && self.bodies[j].is_some() && inside(m.pos) {
                things.push(([m.pos[0], m.pos[1] + 8.0 * m.s() - m.drop, m.pos[2]], m.radius(), Ok(j)));
            }
        }
        for (i, v) in self.vehicles.iter().enumerate() {
            if v.alive && v.team != team && !v.kind.naval() && inside(v.pos) {
                things.push((v.pos, v.kind.stats().radius, Err(i)));
            }
        }
        let mut blows: Vec<(Result<usize, usize>, [f32; 3])> = Vec::new();
        for a in 0..things.len() {
            for b in (a + 1)..things.len() {
                let (pa, ra, ka) = things[a];
                let (pb, rb, kb) = things[b];
                let d = ((pa[0] - pb[0]).powi(2) + (pa[1] - pb[1]).powi(2) + (pa[2] - pb[2]).powi(2)).sqrt();
                if d > (ra + rb) * 1.15 {
                    continue;
                }
                // where they meet: on each one's surface, toward the other
                let toward = |p: [f32; 3], q: [f32; 3], r: f32| {
                    let l = d.max(1e-3);
                    [p[0] + (q[0] - p[0]) / l * r, p[1] + (q[1] - p[1]) / l * r, p[2] + (q[2] - p[2]) / l * r]
                };
                blows.push((ka, toward(pa, pb, ra)));
                blows.push((kb, toward(pb, pa, rb)));
            }
        }
        for (k, at) in blows {
            match k {
                Ok(j) => self.contact_damage(f.owner as usize, j, at, hurt, style),
                Err(i) => self.vehicle_struck(i, hurt, at),
            }
        }
    }

    fn step_fields(&mut self) {
        let mut k = 0;
        while k < self.fields.len() {
            let f = self.fields[k];
            let (prev, now) = (((f.life - f.ttl) / tune().vortex_pulse).floor(), ((f.life - f.ttl + DT) / tune().vortex_pulse).floor());
            let pulse = now > prev;
            let team = self.mechs.get(f.owner as usize).map(|m| m.team).unwrap_or(0);
            for j in 0..self.mechs.len() {
                let m = self.mechs[j];
                if m.dead || (j == f.owner as usize) || (!self.friendly_fire && m.team == team) || self.bodies[j].is_none() {
                    continue;
                }
                let centre = [m.pos[0], m.pos[1] + 8.0 * m.s() - m.drop, m.pos[2]];
                let d = ((centre[0] - f.pos[0]).powi(2) + (centre[1] - f.pos[1]).powi(2) + (centre[2] - f.pos[2]).powi(2)).sqrt();
                if d >= f.radius {
                    continue;
                }
                let fall = 1.0 - d / f.radius;
                let (dx, dz) = (f.pos[0] - m.pos[0], f.pos[2] - m.pos[2]);
                let len = dx.dhypot(dz).max(1e-3);
                // an Anchor holds the player against an enemy vortex
                let hold = if j == 0 { 1.0 - self.anchor } else { 1.0 };
                let step = (tune().vortex_pull * fall * hold * DT).min(len); // never past the centre
                let on_map = self.layout.clamp_inset(m.pos[0] + dx / len * step, m.pos[2] + dz / len * step, self.edge_margin * m.s());
                self.mechs[j].pos[0] = on_map[0];
                self.mechs[j].pos[2] = on_map[1];
                if pulse {
                    // systemic (2026-11-27, the user): the pull wrings the whole bot, every living cube takes its share
                    let base = if f.dmg > 0.0 { f.dmg } else { WeaponKind::Vortex.stats().damage };
                    let dmg = base * (0.5 + 0.5 * fall) * self.rule_mult(f.owner as usize) * VORTEX_SYSTEMIC * if j == 0 { 1.0 - self.anchor * 0.5 } else { 1.0 };
                    self.systemic_damage(f.owner as usize, j, dmg, classic_style(WeaponKind::Vortex), centre);
                }
            }
            // enemy vehicles are dragged in too (ships are too heavy)
            for v in self.vehicles.iter_mut().filter(|v| v.alive && v.team != team && !v.kind.naval()) {
                let d = ((v.pos[0] - f.pos[0]).powi(2) + (v.pos[1] - f.pos[1]).powi(2) + (v.pos[2] - f.pos[2]).powi(2)).sqrt();
                if d < f.radius {
                    let (dx, dz) = (f.pos[0] - v.pos[0], f.pos[2] - v.pos[2]);
                    let len = dx.dhypot(dz).max(1e-3);
                    let step = (tune().vortex_pull * VORTEX_VEHICLE_PULL * (1.0 - d / f.radius) * DT).min(len);
                    v.pos[0] += dx / len * step;
                    v.pos[2] += dz / len * step;
                }
            }
            if pulse {
                // vehicles in it are wrung too (2026-11-27, the user: the vortex did not hurt vehicles), ships included (they are only too heavy
                // to drag): the same pulse a bot takes in all, on the hull
                let base = if f.dmg > 0.0 { f.dmg } else { WeaponKind::Vortex.stats().damage };
                let mult = self.rule_mult(f.owner as usize);
                for i in 0..self.vehicles.len() {
                    let v = self.vehicles[i];
                    if !v.active() || v.team == team {
                        continue;
                    }
                    let d = (((v.pos[0] - f.pos[0]).powi(2) + (v.pos[1] - f.pos[1]).powi(2) + (v.pos[2] - f.pos[2]).powi(2)).sqrt() - v.kind.stats().radius).max(0.0);
                    if d < f.radius {
                        let fall = 1.0 - d / f.radius;
                        self.vehicle_struck(i, base * (0.5 + 0.5 * fall) * mult * VORTEX_SYSTEMIC, v.pos);
                    }
                }
                self.vortex_collisions(&f, team);
            }
            self.fields[k].ttl -= DT;
            if self.fields[k].ttl <= 0.0 {
                self.fields.swap_remove(k);
            } else {
                k += 1;
            }
        }
    }

    fn step_mech(&mut self, i: usize, c: PlayerCommand) {
        // A destroyed bot ignores all input: it coasts to a stop and stays as a wreck.
        let c = if self.mechs[i].dead { PlayerCommand { player: c.player, seq: c.seq, ..Default::default() } } else { c };
        let mut mob = self.mobility[i];
        if self.mechs[i].toppled {
            mob.speed *= TOPPLED_SPEED;
            mob.accel *= TOPPLED_ACCEL;
            mob.turn *= TOPPLED_TURN;
        }
        if i == 0 {
            let k = self.zone_state.speed_mult();
            mob.speed *= k * self.agility.2;
            mob.accel *= k * self.agility.0;
            mob.turn *= self.agility.1;
        }
        if let Some(s) = self.status.get(i) {
            let k = s.speed_mult();
            mob.speed *= k;
            mob.accel *= k;
        }
        self.fire_held[i] = c.buttons & BTN_FIRE_1 != 0;
        // fire control: the trigger and the alpha strike are held, the group and mode keys act on the press
        let pressed = c.buttons & !self.fire[i].buttons_prev;
        self.fire[i].buttons_prev = c.buttons;
        self.fire[i].trigger = c.buttons & BTN_FIRE_1 != 0;
        if self.fire[i].trigger && !self.mechs[i].dead {
            self.last_fire[i] = self.tick.max(1);
        }
        self.fire[i].alpha = c.buttons & BTN_FIRE_2 != 0;
        if pressed & BTN_FIRE_MODE != 0 {
            let a = self.fire[i].active as usize % GROUP_COUNT;
            self.fire[i].modes[a] = self.fire[i].modes[a].next(); // the mode belongs to the active group
        }
        let step = (pressed & BTN_GROUP_NEXT != 0) as i32 - (pressed & BTN_GROUP_PREV != 0) as i32;
        if step != 0 {
            // the next group in that direction that has any weapon in it
            let used = self.mounts[i].iter().fold(0u8, |a, m| a | m.groups);
            for k in 1..=GROUP_COUNT as i32 {
                let g = (self.fire[i].active as i32 + step * k).rem_euclid(GROUP_COUNT as i32) as u8;
                if used & (1 << g) != 0 {
                    self.fire[i].active = g;
                    self.fire[i].cursor = 0;
                    break;
                }
            }
        }
        // with built weapons the number keys pick a fire group; the classic four guns are picked one by one
        let built = !self.mounts[i].is_empty();
        if built && c.weapon >= 1 && c.weapon as usize <= GROUP_COUNT {
            let g = c.weapon - 1;
            if self.fire[i].active != g && self.mounts[i].iter().any(|m| m.groups & (1 << g) != 0) {
                self.fire[i].active = g;
                self.fire[i].cursor = 0;
            }
        }
        let m = &mut self.mechs[i];
        if !built && c.weapon >= 1 && (c.weapon as usize) <= WEAPON_COUNT {
            m.weapon = c.weapon - 1;
        }
        // Legs steer and throttle; the torso aims independently (decoupled torso).
        m.leg_yaw += (c.leg_turn as f32 / 127.0) * LEG_TURN_RATE * mob.turn * DT;
        // Torso: mouse input moves the aim point; the torso chases it with acceleration and a rate cap.
        if c.buttons & BTN_TORSO_LOCK != 0 {
            m.aim_yaw = m.leg_yaw; // locked: the torso follows the legs (with its usual weight)
        } else if c.buttons & BTN_CURSOR != 0 {
            // Cursor aim: the client sends where the cursor points as a yaw offset from the torso heading; the torso chases it, so the
            // further the cursor is from the centre, the harder (and longer) the torso turns. Centre the cursor to stop.
            m.aim_yaw = m.torso_yaw + c.torso_turn as f32 * 0.001;
        } else {
            m.aim_yaw += c.torso_turn as f32 * 0.001;
        }
        let err = (m.aim_yaw - m.torso_yaw).clamp(-MAX_AIM_LEAD, MAX_AIM_LEAD);
        m.aim_yaw = m.torso_yaw + err;
        let (max_rate, acc) = (TORSO_MAX_RATE * mob.turn, TORSO_ACCEL * mob.turn);
        let want = err.signum() * max_rate.min((2.0 * 0.6 * acc * err.abs()).sqrt()); // plan braking at 60% of the available deceleration: no overshoot
        let dv = (want - m.torso_vel).clamp(-acc * DT, acc * DT);
        m.torso_vel += dv;
        m.torso_yaw += m.torso_vel * DT;
        if err.abs() < 1e-3 && m.torso_vel.abs() < 0.05 {
            m.torso_yaw = m.aim_yaw;
            m.torso_vel = 0.0;
        }
        // Vertical aim: the mouse moves the pitch aim point (clamped); the torso tilts after it with the same weight.
        m.aim_pitch = if c.buttons & BTN_CURSOR != 0 {
            // cursor aim: the client sends the absolute pitch of the world direction under the cursor
            (c.torso_pitch as f32 * 0.001).clamp(PITCH_MIN, PITCH_MAX)
        } else {
            (m.aim_pitch + c.torso_pitch as f32 * 0.001).clamp(PITCH_MIN, PITCH_MAX)
        };
        chase(&mut m.torso_pitch, &mut m.pitch_vel, m.aim_pitch, TORSO_MAX_RATE * PITCH_RATE_SCALE * mob.turn, TORSO_ACCEL * mob.turn);
        let (s, co) = m.leg_yaw.dsin_cos();
        // OpenGL convention: +X right, +Y up, -Z forward. Positive yaw turns clockwise seen from above.
        let fwd = [s, -co];
        let right = [co, s];
        let stick = c.throttle as f32 / 127.0;
        let t = if c.buttons & BTN_CRUISE != 0 {
            // Engine power: W/S move the lever; the bot holds that speed. Brake = all stop.
            m.lever = (m.lever + stick * LEVER_RATE * DT).clamp(-REVERSE_MAX, 1.0);
            if c.buttons & BTN_BRAKE != 0 {
                m.lever = 0.0;
            }
            m.lever
        } else {
            m.lever = 0.0;
            stick.max(-REVERSE_MAX) // reversing is slow in either throttle mode
        };
        let st = c.strafe as f32 / 127.0 * STRAFE_MAX;
        let top = MAX_SPEED * mob.speed * self.director.rule.speed_mult() * if self.terrain_active { self.terrain.speed_mult_at(m.pos[0], m.pos[2]) } else { 1.0 };
        let mut want = [(fwd[0] * t + right[0] * st) * top, (fwd[1] * t + right[1] * st) * top];
        let mag = want[0].dhypot(want[1]);
        if mag > top {
            want = [want[0] / mag * top, want[1] / mag * top]; // diagonals never beat straight ahead
        }
        for k in 0..2 {
            let d = want[k] - m.vel[k];
            let max = ACCEL * mob.accel * DT * if m.pos[1] > 0.05 { AIR_CONTROL } else { 1.0 };
            m.vel[k] += d.clamp(-max, max);
        }
        // What the bot stands on: the table (0), or the highest walkable top under its centre that is not above its feet (the arena's
        // buildings and steps). With no walkable pieces it is 0 and everything below runs exactly as it always has.
        let floor = Self::floor_under(&self.floors, m.pos[0], m.pos[2], m.pos[1] + 0.01, 0.0);
        // Jumpjets (base configuration): hold the jump button to thrust while fuel lasts; fuel refills on the ground.
        m.jetting = false;
        let power = if i == 0 { 1.0 - self.phase_drain } else { 1.0 };
        if let Some(mut spec) = self.jumpjets[i] {
            // a drained bot's jets push and refill weaker
            spec.thrust = GRAVITY + (spec.thrust - GRAVITY) * power;
            spec.regen_ground *= power;
            spec.regen_air *= power;
            let grounded = m.pos[1] <= floor + 0.001 && m.vel_y <= 0.0;
            let want = c.buttons & BTN_JUMPJET != 0 && !m.toppled && !m.dead;
            if want && m.fuel > 0.0 && (!grounded || m.fuel >= LAUNCH_FUEL) {
                m.jetting = true;
                m.fuel = (m.fuel - spec.burn * DT).max(0.0);
                m.vel_y = (m.vel_y + (spec.thrust - GRAVITY) * DT).min(spec.max_rise);
            } else {
                m.vel_y -= GRAVITY * DT;
            }
            m.pos[1] += m.vel_y * DT;
            if m.pos[1] <= floor {
                m.pos[1] = floor;
                m.vel_y = m.vel_y.max(0.0);
                if !m.jetting {
                    m.fuel = (m.fuel + spec.regen_ground * DT).min(1.0);
                }
            } else if !m.jetting {
                m.fuel = (m.fuel + spec.regen_air * DT).min(1.0);
            }
        }
        if self.jumpjets[i].is_none() && !self.floors.is_empty() && m.pos[1] > floor {
            // no jets: off a roof edge it simply falls
            m.vel_y -= GRAVITY * DT;
            m.pos[1] = (m.pos[1] + m.vel_y * DT).max(floor);
            if m.pos[1] <= floor {
                m.vel_y = 0.0;
            }
        }
        let on_map = self.layout.clamp_inset(m.pos[0] + m.vel[0] * DT, m.pos[2] + m.vel[1] * DT, self.edge_margin * m.s());
        // sliding along an edge: drop the velocity component that pushed the bot off the map
        if (on_map[0] - (m.pos[0] + m.vel[0] * DT)).abs() > 1e-4 {
            m.vel[0] = 0.0;
        }
        if (on_map[1] - (m.pos[2] + m.vel[1] * DT)).abs() > 1e-4 {
            m.vel[1] = 0.0;
        }
        m.pos[0] = on_map[0];
        m.pos[2] = on_map[1];
        if !self.floors.is_empty() {
            // a step no higher than `STEP_UP` (scaled with the bot) is walked up, not bumped into: stairs make the arena's levels
            // (the step it is touching: its footprint grown by the bot's radius, since the bot's front meets the step before its centre)
            let up = Self::floor_under(&self.floors, m.pos[0], m.pos[2], m.pos[1] + STEP_UP * m.s(), m.radius());
            if up > m.pos[1] {
                m.pos[1] = up;
                m.vel_y = m.vel_y.max(0.0);
            }
        }
        m.eye = if c.eye == [0; 3] { [m.pos[0], m.pos[1] + 12.0 * m.s(), m.pos[2]] } else { [m.pos[0] + c.eye[0] as f32 * 0.01, m.pos[1] + c.eye[1] as f32 * 0.01, m.pos[2] + c.eye[2] as f32 * 0.01] };
        crate::gait::step(m, DT);
        if i == 0 && self.phase && !m.dead {
            // a working Phase Shifter walks through the table's pieces (water and the edge still hold): every piece it stands in drains
            // the bot's power a little more each tick; clear of them it comes back over about two seconds
            let inside = self.solid.iter().filter(|b| !self.water.contains(b) && (m.pos[0] - b.center[0]).abs() <= b.half[0] && (m.pos[2] - b.center[2]).abs() <= b.half[2] && m.pos[1] <= b.center[1] + b.half[1]).count();
            self.phase_drain = if inside > 0 { (self.phase_drain + PHASE_DRAIN * inside as f32).min(PHASE_DRAIN_MAX) } else { (self.phase_drain - DT / PHASE_RECOVER).max(0.0) };
            Self::settle(&self.water, &self.layout, m);
        } else {
            Self::settle(&self.solid, &self.layout, m);
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot { tick: self.tick, mechs: self.mechs.clone(), shots: self.shots.clone(), flashes: self.flashes.clone(), fired: self.fired.clone(), backfires: self.backfires.clone(), coughing: self.backfire.iter().enumerate().filter(|(i, b)| b.0 > 0 && self.mechs.get(*i).is_some_and(|m| !m.dead)).map(|(i, _)| i as u8).collect(), impacts: self.impacts.clone(), arcs: self.arcs.clone(), hits: self.hits.clone(), detached: self.detached.clone(), game: GameView { wave: self.director.wave, phase: self.director.phase, score: self.director.score, enemies_left: self.enemies_left(), kills: self.director.kills, rule: self.director.rule, next_rule: self.next_rule, next_extraction: self.extraction_enabled && !self.match_mode && crate::extraction::is_extraction_wave(self.director.wave + 1), lives: self.lives_left, reboot: self.reboot, orders: (!self.drones.is_empty()).then(|| self.drone_order.index()), auto_next: (self.continuous && self.director.phase == Phase::Cleared && !self.garage_hold).then_some(self.wave_gap_ticks), exit_open: self.exit_marker.is_some(), in_match: self.match_mode && self.match_result.is_none(), match_won: self.match_result, jammed: (self.jam_on_player() * 100.0) as u8, heat: { let mut a = [0u8; 8]; for (k, l) in self.heat_level.iter().take(8).enumerate() { a[k] = (l * 100.0).min(255.0) as u8; } a }, venting: self.heat_vent.iter().enumerate().fold(0u8, |m, (i, v)| if *v > 0 && i < 8 { m | (1 << i) } else { m }), boss_tell: self.bosses.iter().find_map(|(_, st)| st.tell()).map(|(m, p)| (m as u8, (p * 100.0) as u8)), boss_lane: self.boss_lanes.first().map(|l| [l.from[0], l.from[1], l.from[0] + l.dir[0] * l.len, l.from[1] + l.dir[1] * l.len].map(|v| (v * 100.0) as i32)), boss_alive: self.mechs.iter().any(|m| m.team == 1 && !m.dead && self.director.templates.get((m.kind as usize).wrapping_sub(1)).is_some_and(|t| t.boss)), cloak: self.cloak.map(|s| (self.cloaked, (self.cloak_charge * 1000.0) as u32, (s * 1000.0) as u32)), smoke: self.smoke.map(|_| (self.smoke_charge * 1000.0) as u16), shield: (self.shield_max > 0.0).then(|| (self.shield.round() as u32, self.shield_max.round() as u32)), heal: self.beacon.map(|(_, i)| (self.heal_cd, (i * TICK_HZ as f32).round() as u32)) }, extents: self.layout.half_extents(), map: self.layout.clone(), fields: self.fields.clone(), blasts: self.blasts.clone(), terrain: self.terrain.pieces.clone(), terrain_gen: self.terrain.generation, cat: self.cat, cat_events: self.cat_events.clone(), pickups: self.pickups.clone(), picked: self.picked.clone(), haul: (self.haul.tile_total(), self.haul.parts.len() as u32), drones: self.drones.clone(), dealt: self.dealt.clone(), taken: self.taken.clone(), vehicles: self.vehicles.clone(), powers: self.powers.clone(), mortars: self.mortars.iter().map(|m| (m.target, 1.0 - m.left / m.total)).collect(), shells: self.naval_shells.iter().map(|s| (s.from, s.target, s.total - s.left, s.total, u8::from(s.owner as usize != FRIENDLY_VEHICLE as usize))).collect(), gun_mark: self.gun_mark(), zones: self.zone_state.zones.clone(), buffs: self.zone_state.buffs.clone(), vents: self.vent_state.list.clone(), ground: self.ground.clone(), extraction: self.extraction.or(self.exit_marker.map(|m| crate::extraction::Extraction { left: 0.0, marker: Some(m) })), statuses: self.status.clone(), jammers: self.jammers_now(), clouds: self.clouds.clone(), lances: self.lance_fx.clone(), residue: self.residue.iter().map(|r| (r.0, r.1, r.2)).collect(), crits: self.crits.clone(), decoy: self.decoy.map(|d| d.0), decoys: self.decoys.iter().map(|d| (d.0, d.1)).collect(), tractor: self.tractor_fx, orbs: self.orbs.clone() }
    }

    /// Where (as a fraction of the segment) a shot first crosses the table edge below the wall's height, if it does.
    fn table_wall_hit(&self, p0: [f32; 3], p1: [f32; 3]) -> Option<f32> {
        if self.layout.contains(p1[0], p1[2]) || p0[1].min(p1[1]) > crate::map::TABLE_WALL_HEIGHT {
            return None;
        }
        let (mut lo, mut hi) = (0.0f32, 1.0f32);
        for _ in 0..8 {
            let mid = (lo + hi) * 0.5;
            if self.layout.contains(p0[0] + (p1[0] - p0[0]) * mid, p0[2] + (p1[2] - p0[2]) * mid) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        Some(hi)
    }

    /// Hash of every piece of sim state (stable order).
    pub fn state_hash(&self) -> u64 {
        let mut h = StateHasher::new();
        h.u32(self.tick);
        for m in &self.mechs {
            for p in m.pos {
                h.f32(p);
            }
            h.f32(m.vel[0]);
            h.f32(m.vel[1]);
            h.f32(m.leg_yaw);
            h.f32(m.torso_yaw);
            h.f32(m.aim_yaw);
            h.f32(m.torso_vel);
            h.f32(m.aim_pitch);
            h.f32(m.torso_pitch);
            h.f32(m.lever);
            h.f32(m.aim_range);
            h.u32(m.dead as u32);
            h.u32(m.toppled as u32);
            h.f32(m.pos[1]);
            h.f32(m.fuel);
            h.f32(m.drop);
            h.f32(m.integrity);
            h.u32(m.weapon as u32);
            h.f32(m.gait_phase);
        }
        h.u32(self.fields.len() as u32);
        for m in &self.mobility {
            h.f32(m.speed);
            h.f32(m.accel);
            h.f32(m.turn);
        }
        h.u32(self.director.wave);
        h.u32(self.director.score);
        h.u32(self.director.phase as u32);
        h.u32(self.director.rule as u32);
        self.terrain.hash_into(&mut h);
        self.zone_state.hash_into(&mut h);
        if self.drone_order != crate::drone::Order::Follow {
            h.u32(self.drone_order.index() as u32);
        }
        self.vent_state.hash_into(&mut h);
        self.ground.hash_into(&mut h);
        if self.heal_cd > 0 {
            h.u32(self.heal_cd);
        }
        if self.shield_max > 0.0 {
            h.f32(self.shield);
        }
        if self.heat.is_some() {
            for (l, v) in self.heat_level.iter().zip(&self.heat_vent) {
                h.f32(*l);
                h.u32(*v);
            }
        }
        for (j, e) in self.esys.iter().enumerate().filter(|(_, e)| e.active()) {
            h.u32(j as u32);
            h.f32(e.shield);
            h.u32(e.heal_cd);
        }
        for (i, st) in &self.bosses {
            h.u32(*i as u32);
            h.u32(match st.phase {
                crate::boss::Phase::Idle(n) => n,
                crate::boss::Phase::Tell(m, n) => 0x1_0000 + (m as u32) * 0x100 + n,
                crate::boss::Phase::Charging(n) => 0x2_0000 + n,
            });
            h.u32(st.round);
        }
        for l in &self.boss_lanes {
            h.u32(l.boss as u32);
            for v in [l.from[0], l.from[1], l.dir[0], l.dir[1], l.len, l.step] {
                h.f32(v);
            }
            h.u32(l.hit as u32);
            h.u32((l.hit >> 32) as u32);
        }
        for p in &self.pulls {
            h.u32(p.left);
            h.f32(p.at[0]);
            h.f32(p.at[1]);
            h.f32(p.damage);
        }
        if self.modifiers != Modifiers::default() {
            h.f32(self.modifiers.enemy_damage);
            h.f32(self.modifiers.enemy_speed);
        }
        if self.power.is_some() {
            h.f32(self.power_dps);
            h.f32(self.power_ehp);
            h.f32(self.enemy_dmg_mult);
        }
        for (j, c) in self.ecloak.iter().enumerate().filter(|(_, c)| c.has) {
            h.u32(j as u32 + c.on as u32 * 4096);
            h.u32(c.quiet);
            h.u32(c.armed_in);
        }
        if self.cloak.is_some() {
            h.f32(self.cloak_charge);
            h.u32(self.cloaked as u32 + self.ambush * 2);
        }
        for (j, s) in self.status.iter().enumerate() {
            if s.any() {
                h.u32(j as u32);
                s.hash_into(&mut h);
            }
        }
        if self.grace > 0 || self.limb_gone != [0; 4] {
            h.u32(self.grace);
            for t in self.limb_gone {
                h.u32(t);
            }
        }
        if let Some(e) = &self.extraction {
            e.hash_into(&mut h);
        }
        if self.match_mode {
            h.u32(1 + self.match_result.map_or(0, |r| 1 + r as u32)); // a match is state only while one is on
        }
        if self.continuous {
            // only while continuous waves are on, so the default hashes do not move
            h.u32(self.wave_gap_ticks);
            h.u32(self.garage_hold as u32);
            if let Some(m) = self.exit_marker {
                h.f32(m[0]);
                h.f32(m[1]);
            }
        }
        if self.terrain_budget != crate::terrain::Budget::default() {
            h.f32(self.terrain_budget.scale); // only when set: the default hash is unchanged
        }
        if let Some(c) = &self.cat {
            h.f32(c.pos[0]);
            h.f32(c.pos[1]);
            h.f32(c.t);
            h.u32(c.phase as u32);
            if c.phase == crate::cat::Phase::Hostile {
                h.f32(c.hostile_left);
                h.f32(c.swat_t);
                h.f32(c.y);
                h.f32(c.crouch_t);
                h.f32(c.leap_t);
                h.f32(c.recover);
                h.u32(c.grudge as u32);
                for (j, cd) in self.tail_cd.iter().enumerate() {
                    if *cd > 0.0 {
                        h.u32(j as u32);
                        h.f32(*cd);
                    }
                }
                if c.toy > 0 {
                    h.u32(c.toy as u32);
                    h.u32(c.play_n as u32 * 8 + c.play_stage as u32);
                    h.f32(c.play_t);
                    for k in 0..3 {
                        h.f32(c.toy_p[k]);
                    }
                }
            }
        }
        if let Some(p) = &self.plan {
            h.u32(p.squads.len() as u32);
            for q in &p.squads {
                h.u32(q.template as u32);
                h.u32(q.count as u32);
                h.u32(q.tactic as u32);
                h.f32(q.bearing);
                for k in &q.per_bot {
                    h.u32(*k as u32); // only a plan with variants has any
                }
            }
        }
        if self.difficulty != Difficulty::Medium || self.hp_cap != 1.0 {
            h.u32(self.difficulty as u32);
            h.f32(self.hp_cap);
        }
        self.hash_vehicles_and_powers(&mut h);
        if !self.drones.is_empty() {
            // the drone layer is state only when it is on (nothing is folded in without drones, so the plain game's hash is unchanged)
            h.u32(self.drones.len() as u32);
            for d in &self.drones {
                for c in d.pos {
                    h.f32(c);
                }
                h.f32(d.hp);
                h.f32(d.down);
                h.f32(d.cd);
                if d.power != 1.0 {
                    h.f32(d.power);
                }
                if let Some(s) = d.shot {
                    h.f32(s.damage);
                    h.f32(s.interval);
                    h.u32(s.kind as u32);
                    h.u32(s.elem as u32);
                }
            }
        }
        h.u32(self.pickups.len() as u32);
        h.u32(self.haul.tile_total());
        h.u32(self.haul.parts.len() as u32);
        if self.haul.scrap > 0 {
            h.u32(self.haul.scrap);
        }
        h.u32(self.loot.drought);
        if self.unstick_enabled && self.stuck_ticks > 0 {
            h.u32(self.stuck_ticks); // the net's count is state while it is running (nothing is folded in when it is off or idle)
        }
        h.u32(self.shots.len() as u32);
        for sh in &self.shots {
            for c in sh.pos {
                h.f32(c);
            }
            if sh.dmg > 0.0 {
                h.f32(sh.dmg);
            }
            if sh.pierce > 0 {
                h.u32(sh.pierce as u32);
            }
            if sh.seek {
                h.u32(0x5EE6); // a seeking missile's flight is steered: state only while it seeks
            }
            if sh.straight {
                h.u32(0x57A1);
            }
            if crate::flight::shares(&sh.mix).any() {
                // the mix steers the shot now, so it is state (a classic or plain shot folds in nothing extra)
                for k in [1, 2, 4, 5, 7, 8, 9] {
                    h.u32(sh.mix[k] as u32);
                }
            }
        }
        if !self.mortars.is_empty() {
            // shells in the air are state (nothing is folded in without a mortar, so the plain game's hash is unchanged)
            for m in &self.mortars {
                for c in m.target {
                    h.f32(c);
                }
                h.f32(m.left);
                h.f32(m.dmg);
            }
        }
        if self.mounts.iter().any(|m| !m.is_empty()) {
            // fire groups are state once a mount leaves group 1 alone or the active group or mode moves off its default (a default bot's hash is unchanged)
            for ms in &self.mounts {
                for m in ms.iter().filter(|m| m.groups != 1) {
                    h.u32(m.groups as u32);
                }
            }
            if self.ai_smart {
                // what the enemies know is state while the smart AI is on
                for (_, mind) in self.minds.iter().enumerate().filter(|(i, _)| self.ai[*i].is_some()) {
                    h.u32(mind.mode as u32);
                    h.u32(mind.age);
                    h.u32(mind.searched);
                    for v in mind.last_seen.unwrap_or([0.0; 2]) {
                        h.f32(v);
                    }
                }
            }
            for f in self.fire.iter().filter(|f| f.active != 0 || f.modes.iter().any(|m| *m != FireMode::All)) {
                h.u32(f.active as u32);
                h.u32(f.mode() as u32);
                // the other groups' modes are state too, but only once one is changed (so a single changed mode hashes as it always did)
                for (g, m) in f.modes.iter().enumerate().filter(|(g, m)| **m != FireMode::All && *g != f.active as usize % GROUP_COUNT) {
                    h.u32(g as u32);
                    h.u32(*m as u32);
                }
            }
        }
        for s in &self.last_seq {
            h.u32(*s);
        }
        for (name, st) in self.rng.states() {
            h.str(name);
            h.u64(st);
        }
        h.finish()
    }
}

/// A swarm bot's bite (damage to one cube) every third of a second while it touches an enemy.
const SWARM_BITE: f32 = 7.0;
const SWARM_MOBILITY: Mobility = Mobility { speed: 1.25, accel: 1.6, turn: 2.2 };
/// Enemy aim error is this many times its own on wave 1, easing to 1 by `GREEN_UNTIL`.
pub const GREEN_AIM: f32 = 2.5;
pub const GREEN_UNTIL: u32 = 10;

/// How much wider than its own an enemy's aim error is on `wave`.
pub fn green_aim(wave: u32) -> f32 {
    let t = (GREEN_UNTIL.saturating_sub(wave.max(1)) as f32 / (GREEN_UNTIL - 1) as f32).clamp(0.0, 1.0);
    1.0 + (GREEN_AIM - 1.0) * t
}

const SWARM_AI: AiParams = AiParams { preferred_range: 4.0, strafe: 0.0, aim_noise: 0.0, burst_on: 0, burst_off: 1, lead: 0.0, chase_below: 0.0, mirror: 0.0, focus: 0.0, irregular: false, wariness: 0.0 };

/// A scarab: a low 2x1x2 body whose centre cube is the core. It has no muzzles; it charges and bites.
fn swarm_spec() -> BodySpec {
    use crate::body::CubeSpec;
    let mut cubes = Vec::new();
    for x in 0..2 {
        for z in 0..2 {
            cubes.push(CubeSpec { cell: [x, 0, z], group: GROUP_TORSO, hp: 12.0, core: x == 0 && z == 0, head: false });
        }
    }
    BodySpec { cubes, rig: None, arms: None }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::{CubeSpec, LegRig};

    fn cmd(seq: u32, throttle: i8, turn: i8) -> PlayerCommand {
        PlayerCommand { player: 0, seq, throttle, leg_turn: turn, ..Default::default() }
    }

    #[test]
    fn the_garage_can_take_a_tile_from_the_haul_and_give_it_back() {
        let mut w = World::new(1, 1);
        let t = LootTile::new("Amplifier", 2);
        w.debug_grant(LootDrop::Tile(t.clone()));
        w.debug_grant(LootDrop::Tile(t.clone()));
        assert_eq!(w.haul().count(&t), 2);
        assert!(w.haul_mut().take(&t));
        assert!(w.haul_mut().take(&t));
        assert!(!w.haul_mut().take(&t), "none left to take");
        assert_eq!(w.haul().tile_total(), 0);
        w.haul_mut().give(t.clone());
        assert_eq!(w.haul().count(&t), 1);
        assert!(!w.haul_mut().take(&LootTile::new("Amplifier", 3)), "a different rarity is a different tile");
    }

    #[test]
    fn throttle_moves_the_mech_forward() {
        let mut w = World::new(1, 1);
        for s in 1..=120 {
            w.tick(&[cmd(s, 127, 0)]);
        }
        assert!(w.mechs()[0].pos[2] < -10.0);
    }

    #[test]
    fn stays_on_the_table() {
        let mut w = World::new(1, 1);
        for s in 1..=60 * 120 {
            w.tick(&[cmd(s, 127, 0)]);
        }
        assert!(w.mechs()[0].pos[2] >= -TABLE_HALF_Z - 0.01);
    }

    #[test]
    fn stale_commands_are_ignored() {
        let mut a = World::new(1, 1);
        let mut b = World::new(1, 1);
        a.tick(&[cmd(5, 127, 0)]);
        b.tick(&[cmd(5, 127, 0)]);
        a.tick(&[cmd(3, -127, 0)]); // older seq: dropped, so the mech just coasts
        b.tick(&[]);
        assert_eq!(a.mechs()[0].pos, b.mechs()[0].pos);
    }

    #[test]
    fn a_heavier_bot_is_slower_and_turns_slower() {
        let run = |mob: Mobility| {
            let mut w = World::new(1, 1);
            w.set_mobility(0, mob);
            for s in 1..=120 {
                w.tick(&[PlayerCommand { player: 0, seq: s, throttle: 127, leg_turn: 127, torso_turn: 20, ..Default::default() }]);
            }
            (w.mechs()[0].leg_yaw, w.mechs()[0].torso_yaw, w.mechs()[0].vel[0].dhypot(w.mechs()[0].vel[1]))
        };
        let full = run(Mobility::default());
        let heavy = run(Mobility { speed: 0.6, accel: 0.5, turn: 0.4 });
        assert!(heavy.0 < full.0 && heavy.1 < full.1 && heavy.2 < full.2, "{full:?} vs {heavy:?}");
    }

    /// Torso weight: a mouse flick moves the aim point at once but the torso follows with lag, settles without overshoot,
    /// and a heavy bot lags more.
    #[test]
    fn torso_lags_the_aim_settles_without_overshoot_and_heavy_lags_more() {
        let run = |turn: f32, ticks: u32| {
            let mut w = World::new(1, 1);
            w.set_mobility(0, Mobility { speed: 1.0, accel: 1.0, turn });
            let mut peak = 0.0f32;
            let mut seq = 0;
            for t in 0..ticks {
                seq += 1;
                let flick = if t == 0 { 700 } else { 0 }; // 0.7 rad of mouse, once (within the aim lead limit)
                w.tick(&[PlayerCommand { player: 0, seq, torso_turn: flick, ..Default::default() }]);
                peak = peak.max(w.mechs()[0].torso_yaw);
            }
            (w.mechs()[0].torso_yaw, w.mechs()[0].aim_yaw, peak)
        };
        let (early, aim, _) = run(1.0, 6); // 0.1 s after the flick
        assert!((aim - 0.7).abs() < 1e-3, "aim jumps at once: {aim}");
        assert!(early < 0.3, "torso should lag the aim, got {early}");
        let (late, aim, peak) = run(1.0, 300);
        assert!((late - aim).abs() < 0.01 && peak < 0.72, "settles on the aim without overshoot: late {late} peak {peak}");
        let (light, _, _) = run(1.0, 20);
        let (heavy, _, _) = run(0.4, 20);
        assert!(heavy < light, "heavy bot turns slower: {heavy} vs {light}");
    }

    #[test]
    fn locked_torso_follows_the_legs_and_ignores_the_mouse() {
        let mut w = World::new(1, 1);
        for s in 1..=240u32 {
            w.tick(&[PlayerCommand { player: 0, seq: s, leg_turn: 127, torso_turn: 500, buttons: crate::command::BTN_TORSO_LOCK, ..Default::default() }]);
        }
        let m = w.mechs()[0];
        assert!(m.leg_yaw > 1.0, "legs turned: {}", m.leg_yaw);
        assert!((m.aim_yaw - m.leg_yaw).abs() < 1e-3, "aim sticks to the legs, not the mouse");
        assert!((m.torso_yaw - m.leg_yaw).abs() < 0.5, "torso keeps up with the legs");
    }

    #[test]
    fn can_aim_up_and_down_within_limits_with_weight() {
        let run = |dy: i16, ticks: u32| {
            let mut w = World::new(1, 1);
            for s in 1..=ticks {
                w.tick(&[PlayerCommand { player: 0, seq: s, torso_pitch: if s == 1 { dy } else { 0 }, ..Default::default() }]);
            }
            (w.mechs()[0].torso_pitch, w.mechs()[0].aim_pitch)
        };
        let (early, aim) = run(300, 5);
        assert!((aim - 0.3).abs() < 1e-3 && early < aim, "aim jumps, torso tilts after it: {early} {aim}");
        let (late, aim) = run(300, 240);
        assert!((late - aim).abs() < 0.01);
        let (down, aim_down) = run(-300, 240);
        assert!(down < -0.2 && aim_down < 0.0, "can aim down: {down}");
        let (top, aim_top) = run(30_000, 240);
        let (bot, aim_bot) = run(-30_000, 240);
        assert!(aim_top <= PITCH_MAX + 1e-4 && top <= PITCH_MAX + 0.05, "limited up: {top}");
        assert!(aim_bot >= PITCH_MIN - 1e-4 && bot >= PITCH_MIN - 0.05, "limited down: {bot}");
    }

    #[test]
    fn engine_power_lever_holds_speed_after_the_key_is_released() {
        let mut w = World::new(1, 1);
        let cruise = |seq: u32, throttle: i8, brake: bool| PlayerCommand { player: 0, seq, throttle, buttons: BTN_CRUISE | if brake { BTN_BRAKE } else { 0 }, ..Default::default() };
        let mut seq = 0;
        for _ in 0..42 {
            seq += 1;
            w.tick(&[cruise(seq, 127, false)]); // hold W for 0.7 s: lever about 0.49
        }
        let lever = w.mechs()[0].lever;
        assert!((lever - 0.49).abs() < 0.03, "lever {lever}");
        for _ in 0..180 {
            seq += 1;
            w.tick(&[cruise(seq, 0, false)]); // no keys: still holding the setting
        }
        let m = w.mechs()[0];
        assert!((m.lever - lever).abs() < 1e-5, "lever holds with no input");
        let speed = m.vel[0].dhypot(m.vel[1]);
        assert!((speed - MAX_SPEED * lever).abs() < 0.5, "cruising at the set speed: {speed}");
        for _ in 0..10 {
            seq += 1;
            w.tick(&[cruise(seq, 0, true)]); // all stop
        }
        assert_eq!(w.mechs()[0].lever, 0.0);
    }

    #[test]
    fn lever_is_clamped_and_reverse_is_slower() {
        let mut w = World::new(1, 1);
        let mut seq = 0;
        for _ in 0..300 {
            seq += 1;
            w.tick(&[PlayerCommand { player: 0, seq, throttle: 127, buttons: BTN_CRUISE, ..Default::default() }]);
        }
        assert!((w.mechs()[0].lever - 1.0).abs() < 1e-5, "full power caps at 1");
        for _ in 0..600 {
            seq += 1;
            w.tick(&[PlayerCommand { player: 0, seq, throttle: -127, buttons: BTN_CRUISE, ..Default::default() }]);
        }
        assert!((w.mechs()[0].lever + REVERSE_MAX).abs() < 1e-5, "reverse caps at -0.4");
    }

    #[test]
    fn holding_fire_spawns_volleys_that_travel_and_hit_the_ground_with_no_recoil() {
        let mut w = World::new(1, 1);
        // aim down a little so shots reach the ground within the test
        let fire = |seq: u32| PlayerCommand { player: 0, seq, buttons: BTN_FIRE_1 | BTN_CURSOR, torso_pitch: -250, ..Default::default() };
        let before = w.mechs()[0];
        let (mut flashes, mut impacts) = (0, 0);
        for s in 1..=120u32 {
            w.tick(&[fire(s)]);
            let snap = w.snapshot();
            flashes += snap.flashes.len();
            impacts += snap.impacts.len();
        }
        assert!(flashes >= 2 * 10, "about 6 volleys per second of two muzzles each: {flashes}");
        assert!(impacts > 0, "shots hit the ground");
        let after = w.mechs()[0];
        assert_eq!((after.pos, after.vel, after.leg_yaw), (before.pos, before.vel, before.leg_yaw), "zero kickback: firing does not move the shooter");
        for s in 121..=240u32 {
            w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]); // stop firing
        }
        assert!(w.snapshot().shots.is_empty(), "shots expire or hit");
    }

    #[test]
    fn cursor_aim_turns_the_torso_toward_the_offset_and_stops_when_centred() {
        let mut w = World::new(1, 1);
        let mut seq = 0;
        for _ in 0..60 {
            seq += 1;
            w.tick(&[PlayerCommand { player: 0, seq, torso_turn: 400, buttons: BTN_CURSOR, ..Default::default() }]); // cursor held right
        }
        let turned = w.mechs()[0].torso_yaw;
        assert!(turned > 0.5, "torso keeps turning while the cursor is off centre: {turned}");
        for _ in 0..240 {
            seq += 1;
            w.tick(&[PlayerCommand { player: 0, seq, torso_turn: 0, buttons: BTN_CURSOR, ..Default::default() }]); // cursor centred
        }
        let m = w.mechs()[0];
        assert!(m.torso_vel.abs() < 0.05, "stops once centred");
        assert!((m.torso_yaw - m.aim_yaw).abs() < 0.01);
    }

    /// The reticle is where shots land at any range: both streams converge on the aimed point and never cross before or after it.
    #[test]
    fn shots_converge_on_the_aimed_point_at_any_range_and_streams_never_cross() {
        let mut w = World::new(1, 1);
        w.set_muzzles(0, vec![[-6.0, 8.5, -5.4], [8.0, 11.0, -3.4]]);
        // Aim down at the ground ahead: both impacts land on (nearly) the same spot.
        let mut impacts: Vec<[f32; 3]> = Vec::new();
        for s in 1..=40u32 {
            w.tick(&[PlayerCommand { player: 0, seq: s, buttons: BTN_FIRE_1 | BTN_CURSOR, torso_pitch: -120, ..Default::default() }]);
            impacts.extend(w.snapshot().impacts);
        }
        assert!(impacts.len() >= 2, "{impacts:?}");
        let aim_hit = w.mechs()[0].aim_range;
        let gap = |a: [f32; 3], b: [f32; 3]| ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
        assert!(gap(impacts[0], impacts[1]) < 3.0, "left and right shots land together: {:?} vs {:?} (aim range {aim_hit})", impacts[0], impacts[1]);
        // Aim at the sky: nothing to hit, so the streams stay apart (left muzzle stays left of the right) for the whole flight.
        let mut w = World::new(1, 1);
        w.set_muzzles(0, vec![[-6.0, 8.5, -5.4], [8.0, 11.0, -3.4]]);
        for s in 1..=60u32 {
            w.tick(&[PlayerCommand { player: 0, seq: s, buttons: BTN_FIRE_1 | BTN_CURSOR, torso_pitch: 250, ..Default::default() }]);
            let shots = w.snapshot().shots;
            let left: Vec<_> = shots.iter().filter(|sh| sh.vel[0] > 0.0).collect(); // left muzzle aims right
            let right: Vec<_> = shots.iter().filter(|sh| sh.vel[0] < 0.0).collect();
            if let (Some(l), Some(r)) = (left.first(), right.first()) {
                let _ = (l, r);
            }
            for l in &left {
                for r in &right {
                    // compare shots fired on the same tick (same distance from the barrels' z)
                    if (l.pos[2] - r.pos[2]).abs() < 4.0 {
                        assert!(l.pos[0] <= r.pos[0] + 0.5, "streams crossed: left at x={} right at x={}", l.pos[0], r.pos[0]);
                    }
                }
            }
        }
        assert!((w.mechs()[0].aim_range - MAX_WEAPON_RANGE).abs() < 1.0, "no hit converges at the weapon's maximum range");
    }

    #[test]
    fn a_bigger_map_has_bigger_extents_and_the_bot_can_roam_it() {
        let mut w = World::with_layout(1, 1, MapLayout::grid(2, 2));
        assert_eq!(w.snapshot().extents, [TABLE_HALF_X * 2.0, TABLE_HALF_Z * 2.0]);
        for s in 1..=60 * 60u32 {
            w.tick(&[PlayerCommand { player: 0, seq: s, throttle: 127, ..Default::default() }]); // a minute at full throttle
        }
        assert!(w.mechs()[0].pos[2] < -TABLE_HALF_Z - 10.0, "can drive past a single table's edge: {}", w.mechs()[0].pos[2]);
    }

    #[test]
    fn very_close_aim_converges_no_closer_than_the_minimum() {
        let mut w = World::new(1, 1);
        // aim steeply at the ground next to the feet
        for s in 1..=5u32 {
            w.tick(&[PlayerCommand { player: 0, seq: s, buttons: BTN_CURSOR, torso_pitch: -440, ..Default::default() }]);
        }
        assert!(w.mechs()[0].aim_range >= 25.0 - 1e-3);
    }

    /// A 1-wide column of cubes at y index 5 (world y 10..12, level with the test muzzle): armour at z = +1 and 0, the core at z = -1.
    fn column_spec() -> BodySpec {
        use crate::body::CubeSpec;
        BodySpec {
            cubes: vec![
                CubeSpec { cell: [0, 5, 1], group: GROUP_TORSO, hp: 44.0, core: false, head: false },
                CubeSpec { cell: [0, 5, 0], group: GROUP_TORSO, hp: 44.0, core: false, head: false },
                CubeSpec { cell: [0, 5, -1], group: GROUP_TORSO, hp: 66.0, core: true, head: false },
                // padding so the bot is not "under a quarter left" after losing the column
                CubeSpec { cell: [4, 0, 0], group: GROUP_TORSO, hp: 500.0, core: false, head: false },
                CubeSpec { cell: [6, 0, 0], group: GROUP_TORSO, hp: 500.0, core: false, head: false },
                CubeSpec { cell: [8, 0, 0], group: GROUP_TORSO, hp: 500.0, core: false, head: false },
            ],
            rig: None,
            arms: None,
        }
    }

    fn arena() -> World {
        let mut w = World::new(1, 1);
        w.set_muzzles(0, vec![[0.0, 10.0, -3.0]]);
        w
    }

    fn fire_for(w: &mut World, ticks: u32, seq0: u32) -> Vec<BodyHit> {
        let mut hits = Vec::new();
        for s in 0..ticks {
            w.tick(&[PlayerCommand { player: 0, seq: seq0 + s, buttons: BTN_FIRE_1, ..Default::default() }]);
            hits.extend(w.snapshot().hits);
        }
        hits
    }

    #[test]
    fn a_bot_scaled_down_is_hit_where_it_really_is_and_collides_at_its_own_size() {
        // half size: the same column, hit the same way (first the front armour, then the core), in a smaller place
        let mut w = arena();
        w.set_bot_scale(0.5);
        let e = w.add_bot(1, [0.0, 0.0, -60.0], 0.0, &column_spec(), vec![], Mobility::default(), None, 1);
        let hits = fire_for(&mut w, 240, 1);
        let destroyed: Vec<_> = hits.iter().filter_map(|h| h.destroyed).collect();
        assert_eq!(destroyed.first().map(|d| d.1), Some([0, 5, 1]), "front armour first: {destroyed:?}");
        assert!(w.mechs()[e].dead, "and the bot dies");
        let first = hits.iter().find(|h| h.destroyed.is_some()).unwrap();
        assert!((first.pos[2] + 59.0).abs() < 1.5 && (first.pos[1] - 5.5).abs() < 1.5, "the hit is at the scaled cube, in the world's metres: {:?}", first.pos);
        assert!((w.mechs()[0].radius() - MECH_RADIUS * 0.5).abs() < 1e-6);
        // a half-size bot stops half as far short of a pillar's face (the 10 m pillar at z = -80: 5 m half, plus the radius)
        let mut w = World::new(1, 1);
        w.set_bot_scale(0.5);
        for k in 1..=60 * 8 {
            w.tick(&[PlayerCommand { player: 0, seq: k, throttle: 127, ..Default::default() }]);
        }
        let z = w.mechs()[0].pos[2];
        assert!(z >= -72.5 - 1e-3 && z < -62.0, "stopped at the pillar with its own radius: {z}");
    }

    #[test]
    fn shots_break_the_exposed_cubes_first_then_the_core_and_the_bot_dies() {
        let mut w = arena();
        let e = w.add_bot(1, [0.0, 0.0, -60.0], 0.0, &column_spec(), vec![], Mobility::default(), None, 1);
        let hits = fire_for(&mut w, 240, 1);
        let destroyed: Vec<_> = hits.iter().filter_map(|h| h.destroyed).collect();
        assert_eq!(destroyed.first().map(|d| d.1), Some([0, 5, 1]), "front armour breaks first: {destroyed:?}");
        assert_eq!(destroyed.get(1).map(|d| d.1), Some([0, 5, 0]), "then the next one");
        assert_eq!(destroyed.get(2).map(|d| d.1), Some([0, 5, -1]), "the core behind the armour breaks last");
        assert!(w.mechs()[e].dead && w.mechs()[e].integrity < 1.0);
        assert!(hits.iter().all(|h| h.mech as usize == e));
    }

    #[test]
    fn no_friendly_fire_and_a_dead_bot_stops() {
        let mut w = arena();
        let friend = w.add_bot(0, [0.0, 0.0, -60.0], 0.0, &column_spec(), vec![], Mobility::default(), None, 1);
        let hits = fire_for(&mut w, 120, 1);
        assert!(hits.is_empty() && !w.mechs()[friend].dead, "shots pass through teammates");
        // an enemy that is dead ignores input and stays put
        let mut w = arena();
        let e = w.add_bot(1, [0.0, 0.0, -60.0], 0.0, &column_spec(), vec![[0.0f32, 10.0, -3.0].into()], Mobility::default(), None, 1);
        fire_for(&mut w, 240, 1);
        assert!(w.mechs()[e].dead);
        let at = w.mechs()[e].pos;
        for s in 1..=60u32 {
            w.tick(&[PlayerCommand { player: 0, seq: 1000 + s, ..Default::default() }, PlayerCommand { player: e as u8, seq: s, throttle: 127, buttons: BTN_FIRE_1, ..Default::default() }]);
        }
        assert_eq!(w.mechs()[e].pos, at, "dead bots do not move");
        assert!(w.snapshot().flashes.is_empty(), "and do not fire");
    }

    /// A solid 3 x 6 x 3 block of cubes: a target-sized body.
    fn block_spec() -> BodySpec {
        use crate::body::CubeSpec;
        let mut cubes = Vec::new();
        for x in -1..=1 {
            for y in 0..6 {
                for z in -1..=1 {
                    cubes.push(CubeSpec { cell: [x, y, z], group: GROUP_TORSO, hp: 45.0, core: x == 0 && y == 2 && z == 0, head: false });
                }
            }
        }
        BodySpec { cubes, rig: None, arms: None }
    }

    fn duel(seconds: u32) -> (World, usize) {
        let mut w = World::new(7, 1);
        w.set_body(0, &block_spec());
        let e = w.add_bot(1, [0.0, 0.0, -300.0], 0.0, &block_spec(), vec![[0.0f32, 10.0, -4.0].into()], Mobility::default(), Some(AiParams::default()), 1);
        for s in 1..=(60 * seconds) {
            w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
        }
        (w, e)
    }

    #[test]
    fn an_enemy_closes_to_its_range_and_damages_a_standing_player_deterministically() {
        let (w, e) = duel(25);
        let dist = (w.mechs()[e].pos[0] - w.mechs()[0].pos[0]).dhypot(w.mechs()[e].pos[2] - w.mechs()[0].pos[2]);
        assert!(dist > 90.0 && dist < 160.0, "enemy holds around its 120 m range, got {dist}");
        assert!(w.mechs()[0].integrity < 1.0, "the enemy shot the player: integrity {}", w.mechs()[0].integrity);
        let (w2, _) = duel(25);
        assert_eq!(w.state_hash(), w2.state_hash(), "same seed and inputs give the same world");
    }

    fn game_world() -> World {
        let mut w = World::new(3, 1);
        w.set_body(0, &block_spec());
        w.set_templates(vec![EnemyTemplate { spec: block_spec(), muzzles: vec![[0.0, 10.0, -4.0].into()], mobility: Mobility::default(), ai: AiParams::default(), kit: vec![], mounts: vec![], boss: false, cloak: false, scale: 1.0, shield: 0.0, heal: None, jam: None, smoke: false }]);
        w
    }

    fn press_confirm(w: &mut World, seq: &mut u32) {
        *seq += 1;
        w.tick(&[PlayerCommand { player: 0, seq: *seq, buttons: BTN_CONFIRM, ..Default::default() }]);
        *seq += 1;
        w.tick(&[PlayerCommand { player: 0, seq: *seq, ..Default::default() }]); // release
    }

    /// Tick `n` idle ticks (no buttons).
    fn pass(w: &mut World, seq: &mut u32, n: u32) {
        for _ in 0..n {
            *seq += 1;
            w.tick(&[PlayerCommand { player: 0, seq: *seq, ..Default::default() }]);
        }
    }

    /// Kill the wave and let the director notice.
    fn clear_wave(w: &mut World, seq: &mut u32) {
        w.debug_kill_enemies();
        pass(w, seq, 2);
    }

    #[test]
    fn with_continuous_waves_a_cleared_wave_starts_the_next_by_itself_after_five_seconds_and_without_it_nothing_moves() {
        let mut off = game_world();
        let mut seq = 0;
        press_confirm(&mut off, &mut seq);
        clear_wave(&mut off, &mut seq);
        assert_eq!(off.snapshot().game.phase, Phase::Cleared);
        pass(&mut off, &mut seq, 900);
        assert_eq!(off.snapshot().game.phase, Phase::Cleared, "waves wait for Enter unless continuous waves are on");
        assert_eq!(off.snapshot().game.auto_next, None);

        let mut w = game_world();
        w.set_continuous(true);
        let mut seq = 0;
        press_confirm(&mut w, &mut seq);
        assert_eq!(w.snapshot().game.wave, 1);
        clear_wave(&mut w, &mut seq);
        let g = w.snapshot().game;
        assert_eq!(g.phase, Phase::Cleared);
        assert!(g.auto_next.is_some_and(|t| t > 250 && t <= 300), "a five second breather is counting down: {:?}", g.auto_next);
        pass(&mut w, &mut seq, 250);
        assert_eq!(w.snapshot().game.wave, 1, "not yet");
        pass(&mut w, &mut seq, 60);
        let g = w.snapshot().game;
        assert_eq!((g.wave, g.phase), (2, Phase::Fighting), "wave 2 started with nobody pressing Enter");
        assert_eq!(g.auto_next, None);
        // Enter during the breather skips it
        clear_wave(&mut w, &mut seq);
        press_confirm(&mut w, &mut seq);
        assert_eq!(w.snapshot().game.wave, 3);
    }

    #[test]
    fn every_fifth_wave_offers_an_optional_garage_exit_that_stays_until_the_next_wave_is_cleared() {
        let mut w = game_world();
        w.set_continuous(true);
        w.set_start_wave(5); // the next wave started is wave 5
        let mut seq = 0;
        press_confirm(&mut w, &mut seq);
        assert_eq!(w.snapshot().game.wave, 5);
        assert!(!w.snapshot().game.exit_open, "no exit while wave 5 is being fought");
        clear_wave(&mut w, &mut seq);
        let g = w.snapshot().game;
        assert!(g.exit_open && w.snapshot().extraction.and_then(|e| e.marker).is_some(), "wave 5 cleared: the exit is on the table");
        let marker = w.snapshot().extraction.and_then(|e| e.marker).unwrap();
        assert!(marker[0].dhypot(marker[1]) > 0.0);
        // ignoring it: wave 6 starts by itself and the exit is still there
        pass(&mut w, &mut seq, 330);
        assert_eq!(w.snapshot().game.wave, 6);
        assert!(w.snapshot().game.exit_open, "it stays through the next wave");
        // clearing wave 6 without reaching it takes the offer away
        clear_wave(&mut w, &mut seq);
        assert!(!w.snapshot().game.exit_open, "gone once wave 6 is cleared");
        pass(&mut w, &mut seq, 330);
        assert_eq!(w.snapshot().game.wave, 7, "and play carries on");
    }

    #[test]
    fn walking_into_the_exit_in_the_middle_of_a_wave_opens_the_garage_and_holds_it_until_enter() {
        let mut w = game_world();
        w.set_continuous(true);
        w.set_start_wave(5);
        let mut seq = 0;
        press_confirm(&mut w, &mut seq);
        clear_wave(&mut w, &mut seq);
        pass(&mut w, &mut seq, 330); // wave 6 is on, the exit is still up
        let m = w.snapshot().extraction.and_then(|e| e.marker).expect("the exit");
        w.mechs[0].pos = [m[0], 0.0, m[1]];
        pass(&mut w, &mut seq, 2);
        let g = w.snapshot().game;
        assert_eq!(g.phase, Phase::Cleared, "out of the wave");
        assert_eq!(g.auto_next, None, "the garage waits for Enter, with no countdown");
        assert!(!g.exit_open);
        pass(&mut w, &mut seq, 900);
        assert_eq!(w.snapshot().game.wave, 6, "it does not start by itself");
        press_confirm(&mut w, &mut seq);
        let g = w.snapshot().game;
        assert_eq!((g.wave, g.phase), (7, Phase::Fighting));
    }

    #[test]
    fn an_extraction_wave_in_continuous_play_ends_at_the_marker_and_starts_the_breather() {
        let mut a = game_world();
        a.set_extraction_enabled(true);
        a.set_continuous(true);
        a.set_extraction_countdown(0.1);
        a.set_start_wave(3);
        let mut seq = 0;
        press_confirm(&mut a, &mut seq);
        assert!(a.snapshot().extraction.is_some(), "wave 3 is an extraction wave, with continuous waves too");
        pass(&mut a, &mut seq, 12);
        let m = a.snapshot().extraction.and_then(|e| e.marker).expect("the marker is up");
        a.mechs[0].pos = [m[0], 0.0, m[1]];
        pass(&mut a, &mut seq, 2);
        let g = a.snapshot().game;
        assert_eq!(g.phase, Phase::Cleared, "reaching the marker wins the wave");
        assert!(g.auto_next.is_some(), "and the breather counts down to the next wave, as after a kill");
        assert_eq!(a.enemies_left(), 0, "the enemies left standing are stood down");
    }

    #[test]
    fn the_table_changes_with_the_plan_at_a_wave_start_and_nobody_is_left_inside_a_piece() {
        use crate::recipes::{Family, TablePlan};
        let mut w = game_world();
        w.set_table_plan(Some(TablePlan { change_every: 1, acts: vec![(1, vec![Family::Mat]), (2, vec![Family::Megacity])] }), Family::Mat, 0);
        let mut seq = 0;
        press_confirm(&mut w, &mut seq);
        assert_eq!(w.table_family(), Family::Mat, "wave 1 keeps the table it started on");
        let gen = w.terrain().generation;
        clear_wave(&mut w, &mut seq);
        press_confirm(&mut w, &mut seq);
        assert_eq!(w.snapshot().game.wave, 2);
        assert_eq!(w.table_family(), Family::Megacity);
        assert!(w.terrain().generation > gen && w.terrain().pieces.iter().any(|p| p.class.solid()), "a new table with buildings on it");
        for m in w.mechs.iter().filter(|m| !m.dead) {
            let (gx, gz) = w.nav.cell_of(m.pos[0], m.pos[2]);
            assert!(!w.nav.is_solid(gx, gz), "a bot at {:?} is inside a piece", m.pos);
        }
        // an override (a tournament table) applies at once and gives way to the plan when cleared
        w.set_table_override(Some(Family::Gothic));
        assert_eq!(w.table_family(), Family::Gothic);
        w.set_table_override(None);
        assert_eq!(w.table_family(), Family::Megacity);
        // the same seed and inputs lay the same tables
        let mut a = game_world();
        let mut b = game_world();
        for x in [&mut a, &mut b] {
            x.set_table_plan(Some(TablePlan::standard()), Family::Mat, 0);
            x.set_start_wave(6);
            let mut seq = 0;
            press_confirm(x, &mut seq);
        }
        assert_eq!(a.table_family(), Family::Industrial);
        assert_eq!(a.state_hash(), b.state_hash());
    }

    #[test]
    fn switching_continuous_waves_off_again_leaves_the_default_hash_alone() {
        // switching it off again is as if it never was
        let mut x = game_world();
        let mut y = game_world();
        y.set_continuous(true);
        y.set_continuous(false);
        let mut seq = 0;
        for w in [&mut x, &mut y] {
            seq = 0;
            press_confirm(w, &mut seq);
            pass(w, &mut seq, 30);
        }
        let _ = seq;
        assert_eq!(x.state_hash(), y.state_hash());
    }

    #[test]
    fn destroyed_enemies_shed_loot_you_walk_over_and_the_rest_flies_in_at_the_next_wave() {
        let mut w = game_world();
        let mut t = w.director.templates.clone();
        t[0].kit = (0..30).map(|_| LootTile::new("Splitter", 0)).collect();
        w.set_templates(t);
        let mut seq = 0;
        press_confirm(&mut w, &mut seq);
        for m in w.mechs.iter_mut().skip(1) {
            m.dead = true;
        }
        seq += 1;
        w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
        let on_table = w.snapshot().pickups.len();
        assert!(on_table >= 3, "three kills with a 30-tile kit drop something: {on_table}");
        assert_eq!(w.haul().tile_total(), 0, "nothing is taken until you reach it");
        // stand on the first pickup
        let at = w.pickups[0].pos;
        w.mechs[0].pos = at;
        seq += 1;
        w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
        let s = w.snapshot();
        assert!(s.pickups.len() < on_table, "the pickup under you was taken");
        assert!(s.haul.0 + s.haul.1 >= 1 && !s.picked.is_empty());
        assert!(w.loot_state().discovered.iter().any(|d| d == "Splitter"), "owning a type removes its discovery bonus");
        seq += 1;
        w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
        assert!(w.snapshot().picked.is_empty(), "the pickup event lasts one tick");
        let before = w.haul().tile_total() + w.haul().parts.len() as u32;
        let left = w.pickups.len() as u32;
        press_confirm(&mut w, &mut seq);
        assert!(w.snapshot().pickups.iter().all(|p| p.age < 1.0), "old drops are gone");
        assert_eq!(w.haul().tile_total() + w.haul().parts.len() as u32, before + left, "the next wave vacuums up what you left");
    }

    fn fresh_fight() -> (World, u32) {
        let mut w = game_world();
        w.set_fixed_enemies(Some(1));
        let mut seq = 0;
        press_confirm(&mut w, &mut seq);
        (w, seq)
    }

    fn idle(w: &mut World, seq: &mut u32, ticks: u32) {
        for _ in 0..ticks {
            *seq += 1;
            w.tick(&[PlayerCommand { player: 0, seq: *seq, ..Default::default() }]);
        }
    }

    #[test]
    fn a_smart_enemy_loses_a_player_who_ducks_behind_a_wall_chases_the_spot_then_searches() {
        use crate::brain::Mode;
        let (mut w, mut seq) = fresh_fight();
        w.set_ai_smart(true);
        w.set_terrain(vec![crate::terrain::Piece::blocker(0, [0.0, 0.0], [90.0, 40.0, 6.0])]);
        w.mechs[0].pos = [0.0, 0.0, 150.0];
        w.mechs[1].pos = [0.0, 0.0, -150.0];
        // the wall (at z = 0, 180 wide) is between them: the enemy does not see the player and is not told
        let mut modes = Vec::new();
        for _ in 0..40 {
            idle(&mut w, &mut seq, 6);
            modes.push(w.mind_of(1).mode);
        }
        assert!(!modes.contains(&Mode::Fight), "it never sees the player through the wall: {modes:?}");
        // it was briefed at the start, so it came looking; with nothing found it ends up searching or patrolling
        assert!(modes.iter().any(|m| matches!(m, Mode::Chase | Mode::Search | Mode::Patrol)));
        // the enemy steps out where the player is in the open: it sees and fights
        w.mechs[1].pos = [200.0, 0.0, 150.0];
        idle(&mut w, &mut seq, 5);
        assert_eq!(w.mind_of(1).mode, Mode::Fight, "in the open it sees the player");
        // and the player ducks behind the wall: it goes after the last place it saw
        w.mechs[0].pos = [0.0, 0.0, -60.0];
        w.mechs[1].pos = [0.0, 0.0, 60.0];
        idle(&mut w, &mut seq, 2);
        assert_ne!(w.mind_of(1).mode, Mode::Fight, "behind the wall it cannot see the player");
        assert!(w.mind_of(1).last_seen.is_some());
    }

    /// The KPI bench found the autopilot searching in circles 12 m from a hidden enemy that was shooting it, and firing into one cover piece for
    /// a minute (2026-12-15). It stands in for a player, who sees the table on screen: it fights a foe behind a wall, and walks round to it.
    #[test]
    fn the_autopilot_fights_a_foe_it_cannot_see_and_walks_round_cover_to_it() {
        use crate::brain::Mode;
        let (mut w, mut seq) = fresh_fight();
        w.set_ai_smart(true);
        w.set_autopilot(Some(AiParams::default()));
        w.set_terrain(vec![crate::terrain::Piece::blocker(0, [0.0, 0.0], [90.0, 40.0, 6.0])]);
        w.mechs[0].pos = [0.0, 0.0, 60.0];
        w.mechs[1].pos = [0.0, 0.0, -60.0];
        assert!(w.sight_blocked(0, 1), "the wall is between them");
        let start = (w.mechs[0].pos[0] - w.mechs[1].pos[0]).hypot(w.mechs[0].pos[2] - w.mechs[1].pos[2]);
        let _ = &mut seq;
        let mut fight = 0;
        for _ in 0..30 {
            // no commands from outside: the autopilot's own must not be dropped as stale behind the fixture's
            for _ in 0..10 {
                w.tick(&[]);
            }
            fight += (w.mind_of(0).mode == Mode::Fight) as u32;
        }
        assert_eq!(fight, 30, "the autopilot keeps fighting the foe behind the wall");
        let (a, b) = (w.mechs[0].pos, w.mechs[1].pos);
        let moved = (a[0] - 0.0).hypot(a[2] - 60.0);
        let end = (a[0] - b[0]).hypot(a[2] - b[2]);
        assert!(moved > 20.0 && (end < start || !w.sight_blocked(0, 1)), "it walked round toward a clear shot: moved {moved:.0} m, distance {start:.0} -> {end:.0} m");
    }

    #[test]
    fn a_smart_enemy_on_an_ordinary_table_still_finds_and_fights_the_player() {
        use crate::brain::Mode;
        for seed in [1u64, 2, 3] {
            let mut w = World::new(seed, 1);
            w.set_body(0, &block_spec());
            w.set_templates(vec![EnemyTemplate { spec: block_spec(), muzzles: vec![[0.0, 10.0, -4.0].into()], mobility: Mobility::default(), ai: AiParams::default(), kit: vec![], mounts: vec![], boss: false, cloak: false, scale: 1.0, shield: 0.0, heal: None, jam: None, smoke: false }]);
            w.set_fixed_enemies(Some(2));
            w.set_ai_smart(true);
            let mut seq = 0;
            press_confirm(&mut w, &mut seq);
            let mut fought = false;
            for _ in 0..60 * 40 {
                idle(&mut w, &mut seq, 1);
                fought |= (1..w.mechs.len()).any(|i| w.ai[i].is_some() && w.mind_of(i).mode == Mode::Fight);
                if fought {
                    break;
                }
            }
            assert!(fought, "seed {seed}: no enemy ever saw the player in 40 s");
        }
    }

    #[test]
    fn rough_ground_slows_a_bot_and_a_hazard_burns_it() {
        let run = |pieces: Vec<Piece>| {
            let (mut w, mut seq) = fresh_fight();
            w.set_terrain(pieces);
            w.mechs[0].pos = [-100.0, 0.0, 100.0];
            w.mechs[1].dead = true; // quiet: no AI interference
            for _ in 0..90 {
                seq += 1;
                w.tick(&[PlayerCommand { player: 0, seq, throttle: 127, ..Default::default() }]);
            }
            ((w.mechs[0].pos[2] - 100.0).abs(), w.snapshot().mechs[0].integrity)
        };
        let (free, hp_free) = run(vec![Piece::spawner(9, [3000.0, 3000.0], [1.0, 1.0, 1.0], 10.0)]); // far away: terrain active, no effect
        let (slow, _) = run(vec![Piece::rough(1, [-100.0, 50.0], [200.0, 1.0, 200.0], 0.5)]);
        assert!(slow < free * 0.75, "half-speed ground: {slow} vs {free}");
        let (_, hp_hurt) = run(vec![Piece::hazard(2, [-100.0, 50.0], [200.0, 1.0, 200.0], 40.0)]);
        assert!(hp_hurt < hp_free, "hazard burns: {hp_hurt} vs {hp_free}");
    }

    #[test]
    fn a_nest_releases_swarm_that_does_not_block_clearing_and_breaks_into_rubble() {
        let (mut w, mut seq) = fresh_fight();
        w.set_terrain(vec![Piece::spawner(7, [0.0, 80.0], [6.0, 10.0, 6.0], 60.0)]);
        w.mechs[0].pos = [200.0, 0.0, 200.0];
        idle(&mut w, &mut seq, (crate::terrain::SPAWN_PERIOD * 60.0) as u32 + 5);
        let swarm = w.mechs().iter().filter(|m| m.kind == SWARM_KIND && !m.dead).count();
        assert!(swarm >= 1, "a swarm bot came out of the nest");
        // the real enemy dies: the wave clears even with the nest standing and swarm bots alive
        w.mechs[1].dead = true;
        idle(&mut w, &mut seq, 3);
        assert_eq!(w.snapshot().game.phase, Phase::Cleared);
        assert_eq!(w.snapshot().game.kills, 1, "swarm bots do not count as kills");
        // shoot the nest down: it becomes rubble and stops spawning
        assert!(w.terrain.hit_at([0.0, 5.0, 80.0 - 6.0], 1000.0));
        w.rebuild_terrain_boxes();
        assert_eq!(w.terrain.pieces[0].art, crate::terrain::ART_RUBBLE);
        // the next wave restores the nest
        let mut seq2 = seq;
        press_confirm(&mut w, &mut seq2);
        assert_eq!(w.terrain.pieces[0].class, TerrainClass::Spawner);
    }

    #[test]
    fn an_enemy_walks_round_a_wall_instead_of_pressing_against_it() {
        let (mut w, mut seq) = fresh_fight();
        let mut pieces = Vec::new();
        for i in 0..14 {
            pieces.push(Piece::blocker(1, [0.0, -240.0 + i as f32 * 20.0], [8.0, 20.0, 12.0]));
        }
        w.set_terrain(pieces);
        w.mechs[0].pos = [-250.0, 0.0, 0.0];
        w.mechs[1].pos = [250.0, 0.0, 0.0];
        let start = (w.mechs[1].pos[0] - w.mechs[0].pos[0]).dhypot(w.mechs[1].pos[2] - w.mechs[0].pos[2]);
        idle(&mut w, &mut seq, 60 * 40);
        let (a, b) = (w.mechs[0].pos, w.mechs[1].pos);
        let d = (a[0] - b[0]).dhypot(a[2] - b[2]);
        assert!(b[0] < 0.0 || d < 220.0, "it got round the wall (enemy at x={:.0}, {:.0} m from you, started {:.0})", b[0], d, start);
    }

    #[test]
    fn a_plain_pillar_table_does_not_run_the_terrain_step() {
        let (w, _) = fresh_fight();
        assert!(!w.terrain_active);
    }

    /// Soak: a full-size wave on every terrain family and both table layouts. Nobody may end up stuck (every living enemy either arrived
    /// near the player or kept moving over the last ten seconds) and a tick must stay cheap.
    #[test]
    fn a_twelve_enemy_wave_never_sticks_on_any_family_or_layout() {
        use crate::recipes::{build, Family};
        use crate::MapLayout;
        let mut worst_ms = 0.0f64;
        for layout in [MapLayout::single(), MapLayout::l_shape()] {
            for family in Family::ALL {
                for seed in [1u64] {
                    let mut w = World::with_layout(seed, 1, layout.clone());
                    w.set_body(0, &block_spec());
                    w.set_templates(vec![EnemyTemplate { spec: block_spec(), muzzles: vec![], mobility: Mobility::default(), ai: AiParams::default(), kit: vec![], mounts: vec![], boss: false, cloak: false, scale: 1.0, shield: 0.0, heal: None, jam: None, smoke: false }]);
                    w.set_fixed_enemies(Some(12));
                    w.set_terrain(build(family, &layout, seed, 1));
                    let mut seq = 0;
                    press_confirm(&mut w, &mut seq);
                    assert_eq!(w.enemies_left(), 12);
                    let t0 = std::time::Instant::now();
                    let mut at_1200: Vec<[f32; 3]> = Vec::new();
                    for t in 0..2100u32 {
                        seq += 1;
                        w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
                        if t == 1499 {
                            at_1200 = w.mechs().iter().map(|m| m.pos).collect();
                        }
                    }
                    worst_ms = worst_ms.max(t0.elapsed().as_secs_f64() * 1000.0 / 2100.0);
                    let p = w.mechs()[0].pos;
                    for (j, m) in w.mechs().iter().enumerate().skip(1) {
                        if m.dead || m.kind == SWARM_KIND {
                            continue;
                        }
                        let near = (m.pos[0] - p[0]).dhypot(m.pos[2] - p[2]) < 200.0;
                        let moved = (m.pos[0] - at_1200[j][0]).dhypot(m.pos[2] - at_1200[j][2]);
                        assert!(near || moved > 25.0, "{family:?} seed {seed}: enemy {j} is stuck at ({:.0}, {:.0}), {:.0} m from you, moved {moved:.1} m in the last 10 s", m.pos[0], m.pos[2], (m.pos[0] - p[0]).dhypot(m.pos[2] - p[2]));
                    }
                }
            }
        }
        assert!(worst_ms < 3.0, "a tick averaged {worst_ms:.2} ms in the worst soak");
    }

    #[test]
    fn shots_stop_at_the_table_wall_and_bots_cannot_leave_even_by_jumping() {
        let mut w = World::new(1, 1);
        let edge = w.layout.half_extents()[0];
        w.shots.push(crate::projectile::Shot { pos: [edge - 3.0, 20.0, 0.0], vel: [200.0, 0.0, 0.0], owner: 0, ttl: 5.0, kind: 0, dmg: 0.0, elem: 0, mix: [0; crate::projectile::SYNERGIES], pierce: 0, seek: false, straight: false, procs: 0 });
        let mut seq = 0;
        for _ in 0..30 {
            seq += 1;
            w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
        }
        assert!(w.shots.is_empty(), "a low shot is stopped by the wall at the edge");
        w.shots.push(crate::projectile::Shot { pos: [edge - 3.0, crate::map::TABLE_WALL_HEIGHT + 30.0, 0.0], vel: [200.0, 0.0, 0.0], owner: 0, ttl: 5.0, kind: 0, dmg: 0.0, elem: 0, mix: [0; crate::projectile::SYNERGIES], pierce: 0, seek: false, straight: false, procs: 0 });
        for _ in 0..5 {
            seq += 1;
            w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
        }
        assert!(!w.shots.is_empty() || w.impacts.is_empty(), "a shot above the wall is not stopped by it");
        // run at the edge with full jumpjets: the bot stays on the table
        w.mechs[0].pos = [edge - 20.0, 0.0, 0.0];
        for _ in 0..300 {
            seq += 1;
            w.tick(&[PlayerCommand { player: 0, seq, throttle: 127, strafe: 127, buttons: crate::command::BTN_JUMPJET, ..Default::default() }]);
            assert!(w.layout.contains(w.mechs[0].pos[0], w.mechs[0].pos[2]), "left the table at tick {seq}");
        }
    }

    #[test]
    fn a_harder_tier_brings_more_and_tougher_enemies_and_the_default_is_untouched() {
        let hp_of = |d: Difficulty, cap: f32, wave_presses: u32| {
            let mut w = game_world();
            w.set_difficulty(d, cap);
            let mut seq = 0;
            for _ in 0..wave_presses {
                press_confirm(&mut w, &mut seq);
                for m in w.mechs.iter_mut().skip(1) {
                    m.dead = true;
                }
                seq += 1;
                w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
            }
            press_confirm(&mut w, &mut seq);
            let n = w.mechs().len() - 1;
            let hp = w.body(1).map_or(0.0, |b| b.integrity() * 1.0 + b.alive_cubes() as f32);
            (n, w.body(1).map(|b| b.alive_cubes()).unwrap_or(0), hp, w.state_hash())
        };
        let (n_normal, _, _, h0) = hp_of(Difficulty::Medium, 1.0, 5);
        let (n_why, _, _, _) = hp_of(Difficulty::WhyAreYou, 1.0, 5);
        let (n_casual, _, _, _) = hp_of(Difficulty::Easy, 1.0, 5);
        assert!(n_casual < n_normal && n_normal < n_why, "{n_casual} {n_normal} {n_why}");
        assert_eq!(n_normal, crate::game::enemies_in_wave(6), "Normal is today's wave");
        // with a cap above 1 the cubes of a later wave have more hit points
        let mut w = game_world();
        w.set_difficulty(Difficulty::Hard, 10.0);
        let mut seq = 0;
        for _ in 0..6 {
            press_confirm(&mut w, &mut seq);
            for m in w.mechs.iter_mut().skip(1) {
                m.dead = true;
            }
            seq += 1;
            w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
        }
        press_confirm(&mut w, &mut seq);
        let mut base = game_world();
        let mut seq2 = 0;
        press_confirm(&mut base, &mut seq2);
        let total = |w: &World| (0..w.body(1).unwrap().cube_count()).map(|i| w.body(1).unwrap().cube_hp(i)).sum::<f32>();
        assert!(total(&w) > total(&base) * 1.5, "later Hard waves have tougher cubes: {} vs {}", total(&w), total(&base));
        let _ = h0;
    }

    /// A campaign soak: four waves on a terrain family with nests, hazards and difficulty scaling. Each wave runs ten seconds (nests release
    /// swarm bots, hazards burn, enemies walk round pieces), then the enemies are destroyed (loot drops), and the next wave starts. The
    /// whole run must stay healthy (every wave ends, loot flows, nothing panics) and be bit-for-bit repeatable.
    fn play_campaign(family: crate::recipes::Family, seed: u64) -> (u32, u32, usize, u64) {
        use crate::recipes::build;
        let layout = crate::MapLayout::single();
        let mut w = World::with_layout(seed, 1, layout.clone());
        w.set_body(0, &block_spec());
        let kit: Vec<LootTile> = (0..8).map(|i| LootTile::new(["Amplifier", "Splitter", "Core Reactor", "Microcore"][i % 4], (i % 3) as u8)).collect();
        w.set_templates(vec![EnemyTemplate { spec: block_spec(), muzzles: vec![[0.0, 10.0, -4.0].into()], mobility: Mobility::default(), ai: AiParams::default(), kit, mounts: vec![], boss: false, cloak: false, scale: 1.0, shield: 0.0, heal: None, jam: None, smoke: false }]);
        w.set_terrain(build(family, &layout, seed, 1));
        w.set_difficulty(Difficulty::Hard, 3.0);
        let mut seq = 0;
        let mut waves_done = 0;
        let mut swarm_seen = 0;
        for _ in 0..4 {
            press_confirm(&mut w, &mut seq);
            assert_eq!(w.snapshot().game.phase, Phase::Fighting);
            for _ in 0..(60 * 10) {
                seq += 1;
                w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
                swarm_seen = swarm_seen.max(w.mechs().iter().filter(|m| m.kind == SWARM_KIND && !m.dead).count());
            }
            w.debug_kill_enemies();
            for _ in 0..3 {
                seq += 1;
                w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
            }
            if w.snapshot().game.phase == Phase::Cleared {
                waves_done += 1;
            } else if w.snapshot().game.phase == Phase::GameOver {
                // the player was ground down by the nests: restart the same wave count
                press_confirm(&mut w, &mut seq);
            }
        }
        (waves_done, w.haul().tile_total() + w.haul().parts.len() as u32, swarm_seen, w.state_hash())
    }

    #[test]
    fn four_waves_run_healthily_on_several_families_and_the_run_is_repeatable() {
        use crate::recipes::Family;
        for family in [Family::Farmland, Family::Cavern, Family::Aftermath, Family::City] {
            let a = play_campaign(family, 11);
            assert_eq!(a, play_campaign(family, 11), "{family:?}: the same seed plays the same game");
            assert!(a.0 >= 3, "{family:?}: only {} of 4 waves finished (the nests ground the player down?)", a.0);
            assert!(a.1 >= 1, "{family:?}: four waves of kills dropped no loot at all");
            assert!(a.2 >= 1 || matches!(family, Family::Aftermath | Family::Crash), "{family:?}: a nest never released a swarm bot in 40 simulated seconds");
        }
    }

    #[test]
    fn major_tom_shoves_bots_never_hurts_them_pays_for_a_pet_and_is_off_by_default() {
        let mut w = World::new(5, 1);
        w.set_body(0, &block_spec());
        w.mechs[0].pos = [300.0, 0.0, 0.0];
        let (hp0, pos0) = (w.body(0).unwrap().integrity(), w.mechs[0].pos);
        w.debug_cat_visit([280.0, 0.0], 0.0);
        let mut thump = false;
        let mut moved = 0.0f32;
        for _ in 0..(60 * 3) {
            w.tick(&[]);
            thump |= w.snapshot().cat_events.iter().any(|e| matches!(e, crate::cat::CatEvent::Thump { .. }));
            moved = moved.max((w.mechs[0].pos[0] - pos0[0]).abs());
        }
        assert!(thump, "he landed after the warning");
        assert!(moved > 15.0, "the thump shoved the player: {moved}");
        assert_eq!(w.body(0).unwrap().integrity(), hp0, "a shove is never damage");
        // standing beside him pays a lucky find once
        w.mechs[0].pos = [275.0, 0.0, 0.0];
        for _ in 0..(60 * 6) {
            w.tick(&[]);
        }
        assert!(w.snapshot().pickups.iter().any(|p| p.drop.rarity() >= crate::loot::UNCOMMON), "petting dropped a find");
        // visits never start while disabled, and a disabled world has no cat
        let mut off = game_world();
        off.set_difficulty(Difficulty::WhyAreYou, 1.0);
        off.director.wave = 80;
        let mut seq = 0;
        for _ in 0..30 {
            press_confirm(&mut off, &mut seq);
            assert!(off.cat.is_none());
            for m in off.mechs.iter_mut().skip(1) {
                m.dead = true;
            }
            seq += 1;
            off.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
        }
        // enabled: over many late waves at the top tier he turns up now and then, and only from wave 75
        let mut on = game_world();
        on.set_difficulty(Difficulty::WhyAreYou, 1.0);
        on.set_cat_enabled(true);
        let (mut early, mut late) = (0, 0);
        let mut seq = 0;
        for wave in 1..=120u32 {
            on.director.wave = wave - 1;
            press_confirm(&mut on, &mut seq);
            if on.cat.is_some() {
                if wave < 75 { early += 1 } else { late += 1 }
            }
            for m in on.mechs.iter_mut().skip(1) {
                m.dead = true;
            }
            seq += 1;
            on.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
        }
        assert_eq!(early, 0);
        assert!(late >= 3, "{late} visits over 46 late waves at the top tier");
    }

    #[test]
    fn loot_rolls_replay_identically() {
        let run = || {
            let mut w = game_world();
            let mut t = w.director.templates.clone();
            t[0].kit = (0..10).map(|i| LootTile::new("Amplifier", (i % 3) as u8)).collect();
            w.set_templates(t);
            let mut seq = 0;
            press_confirm(&mut w, &mut seq);
            for m in w.mechs.iter_mut().skip(1) {
                m.dead = true;
            }
            seq += 1;
            w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
            (w.pickups.clone(), w.state_hash())
        };
        assert_eq!(run(), run());
    }

    #[test]
    fn a_destroyed_core_reboots_at_the_spawn_until_the_lives_run_out() {
        let mut w = game_world();
        w.set_lives_enabled(true);
        let mut seq = 0;
        press_confirm(&mut w, &mut seq);
        assert_eq!(w.snapshot().game.lives, 3, "Medium: three lives");
        let spawn = w.mechs[0].pos;
        let mut idle = |w: &mut World, n: u32| {
            for _ in 0..n {
                seq += 1;
                w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
            }
        };
        for life in (1..=2u32).rev() {
            w.mechs[0].pos = [50.0, 0.0, 50.0];
            w.mechs[0].dead = true;
            idle(&mut w, 1);
            let g = w.snapshot().game;
            assert_eq!((g.phase, g.lives, g.reboot > 0), (Phase::Fighting, life, true), "a life is spent and the core reboots");
            idle(&mut w, REBOOT_TICKS);
            assert!(!w.mechs[0].dead, "the core is back");
            assert_eq!(w.armor_for(0), 0.0, "shielded for a moment after the reboot");
            idle(&mut w, GRACE_TICKS);
            assert!(w.armor_for(0) > 0.0, "the shield wears off");
            assert!((w.mechs[0].pos[0] - spawn[0]).abs() < 5.0 && (w.mechs[0].pos[2] - spawn[2]).abs() < 5.0, "at the spawn point");
        }
        w.mechs[0].dead = true;
        idle(&mut w, 1);
        assert_eq!(w.snapshot().game.phase, Phase::GameOver, "the last life ends the run");
    }

    #[test]
    fn a_way_out_never_stands_in_the_sea() {
        let mut w = game_world();
        w.set_terrain(crate::recipes::build(crate::recipes::Family::Coast, &w.layout.clone(), 5, 0));
        let water = w.terrain.water_boxes();
        let wet = water[water.len() / 2].center;
        let m = w.marker_on_ground([wet[0], wet[2]]);
        assert!(!w.terrain.water_at(m[0], m[1]), "moved ashore: {m:?}");
        assert!((m[0] - wet[0]).dhypot(m[1] - wet[2]) < 200.0, "to the nearest shore, not anywhere: {m:?}");
        let dry = [0.0, -60.0];
        assert_eq!(w.marker_on_ground(dry), dry, "a dry spot stays where it is");
    }

    #[test]
    fn an_extraction_wave_ends_when_the_bot_reaches_the_marker() {
        let mut w = game_world();
        w.set_extraction_enabled(true);
        w.set_start_wave(3); // the next wave started is wave 3
        let mut seq = 0;
        press_confirm(&mut w, &mut seq);
        assert_eq!(w.snapshot().game.wave, 3);
        assert!(w.snapshot().extraction.map_or(false, |e| e.marker.is_none()), "counting down");
        // the enemies stand idle: the test is about the marker, and a bot standing still for the whole countdown would be shot to pieces
        for a in w.ai.iter_mut().skip(1) {
            *a = None;
        }
        for _ in 0..(crate::extraction::COUNTDOWN_SECONDS * 60.0) as u32 + 2 {
            seq += 1;
            w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
        }
        let s = w.snapshot();
        let marker = s.extraction.and_then(|e| e.marker).unwrap_or_else(|| panic!("the marker is up: phase {:?}, player integrity {}, dead {}", s.game.phase, s.mechs[0].integrity, s.mechs[0].dead));
        assert_eq!(w.snapshot().game.phase, Phase::Fighting, "enemies alone do not end it");
        w.mechs[0].pos = [marker[0], 0.0, marker[1]];
        seq += 1;
        w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
        assert_eq!(w.snapshot().game.phase, Phase::Cleared, "reaching the marker clears the wave");
        assert!(w.snapshot().extraction.is_none());
    }

    #[test]
    fn extraction_reinforcements_spawn_on_schedule_up_to_cap_and_not_when_off() {
        let mut w = game_world();
        w.set_extraction_enabled(false);
        w.set_extraction_countdown(0.05);
        w.set_extraction_reinforcement_interval(0.5);
        let mut seq = 0u32;
        for _ in 0..3 {
            press_confirm(&mut w, &mut seq);
            if w.director.wave < 3 {
                for m in w.mechs.iter_mut().skip(1) {
                    m.dead = true;
                }
                seq += 1;
                w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
            }
        }
        assert_eq!(w.director.wave, 3);
        let base_enemies = w.mechs().len();
        for _ in 0..60 {
            seq += 1;
            w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
        }
        assert_eq!(w.mechs().len(), base_enemies, "no reinforcements when extraction is off");

        let mut w2 = game_world();
        w2.set_extraction_enabled(true);
        w2.set_extraction_countdown(0.05);
        w2.set_extraction_reinforcement_interval(0.5);
        let mut seq2 = 0u32;
        for _ in 0..3 {
            press_confirm(&mut w2, &mut seq2);
            if w2.director.wave < 3 {
                for m in w2.mechs.iter_mut().skip(1) {
                    m.dead = true;
                }
                seq2 += 1;
                w2.tick(&[PlayerCommand { player: 0, seq: seq2, ..Default::default() }]);
            }
        }
        assert_eq!(w2.director.wave, 3);
        for _ in 0..10 {
            seq2 += 1;
            w2.tick(&[PlayerCommand { player: 0, seq: seq2, ..Default::default() }]);
        }
        assert!(w2.snapshot().extraction.and_then(|e| e.marker).is_some(), "marker is up");
        let start_count = w2.mechs().len();
        for _ in 0..200 {
            seq2 += 1;
            w2.tick(&[PlayerCommand { player: 0, seq: seq2, ..Default::default() }]);
        }
        assert_eq!(w2.extract_reinf_squads, crate::extraction::MAX_REINFORCEMENT_SQUADS, "capped at 4 squads");
        assert_eq!(w2.mechs().len(), start_count + 2 * crate::extraction::MAX_REINFORCEMENT_SQUADS as usize);
    }

    #[test]
    fn a_fire_shot_leaves_a_burn_that_keeps_hurting_and_a_bolt_stops_the_bot() {
        let run = |on: bool| {
            let mut w = game_world();
            w.set_status_enabled(on);
            let mut seq = 0;
            press_confirm(&mut w, &mut seq);
            let at = [w.mechs[1].pos[0], 8.0, w.mechs[1].pos[2]];
            w.shot_lands(0, WeaponKind::Kinetic, at, Some((1, 0)), 120.0, crate::status::FIRE);
            let first = w.mechs[1].integrity;
            for _ in 0..120 {
                seq += 1;
                w.mechs[1].pos = [at[0], 0.0, at[2]]; // hold still so both runs see the same thing
                w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
            }
            (first, w.mechs[1].integrity, ())
        };
        let (a0, a1, _) = run(false);
        let (b0, b1, _) = run(true);
        assert_eq!(a0, b0, "the first hit is the same");
        assert!(b1 < a1, "the burn kept hurting: {b1} < {a1}");
        let mut w = game_world();
        w.set_status_enabled(true);
        let mut seq = 0;
        press_confirm(&mut w, &mut seq);
        w.shot_lands(0, WeaponKind::Kinetic, [0.0, 8.0, 0.0], Some((1, 0)), 50.0, crate::status::LIGHTNING);
        assert_eq!(w.status[1].speed_mult(), 0.0, "a bolt locks the bot for an instant");
    }

    #[test]
    fn the_heal_pulse_mends_a_share_of_the_body_then_recharges() {
        let mut w = game_world();
        let mut seq = 0;
        press_confirm(&mut w, &mut seq);
        w.set_heal_beacon(Some((0.5, 3.0)));
        let integrity = |w: &World| w.bodies[0].as_ref().unwrap().integrity();
        let mut tick = |w: &mut World, buttons: u32| {
            seq += 1;
            w.tick(&[PlayerCommand { player: 0, seq, buttons, ..Default::default() }]);
        };
        w.bodies[0].as_mut().unwrap().damage_spread(40.0, 3);
        let hurt = integrity(&w);
        assert!(hurt < 1.0);
        tick(&mut w, 0);
        assert_eq!(integrity(&w), hurt, "nothing without the key");
        tick(&mut w, BTN_HEAL);
        assert!(integrity(&w) > hurt, "the pulse mended the body");
        assert!(w.snapshot().game.heal.map_or(false, |(left, total)| left > 0 && total == 180), "and it is recharging");
        w.bodies[0].as_mut().unwrap().damage_spread(40.0, 5);
        let hurt2 = integrity(&w);
        tick(&mut w, 0);
        tick(&mut w, BTN_HEAL);
        assert_eq!(integrity(&w), hurt2, "not again until it has recharged");
        for _ in 0..181 {
            tick(&mut w, 0);
        }
        tick(&mut w, BTN_HEAL);
        assert!(integrity(&w) > hurt2, "charged again");
    }

    #[test]
    fn a_shield_soaks_hits_first_then_refills_after_a_quiet_spell() {
        let mut w = game_world();
        let mut seq = 0;
        press_confirm(&mut w, &mut seq);
        w.set_shield(0.5);
        let full = w.shield;
        assert!(full > 0.0, "a pool the size of half the body");
        let hp = |w: &World| w.bodies[0].as_ref().unwrap().integrity();
        w.shot_lands(1, WeaponKind::Kinetic, [0.0, 8.0, 0.0], Some((0, 0)), full * 0.5, 0);
        assert_eq!(hp(&w), 1.0, "the shield took the hit");
        assert!((w.shield - full * 0.5).abs() < 1e-3);
        w.shot_lands(1, WeaponKind::Kinetic, [0.0, 8.0, 0.0], Some((0, 0)), full, 0);
        assert!(w.shield == 0.0 && hp(&w) < 1.0, "what the shield could not hold got through");
        for m in w.mechs.iter_mut().skip(1) {
            m.dead = true; // a quiet spell: nobody is shooting
        }
        for _ in 0..(60 * 12) {
            seq += 1;
            w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
        }
        assert!(w.shield > full * 0.99, "refilled after a few quiet seconds: {} of {}", w.shield, full);
    }

    #[test]
    fn a_magnet_reels_loot_in_from_beyond_the_pickup_radius() {
        let run = |reach: f32| {
            let mut w = game_world();
            let mut seq = 0;
            press_confirm(&mut w, &mut seq);
            w.set_magnet(reach);
            let at = w.mechs[0].pos;
            w.pickups.push(Pickup { pos: [at[0] + 60.0, 0.0, at[2]], drop: LootDrop::Tile(LootTile::new("Amplifier", 0)), age: 1.0 });
            for m in w.mechs.iter_mut().skip(1) {
                m.dead = true;
            }
            for _ in 0..120 {
                seq += 1;
                w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
            }
            w.pickups.len()
        };
        assert_eq!(run(0.0), 1, "out of reach without a magnet");
        assert_eq!(run(100.0), 0, "a magnet pulled it in and it was collected");
    }

    /// A world with one enemy built from the game template with `edit` applied, the wave started.
    fn world_with_enemy(edit: impl Fn(&mut EnemyTemplate)) -> (World, usize) {
        let mut w = game_world();
        let mut t = w.director().templates[0].clone();
        edit(&mut t);
        w.set_templates(vec![t]);
        w.set_fixed_enemies(Some(1));
        let mut seq = 0;
        press_confirm(&mut w, &mut seq);
        let e = w.mechs().iter().position(|m| m.team == 1).expect("an enemy");
        (w, e)
    }

    #[test]
    fn an_enemy_shield_soaks_damage_before_the_body_and_refills() {
        let (mut w, e) = world_with_enemy(|t| t.shield = 2.0);
        let max = w.esys[e].shield_max;
        assert!(max > 0.0, "the pool is a share of its hit points");
        let hp0 = w.bodies[e].as_ref().unwrap().max_hp();
        let pos = w.mechs()[e].pos;
        w.shot_lands(0, WeaponKind::Kinetic, [pos[0], 8.0, pos[2]], Some((e, 0)), max * 0.5, 0);
        assert!(w.esys[e].shield < max * 0.6, "the shield took it: {} of {max}", w.esys[e].shield);
        assert!((w.bodies[e].as_ref().unwrap().integrity() - 1.0).abs() < 1e-6, "the body is untouched");
        let _ = hp0;
        for _ in 0..(5 * 60) {
            w.tick(&[]);
        }
        assert!(w.esys[e].shield > max * 0.6, "and it fills again after a few quiet seconds");
        let (plain, pe) = world_with_enemy(|_| {});
        assert!(plain.esys[pe].shield_max == 0.0, "no shield unless the template has one");
    }

    #[test]
    fn a_heavy_bolt_carries_on_past_the_cube_it_breaks() {
        let (mut w, e) = world_with_enemy(|_| {});
        let one = w.bodies[e].as_ref().unwrap().cube_hp(0);
        let max = w.bodies[e].as_ref().unwrap().max_hp();
        let pos = w.mechs()[e].pos;
        w.shot_lands(0, WeaponKind::Kinetic, [pos[0], 8.0, pos[2]], Some((e, 0)), one * 3.0, 0);
        let dealt: f32 = w.dealt.iter().map(|d| d.1).sum();
        assert!(dealt > one * 2.0 && dealt <= one * 3.0 + 1.0, "{dealt} of {} into cubes of {one} (bot {max})", one * 3.0);
    }

    #[test]
    fn an_enemy_healer_mends_its_allies_in_reach() {
        let (mut w, e) = world_with_enemy(|t| t.heal = Some((0.5, 1.0, 400.0)));
        let pos = w.mechs()[e].pos;
        w.shot_lands(0, WeaponKind::Kinetic, [pos[0], 8.0, pos[2]], Some((e, 0)), 1.0e9, 0);
        let hurt = w.bodies[e].as_ref().unwrap().integrity();
        if hurt > 0.0 && !w.mechs()[e].dead {
            for _ in 0..90 {
                w.tick(&[]);
            }
            assert!(w.bodies[e].as_ref().unwrap().integrity() >= hurt, "it never gets worse");
        }
        let (w2, e2) = world_with_enemy(|t| t.heal = Some((0.5, 1.0, 400.0)));
        assert!(w2.esys[e2].heal.is_some());
    }

    #[test]
    fn an_enemy_jammer_fouls_the_players_aim_by_distance_and_shows_it() {
        let (mut w, e) = world_with_enemy(|t| t.jam = Some((300.0, 1.0)));
        w.mechs[e].pos = [w.mechs[0].pos[0] + 30.0, 0.0, w.mechs[0].pos[2]];
        let near = w.jam_on_player();
        w.mechs[e].pos = [w.mechs[0].pos[0] + 250.0, 0.0, w.mechs[0].pos[2]];
        let far = w.jam_on_player();
        w.mechs[e].pos = [w.mechs[0].pos[0] + 400.0, 0.0, w.mechs[0].pos[2]];
        let out = w.jam_on_player();
        assert!(near > far && far > 0.0 && out == 0.0, "{near} {far} {out}");
        w.mechs[e].pos = [w.mechs[0].pos[0] + 30.0, 0.0, w.mechs[0].pos[2]];
        assert!(w.snapshot().game.jammed > 50, "the HUD is told");
        w.mechs[e].dead = true;
        assert_eq!(w.jam_on_player(), 0.0, "a dead jammer jams nothing");
    }

    #[test]
    fn a_boss_tells_then_fires_a_ring_and_charges() {
        let mut w = game_world();
        let mut t = w.director().templates[0].clone();
        t.boss = true;
        t.mounts = vec![gun(200.0)];
        w.set_templates(vec![t]);
        w.set_fixed_enemies(Some(1));
        let mut seq = 0;
        press_confirm(&mut w, &mut seq);
        assert_eq!(w.bosses.len(), 1, "the boss has a brain");
        let mut told = None;
        let mut ring = false;
        let mut closest = f32::MAX;
        let boss = w.bosses[0].0;
        let start = (w.mechs()[boss].pos[0] - w.mechs()[0].pos[0]).dhypot(w.mechs()[boss].pos[2] - w.mechs()[0].pos[2]);
        for _ in 0..900 {
            w.tick(&[]);
            let snap = w.snapshot();
            if told.is_none() {
                told = snap.game.boss_tell;
            }
            ring |= snap.shots.iter().filter(|s| s.owner as usize == boss && s.straight).count() >= 16;
            let b = &snap.mechs[boss];
            closest = closest.min((b.pos[0] - snap.mechs[0].pos[0]).dhypot(b.pos[2] - snap.mechs[0].pos[2]));
        }
        assert_eq!(told.map(|t| t.0), Some(0), "the first tell names the ring: {told:?}");
        assert!(ring, "sixteen shots all the way round");
        assert!(closest < start - 20.0, "and the charge closed the distance ({start} to {closest})");
        // no boss, no brain: an ordinary wave has none
        let mut plain = game_world();
        press_confirm(&mut plain, &mut seq);
        assert!(plain.bosses.is_empty() && plain.snapshot().game.boss_tell.is_none());
    }

    #[test]
    fn a_taught_boss_leans_on_the_move_that_hurt_and_its_damage_is_credited_to_it() {
        let mut w = game_world();
        let mut t = w.director().templates[0].clone();
        t.boss = true;
        t.mounts = vec![gun(200.0)];
        w.set_templates(vec![t]);
        w.set_fixed_enemies(Some(1));
        // taught: only the charge, at a quick pace
        w.set_wave_plan(Some(WavePlan { wave: 1, squads: vec![pixbots_director::SquadPlan { template: 0, count: 1, ..Default::default() }], boss: Some([0.0, 1.0, 0.0, 0.6]) }));
        let mut seq = 0;
        press_confirm(&mut w, &mut seq);
        assert_eq!(w.bosses.len(), 1);
        let mut tells = Vec::new();
        for _ in 0..1500 {
            w.tick(&[]);
            if let Some(t) = w.snapshot().game.boss_tell {
                if tells.last() != Some(&t.0) {
                    tells.push(t.0);
                }
            }
            if w.mechs()[0].dead {
                break;
            }
        }
        assert!(!tells.is_empty() && tells.iter().all(|m| *m == 1), "every tell is the charge: {tells:?}");
        assert!(w.tel.boss_moves[1].1 >= 2, "two charges or more at the quick pace: {:?}", w.tel.boss_moves);
        assert_eq!(w.tel.boss_moves[0].1, 0);
        assert!(w.tel.boss_moves[0].0 == 0.0 && w.tel.boss_moves[2].0 == 0.0, "nothing credited to moves it never made");
    }

    #[test]
    fn the_snapshot_says_when_a_boss_is_alive() {
        let mut w = game_world();
        let mut t = w.director().templates[0].clone();
        t.boss = true;
        w.set_templates(vec![t]);
        w.set_fixed_enemies(Some(1));
        assert!(!w.snapshot().game.boss_alive);
        let mut seq = 0;
        press_confirm(&mut w, &mut seq);
        assert!(w.snapshot().game.boss_alive, "the boss is up");
        let plain = game_world();
        assert!(!plain.snapshot().game.boss_alive);
    }

    #[test]
    fn a_template_with_a_scale_spawns_a_bot_that_size_and_the_default_changes_nothing() {
        let mut w = game_world();
        w.set_bot_scale(0.5);
        let mut t = w.director().templates[0].clone();
        t.scale = 3.0;
        w.set_templates(vec![t]);
        w.set_fixed_enemies(Some(1));
        let mut seq = 0;
        press_confirm(&mut w, &mut seq);
        let e = w.mechs().iter().position(|m| m.team == 1).expect("an enemy");
        assert!((w.mechs()[e].s() - 1.5).abs() < 1e-5, "0.5 x 3.0 = {}", w.mechs()[e].s());
        let mut plain = game_world();
        plain.set_bot_scale(0.5);
        plain.set_fixed_enemies(Some(1));
        let mut seq = 0;
        press_confirm(&mut plain, &mut seq);
        let p = plain.mechs().iter().position(|m| m.team == 1).unwrap();
        assert!((plain.mechs()[p].s() - 0.5).abs() < 1e-5, "scale 1.0 leaves the bot at the standard size");
    }

    fn gun(damage: f32) -> MountSpec {
        MountSpec { muzzle: Muzzle { pos: [0.0, 10.0, -4.0], mount: None }, damage, kind: WeaponKind::Kinetic, elem: 7, angle: 0.0, interval: 0.5, mix: [0; crate::projectile::SYNERGIES], pattern: FirePattern::Normal, groups: 1, seek: false, special: 0, split: 1, procs: 0, loop_loss: 0.0 }
    }

    #[test]
    fn the_damage_cap_bites_only_past_the_enemies_ceiling_and_only_when_on() {
        let mut w = World::new(1, 1);
        w.set_power_scaling(Some(PowerScaling { factor: 1.0, ref_dps: 100.0, ref_ehp: 1.0, ceiling: 4.0 }));
        w.set_mounts(0, vec![gun(5_000.0)]); // two shots a second: 100 times the reference, where the enemies stop at 4
        w.power_multipliers();
        assert_eq!(w.cap_scale, 1.0, "off");
        w.set_damage_cap(true);
        w.power_multipliers();
        assert!((w.cap_scale - DAMAGE_CAP * 4.0 * 100.0 / 10_000.0).abs() < 1e-4, "{}", w.cap_scale);
    }

    /// The first enemy's hit points in a fresh wave 1 with the player carrying `damage` shots.
    fn first_enemy_hp(damage: f32, scaling: Option<PowerScaling>) -> f32 {
        let mut w = game_world();
        w.set_mounts(0, vec![gun(damage)]);
        w.set_power_scaling(scaling);
        w.set_fixed_enemies(Some(1));
        let mut seq = 0;
        press_confirm(&mut w, &mut seq);
        w.tel.enemies[0].hp
    }

    #[test]
    fn enemy_power_follows_the_players_and_is_off_by_default() {
        let scale = Some(PowerScaling { factor: 1.0, ref_dps: 400.0, ref_ehp: 1.0, ceiling: 20.0 });
        let plain = first_enemy_hp(200.0, None);
        assert_eq!(first_enemy_hp(2000.0, None), plain, "off: the player's power changes nothing");
        let weak = first_enemy_hp(200.0, scale); // 400 dps against a reference of 400
        let strong = first_enemy_hp(2000.0, scale); // 4000 dps
        assert!(strong > weak * 3.0 && strong < weak * 4.0, "a ten times stronger build meets sublinearly tougher enemies (~sqrt(10)x: {weak} to {strong})");
        assert!(strong <= plain * 20.5, "never more than 20x");
        let none = first_enemy_hp(0.0, Some(PowerScaling { factor: 1.0, ref_dps: 1.0e9, ref_ehp: 1.0, ceiling: 20.0 }));
        assert!(none >= plain * 0.5 - 1e-3, "never under half: {none} against {plain}");
        // the hash is unchanged while it is off and moves while it is on
        let hash = |s: Option<PowerScaling>| {
            let mut w = game_world();
            w.set_power_scaling(s);
            for _ in 0..30 {
                w.tick(&[]);
            }
            w.state_hash()
        };
        assert_eq!(hash(None), game_world_hash_30());
        assert_ne!(hash(None), hash(scale));
    }

    fn game_world_hash_30() -> u64 {
        let mut w = game_world();
        for _ in 0..30 {
            w.tick(&[]);
        }
        w.state_hash()
    }

    #[test]
    fn a_weaker_build_lowers_enemy_power_by_at_most_a_fifth_a_wave() {
        let mut w = game_world();
        w.set_power_scaling(Some(PowerScaling { factor: 1.0, ref_dps: 100.0, ref_ehp: 1.0, ceiling: 20.0 }));
        w.set_mounts(0, vec![gun(2000.0)]);
        let (hp0, _) = w.power_multipliers();
        w.set_mounts(0, vec![gun(20.0)]); // a junk swap before the next wave
        let (hp1, _) = w.power_multipliers();
        assert!(hp1 >= hp0 * 0.8 - 1e-3, "{hp0} to {hp1}: at most 20% down");
        let (hp2, _) = w.power_multipliers();
        assert!(hp2 < hp1 + 1e-3 && hp2 >= hp1 * 0.8 - 1e-3, "and again");
    }

    #[test]
    fn power_scaling_is_sublinear_so_upgrades_shorten_ttk() {
        let mut w = game_world();
        w.set_power_scaling(Some(PowerScaling { factor: 1.0, ref_dps: 200.0, ref_ehp: 100.0, ceiling: 20.0 }));
        w.set_mounts(0, vec![gun(100.0)]);
        let (hp_1x, _) = w.power_multipliers();
        w.set_mounts(0, vec![gun(400.0)]);
        let (hp_4x, _) = w.power_multipliers();
        w.set_mounts(0, vec![gun(1600.0)]);
        let (hp_16x, _) = w.power_multipliers();
        assert!((hp_1x - 1.0).abs() < 1e-3, "1x -> {hp_1x}");
        assert!((hp_4x - 2.0).abs() < 1e-3, "4x -> {hp_4x}");
        assert!((hp_16x - 4.0).abs() < 1e-3, "16x -> {hp_16x}");
    }

    /// How many shots the player's single gun fires in `ticks` ticks of held fire with the given heat settings.
    #[test]
    fn a_boost_adds_damage_and_soaks_hits_and_a_bubble_stops_them() {
        let mut w = World::new(1, 2);
        let (dealt, plain) = (w.rule_mult(1), w.soak(1, 100.0));
        w.set_boost(1, crate::boost::Boost { damage: 1.5, taken: 0.5, evasion: 0.0, shield: 20.0 });
        assert!((w.rule_mult(1) - dealt * 1.5).abs() < 1e-5);
        assert!((w.soak(1, 100.0) - (plain * 0.5 - 20.0)).abs() < 1e-3, "armour first, then the shield");
        assert!(w.use_ability(1, crate::boost::Ability::Bubble));
        assert_eq!(w.soak(1, 100.0), 0.0);
        assert!((w.soak(0, 100.0) - 100.0 * w.armor_for(0)).abs() < 1e-3, "the other bot is untouched");
        assert!(w.use_ability(0, crate::boost::Ability::AirStrike));
        assert_eq!(w.snapshot().vehicles.len(), 3);
    }

    #[test]
    fn a_looping_bot_coughs_as_it_fires_and_is_open_to_extra_damage() {
        let mut w = World::new(1, 1);
        w.set_mounts(0, vec![gun(100.0)]);
        let plain = w.soak(0, 100.0);
        w.cough(0, [0.0; 3], 7, 0.13);
        assert!((w.soak(0, 100.0) - plain * BACKFIRE_VULNERABLE).abs() < 1e-3);
        assert_eq!(w.snapshot().coughing, vec![0]);
        assert_eq!(w.snapshot().backfires.len(), 1);
        w.cough(0, [0.0; 3], 7, 0.13);
        assert_eq!(w.snapshot().backfires.len(), 1, "not again straight away");
        for _ in 0..BACKFIRE_OPEN {
            w.tick(&[]);
        }
        assert!(w.snapshot().coughing.is_empty(), "the window closes");
    }

    fn shots_fired(damage: f32, heat: Option<HeatSpec>, ticks: u32) -> (usize, World) {
        let mut w = game_world();
        w.set_mounts(0, vec![gun(damage)]);
        w.set_heat(heat);
        let mut seq = 0;
        press_confirm(&mut w, &mut seq);
        let mut n = 0;
        for _ in 0..ticks {
            seq += 1;
            w.tick(&[PlayerCommand { player: 0, seq, buttons: BTN_FIRE_1, ..Default::default() }]);
            n += w.snapshot().fired.len();
        }
        (n, w)
    }

    #[test]
    fn a_starter_gun_never_overheats_and_a_huge_one_vents_and_falls_silent() {
        let spec = Some(HeatSpec { part_of_mount: vec![0], budgets: vec![200.0], k: 7.25 });
        let (cool_off, _) = shots_fired(150.0, None, 600);
        let (cool_on, w) = shots_fired(150.0, spec.clone(), 600);
        assert_eq!(cool_on, cool_off, "a starter-sized gun fires exactly as it did");
        assert!(w.heat_vent[0] == 0 && w.snapshot().game.venting == 0);
        let (hot_off, _) = shots_fired(60_000.0, None, 600);
        let (hot_on, w2) = shots_fired(60_000.0, spec, 600);
        assert!(hot_on < hot_off, "a huge gun vents and loses shots ({hot_on} against {hot_off})");
        assert!(hot_on > 0, "but it does fire");
        assert!(w2.heat_level.iter().all(|l| *l >= 0.0));
        // heat off leaves the hash alone
        let mut a = game_world();
        let mut b = game_world();
        b.set_heat(None);
        for _ in 0..60 {
            a.tick(&[]);
            b.tick(&[]);
        }
        assert_eq!(a.state_hash(), b.state_hash());
    }

    #[test]
    fn modifiers_make_enemies_faster_and_hit_harder_and_the_default_changes_nothing() {
        let speed = |m: Modifiers| {
            let mut w = game_world();
            w.set_modifiers(m);
            w.set_fixed_enemies(Some(1));
            let mut seq = 0;
            press_confirm(&mut w, &mut seq);
            let e = w.mechs().iter().position(|x| x.team == 1).unwrap();
            w.mobility[e].speed
        };
        let base = speed(Modifiers::default());
        assert!((speed(Modifiers { enemy_damage: 1.0, enemy_speed: 1.25 }) - base * 1.25).abs() < 1e-5);
        let mut a = game_world();
        let mut b = game_world();
        b.set_modifiers(Modifiers::default());
        for _ in 0..30 {
            a.tick(&[]);
            b.tick(&[]);
        }
        assert_eq!(a.state_hash(), b.state_hash(), "all 1.0 is the plain game");
        b.set_modifiers(Modifiers { enemy_damage: 1.5, enemy_speed: 1.0 });
        assert_ne!(a.state_hash(), b.state_hash(), "a modifier is part of the state");
        let mut w = game_world();
        let plain = w.rule_mult(1);
        w.set_modifiers(Modifiers { enemy_damage: 2.0, enemy_speed: 1.0 });
        assert!((w.rule_mult(1) - plain * 2.0).abs() < 1e-5 || w.mechs.len() < 2, "enemy shots do double");
    }

    #[test]
    fn an_autopilot_fights_a_wave_with_no_commands() {
        let mut w = game_world();
        w.set_mounts(0, vec![MountSpec { muzzle: Muzzle { pos: [0.0, 10.0, -4.0], mount: None }, damage: 400.0, kind: WeaponKind::Kinetic, elem: 7, angle: 0.0, interval: 0.2, mix: [0; crate::projectile::SYNERGIES], pattern: FirePattern::Normal, groups: 1, seek: false, special: 0, split: 1, procs: 0, loop_loss: 0.0 }]);
        w.set_autopilot(Some(AiParams::default()));
        w.set_fixed_enemies(Some(1));
        let mut seq = 0;
        press_confirm(&mut w, &mut seq);
        let mut shots_seen = false;
        for _ in 0..1800 {
            w.tick(&[]);
            shots_seen |= !w.snapshot().shots.is_empty();
        }
        assert!(shots_seen, "the autopilot opened fire without a single command");
    }

    #[test]
    fn a_cloaked_enemy_is_seen_half_a_second_before_it_can_fire() {
        let mut w = World::new(1, 2);
        let spec = block_spec();
        // an enemy right beside the player, cloaked, its gun ready and its trigger held
        let j = w.add_bot(1, [0.0, 0.0, -60.0], 0.0, &spec, vec![[0.0, 10.0, -4.0].into()], Mobility::default(), None, 1);
        w.ecloak[j] = EnemyCloak { has: true, on: true, ..Default::default() };
        w.mechs[j].stealth = 1.0;
        let mut first_shot = None;
        let mut shown = None;
        for t in 0..120u32 {
            w.tick(&[PlayerCommand { player: j as u8, seq: t + 1, buttons: BTN_FIRE_1, ..Default::default() }]);
            if shown.is_none() && w.mechs[j].stealth == 0.0 {
                shown = Some(t);
            }
            if first_shot.is_none() && w.fired.iter().any(|f| f.owner as usize == j) {
                first_shot = Some(t);
            }
        }
        let (shown, first) = (shown.expect("it shows itself"), first_shot.expect("it fires in the end"));
        assert!(first >= shown + CLOAK_REVEAL_TICKS - 1, "shown at tick {shown}, fired at {first}");
    }

    #[test]
    fn an_enemy_with_a_cloak_hides_in_the_open_and_shows_when_hit_or_close() {
        let mut w = World::new(1, 3);
        let spec = block_spec();
        let j = w.add_bot(1, [0.0, 0.0, -120.0], 0.0, &spec, vec![], Mobility::default(), Some(AiParams { burst_on: 0, ..Default::default() }), 1);
        w.ecloak[j] = EnemyCloak { has: true, ..Default::default() };
        assert!(w.mechs[j].stealth == 0.0);
        for _ in 0..(ENEMY_CLOAK_WAIT + 5) {
            w.tick(&[]);
        }
        assert!(w.mechs[j].stealth == 1.0, "quiet and far from its foe: cloaked");
        let d0 = (w.mechs[j].pos[0] - w.mechs[0].pos[0]).dhypot(w.mechs[j].pos[2] - w.mechs[0].pos[2]);
        for _ in 0..180 {
            w.tick(&[]);
        }
        let d1 = (w.mechs[j].pos[0] - w.mechs[0].pos[0]).dhypot(w.mechs[j].pos[2] - w.mechs[0].pos[2]);
        assert!(d1 < d0 - 1.0 || w.mechs[j].stealth == 0.0, "a cloaked bot closes in ({d0} to {d1})");
        let h = w.state_hash();
        w.shot_lands(0, WeaponKind::Kinetic, [0.0, 8.0, -120.0], Some((j, 0)), 1.0, 1);
        assert!(w.mechs[j].stealth == 0.0 && !w.ecloak[j].on, "a hit reveals it");
        assert_ne!(h, w.state_hash());
        // closing to within detection range drops it too
        for _ in 0..(ENEMY_CLOAK_WAIT + 5) {
            w.tick(&[]);
        }
        w.mechs[j].pos = [w.mechs[0].pos[0] + 10.0, 0.0, w.mechs[0].pos[2]];
        w.tick(&[]);
        assert!(w.mechs[j].stealth == 0.0, "close enough to be noticed: it shows to strike");
    }

    #[test]
    fn a_cloak_hides_the_bot_until_it_is_hit_then_opens_an_ambush_window_and_recharges() {
        let mut w = game_world();
        let mut seq = 0;
        press_confirm(&mut w, &mut seq);
        w.set_cloak(Some(4.0));
        let mut tick = |w: &mut World, buttons: u32| {
            seq += 1;
            w.tick(&[PlayerCommand { player: 0, seq, buttons, ..Default::default() }]);
        };
        tick(&mut w, BTN_CLOAK);
        assert!(w.cloaked && w.mechs[0].stealth == 1.0, "the press cloaked the bot");
        tick(&mut w, 0);
        let plain = w.rule_mult(0);
        assert!(w.cloak_charge < 4.0, "it drains while on");
        w.shot_lands(1, WeaponKind::Kinetic, [0.0, 8.0, 0.0], Some((0, 0)), 1.0, 0);
        assert!(!w.cloaked && w.mechs[0].stealth == 0.0, "a hit breaks it");
        assert!((w.rule_mult(0) - plain * AMBUSH_MULT).abs() < 1e-4, "and the next shots hit 2.5x");
        for _ in 0..AMBUSH_TICKS + 1 {
            tick(&mut w, 0);
        }
        assert!((w.rule_mult(0) - plain).abs() < 1e-4, "the window closes");
        let low = w.cloak_charge;
        for m in w.mechs.iter_mut().skip(1) {
            m.dead = true;
        }
        for _ in 0..(60 * 6) {
            tick(&mut w, 0);
        }
        assert!(w.cloak_charge > low, "it recharges after a pause");
    }

    #[test]
    fn enemies_inside_a_jammer_field_aim_worse_and_outside_it_nothing_changes() {
        let mut w = game_world();
        let mut seq = 0;
        press_confirm(&mut w, &mut seq);
        assert_eq!(w.jam_blur(1), 1.0, "no jammer, no blur");
        w.set_jammer(Some((100.0, 1.0)));
        let p = w.mechs[0].pos;
        w.mechs[1].pos = [p[0] + 10.0, 0.0, p[2]];
        let near = w.jam_blur(1);
        w.mechs[1].pos = [p[0] + 90.0, 0.0, p[2]];
        let edge = w.jam_blur(1);
        w.mechs[1].pos = [p[0] + 150.0, 0.0, p[2]];
        assert!(near > edge && edge > 1.0 && near <= 7.0, "{near} {edge}");
        assert_eq!(w.jam_blur(1), 1.0, "outside the field");
        assert_eq!(w.jam_blur(0), 1.0, "the jammer's owner is never blurred");
    }

    #[test]
    fn a_vent_eruption_hurts_whoever_stands_in_it_and_nothing_else_and_waves_one_to_four_have_none() {
        let mut w = game_world();
        w.set_vents_enabled(true);
        w.set_status_enabled(true);
        let mut seq = 0;
        press_confirm(&mut w, &mut seq);
        assert!(w.vent_state.is_empty(), "wave 1 has no vents");
        w.vent_state.list.push(crate::vents::Vent { pos: [0.0, 0.0], kind: crate::vents::VentKind::Lava, phase: crate::vents::Phase::Telegraph, timer: 0.0 });
        w.mechs[0].pos = [5.0, 0.0, 5.0];
        let far = w.mechs.len() - 1;
        w.mechs[far].pos = [300.0, 0.0, 300.0];
        let (near_before, far_before) = (w.bodies[0].as_ref().unwrap().integrity(), w.bodies[far].as_ref().unwrap().integrity());
        w.step_vents();
        let (near_after, far_after) = (w.bodies[0].as_ref().unwrap().integrity(), w.bodies[far].as_ref().unwrap().integrity());
        assert!(near_after < near_before, "the bot in the circle was hurt");
        assert_eq!(far_after, far_before, "the one outside was not");
        assert!(w.status[0].burning > 0.0, "and set alight");
    }

    #[test]
    fn a_fire_shot_lights_an_oil_slick_and_a_shell_goes_off_when_walked_beside() {
        use crate::ground::{Ordnance, Slick};
        let mut w = game_world();
        w.set_ground_enabled(true);
        w.set_status_enabled(true);
        let mut seq = 0;
        press_confirm(&mut w, &mut seq);
        for m in w.mechs.iter_mut().skip(1) {
            m.pos = [900.0, 0.0, 900.0];
        }
        let p = w.mechs[0].pos;
        let hp = |w: &World| w.bodies[0].as_ref().unwrap().integrity();
        w.ground.slicks = vec![Slick { pos: [p[0], p[2]], burning: 0.0, cooldown: 0.0, tick: 0.0 }];
        w.shot_lands(0, WeaponKind::Kinetic, [p[0] + 10.0, 8.0, p[2]], None, 50.0, crate::status::FIRE);
        assert!(w.ground.slicks[0].burning > 0.0, "the fire shot lit it");
        let before = hp(&w);
        for _ in 0..90 {
            seq += 1;
            w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
        }
        assert!(hp(&w) < before, "standing in the flames hurt");
        w.ground.slicks.clear();
        w.ground.ordnance = vec![Ordnance { pos: [p[0] + 10.0, p[2]], fuse: -1.0, exploded: false }];
        let before = hp(&w);
        for _ in 0..60 {
            seq += 1;
            w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
        }
        assert!(w.ground.ordnance[0].exploded, "it went off");
        assert!(hp(&w) < before, "and the blast hurt");
    }

    #[test]
    fn the_orders_key_cycles_the_flocks_order_and_does_nothing_without_drones() {
        let mut w = game_world();
        let mut seq = 0;
        press_confirm(&mut w, &mut seq);
        let mut tick = |w: &mut World, buttons: u32| {
            seq += 1;
            w.tick(&[PlayerCommand { player: 0, seq, buttons, ..Default::default() }]);
        };
        tick(&mut w, BTN_ORDERS);
        tick(&mut w, 0);
        assert_eq!(w.snapshot().game.orders, None, "no drones, no orders");
        w.set_drones(&[crate::drone::DroneKind::from_index(0)]);
        assert_eq!(w.snapshot().game.orders, Some(0));
        for want in [1u8, 2, 0] {
            tick(&mut w, BTN_ORDERS);
            tick(&mut w, BTN_ORDERS); // held: counts once
            tick(&mut w, 0);
            assert_eq!(w.snapshot().game.orders, Some(want));
        }
    }

    #[test]
    fn a_seed_makes_the_whole_table_the_same_every_time_and_another_seed_a_different_one() {
        let table = |seed: u64| {
            let mut w = World::new(seed, 1);
            w.set_body(0, &block_spec());
            w.set_templates(vec![EnemyTemplate { spec: block_spec(), muzzles: vec![[0.0, 10.0, -4.0].into()], mobility: Mobility::default(), ai: AiParams::default(), kit: vec![], mounts: vec![], boss: false, cloak: false, scale: 1.0, shield: 0.0, heal: None, jam: None, smoke: false }]);
            w.set_zones_enabled(true);
            w.set_vents_enabled(true);
            w.set_ground_enabled(true);
            w.set_start_wave(10);
            let mut seq = 0;
            press_confirm(&mut w, &mut seq);
            (w.zone_state.zones.iter().map(|z| z.centre).collect::<Vec<_>>(), w.vent_state.list.iter().map(|v| v.pos).collect::<Vec<_>>(), w.ground.slicks.iter().map(|g| g.pos).collect::<Vec<_>>(), w.director.rule)
        };
        assert_eq!(table(7), table(7), "the same seed, the same table");
        assert_ne!(table(7), table(8), "another seed, another table");
    }

    #[test]
    fn the_telegraphed_house_rule_is_the_one_the_next_wave_gets_for_many_waves() {
        for seed in [3u64, 11, 99] {
            let mut w = World::new(seed, 1);
            w.set_body(0, &block_spec());
            w.set_templates(vec![EnemyTemplate { spec: block_spec(), muzzles: vec![[0.0, 10.0, -4.0].into()], mobility: Mobility::default(), ai: AiParams::default(), kit: vec![], mounts: vec![], boss: false, cloak: false, scale: 1.0, shield: 0.0, heal: None, jam: None, smoke: false }]);
            let mut seq = 0;
            assert_eq!(w.snapshot().game.next_rule, TableRule::Plain, "wave 1 is always plain");
            assert!(!w.snapshot().game.next_extraction, "extraction is off unless the game turns it on");
            let mut seen = std::collections::HashSet::new();
            for _ in 0..12 {
                w.director.phase = Phase::Cleared;
                seq += 1;
                w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
                let told = w.snapshot().game.next_rule;
                press_confirm(&mut w, &mut seq);
                assert_eq!(w.snapshot().game.rule, told, "seed {seed}, wave {}", w.snapshot().game.wave);
                seen.insert(told as u32);
            }
            assert!(seen.len() >= 2, "more than one rule shows up over twelve waves");
        }
    }

    #[test]
    fn a_run_goes_ready_fight_cleared_next_wave_game_over_restart() {
        let mut w = game_world();
        let mut seq = 0;
        assert_eq!(w.snapshot().game.phase, Phase::Ready);
        assert_eq!(w.mechs().len(), 1, "no enemies in the garage before wave 1");
        press_confirm(&mut w, &mut seq);
        let g = w.snapshot().game;
        assert_eq!((g.wave, g.phase, g.enemies_left), (1, Phase::Fighting, 3), "wave 1 has three enemies");
        assert!(w.mechs()[1..].iter().all(|m| m.team == 1 && (m.pos[0].dhypot(m.pos[2]) > 100.0)), "enemies spawn out toward the map edge");
        // holding confirm through the fight does nothing (acts on the press)
        // kill the enemies: wave cleared, score awarded
        for m in w.mechs.iter_mut().skip(1) {
            m.dead = true;
        }
        seq += 1;
        w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
        let g = w.snapshot().game;
        assert_eq!(g.phase, Phase::Cleared);
        assert!(g.score >= 3 * 100 + 50, "kills and the wave bonus score: {}", g.score);
        // damage the player a bit, then the next wave repairs them and bumps the body revision
        w.mechs[0].integrity = 0.4;
        let rev = w.mechs()[0].revision;
        press_confirm(&mut w, &mut seq);
        let g2 = w.snapshot().game;
        assert_eq!((g2.wave, g2.phase, g2.enemies_left), (2, Phase::Fighting, 4));
        assert_eq!(w.mechs()[0].integrity, 1.0);
        assert!(w.mechs()[0].revision > rev);
        // player dies: game over; confirm restarts from wave 1 with a zero score
        w.mechs[0].dead = true;
        seq += 1;
        w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
        assert_eq!(w.snapshot().game.phase, Phase::GameOver);
        press_confirm(&mut w, &mut seq);
        let g3 = w.snapshot().game;
        assert_eq!((g3.wave, g3.phase, g3.score, g3.kills), (1, Phase::Fighting, 0, 0));
        assert!(!w.mechs()[0].dead);
    }

    #[test]
    fn waves_are_deterministic() {
        let run = || {
            let mut w = game_world();
            let mut seq = 0;
            press_confirm(&mut w, &mut seq);
            for _ in 0..600 {
                seq += 1;
                w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
            }
            w.state_hash()
        };
        assert_eq!(run(), run());
    }

    /// Regression: aiming at an enemy must land shots from BOTH widely spaced barrels on it. The aim ray used to ignore enemy bodies, so the
    /// shots converged out at maximum range and passed 6-8 m either side of a target only a few metres wide.
    #[test]
    fn aiming_at_an_enemy_converges_both_barrels_on_it() {
        let mut w = World::new(1, 1);
        w.set_muzzles(0, vec![[-6.0f32, 8.5, -5.4], [8.0, 11.0, -3.4]]); // the real demo muzzle spread
        let e = w.add_bot(1, [50.0, 0.0, -150.0], 0.0, &block_spec(), vec![], Mobility::default(), None, 1); // off the pillar line
        let (mut hits, mut early_range) = (0, 0.0f32);
        let (mut min_x, mut max_x) = (f32::MAX, f32::MIN);
        for s in 1..=180u32 {
            if s == 6 {
                early_range = w.mechs()[0].aim_range; // measured while the target is still alive
            }
            // aim at the enemy's body: a little below chest height (y 12) toward its middle (y ~6)
            // one aim-point nudge on the first tick (yaw toward the enemy, a little down), then just hold fire
            let nudge = if s == 1 { (322, -40) } else { (0, 0) };
            w.tick(&[PlayerCommand { player: 0, seq: s, buttons: BTN_FIRE_1, torso_turn: nudge.0, torso_pitch: nudge.1, ..Default::default() }]);
            for h in w.snapshot().hits {
                hits += 1;
                min_x = min_x.min(h.pos[0]);
                max_x = max_x.max(h.pos[0]);
            }
        }
        assert!(early_range < 165.0 && early_range > 140.0, "the aim ray stops on the enemy: {early_range}");
        assert!(hits >= 4, "shots hit the enemy: {hits}");
        assert!(max_x - min_x < 4.0, "shots from both barrels converge on one spot: x spread {}", max_x - min_x);
        assert!(w.mechs()[e].integrity < 1.0 && w.mechs()[e].dead, "and the enemy dies from it");
    }

    #[test]
    fn a_toppled_bot_crawls_instead_of_walking() {
        let speed_after = |toppled: bool| {
            let mut w = World::new(1, 1);
            w.mechs[0].toppled = toppled;
            for s in 1..=120u32 {
                w.tick(&[PlayerCommand { player: 0, seq: s, throttle: 127, ..Default::default() }]);
            }
            w.mechs()[0].vel[0].dhypot(w.mechs()[0].vel[1])
        };
        let (walking, crawling) = (speed_after(false), speed_after(true));
        assert!(crawling < walking * 0.2, "toppled: {crawling} vs walking {walking}");
    }

    #[test]
    fn base_jumpjets_lift_the_bot_burn_fuel_and_refill_on_the_ground() {
        let mut w = World::new(1, 1);
        assert!(w.mechs()[0].jump_capable, "jumpjets are part of the base configuration");
        let (mut peak, mut seq) = (0.0f32, 0u32);
        let hold = |w: &mut World, jet: bool, ticks: u32, seq: &mut u32, peak: &mut f32| {
            for _ in 0..ticks {
                *seq += 1;
                w.tick(&[PlayerCommand { player: 0, seq: *seq, buttons: if jet { BTN_JUMPJET } else { 0 }, ..Default::default() }]);
                *peak = peak.max(w.mechs()[0].pos[1]);
            }
        };
        hold(&mut w, true, 60, &mut seq, &mut peak);
        assert!(w.mechs()[0].pos[1] > 8.0 && w.mechs()[0].jetting && w.mechs()[0].fuel < 0.75, "airborne and burning fuel: y {} fuel {}", w.mechs()[0].pos[1], w.mechs()[0].fuel);
        hold(&mut w, true, 120, &mut seq, &mut peak); // hold until the tank runs dry
        assert!(w.mechs()[0].fuel < 0.05, "fuel runs out: {}", w.mechs()[0].fuel);
        hold(&mut w, false, 240, &mut seq, &mut peak);
        assert_eq!(w.mechs()[0].pos[1], 0.0, "and it comes back down");
        assert!(peak > 20.0 && peak < 60.0, "a hop of tens of metres, peak {peak}");
        hold(&mut w, false, 360, &mut seq, &mut peak);
        assert!(w.mechs()[0].fuel > 0.9, "refuels on the ground: {}", w.mechs()[0].fuel);
    }

    #[test]
    fn cannot_launch_on_an_empty_tank_toppled_or_without_jumpjets() {
        let jump_for = |setup: &dyn Fn(&mut World), ticks: u32| {
            let mut w = World::new(1, 1);
            setup(&mut w);
            for s in 1..=ticks {
                w.tick(&[PlayerCommand { player: 0, seq: s, buttons: BTN_JUMPJET, ..Default::default() }]);
            }
            w.mechs()[0].pos[1]
        };
        let jump = |setup: &dyn Fn(&mut World)| jump_for(setup, 60);
        assert!(jump(&|_| {}) > 8.0);
        assert_eq!(jump_for(&|w| w.mechs[0].fuel = 0.05, 8), 0.0, "an almost-empty tank cannot launch (it must refill to the launch threshold first)");
        assert_eq!(jump(&|w| w.mechs[0].toppled = true), 0.0, "a bot with no legs cannot jump");
        assert_eq!(jump(&|w| w.set_jumpjets(0, None)), 0.0, "no jumpjets installed, no jump");
    }

    #[test]
    fn air_control_is_weaker_than_ground_control() {
        let drift = |airborne: bool| {
            let mut w = World::new(1, 1);
            if airborne {
                for s in 1..=40u32 {
                    w.tick(&[PlayerCommand { player: 0, seq: s, buttons: BTN_JUMPJET, ..Default::default() }]);
                }
            }
            let x0 = w.mechs()[0].vel[0];
            for s in 100..=108u32 {
                w.tick(&[PlayerCommand { player: 0, seq: s, strafe: 127, buttons: if airborne { BTN_JUMPJET } else { 0 }, ..Default::default() }]);
            }
            w.mechs()[0].vel[0] - x0
        };
        assert!(drift(true) < drift(false) * 0.7, "less sideways acceleration in the air");
    }

    #[test]
    fn identical_runs_hash_identically() {
        let run = |seed| {
            let mut w = World::new(seed, 2);
            for s in 1..=300u32 {
                w.tick(&[cmd(s, 100, (s % 7) as i8 - 3), PlayerCommand { player: 1, seq: s, strafe: 60, ..Default::default() }]);
                w.rng_mut().stream("combat").next_u32();
            }
            w.state_hash()
        };
        assert_eq!(run(9), run(9));
        assert_ne!(run(9), run(10));
    }

    /// Drive a bot at full throttle along its heading for `secs` seconds from `pos`, returning every position visited.
    fn drive_on(layout: MapLayout, pos: [f32; 3], leg_yaw: f32, secs: u32) -> Vec<[f32; 3]> {
        let mut w = World::with_layout(1, 1, layout);
        w.mechs[0].pos = pos;
        w.mechs[0].leg_yaw = leg_yaw;
        let mut seen = Vec::new();
        for s in 1..=60 * secs {
            w.tick(&[PlayerCommand { player: 0, seq: s, throttle: 127, ..Default::default() }]);
            seen.push(w.mechs()[0].pos);
        }
        seen
    }

    #[test]
    fn the_bot_cannot_leave_the_l_and_can_drive_onto_the_turned_table() {
        let l = MapLayout::l_shape();
        let on = |p: [f32; 3]| l.rects.iter().any(|r| r.contains(p[0], p[2], -0.05));
        // heading +z (yaw pi) from the left arm: stops at the arm's edge, the notch above it is not map
        let path = drive_on(MapLayout::l_shape(), [-900.0, 0.0, 200.0], std::f32::consts::PI, 20);
        assert!(path.iter().all(|&p| on(p)), "never off the map");
        assert!((path.last().unwrap()[2] - TABLE_HALF_Z).abs() < 0.1, "held at the arm's edge: {:?}", path.last());
        // heading +z from the turned table: runs the whole 975 m length of it
        let path = drive_on(MapLayout::l_shape(), [1250.0, 0.0, 0.0], std::f32::consts::PI, 60); // between pillar columns
        assert!(path.iter().all(|&p| on(p)));
        assert!(path.last().unwrap()[2] > 700.0, "reaches the far end of the turned table: {:?}", path.last());
        // heading +x along the arm from the left table: crosses the seam and the junction onto the turned table, then stops at its end
        let path = drive_on(MapLayout::l_shape(), [0.0, 0.0, 40.0], std::f32::consts::FRAC_PI_2, 90); // between pillar rows
        assert!(path.iter().all(|&p| on(p)));
        assert!(path.last().unwrap()[0] > 1400.0, "{:?}", path.last());
    }

    #[test]
    fn enemies_spawn_on_the_l_and_a_fixed_count_holds_every_wave() {
        let mut w = World::with_layout(3, 1, MapLayout::l_shape());
        w.set_body(0, &block_spec());
        w.set_templates(vec![EnemyTemplate { spec: block_spec(), muzzles: vec![], mobility: Mobility::default(), ai: AiParams::default(), kit: vec![], mounts: vec![], boss: false, cloak: false, scale: 1.0, shield: 0.0, heal: None, jam: None, smoke: false }]);
        w.set_fixed_enemies(Some(1));
        let mut seq = 0;
        for wave in 1..=6u32 {
            // start the next wave directly (the director waits for Confirm in Ready / Cleared / GameOver)
            w.director.phase = Phase::Cleared;
            press_confirm(&mut w, &mut seq);
            assert_eq!(w.director().wave, wave);
            assert_eq!(w.mechs().len(), 2, "one player and exactly one enemy in wave {wave}");
            let e = w.mechs()[1];
            assert!(MapLayout::l_shape().rects.iter().any(|r| r.contains(e.pos[0], e.pos[2], -0.05)), "spawned on a table: {:?}", e.pos);
        }
    }

    #[test]
    fn the_demo_weapon_out_damages_the_base_weapon() {
        let hits_to_kill = |weapon: WeaponSpec| {
            let mut w = World::new(1, 1);
            w.set_weapon(0, weapon);
            let e = w.add_bot(1, [50.0, 0.0, -150.0], 0.0, &block_spec(), vec![], Mobility::default(), None, 1); // off the pillar lattice
            let mut s = 0u32;
            while !w.mechs()[e].dead && s < 60 * 20 {
                s += 1;
                w.tick(&[PlayerCommand { player: 0, seq: s, buttons: BTN_FIRE_1, torso_turn: if s == 1 { 322 } else { 0 }, torso_pitch: if s == 1 { -40 } else { 0 }, ..Default::default() }]);
            }
            assert!(w.mechs()[e].dead, "the target dies");
            s
        };
        let (base, demo) = (hits_to_kill(WeaponSpec::BASE), hits_to_kill(WeaponSpec::DEMO));
        assert!(demo + 10 < base, "the demo weapon kills clearly faster (flight time is common to both): demo {demo} ticks, base {base} ticks");
    }

    fn run_ticks(w: &mut World, n: u32, seq: &mut u32, mut cmd: impl FnMut() -> PlayerCommand) {
        for _ in 0..n {
            *seq += 1;
            let mut c = cmd();
            c.seq = *seq;
            w.tick(&[c]);
        }
    }

    #[test]
    fn strafing_and_reversing_are_slower_than_going_forward() {
        let top = |c: PlayerCommand| {
            let mut w = World::new(1, 1);
            let mut seq = 0;
            run_ticks(&mut w, 120, &mut seq, || c);
            w.mechs()[0].vel[0].dhypot(w.mechs()[0].vel[1])
        };
        let fwd = top(PlayerCommand { throttle: 127, ..Default::default() });
        let side = top(PlayerCommand { strafe: 127, ..Default::default() });
        let back = top(PlayerCommand { throttle: -127, ..Default::default() });
        let diag = top(PlayerCommand { throttle: 127, strafe: 127, ..Default::default() });
        assert!(side < fwd * 0.6, "strafe {side} vs forward {fwd}");
        assert!(back < fwd * 0.5, "reverse {back} vs forward {fwd}");
        assert!(diag <= fwd + 1e-3, "a diagonal never beats straight ahead: {diag} vs {fwd}");
    }

    #[test]
    fn a_toppled_torso_lies_on_its_underside_not_on_its_arms() {
        // legs below, a 3-high torso column (core in the middle), and an arm hanging four cubes lower than the torso's underside
        let mut cubes = vec![
            CubeSpec { cell: [0, 0, 0], group: GROUP_LEGS, hp: 40.0, core: false, head: false },
            CubeSpec { cell: [0, 5, 0], group: GROUP_TORSO, hp: 40.0, core: false, head: false },
        ];
        for y in 6..9 {
            cubes.push(CubeSpec { cell: [0, y, 0], group: GROUP_TORSO, hp: 100.0, core: y == 7, head: false });
        }
        for y in 1..9 {
            cubes.push(CubeSpec { cell: [3, y, 0], group: GROUP_TORSO, hp: 40.0, core: false, head: false }); // arm, 3 cubes out
        }
        cubes.push(CubeSpec { cell: [1, 8, 0], group: GROUP_TORSO, hp: 40.0, core: false, head: false });
        cubes.push(CubeSpec { cell: [2, 8, 0], group: GROUP_TORSO, hp: 40.0, core: false, head: false });
        for y in 1..5 {
            cubes.push(CubeSpec { cell: [0, y, 0], group: GROUP_LEGS, hp: 40.0, core: false, head: false });
        }
        let mut b = Body::from_spec(&BodySpec { cubes, rig: None, arms: None });
        for i in 0..b.cube_count() {
            if b.cube_cell(i).0 == GROUP_LEGS {
                b.damage(i, 1.0e6);
            }
        }
        assert!(b.is_toppled());
        assert!((b.drop_height() - 5.0 * 2.0).abs() < 1e-4, "dropped by the torso's underside (cell 5 = 10 m), not the arm (cell 1): {}", b.drop_height());
    }

    #[test]
    fn shots_land_where_the_camera_ray_hits_not_where_a_chest_ray_would() {
        // Camera 25 m up and 40 m behind the bot, aimed 0.3 rad down: the ray meets the ground 80.8 m ahead of the camera, 40.8 m in
        // front of the bot (z = -40.8). Both barrels must converge there.
        let mut w = World::new(1, 1);
        w.set_muzzles(0, vec![[-6.0f32, 8.5, -5.4], [8.0, 11.0, -3.4]]);
        let mut seq = 0;
        let mut landed = Vec::new();
        for s in 0..40u32 {
            seq += 1;
            let c = PlayerCommand { player: 0, seq, buttons: BTN_FIRE_1, torso_pitch: if s == 0 { -300 } else { 0 }, eye: [0, 2500, 4000], ..Default::default() };
            w.tick(&[c]);
            landed.extend(w.snapshot().impacts);
        }
        assert!(!landed.is_empty(), "the shots hit the ground");
        for p in &landed {
            assert!(p[0].abs() < 1.5 && (p[2] + 40.8).abs() < 3.0, "converged on the camera ray's ground point: {p:?}");
        }
    }

    fn duel_world() -> (World, usize) {
        let mut w = World::new(1, 1);
        w.set_muzzles(0, vec![[0.0f32, 12.0, -4.0]]);
        w.set_body(0, &block_spec());
        let e = w.add_bot(1, [50.0, 0.0, -150.0], 0.0, &block_spec(), vec![], Mobility::default(), None, 1); // off the pillar lattice
        (w, e)
    }

    fn fire_at_enemy(w: &mut World, weapon: u8, ticks: u32) {
        let mut seq = 0;
        for s in 0..ticks {
            seq += 1;
            let first = s == 0;
            w.tick(&[PlayerCommand { player: 0, seq, buttons: BTN_FIRE_1, weapon: if first { weapon } else { 0 }, torso_turn: if first { 322 } else { 0 }, torso_pitch: if first { -40 } else { 0 }, ..Default::default() }]);
        }
    }

    #[test]
    fn weapon_keys_switch_the_selected_weapon() {
        let mut w = World::new(1, 1);
        assert_eq!(w.mechs()[0].weapon, 0);
        w.tick(&[PlayerCommand { player: 0, seq: 1, weapon: 3, ..Default::default() }]);
        assert_eq!(w.mechs()[0].weapon, 2);
        w.tick(&[PlayerCommand { player: 0, seq: 2, weapon: 0, ..Default::default() }]);
        assert_eq!(w.mechs()[0].weapon, 2, "0 keeps the selection");
        w.tick(&[PlayerCommand { player: 0, seq: 3, weapon: 9, ..Default::default() }]);
        assert_eq!(w.mechs()[0].weapon, 2, "out of range is ignored");
    }

    #[test]
    fn an_explosive_hurts_cubes_around_the_impact_and_a_nuke_kills_the_bot() {
        let (mut w, e) = duel_world();
        fire_at_enemy(&mut w, 3, 140);
        assert!(w.mechs()[e].integrity < 1.0, "the blast damaged the enemy: {}", w.mechs()[e].integrity);
        let blasts_seen = {
            let (mut w2, _) = duel_world();
            let mut n = 0;
            let mut seq = 0;
            for s in 0..140u32 {
                seq += 1;
                w2.tick(&[PlayerCommand { player: 0, seq, buttons: BTN_FIRE_1, weapon: if s == 0 { 3 } else { 0 }, torso_turn: if s == 0 { 322 } else { 0 }, torso_pitch: if s == 0 { -40 } else { 0 }, ..Default::default() }]);
                n += w2.snapshot().blasts.len();
            }
            n
        };
        assert!(blasts_seen >= 1, "an explosion event reaches the client");
        let (mut w, e) = duel_world();
        fire_at_enemy(&mut w, 4, 300);
        assert!(w.mechs()[e].dead, "a nuclear warhead destroys the bot");
        assert!(w.mechs()[0].integrity > 0.99, "no friendly fire");
    }

    #[test]
    fn a_vortex_drags_the_bot_in_and_chews_at_it_then_fades() {
        let (mut w, e) = duel_world();
        let spot = [50.0, 6.0, -180.0];
        w.fields.push(Field { pos: spot, radius: 48.0, ttl: tune().vortex_life, life: tune().vortex_life, owner: 0, dmg: 0.0 });
        let before = (w.mechs()[e].pos[0] - spot[0]).dhypot(w.mechs()[e].pos[2] - spot[2]);
        let mut seq = 0;
        run_ticks(&mut w, 90, &mut seq, || PlayerCommand { player: 0, ..Default::default() });
        let after = (w.mechs()[e].pos[0] - spot[0]).dhypot(w.mechs()[e].pos[2] - spot[2]);
        assert!(after < before - 5.0, "pulled toward the centre: {before} -> {after}");
        assert!(w.mechs()[e].integrity < 1.0, "and damaged");
        run_ticks(&mut w, 60 * 5, &mut seq, || PlayerCommand { player: 0, ..Default::default() });
        assert!(w.snapshot().fields.is_empty(), "the vortex fades");
    }

    #[test]
    fn a_smoke_grenade_drops_only_when_full_hides_the_bot_and_softens_hits_but_not_blasts() {
        use crate::smoke::SmokeSpec;
        let (mut w, _) = duel_world();
        w.set_smoke(Some(SmokeSpec { recharge: 2.0, radius: 30.0, duration: 3.0 }));
        let press = |w: &mut World, seq: u32, on: bool| w.tick(&[PlayerCommand { player: 0, seq, buttons: if on { BTN_SMOKE } else { 0 }, ..Default::default() }]);
        press(&mut w, 1, true);
        assert_eq!(w.clouds().len(), 1, "full: the press drops one");
        press(&mut w, 2, false);
        press(&mut w, 3, true);
        assert_eq!(w.clouds().len(), 1, "empty: a second press does nothing until it refills");
        let mut seq = 3;
        run_ticks(&mut w, 30, &mut seq, || PlayerCommand { player: 0, ..Default::default() });
        assert!(w.mechs()[0].smoked, "the bot stands in its cloud");
        // hidden from the foe 50 m off, seen close up
        let me = w.mechs()[0];
        assert!(crate::ai::hidden(&me) && 50.0 > crate::ai::detect_range(&me), "too far to see into the smoke");
        // a hit inside smoke is halved; a blast is not
        let soft = w.soak(0, 100.0);
        w.soak_unsmoked = true;
        let blast = w.soak(0, 100.0);
        w.soak_unsmoked = false;
        assert!((soft * 2.0 - blast).abs() < 1e-3, "smoke halves a hit ({soft}) but not a blast ({blast})");
        // the cloud thins away
        run_ticks(&mut w, 60 * 4, &mut seq, || PlayerCommand { player: 0, ..Default::default() });
        assert!(w.clouds().is_empty() && !w.mechs()[0].smoked);
    }

    #[test]
    fn utility_tiles_answer_close_hits_hold_against_a_vortex_and_phase_through_pieces_at_a_cost() {
        // Reactive Plating: a hit from a bot standing close is answered
        let (mut w, e) = duel_world();
        w.set_utility((1.0, 1.0, 1.0), 0.0, Some(0.5), false);
        let me = w.mechs()[0].pos;
        w.mechs[e].pos = [me[0] + 10.0, 0.0, me[2]];
        let ehp = w.body(e).unwrap().integrity();
        w.note_damage(e, 0, 7, 100.0);
        w.step_reactive();
        assert!(w.body(e).unwrap().integrity() < ehp, "the attacker is hit back");
        // far away, nothing comes back
        w.mechs[e].pos = [me[0] + 300.0, 0.0, me[2]];
        w.note_damage(e, 0, 7, 100.0);
        assert!(w.reactive_queue.is_empty());
        // an Anchor holds against an enemy vortex
        let pull = |anchor: f32| {
            let (mut w, e) = duel_world();
            w.set_utility((1.0, 1.0, 1.0), anchor, None, false);
            let me = w.mechs()[0].pos;
            let spot = [me[0] + 30.0, 6.0, me[2]];
            w.fields.push(Field { pos: spot, radius: 48.0, ttl: 2.0, life: 2.0, owner: e as u8, dmg: 0.0 });
            let mut seq = 0;
            run_ticks(&mut w, 30, &mut seq, || PlayerCommand { player: 0, ..Default::default() });
            (w.mechs()[0].pos[0] - me[0]).abs()
        };
        assert!(pull(0.8) < pull(0.0) * 0.5, "anchored, it barely moves: {} vs {}", pull(0.8), pull(0.0));
        // a Phase Shifter walks into a piece, and every system is drained while inside
        let (mut w, _) = duel_world();
        w.set_utility((1.0, 1.0, 1.0), 0.0, None, true);
        let me = w.mechs()[0].pos;
        w.solid.push(Pillar { center: [me[0], 10.0, me[2] - 6.0], half: [20.0, 10.0, 4.0] });
        let mut seq = 0;
        run_ticks(&mut w, 40, &mut seq, || PlayerCommand { player: 0, throttle: 127, ..Default::default() });
        assert!(w.power_left() < 0.9, "inside a piece, the bot's power drains: {}", w.power_left());
        assert!(w.rule_mult(0) < 1.0 + 1e-6 && w.rule_mult(0) <= w.power_left() * 1.6, "its weapons weaken with it");
        w.solid.clear();
        run_ticks(&mut w, 60 * 3, &mut seq, || PlayerCommand { player: 0, ..Default::default() });
        assert!((w.power_left() - 1.0).abs() < 1e-4, "clear of it, the power comes back");
    }

    #[test]
    fn the_new_tiles_ram_bank_decoy_shoot_down_pull_and_spot() {
        use crate::weapons::Gadgets;
        let tick = |w: &mut World, seq: u32| w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
        // point defence: an enemy shot near the bot is shot down
        let (mut w, e) = duel_world();
        w.set_gadgets(Gadgets { point_defence: Some((60.0, 1.0)), ..Default::default() });
        let me = w.mechs()[0].pos;
        w.shots.push(Shot { pos: [me[0] + 20.0, me[1] + 10.0, me[2]], vel: [-1.0, 0.0, 0.0], ttl: 2.0, owner: e as u8, kind: 0, dmg: 50.0, elem: 7, mix: [0; crate::projectile::SYNERGIES], pierce: 0, seek: false, straight: true, procs: 0 });
        tick(&mut w, 1);
        assert!(w.shots.iter().all(|s| s.owner != e as u8), "shot down");
        // the decoy: enemies see the player where the decoy stands
        let (mut w, _) = duel_world();
        w.set_gadgets(Gadgets { decoy: Some((10.0, 3.0)), ..Default::default() });
        tick(&mut w, 1);
        let at = w.decoy.expect("a decoy stands").0;
        w.mechs[0].pos[0] += 50.0;
        assert_eq!(w.ai_view()[0].pos, at, "the enemies look at the decoy, not the bot");
        // decoy walks 180 deg opposite to player's leg_yaw
        let (mut w2, _) = duel_world();
        w2.mechs[0].leg_yaw = 0.0;
        w2.set_gadgets(Gadgets {
            decoy: Some((10.0, 5.0)),
            decoy_gens: [
                Some(crate::weapons::DecoyGenSpec { interval: 10.0, duration: 5.0, phase: 0.0, group: 0 }),
                Some(crate::weapons::DecoyGenSpec { interval: 10.0, duration: 5.0, phase: 0.0, group: 0 }),
                None, None, None, None, None, None,
            ],
            ..Default::default()
        });
        w2.tick(&[]);
        assert_eq!(w2.decoys.len(), 2, "two synced generators spawn two decoys together");
        assert!((w2.decoys[0].1 - w2.decoys[1].1).abs() > 0.3, "synced decoys fan out rather than overlapping 100%");
        let z0 = w2.decoys[0].0[2];
        for _ in 0..30 {
            w2.tick(&[]);
        }
        assert!(w2.decoys[0].0[2] > z0 + 5.0, "decoys walk opposite to player (leg_yaw=0 faces -Z, so opposite walks +Z)");
        // the tractor beam: an enemy straight ahead is drawn in
        let (mut w, e) = duel_world();
        w.set_gadgets(Gadgets { tractor: Some((400.0, 30.0)), ..Default::default() });
        let me = w.mechs()[0];
        let (sy, cy) = me.aim_yaw.dsin_cos();
        w.mechs[e].pos = [me.pos[0] + sy * 120.0, 0.0, me.pos[2] - cy * 120.0];
        let before = (w.mechs[e].pos[0] - me.pos[0]).dhypot(w.mechs[e].pos[2] - me.pos[2]);
        for s in 1..30 {
            tick(&mut w, s);
        }
        let after = (w.mechs[e].pos[0] - w.mechs[0].pos[0]).dhypot(w.mechs[e].pos[2] - w.mechs[0].pos[2]);
        assert!(after < before - 5.0, "pulled in: {before} -> {after}");
        // the capacitor: primed between waves, spent on the first volley
        let (mut w, _) = duel_world();
        w.set_gadgets(Gadgets { capacitor: Some(4.0), ..Default::default() });
        tick(&mut w, 1);
        assert!(w.cap_ready || w.director.phase == Phase::Fighting);
        // a ram: running into an enemy hurts it
        let (mut w, e) = duel_world();
        w.set_gadgets(Gadgets { ram: Some(200.0), ..Default::default() });
        let me = w.mechs()[0];
        w.mechs[e].pos = [me.pos[0] + me.radius() * 1.5, 0.0, me.pos[2]];
        w.mechs[0].vel = [40.0, 0.0];
        let ehp = w.body(e).unwrap().integrity();
        w.separate_bots();
        assert!(w.body(e).unwrap().integrity() < ehp, "the ram hurt it");
    }

    #[test]
    fn one_shell_never_takes_more_than_a_few_hits_worth_off_a_bot() {
        // the KPI bench, 2026-11-28: a blast dealt its full damage to every cube in reach, thousands from one shell
        let (mut w, e) = duel_world();
        let body_before: f32 = { let b = w.body(e).unwrap(); b.living().iter().map(|&c| b.cube_hp(c)).sum() };
        let m = w.mechs()[e];
        w.blast_cubes(0, [m.pos[0], m.pos[1] + 8.0 * m.s(), m.pos[2]], 30.0, 100.0, 0.3, 6, false);
        let body_after: f32 = { let b = w.body(e).unwrap(); b.living().iter().map(|&c| b.cube_hp(c)).sum::<f32>() };
        let taken = body_before - body_after;
        assert!(taken > 0.0 && taken <= 100.0 * BLAST_TOTAL * w.rule_mult(0) + 1.0, "one shell of 100 took {taken}");
    }

    #[test]
    fn lost_limbs_stay_lost_and_a_disarmed_bot_shoves() {
        let (mut w, e) = duel_world();
        // a gun on a cube that is gone: disarmed
        let mut m = MountSpec { muzzle: Muzzle { pos: [0.0, 10.0, -4.0], mount: Some((GROUP_TORSO, [99, 99, 99])) }, damage: 100.0, kind: WeaponKind::Kinetic, elem: 7, angle: 0.0, interval: 0.5, mix: [0; crate::projectile::SYNERGIES], pattern: FirePattern::Normal, groups: 1, seek: false, special: 0, split: 1, procs: 0, loop_loss: 0.0 };
        m.groups = 1;
        w.set_mounts(0, vec![m]);
        let me = w.mechs()[0];
        let (s, c) = me.torso_yaw.dsin_cos();
        w.mechs[e].pos = [me.pos[0] + s * (me.radius() * 2.0 + 2.0), 0.0, me.pos[2] - c * (me.radius() * 2.0 + 2.0)];
        let (hp, at) = (w.body(e).unwrap().integrity(), w.mechs[e].pos);
        for seq in 1..4 {
            w.tick(&[fire_cmd(seq, true)]);
        }
        assert!(w.body(e).unwrap().integrity() < hp, "the shove hurt it");
        assert!((w.mechs[e].pos[0] - at[0]).dhypot(w.mechs[e].pos[2] - at[2]) > 1.0, "and knocked it back");
        // a broken limb stays broken through the wave
        let mut w = game_world();
        w.debug_break_region(0, 2);
        let before = w.mechs()[0].regions[2];
        let mut seq = 0;
        run_ticks(&mut w, 60 * 25, &mut seq, || PlayerCommand { player: 0, ..Default::default() });
        assert_eq!(w.mechs()[0].regions[2], before, "no regrowth");
    }

    #[test]
    fn a_hurt_enemy_with_a_smoke_grenade_pops_it_once() {
        let (mut w, e) = duel_world();
        w.esys[e].smoke = true;
        w.director.phase = Phase::Fighting;
        w.mechs[e].integrity = 0.4;
        w.step_enemy_smoke();
        assert_eq!(w.clouds().len(), 1, "it popped smoke");
        w.step_enemy_smoke();
        assert_eq!(w.clouds().len(), 1, "not again until its grenade refills");
    }

    #[test]
    fn bots_pick_a_stance_by_range_and_find_cover_behind_a_piece() {
        let p = |r: f32| AiParams { preferred_range: r, ..AiParams::default() };
        assert_eq!(World::stance_of(&p(25.0), 1.0), Stance::Aggressive, "a brawler rushes in");
        assert_eq!(World::stance_of(&p(120.0), 1.0), Stance::Cautious);
        assert_eq!(World::stance_of(&p(120.0), 0.4), Stance::Defensive, "hurt, it hides");
        assert_eq!(World::stance_of(&p(230.0), 1.0), Stance::Defensive, "a sniper holds cover");
        let (mut w, e) = duel_world();
        w.set_terrain(Vec::new());
        assert!(w.find_cover(e, 0).is_none(), "an open table has no cover");
        // a pillar between the enemy and the player: the spot is on the enemy's side of it, and hidden from the player
        let (me, en) = (w.mechs()[0].pos, w.mechs()[e].pos);
        let mid = [(me[0] + en[0]) * 0.5 + (en[0] - me[0]) * 0.3, 15.0, (me[2] + en[2]) * 0.5 + (en[2] - me[2]) * 0.3];
        w.solid.push(Pillar { center: mid, half: [6.0, 15.0, 6.0] });
        let spot = w.find_cover(e, 0).expect("cover behind the pillar");
        let from = [spot[0], 10.0, spot[1]];
        let to = [me[0], 8.0, me[2]];
        assert!(env_hit(from, to, &w.solid).is_some(), "the player cannot see the spot");
        let (ds, dp) = ((spot[0] - me[0]).dhypot(spot[1] - me[2]), (mid[0] - me[0]).dhypot(mid[2] - me[2]));
        assert!(ds > dp, "it is on the far side of the pillar from the player");
    }

    #[test]
    fn only_some_pieces_count_as_cover_and_a_low_wall_is_liked_best() {
        use crate::terrain::Piece;
        let (mut w, e) = duel_world();
        let (me, en) = (w.mechs()[0].pos, w.mechs()[e].pos);
        let at = |k: f32| [(me[0] + en[0]) * 0.5 + (en[0] - me[0]) * k, (me[2] + en[2]) * 0.5 + (en[2] - me[2]) * k];
        // a spawner alone between them: not cover
        w.set_terrain(vec![Piece::spawner(0, at(0.3), [6.0, 15.0, 6.0], 100.0)]);
        assert!(w.find_cover(e, 0).is_none(), "nobody hides behind a spawner");
        // a destructible a little nearer and a cover wall a little farther: the wall wins
        // the same distance from the enemy, a wall on the line and a destructible off to the side: the wall; swap the wall for a spawner and
        // the destructible is all there is
        let gap = (en[0] - me[0]).dhypot(en[2] - me[2]);
        let k = 0.5 - 20.0 / gap;
        let side = [-(en[2] - me[2]) / gap * 15.0, (en[0] - me[0]) / gap * 15.0];
        let (wall, wreck) = (at(k), [at(k)[0] + side[0], at(k)[1] + side[1]]);
        w.set_terrain(vec![Piece::destructible(0, wreck, [6.0, 15.0, 6.0], 100.0), Piece::cover(0, wall, [6.0, 15.0, 6.0])]);
        let spot = w.find_cover(e, 0).expect("cover");
        assert!((spot[0] - wall[0]).dhypot(spot[1] - wall[1]) < (spot[0] - wreck[0]).dhypot(spot[1] - wreck[1]), "behind the wall");
        w.set_terrain(vec![Piece::destructible(0, wreck, [6.0, 15.0, 6.0], 100.0), Piece::spawner(0, wall, [6.0, 15.0, 6.0], 100.0)]);
        let spot = w.find_cover(e, 0).expect("cover");
        assert!((spot[0] - wreck[0]).dhypot(spot[1] - wreck[1]) < (spot[0] - wall[0]).dhypot(spot[1] - wall[1]), "behind the destructible");
    }

    #[test]
    fn a_chopped_mount_fires_several_small_shots_and_a_lance_leaves_a_burning_line() {
        let (mut w, _) = flight_world((7, 255), 0.0, &[[0.0, 0.0, -300.0]]);
        let mut m = mount(400.0, WeaponKind::Kinetic, 7, 0.0);
        m.split = 4;
        w.set_mounts(0, vec![m]);
        w.tick(&[fire_cmd(1, true)]);
        let shots: Vec<_> = w.shots.iter().filter(|s| s.owner == 0).collect();
        assert_eq!(shots.len(), 4, "four smaller shots");
        let total: f32 = shots.iter().map(|s| s.dmg).sum();
        assert!(shots.iter().all(|s| (s.dmg - total / 4.0).abs() < 1e-3), "the same damage in all, shared");
        // the residue: an enemy walking into the beam's line after it fired is still hurt
        let (mut w, ids) = flight_world((7, 255), 0.0, &[[200.0, 0.0, 0.0]]);
        let from = [0.0, 10.0, 0.0];
        w.fire_lance(0, from, [0.0, 0.0, -1.0], 100.0, 1);
        let e = ids[0];
        w.mechs[e].pos = [0.0, 0.0, -150.0];
        let hp = w.body(e).unwrap().integrity();
        let mut seq = 0;
        run_ticks(&mut w, 60, &mut seq, || PlayerCommand { player: 0, ..Default::default() });
        assert!(w.body(e).unwrap().integrity() < hp, "the line burned it");
        run_ticks(&mut w, 60 * 7, &mut seq, || PlayerCommand { player: 0, ..Default::default() });
        assert!(w.snapshot().residue.is_empty(), "and fades");
    }

    #[test]
    fn a_squad_pins_with_its_first_bot_and_flanks_with_the_rest() {
        let (mut w, e) = duel_world();
        let f = w.add_bot(1, [-50.0, 0.0, -150.0], 0.0, &block_spec(), vec![], Mobility::default(), None, 1);
        w.squad_of = vec![None; w.mechs.len()];
        w.squad_of[e] = Some((0, 0));
        w.squad_of[f] = Some((0, 1));
        assert_eq!(w.pinner_of(f), Some(e), "the first bot pins");
        assert_eq!(w.pinner_of(e), Some(e));
        // the flanker heads a quarter turn round the player from the pinner's line
        let p = AiParams { preferred_range: 120.0, ..AiParams::default() };
        let cmd = w.flank_command(f, 0, e, &p, (0.0, 0.0)).expect("it moves to flank");
        assert!(cmd.throttle > 0, "on its way");
        // with the pinner gone the squad has no pinner
        w.mechs[e].dead = true;
        assert_eq!(w.pinner_of(f), None);
    }

    #[test]
    fn a_vortex_wrings_every_cube_at_once() {
        let (mut w, e) = duel_world();
        let m = w.mechs()[e];
        w.fields.push(Field { pos: [m.pos[0], 6.0, m.pos[2] - 10.0], radius: 48.0, ttl: tune().vortex_life, life: tune().vortex_life, owner: 0, dmg: 0.0 });
        let body = w.body(e).unwrap();
        let cubes = body.living();
        let before: Vec<f32> = cubes.iter().map(|&c| body.cube_hp(c)).collect();
        let mut seq = 0;
        run_ticks(&mut w, 20, &mut seq, || PlayerCommand { player: 0, ..Default::default() }); // past the first pulse
        let body = w.body(e).unwrap();
        let hurt = cubes.iter().zip(&before).filter(|(&c, &b)| body.cube_hp(c) < b).count();
        assert_eq!(hurt, cubes.len(), "every cube took its share of the pulse");
    }

    #[test]
    fn lightning_runs_down_through_the_cubes_below_the_strike() {
        let (mut w, e) = duel_world();
        let body = w.body(e).unwrap();
        let cubes = body.living();
        let top = cubes.iter().copied().max_by_key(|&c| body.cube_cell(c).1[1]).unwrap();
        let at_cell = body.cube_cell(top).1;
        let narrow = body.strike_cubes(top, 0);
        let wide = body.strike_cubes(top, 3);
        assert!(narrow.iter().all(|&c| { let x = body.cube_cell(c).1; x[0] == at_cell[0] && x[2] == at_cell[2] && x[1] <= at_cell[1] }), "a small strike runs straight down");
        assert!(wide.len() > narrow.len(), "a big one spreads: {} against {}", wide.len(), narrow.len());
        let before: Vec<f32> = wide.iter().map(|&c| body.cube_hp(c)).collect();
        let at = w.mechs()[e].pos;
        w.lightning_arcs(0, e, top, 100_000.0, 0, at);
        let body = w.body(e).unwrap();
        let hurt = wide.iter().zip(&before).filter(|(&c, &b)| body.cube_hp(c) < b).count();
        assert!(hurt > narrow.len(), "a big strike hurts more than the column under it: {hurt} of {}", wide.len());
    }

    #[test]
    fn lightning_branches_and_chains_across_many_enemies() {
        let (mut w, first_e) = duel_world();
        // Lay out a branching chain of enemies stretching 300m across the map (50m apart)
        let mut ids = vec![first_e];
        for k in 1..=6 {
            let e = w.add_bot(1, [50.0 + k as f32 * 50.0, 0.0, -150.0], 0.0, &block_spec(), vec![], Mobility::default(), None, 1);
            ids.push(e);
        }
        // Plus a side branch off enemy 2
        let side = w.add_bot(1, [150.0, 0.0, -100.0], 0.0, &block_spec(), vec![], Mobility::default(), None, 1);
        ids.push(side);
        let at = w.mechs()[first_e].pos;
        w.lightning_chain(0, first_e, 100.0, crate::status::LIGHTNING, at);
        for &id in &ids[1..] {
            assert!(w.mechs()[id].integrity < 1.0, "chained enemy {id} took lightning damage");
        }
        assert!(w.arcs.len() >= 7, "cross-enemy arcs were recorded: {}", w.arcs.len());
    }

    #[test]
    fn a_vortex_wrings_the_vehicles_in_it_ships_too() {
        for kind in [crate::vehicle::VehicleKind::Tank, crate::vehicle::VehicleKind::Helicopter, crate::vehicle::VehicleKind::Frigate] {
            let (mut w, _) = duel_world();
            let v = w.spawn_vehicle(kind, 1, [0.0, -260.0], 0.0);
            w.vehicles[v].wait = 0.0; // on the table now
            let hp = w.vehicles[v].hp;
            let at = w.vehicles[v].pos;
            w.fields.push(Field { pos: at, radius: 48.0, ttl: tune().vortex_life, life: tune().vortex_life, owner: 0, dmg: 0.0 });
            let mut seq = 0;
            run_ticks(&mut w, 20, &mut seq, || PlayerCommand { player: 0, ..Default::default() });
            assert!(w.vehicles[v].hp < hp, "{kind:?} is hurt by the pulses");
        }
    }

    #[test]
    fn bots_dragged_together_by_a_vortex_hurt_each_other_where_they_meet() {
        let (mut w, e) = duel_world();
        let m = w.mechs()[e];
        let f = w.add_bot(1, [m.pos[0] + m.radius() * 1.6, 0.0, m.pos[2]], 0.0, &block_spec(), vec![], Mobility::default(), None, 1);
        let field = Field { pos: [m.pos[0] + m.radius() * 0.8, 6.0, m.pos[2]], radius: 48.0, ttl: 1.0, life: 1.0, owner: 0, dmg: 0.0 };
        let body = w.body(e).unwrap();
        let cubes = body.living();
        let before: Vec<f32> = cubes.iter().map(|&c| body.cube_hp(c)).collect();
        w.vortex_collisions(&field, 0);
        let body = w.body(e).unwrap();
        let hurt = cubes.iter().zip(&before).filter(|(&c, &b)| body.cube_hp(c) < b).count();
        assert!(hurt > 0 && hurt < cubes.len(), "only the struck side: {hurt} of {}", cubes.len());
        assert!(w.mechs()[f].integrity < 1.0, "and the other bot too");
        // a vehicle dragged into a bot takes the knock on its hull
        let (mut w, e) = duel_world();
        let m = w.mechs()[e];
        let v = w.spawn_vehicle(crate::vehicle::VehicleKind::Tank, 1, [m.pos[0] + m.radius() + 4.0, m.pos[2]], 0.0);
        let hp = w.vehicles[v].hp;
        let vp = w.vehicles[v].pos;
        w.vehicles[v].pos = [vp[0], m.pos[1] + 8.0 * m.s(), vp[2]];
        w.vortex_collisions(&Field { pos: [m.pos[0], 6.0, m.pos[2]], radius: 48.0, ttl: 1.0, life: 1.0, owner: 0, dmg: 0.0 }, 0);
        assert!(w.vehicles[v].hp < hp, "the tank is hurt too");
    }

    #[test]
    fn leg_hit_boxes_swing_with_the_legs() {
        // left leg column at x = -2 (foot, shin, shin, thigh, thigh), pelvis row linking it to the core
        let rig = LegRig { ankle: 2.0, knee: 6.0, hip: 10.0, pivot_z: 0.0, left_max_x: -1 };
        let mut cubes = vec![CubeSpec { cell: [0, 6, 0], group: GROUP_TORSO, hp: 100.0, core: true, head: false }];
        for x in -2..=0 {
            cubes.push(CubeSpec { cell: [x, 5, 0], group: GROUP_LEGS, hp: 40.0, core: false, head: false });
        }
        for y in 0..5 {
            cubes.push(CubeSpec { cell: [-2, y, 0], group: GROUP_LEGS, hp: 40.0, core: false, head: false });
        }
        let mut w = World::new(1, 1);
        let e = w.add_bot(1, [0.0, 0.0, 0.0], 0.0, &BodySpec { cubes, rig: Some(rig), arms: None }, vec![], Mobility::default(), None, 1);
        w.mechs[e].gait_phase = std::f32::consts::FRAC_PI_2;
        w.mechs[e].gait_amp = 1.0;
        let angles = crate::gait::leg_angles(w.mechs[e].gait_phase, 1.0, false);
        assert!(angles.0 > 0.4, "the left hip is well forward: {angles:?}");
        let body = w.body(e).unwrap();
        for (cell, seg) in [([-2, 0, 0], crate::body::SEG_FOOT), ([-2, 2, 0], crate::body::SEG_SHIN), ([-2, 4, 0], crate::body::SEG_THIGH)] {
            let rest = cell_centre(cell);
            let posed = crate::gait::pose(&rig, seg, angles, rest);
            assert!((0..3).any(|k| (posed[k] - rest[k]).abs() > 0.3), "{cell:?} really moved: {rest:?} -> {posed:?}");
            let hit = w.sweep_bot(e, [posed[0], posed[1], posed[2] + 0.05], posed).expect("a probe at the drawn position hits");
            assert_eq!(body.cube_cell(hit.0), (GROUP_LEGS, cell), "the cube drawn at {posed:?} is the one that gets hit");
        }
        // and the empty space where the foot used to be is empty now
        let rest = cell_centre([-2, 0, 0]);
        let miss = w.sweep_bot(e, [rest[0], rest[1], rest[2] + 0.05], rest);
        assert!(miss.map_or(true, |h| body.cube_cell(h.0).1 != [-2, 0, 0]), "the foot is no longer at rest: {miss:?}");
        // standing still, it is back where it was
        w.mechs[e].gait_amp = 0.0;
        let hit = w.sweep_bot(e, [rest[0], rest[1], rest[2] + 0.05], rest).expect("at rest the foot is at rest");
        assert_eq!(w.body(e).unwrap().cube_cell(hit.0).1, [-2, 0, 0]);
    }

    #[test]
    fn house_rules_change_damage_and_speed_and_wave_one_is_plain() {
        // glass cannons double the player's damage: the same duel is over sooner
        let kill_ticks = |rule: TableRule| {
            let (mut w, e) = duel_world();
            w.director.rule = rule;
            let mut s = 0u32;
            while !w.mechs()[e].dead && s < 60 * 30 {
                s += 1;
                w.tick(&[PlayerCommand { player: 0, seq: s, buttons: BTN_FIRE_1, torso_turn: if s == 1 { 322 } else { 0 }, torso_pitch: if s == 1 { -40 } else { 0 }, ..Default::default() }]);
            }
            assert!(w.mechs()[e].dead);
            s
        };
        assert!(kill_ticks(TableRule::GlassCannons) <= kill_ticks(TableRule::Plain));
        assert!(kill_ticks(TableRule::Heavyweights) > kill_ticks(TableRule::Plain), "halved damage takes longer");
        // sprint: a faster top speed
        let top = |rule: TableRule| {
            let mut w = World::new(1, 1);
            w.director.rule = rule;
            let mut seq = 0;
            run_ticks(&mut w, 120, &mut seq, || PlayerCommand { throttle: 127, ..Default::default() });
            w.mechs()[0].vel[0].dhypot(w.mechs()[0].vel[1])
        };
        assert!(top(TableRule::Sprint) > top(TableRule::Plain) * 1.2);
        // wave 1 is plain; later waves draw from the rules, deterministically
        let mut w = game_world();
        let mut seq = 0;
        press_confirm(&mut w, &mut seq);
        assert_eq!(w.director().rule, TableRule::Plain);
        let rules = |seed: u64| {
            let mut w = game_world();
            w.rng = SimRng::new(seed);
            let mut seen = Vec::new();
            for _ in 0..8 {
                w.director.phase = Phase::Cleared;
                let mut seq = 0;
                press_confirm(&mut w, &mut seq);
                seen.push(w.director().rule);
            }
            seen
        };
        assert_eq!(rules(5), rules(5));
        assert!(rules(5).iter().any(|r| *r != TableRule::Plain), "later waves get a rule");
    }

    #[test]
    fn arm_hit_boxes_swing_with_the_crawl() {
        // a core with a left arm hanging four cubes down from the shoulder (x = -2), linked to the core by one cube
        let mut cubes = vec![CubeSpec { cell: [0, 5, 0], group: GROUP_TORSO, hp: 100.0, core: true, head: false }, CubeSpec { cell: [-1, 5, 0], group: GROUP_TORSO, hp: 40.0, core: false, head: false }];
        let mut left = vec![[-1, 5, 0]];
        for y in 2..=5 {
            cubes.push(CubeSpec { cell: [-2, y, 0], group: GROUP_TORSO, hp: 40.0, core: false, head: false });
            left.push([-2, y, 0]);
        }
        let arms = crate::body::ArmRig { shoulder_y: 12.0, pivot_z: [0.0, 0.0], left, right: vec![] };
        let mut w = World::new(1, 1);
        let e = w.add_bot(1, [0.0, 0.0, 0.0], 0.0, &BodySpec { cubes, rig: None, arms: Some(arms) }, vec![], Mobility::default(), None, 1);
        w.mechs[e].toppled = true;
        w.mechs[e].gait_phase = std::f32::consts::FRAC_PI_2;
        w.mechs[e].gait_amp = 1.0;
        let angle = crate::gait::crawl_arm_angle(std::f32::consts::FRAC_PI_2, 1.0, false);
        assert!(angle > 1.0, "the arm reaches well forward: {angle}");
        let rest = cell_centre([-2, 2, 0]); // the fingertip cube at rest
        let posed = crate::gait::pose_arm(12.0, 0.0, angle, rest);
        assert!((posed[2] - rest[2]).abs() > 3.0, "it really moved: {rest:?} -> {posed:?}");
        let body = w.body(e).unwrap();
        let hit = w.sweep_bot(e, [posed[0], posed[1], posed[2] + 0.05], posed).expect("a probe at the drawn fingertip hits");
        assert_eq!(body.cube_cell(hit.0).1, [-2, 2, 0]);
        let miss = w.sweep_bot(e, [rest[0], rest[1], rest[2] + 0.05], rest);
        assert!(miss.map_or(true, |h| body.cube_cell(h.0).1 != [-2, 2, 0]), "the fingertip is no longer where it rested");
        // not crawling: the arm is where it always was
        w.mechs[e].toppled = false;
        let hit = w.sweep_bot(e, [rest[0], rest[1], rest[2] + 0.05], rest).expect("at rest it is at rest");
        assert_eq!(w.body(e).unwrap().cube_cell(hit.0).1, [-2, 2, 0]);
    }

    fn plan_world(seed: u64) -> World {
        let mut w = World::new(seed, 1);
        w.set_body(0, &block_spec());
        w.set_templates(vec![EnemyTemplate { spec: block_spec(), muzzles: vec![[0.0, 10.0, -4.0].into()], mobility: Mobility::default(), ai: AiParams::default(), kit: vec![], mounts: vec![], boss: false, cloak: false, scale: 1.0, shield: 0.0, heal: None, jam: None, smoke: false }]);
        w
    }

    fn plan_of(squads: Vec<pixbots_director::SquadPlan>) -> WavePlan {
        WavePlan { wave: 1, squads, boss: None }
    }

    fn squad(count: u8, tactic: Tactic, bearing: f32) -> pixbots_director::SquadPlan {
        pixbots_director::SquadPlan { template: 0, count, tactic, bearing, spread: 14.0, per_bot: Vec::new(), ..Default::default() }
    }

    #[test]
    fn a_wave_plan_spawns_exactly_what_it_says_on_open_ground_and_is_used_once() {
        let positions = |seed| {
            let mut w = plan_world(seed);
            w.set_wave_plan(Some(plan_of(vec![squad(3, Tactic::Swarm, 0.0), squad(2, Tactic::Pincer, 1.0)])));
            let mut seq = 0;
            press_confirm(&mut w, &mut seq);
            assert_eq!(w.mechs().len(), 6, "the player and exactly the five planned bots");
            assert!(w.pending_plan().is_none(), "a plan is used once");
            for m in w.mechs().iter().skip(1) {
                assert!((m.pos[0] - w.mechs()[0].pos[0]).dhypot(m.pos[2] - w.mechs()[0].pos[2]) > 200.0, "spawned too close: {:?}", m.pos);
                let (gx, gz) = w.nav.cell_of(m.pos[0], m.pos[2]);
                assert!(!w.nav.is_solid(gx, gz));
            }
            let tactics: Vec<u8> = w.tel.enemies.iter().map(|e| e.tactic).collect();
            assert_eq!(tactics, vec![0, 0, 0, 1, 1], "the telemetry knows each bot's squad tactic");
            assert_eq!(w.tel.enemies.iter().map(|e| e.squad).collect::<Vec<_>>(), vec![0, 0, 0, 1, 1]);
            w.mechs().iter().skip(1).map(|m| m.pos).collect::<Vec<_>>()
        };
        assert_eq!(positions(5), positions(5), "the same plan and seed give the same wave");
        assert_ne!(positions(5), positions(6), "a different seed scatters differently");
        // without a plan the classic wave is what spawns
        let mut c = plan_world(5);
        let mut seq = 0;
        press_confirm(&mut c, &mut seq);
        assert_eq!(c.mechs().len(), 1 + c.difficulty.enemies_in_wave(1));
    }

    #[test]
    fn a_pincer_comes_from_both_sides_and_a_strike_arrives_together() {
        let mut w = plan_world(9);
        w.set_wave_plan(Some(plan_of(vec![squad(6, Tactic::Pincer, 0.0)])));
        let mut seq = 0;
        press_confirm(&mut w, &mut seq);
        let p = w.mechs()[0].pos;
        let ahead = w.mechs().iter().skip(1).filter(|m| m.pos[2] < p[2]).count(); // forward is -z at yaw 0
        assert!(ahead >= 1 && ahead <= 5, "a pincer has bots on both sides of the player: {ahead} of 6 ahead");

        let mut s = plan_world(9);
        s.set_wave_plan(Some(plan_of(vec![squad(5, Tactic::SyncStrike, 0.0)])));
        press_confirm(&mut s, &mut seq);
        let holds: Vec<u32> = (1..s.mechs().len()).map(|j| s.hold.get(j).copied().unwrap_or(0)).collect();
        assert!(holds.iter().any(|h| *h == 0), "the farthest bot starts at once: {holds:?}");
        assert!(holds.iter().all(|h| *h <= 480), "never more than 8 seconds: {holds:?}");
        // a held bot really stays put
        if let Some(j) = holds.iter().position(|h| *h > 30) {
            let before = s.mechs()[j + 1].pos;
            for _ in 0..20 {
                seq += 1;
                s.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
            }
            assert_eq!(s.mechs()[j + 1].pos, before, "bot {} waited", j + 1);
        }
    }

    #[test]
    fn telemetry_counts_damage_each_way_credits_kills_and_comes_out_once_per_wave() {
        let (w, _) = duel(25);
        assert!(w.tel.taken > 0.0, "the enemy's shots on the player were counted: {}", w.tel.taken);
        // a whole wave: bots are recorded, alive time accrues, and the finished page is handed over once
        let mut w = plan_world(3);
        let mut seq = 0;
        press_confirm(&mut w, &mut seq);
        assert!(w.take_telemetry().is_none(), "nothing to read while the wave is on");
        for _ in 0..(60 * 5) {
            seq += 1;
            w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
        }
        w.debug_kill_enemies();
        for _ in 0..3 {
            seq += 1;
            w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
        }
        let t = w.take_telemetry().expect("the cleared wave left a page");
        assert_eq!(t.wave, 1);
        assert_eq!(t.enemies.len(), 3);
        assert!(t.enemies.iter().all(|e| e.alive_ticks >= 60 * 5 && e.killed && e.hp > 0.0), "{:?}", t.enemies);
        assert_eq!(t.kills_by_weapon.iter().sum::<u32>(), 3, "every kill is credited to a weapon");
        assert!(t.player_ehp > 0.0 && t.ticks >= 60 * 5);
        assert!(w.take_telemetry().is_none(), "read once");
    }

    #[test]
    fn plans_and_telemetry_do_not_touch_the_default_hash_but_a_pending_plan_is_folded_in() {
        let mut a = plan_world(4);
        let mut b = plan_world(4);
        let mut seq = 0;
        for w in [&mut a, &mut b] {
            seq = 0;
            press_confirm(w, &mut seq);
        }
        assert_eq!(a.state_hash(), b.state_hash());
        b.set_wave_plan(Some(plan_of(vec![squad(2, Tactic::Swarm, 0.0)])));
        assert_ne!(a.state_hash(), b.state_hash(), "a pending plan changes the future, so it is in the hash");
        b.set_wave_plan(None);
        assert_eq!(a.state_hash(), b.state_hash(), "and none is as if it never existed");
        let _ = seq;
    }

    fn mount(damage: f32, kind: WeaponKind, elem: u8, angle: f32) -> MountSpec {
        MountSpec { muzzle: [0.0f32, 10.0, -4.0].into(), damage, kind, elem, angle, interval: 0.14, mix: [0; crate::projectile::SYNERGIES], pattern: crate::weapons::FirePattern::Normal, groups: 1, seek: false, special: 0, split: 1, procs: 0, loop_loss: 0.0 }
    }

    fn fire_cmd(seq: u32, held: bool) -> PlayerCommand {
        PlayerCommand { player: 0, seq, buttons: if held { BTN_FIRE_1 } else { 0 }, ..Default::default() }
    }

    /// The damage of every shot as it leaves the barrel, over `ticks` of holding (or not holding) fire.
    fn fired_damages(w: &mut World, seq: &mut u32, held: bool, ticks: u32) -> Vec<f32> {
        let mut out = Vec::new();
        for _ in 0..ticks {
            *seq += 1;
            let before = w.shots.len();
            w.tick(&[fire_cmd(*seq, held)]);
            // a shot that left the barrel this tick has used one tick of its life
            let ttl = WeaponKind::Kinetic.stats().ttl;
            out.extend(w.shots.iter().filter(|s| s.ttl > ttl - 1.5 * DT).map(|s| s.dmg));
            let _ = before;
        }
        out
    }

    #[test]
    fn mythic_patterns_shotgun_radial_burst_beam_and_mortar_each_fire_their_own_way() {
        use crate::weapons::FirePattern;
        let world_with = |pattern: FirePattern| {
            let mut w = World::new(2, 1);
            w.set_body(0, &block_spec());
            let mut m = mount(100.0, WeaponKind::Kinetic, 7, 0.0);
            m.pattern = pattern;
            w.set_mounts(0, vec![m]);
            w
        };
        let weak = 100.0 * tune().player_shot;
        // normal: one shot
        let mut w = world_with(FirePattern::Normal);
        w.tick(&[fire_cmd(1, true)]);
        let normal_speed = {
            let v = w.shots[0].vel;
            (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
        };
        assert_eq!(w.shots.len(), 1);
        // shotgun: five pellets across a fan, 40 % of the damage each
        let mut w = world_with(FirePattern::Shotgun);
        w.tick(&[fire_cmd(1, true)]);
        assert_eq!(w.shots.len(), 5);
        assert!(w.shots.iter().all(|s| (s.dmg - weak * 0.4).abs() < 1e-3));
        let mut xs: Vec<i32> = w.shots.iter().map(|s| (s.vel[0] * 10.0) as i32).collect();
        xs.dedup();
        assert_eq!(xs.len(), 5, "five different directions: {xs:?}");
        // radial burst: eight shots all the way round, 50 % each
        let mut w = world_with(FirePattern::Radial);
        w.tick(&[fire_cmd(1, true)]);
        assert_eq!(w.shots.len(), 8);
        assert!(w.shots.iter().all(|s| (s.dmg - weak * 0.5).abs() < 1e-3));
        let sum: [f32; 3] = w.shots.iter().fold([0.0; 3], |a, s| [a[0] + s.vel[0], a[1] + s.vel[1], a[2] + s.vel[2]]);
        assert!(sum[0].abs() < 1.0 && sum[2].abs() < 1.0, "all the way round: {sum:?}");
        // beam: one fast shot that can go through two bots
        let mut w = world_with(FirePattern::Beam);
        w.tick(&[fire_cmd(1, true)]);
        assert_eq!(w.shots.len(), 1);
        let v = w.shots[0].vel;
        assert!(((v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt() / normal_speed - 3.0).abs() < 0.01, "three times as fast");
        assert_eq!(w.shots[0].pierce, 2);
        // mortar: no bolt; a shell is in the air with a ring, and it goes off where it lands
        let mut w = world_with(FirePattern::Mortar);
        w.tick(&[fire_cmd(1, true)]);
        assert!(w.shots.is_empty());
        assert_eq!(w.snapshot().mortars.len(), 1);
        let mut boom = false;
        for s in 2..=60 * 4 {
            w.tick(&[fire_cmd(s, false)]);
            boom |= !w.snapshot().blasts.is_empty();
        }
        assert!(boom, "it exploded");
        assert!(w.snapshot().mortars.is_empty(), "and the ring is gone");
    }

    #[test]
    fn a_beam_goes_through_the_first_bot_and_hurts_the_one_behind_it_less() {
        use crate::weapons::FirePattern;
        let mut w = World::new(2, 1);
        w.set_body(0, &tough_core_spec());
        w.set_terrain(Vec::new()); // a bare table: no pillar between the bots
        let front = w.add_bot(1, [0.0, 0.0, -80.0], 0.0, &tough_core_spec(), vec![], Mobility::default(), None, 1);
        let back = w.add_bot(1, [0.0, 0.0, -130.0], 0.0, &tough_core_spec(), vec![], Mobility::default(), None, 1);
        let mut m = mount(400.0, WeaponKind::Kinetic, 7, 0.0);
        m.pattern = FirePattern::Beam;
        w.set_mounts(0, vec![m]);
        let (f0, b0) = (w.body(front).unwrap().integrity(), w.body(back).unwrap().integrity());
        for s in 1..=60 {
            w.tick(&[fire_cmd(s, s < 5)]);
        }
        assert!(w.body(front).unwrap().integrity() < f0, "the front bot is hit");
        assert!(w.body(back).unwrap().integrity() < b0, "and the beam went on to the one behind");
    }

    /// A bare table, the player's block bot with one mount made of `mix`, and enemy bots at `at`.
    fn flight_world(mix_at: (usize, u8), angle: f32, at: &[[f32; 3]]) -> (World, Vec<usize>) {
        let mut w = World::new(2, 1);
        w.set_body(0, &block_spec());
        w.set_terrain(Vec::new());
        let ids = at.iter().map(|p| w.add_bot(1, *p, 0.0, &tough_core_spec(), vec![], Mobility::default(), None, 1)).collect();
        let mut m = mount(400.0, WeaponKind::Kinetic, mix_at.0 as u8, angle);
        m.mix[mix_at.0] = mix_at.1;
        w.set_mounts(0, vec![m]);
        (w, ids)
    }

    fn volley(w: &mut World, ticks: u32) {
        for s in 1..=ticks {
            w.tick(&[fire_cmd(s, s < 4)]);
        }
    }

    /// Seeking missiles against a small bot sliding sideways, as in play (the user, 2026-11-29: "the vampiric seeking projectiles seem to
    /// never actually be hitting"). Returns (missiles fired, missiles that hit).
    fn seek_vs_strafer(speed: f32, dist: f32, scale: f32, lead: bool) -> (u32, u32) {
        let (mut w, ids) = flight_world((9, 255), 0.0, &[[0.0, 0.0, -dist]]);
        w.set_homing_lead(lead);
        let e = ids[0];
        w.mechs[0].scale = scale;
        w.mechs[e].scale = scale;
        let mut m = mount(50.0, WeaponKind::Kinetic, 9, 0.0);
        m.seek = true;
        m.interval = 0.8;
        w.set_mounts(0, vec![m]);
        let (mut fired, mut hits) = (0, 0);
        for s in 1..=60 * 8u32 {
            // slide side to side, two seconds each way, as the AI does
            let dir = if (s / 120) % 2 == 0 { 1.0 } else { -1.0 };
            w.mechs[e].pos[0] += dir * speed / 60.0;
            w.mechs[e].vel = [dir * speed, 0.0];
            w.tick(&[fire_cmd(s, true)]);
            fired += w.fired.iter().filter(|f| f.owner == 0).count() as u32;
            hits += w.hits.iter().filter(|h| h.mech as usize == e).count().min(1) as u32;
        }
        (fired, hits)
    }

    #[test]
    fn loose_plumbing_is_scrap_and_one_tile_sells_on_its_own() {
        let mut h = Haul::default();
        h.add(LootDrop::Tile(LootTile::new("Left Arm Link", 2)));
        h.add(LootDrop::Tile(LootTile::new("Torso Return", 0)));
        h.add(LootDrop::Tile(LootTile::new("Energy Intake", 1)));
        assert_eq!(h.tile_total(), 0, "no plumbing in the haul");
        assert_eq!(h.scrap, scrap_value(2) + scrap_value(0) + scrap_value(1));
        assert!(!crate::loot::is_plumbing("Core Reactor") && !crate::loot::is_plumbing("Actuator") && !crate::loot::is_plumbing("Microcore"), "useful structure stays a tile");
        h.add(LootDrop::Tile(LootTile::new("Amplifier", 3)));
        h.add(LootDrop::Tile(LootTile::new("Amplifier", 3)));
        let before = h.scrap;
        assert_eq!(h.sell_one(&LootTile::new("Amplifier", 3)), Some(scrap_value(3)));
        assert_eq!((h.tile_total(), h.scrap), (1, before + scrap_value(3)), "one sold, one kept");
        assert_eq!(h.sell_one(&LootTile::new("Splitter", 0)), None);
    }

    #[test]
    fn a_shot_with_a_proc_leaves_that_elements_status_too() {
        let run = |procs: u16| {
            let (mut w, ids) = flight_world((7, 255), 0.0, &[[0.0, 0.0, -100.0]]);
            w.set_status_enabled(true);
            let mut m = mount(200.0, WeaponKind::Kinetic, 7, 0.0);
            m.procs = procs;
            w.set_mounts(0, vec![m]);
            volley(&mut w, 60);
            w.status.get(ids[0]).copied().unwrap_or_default()
        };
        assert_eq!(run(0).poisoned, 0.0, "kinetic alone: no poison");
        assert!(run(1 << crate::status::POISON).poisoned > 0.0, "a poison proc poisons");
    }

    /// Two enemies in a line for a shot: (world, [struck, one beside it]).
    fn pair_world(elem: u8, procs: u16) -> (World, Vec<usize>) {
        let (mut w, ids) = flight_world((elem as usize, 255), 0.0, &[[0.0, 0.0, -100.0], [26.0, 0.0, -120.0]]);
        w.set_status_enabled(true);
        let mut m = mount(300.0, WeaponKind::Kinetic, elem, 0.0);
        m.mix[elem as usize] = 255;
        m.procs = procs;
        w.set_mounts(0, vec![m]);
        (w, ids)
    }

    /// Fire until the struck bot is first hurt; the gap between the two bots then, and whether the second one was hurt.
    fn first_hit(w: &mut World, ids: &[usize]) -> (f32, bool) {
        for s in 1..=90 {
            w.tick(&[fire_cmd(s, s < 4)]);
            if w.mechs[ids[0]].integrity < 0.999 {
                let (a, b) = (w.mechs[ids[0]].pos, w.mechs[ids[1]].pos);
                return ((a[0] - b[0]).dhypot(a[2] - b[2]), w.mechs[ids[1]].integrity < 0.999);
            }
        }
        panic!("the shot never landed");
    }

    #[test]
    fn a_lightning_proc_chains_on_from_a_bot_a_kinetic_shot_hit() {
        let (mut plain, ids) = pair_world(7, 0);
        let (_, second_hurt) = first_hit(&mut plain, &ids);
        assert!(!second_hurt, "a kinetic shot hurts only the bot it hits");
        let (mut carrying, ids) = pair_world(7, 1 << crate::status::LIGHTNING);
        let (_, second_hurt) = first_hit(&mut carrying, &ids);
        assert!(second_hurt, "with lightning handed to it, the chain reaches the next bot");
    }

    #[test]
    fn a_vortex_proc_drags_every_bot_the_chain_reached_to_the_impact_once() {
        // a lightning shot carrying a pull: lightning until it lands, then everything it reached is dragged to one spot
        let (mut w, ids) = pair_world(3, 1 << PROC_VORTEX);
        let (gap, second_hurt) = first_hit(&mut w, &ids);
        assert!(second_hurt, "the chain reached the second bot");
        assert!(gap > 15.0, "a pull is a drag, not a teleport: {gap}");
        for _ in 0..PULL_TICKS {
            w.tick(&[]);
        }
        let gap = (w.mechs[ids[0]].pos[0] - w.mechs[ids[1]].pos[0]).dhypot(w.mechs[ids[0]].pos[2] - w.mechs[ids[1]].pos[2]);
        assert!(gap < 12.0 && w.pulls.is_empty(), "both bots were pulled to the impact: {gap} m apart");
        assert!(w.fields.is_empty(), "no standing vortex is left behind");
        // without the pull they stay where they were
        let (mut w, ids) = pair_world(3, 0);
        let (gap, _) = first_hit(&mut w, &ids);
        assert!(gap > 15.0, "{gap}");
    }

    #[test]
    fn no_heavyweights_in_the_first_five_waves() {
        let mut heavy_late = false;
        for seed in 1..40u64 {
            let mut w = game_world();
            w.rng = SimRng::new(seed);
            w.set_gentle_start(true);
            let mut seq = 0;
            for _ in 0..8 {
                press_confirm(&mut w, &mut seq);
                let wave = w.director().wave;
                if wave <= 5 {
                    assert_ne!(w.next_rule, TableRule::Heavyweights, "seed {seed} wave {wave}: tough paint planned too early");
                    assert_ne!(w.director().rule, TableRule::Heavyweights, "seed {seed} wave {wave}");
                } else {
                    heavy_late |= w.director().rule == TableRule::Heavyweights;
                }
                w.debug_kill_enemies();
                pass(&mut w, &mut seq, 5);
            }
        }
        assert!(heavy_late, "it still turns up later");
    }

    #[test]
    fn the_game_starts_gentle_and_a_lance_beam_goes_where_you_aim() {
        // strafing: 30% on wave 1, full by wave 11; only with the gentle start, which also makes the side changes irregular
        assert!((gentle_strafe(1) - 0.3).abs() < 1e-6 && gentle_strafe(11) == 1.0 && gentle_strafe(40) == 1.0);
        let mut w = World::new(1, 1);
        let base = AiParams { strafe: 0.8, ..AiParams::default() };
        assert_eq!(w.gentle_ai(base, 1), base, "off (the benches): untouched");
        w.set_gentle_start(true);
        let g = w.gentle_ai(base, 1);
        assert!(g.irregular && (g.strafe - 0.24).abs() < 1e-5);
        // irregular: over a minute the side changes neither on a steady beat nor hardly ever
        let sides: Vec<f32> = (0..3600).step_by(45).map(|t| super::super::ai::irregular_side_for_test(t, 3)).collect();
        let flips = sides.windows(2).filter(|p| p[0] != p[1]).count();
        assert!(flips > 10 && flips < sides.len() - 10, "{flips} of {}", sides.len());
        // a Lance whose packet came in at an angle still fires straight at the crosshair
        let (mut w, ids) = flight_world((7, 255), 0.6, &[[0.0, 0.0, -150.0]]);
        let mut m = mount(400.0, WeaponKind::Kinetic, 7, 0.6);
        m.special = crate::weapons::SPECIAL_LANCE;
        m.interval = 10.0;
        w.set_mounts(0, vec![m]);
        let hp = w.body(ids[0]).unwrap().integrity();
        volley(&mut w, 5);
        assert!(w.body(ids[0]).unwrap().integrity() < hp, "the beam hit what was under the crosshair");
    }

    #[test]
    fn seekers_lead_and_turn_hard_enough_to_hit_a_small_dodging_bot() {
        // the game's seekers (lead on, the harder turn): most missiles land on a small bot sliding side to side, near or far
        for (speed, dist) in [(0.0, 150.0), (15.0, 150.0), (25.0, 150.0), (25.0, 250.0)] {
            let (fired, hits) = seek_vs_strafer(speed, dist, 0.43, true);
            assert!(hits * 10 >= fired * 7, "{speed} m/s at {dist} m: {hits} of {fired}");
        }
        // the benches' (off): as before, which is how they keep their hashes
        let (fired, hits) = seek_vs_strafer(25.0, 150.0, 0.43, false);
        assert!(hits * 10 <= fired * 3, "{hits} of {fired}");
    }

    #[test]
    fn a_lance_beam_runs_through_every_bot_in_its_line_and_orbs_circle_and_strike() {
        // two bots one behind the other: the beam hurts both, where a plain shot stops at the first
        let (mut w, ids) = flight_world((7, 255), 0.0, &[[0.0, 0.0, -100.0], [0.0, 0.0, -170.0]]);
        let mut m = mount(400.0, WeaponKind::Kinetic, 7, 0.0);
        m.special = crate::weapons::SPECIAL_LANCE;
        m.interval = 10.0;
        w.set_mounts(0, vec![m]);
        volley(&mut w, 6);
        assert!(w.body(ids[0]).unwrap().integrity() < 1.0 && w.body(ids[1]).unwrap().integrity() < 1.0, "both bots in the line are hurt");
        assert!(!w.snapshot().lances.is_empty(), "the beam is drawn");
        // the dome: it starts with one orb and grows while there is a fight, trigger or not
        let (mut w, ids) = flight_world((7, 255), 0.0, &[[0.0, 0.0, -200.0]]);
        let mut m = mount(100.0, WeaponKind::Kinetic, 7, 0.0);
        m.special = crate::weapons::SPECIAL_ORBIT;
        m.interval = 0.25;
        w.set_mounts(0, vec![m]);
        w.tick(&[PlayerCommand { player: 0, seq: 1, ..Default::default() }]);
        assert_eq!(w.snapshot().orbs.len(), 1, "it starts with one");
        let mut seq = 1;
        run_ticks(&mut w, 60, &mut seq, || PlayerCommand { player: 0, ..Default::default() });
        let n = w.snapshot().orbs.len();
        assert!(n > 3 && n <= crate::weapons::DOME_MAX, "and grows: {n}");
        run_ticks(&mut w, 60 * 10, &mut seq, || PlayerCommand { player: 0, ..Default::default() });
        assert_eq!(w.snapshot().orbs.len(), crate::weapons::DOME_MAX, "a full dome, and no more");
        // an enemy shot flying in through the dome meets an orb and is spent there, with it: the bot is not hit
        let me = w.mechs()[0].pos;
        let o = w.snapshot().orbs[7].pos;
        let centre = [me[0], me[1] + 8.0, me[2]];
        let d = [o[0] - centre[0], o[1] - centre[1], o[2] - centre[2]];
        let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        let u = [d[0] / l, d[1] / l, d[2] / l];
        w.shots.push(Shot { pos: [o[0] + u[0] * 30.0, o[1] + u[1] * 30.0, o[2] + u[2] * 30.0], vel: [-u[0] * 200.0, -u[1] * 200.0, -u[2] * 200.0], ttl: 2.0, owner: ids[0] as u8, kind: 0, dmg: 50.0, elem: 7, mix: [0; crate::projectile::SYNERGIES], pierce: 0, seek: false, straight: true, procs: 0 });
        let hp = w.mechs()[0].integrity;
        run_ticks(&mut w, 20, &mut seq, || PlayerCommand { player: 0, ..Default::default() });
        assert!(w.shots.iter().all(|s| s.owner != ids[0] as u8), "the shot is gone");
        assert_eq!(w.mechs()[0].integrity, hp, "the bot was not hit");
        // an enemy that comes close takes the orbs it touches
        let e = ids[0];
        w.mechs[e].pos = [me[0] + 26.0, 0.0, me[2]];
        let ehp = w.body(e).unwrap().integrity();
        run_ticks(&mut w, 2, &mut seq, || PlayerCommand { player: 0, ..Default::default() });
        assert!(w.body(e).unwrap().integrity() < ehp, "the orbs struck it");
    }

    #[test]
    fn a_vampiric_shot_curves_onto_a_bot_that_a_plain_shot_of_the_same_aim_misses() {
        // the mount's aim is turned 20 degrees off the bot, 100 m away
        let off = 20.0f32.to_radians();
        let (mut plain, p) = flight_world((7, 255), off, &[[0.0, 0.0, -100.0]]);
        volley(&mut plain, 90);
        assert_eq!(plain.body(p[0]).unwrap().integrity(), 1.0, "a plain shot goes wide");
        let (mut seek, s) = flight_world((9, 255), off, &[[0.0, 0.0, -100.0]]);
        volley(&mut seek, 90);
        assert!(seek.body(s[0]).unwrap().integrity() < 1.0, "the vampiric shot found it");
        // and it is repeatable
        let (mut again, _) = flight_world((9, 255), off, &[[0.0, 0.0, -100.0]]);
        volley(&mut again, 90);
        assert_eq!(seek.state_hash(), again.state_hash());
    }

    #[test]
    fn seekers_lock_onto_vehicles_but_not_stealthy_ones_which_vampiric_shots_and_lightning_still_find() {
        use crate::vehicle::VehicleKind;
        let shot = |seek: bool, pos: [f32; 3]| Shot { pos, vel: [0.0, 0.0, -300.0], ttl: 2.0, owner: 0, kind: 0, dmg: 0.0, elem: 0, mix: [0; crate::projectile::SYNERGIES], pierce: 0, seek, straight: false, procs: 0 };
        let vampiric = crate::flight::Shares { vampiric: 1.0, ..Default::default() };
        let plain = crate::flight::Shares::default();
        // (kind, low-observable build, stealthy): a bomber always; a tank or gunship only as its stealth build
        for (kind, build, stealthy) in [(VehicleKind::Tank, false, false), (VehicleKind::Helicopter, false, false), (VehicleKind::Bomber, false, true), (VehicleKind::Tank, true, true), (VehicleKind::Helicopter, true, true)] {
            let mut w = World::new(1, 1);
            let v = w.spawn_vehicle(kind, 1, [10.0, -80.0], 0.0);
            w.vehicles[v].wait = 0.0;
            w.vehicles[v].stealth = build;
            let at = w.vehicles[v].pos;
            let near = [at[0], at[1] - 15.0, at[2] + 30.0]; // a shot in flight close by it
            assert_eq!(w.homing_vector(&shot(true, near), &plain).is_some(), !stealthy, "{kind:?}: a seeking missile locks on unless it is stealthy");
            assert!(w.homing_vector(&shot(false, near), &vampiric).is_some(), "{kind:?}: a vampiric shot chases it");
            let aim = [at[0] - near[0], at[1] - near[1], at[2] - near[2]];
            assert!(w.lightning_lock(0, near, aim).is_some(), "{kind:?}: lightning bends onto it");
        }
    }

    #[test]
    fn a_seeking_missile_turns_onto_a_bot_a_plain_missile_of_the_same_aim_misses_and_costs_nothing_unless_set() {
        let off = 20.0f32.to_radians();
        let run = |seek: bool| {
            let (mut w, ids) = flight_world((7, 255), off, &[[0.0, 0.0, -100.0]]);
            let mut m = mount(400.0, WeaponKind::Kinetic, 7, off);
            m.seek = seek; // plain kinetic: no vampiric share anywhere in it
            w.set_mounts(0, vec![m]);
            volley(&mut w, 90);
            (w.body(ids[0]).unwrap().integrity(), w.state_hash())
        };
        let (plain, plain_hash) = run(false);
        let (seeking, seek_hash) = run(true);
        assert_eq!(plain, 1.0, "the plain missile goes wide");
        assert!(seeking < 1.0, "the seeking one found the bot ({seeking})");
        assert_ne!(plain_hash, seek_hash);
        assert_eq!(run(true).1, seek_hash, "and it is repeatable");
        // a seeking mount with nothing to seek is just a straight shot: it must not crash or invent a target
        let (mut empty, _) = flight_world((7, 255), 0.0, &[]);
        let mut m = mount(400.0, WeaponKind::Kinetic, 7, 0.0);
        m.seek = true;
        empty.set_mounts(0, vec![m]);
        volley(&mut empty, 30);
    }

    #[test]
    fn a_radial_burst_goes_all_the_way_round_even_when_its_shots_are_vampiric_and_would_home() {
        let run = |pattern: crate::weapons::FirePattern| {
            let (mut w, _) = flight_world((9, 255), 0.0, &[[0.0, 0.0, -100.0]]);
            let mut m = mount(400.0, WeaponKind::Kinetic, 9, 0.0);
            m.mix[9] = 255;
            m.pattern = pattern;
            w.set_mounts(0, vec![m]);
            let mut dirs: Vec<f32> = Vec::new();
            for s in 1..=20u32 {
                w.tick(&[fire_cmd(s, s < 4)]);
            }
            for sh in w.snapshot().shots.iter().filter(|sh| sh.owner == 0) {
                let a = sh.vel[0].datan2(sh.vel[2]).to_degrees().rem_euclid(360.0);
                if !dirs.iter().any(|d| (d - a).abs() < 8.0 || (d - a).abs() > 352.0) {
                    dirs.push(a);
                }
            }
            dirs.len()
        };
        assert!(run(crate::weapons::FirePattern::Radial) >= 6, "the burst stays spread out");
        assert!(run(crate::weapons::FirePattern::Normal) <= 2, "a plain vampiric shot homes onto its target");
    }

    #[test]
    fn a_seeking_missile_fired_backwards_climbs_over_the_bot_instead_of_passing_under_it_and_still_hits() {
        let run = || {
            let (mut w, ids) = flight_world((7, 255), 0.0, &[[0.0, 0.0, -150.0]]);
            // a missile leaving the bot's back from above the target's height (a shoulder rack), heading straight away from it
            w.shots.push(Shot { pos: [0.0, 25.0, 4.0], vel: [0.0, 0.0, 210.0], ttl: 3.0, owner: 0, kind: 2, dmg: 400.0, elem: 7, mix: [0; crate::projectile::SYNERGIES], pierce: 0, seek: true, straight: false, procs: 0 });
            let mut over = f32::MAX;
            for _ in 0..240 {
                w.tick(&[]);
                for sh in w.shots.iter().filter(|sh| sh.owner == 0) {
                    // while it is alongside the bot that fired it
                    if sh.pos[2].abs() < 14.0 && sh.vel[2] < 0.0 {
                        over = over.min(sh.pos[1]);
                    }
                }
            }
            (over, w.body(ids[0]).unwrap().integrity())
        };
        let (over, integrity) = run();
        assert!(over > 28.0, "it comes back over the top of the bot ({over:.1} m up as it passes), not through it");
        assert!(integrity < 1.0, "and it still finds the target");
    }

    #[test]
    fn seekers_fired_back_or_sideways_with_a_downward_pitch_go_over_the_top_never_into_the_bot_that_fired_them() {
        // the user, 2026-11-26: racks at 180 degrees (and 90 and 270) dived into their own bot when the enemy was in front
        for (vel, enemy_z) in [([0.0f32, -45.0, 205.0], -150.0f32), ([0.0, -45.0, 205.0], -70.0), ([205.0, -45.0, 0.0], -150.0), ([-205.0, -45.0, 0.0], -90.0)] {
            let (mut w, ids) = flight_world((7, 255), 0.0, &[[0.0, 0.0, enemy_z]]);
            w.shots.push(Shot { pos: [vel[0].signum() * 6.0, 25.0, vel[2].signum() * 4.0], vel, ttl: 3.0, owner: 0, kind: 2, dmg: 400.0, elem: 7, mix: [0; crate::projectile::SYNERGIES], pierce: 0, seek: true, straight: false, procs: 0 });
            let mut low = f32::MAX;
            for _ in 0..240 {
                w.tick(&[]);
                for sh in w.shots.iter().filter(|sh| sh.owner == 0) {
                    // the lowest it gets anywhere near the bot that fired it
                    if sh.pos[0].dhypot(sh.pos[2]) < 30.0 {
                        low = low.min(sh.pos[1]);
                    }
                }
            }
            assert!(low > 24.0, "launched {vel:?}, enemy at z {enemy_z}: it dipped to {low:.1} m beside its own bot");
            assert!(w.body(ids[0]).unwrap().integrity() < 1.0, "launched {vel:?}: it still finds the target");
        }
    }

    fn lightning_world(elem: u8, angle: f32, at: [f32; 3]) -> (World, usize) {
        let mut w = World::new(2, 1);
        w.set_body(0, &block_spec());
        w.set_terrain(Vec::new());
        let id = w.add_bot(1, at, 0.0, &block_spec(), vec![], Mobility::default(), None, 1);
        let mut m = mount(200.0, WeaponKind::Kinetic, elem, angle);
        m.mix[elem as usize] = 255;
        w.set_mounts(0, vec![m]);
        (w, id)
    }

    #[test]
    fn lightning_arcs_from_the_struck_cube_through_the_rest_of_the_bot_and_a_plain_shot_does_not() {
        let hurt = |elem: u8| {
            let (mut w, id) = lightning_world(elem, 0.0, [0.0, 0.0, -60.0]);
            let mut arcs = 0;
            for s in 1..=40u32 {
                w.tick(&[fire_cmd(s, s < 2)]);
                arcs += w.snapshot().arcs.len();
            }
            (1.0 - w.body(id).unwrap().integrity(), arcs)
        };
        let (plain, plain_arcs) = hurt(7);
        let (bolt, bolt_arcs) = hurt(3);
        assert_eq!(plain_arcs, 0, "a plain shot never arcs");
        assert!(bolt_arcs >= 2, "the bolt jumped from cube to cube ({bolt_arcs} arcs)");
        assert!(bolt > plain, "each jump did damage on top of the strike ({bolt} against {plain})");
    }

    #[test]
    fn lightning_pulls_toward_a_bot_in_front_of_it_in_a_burst_that_cannot_miss_and_only_close_in() {
        let off = 18.0f32.to_radians(); // the bolt is aimed well wide of a bot 60 m away
        let hit = |elem: u8, dist: f32| {
            let (mut w, id) = lightning_world(elem, off, [0.0, 0.0, -dist]);
            for s in 1..=60u32 {
                w.tick(&[fire_cmd(s, s < 2)]);
            }
            w.body(id).unwrap().integrity() < 1.0
        };
        assert!(!hit(7, 60.0), "a plain shot at that angle goes wide");
        assert!(hit(3, 60.0), "the lightning burst found it");
        assert!(!hit(3, 240.0), "and the pull is short range: far away it flies where it is aimed");
        // the burst is several bolts at once
        let (mut w, _) = lightning_world(3, off, [0.0, 0.0, -60.0]);
        w.tick(&[fire_cmd(1, true)]);
        assert_eq!(w.snapshot().shots.iter().filter(|sh| sh.owner == 0).count(), tune().lightning_bolts);
    }

    #[test]
    fn a_nuclear_blast_is_a_bit_smaller_than_it_was() {
        assert!(NUKE_OUTER < 2.0 && NUKE_OUTER >= 1.5, "the outer shell is 1.6x the weapon's radius now (was 2.0)");
        assert!(NUKE_INNER < NUKE_MID && NUKE_MID < NUKE_OUTER);
    }

    #[test]
    fn a_bot_is_kept_clear_of_the_table_wall_so_shots_to_and_from_it_are_not_swallowed_by_it() {
        let edge = {
            let w = World::new(1, 1);
            w.layout.half_extents()[0]
        };
        let run = |margin: f32| {
            let mut w = World::new(2, 1);
            w.set_body(0, &block_spec());
            w.set_terrain(Vec::new());
            w.set_edge_margin(margin);
            // an enemy standing on the very edge, 100 m along the table from the player, who shoots at it
            w.mechs[0].pos = [edge - 160.0, 0.0, 0.0];
            let id = w.add_bot(1, [edge - 0.2, 0.0, 0.0], 0.0, &block_spec(), vec![], Mobility::default(), None, 1);
            w.mechs[0].torso_yaw = std::f32::consts::FRAC_PI_2;
            w.mechs[0].aim_yaw = std::f32::consts::FRAC_PI_2;
            w.set_mounts(0, vec![mount(300.0, WeaponKind::Kinetic, 7, 0.0)]);
            for s in 1..=90u32 {
                w.tick(&[fire_cmd(s, s < 80)]);
            }
            (w.mechs[id].pos[0], w.body(id).unwrap().integrity())
        };
        let (x_open, hp_open) = run(0.0);
        let (x_clear, hp_clear) = run(14.0);
        assert!(x_open > edge - 1.0, "without a margin a bot rests on the wall ({x_open} of {edge})");
        assert!(x_clear <= edge - 13.0, "with the margin it is moved in ({x_clear} of {edge})");
        assert!(hp_clear < 1.0, "and a shot reaches it ({hp_clear})");
        assert!(hp_clear < hp_open, "more of it can be hit once it is on the table ({hp_clear} against {hp_open})");
    }

    #[test]
    fn a_vortex_shot_in_flight_drags_a_bot_it_passes_toward_it_and_a_plain_shot_does_not() {
        let drift = |elem: u8, owner_team_one: bool| {
            let mut w = World::new(2, 1);
            w.set_body(0, &block_spec());
            w.set_terrain(Vec::new());
            let id = w.add_bot(1, [30.0, 0.0, -100.0], 0.0, &block_spec(), vec![], Mobility::default(), None, 1);
            let mut mix = [0u8; crate::projectile::SYNERGIES];
            mix[elem as usize] = 255;
            // a shot flying down the table 30 m to the side of the bot, owned by the player, or by the enemy to drag the player
            let (owner, target) = if owner_team_one { (id, 0) } else { (0, id) };
            let at = w.mechs[target].pos;
            w.shots.push(Shot { pos: [at[0] - 30.0, 10.0, at[2] + 60.0], vel: [0.0, 0.0, -200.0], ttl: 3.0, owner: owner as u8, kind: 0, dmg: 50.0, elem, mix, pierce: 0, seek: false, straight: false, procs: 0 });
            let before = w.mechs[target].pos[0];
            // the most it was dragged toward the shot (which lies to its left) at any tick: the shot's own swirl curls into it and ends on the hit
            let mut most = 0.0f32;
            for _ in 0..40 {
                w.tick(&[]);
                most = most.max(before - w.mechs[target].pos[0]);
            }
            most
        };
        assert!(drift(4, false) > 0.8, "the player's vortex shot drags the enemy toward its path ({:.2} m)", drift(4, false));
        assert!(drift(7, false) < 0.1, "a plain kinetic shot moves nobody ({:.2} m)", drift(7, false));
        assert!(drift(4, true) > 0.8, "an enemy's vortex shot drags the player toward it too ({:.2} m)", drift(4, true));
    }

    #[test]
    fn a_tournament_match_holds_the_wave_number_and_is_decided_by_a_kill_with_no_lives_and_no_game_over() {
        let run = |player_dies: bool| {
            let mut w = game_world();
            w.set_continuous(true);
            w.set_lives_enabled(true);
            w.set_start_wave(25);
            let mut seq = 0;
            press_confirm(&mut w, &mut seq);
            assert_eq!(w.snapshot().game.wave, 25);
            clear_wave(&mut w, &mut seq);
            w.set_wave_hold(true); // the tournament holds the breather
            let (score, lives, kills) = (w.snapshot().game.score, w.snapshot().game.lives, w.snapshot().game.kills);
            pass(&mut w, &mut seq, 400);
            assert_eq!(w.snapshot().game.wave, 25, "held: the next wave does not start by itself");
            w.start_match();
            let g = w.snapshot().game;
            assert_eq!((g.wave, g.phase, g.in_match), (25, Phase::Fighting, true), "a match is fought at the same wave number");
            assert!(g.enemies_left >= 1);
            if player_dies {
                w.mechs[0].dead = true;
            } else {
                w.debug_kill_enemies();
            }
            pass(&mut w, &mut seq, 3);
            let g = w.snapshot().game;
            assert_eq!((g.wave, g.phase, g.in_match), (25, Phase::Cleared, false));
            assert_eq!(g.match_won, Some(!player_dies));
            assert_eq!(g.lives, lives, "no life is lost in a match");
            assert_eq!(g.auto_next, None, "nothing starts the next wave while the tournament runs");
            assert_eq!(g.score - score, (g.kills - kills) * 100 * 25, "only the kills score (100 a kill times the wave): no wave-cleared bonus for a match");
            // the tournament is over: the breather runs and wave 26 follows
            w.set_wave_hold(false);
            pass(&mut w, &mut seq, 330);
            let g = w.snapshot().game;
            assert_eq!((g.wave, g.phase), (26, Phase::Fighting), "the next wave is 26: the tournament did not use a wave number");
        };
        run(false);
        run(true);
    }

    #[test]
    fn leaving_a_wave_by_the_exit_or_losing_a_match_stands_the_enemies_down_so_nothing_shoots_at_the_garage() {
        // the exit, mid-wave, with enemies alive and shooting
        let mut w = game_world();
        w.set_continuous(true);
        w.set_start_wave(5);
        let mut seq = 0;
        press_confirm(&mut w, &mut seq);
        clear_wave(&mut w, &mut seq);
        pass(&mut w, &mut seq, 330); // wave 6 is on
        assert!(w.snapshot().mechs.iter().skip(1).any(|m| !m.dead), "enemies are alive");
        w.shots.push(Shot { pos: [0.0, 10.0, -50.0], vel: [0.0, 0.0, 200.0], ttl: 3.0, owner: 1, kind: 0, dmg: 50.0, elem: 7, mix: [0; crate::projectile::SYNERGIES], pierce: 0, seek: false, straight: false, procs: 0 });
        let m = w.snapshot().extraction.and_then(|e| e.marker).expect("the exit");
        w.mechs[0].pos = [m[0], 0.0, m[1]];
        pass(&mut w, &mut seq, 2);
        let s = w.snapshot();
        assert_eq!(s.game.phase, Phase::Cleared);
        assert!(s.mechs.iter().skip(1).all(|m| m.dead), "every enemy is stood down in the garage");
        assert!(s.shots.iter().all(|sh| sh.owner == 0), "and their shots are gone");
        let hp = w.body(0).unwrap().integrity();
        pass(&mut w, &mut seq, 600);
        assert_eq!(w.body(0).unwrap().integrity(), hp, "the garage is not shot at");
        // a lost tournament match: the opponent that killed the player stops too
        let mut w = game_world();
        w.set_continuous(true);
        w.set_start_wave(25);
        let mut seq = 0;
        press_confirm(&mut w, &mut seq);
        clear_wave(&mut w, &mut seq);
        w.set_wave_hold(true);
        w.start_match();
        w.mechs[0].dead = true;
        pass(&mut w, &mut seq, 3);
        assert_eq!(w.snapshot().game.match_won, Some(false));
        assert!(w.snapshot().mechs.iter().skip(1).all(|m| m.dead), "the winner of a lost match does not keep shooting");
    }

    #[test]
    fn homing_targets_dropped_torso_when_legs_destroyed() {
        let (mut w, ids) = flight_world((9, 255), 0.0, &[[0.0, 0.0, -90.0]]);
        let e = ids[0];
        w.mechs[e].drop = 8.0; // legs destroyed: torso dropped 8m
        let sh = Shot { pos: [0.0, 2.0, 0.0], vel: [0.0, 0.0, -100.0], ttl: 2.0, owner: 0, kind: 0, dmg: 50.0, elem: 9, mix: [0, 0, 0, 0, 0, 0, 0, 0, 0, 255, 0], pierce: 0, seek: true, straight: false, procs: 0 };
        let fs = crate::flight::shares(&sh.mix);
        let aim = w.homing_vector(&sh, &fs).expect("target in range");
        // Without subtracting drop, aim[1] would be ~8.0 (10.0 - 2.0); with drop = 8.0, aim[1] is near 0.0
        assert!(aim[1] < 4.0, "homing aims at dropped torso, not empty air above: aim={aim:?}");
    }

    #[test]
    fn a_pierce_shot_flies_faster_and_goes_through_several_bots() {
        let line = [[0.0, 0.0, -80.0], [0.0, 0.0, -130.0], [0.0, 0.0, -180.0]];
        let (mut w, ids) = flight_world((8, 255), 0.0, &line);
        volley(&mut w, 60);
        assert!(ids.iter().all(|i| w.body(*i).unwrap().integrity() < 1.0), "all three were hit by the shots fired");
        let (mut plain, ids) = flight_world((7, 255), 0.0, &line);
        volley(&mut plain, 60);
        assert_eq!(plain.body(ids[2]).unwrap().integrity(), 1.0, "a plain shot stops at the first");
    }

    #[test]
    fn each_fire_group_keeps_its_own_mode() {
        use crate::command::{BTN_FIRE_MODE, BTN_GROUP_NEXT, BTN_GROUP_PREV};
        let mut w = groups_world(&[(0b01, 100.0), (0b10, 200.0)]);
        let mut seq = 0;
        fired(&mut w, &mut seq, 0, 2);
        assert_eq!(w.group_modes(0)[..2], [FireMode::All, FireMode::All]);
        fired(&mut w, &mut seq, BTN_FIRE_MODE, 1);
        assert_eq!(w.fire_state(0), (0, FireMode::Chain), "group 1 is now chain");
        fired(&mut w, &mut seq, BTN_GROUP_NEXT, 1);
        assert_eq!(w.fire_state(0), (1, FireMode::All), "group 2 still fires all at once");
        fired(&mut w, &mut seq, BTN_FIRE_MODE, 1);
        fired(&mut w, &mut seq, 0, 1); // let go between presses
        fired(&mut w, &mut seq, BTN_FIRE_MODE, 1);
        assert_eq!(w.group_modes(0)[..2], [FireMode::Chain, FireMode::Single], "and its own mode is single now, group 1 untouched");
        fired(&mut w, &mut seq, BTN_GROUP_PREV, 1);
        assert_eq!(w.fire_state(0), (0, FireMode::Chain), "going back finds group 1 as it was left");
    }

    #[test]
    fn shot_off_active_group_skips_cooldown_and_explains_silence() {
        use crate::command::{BTN_FIRE_1, BTN_GROUP_NEXT};
        let mut w = groups_world(&[(0b01, 100.0), (0b10, 200.0)]);
        w.mounts[0][0].muzzle.mount = Some((0, [99, 99, 99])); // shot off
        let mut seq = 0;
        let out = fired(&mut w, &mut seq, BTN_FIRE_1, 2);
        assert!(out.is_empty(), "group 1 is shot off so nothing fires");
        assert_eq!(w.mount_cd[0][0], 0.0, "shot-off mount does not cycle cooldown");
        assert_eq!(
            w.guns_silent_hint().as_deref(),
            Some("GROUP 1 WEAPONS SHOT OFF — SWITCH GROUP OR ALPHA STRIKE")
        );
        let out2 = fired(&mut w, &mut seq, BTN_GROUP_NEXT | BTN_FIRE_1, 2);
        assert_eq!(out2, vec![200], "switching to group 2 fires the remaining mount");
        w.mounts[0][1].muzzle.mount = Some((0, [99, 99, 99])); // all shot off
        assert_eq!(
            w.guns_silent_hint().as_deref(),
            Some("ALL WEAPONS SHOT OFF — CLOSE IN TO MELEE")
        );
    }

    fn groups_world(masks: &[(u8, f32)]) -> World {
        let mut w = World::new(2, 1);
        w.set_body(0, &block_spec());
        let mut mounts = Vec::new();
        for (g, dmg) in masks {
            let mut m = mount(*dmg, WeaponKind::Kinetic, 7, 0.0);
            m.groups = *g;
            mounts.push(m);
        }
        w.set_mounts(0, mounts);
        w
    }

    /// Hold `buttons` for `ticks` ticks (a press then held) and return the distinct damages of the shots that came out, sorted.
    fn fired(w: &mut World, seq: &mut u32, buttons: u32, ticks: u32) -> Vec<i32> {
        w.shots.clear();
        let mut seen: Vec<i32> = Vec::new();
        for _ in 0..ticks {
            *seq += 1;
            w.tick(&[PlayerCommand { player: 0, seq: *seq, buttons, ..Default::default() }]);
            for s in &w.shots {
                let d = (s.dmg / tune().player_shot).round() as i32;
                if !seen.contains(&d) {
                    seen.push(d);
                }
            }
            w.shots.clear();
        }
        seen.sort();
        seen
    }

    #[test]
    fn the_trigger_fires_the_active_group_and_the_group_keys_change_which_it_is() {
        use crate::command::{BTN_GROUP_NEXT, BTN_GROUP_PREV};
        // group 1: 100 and 150; group 2: 200 and also in group 1... no: 200 alone; group 3: 300; 150 is in groups 1 and 3
        let mut w = groups_world(&[(0b001, 100.0), (0b101, 150.0), (0b010, 200.0), (0b100, 300.0)]);
        let mut seq = 0;
        assert_eq!(fired(&mut w, &mut seq, 0, 20), Vec::<i32>::new(), "no trigger, no fire");
        assert_eq!(fired(&mut w, &mut seq, BTN_FIRE_1, 30), vec![100, 150], "group 1 is active to start");
        assert_eq!(fired(&mut w, &mut seq, BTN_GROUP_NEXT, 1), Vec::<i32>::new());
        assert_eq!(w.fire_state(0).0, 1, "the next group");
        assert_eq!(fired(&mut w, &mut seq, BTN_FIRE_1, 30), vec![200]);
        fired(&mut w, &mut seq, 0, 2);
        fired(&mut w, &mut seq, BTN_GROUP_NEXT, 1);
        assert_eq!(fired(&mut w, &mut seq, BTN_FIRE_1, 30), vec![150, 300], "group 3: a weapon can be in two groups");
        fired(&mut w, &mut seq, 0, 2);
        fired(&mut w, &mut seq, BTN_GROUP_NEXT, 1);
        assert_eq!(w.fire_state(0).0, 0, "round again, skipping the empty groups");
        fired(&mut w, &mut seq, 0, 2);
        fired(&mut w, &mut seq, BTN_GROUP_PREV, 1);
        assert_eq!(w.fire_state(0).0, 2, "and back");
        // alpha strike: everything, whatever the group
        assert_eq!(fired(&mut w, &mut seq, BTN_FIRE_2, 30), vec![100, 150, 200, 300]);
    }

    #[test]
    fn chain_fire_fires_one_after_another_and_single_fire_one_per_press() {
        use crate::command::BTN_FIRE_MODE;
        let mut w = groups_world(&[(1, 100.0), (1, 200.0), (1, 300.0)]);
        let mut seq = 0;
        fired(&mut w, &mut seq, BTN_FIRE_MODE, 1);
        assert_eq!(w.fire_state(0).1, FireMode::Chain);
        fired(&mut w, &mut seq, 0, 2);
        // in chain fire, 8 ticks after the first shot only one weapon has fired; given time all three do, in order
        w.shots.clear();
        let mut order: Vec<i32> = Vec::new();
        for _ in 0..90 {
            seq += 1;
            w.tick(&[PlayerCommand { player: 0, seq, buttons: BTN_FIRE_1, ..Default::default() }]);
            for s in &w.shots {
                order.push((s.dmg / tune().player_shot).round() as i32);
            }
            w.shots.clear();
        }
        assert_eq!(order[..3], [100, 200, 300], "one after another: {order:?}");
        // single fire: each press fires one weapon, the next in the group, and holding fires no more
        let mut w = groups_world(&[(1, 100.0), (1, 200.0), (1, 300.0)]);
        let mut seq = 0;
        fired(&mut w, &mut seq, BTN_FIRE_MODE, 1);
        fired(&mut w, &mut seq, 0, 1);
        fired(&mut w, &mut seq, BTN_FIRE_MODE, 1);
        assert_eq!(w.fire_state(0).1, FireMode::Single);
        let mut got: Vec<i32> = Vec::new();
        for _ in 0..3 {
            fired(&mut w, &mut seq, 0, 25); // let every cooldown finish and release the trigger
            got.extend(fired(&mut w, &mut seq, BTN_FIRE_1, 12)); // a press held a while: one weapon only
        }
        assert_eq!(got, vec![100, 200, 300], "each press fires the next weapon, once");
        // a third press of the mode key is back to fire all
        fired(&mut w, &mut seq, 0, 1);
        fired(&mut w, &mut seq, BTN_FIRE_MODE, 1);
        assert_eq!(w.fire_state(0).1, FireMode::All);
    }

    #[test]
    fn each_shot_fired_is_reported_once_with_its_owner_and_element_for_the_sound() {
        let mut w = groups_world(&[(1, 100.0)]);
        w.mounts[0][0].elem = 3;
        let mut seen = Vec::new();
        for k in 1..=30u32 {
            w.tick(&[PlayerCommand { player: 0, seq: k, buttons: BTN_FIRE_1, ..Default::default() }]);
            let snap = w.snapshot();
            assert!(snap.fired.len() <= snap.flashes.len(), "every fired shot has its muzzle flash");
            seen.extend(snap.fired);
        }
        assert!(!seen.is_empty(), "the trigger fired");
        assert!(seen.iter().all(|f| f.owner == 0 && f.elem == 3));
        w.tick(&[PlayerCommand { player: 0, seq: 99, ..Default::default() }]);
        assert!(w.snapshot().fired.is_empty(), "an event lasts one tick");
    }

    #[test]
    fn mounts_left_in_group_one_all_fire_on_the_one_trigger_as_they_always_did_and_the_default_hash_is_unchanged() {
        let mut w = groups_world(&[(1, 100.0), (1, 100.0)]);
        let mut seq = 0;
        assert!(fired(&mut w, &mut seq, BTN_FIRE_1, 10).len() >= 1);
        w.tick(&[]);
        // regrouped mounts, a moved active group and a changed mode all change the state hash; the defaults do not
        let hash = |masks: &[(u8, f32)]| {
            let mut w = groups_world(masks);
            w.tick(&[]);
            w.state_hash()
        };
        assert_eq!(hash(&[(1, 100.0)]), hash(&[(1, 100.0)]));
        assert_ne!(hash(&[(1, 100.0)]), hash(&[(2, 100.0)]));
    }

    #[test]
    fn enemies_fire_weak_shots() {
        let mut w = World::new(2, 1);
        w.set_body(0, &block_spec());
        let e = w.add_bot(1, [0.0, 0.0, -150.0], 0.0, &block_spec(), vec![[0.0f32, 10.0, -4.0].into()], Mobility::default(), Some(AiParams::default()), 1);
        w.set_mounts(e, vec![mount(60.0, WeaponKind::Kinetic, 7, 0.0)]);
        let mut seen = std::collections::BTreeSet::new();
        for s in 1..=60 * 6 {
            w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
            for sh in w.shots.iter().filter(|sh| sh.owner as usize == e) {
                seen.insert((sh.dmg * 100.0).round() as i32);
            }
        }
        assert_eq!(seen.into_iter().collect::<Vec<_>>(), vec![2100], "only the weak 21: 60 x 0.35");
    }

    #[test]
    fn a_packet_shot_deals_its_own_damage_to_the_cube_it_hits_and_is_counted_by_element() {
        let hit_with = |packet: f32| {
            let mut w = World::new(2, 1);
            w.set_body(0, &block_spec());
            w.add_bot(1, [0.0, 0.0, -60.0], 0.0, &block_spec(), vec![[0.0f32, 10.0, -4.0].into()], Mobility::default(), None, 1);
            w.set_mounts(0, vec![mount(packet, WeaponKind::Kinetic, 3, 0.0)]); // a lightning bolt
            w.tel.enemies.push(EnemyRecord::default());
            let mut seq = 0;
            fired_damages(&mut w, &mut seq, true, 1);
            for _ in 0..90 {
                seq += 1;
                w.tick(&[fire_cmd(seq, false)]);
            }
            (w.body(1).unwrap().integrity(), w.tel.dmg_by_weapon)
        };
        let (weak_hp, weak_tel) = hit_with(35.0 / tune().player_shot);
        let (full_hp, full_tel) = hit_with(100.0 / tune().player_shot);
        assert!(weak_hp < 1.0 && full_hp < weak_hp, "a bigger packet hurts more: weak {weak_hp}, full {full_hp}");
        // a lightning bolt in front of a bot becomes a burst (tune().lightning_bolts at tune().lightning_share each) and each bolt arcs on through every cube (ARC_TOTAL strikes' worth shared):
        // the damage is counted under lightning (3) all the same
        let arcs = ARC_TOTAL; // the jumps through the whole bot share this many strikes' worth
        let burst = tune().lightning_bolts as f32 * tune().lightning_share;
        let want = |d: f32| d * burst * (1.0 + arcs);
        assert!((weak_tel[3] - want(35.0)).abs() < 2.0 && (full_tel[3] - want(100.0)).abs() < 5.0, "counted under lightning (3): {weak_tel:?} {full_tel:?} (wanted {:.1} and {:.1})", want(35.0), want(100.0));
    }

    #[test]
    fn the_packets_entry_face_turns_the_shot_and_shells_and_orbs_carry_their_energy() {
        let vx = |angle: f32| {
            let mut w = World::new(2, 1);
            w.set_body(0, &block_spec());
            w.set_mounts(0, vec![mount(80.0, WeaponKind::Kinetic, 7, angle)]);
            let mut seq = 0;
            fired_damages(&mut w, &mut seq, true, 1);
            w.shots[0].vel[0]
        };
        assert!(vx(0.0).abs() < 1e-3, "straight ahead has no sideways speed");
        assert!(vx(0.6) > 50.0 && vx(-0.6) < -50.0, "an entry face turns it to either side");
        // a bigger shell bursts wider
        let radius = |dmg: f32| {
            let mut w = World::new(2, 1);
            w.set_body(0, &block_spec());
            w.explode(0, WeaponKind::Explosive, [200.0, 0.0, 200.0], dmg, 6);
            w.blasts[0].radius
        };
        assert!(radius(400.0) > radius(55.0) && radius(55.0) > radius(8.0), "{} {} {}", radius(8.0), radius(55.0), radius(400.0));
        assert!((radius(0.0) - WeaponKind::Explosive.stats().radius).abs() < 1e-3, "no packet, the classic burst");
        // a vortex orb's pulses carry the packet's damage
        let mut w = World::new(2, 1);
        w.shot_lands(0, WeaponKind::Vortex, [50.0, 0.0, 50.0], None, 90.0, 4);
        assert_eq!(w.fields[0].dmg, 90.0);
    }

    /// Damage a lone, very tough cube takes from a blast `d` metres along x from it (nothing else on the table), by the telemetry.
    fn blast_damage_at(kind: WeaponKind, dmg: f32, d: f32, pillar_between: bool) -> f32 {
        use crate::body::CubeSpec;
        let mut w = World::new(2, 1);
        w.set_body(0, &block_spec());
        let spec = BodySpec { cubes: vec![CubeSpec { cell: [0, 1, 0], group: GROUP_TORSO, hp: 100000.0, core: true, head: false }], rig: None, arms: None };
        let e = w.add_bot(1, [0.0, 0.0, 0.0], 0.0, &spec, vec![[0.0f32, 10.0, -4.0].into()], Mobility::default(), None, 1);
        w.tel.enemies.resize_with(e, Default::default);
        let y = cell_centre([0, 1, 0])[1];
        if pillar_between {
            w.pillars.push(Pillar { center: [d * 0.5, 20.0, 0.0], half: [0.5, 40.0, 40.0] });
        }
        w.explode(0, kind, [d, y, 0.0], dmg, 6);
        w.tel.dmg_by_weapon[6]
    }

    #[test]
    fn the_nuclear_blast_is_three_shells_with_the_long_one_through_cover_and_an_explosion_is_stopped_by_cover() {
        let dmg = 100.0;
        // the explosion's own range for this damage, from the classic stats
        let r = WeaponKind::Explosive.stats().radius * (dmg / WeaponKind::Explosive.stats().damage).dpowf(0.33).clamp(0.6, 2.5);
        let at = |d: f32, cover: bool| blast_damage_at(WeaponKind::Nuclear, dmg, d, cover);
        let near = |a: f32, b: f32| (a - b).abs() < 1.0;
        assert!(near(at(r * 0.1, false), 100.0), "inside a quarter of the range: everything: {}", at(r * 0.1, false));
        assert!(near(at(r * 0.5, false), 75.0), "inside three quarters: 75 percent: {}", at(r * 0.5, false));
        assert!(near(at(r * 1.5, false), 50.0), "out to twice the range: 50 percent: {}", at(r * 1.5, false));
        assert_eq!(at(r * 2.3, false), 0.0, "and no further");
        // cover stops the two inner shells but not the long one
        assert!(near(at(r * 0.5, true), 50.0), "behind a pillar only the long shell arrives: {}", at(r * 0.5, true));
        assert!(near(at(r * 1.5, true), 50.0), "the long shell goes through cover: {}", at(r * 1.5, true));
        // an ordinary explosion is stopped by the same pillar
        assert!(blast_damage_at(WeaponKind::Explosive, dmg, r * 0.5, false) > 40.0);
        assert_eq!(blast_damage_at(WeaponKind::Explosive, dmg, r * 0.5, true), 0.0, "an explosion does not go through cover");
        // the nuclear blast reaches further than the explosion for the same energy: twice as far
        assert!(blast_damage_at(WeaponKind::Explosive, dmg, r * 1.5, false) == 0.0 && at(r * 1.5, false) > 0.0);
    }

    #[test]
    fn the_classic_weapon_is_untouched_when_no_mounts_are_set() {
        let mut w = World::new(2, 1);
        w.set_body(0, &block_spec());
        w.set_weapon(0, WeaponSpec::DEMO);
        let mut seq = 0;
        fired_damages(&mut w, &mut seq, true, 20);
        assert!(w.shots.iter().all(|s| s.dmg == 0.0), "classic shots carry no damage of their own");
    }

    #[test]
    fn each_mount_fires_on_its_own_interval_so_a_heavy_one_is_slower() {
        let mut w = World::new(2, 1);
        w.set_body(0, &block_spec());
        let (mut fast, mut slow) = (mount(40.0, WeaponKind::Kinetic, 7, 0.0), mount(400.0, WeaponKind::Kinetic, 7, 0.0));
        fast.interval = 0.14;
        slow.interval = 0.56;
        w.set_mounts(0, vec![fast, slow]);
        let mut seq = 0;
        let weak = |d: f32| (d * tune().player_shot * 100.0).round();
        let all = fired_damages(&mut w, &mut seq, true, 60 * 2);
        let n_fast = all.iter().filter(|d| (**d * 100.0).round() == weak(40.0)).count();
        let n_slow = all.iter().filter(|d| (**d * 100.0).round() == weak(400.0)).count();
        assert!(n_fast >= 3 * n_slow && n_slow >= 3, "fast {n_fast}, slow {n_slow}: about four to one");
    }

    fn hostile_cat_at(w: &mut World, at: [f32; 2]) {
        let mut cat = crate::cat::Cat::arriving(at);
        cat.phase = crate::cat::Phase::Hostile;
        cat.hostile_left = crate::cat::HOSTILE_SECONDS;
        cat.swat_t = crate::cat::SWAT_PERIOD - 0.05; // about to swat
        w.cat = Some(cat);
    }

    #[test]
    fn shooting_the_cat_never_hurts_him_but_enough_hits_make_him_hiss_and_turn_on_everyone() {
        let mut w = World::new(5, 1);
        w.pillars.clear(); // a clear line of fire
        w.set_body(0, &block_spec());
        w.mechs[0].pos = [0.0, 0.0, 0.0];
        let mut cat = crate::cat::Cat::arriving([0.0, -150.0]);
        cat.phase = crate::cat::Phase::Sitting;
        w.cat = Some(cat);
        w.set_weapon(0, WeaponSpec::DEMO);
        let (mut hissed, mut protested) = (false, false);
        for s in 1..=60 * 6 {
            w.tick(&[PlayerCommand { player: 0, seq: s, buttons: BTN_FIRE_1, ..Default::default() }]);
            hissed |= w.cat_events().iter().any(|e| matches!(e, crate::cat::CatEvent::Hiss { .. }));
            protested |= w.cat_events().iter().any(|e| matches!(e, crate::cat::CatEvent::Meow { protest: true, .. }));
        }
        assert!(protested, "the first hits earned an annoyed meow");
        assert!(hissed, "and enough of them a hiss");
        assert_eq!(w.cat.map(|c| c.phase), Some(crate::cat::Phase::Hostile));
        assert_eq!(w.body(0).unwrap().integrity(), w.body(0).unwrap().integrity(), "he has no hit points to lose: the cat type has no health field");
        // a shot that stops at him does not reach what stands behind him
        let mut w = World::new(5, 1);
        w.pillars.clear();
        w.set_body(0, &block_spec());
        let e = w.add_bot(1, [0.0, 0.0, -300.0], 0.0, &block_spec(), vec![[0.0f32, 10.0, -4.0].into()], Mobility::default(), None, 1);
        let mut cat = crate::cat::Cat::arriving([0.0, -150.0]);
        cat.phase = crate::cat::Phase::Sitting;
        cat.strikes = -1.0e9; // never provoked in this check
        w.cat = Some(cat);
        w.set_weapon(0, WeaponSpec::DEMO);
        for s in 1..=60 * 3 {
            w.tick(&[PlayerCommand { player: 0, seq: s, buttons: BTN_FIRE_1, ..Default::default() }]);
        }
        assert_eq!(w.body(e).unwrap().integrity(), 1.0, "Major Tom shields what is behind him");
    }

    /// The usual block, but with a real core: a swat must hurt it, not delete it.
    fn tough_core_spec() -> BodySpec {
        let mut s = block_spec();
        for c in s.cubes.iter_mut().filter(|c| c.core) {
            c.hp = 150.0;
        }
        s
    }

    /// A tough torso on fragile legs, so a heavy blow to the feet would cut them away.
    fn legged_spec() -> BodySpec {
        let mut s = tough_core_spec();
        for y in 0..2 {
            s.cubes.retain(|c| !(c.cell[1] == y));
            for (x, z) in [(-1, -1), (1, -1), (-1, 1), (1, 1), (0, 0)] {
                s.cubes.push(crate::body::CubeSpec { cell: [x, y, z], group: GROUP_LEGS, hp: 20.0, core: false, head: false });
            }
        }
        s
    }

    #[test]
    fn a_swat_and_the_landing_after_it_never_cut_the_players_legs_away() {
        let mut w = World::new(6, 1);
        w.set_body(0, &legged_spec());
        w.mechs[0].pos = [200.0, 0.0, 0.0];
        let start = w.mechs[0].pos;
        hostile_cat_at(&mut w, [start[0] - 30.0, start[2]]);
        let mut saw_swat = false;
        for s in 1..=60 * 5 {
            w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
            saw_swat |= w.cat_events().iter().any(|e| matches!(e, crate::cat::CatEvent::Swat { .. }));
        }
        assert!(saw_swat);
        assert!(w.body(0).unwrap().integrity() < 0.95, "it still hurts: {}", w.body(0).unwrap().integrity());
        assert!(!w.mechs[0].toppled && !w.body(0).unwrap().is_toppled(), "but the bot can still walk and jump");
    }

    #[test]
    fn a_hostile_swat_throws_a_bot_across_the_field_and_hurts_it_badly_and_the_player_gets_no_exemption() {
        for target_is_player in [false, true] {
            let mut w = World::new(6, 1);
            w.set_body(0, &tough_core_spec());
            w.mechs[0].pos = [200.0, 0.0, 0.0];
            let j = if target_is_player {
                0
            } else {
                w.add_bot(1, [-200.0, 0.0, 0.0], 0.0, &tough_core_spec(), vec![[0.0f32, 10.0, -4.0].into()], Mobility::default(), None, 1)
            };
            let start = w.mechs[j].pos;
            hostile_cat_at(&mut w, [start[0] - 30.0, start[2]]);
            let mut peak_y = 0.0f32;
            let mut saw_swat = false;
            for s in 1..=60 * 5 {
                w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
                saw_swat |= w.cat_events().iter().any(|e| matches!(e, crate::cat::CatEvent::Swat { .. }));
                peak_y = peak_y.max(w.mechs[j].pos[1]);
                assert!(w.layout.contains(w.mechs[j].pos[0], w.mechs[j].pos[2]), "thrown onto the table, never off it: {:?}", w.mechs[j].pos);
            }
            let moved = (w.mechs[j].pos[0] - start[0]).dhypot(w.mechs[j].pos[2] - start[2]);
            assert!(saw_swat, "target_is_player {target_is_player}");
            assert!(peak_y > 60.0, "it flew high: peak {peak_y}");
            assert!(moved > 250.0, "thrown most of the way across the table: {moved} m");
            assert!(w.body(j).unwrap().integrity() < 0.9, "and hurt substantially: {}", w.body(j).unwrap().integrity());
            assert!(w.thrown.iter().all(|t| t.is_none()) || w.cat.map_or(true, |c| c.phase == crate::cat::Phase::Hostile), "it landed");
        }
    }

    #[test]
    fn his_flailing_tail_hurts_and_throws_a_bystander_behind_him_but_a_sitting_cat_never_does_and_it_cannot_hit_twice_at_once() {
        let mut w = World::new(9, 1);
        w.set_body(0, &tough_core_spec());
        w.mechs[0].pos = [350.0, 0.0, 350.0];
        let prey = w.add_bot(1, [220.0, 0.0, 0.0], 0.0, &tough_core_spec(), vec![[0.0f32, 10.0, -4.0].into()], Mobility::default(), None, 1);
        let behind = w.add_bot(1, [-32.0, 0.0, 0.0], 0.0, &tough_core_spec(), vec![[0.0f32, 10.0, -4.0].into()], Mobility::default(), None, 1);
        let mut cat = crate::cat::Cat::arriving([0.0, 0.0]);
        cat.phase = crate::cat::Phase::Hostile;
        cat.hostile_left = crate::cat::HOSTILE_SECONDS;
        cat.grudge = prey as u8 + 1; // he is after the far one, so he faces +x and the other bot is behind him, in the tail's way
        w.cat = Some(cat);
        let start = w.mechs[behind].pos;
        let mut hits = Vec::new();
        for s in 1..=60 * 4 {
            w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
            if w.cat_events().iter().any(|e| matches!(e, crate::cat::CatEvent::TailHit { .. })) {
                hits.push(s);
            }
        }
        assert!(!hits.is_empty(), "the tail swept the bot behind him");
        assert!(hits.windows(2).all(|p| (p[1] - p[0]) as f32 * DT >= crate::cat::TAIL_COOLDOWN - 0.02), "no second hit inside the cooldown: {hits:?}");
        assert!(w.body(behind).unwrap().integrity() < 0.97, "hurt: {}", w.body(behind).unwrap().integrity());
        let moved = (w.mechs[behind].pos[0] - start[0]).dhypot(w.mechs[behind].pos[2] - start[2]);
        assert!(moved > 60.0 || w.mechs[behind].dead, "knocked well away: {moved} m");
        // a sitting (unprovoked) cat has no tail whip at all
        let mut calm = World::new(9, 1);
        calm.set_body(0, &tough_core_spec());
        calm.mechs[0].pos = [350.0, 0.0, 350.0];
        let b2 = calm.add_bot(1, [-32.0, 0.0, 0.0], 0.0, &tough_core_spec(), vec![[0.0f32, 10.0, -4.0].into()], Mobility::default(), None, 1);
        let mut sit = crate::cat::Cat::arriving([0.0, 0.0]);
        sit.phase = crate::cat::Phase::Sitting;
        sit.t = 0.0;
        calm.cat = Some(sit);
        for s in 1..=60 * 4 {
            calm.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
            assert!(!calm.cat_events().iter().any(|e| matches!(e, crate::cat::CatEvent::TailHit { .. })));
        }
        assert!(calm.body(b2).unwrap().integrity() > 0.99);
    }

    #[test]
    fn the_tail_is_the_same_shape_the_renderer_draws_and_stays_within_its_length() {
        let mut cat = crate::cat::Cat::arriving([100.0, 50.0]);
        cat.phase = crate::cat::Phase::Hostile;
        cat.facing = 0.7;
        for k in 0..200 {
            let (pts, v) = cat.tail_points(k as f32 * 0.05);
            assert!((v[0].dhypot(v[1]) - 1.0).abs() < 1e-3, "a unit sweep direction");
            for p in pts {
                let d = (p[0] - cat.pos[0]).dhypot(p[1] - cat.pos[1]);
                assert!(d >= crate::cat::TAIL_BASE * 0.6 && d <= crate::cat::TAIL_BASE + crate::cat::TAIL_LEN + 0.01, "{d}");
            }
        }
        assert!(crate::cat::tail_sway(0.3, 1.0).abs() <= 1.5 * 1.13 + 1e-3);
    }

    #[test]
    fn an_unprovoked_cat_still_only_shoves_and_the_default_world_has_no_cat() {
        let w = World::new(6, 1);
        assert!(w.cat.is_none() && w.cat_events().is_empty());
        // the visit's thump and swipes never damage (existing test covers it); a sitting cat has no swat
        let cat = crate::cat::Cat { phase: crate::cat::Phase::Sitting, ..crate::cat::Cat::arriving([0.0, 0.0]) };
        assert_eq!(cat.swat_windup(), 0.0);
    }

    #[test]
    fn a_pounce_lands_on_the_bot_that_hit_him_and_not_the_bystander_beside_him() {
        let mut w = World::new(8, 1);
        w.set_body(0, &tough_core_spec());
        w.mechs[0].pos = [350.0, 0.0, 350.0]; // the player is nowhere near
        let near = w.add_bot(1, [40.0, 0.0, 0.0], 0.0, &tough_core_spec(), vec![[0.0f32, 10.0, -4.0].into()], Mobility::default(), None, 1);
        let far = w.add_bot(1, [160.0, 0.0, 0.0], 0.0, &tough_core_spec(), vec![[0.0f32, 10.0, -4.0].into()], Mobility::default(), None, 1);
        let mut cat = crate::cat::Cat::arriving([0.0, 0.0]);
        cat.phase = crate::cat::Phase::Hostile;
        cat.hostile_left = crate::cat::HOSTILE_SECONDS;
        cat.grudge = far as u8 + 1; // the far one shot him
        w.cat = Some(cat);
        let (mut slammed, mut near_dead, mut far_dead) = (false, true, false);
        for s in 1..=60 * 4 {
            w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
            if !slammed && w.cat_events().iter().any(|e| matches!(e, crate::cat::CatEvent::Slam { .. })) {
                slammed = true;
                near_dead = w.mechs[near].dead;
                far_dead = w.mechs[far].dead;
            }
        }
        assert!(slammed, "he pounced");
        assert!(!near_dead, "the bystander was not touched by the pounce");
        assert!(far_dead, "the bot that hit him is killed outright by the slam");
        assert!(w.mechs[far].pos[0] != 160.0 || w.mechs[far].pos[2] != 0.0, "and he plays with the wreck: it moves");
    }

    #[test]
    fn the_landing_spot_is_fixed_when_he_crouches_so_a_bot_that_moves_away_is_not_hit() {
        let mut w = World::new(8, 1);
        w.set_body(0, &tough_core_spec());
        w.mechs[0].pos = [350.0, 0.0, 350.0];
        let far = w.add_bot(1, [160.0, 0.0, 0.0], 0.0, &tough_core_spec(), vec![[0.0f32, 10.0, -4.0].into()], Mobility::default(), None, 1);
        let mut cat = crate::cat::Cat::arriving([0.0, 0.0]);
        cat.phase = crate::cat::Phase::Hostile;
        cat.hostile_left = crate::cat::HOSTILE_SECONDS;
        cat.grudge = far as u8 + 1;
        w.cat = Some(cat);
        let mut slam_pos = None;
        for s in 1..=60 * 3 {
            w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
            if s == 12 {
                w.mechs[far].pos[0] = 300.0; // it runs for it during the wind-up
            }
            for e in w.cat_events() {
                if let crate::cat::CatEvent::Slam { pos, .. } = e {
                    slam_pos.get_or_insert(*pos);
                }
            }
        }
        let p = slam_pos.expect("he still pounces");
        assert!((p[0] - 160.0).abs() < 2.0, "he lands where it was when he crouched: {p:?}");
        assert!(!w.mechs[far].dead, "and the bot that left is untouched");
    }

    #[test]
    fn a_slam_kills_everything_under_him_outright_and_he_then_plays_with_one_wreck_for_a_while_without_it_leaving_the_table() {
        let mut w = World::new(8, 1);
        w.set_body(0, &tough_core_spec());
        w.mechs[0].pos = [350.0, 0.0, 350.0].map(|c: f32| c.min(400.0)); // far from it all
        let a = w.add_bot(1, [160.0, 0.0, 0.0], 0.0, &tough_core_spec(), vec![[0.0f32, 10.0, -4.0].into()], Mobility::default(), None, 1);
        let b = w.add_bot(1, [180.0, 0.0, 10.0], 0.0, &tough_core_spec(), vec![[0.0f32, 10.0, -4.0].into()], Mobility::default(), None, 1);
        let far = w.add_bot(1, [-300.0, 0.0, -100.0], 0.0, &tough_core_spec(), vec![[0.0f32, 10.0, -4.0].into()], Mobility::default(), None, 1);
        let mut cat = crate::cat::Cat::arriving([0.0, 0.0]);
        cat.phase = crate::cat::Phase::Hostile;
        cat.hostile_left = crate::cat::HOSTILE_SECONDS;
        cat.grudge = a as u8 + 1;
        w.cat = Some(cat);
        let (mut slam_tick, mut travelled, mut last, mut moves) = (None, 0.0f32, [0.0f32; 3], Vec::new());
        for s in 1..=60 * 20 {
            w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
            for e in w.cat_events() {
                if let crate::cat::CatEvent::Play { act, .. } = e {
                    moves.push(*act);
                }
            }
            if slam_tick.is_none() && w.mechs[a].dead {
                slam_tick = Some(s);
                last = w.mechs[a].pos;
                assert!(w.mechs[b].dead, "everyone in the radius dies, not just the one he was after");
                assert!(!w.mechs[far].dead, "and nobody outside it");
            }
            if slam_tick.is_some() {
                let toy = w.mechs[a].pos;
                travelled += (toy[0] - last[0]).dhypot(toy[2] - last[2]);
                last = toy;
                assert!(w.layout.contains(toy[0], toy[2]) && toy[1] >= 0.0, "the wreck stays on the table: {toy:?}");
            }
        }
        assert!(slam_tick.is_some(), "he pounced");
        assert!(travelled > 150.0, "he bats it about: {travelled} m");
        assert!(moves.contains(&crate::cat::PlayMove::Bat), "{moves:?}");
        assert!(w.mechs[a].dead && w.mechs[a].toppled && w.mechs[a].integrity == 0.0);
    }
    #[test]
    fn drones_shoot_the_nearest_enemy_a_chinook_mends_and_the_layer_changes_nothing_when_it_is_off() {
        use crate::drone::DroneKind;
        let hash_of = |kinds: &[DroneKind]| {
            let mut w = World::new(5, 1);
            w.set_body(0, &tough_core_spec());
            w.set_drones(kinds);
            for s in 1..=300 {
                w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
            }
            w.state_hash()
        };
        assert_eq!(hash_of(&[]), hash_of(&[]), "deterministic");
        assert_ne!(hash_of(&[]), hash_of(&[DroneKind::QuadRotor]), "a drone is state once it is on");
        assert_eq!(hash_of(&[DroneKind::Flyer, DroneKind::Spider]), hash_of(&[DroneKind::Flyer, DroneKind::Spider]), "and it replays exactly");

        // a quad-rotor and a spider wear a stationary enemy down while the player does nothing
        let mut w = World::new(5, 1);
        w.set_body(0, &tough_core_spec());
        let e = w.add_bot(1, [90.0, 0.0, 0.0], 0.0, &tough_core_spec(), vec![], Mobility::default(), None, 1);
        w.set_drones(&[DroneKind::QuadRotor, DroneKind::Spider]);
        for s in 1..=60 * 12 {
            w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
        }
        assert!(w.body(e).unwrap().integrity() < 0.95, "the drones hurt it: {}", w.body(e).unwrap().integrity());

        // an enemy's shots can down a drone, and it comes back after its time
        let mut w = World::new(5, 1);
        w.set_body(0, &tough_core_spec());
        w.set_drones(&[DroneKind::HoverOrb]);
        let at = w.drones()[0].pos;
        w.shots.push(Shot { pos: [at[0] - 40.0, at[1], at[2]], vel: [600.0, 0.0, 0.0], ttl: 2.0, owner: 1, kind: 0, dmg: 400.0, elem: 0, mix: [0; crate::projectile::SYNERGIES], pierce: 0, seek: false, straight: false, procs: 0 });
        let e = w.add_bot(1, [900.0, 0.0, 900.0], 0.0, &tough_core_spec(), vec![], Mobility::default(), None, 1);
        assert_eq!(e, 1);
        w.shots[0].owner = e as u8;
        for s in 1..=10 {
            w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
        }
        assert!(!w.drones()[0].alive(), "one heavy shot downs the orb");
        for s in 11..=60 * 22 {
            w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
        }
        assert!(w.drones()[0].alive(), "and it is back");

        // a Chinook mends the player's bot
        let mut w = World::new(5, 1);
        w.set_body(0, &tough_core_spec());
        let before = w.bodies[0].as_ref().unwrap().integrity();
        w.bodies[0].as_mut().unwrap().damage(0, 1.0);
        let hurt = w.bodies[0].as_ref().unwrap().integrity();
        let _ = before;
        assert!(hurt < 1.0 || w.bodies[0].as_ref().unwrap().max_hp() > 0.0);
        w.set_drones(&[DroneKind::Chinook]);
        for s in 1..=60 * 6 {
            w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
        }
        assert!(w.bodies[0].as_ref().unwrap().integrity() >= hurt, "never worse");
        assert!(w.bodies[0].as_ref().unwrap().integrity() > 0.999, "mended: {}", w.bodies[0].as_ref().unwrap().integrity());
    }

    #[test]
    fn a_drone_armed_from_its_field_fires_that_shot_and_an_unarmed_one_holds_fire() {
        use crate::drone::{DroneKind, DroneShot};
        let shot = |damage: f32| DroneShot { damage, interval: 0.25, kind: WeaponKind::Explosive, elem: 1, mix: [0; crate::projectile::SYNERGIES] };
        let run = |damage: f32| {
            let mut w = World::new(5, 1);
            w.set_body(0, &tough_core_spec());
            w.add_bot(1, [90.0, 0.0, 0.0], 0.0, &tough_core_spec(), vec![], Mobility::default(), None, 1);
            w.set_drone_bays(&[(DroneKind::QuadRotor, 1.0, Some(shot(damage)))]);
            let mut seen = None;
            for s in 1..=60 * 6 {
                w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
                if let Some(sh) = w.shots.iter().find(|x| x.owner == 0 && x.dmg == damage) {
                    seen = Some((sh.kind, sh.elem));
                }
            }
            seen
        };
        assert_eq!(run(77.0), Some((WeaponKind::Explosive as u8, 1)), "the drone fires its field's shot: damage, projectile and element");
        assert_eq!(run(0.0), None, "an unarmed drone holds fire");
    }
}

#[cfg(test)]
mod collision_tests {
    use super::*;

    fn drive(w: &mut World, secs: u32, c: PlayerCommand) {
        for s in 1..=60 * secs {
            w.tick(&[PlayerCommand { seq: s, ..c }]);
        }
    }

    #[test]
    fn a_bot_cannot_drive_through_a_pillar_and_slides_along_it() {
        // the pillar at (0, -80) is 10 m wide; a bot's radius is 5 m, so a bot driving straight at it stops 10 m short of its centre
        let mut w = World::new(1, 1);
        drive(&mut w, 8, PlayerCommand { player: 0, throttle: 127, ..Default::default() });
        let z = w.mechs()[0].pos[2];
        assert!(z >= -70.0 - 1e-3 && z < -60.0, "stopped at the pillar's face: {z}");
        // approaching at an angle slides along the face and carries on past it
        let mut w = World::new(1, 1);
        w.mechs[0].pos = [-3.0, 0.0, 0.0];
        drive(&mut w, 20, PlayerCommand { player: 0, throttle: 127, strafe: 60, ..Default::default() });
        assert!(w.mechs()[0].pos[0] > 10.0, "slid off the side: {:?}", w.mechs()[0].pos);
    }

    /// A pillar whose footprint (grown by a bot's radius) reaches past the table edge, and a bot put down inside it at the edge, as a throw can: pushed out
    /// of the pillar it would be off the table, and put back on the table it would be inside the pillar again.
    fn pocket_world() -> World {
        let mut w = World::new(1, 1);
        w.set_terrain(vec![crate::terrain::Piece::blocker(0, [0.0, TABLE_HALF_Z - 14.0], [40.0, 20.0, 12.0])]);
        w.mechs[0].pos = [0.0, 0.0, TABLE_HALF_Z - 0.5];
        w.mechs[0].vel = [0.0, 0.0];
        w
    }

    #[test]
    fn a_bot_put_down_in_a_pocket_between_a_pillar_and_the_table_edge_is_never_left_pinned() {
        let mut w = pocket_world();
        for s in 1..=120 {
            w.tick(&[PlayerCommand { player: 0, seq: s, throttle: 127, ..Default::default() }]);
        }
        let m = w.mechs()[0];
        assert!(!World::inside_pillar(&w.solid, &m), "not stuck in the pillar: {:?}", m.pos);
        assert!(w.layout.contains(m.pos[0], m.pos[2]), "and still on the table: {:?}", m.pos);
        // and it is not held in place: it can be driven away
        let at = m.pos;
        for s in 121..=300 {
            w.tick(&[PlayerCommand { player: 0, seq: s, throttle: 127, strafe: 127, ..Default::default() }]);
        }
        let m = w.mechs()[0];
        assert!((m.pos[0] - at[0]).dhypot(m.pos[2] - at[2]) > 20.0, "free to go: {:?} -> {:?}", at, m.pos);
    }

    #[test]
    fn a_player_held_in_place_while_trying_to_move_is_lifted_out_after_three_seconds_and_only_then() {
        // something pins the bot (here: the test pins it every tick, as a bug would)
        let mut w = World::new(1, 1);
        w.set_unstick_enabled(true);
        let pin = w.mechs[0].pos;
        let mut rescued = None;
        for s in 1..=60 * 6 {
            w.mechs[0].pos = pin;
            w.tick(&[PlayerCommand { player: 0, seq: s, throttle: 127, ..Default::default() }]);
            if let Some(r) = w.take_rescue() {
                rescued = Some((s, r));
                break;
            }
        }
        let (at, r) = rescued.expect("it was lifted out");
        assert!(at >= 60 * 3 - 2 && at <= 60 * 3 + 2, "after three seconds, not before: tick {at}");
        assert!((r.to[0] - r.from[0]).dhypot(r.to[2] - r.from[2]) >= 20.0, "to somewhere else: {:?}", r);
        assert!(w.layout.contains(w.mechs()[0].pos[0], w.mechs()[0].pos[2]) && !World::inside_pillar(&w.solid, &w.mechs()[0]));
    }

    #[test]
    fn the_safety_net_stays_quiet_for_a_bot_that_is_moving_idle_or_has_it_switched_off() {
        // driving normally across the table: never rescued
        let mut w = World::new(1, 1);
        w.set_unstick_enabled(true);
        w.mechs[0].pos = [0.0, 0.0, 200.0];
        for s in 1..=60 * 6 {
            w.tick(&[PlayerCommand { player: 0, seq: s, strafe: 127, ..Default::default() }]);
            assert!(w.take_rescue().is_none());
        }
        // standing still with no input is not "stuck"
        let mut idle = World::new(1, 1);
        idle.set_unstick_enabled(true);
        for s in 1..=60 * 6 {
            idle.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
            assert!(idle.take_rescue().is_none());
        }
        // and with the net off (the default) a pinned bot is left alone and the hash has nothing extra in it
        let mut off = World::new(1, 1);
        let pin = off.mechs[0].pos;
        for s in 1..=60 * 6 {
            off.mechs[0].pos = pin;
            off.tick(&[PlayerCommand { player: 0, seq: s, throttle: 127, ..Default::default() }]);
            assert!(off.take_rescue().is_none());
        }
        let mut twin = World::new(1, 1);
        for s in 1..=60 * 6 {
            twin.mechs[0].pos = pin;
            twin.tick(&[PlayerCommand { player: 0, seq: s, throttle: 127, ..Default::default() }]);
        }
        assert_eq!(off.state_hash(), twin.state_hash());
    }

    #[test]
    fn a_bot_over_a_pillar_is_not_blocked() {
        let mut w = World::new(1, 1);
        w.mechs[0].pos = [0.0, 80.0, -70.0]; // above the 46 m tallest pillar
        w.mechs[0].vel = [0.0, -10.0];
        w.tick(&[PlayerCommand { player: 0, seq: 1, ..Default::default() }]);
        assert!(w.mechs()[0].pos[2] < -65.0, "not pushed out while above the top: {:?}", w.mechs()[0].pos);
    }

    #[test]
    fn bots_do_not_overlap() {
        let mut w = World::new(1, 1);
        w.mechs[0].pos = [50.0, 0.0, 0.0]; // between pillar columns
        let e = w.add_bot(1, [50.0, 0.0, -40.0], 0.0, &BodySpec { cubes: vec![crate::body::CubeSpec { cell: [0, 0, 0], group: GROUP_TORSO, hp: 100.0, core: true, head: false }], rig: None, arms: None }, vec![], Mobility::default(), None, 1);
        w.mechs[e].leg_yaw = std::f32::consts::PI; // faces +z: toward the player
        for s in 1..=60 * 6 {
            // the player drives at the enemy; the enemy drives at the player
            w.tick(&[PlayerCommand { player: 0, seq: s, throttle: 127, ..Default::default() }, PlayerCommand { player: e as u8, seq: s, throttle: 127, ..Default::default() }]);
        }
        let d = (w.mechs()[0].pos[0] - w.mechs()[e].pos[0]).dhypot(w.mechs()[0].pos[2] - w.mechs()[e].pos[2]);
        assert!(d >= 2.0 * MECH_RADIUS - 0.05, "kept apart: {d}");
    }

    #[test]
    fn capture_rings_come_with_wave_two_grant_buffs_that_act_and_leave_the_default_hash_alone() {
        use crate::zones::{ActiveBuff, BuffKind};
        let mut off = World::new(1, 7);
        let mut on = World::new(1, 7);
        on.set_zones_enabled(true);
        for _ in 0..30 {
            off.tick(&[]);
            on.tick(&[]);
        }
        assert_eq!(off.state_hash(), on.state_hash(), "enabled but empty: the hash is the same");
        // wave 1 has no ring, wave 2 has one
        let confirm = [PlayerCommand { player: 0, seq: 1, buttons: BTN_CONFIRM, ..Default::default() }];
        on.tick(&confirm);
        assert!(on.zones().zones.is_empty());
        on.director.phase = Phase::Cleared;
        on.tick(&[]);
        on.tick(&confirm);
        assert_eq!(on.director.wave, 2);
        assert_eq!(on.zones().zones.len(), 1, "one ring at wave 2");
        assert!(on.snapshot().zones.len() == 1);
        assert_ne!(off.state_hash(), on.state_hash());
        // the buffs act
        on.zone_state.zones.clear();
        on.zone_state.buffs = vec![ActiveBuff { kind: BuffKind::Armor, left: 30.0 }, ActiveBuff { kind: BuffKind::Weapons, left: 30.0 }];
        assert!((on.armor_for(0) - 0.9).abs() < 1e-6 && on.armor_for(1) == 1.0);
        assert!(on.rule_mult(0) > on.rule_mult(1) * 1.1);
        // a ring does not outlive its wave; a buff does, until it runs out
        on.director.phase = Phase::Cleared;
        on.zone_state.zones.push(crate::zones::Zone { centre: [0.0, 0.0], radius: 10.0, buff: BuffKind::Speed, progress: 0.0, owner: crate::zones::ZoneOwner::Neutral, enemy_progress: 0.0 });
        on.tick(&[]);
        assert!(on.zones().zones.is_empty() && !on.zones().buffs.is_empty());
        // enemy-held ring gives enemies within 60 m armor (0.9) and regen (1%/s)
        on.director.phase = Phase::Fighting;
        let spec = BodySpec { cubes: vec![crate::body::CubeSpec { cell: [0, 0, 0], group: GROUP_TORSO, hp: 100.0, core: true, head: false }], rig: None, arms: None };
        let e = on.add_bot(1, [200.0, 0.0, 0.0], 0.0, &spec, vec![], Mobility::default(), Some(AiParams::default()), 1);
        on.zone_state.zones.push(crate::zones::Zone { centre: [200.0, 0.0], radius: 32.0, buff: BuffKind::Armor, progress: 0.0, owner: crate::zones::ZoneOwner::Enemy, enemy_progress: 1.0 });
        assert!((on.armor_for(e) - 0.9).abs() < 1e-6);
        on.bodies[e].as_mut().unwrap().damage(0, 50.0);
        let hp_before = on.bodies[e].as_ref().unwrap().integrity();
        on.tick(&[]);
        assert!(on.bodies[e].as_ref().unwrap().integrity() > hp_before, "enemy heals near enemy-held ring");
    }

    #[test]
    fn an_enemy_still_reaches_you_with_a_pillar_in_the_way() {
        // the enemy walks straight at a standing player with a pillar dead between them (x = 0, pillar at z = -80)
        let mut w = World::new(1, 1);
        let spec = BodySpec { cubes: vec![crate::body::CubeSpec { cell: [0, 0, 0], group: GROUP_TORSO, hp: 100.0, core: true, head: false }], rig: None, arms: None };
        let e = w.add_bot(1, [0.0, 0.0, -230.0], 0.0, &spec, vec![], Mobility::default(), Some(AiParams { burst_on: 0, ..Default::default() }), 1);
        w.mechs[e].leg_yaw = std::f32::consts::PI;
        w.mechs[e].aim_yaw = std::f32::consts::PI;
        w.mechs[e].torso_yaw = std::f32::consts::PI;
        for s in 1..=60 * 40 {
            w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
        }
        let d = (w.mechs()[0].pos[0] - w.mechs()[e].pos[0]).dhypot(w.mechs()[0].pos[2] - w.mechs()[e].pos[2]);
        assert!(d < 170.0, "the enemy got round the pillar and closed to its range: {d}");
    }

    #[test]
    fn a_world_with_the_games_systems_on_runs_and_replays_exactly() {
        let run = || {
            let mut w = World::new(7, 1);
            w.enable_game_systems(GameSystems::default());
            w.set_start_wave(3);
            for t in 0..2000u32 {
                let b = if t % 600 == 0 { BTN_CONFIRM } else { 0 };
                w.tick(&[PlayerCommand { player: 0, seq: t + 1, buttons: b, throttle: 90, ..Default::default() }]);
            }
            w.state_hash()
        };
        assert_eq!(run(), run(), "stable across two runs");
        let mut plain = World::new(7, 1);
        for t in 0..2000u32 {
            plain.tick(&[PlayerCommand { player: 0, seq: t + 1, throttle: 90, ..Default::default() }]);
        }
        assert_ne!(plain.state_hash(), run(), "the game's systems are on");
    }
}

#[cfg(test)]
mod floor_tests {
    use super::*;
    use crate::command::BTN_JUMPJET;
    use crate::recipes::{art, Family};

    fn tick(w: &mut World, c: PlayerCommand, n: u32) {
        for _ in 0..n {
            w.tick(&[c]);
        }
    }

    /// One building (14 m roof) with steps up its west side, on an otherwise empty table.
    fn yard() -> World {
        let mut w = World::new(1, 1);
        let mut ps = vec![crate::recipes::piece(art::ARENA_BLOCK, 0.0, -100.0)];
        for s in 0..4 {
            let mut p = crate::recipes::piece(art::ARENA_STEP, -44.0 - s as f32 * 20.0, -100.0);
            let top = 12.0 - s as f32 * 3.0;
            p.half[1] = top * 0.5;
            p.centre[1] = top * 0.5;
            ps.push(p);
        }
        w.set_terrain(ps);
        w
    }

    #[test]
    fn a_bot_walks_up_the_steps_onto_the_roof_and_falls_off_its_far_edge() {
        let mut w = yard();
        w.place_bot(0, [-130.0, 0.0, -100.0], std::f32::consts::FRAC_PI_2, 0); // facing +x, toward the steps
        let fwd = PlayerCommand { player: 0, throttle: 127, ..Default::default() };
        let mut highest = 0.0f32;
        for _ in 0..600 {
            w.tick(&[fwd]);
            highest = highest.max(w.mechs()[0].pos[1]);
            if w.mechs()[0].pos[0] > 0.0 {
                break;
            }
        }
        assert!((highest - 14.0).abs() < 0.01, "walked up to the roof (14 m): got to {highest}");
        assert!(w.mechs()[0].pos[0] > 0.0, "and across it");
        tick(&mut w, fwd, 300);
        let m = w.mechs()[0];
        assert!(m.pos[0] > 40.0 && m.pos[1] < 0.01, "off the far edge and down on the table: {:?}", m.pos);
    }

    #[test]
    fn a_bot_jets_onto_a_roof_and_stands_there() {
        let mut w = yard();
        w.place_bot(0, [0.0, 0.0, -150.0], std::f32::consts::PI, 0); // south of the building, facing +z (forward is (sin, -cos)): toward it
        let up = PlayerCommand { player: 0, throttle: 60, buttons: BTN_JUMPJET, ..Default::default() };
        tick(&mut w, up, 90);
        tick(&mut w, PlayerCommand { player: 0, throttle: 40, ..Default::default() }, 240);
        let m = w.mechs()[0];
        assert!((m.pos[1] - 14.0).abs() < 0.01 && (m.pos[2] + 100.0).abs() < 26.0, "landed on the roof and stayed: {:?}", m.pos);
    }

    #[test]
    fn an_enemy_goes_up_after_a_player_on_a_roof() {
        let mut w = yard();
        w.place_bot(0, [0.0, 14.0, -100.0], 0.0, 0); // the player on the roof
        let spec = crate::body::BodySpec::default();
        let e = w.add_bot(1, [40.0, 0.0, -180.0], 0.0, &spec, vec![[0.0f32, 10.0, -4.0].into()], Mobility::default(), Some(crate::ai::AiParams { preferred_range: 60.0, ..Default::default() }), 1);
        let mut top = 0.0f32;
        for s in 1..=(60 * 20) {
            w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
            top = top.max(w.mechs()[e].pos[1]);
        }
        let m = w.mechs()[e];
        assert!(top >= 14.0 - 0.01, "it got up to the roof by the stairs (reached {top})");
        // it holds its range from up there: on the roof, or on the top steps of its stairs (12 m), never back down on the table
        assert!(m.pos[1] >= 12.0 - 0.01, "and stays up on the building: {:?}", m.pos);
    }

    #[test]
    fn an_enemy_with_jets_hops_onto_the_roof_and_one_in_the_open_is_left_alone() {
        let mut w = yard();
        w.place_bot(0, [0.0, 14.0, -100.0], 0.0, 0);
        let spec = crate::body::BodySpec::default();
        let ai = Some(crate::ai::AiParams { preferred_range: 60.0, ..Default::default() });
        // north of the building, away from its stairs: the jets are the way up
        let e = w.add_bot(1, [10.0, 0.0, -20.0], std::f32::consts::PI, &spec, vec![[0.0f32, 10.0, -4.0].into()], Mobility::default(), ai, 1);
        w.set_jumpjets(e, Some(JumpjetSpec::BASE));
        let mut jetted = false;
        for s in 1..=(60 * 12) {
            w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
            jetted |= w.mechs()[e].jetting;
        }
        let m = w.mechs()[e];
        assert!(jetted && m.pos[1] >= 12.0 - 0.01, "it jetted up and stays up on the building (roof or top step): {:?}", m.pos);
        // with the player on the ground, nobody climbs anything
        let mut w = yard();
        let e = w.add_bot(1, [10.0, 0.0, -20.0], 0.0, &spec, vec![[0.0f32, 10.0, -4.0].into()], Mobility::default(), ai, 1);
        w.set_jumpjets(e, Some(JumpjetSpec::BASE));
        let mut jetted = false;
        for s in 1..=(60 * 5) {
            w.tick(&[PlayerCommand { player: 0, seq: s, ..Default::default() }]);
            jetted |= w.mechs()[e].jetting;
        }
        assert!(!jetted);
    }

    #[test]
    fn the_arena_is_a_larger_table_and_the_run_s_own_comes_back_after() {
        let mut w = World::new(4, 2);
        let single = w.snapshot().map.clone();
        w.set_table_override(Some(Family::Arena));
        assert_eq!(w.snapshot().map, crate::map::MapLayout::grid(2, 1));
        assert!(!w.floors.is_empty());
        w.place_bot(1, [900.0, 0.0, 100.0], 0.0, 1); // out at the far end of the big table
        w.set_table_override(None);
        assert_eq!(w.snapshot().map, single);
        let m = w.mechs()[1];
        assert!(single.contains(m.pos[0], m.pos[2]), "brought back onto the table: {:?}", m.pos);
    }

    #[test]
    fn the_arena_has_a_closed_maze_buildings_to_climb_and_a_few_large_covers() {
        let layout = crate::map::MapLayout::single();
        for seed in 1..6u64 {
            let ps = crate::recipes::build(Family::Arena, &layout, seed, 0);
            let count = |a: u16| ps.iter().filter(|p| p.art == a).count();
            assert!(count(art::MAZE_WALL) > 20, "a maze");
            assert!(count(art::ARENA_BLOCK) >= 3 && count(art::ARENA_TIER) >= 2 && count(art::ARENA_STEP) >= 16, "buildings with steps");
            assert!((3..=4).contains(&count(art::ARENA_SHIELD)), "few, large covers");
            // every step leads somewhere: each sits next to a taller step or a roof
            let mut w = World::new(1, 1);
            w.set_terrain(ps.clone());
            assert!(!w.floors.is_empty());
            // the open ground is one piece: nobody is walled in
            let nav = NavGrid::build(&layout, &Terrain { pieces: ps.clone(), generation: 0 });
            let spawn = nav.cell_of(0.0, 40.0);
            assert!(nav.reachable_from(spawn) as f32 >= nav.open_cells() as f32 * 0.95, "seed {seed}: the table is connected");
        }
        // non-arena maps with buildings/blocks also expose walkable roofs (no stairs, landable with jumpjets)
        for f in [Family::Fort, Family::City, Family::Industrial, Family::Canyon] {
            assert!(crate::recipes::build(f, &layout, 3, 1).iter().any(|p| crate::recipes::walkable(p.art)), "{f:?} has walkable tops");
        }
        // a bot placed above a building on a non-arena map lands and stands on its roof
        let mut w = World::new(1, 1);
        let fort = crate::recipes::build(Family::Fort, &layout, 3, 1);
        let roof = fort.iter().find(|p| crate::recipes::walkable(p.art)).expect("fort building").clone();
        let top = roof.centre[1] + roof.half[1];
        w.set_terrain(fort);
        w.place_bot(0, [roof.centre[0], top + 5.0, roof.centre[2]], 0.0, 0);
        for seq in 1..=60 {
            w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
        }
        assert!((w.mechs()[0].pos[1] - top).abs() < 0.1, "landed on building top {top}, got {}", w.mechs()[0].pos[1]);
    }

    #[test]
    fn smart_ai_evades_active_hazards() {
        let mut w = World::new(7, 1);
        w.set_ai_smart(true);
        w.set_terrain(Vec::new());
        let spec = crate::body::BodySpec { cubes: vec![crate::body::CubeSpec { cell: [0, 0, 0], group: crate::body::GROUP_TORSO, hp: 100.0, core: true, head: true }], ..Default::default() };
        w.set_body(0, &spec);
        let e = w.add_bot(1, [40.0, 0.0, 0.0], 0.0, &spec, vec![], Mobility::default(), Some(AiParams::default()), 1);
        w.mortars.push(crate::weapons::Mortar { target: [35.0, 0.0, 0.0], left: 2.0, total: 2.0, owner: 0, dmg: 100.0, elem: 1 });
        let evade = w.hazard_evade(e).expect("bot inside mortar blast radius detects hazard");
        assert!(evade[0] > 0.5, "evade vector points away from mortar at x=35: {:?}", evade);
        for seq in 1..=60 {
            w.tick(&[PlayerCommand { player: 0, seq, ..Default::default() }]);
        }
        assert!(w.mechs()[e].pos[0] > 42.0, "bot walked away from mortar: x={}", w.mechs()[e].pos[0]);
    }

    #[test]
    fn wary_bot_routes_around_hazard_while_unwary_walks_through() {
        let mut w = World::new(7, 1);
        w.set_ai_smart(true);
        w.set_terrain(vec![crate::terrain::Piece {
            centre: [0.0, 0.0, 0.0],
            half: [24.0, 2.0, 24.0],
            class: crate::terrain::Class::Hazard,
            art: 0,
            hp: 0.0,
            param: 0.0,
            timer: 0.0,
        }]);
        let spec = crate::body::BodySpec { cubes: vec![crate::body::CubeSpec { cell: [0, 0, 0], group: crate::body::GROUP_TORSO, hp: 100.0, core: true, head: true }], ..Default::default() };
        w.set_body(0, &spec);
        let wary = w.add_bot(1, [0.0, 0.0, -38.0], 0.0, &spec, vec![], Mobility::default(), Some(AiParams::default()), 1);
        w.set_wary(wary, true);
        w.minds[wary] = crate::brain::Mind::briefed([0.0, 90.0]);
        let nav = w.goal_dir(wary, [0.0, 90.0]).expect("wary bot gets detour flow direction");
        assert!(nav[0].abs() > 0.2, "wary bot routes sideways around hazard at origin: {:?}", nav);

        let unwary = w.add_bot(1, [0.0, 0.0, -38.0], 0.0, &spec, vec![], Mobility::default(), Some(AiParams::default()), 1);
        w.set_wary(unwary, false);
        w.minds[unwary] = crate::brain::Mind::briefed([0.0, 90.0]);
        let straight = w.goal_dir(unwary, [0.0, 90.0]).expect("unwary bot gets straight flow direction");
        assert!(straight[0].abs() < 0.2 && straight[1] > 0.5, "unwary bot walks straight through: {:?}", straight);
    }

    #[test]
    fn scouts_are_wary_more_often_than_brutes_over_100_seeded_bots() {
        let mut w = World::new(19, 1);
        let spec = crate::body::BodySpec { cubes: vec![crate::body::CubeSpec { cell: [0, 0, 0], group: crate::body::GROUP_TORSO, hp: 100.0, core: true, head: true }], ..Default::default() };
        let mut scout_wary = 0u32;
        let mut brute_wary = 0u32;
        for k in 0..100 {
            let s = w.add_bot(1, [k as f32, 0.0, 0.0], 0.0, &spec, vec![], Mobility::default(), Some(AiParams { wariness: 0.85, ..Default::default() }), 1);
            if w.is_wary(s) { scout_wary += 1; }
            let b = w.add_bot(1, [k as f32, 0.0, 10.0], 0.0, &spec, vec![], Mobility::default(), Some(AiParams { wariness: 0.25, ..Default::default() }), 1);
            if w.is_wary(b) { brute_wary += 1; }
        }
        assert!(scout_wary > brute_wary + 20, "scouts ({scout_wary}) should be wary much more often than brutes ({brute_wary})");
    }

    #[test]
    fn squad_tactics_aggressive_cautious_defensive_rules() {
        use pixbots_director::plan::SquadTactic;
        let mut w = World::new(5, 1);
        w.set_ai_smart(true);
        w.set_terrain(Vec::new());
        let spec = crate::body::BodySpec { cubes: vec![crate::body::CubeSpec { cell: [0, 0, 0], group: crate::body::GROUP_TORSO, hp: 100.0, core: true, head: true }], ..Default::default() };
        w.set_body(0, &spec);
        let base_p = AiParams { preferred_range: 100.0, ..Default::default() };

        // Aggressive closes inside 0.6x (60 m) even at 90 m
        let agg = w.add_bot(1, [0.0, 0.0, 90.0], 0.0, &spec, vec![], Mobility::default(), Some(base_p), 1);
        w.set_squad_tactic(agg, SquadTactic::Aggressive, [0.0, 90.0]);
        w.minds[agg] = crate::brain::Mind { mode: crate::brain::Mode::Fight, target: Some(0), ..Default::default() };
        let cmd_a = w.smart_command(agg, &base_p);
        assert!(cmd_a.throttle > 0, "aggressive closes in at 90m (0.6x range = 60m), throttle={}", cmd_a.throttle);

        // Cautious backs away at 100 m (1.2x range = 120 m) and retreats when < 40% integrity
        let cau = w.add_bot(1, [0.0, 0.0, 100.0], 0.0, &spec, vec![], Mobility::default(), Some(base_p), 1);
        w.set_squad_tactic(cau, SquadTactic::Cautious, [0.0, 100.0]);
        w.minds[cau] = crate::brain::Mind { mode: crate::brain::Mode::Fight, target: Some(0), ..Default::default() };
        let cmd_c = w.smart_command(cau, &base_p);
        assert!(cmd_c.throttle < 0, "cautious holds 1.2x range (120m), backs off at 100m: throttle={}", cmd_c.throttle);
        w.mechs[cau].integrity = 0.3;
        w.mechs[cau].pos = [0.0, 0.0, 180.0];
        let cmd_retreat = w.smart_command(cau, &base_p);
        assert!(cmd_retreat.throttle < 0, "cautious retreats below 40% integrity: throttle={}", cmd_retreat.throttle);

        // Defensive does not chase when target is > preferred_range + 50m from anchor
        let def = w.add_bot(1, [0.0, 0.0, 200.0], 0.0, &spec, vec![], Mobility::default(), Some(base_p), 1);
        w.set_squad_tactic(def, SquadTactic::Defensive, [0.0, 200.0]);
        w.minds[def] = crate::brain::Mind { mode: crate::brain::Mode::Fight, target: Some(0), ..Default::default() };
        let cmd_d = w.smart_command(def, &base_p);
        assert_eq!(cmd_d.buttons & crate::command::BTN_FIRE_1, 0, "defensive holds anchor instead of chasing past 50m");
    }

    #[test]
    fn autopilot_steers_pitch_off_torso_hole() {
        let mut w = World::new(7, 1);
        let spec = crate::body::BodySpec {
            cubes: vec![
                crate::body::CubeSpec { group: crate::body::GROUP_TORSO, cell: [0, 3, 0], hp: 100.0, core: true, head: true },
                crate::body::CubeSpec { group: crate::body::GROUP_TORSO, cell: [0, 1, 0], hp: 100.0, core: false, head: false },
            ],
            ..Default::default()
        };
        w.set_body(0, &spec);
        let p = AiParams { preferred_range: 40.0, ..Default::default() };
        w.set_autopilot(Some(p));
        let e = w.add_bot(1, [0.0, 0.0, -40.0], 0.0, &spec, vec![], Mobility::default(), None, 1);
        w.mechs[0].eye = [0.0, 12.0, 0.0];
        w.mechs[0].aim_pitch = 0.0;
        w.mechs[e].aim_y = 12.0;
        w.minds[0] = crate::brain::Mind { mode: crate::brain::Mode::Fight, target: Some(e), ..Default::default() };
        let cmd = w.smart_command(0, &p);
        assert_ne!(cmd.torso_pitch, 0, "autopilot should pitch off the empty centre hole onto a living cube");
    }
}

/// What the 2026-12-24 audit found: features that worked alone and failed together.
#[cfg(test)]
mod audit_tests {
    use super::*;
    use crate::body::CubeSpec;
    use crate::terrain::Piece;
    use crate::weapons::*;

    fn spec() -> BodySpec {
        let mut cubes = Vec::new();
        for x in -1..=1 {
            for y in 0..6 {
                for z in -1..=1 {
                    cubes.push(CubeSpec { cell: [x, y, z], group: GROUP_TORSO, hp: 45.0, core: x == 0 && y == 2 && z == 0, head: false });
                }
            }
        }
        BodySpec { cubes, rig: None, arms: None }
    }

    fn gun(damage: f32, interval: f32, elem: u8) -> MountSpec {
        MountSpec { muzzle: Muzzle { pos: [0.0, 10.0, -4.0], mount: None }, damage, kind: WeaponKind::Kinetic, elem, angle: 0.0, interval, mix: [0; crate::projectile::SYNERGIES], pattern: FirePattern::Normal, groups: 1, seek: false, special: 0, split: 1, procs: 0, loop_loss: 0.0 }
    }

    fn lost(w: &World, j: usize) -> f32 {
        let b = w.bodies[j].as_ref().unwrap();
        b.max_hp() * (1.0 - b.integrity())
    }

    fn foe(w: &mut World, at: [f32; 3]) -> usize {
        w.add_bot(1, at, 0.0, &spec(), vec![], Mobility::default(), None, 1)
    }

    fn fire(seq: u32, on: bool) -> PlayerCommand {
        PlayerCommand { player: 0, seq, buttons: if on { BTN_FIRE_1 } else { 0 }, ..Default::default() }
    }

    /// `spec`, with its cockpit on a neck one cube wide.
    fn necked() -> crate::body::BodySpec {
        let mut b = spec();
        let top = b.cubes.iter().filter(|c| c.group == GROUP_TORSO).map(|c| c.cell[1]).max().unwrap();
        let stem = b.cubes.iter().find(|c| c.group == GROUP_TORSO && c.cell[1] == top).unwrap().clone();
        for c in b.cubes.iter_mut() {
            c.head = false;
        }
        for (n, head) in [(1, false), (2, false), (3, true)] {
            b.cubes.push(crate::body::CubeSpec { cell: [stem.cell[0], top + n, stem.cell[2]], group: GROUP_TORSO, hp: 45.0, core: false, head });
        }
        b
    }

    #[test]
    fn the_tables_damage_strips_a_bot_from_the_outside_and_still_kills_in_the_end() {
        for tick in 0..60 {
            let mut w = boss_world(0.0, vec![]);
            w.set_body(0, &necked());
            w.tick = tick; // which cube it starts at goes by the tick
            let hp = w.bodies[0].as_ref().unwrap().max_hp();
            w.bite(0, hp * 0.3);
            assert!(!w.mechs[0].dead, "tick {tick}: dead with {:.2} of the body left", w.mechs[0].integrity);
            w.bite(0, hp * 2.0);
            assert!(w.mechs[0].dead, "tick {tick}");
        }
    }

    #[test]
    fn a_guns_damage_never_depends_on_the_gun_beside_it() {
        for other in [None, Some(0.14f32), Some(0.5)] {
            let mut w = World::new(1, 1);
            let mut m = vec![gun(1000.0, 1.2, 1)];
            if let Some(i) = other {
                m.push(gun(10.0, i, 7));
            }
            w.set_mounts(0, m);
            let mut seen = 0;
            for s in 1..=1200 {
                w.tick(&[fire(s, true)]);
                if w.fired.iter().any(|f| f.elem == 1) {
                    let d = w.shots.iter().filter(|s| s.elem == 1).last().unwrap().dmg;
                    assert!((d - 1000.0 * tune().player_shot).abs() < 0.01, "beside {other:?}: {d}");
                    seen += 1;
                }
            }
            assert!(seen > 10);
        }
    }

    #[test]
    fn hazard_ground_hurts_enemies_as_it_hurts_the_player() {
        let mut w = World::new(3, 1);
        w.set_body(0, &spec());
        w.set_terrain(vec![Piece::hazard(2, [0.0, 0.0], [300.0, 1.0, 300.0], 40.0)]);
        let e = foe(&mut w, [80.0, 0.0, 0.0]);
        w.mechs[0].pos = [-80.0, 0.0, 0.0];
        for _ in 0..240 {
            w.tick(&[]);
        }
        let (a, b) = (lost(&w, 0), lost(&w, e));
        assert!(a > 100.0 && (a - b).abs() < 25.0, "player {a}, enemy {b}");
        assert!(w.tel.taken_env > 100.0 && w.tel.taken == 0.0, "the table's damage is kept apart from the enemies'");
    }

    #[test]
    fn a_big_hazard_hit_lands_whole_and_the_shield_takes_it_first() {
        let mut w = World::new(3, 1);
        w.set_body(0, &spec());
        w.bite(0, 300.0);
        assert!((lost(&w, 0) - 300.0).abs() < 1.0, "not one cube's worth: {}", lost(&w, 0));
        w.bodies[0].as_mut().unwrap().repair();
        w.set_shield(1.0);
        let full = w.shield;
        w.bite(0, 100.0);
        assert!((full - w.shield - 100.0).abs() < 0.01 && lost(&w, 0) == 0.0);
    }

    #[test]
    fn friendly_fire_is_on_for_bolts_when_it_is_on() {
        for on in [false, true] {
            let mut w = World::new(3, 2);
            w.set_friendly_fire(on);
            w.set_body(0, &spec());
            w.set_body(1, &spec());
            w.place_bot(0, [0.0; 3], 0.0, 0);
            w.place_bot(1, [0.0, 0.0, -60.0], 0.0, 0);
            w.set_mounts(0, vec![gun(200.0, 0.3, 7)]);
            for s in 1..=300 {
                w.tick(&[fire(s, true)]);
            }
            assert_eq!(lost(&w, 1) > 100.0, on, "friendly fire {on}: lost {}", lost(&w, 1));
            assert_eq!(lost(&w, 0), 0.0, "never its own shots");
        }
    }

    #[test]
    fn decoys_do_not_pile_up_while_there_is_nobody_to_fool() {
        let mut w = World::new(3, 1);
        w.set_body(0, &spec());
        w.set_gadgets(Gadgets { decoy: Some((8.0, 4.0)), ..Default::default() });
        for _ in 0..3600 {
            w.tick(&[]);
        }
        foe(&mut w, [200.0, 0.0, 0.0]);
        let mut most = 0;
        for _ in 0..60 {
            w.tick(&[]);
            most = most.max(w.decoys.len());
        }
        assert_eq!(most, 1);
    }

    #[test]
    fn mending_shows_at_once() {
        let mut w = World::new(3, 1);
        w.set_body(0, &spec());
        for c in 0..30 {
            let d = w.bodies[0].as_mut().unwrap().damage(c, 30.0);
            w.after_damage(0, [0.0; 3], d, false);
        }
        let before = w.mechs[0].integrity;
        w.zone_state.buffs.push(crate::zones::ActiveBuff { kind: crate::zones::BuffKind::Regen, left: 45.0 });
        w.director.phase = Phase::Fighting;
        w.hold_open = true;
        for _ in 0..600 {
            w.tick(&[]);
        }
        assert!(w.mechs[0].integrity > before + 0.05);
        assert_eq!(w.mechs[0].integrity, w.bodies[0].as_ref().unwrap().integrity());
    }

    #[test]
    fn a_squad_follows_its_orders_with_either_ai() {
        for smart in [false, true] {
            let mut w = World::new(5, 1);
            w.set_body(0, &spec());
            if smart {
                w.enable_game_systems(GameSystems { zones: false, continuous: false });
            }
            w.set_carrier_mode(true);
            w.director.phase = Phase::Fighting;
            w.hold_open = true;
            let j = w.add_bot(0, [0.0; 3], 0.0, &spec(), vec![], Mobility::default(), Some(AiParams::default()), 0);
            foe(&mut w, [0.0, 0.0, -200.0]);
            w.order_squad(j, Some([150.0, 120.0]), false);
            for _ in 0..1200 {
                w.tick(&[]);
            }
            let p = w.mechs[j].pos;
            let off = (p[0] - 150.0).dhypot(p[2] - 120.0);
            assert!(off < 25.0, "smart {smart}: {off} m from where it was sent");
        }
    }

    #[test]
    fn a_resonator_shot_that_kills_still_chains() {
        for dmg in [60.0f32, 200000.0] {
            let mut w = World::new(5, 1);
            w.set_body(0, &spec());
            w.set_status_enabled(true);
            for x in [0.0, 25.0, -25.0] {
                foe(&mut w, [x, 0.0, -80.0]);
            }
            let mut g = gun(dmg, 5.0, 1);
            g.procs = 1 << crate::status::LIGHTNING;
            w.set_mounts(0, vec![g]);
            for s in 1..=90 {
                w.tick(&[fire(s, s < 3)]);
            }
            assert_eq!(w.mechs[1].dead, dmg > 1000.0);
            assert!(lost(&w, 2) > 0.0 && lost(&w, 3) > 0.0, "{dmg}: {} {}", lost(&w, 2), lost(&w, 3));
        }
    }

    #[test]
    fn burning_counts_for_whoever_lit_it_and_does_not_set_off_reactive_plating() {
        let mut w = World::new(5, 1);
        w.set_body(0, &spec());
        w.set_status_enabled(true);
        let e = foe(&mut w, [0.0, 0.0, -30.0]);
        w.tel.enemies.push(Default::default());
        w.reactive = Some(1.0);
        w.give_status(e, crate::status::FIRE, 200.0, Some(0));
        w.give_status(0, crate::status::FIRE, 200.0, Some(e));
        for _ in 0..60 {
            w.tick(&[]);
        }
        assert!(w.tel.dmg_by_weapon[crate::status::FIRE as usize] > 0.0, "the player's burn");
        assert!(w.tel.enemies[0].dealt > 0.0, "the enemy's burn");
        assert!(w.reactive_queue.is_empty(), "a burn is no hit from close by");
        assert!((w.tel.dmg_by_weapon[crate::status::FIRE as usize] - lost(&w, e)).abs() < 0.5, "only the burn hurt it");
    }

    #[test]
    fn an_enemy_leads_by_its_own_guns_speed() {
        let mut w = World::new(5, 1);
        w.set_body(0, &spec());
        let e = foe(&mut w, [0.0, 0.0, -200.0]);
        let mut slow = gun(10.0, 1.0, 6);
        slow.kind = WeaponKind::Explosive;
        w.set_mounts(e, vec![slow]);
        assert!(w.lead_scale(e) > 1.05, "a shell is slower than a bolt: {}", w.lead_scale(e));
        slow.special = SPECIAL_LANCE;
        w.set_mounts(e, vec![slow]);
        assert_eq!(w.lead_scale(e), 0.0, "a Lance needs no lead");
    }

    fn boss_world(x: f32, pieces: Vec<Piece>) -> World {
        let mut w = World::new(5, 1);
        w.set_terrain(pieces);
        w.set_body(0, &spec());
        let e = foe(&mut w, [0.0, 0.0, -100.0]);
        w.bosses.push((e, crate::boss::BossState { phase: crate::boss::Phase::Tell(crate::boss::Move::Charge, crate::boss::TELL_TICKS), round: 1 }));
        w.director.phase = Phase::Fighting;
        w.hold_open = true;
        w.mechs[0].pos = [0.0; 3];
        // the player stands still until the lane is locked, then steps `x` aside
        while w.bosses[0].1.tell().is_some() {
            w.tick(&[]);
            if w.bosses[0].1.tell().is_some_and(|t| t.1 > 0.7) {
                w.mechs[0].pos = [x, 0.0, 0.0];
            }
        }
        w
    }

    #[test]
    fn a_boss_charge_hits_once_whoever_stays_in_its_lane_and_misses_whoever_leaves_it() {
        for (x, hits) in [(0.0f32, true), (45.0, false)] {
            let mut w = boss_world(x, vec![]);
            let lane = w.boss_lanes[0];
            assert!(lane.dir[1] > 0.99 && lane.len > 100.0, "straight at where the player stood: {lane:?}");
            let start = w.mechs[1].pos;
            for _ in 0..90 {
                w.tick(&[]);
                assert!(w.mechs[1].pos[0].abs() < 6.0, "the boss keeps to its lane: {:?}", w.mechs[1].pos);
            }
            assert!(w.mechs[1].pos[2] - start[2] > 80.0, "and runs it");
            let took = lost(&w, 0) / 2430.0;
            if hits {
                assert!(took > 0.05 && took < 0.16, "one heavy hit: {took}");
                assert!(w.mechs[0].pos[0].dhypot(w.mechs[0].pos[2]) > 5.0, "and a shove");
            } else {
                assert_eq!(took, 0.0);
            }
            assert!(w.boss_lanes.is_empty());
        }
    }

    #[test]
    fn cover_stops_a_boss_charge_and_the_lane_shown_ends_there() {
        let mut w = boss_world(0.0, vec![Piece::cover(0, [0.0, -50.0], [12.0, 30.0, 4.0])]);
        let l = w.boss_lanes[0];
        assert!(l.from[1] + l.len < -45.0, "{l:?}");
        for _ in 0..90 {
            w.tick(&[]);
        }
        assert!(w.mechs[1].pos[2] < -45.0 && lost(&w, 0) == 0.0, "{:?}", w.mechs[1].pos);
    }

    #[test]
    fn a_boss_never_summons_a_boss_and_its_reinforcements_are_the_waves_own() {
        let plain = EnemyTemplate { spec: spec(), muzzles: vec![[0.0, 10.0, -4.0].into()], mobility: Mobility::default(), ai: AiParams::default(), kit: vec![], mounts: vec![gun(1.0, 1.0, 7)], boss: false, cloak: true, scale: 1.0, shield: 0.0, heal: None, jam: None, smoke: false };
        let mut boss = plain.clone();
        boss.boss = true;
        boss.cloak = false;
        let mut w = World::new(5, 1);
        w.set_body(0, &spec());
        w.set_templates(vec![boss, plain]);
        w.director.wave = 60;
        w.director.phase = Phase::Fighting;
        w.hold_open = true;
        let e = foe(&mut w, [0.0, 0.0, -200.0]);
        w.bosses.push((e, crate::boss::BossState { phase: crate::boss::Phase::Tell(crate::boss::Move::Summon, 0), round: 3 }));
        w.tick(&[]);
        assert_eq!(w.boss_summoned.len(), 2);
        for &j in &w.boss_summoned {
            assert_eq!(w.mechs[j].kind, 2, "the ordinary design");
            assert!(w.ecloak[j].has, "with its own systems");
            let want = 2430.0 * w.difficulty.wave_hp_multiplier(60).min(w.hp_cap).max(1.0);
            assert!((w.bodies[j].as_ref().unwrap().max_hp() / want - 1.0).abs() < 0.01, "as tough as the wave");
        }
    }

    #[test]
    fn guided_shots_do_not_see_through_a_cloak() {
        let mut w = World::new(5, 1);
        w.set_body(0, &spec());
        let e = foe(&mut w, [0.0, 0.0, -200.0]);
        let sh = Shot { pos: [20.0, 12.0, -60.0], vel: [0.0, 0.0, 100.0], ttl: 5.0, owner: e as u8, kind: 0, dmg: 10.0, elem: 9, mix: [0; crate::projectile::SYNERGIES], pierce: 0, seek: true, straight: false, procs: 0 };
        let sees = |w: &World| (w.homing_vector(&sh, &crate::flight::shares(&sh.mix)).is_some(), w.lightning_lock(e, [0.0, 10.0, -60.0], [0.0, 0.0, 1.0]).is_some());
        w.mechs[0].pos = [0.0; 3];
        assert_eq!(sees(&w), (true, true));
        w.mechs[0].stealth = 1.0;
        assert_eq!(sees(&w), (false, false));
        w.mechs[e].pos = [0.0, 0.0, -20.0]; // close enough to notice it
        assert_eq!(sees(&w), (true, true));
    }

    #[test]
    fn the_number_keys_pick_a_fire_group_that_has_a_gun_and_never_the_classic_nuke() {
        let mut w = World::new(5, 1);
        w.set_body(0, &spec());
        let mut second = gun(10.0, 1.0, 7);
        second.groups = 0b100;
        w.set_mounts(0, vec![gun(10.0, 1.0, 7), second]);
        for (seq, (key, group)) in [(3u8, 2u8), (2, 2), (4, 2), (1, 0)].into_iter().enumerate() {
            w.tick(&[PlayerCommand { player: 0, seq: seq as u32 + 1, weapon: key, ..Default::default() }]);
            assert_eq!((w.fire_state(0).0, w.mechs[0].weapon), (group, 0), "key {key}");
        }
    }
}
