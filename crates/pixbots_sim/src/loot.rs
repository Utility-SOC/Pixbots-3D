//! Loot: what a destroyed enemy sheds, ported from Pixbots-G's `LootManager.gd` (read-only reference).
//!
//! Pure rules: every roll takes the caller's seeded `loot` stream, so replays agree. Tiles are described by name and rarity only
//! (the sim never needs a tile's behaviour); the app maps a drop back to a catalogue entry for display.
//!
//! Ported as G has them: per-rarity base rates, the structural-plumbing and microcore discounts (Mythic exempt), the Mythic rate that
//! climbs with the wave, the streak bonus, the discovery bonus, anti-flood decay, drought pity, the boss tile chance, the 25th-wave
//! boss guarantee, the post-roll rarity boost, and 3% procedural component salvage.
//! Not ported yet: Mod Chips, brand/sponsor tiles, the Remediation Matrix, ghost loot and meta-progress multipliers (they have no 3D
//! counterpart yet; see docs/LOOT.md).

use crate::rng::Rng;
use pixbots_dmath::Det as _;

pub const COMMON: u8 = 0;
pub const UNCOMMON: u8 = 1;
pub const RARE: u8 = 2;
pub const LEGENDARY: u8 = 3;
pub const MYTHIC: u8 = 4;
pub const RARITY_NAMES: [&str; 5] = ["Common", "Uncommon", "Rare", "Legendary", "Mythic"];

/// Base chance per equipped tile, by rarity (G `DROP_RATES`).
pub const DROP_RATES: [f32; 5] = [0.30, 0.18, 0.12, 0.03, 0.005];
pub const MYTHIC_PER_WAVE: f32 = 0.002;
pub const MYTHIC_MAX: f32 = 0.08;
pub const STRUCTURAL_TILE_TYPES: [&str; 11] = [
    "Core Reactor",
    "Accessory Return",
    "Torso Return",
    "Energy Intake",
    "Actuator",
    "Left Arm Link",
    "Right Arm Link",
    "Left Leg Link",
    "Right Leg Link",
    "Head Link",
    "Backpack Link",
];
pub const STRUCTURAL_DROP_MULTIPLIER: f32 = 0.12;
pub const MICROCORE_DROP_MULTIPLIER: f32 = 0.3;
pub const COMPONENT_DROP_CHANCE: f32 = 0.03;
pub const FLOOD_FACTOR: f32 = 0.8;
pub const FLOOD_MIN: f32 = 0.35;
pub const DISCOVERY_BONUS: f32 = 1.5;
pub const PITY_PER_KILL: f32 = 0.004;
pub const PITY_MAX_BONUS: f32 = 0.12;
/// Kills without a tile drop before pity starts (G's `MetaProgress.pity_threshold()` default).
pub const PITY_THRESHOLD: u32 = 6;
pub const BOSS_TILE_DROP_CHANCE: f32 = 0.50;
pub const STREAK_DROP_RATE: f32 = 0.03;
pub const BOOST_BASE: f32 = 0.08;
pub const BOOST_PER_WAVE: f32 = 0.0015;
pub const BOOST_MAX: f32 = 0.28;
/// Splitters (the user, 2026-11-27: "I can't use any of them because I've got no splitters"; "higher level enemies should have more/higher level
/// splitters because those are critical to making really mean builds"): every kill has its own chance to shed one, whatever the bot carried,
/// growing with the wave to a ceiling; their rarity climbs with the wave too (`splitter_rarity`).
pub const SPLITTER_DROP_CHANCE: f32 = 0.08;
pub const SPLITTER_PER_WAVE: f32 = 0.002;
pub const SPLITTER_MAX: f32 = 0.30;

