//! Standalone game-mode plugin architecture for Pixbots-3D.
//!
//! This crate does **not** alter any core game crate. Instead, it defines a clean [`ModePlugin`]
//! boundary on top of [`pixbots_sim::World`] and [`pixbots_build`], implements the planned
//! multiplayer/solo modes as self-contained plugins, and provides a CPU-bot controller and
//! headless runner so every mode can be played and tested solo.
//!
//! See `INTEGRATION.md` in this crate for the exact hook points in `pixbots_sim`, `pixbots_net`,
//! `pixbots_app`, and `pixbots_tools`.

pub mod classes;
pub mod cpu_bots;
pub mod modes;
pub mod runner;

use pixbots_build::moderules::Rules;
use pixbots_build::Build;
use pixbots_sim::{MechState, TableRule, TICK_HZ};
use serde::{Deserialize, Serialize};

/// Canonical identifier for each built-in mode plugin.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModeId {
    CoopWaves,
    XHeroSiege,
    PvpLaneDefense,
    MicroMoba,
    ArenaBrawl,
    RooftopHold,
    ArchEnemyHunt,
    ChampionshipNight,
    GarageGhosts,
    DailyTable,
    SalvageWar,
    /// A mode the player made (`pixbots_build::custommode`); not in [`ModeId::ALL`], which lists the built-in ones.
    Custom,
}

impl ModeId {
    pub const ALL: [ModeId; 11] = [
        ModeId::SalvageWar,
        ModeId::CoopWaves,
        ModeId::XHeroSiege,
        ModeId::PvpLaneDefense,
        ModeId::MicroMoba,
        ModeId::ArenaBrawl,
        ModeId::RooftopHold,
        ModeId::ArchEnemyHunt,
        ModeId::ChampionshipNight,
        ModeId::GarageGhosts,
        ModeId::DailyTable,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            ModeId::Custom => "custom",
            ModeId::CoopWaves => "coop_waves",
            ModeId::XHeroSiege => "x_hero_siege",
            ModeId::PvpLaneDefense => "pvp_lane_defense",
            ModeId::MicroMoba => "micro_moba",
            ModeId::ArenaBrawl => "arena_brawl",
            ModeId::RooftopHold => "rooftop_hold",
            ModeId::ArchEnemyHunt => "arch_enemy_hunt",
            ModeId::ChampionshipNight => "championship_night",
            ModeId::GarageGhosts => "garage_ghosts",
            ModeId::DailyTable => "daily_table",
            ModeId::SalvageWar => "salvage_war",
        }
    }

    pub fn from_slug(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.slug().eq_ignore_ascii_case(s.trim()))
    }
}

/// Static metadata describing a mode plugin (used by lobby/server browsers and mode menus).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModeMeta {
    pub id: ModeId,
    pub name: std::borrow::Cow<'static, str>,
    pub summary: std::borrow::Cow<'static, str>,
    pub min_players: u8,
    pub max_players: u8,
    pub recommended_players: (u8, u8),
    pub supports_coop: bool,
    pub supports_pvp: bool,
    pub supports_cpu_bots: bool,
    pub is_async: bool,
}

/// Skill tier for CPU-controlled seats (aligned with CS/Quake tier parameters).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BotSkill {
    Novice,
    #[default]
    Normal,
    Hard,
    Ace,
}

/// Who occupies a seat in a match.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SeatKind {
    Human { name: String },
    CpuBot { name: String, skill: BotSkill },
}

impl SeatKind {
    pub fn display_name(&self) -> &str {
        match self {
            SeatKind::Human { name } => name,
            SeatKind::CpuBot { name, .. } => name,
        }
    }

    pub fn is_cpu(&self) -> bool {
        matches!(self, SeatKind::CpuBot { .. })
    }
}

/// A player or CPU-bot seat configured before match start.
#[derive(Clone, Debug)]
pub struct BotSeat {
    pub slot: usize,
    pub team: u8,
    pub kind: SeatKind,
    pub build: Build,
}

/// Objective marker exposed to the HUD and CPU-bot navigator.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModeObjective {
    pub label: String,
    pub pos: [f32; 3],
    pub radius: f32,
    /// Optional team owner (None = neutral).
    pub team: Option<u8>,
    /// Normalized progress or health in [0.0, 1.0].
    pub progress: f32,
}

/// Mode-specific HUD state returned to the renderer/UI.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ModeHudState {
    pub title: String,
    pub phase: String,
    pub wave_or_round: u32,
    pub timer_secs: Option<f32>,
    pub team_scores: Vec<(u8, i32)>,
    pub objectives: Vec<ModeObjective>,
    pub banner: Option<String>,
}

