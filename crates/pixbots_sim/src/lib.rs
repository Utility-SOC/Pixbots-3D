//! Authoritative fixed-tick simulation for Pixbots-3D.
//!
//! Rules (they make later multiplayer possible, see docs/archive/PLAN.md and docs/archive/RESEARCH.md):
//! * `World::tick(&[PlayerCommand])` is the only way state changes. Commands are small quantised integers.
//! * No wall clock, no `thread_rng`, no `HashMap` iteration in sim steps. Randomness comes from named, seeded streams.
//! * Rendering never mutates the sim; it reads `World` or a `Snapshot`.
//! * Float determinism is only promised for the same binary on the same machine (replay and regression tests);
//!   across machines the authoritative snapshots correct drift.

pub mod ai;
pub mod body;
pub mod boost;
pub mod boss;
pub mod brain;
pub mod cat;
pub mod command;
pub mod drone;
pub mod extraction;
pub mod flight;
pub mod gait;
pub mod game;
pub mod ground;
pub mod hash;
pub mod loot;
pub mod map;
pub mod powerup;
pub mod projectile;
pub mod recipes;
pub mod replay;
pub mod rng;
pub mod smoke;
pub mod status;
pub mod terrain;
pub mod transport;
pub mod vehicle;
pub mod vents;
pub mod weapons;
pub mod world;
pub mod zones;

pub use ai::AiParams;
/// Metres (at scale 1) a bot's centre is kept from a table edge in the game: about its half width, so its whole body is on the table.
pub const EDGE_MARGIN: f32 = 14.0;
pub use body::{ArmRig, Body, BodySpec, Cell, CubeSpec, Damage, LegRig, Muzzle, GROUP_LEGS, GROUP_TORSO};
pub use command::PlayerCommand;
pub use drone::{Drone, DroneKind, DroneShot};
pub use game::{curve_enemies, curve_floor, enemies_in_wave, Difficulty, Director, EnemyTemplate, GameView, Phase, TableRule, MAX_ENEMIES};
pub use loot::{ComponentDrop, Drop as LootDrop, LootState, LootTile};
pub use map::{MapLayout, TableRect};
pub use projectile::{ray_distance, Pillar, Prey, Shot, MAX_WEAPON_RANGE, SYNERGIES};
pub use replay::ReplayLog;
pub use rng::SimRng;
pub use terrain::Budget as TerrainBudget;
pub use vehicle::RtsTarget;
pub use weapons::{
    set_tuning, tune, Blast, Field, FireMode, FirePattern, Gadgets, Mortar, MountSpec, Tuning, WeaponKind, GROUP_COUNT, PATTERN_COUNT, WEAPON_COUNT,
};
pub use world::{
    promote_cost, scrap_value, upgrade_cost, BodyHit, DetachedCube, EnemySys, GameSystems, Haul, HeatSpec, JumpjetSpec, Modifiers, Pickup, PowerScaling,
    MAX_TILE_LEVEL,
};
pub use world::{Fired, Locked, MechState, Mobility, RtsPilot, Snapshot, WeaponSpec, World, MAX_SPEED, STANDARD_BOT_SCALE, TICK_HZ};