/// The loot numbers as one table (P4.11, `config/tables/loot.json`); the `pub const`s above are the defaults and `loot_tuning()` is what the code reads.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LootTuning {
    pub mythic_per_wave: f32,
    pub mythic_max: f32,
    pub structural_drop_multiplier: f32,
    pub microcore_drop_multiplier: f32,
    pub component_drop_chance: f32,
    pub flood_factor: f32,
    pub flood_min: f32,
    pub discovery_bonus: f32,
    pub pity_per_kill: f32,
    pub pity_max_bonus: f32,
    pub pity_threshold: u32,
    pub boss_tile_drop_chance: f32,
    pub streak_drop_rate: f32,
    pub boost_base: f32,
    pub boost_per_wave: f32,
    pub boost_max: f32,
    pub splitter_drop_chance: f32,
    pub splitter_per_wave: f32,
    pub splitter_max: f32,
}

impl Default for LootTuning {
    fn default() -> Self {
        LootTuning {
            mythic_per_wave: MYTHIC_PER_WAVE,
            mythic_max: MYTHIC_MAX,
            structural_drop_multiplier: STRUCTURAL_DROP_MULTIPLIER,
            microcore_drop_multiplier: MICROCORE_DROP_MULTIPLIER,
            component_drop_chance: COMPONENT_DROP_CHANCE,
            flood_factor: FLOOD_FACTOR,
            flood_min: FLOOD_MIN,
            discovery_bonus: DISCOVERY_BONUS,
            pity_per_kill: PITY_PER_KILL,
            pity_max_bonus: PITY_MAX_BONUS,
            pity_threshold: PITY_THRESHOLD,
            boss_tile_drop_chance: BOSS_TILE_DROP_CHANCE,
            streak_drop_rate: STREAK_DROP_RATE,
            boost_base: BOOST_BASE,
            boost_per_wave: BOOST_PER_WAVE,
            boost_max: BOOST_MAX,
            splitter_drop_chance: SPLITTER_DROP_CHANCE,
            splitter_per_wave: SPLITTER_PER_WAVE,
            splitter_max: SPLITTER_MAX,
        }
    }
}

static LOOT_TUNING: std::sync::OnceLock<LootTuning> = std::sync::OnceLock::new();

/// Use this table instead of the built-in numbers (before the first drop; the first call wins).
pub fn set_loot_tuning(t: LootTuning) -> bool {
    LOOT_TUNING.set(t).is_ok()
}

pub fn loot_tuning() -> &'static LootTuning {
    LOOT_TUNING.get_or_init(LootTuning::default)
}

/// Every tile type G knows, for the debug grant list (and a place to hang display names). Structural plumbing last.
pub const TILE_TYPES: [&str; 50] = [
    "Accumulator",
    "Actuator",
    "Amplifier",
    "Anchor",
    "Buffer Cell",
    "Catalyst",
    "Chopper",
    "Component Link",
    "Directional Conduit",
    "Drone Bay",
    "Filter",
    "Freeze Guard",
    "Jumpjet",
    "Lance Mount",
    "Magnet",
    "Maneuvering Thruster",
    "Microcore",
    "Missile Rack",
    "Orbiting Array",
    "Passive Tap",
    "Phase Shifter",
    "Reactive Plating",
    "Reflector",
    "Remediation Matrix",
    "Resonator",
    "Shield Generator",
    "Shock Guard",
    "Splitter",
    "Structural Strut",
    "Stun Guard",
    "Dichroic Filter",
    "Weapon Mount",
    "Core Reactor",
    "Accessory Return",
    "Torso Return",
    "Energy Intake",
    "Head Link",
    // the rest of G's tiles (the user, 2026-11-27: "every tile that is in -g should be in 3d"); G's Reverse Accumulator is the Chopper above
    "Cloak Generator",
    "Heal Beacon",
    "Elemental Infuser",
    "Jammer Module",
    "Status Resist",
    "Smoke Grenade",
    // new in 3D (2026-11-28, the user: "add them")
    "Ram Plate",
    "Capacitor",
    "Decoy Projector",
    "Point-Defence Turret",
    "Tractor Beam",
    "Overclock",
    "Spotter Uplink",
];

/// A tile's name today, for one read from an older save, build or share code.
pub fn name_now(tile_type: &str) -> &str {
    match tile_type {
        "Weak Mirror" => "Dichroic Filter", // (the owner, 2027-01-01)
        t => t,
    }
}