/// Final outcome when a match ends.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchOutcome {
    pub winner_team: Option<u8>,
    pub reason: String,
    pub team_scores: Vec<(u8, i32)>,
}

/// Role/stat overrides when a plugin spawns an AI unit or boss.
#[derive(Clone, Debug)]
pub struct SpawnBotSpec {
    pub team: u8,
    pub pos: [f32; 3],
    pub yaw: f32,
    pub build: Build,
    pub skill: BotSkill,
    pub kind_id: u16,
    pub scale: f32,
}

/// Commands emitted by a [`ModePlugin`] for the host/runner to execute on [`pixbots_sim::World`].
#[derive(Clone, Debug)]
pub enum ModeAction {
    /// Spawn an AI unit (grunt, wave enemy, mercenary, boss).
    SpawnBot(SpawnBotSpec),
    /// Spawn a vehicle (Tank, Helicopter, Bomber, etc.) at `(x, z)`.
    SpawnVehicle {
        kind: pixbots_sim::vehicle::VehicleKind,
        team: u8,
        at: [f32; 2],
        yaw: f32,
    },
    /// Respawn or relocate an existing seated bot `slot`.
    RespawnSeat { slot: usize, pos: [f32; 3], yaw: f32 },
    /// Grant a power-up to seat `slot`.
    GrantPowerup {
        slot: usize,
        kind: pixbots_sim::powerup::PowerKind,
    },
    /// Enable/disable world vehicles or power-ups.
    SetWorldFlags {
        vehicles: Option<bool>,
        powerups: Option<bool>,
        cover: Option<bool>,
    },
    /// Announce a short banner/toast to players.
    Announce(String),
    /// End the match with the given outcome.
    EndMatch(MatchOutcome),
}

/// Events delivered from the simulation runner to a [`ModePlugin`].
#[derive(Clone, Debug, PartialEq)]
pub enum ModeEvent {
    BotKilled {
        victim: usize,
        victim_team: u8,
        is_seat: bool,
    },
    BotRevived {
        slot: usize,
    },
    /// Mode-specific economy/spend command (e.g. buy turret in X-Hero Siege, send wave in PvP Defense).
    PlayerSpend {
        slot: usize,
        option: u8,
    },
}

/// Read-only snapshot of the match world passed into plugin hooks.
pub struct ModeContext<'a> {
    pub tick: u32,
    pub seed: u64,
    pub seats: &'a [BotSeat],
    pub mechs: &'a [MechState],
    pub extents: [f32; 2],
    pub seat_kills: &'a [u32],
    pub seat_deaths: &'a [u32],
    pub rule: TableRule,
}

impl<'a> ModeContext<'a> {
    pub fn elapsed_secs(&self) -> f32 {
        self.tick as f32 / TICK_HZ as f32
    }

    pub fn living_seats(&self) -> usize {
        self.seats
            .iter()
            .filter(|s| self.mechs.get(s.slot).is_some_and(|m| !m.dead))
            .count()
    }

    pub fn living_on_team(&self, team: u8) -> usize {
        self.mechs.iter().filter(|m| !m.dead && m.team == team).count()
    }
}

/// Trait implemented by every game-mode plugin.
pub trait ModePlugin: Send {
    fn meta(&self) -> ModeMeta;

    /// The numbers this match is played by (`config/modes/`), given before the first tick.
    fn apply_rules(&mut self, _rules: &Rules) {}

    /// Initial world parameters before the first tick (table extents, vehicles, cover, etc.).
    fn world_setup(&self) -> WorldSetup {
        WorldSetup::default()
    }

    /// Assign spawn positions and teams for the configured `seats` (default: ring or two-sided).
    fn seat_spawns(&self, seats: &[BotSeat], extents: [f32; 2]) -> Vec<([f32; 3], f32, u8)>;

    /// Called once after seats are placed.
    fn on_start(&mut self, ctx: &ModeContext) -> Vec<ModeAction>;

    /// Called every fixed sim tick (60 Hz).
    fn on_tick(&mut self, ctx: &ModeContext) -> Vec<ModeAction>;

    /// Called when a sim or player event occurs.
    fn on_event(&mut self, event: ModeEvent, ctx: &ModeContext) -> Vec<ModeAction>;

    /// Current objective markers (also read by CPU bots so they know where to go).
    fn objectives(&self, ctx: &ModeContext) -> Vec<ModeObjective>;

