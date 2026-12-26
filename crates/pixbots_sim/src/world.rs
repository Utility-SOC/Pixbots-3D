//! The authoritative world. P0 holds only player mechs with decoupled legs/torso movement so the tick, commands,
//! hashing, replay and perf harness are real from day one. Combat, enemies and the hex framework arrive in later phases.

use crate::ai::AiParams;
use crate::body::{cell_centre, Body, BodySpec, Cell, Muzzle, GROUP_LEGS, GROUP_TORSO, SEG_FIXED};
use crate::command::{
    PlayerCommand, BTN_BRAKE, BTN_CLOAK, BTN_CONFIRM, BTN_CRUISE, BTN_CURSOR, BTN_FIRE_1, BTN_FIRE_2, BTN_FIRE_MODE, BTN_GROUP_NEXT, BTN_GROUP_PREV, BTN_HEAL,
    BTN_JUMPJET, BTN_ORDERS, BTN_SMOKE, BTN_TORSO_LOCK,
};
use crate::game::{award_kill, award_wave, Difficulty, Director, EnemyTemplate, GameView, Phase, TableRule, GRACE_TICKS, REBOOT_TICKS};
use crate::loot::{Drop as LootDrop, LootState, LootTile};
use crate::terrain::{Class as TerrainClass, NavField, NavGrid, Piece, Terrain, SWARM_KIND};
use pixbots_dmath::Det as _;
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
use crate::hash::StateHasher;
use crate::projectile::{env_hit, ray_distance, Pillar, Shot, MAX_SHOTS, MAX_WEAPON_RANGE, SHOT_TTL};
use crate::weapons::{tune, Blast, Field, FireMode, FirePattern, Mortar, MountSpec, WeaponKind, GROUP_COUNT, WEAPON_COUNT};