/// One tile an enemy carries (its loot table entry).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LootTile {
    pub tile_type: String,
    pub rarity: u8,
    /// Paid upgrades travel with the tile (1: none).
    pub level: u8,
    /// A maker's own tile (`MAKERS_OWN`): better than the ordinary one of its type, and never in with them.
    pub makers: bool,
}

/// The tile types that a maker builds a better one of (the owner, 2026-12-31): the type, and what the maker's own is called. A maker's own tile keeps its
/// type and carries a mark beside it, so that everything that asks for the type still finds it.
pub const MAKERS_OWN: [(&str, &str); 3] = [("Cloak Generator", "Shadow Cloak"), ("Actuator", "Velocity Actuator"), ("Weapon Mount", "Farsight Mount")];

/// What the maker's own tile of this type is called; None: no maker has one.
pub fn makers_name(tile_type: &str) -> Option<&'static str> {
    MAKERS_OWN.iter().find(|m| m.0 == tile_type).map(|m| m.1)
}

impl LootTile {
    /// The same tile as its maker's own one (nothing changes for a type without one), or as an ordinary one.
    pub fn makers(mut self, on: bool) -> Self {
        self.makers = on && makers_name(&self.tile_type).is_some();
        self
    }

    /// The name on the screens.
    pub fn name(&self) -> &str {
        makers_name(&self.tile_type).filter(|_| self.makers).unwrap_or(&self.tile_type)
    }

    pub fn new(tile_type: &str, rarity: u8) -> Self {
        Self::leveled(tile_type, rarity, 1)
    }

    pub fn leveled(tile_type: &str, rarity: u8, level: u8) -> Self {
        Self { tile_type: name_now(tile_type).to_string(), rarity, level: level.max(1), makers: false }
    }
}

/// A salvaged whole component: a body slot (G's `BodySlot` number) and a rarity. Its hex shape is generated when it is equipped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComponentDrop {
    pub slot: u8,
    pub rarity: u8,
    /// Seed for the shape generator, so the same drop always becomes the same part.
    pub seed: u32,
    pub prefix: &'static str,
    /// How kitted it comes (P3.10): 0 empty, 1 less kitted or partly built, 2 kitted or fully built (`pixbots_build::kitted`). Only tournament prizes are kitted.
    pub kit: u8,
}

impl ComponentDrop {
    /// The maker that built it, 0..8 in the shop's bay order (Farsight, Aegis, Shadow, Velocity, Keeneye, Prime, Gridwork, Heartwood). Taken from the seed, so the
    /// same drop always has the same maker and no extra random number is drawn. The maker decides the shape of its hex field (`pixbots_build::partgen`).
    /// What selling it brings (2026-11-27, the user: sell parts for money to buy things later): by rarity, more for a kitted one. Halved with
    /// the waves' pay (2026-12-31): a Rare part is still about a wave's pay at wave 20.
    pub fn sell_value(&self) -> u32 {
        let base = [15, 30, 60, 120, 240][self.rarity.min(4) as usize];
        base + base / 2 * self.kit.min(2) as u32
    }