    /// Current HUD state for the mode.
    fn hud(&self, ctx: &ModeContext) -> ModeHudState;

    /// Ticks until seat `slot` is back, if it is down and coming back.
    fn respawn_in(&self, _slot: usize) -> Option<u32> {
        None
    }

    /// Whether the players pick classes and buy upgrades (the built-in modes that test your build as it is do not).
    fn classes(&self) -> bool {
        !matches!(self.meta().id, ModeId::GarageGhosts | ModeId::DailyTable | ModeId::ChampionshipNight)
    }

    /// `Some` once the match is over.
    fn outcome(&self) -> Option<MatchOutcome>;
}

/// Declarative world configuration requested by a plugin on startup.
#[derive(Clone, Debug)]
pub struct WorldSetup {
    pub double_table: bool,
    pub vehicles_enabled: bool,
    pub powerups_enabled: bool,
    pub cover_enabled: bool,
    pub zones_enabled: bool,
    pub wave_hold: bool,
    pub table_family: Option<pixbots_sim::recipes::Family>,
}

impl Default for WorldSetup {
    fn default() -> Self {
        Self {
            double_table: false,
            vehicles_enabled: false,
            powerups_enabled: true,
            cover_enabled: true,
            zones_enabled: false,
            wave_hold: true,
            table_family: None,
        }
    }
}

/// Load the stock starter build from `config/builds/starter.json`.
pub fn starter_build() -> Build {
    pixbots_build::load::parse_build(include_str!("../../../config/builds/starter.json"))
        .expect("starter.json parses")
}

/// Instantiate a mode plugin by [`ModeId`].
pub fn build_plugin(id: ModeId) -> Box<dyn ModePlugin> {
    let mut plugin: Box<dyn ModePlugin> = match id {
        ModeId::CoopWaves => Box::new(modes::coop_waves::CoopWavesPlugin::default()),
        ModeId::XHeroSiege => Box::new(modes::x_hero_siege::XHeroSiegePlugin::default()),
        ModeId::PvpLaneDefense => Box::new(modes::pvp_lane_defense::PvpLaneDefensePlugin::default()),
        ModeId::MicroMoba => Box::new(modes::micro_moba::MicroMobaPlugin::default()),
        ModeId::ArenaBrawl => Box::new(modes::arena_brawl::ArenaBrawlPlugin::default()),
        ModeId::RooftopHold => Box::new(modes::rooftop_hold::RooftopHoldPlugin::default()),
        ModeId::ArchEnemyHunt => Box::new(modes::arch_enemy_hunt::ArchEnemyHuntPlugin::default()),
        ModeId::ChampionshipNight => {
            Box::new(modes::championship_night::ChampionshipNightPlugin::default())
        }
        ModeId::GarageGhosts => Box::new(modes::garage_ghosts::GarageGhostsPlugin::default()),
        ModeId::DailyTable => Box::new(modes::daily_table::DailyTablePlugin::default()),
        ModeId::SalvageWar => Box::new(modes::salvage_war::SalvageWarPlugin::default()),
        // a player's mode is built from its file: `modes::custom::CustomPlugin::new`
        ModeId::Custom => Box::new(modes::custom::CustomPlugin::new(pixbots_build::custommode::templates().swap_remove(0).1)),
    };
    plugin.apply_rules(&Rules::defaults(id.slug()));
    plugin
}

/// Metadata for all registered mode plugins.
pub fn all_metadata() -> Vec<ModeMeta> {
    ModeId::ALL.into_iter().map(|id| build_plugin(id).meta()).collect()
}

/// A mode by its slug: a built-in one, or `custom:<name>` from its file's text (`custom`; read from disk when empty). `changes` are a built-in
/// mode's changed rules. Returns the plugin and the rules the runner plays it by; anything that does not check out is an error.
pub fn plugin_for(slug: &str, custom: &str, changes: &std::collections::BTreeMap<String, i64>) -> Result<(Box<dyn ModePlugin>, Rules), String> {
    if slug.starts_with(pixbots_build::custommode::PREFIX) {
        let def = if custom.is_empty() { pixbots_build::custommode::load(slug)?.0 } else { pixbots_build::custommode::parse(custom)? };
        let rules = Rules::common(&def.rules)?;
        // a mode without classes plays each bot as it is built
        return Ok((Box::new(modes::custom::CustomPlugin::new(def)), rules));
    }
    let id = ModeId::from_slug(slug).ok_or_else(|| format!("no mode called {slug}"))?;
    Ok((build_plugin(id), Rules::with(id.slug(), changes)?))
}