// The world by system: each file adds its part of `impl World`. This file keeps the state itself, the setters and the tick's order.
mod cat_visits;
mod damage;
mod debug;
mod drones;
mod enemy_systems;
mod firing;
mod gadgets;
mod movement;
mod pickups;
mod state;
mod table;
mod tactics;
mod waves;
#[path = "world_habits.rs"]
mod world_habits;
#[path = "world_vehicles.rs"]
mod world_vehicles;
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
        if self.scale > 0.0 {
            self.scale
        } else {
            1.0
        }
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
            mechs.push(MechState {
                pos: [i as f32 * 20.0, 0.0, 0.0],
                aim_range: 150.0,
                integrity: 1.0,
                regions: [1.0; 6],
                fuel: 1.0,
                jump_capable: true,
                ..Default::default()
            });
        }
        let terrain0 = Terrain::from_pillars(&layout.pillars());
        Self {
            pilot_is_player: false,
            pulls: Vec::new(),
            boss_lanes: Vec::new(),
            terrain_budget: crate::terrain::Budget::default(),
            tick: 0,
            rng: SimRng::new(seed),
            mechs,
            mobility: vec![Mobility::default(); players],
            shots: Vec::with_capacity(MAX_SHOTS),
            fire_cd: vec![0.0; players],
            weapons: vec![WeaponSpec::BASE; players],
            fields: Vec::new(),
            blasts: Vec::new(),
            fire_held: vec![false; players],
            fire: vec![FireControl::default(); players],
            ai_smart: false,
            minds: vec![crate::brain::Mind::default(); players],
            last_fire: vec![0; players],
            goal_fields: Vec::new(),
            muzzles: vec![vec![[-6.0, 14.0, -6.0].into(), [6.0, 14.0, -6.0].into()]; players],
            pillars: terrain0.shot_boxes(),
            solid: terrain0.solid_boxes(),
            floors: terrain0.floor_boxes(),
            water: Vec::new(),
            nav: NavGrid::build(&layout, &terrain0),
            nav_field: NavField::default(),
            hazard_acc: vec![0.0; players],
            terrain_active: false,
            difficulty: Difficulty::Medium,
            cat_enabled: false,
            cat: None,
            cat_events: Vec::new(),
            hp_cap: 1.0,
            terrain_pristine: terrain0.pieces.clone(),
            terrain: terrain0,
            base_layout: layout.clone(),
            layout,
            bodies: vec![None; players],
            jumpjets: vec![Some(JumpjetSpec::BASE); players],
            director: Director::default(),
            confirm_prev: false,
            scored: vec![false; players],
            pickups: Vec::new(),
            picked: Vec::new(),
            haul: Haul::default(),
            loot: LootState { garage_wave: 1, ..Default::default() },
            ai: vec![None; players],
            ai_seq: vec![0; players],
            ai_noise: vec![(0.0, 0.0); players],
            ai_wary: vec![false; players],
            hits: Vec::new(),
            detached: Vec::new(),
            flashes: Vec::new(),
            fired: Vec::new(),
            impacts: Vec::new(),
            arcs: Vec::new(),
            chain_hit: Vec::new(),
            last_seq: vec![0; players],
            plan: None,
            tel: WaveTelemetry::default(),
            tel_ready: false,
            tel_start: 0,
            hold: Vec::new(),
            mounts: vec![Vec::new(); players],
            mount_cd: vec![Vec::new(); players],
            thrown: Vec::new(),
            tail_cd: Vec::new(),
            drones: Vec::new(),
            dealt: Vec::new(),
            taken: Vec::new(),
            vehicles: Vec::new(),
            vehicles_enabled: false,
            carrier_mode: false,
            carrier_duel: false,
            rts_resources: [120.0, 120.0],
            rts_circles: Vec::new(),
            rts_pilot: None,
            rts_pilot_cmd: None,
            next_vehicle_id: 1,
            rts_vehicle_loadouts: [
                (crate::vehicle::VehicleKind::Helicopter, None),
                (crate::vehicle::VehicleKind::Bomber, None),
                (crate::vehicle::VehicleKind::Tank, None),
                (crate::vehicle::VehicleKind::Frigate, None),
            ],
            rts_squad_spec: None,
            rts_squad_orders: Vec::new(),
            habit_backing: false,
            habit_open: 0.0,
            habit_wave: 0,
            habit_from: 0,
            powers: crate::powerup::Powers::default(),
            power_prev: (false, false),
            boss_air: 0,
            boss_tune: None,
            boss_move: Vec::new(),
            boss_summoned: Vec::new(),
            mortars: Vec::new(),
            naval_shells: Vec::new(),
            zone_state: crate::zones::Zones::default(),
            zones_enabled: false,
            lives_enabled: false,
            extraction_enabled: false,
            continuous: false,
            match_mode: false,
            match_result: None,
            wave_curve: false,
            edge_margin: 0.0,
            wave_gap_ticks: 0,
            garage_hold: false,
            exit_marker: None,
            exit_expires: 0,
            vents_enabled: false,
            vent_state: crate::vents::Vents::default(),
            vent_first: None,
            ground_enabled: false,
            ground: crate::ground::Ground::default(),
            extraction_countdown: None,
            extract_reinf_cd: 0.0,
            extract_reinf_squads: 0,
            extract_reinf_interval: crate::extraction::REINFORCEMENT_SECONDS,
            limb_gone: [0; 4],
            grace: 0,
            status_enabled: false,
            status: Vec::new(),
            resists: Vec::new(),
            dot: Vec::new(),
            dot_by: Vec::new(),
            beacon: None,
            magnet: 0.0,
            jam: None,
            cloak: None,
            cloak_charge: 0.0,
            smoke: None,
            smoke_charge: 0.0,
            smoke_prev: false,
            clouds: Vec::new(),
            lance_fx: Vec::new(),
            residue: Vec::new(),
            crits: Vec::new(),
            agility: (1.0, 1.0, 1.0),
            anchor: 0.0,
            reactive: None,
            phase: false,
            phase_drain: 0.0,
            reactive_queue: Vec::new(),
            gadgets: crate::weapons::Gadgets::default(),
            cap_ready: false,
            decoy: None,
            decoys: Vec::new(),
            decoy_cds: Vec::new(),
            pd_cd: 0.0,
            ram_cd: 0.0,
            tractor_fx: None,
            orbs: Vec::new(),
            soak_unsmoked: false,
            boosts: Vec::new(),
            backfire: Vec::new(),
            backfires: Vec::new(),
            blast_full: 0,
            melee_cd: 0.0,
            cover: Vec::new(),
            cover_enabled: false,
            homing_lead: false,
            friendly_fire: false,
            gentle_start: false,
            hold_open: false,
            squad_of: Vec::new(),
            squad_stance: Vec::new(),
            squad_anchor: Vec::new(),
            cloak_recharge: 1.0,
            cloak_detect: 0.0,
            cloaked: false,
            cloak_idle: 0,
            ambush: 0,
            cloak_prev: false,
            ecloak: vec![EnemyCloak::default(); players],
            table_plan: None,
            table_override: None,
            table_family: crate::recipes::Family::Mat,
            table_nests: 0,
            esys: vec![EnemySys::default(); players],
            modifiers: Modifiers::default(),
            damage_cap: false,
            cap_scale: 1.0,
            heat: None,
            heat_level: Vec::new(),
            heat_vent: Vec::new(),
            retreat_floor: 0.0,
            bosses: Vec::new(),
            power: None,
            power_dps: 0.0,
            power_ehp: 0.0,
            enemy_dmg_mult: 1.0,
            drone_order: crate::drone::Order::Follow,
            next_rule: TableRule::Plain,
            orders_prev: false,
            shield_share: 0.0,
            shield_max: 0.0,
            shield: 0.0,
            shield_idle: 0,
            heal_cd: 0,
            heal_prev: false,
            extraction: None,
            lives_left: 0,
            reboot: 0,
            spawn: [0.0; 3],
            bot_scale: 1.0,
            unstick_enabled: false,
            stuck_ticks: 0,
            stuck_from: [0.0; 2],
            rescue: None,
            fx_demo: 0,
        }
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
    pub fn reuse_bot(
        &mut self,
        i: usize,
        team: u8,
        pos: [f32; 3],
        yaw: f32,
        spec: &BodySpec,
        muzzles: Vec<Muzzle>,
        mobility: Mobility,
        ai: Option<AiParams>,
        kind: u16,
    ) {
        if i >= self.mechs.len() {
            return;
        }
        let revision = self.mechs[i].revision;
        self.mechs[i] = MechState {
            pos,
            leg_yaw: yaw,
            torso_yaw: yaw,
            aim_yaw: yaw,
            aim_range: 150.0,
            fuel: 1.0,
            team,
            kind,
            revision,
            scale: self.bot_scale,
            ..Default::default()
        };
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
    pub fn add_bot(
        &mut self,
        team: u8,
        pos: [f32; 3],
        yaw: f32,
        spec: &BodySpec,
        muzzles: Vec<Muzzle>,
        mobility: Mobility,
        ai: Option<AiParams>,
        kind: u16,
    ) -> usize {
        self.mechs.push(MechState {
            pos,
            leg_yaw: yaw,
            torso_yaw: yaw,
            aim_yaw: yaw,
            aim_range: 150.0,
            integrity: 1.0,
            regions: [1.0; 6],
            fuel: 1.0,
            team,
            kind,
            scale: self.bot_scale,
            ..Default::default()
        });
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

    /// What the wave that just ended measured. Returned once per wave, after it is cleared or the player is destroyed.
    pub fn take_telemetry(&mut self) -> Option<WaveTelemetry> {
        if self.tel_ready {
            self.tel_ready = false;
            Some(self.tel.clone())
        } else {
            None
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

    /// Opt-in difficulty modifiers (P4.5); the default changes nothing.
    pub fn set_modifiers(&mut self, m: Modifiers) {
        self.modifiers = m;
    }

    fn faster(&self, m: Mobility) -> Mobility {
        Mobility { speed: m.speed * self.modifiers.enemy_speed, ..m }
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

    /// The benches' pilot stands in for a person: bot 0's shots carry the player's share of their packets though an AI flies it. Without this the KPI
    /// bench measured a player who hit as softly as an enemy (found 2026-12-24).
    pub fn set_pilot_is_player(&mut self, on: bool) {
        self.pilot_is_player = on;
    }

    pub fn tick_count(&self) -> u32 {
        self.tick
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
                    p.preferred_range = p.preferred_range.min(crate::ai::CLOAK_DETECT * 0.7);
                    // a cloaked bot closes in unseen to strike from close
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
                    crate::ai::command_for_floor(
                        &self.ai_view(),
                        i,
                        &p,
                        self.tick,
                        (self.ai_noise[i].0 * k, self.ai_noise[i].1 * k),
                        self.ai_seq[i],
                        nav,
                        self.retreat_floor,
                    )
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
            self.next_rule = if self.director.wave + 1 <= 1 {
                TableRule::Plain
            } else {
                TableRule::ALL[self.rng.stream("rule").clone().below(TableRule::ALL.len() as u32) as usize]
            };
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

const SWARM_AI: AiParams = AiParams {
    preferred_range: 4.0,
    strafe: 0.0,
    aim_noise: 0.0,
    burst_on: 0,
    burst_off: 1,
    lead: 0.0,
    chase_below: 0.0,
    mirror: 0.0,
    focus: 0.0,
    irregular: false,
    wariness: 0.0,
};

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
mod tests;

#[cfg(test)]
mod collision_tests;

#[cfg(test)]
mod floor_tests;

/// What the 2026-12-24 audit found: features that worked alone and failed together.
#[cfg(test)]
mod audit_tests;