    pub fn maker(&self) -> usize {
        ((self.seed >> 16) % 8) as usize
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Drop {
    Tile(LootTile),
    Component(ComponentDrop),
}

impl Drop {
    pub fn rarity(&self) -> u8 {
        match self {
            Drop::Tile(t) => t.rarity,
            Drop::Component(c) => c.rarity,
        }
    }
    pub fn label(&self) -> String {
        match self {
            Drop::Tile(t) => format!("{} {}", RARITY_NAMES[t.rarity.min(4) as usize], t.tile_type),
            Drop::Component(c) => format!("{} {} part", RARITY_NAMES[c.rarity.min(4) as usize], slot_name(c.slot)),
        }
    }
}

pub fn slot_name(slot: u8) -> &'static str {
    match slot {
        0 => "torso",
        1 => "left arm",
        2 => "right arm",
        3 => "left leg",
        4 => "right leg",
        5 => "head",
        7 => "backpack",
        8 => "drone",
        _ => "part",
    }
}

/// The chassis' plumbing (links, returns, the energy intake): a bot's own come with its parts, so a loose one is no use. Picked up, one is
/// scrap at its rarity's value instead of a tile (the user, 2026-11-29: "maybe I could just get scrap for those").
pub fn is_plumbing(tile_type: &str) -> bool {
    tile_type.ends_with(" Link") || tile_type.ends_with(" Return") || tile_type == "Energy Intake"
}

pub fn is_structural(tile_type: &str) -> bool {
    STRUCTURAL_TILE_TYPES.contains(&tile_type) || tile_type == "Microcore"
}

fn type_multiplier(tile_type: &str, rarity: u8) -> f32 {
    if rarity >= MYTHIC {
        1.0
    } else if STRUCTURAL_TILE_TYPES.contains(&tile_type) {
        loot_tuning().structural_drop_multiplier
    } else if tile_type == "Microcore" {
        loot_tuning().microcore_drop_multiplier
    } else {
        1.0
    }
}

/// A chance that climbs with the wave from `start`, at least `least` and never over `most`. The ceiling wins over both: a mod that sets a ceiling of
/// zero means "never" (`clamp` stops the game when the ceiling is under the floor).
fn climbing(least: f32, start: f32, per_wave: f32, wave: u32, most: f32) -> f32 {
    (start + per_wave * wave as f32).max(least).min(most)
}

/// The Mythic rate that climbs with the wave (first Mythic around wave 30).
pub fn mythic_rate(wave: u32) -> f32 {
    climbing(DROP_RATES[4], 0.0, loot_tuning().mythic_per_wave, wave, loot_tuning().mythic_max)
}

/// Chance of a rarity roll improving a dropped tile (G `boosted_rarity`): a tier, rarely two. Pure.
/// A kill's chance to shed a Splitter on `wave`.
pub fn splitter_chance(wave: u32) -> f32 {
    let t = loot_tuning();
    (t.splitter_drop_chance + t.splitter_per_wave * wave as f32).clamp(0.0, t.splitter_max.max(t.splitter_drop_chance))
}

/// A dropped Splitter's rarity on `wave`: Common at first, Uncommon from wave 20, Rare from 50, Legendary from 100, Mythic from 150 (then the
/// usual chance of a step up), and `bonus` steps more for a big kill (a battleship, a carrier, a boss).
pub fn splitter_rarity(wave: u32, bonus: u8, r1: f32, r2: f32) -> u8 {
    let base = match wave {
        0..=19 => COMMON,
        20..=49 => UNCOMMON,
        50..=99 => RARE,
        100..=149 => LEGENDARY,
        _ => MYTHIC,
    };
    boosted_rarity((base + bonus).min(MYTHIC), wave, r1, r2)
}

pub fn boosted_rarity(rarity: u8, wave: u32, r1: f32, r2: f32) -> u8 {
    if rarity >= MYTHIC {
        return rarity;
    }
    let t = loot_tuning();
    let chance = climbing(t.boost_base, t.boost_base, t.boost_per_wave, wave, t.boost_max);
    if r1 >= chance {
        return rarity;
    }
    let mut out = rarity + 1;
    if out < MYTHIC && r2 < chance * 0.35 {
        out += 1;
    }
    out
}

/// The loot manager's running state (anti-flood, drought) plus what the player has found (for the discovery bonus).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LootState {
    /// tile type -> decayed recent drop count (a Vec, not a map, so iteration order is stable).
    pub recent: Vec<(String, f32)>,
    pub drought: u32,
    pub last_wave: u32,
    /// Wave of the player's last garage visit (the streak bonus counts waves since).
    pub garage_wave: u32,
    /// Tile types the player has owned (the discovery bonus favours the others).
    pub discovered: Vec<String>,
}

impl LootState {
    fn recent_of(&self, t: &str) -> f32 {
        self.recent.iter().find(|(n, _)| n == t).map_or(0.0, |(_, c)| *c)
    }

    /// Halve the anti-flood counts at every new wave.
    pub fn note_wave(&mut self, wave: u32) {
        if wave != self.last_wave {
            self.last_wave = wave;
            for (_, c) in self.recent.iter_mut() {
                *c *= 0.5;
            }
            self.recent.retain(|(_, c)| *c >= 0.05);
        }
    }

    fn note_dropped(&mut self, t: &str) {
        match self.recent.iter_mut().find(|(n, _)| n == t) {
            Some((_, c)) => *c += 1.0,
            None => self.recent.push((t.to_string(), 1.0)),
        }
    }

    pub fn note_discovered(&mut self, t: &str) {
        if !self.discovered.iter().any(|d| d == t) {
            self.discovered.push(t.to_string());
        }
    }

    pub fn streak_multiplier(&self, wave: u32) -> f32 {
        1.0 + loot_tuning().streak_drop_rate * wave.saturating_sub(self.garage_wave) as f32
    }

    /// Final per-tile drop chance for a kill (G `drop_chance`).
    pub fn drop_chance(&self, t: &LootTile, boss: bool, wave: u32) -> f32 {
        let structural = is_structural(&t.tile_type);
        let mythic = t.rarity >= MYTHIC;
        let base = if boss {
            loot_tuning().boss_tile_drop_chance
        } else if mythic {
            mythic_rate(wave)
        } else {
            DROP_RATES[t.rarity.min(4) as usize]
        };
        let mut c = base * type_multiplier(&t.tile_type, t.rarity);
        if !structural || mythic {
            c *= self.streak_multiplier(wave);
        }
        if !structural && !self.discovered.contains(&t.tile_type) {
            c *= loot_tuning().discovery_bonus;
        }
        c *= loot_tuning().flood_min.max(loot_tuning().flood_factor.dpowf(self.recent_of(&t.tile_type)));
        if !boss && !structural && self.drought > loot_tuning().pity_threshold {
            c += loot_tuning().pity_max_bonus.min(loot_tuning().pity_per_kill * (self.drought - loot_tuning().pity_threshold) as f32);
        }
        c.clamp(0.0, 1.0)
    }

    /// Roll the loot for one destroyed enemy carrying `kit`. `boss_slot_seed` varies procedural parts.
    pub fn roll_kill(&mut self, rng: &mut Rng, kit: &[LootTile], boss: bool, wave: u32) -> Vec<Drop> {
        self.note_wave(wave);
        let mut out = Vec::new();
        let boss25 = boss && wave.is_multiple_of(25);
        let mut dropped_tile = false;
        if boss {
            let rarity = if boss25 || rng.next_f32() < 0.3 { LEGENDARY } else { RARE };
            out.push(Drop::Component(procedural_component(rng, rarity, "Boss")));
        } else if rng.next_f32() <= loot_tuning().component_drop_chance {
            let rarity = if rng.next_f32() < 0.25 { UNCOMMON } else { COMMON };
            out.push(Drop::Component(procedural_component(rng, rarity, "Salvaged")));
        }
        for tile in kit {
            if boss25 {
                // the 25th-wave boss always sheds one rare-or-better tile, never plumbing
                if is_structural(&tile.tile_type) {
                    continue;
                }
                let rarity = if rng.next_f32() <= 0.10 { LEGENDARY } else { RARE };
                self.push_tile(&mut out, rng, LootTile::new(&tile.tile_type, rarity), wave);
                break;
            }
            if rng.next_f32() <= self.drop_chance(tile, boss, wave) {
                self.push_tile(&mut out, rng, tile.clone(), wave);
                dropped_tile = true;
            }
        }
        // a Splitter, whatever the bot carried: more often and finer as the waves climb; a boss always sheds one, a step finer
        let roll = rng.next_f32();
        if boss || roll < splitter_chance(wave) {
            let (r1, r2) = (rng.next_f32(), rng.next_f32());
            let rarity = splitter_rarity(wave, boss as u8, r1, r2);
            self.note_dropped("Splitter");
            out.push(Drop::Tile(LootTile::new("Splitter", rarity)));
            dropped_tile = true;
        }
        if !boss {
            self.drought = if dropped_tile { 0 } else { self.drought + 1 };
        }
        out
    }

    fn push_tile(&mut self, out: &mut Vec<Drop>, rng: &mut Rng, mut tile: LootTile, wave: u32) {
        if !is_structural(&tile.tile_type) {
            let (r1, r2) = (rng.next_f32(), rng.next_f32());
            tile.rarity = boosted_rarity(tile.rarity, wave, r1, r2);
        }
        self.note_dropped(&tile.tile_type);
        out.push(Drop::Tile(tile));
    }
}

/// A procedural component of a random slot (G `_create_procedural_component`, minus the shape, which the garage builds on equip).
pub fn procedural_component(rng: &mut Rng, rarity: u8, prefix: &'static str) -> ComponentDrop {
    const SLOTS: [u8; 7] = [1, 2, 3, 4, 5, 0, 7]; // arms, legs, head, torso, backpack (the draw is one number whatever the count, so the rest of the stream is unchanged)
    let slot = SLOTS[rng.below(SLOTS.len() as u32) as usize];
    ComponentDrop { slot, rarity, seed: rng.next_u32(), prefix, kit: 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ceiling_under_the_floor_means_never_and_does_not_stop_the_game() {
        assert_eq!(climbing(BOOST_BASE, BOOST_BASE, BOOST_PER_WAVE, 40, 0.0), 0.0);
        assert_eq!(climbing(DROP_RATES[4], 0.0, MYTHIC_PER_WAVE, 1, 0.0), 0.0);
        for wave in [0, 1, 7, 40, 200, 10_000] {
            assert_eq!(
                climbing(BOOST_BASE, BOOST_BASE, BOOST_PER_WAVE, wave, BOOST_MAX),
                (BOOST_BASE + BOOST_PER_WAVE * wave as f32).clamp(BOOST_BASE, BOOST_MAX)
            );
            assert_eq!(climbing(DROP_RATES[4], 0.0, MYTHIC_PER_WAVE, wave, MYTHIC_MAX), (MYTHIC_PER_WAVE * wave as f32).clamp(DROP_RATES[4], MYTHIC_MAX));
        }
    }

    #[test]
    fn splitters_come_more_often_and_finer_as_the_waves_climb() {
        assert!(splitter_chance(1) < splitter_chance(60) && splitter_chance(500) <= SPLITTER_MAX + 1e-6);
        assert_eq!(splitter_rarity(5, 0, 0.99, 0.99), COMMON);
        assert_eq!(splitter_rarity(30, 0, 0.99, 0.99), UNCOMMON);
        assert_eq!(splitter_rarity(60, 0, 0.99, 0.99), RARE);
        assert_eq!(splitter_rarity(120, 0, 0.99, 0.99), LEGENDARY);
        assert_eq!(splitter_rarity(200, 0, 0.99, 0.99), MYTHIC);
        assert_eq!(splitter_rarity(60, 2, 0.99, 0.99), MYTHIC, "a carrier's is two steps finer");
        // a kill with no Splitter in its kit still sheds them
        let count = |wave: u32| {
            let mut st = LootState::default();
            let mut rng = crate::rng::Rng::new(9);
            let kit = vec![LootTile::new("Amplifier", COMMON)];
            (0..2000).filter(|_| st.roll_kill(&mut rng, &kit, false, wave).iter().any(|d| matches!(d, Drop::Tile(t) if t.tile_type == "Splitter"))).count()
        };
        let (early, late) = (count(1), count(80));
        assert!(early > 100 && late > early * 2, "Splitters in 2000 kills: wave 1 {early}, wave 80 {late}");
        let mut rng = crate::rng::Rng::new(4);
        assert!(
            LootState::default().roll_kill(&mut rng, &[], true, 30).iter().any(|d| matches!(d, Drop::Tile(t) if t.tile_type == "Splitter")),
            "a boss always sheds one"
        );
    }

    fn kit() -> Vec<LootTile> {
        vec![LootTile::new("Amplifier", RARE), LootTile::new("Core Reactor", COMMON), LootTile::new("Microcore", COMMON), LootTile::new("Splitter", COMMON)]
    }

    #[test]
    fn structural_tiles_drop_far_less_but_mythic_is_exempt() {
        let s = LootState { garage_wave: 1, ..Default::default() };
        let plain = s.drop_chance(&LootTile::new("Splitter", COMMON), false, 1);
        let core = s.drop_chance(&LootTile::new("Core Reactor", COMMON), false, 1);
        let micro = s.drop_chance(&LootTile::new("Microcore", COMMON), false, 1);
        assert!(core < micro && micro < plain, "{core} {micro} {plain}");
        assert!((core - 0.30 * 0.12).abs() < 1e-5);
        let mythic_core = s.drop_chance(&LootTile::new("Core Reactor", MYTHIC), false, 1);
        let mythic_plain = s.drop_chance(&LootTile::new("Splitter", MYTHIC), false, 1);
        assert!(mythic_core > 0.0 && (mythic_core - DROP_RATES[4] * 1.0).abs() < 1e-5, "mythic plumbing keeps full odds: {mythic_core}");
        assert!(mythic_plain > mythic_core, "an undiscovered plain mythic also gets the discovery bonus");
    }

    #[test]
    fn mythic_rate_climbs_to_a_cap() {
        assert_eq!(mythic_rate(1), DROP_RATES[4]);
        assert!(mythic_rate(30) > mythic_rate(10));
        assert_eq!(mythic_rate(10_000), loot_tuning().mythic_max);
    }

    #[test]
    fn streak_discovery_and_flood_move_the_odds_as_documented() {
        let mut s = LootState { garage_wave: 1, ..Default::default() };
        let t = LootTile::new("Splitter", COMMON);
        let fresh = s.drop_chance(&t, false, 1);
        s.note_discovered("Splitter");
        assert!(s.drop_chance(&t, false, 1) < fresh, "a known type loses the discovery bonus");
        let known = s.drop_chance(&t, false, 1);
        assert!(s.drop_chance(&t, false, 11) > known, "ten waves out raises the odds");
        s.note_dropped("Splitter");
        s.note_dropped("Splitter");
        assert!(s.drop_chance(&t, false, 1) < known, "recent drops of the same type are damped");
        for _ in 0..50 {
            s.note_dropped("Splitter");
        }
        assert!((s.drop_chance(&t, false, 1) - known * loot_tuning().flood_min).abs() < 1e-5, "damping is floored");
    }

    #[test]
    fn a_long_drought_adds_pity_and_the_wave_halves_the_flood_count() {
        let mut s = LootState { garage_wave: 1, discovered: vec!["Amplifier".into()], drought: loot_tuning().pity_threshold, ..Default::default() };
        let t = LootTile::new("Amplifier", COMMON);
        let base = s.drop_chance(&t, false, 1);
        s.drought = loot_tuning().pity_threshold + 10;
        assert!((s.drop_chance(&t, false, 1) - base - 0.04).abs() < 1e-5);
        s.drought = 10_000;
        assert!((s.drop_chance(&t, false, 1) - base - loot_tuning().pity_max_bonus).abs() < 1e-5, "pity is capped");
        s.note_dropped("Amplifier");
        s.note_wave(2);
        assert!((s.recent_of("Amplifier") - 0.5).abs() < 1e-6);
        s.note_wave(3);
        s.note_wave(4);
        s.note_wave(5);
        s.note_wave(6);
        assert!(s.recent.is_empty(), "tiny counts are forgotten");
    }

    #[test]
    fn boost_never_lowers_and_stops_at_mythic() {
        assert_eq!(boosted_rarity(MYTHIC, 1, 0.0, 0.0), MYTHIC);
        assert_eq!(boosted_rarity(COMMON, 1, 0.99, 0.0), COMMON);
        assert_eq!(boosted_rarity(COMMON, 1, 0.0, 0.99), UNCOMMON);
        assert_eq!(boosted_rarity(COMMON, 1, 0.0, 0.0), RARE);
        assert_eq!(boosted_rarity(LEGENDARY, 1, 0.0, 0.0), MYTHIC);
        assert!(boosted_rarity(COMMON, 1, 0.1, 0.99) == COMMON, "wave 1 boost chance is 8.15%");
    }

    #[test]
    fn rolls_are_deterministic_and_drops_come_from_the_kit() {
        let run = |seed| {
            let mut s = LootState { garage_wave: 1, ..Default::default() };
            let mut r = Rng::new(seed);
            let mut all = Vec::new();
            for _ in 0..400 {
                all.extend(s.roll_kill(&mut r, &kit(), false, 3));
            }
            (all, s)
        };
        let (a, sa) = run(7);
        let (b, sb) = run(7);
        assert_eq!(a, b);
        assert_eq!(sa, sb);
        assert!(!a.is_empty(), "400 kills drop something");
        for d in &a {
            if let Drop::Tile(t) = d {
                assert!(["Amplifier", "Core Reactor", "Microcore", "Splitter"].contains(&t.tile_type.as_str()));
            }
        }
        let comps = a.iter().filter(|d| matches!(d, Drop::Component(_))).count();
        assert!((2..=30).contains(&comps), "about 3% of 400 kills: {comps}");
        assert_ne!(run(8).0, a);
    }

    #[test]
    fn the_25th_wave_boss_sheds_one_rare_plus_non_plumbing_tile_and_a_part() {
        let mut s = LootState { garage_wave: 25, ..Default::default() };
        for seed in 0..50 {
            let mut r = Rng::new(seed);
            let d = s.roll_kill(&mut r, &kit(), true, 25);
            let tiles: Vec<_> = d.iter().filter_map(|x| if let Drop::Tile(t) = x { Some(t) } else { None }).collect();
            // one rare-or-better tile of its own, and (since 2026-11-27) the Splitter every boss sheds
            let own: Vec<_> = tiles.iter().filter(|t| t.tile_type != "Splitter").collect();
            assert_eq!(own.len(), 1, "{tiles:?}");
            assert!(own[0].rarity >= RARE && !is_structural(&own[0].tile_type));
            assert!(tiles.iter().any(|t| t.tile_type == "Splitter" && t.rarity >= RARE), "the boss's Splitter is a step finer than wave 25's: {tiles:?}");
            assert!(d.iter().any(|x| matches!(x, Drop::Component(c) if c.rarity == LEGENDARY)));
        }
    }

    #[test]
    fn procedural_components_cover_every_slot_including_the_backpack() {
        let mut r = Rng::new(1);
        let mut seen = std::collections::HashSet::new();
        for _ in 0..200 {
            seen.insert(procedural_component(&mut r, COMMON, "Salvaged").slot);
        }
        assert_eq!(seen.len(), 7);
        assert!(seen.contains(&7), "backpacks drop");
    }

    #[test]
    fn labels_read_naturally() {
        assert_eq!(Drop::Tile(LootTile::new("Amplifier", LEGENDARY)).label(), "Legendary Amplifier");
        assert_eq!(Drop::Component(ComponentDrop { slot: 5, rarity: RARE, seed: 0, prefix: "Boss", kit: 0 }).label(), "Rare head part");
    }

    #[test]
    fn a_components_maker_comes_from_its_seed_and_all_eight_turn_up() {
        let d = |seed| ComponentDrop { slot: 1, rarity: 0, seed, prefix: "Debug", kit: 0 };
        assert_eq!(d(0x0003_0000).maker(), 3);
        assert_eq!(d(0x0003_0000).maker(), d(0x0003_0000).maker());
        let mut r = Rng::new(5);
        let seen: std::collections::HashSet<usize> = (0..200).map(|_| procedural_component(&mut r, COMMON, "Salvaged").maker()).collect();
        assert_eq!(seen.len(), 8);
    }
}
