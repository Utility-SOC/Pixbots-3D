//! The weapon roster: four kinds with their own projectile and effect. Kinetic is the plain gun (its damage and rate come from the bot's
//! `WeaponSpec`); the rest are single heavy projectiles fired from the first working muzzle. Real weapons come from the hex framework
//! later (element ratios); this is the variety to play with until then.

use pixbots_dmath::Det as _;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum WeaponKind {
    #[default]
    Kinetic = 0,
    /// A slow gravitational orb: where it lands it leaves a vortex that drags bots in and chews at them.
    Vortex = 1,
    /// A shell that bursts on impact: damage to every cube in a radius, strongest at the centre.
    Explosive = 2,
    /// A slow warhead with a huge, devastating blast.
    Nuclear = 3,
}

pub const WEAPON_COUNT: usize = 4;

/// What a non-kinetic weapon does (kinetic reads the bot's `WeaponSpec` instead).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeaponStats {
    pub speed: f32,
    pub ttl: f32,
    /// Seconds between shots.
    pub interval: f32,
    /// Blast / vortex radius (m).
    pub radius: f32,
    /// Damage to a cube at the centre of the blast (explosive, nuclear) or per pulse (vortex).
    pub damage: f32,
    /// Fraction of the damage left at the edge of the radius.
    pub edge: f32,
}

impl WeaponKind {
    pub fn from_index(i: usize) -> WeaponKind {
        match i {
            1 => WeaponKind::Vortex,
            2 => WeaponKind::Explosive,
            3 => WeaponKind::Nuclear,
            _ => WeaponKind::Kinetic,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            WeaponKind::Kinetic => "KINETIC",
            WeaponKind::Vortex => "VORTEX",
            WeaponKind::Explosive => "EXPLOSIVE",
            WeaponKind::Nuclear => "NUCLEAR",
        }
    }

    pub fn stats(self) -> WeaponStats {
        match self {
            WeaponKind::Kinetic => {
                WeaponStats { speed: crate::projectile::SHOT_SPEED, ttl: crate::projectile::SHOT_TTL, interval: 0.14, radius: 0.0, damage: 0.0, edge: 0.0 }
            }
            WeaponKind::Vortex => WeaponStats { speed: 150.0, ttl: 3.2, interval: 1.6, radius: 48.0, damage: 14.0, edge: 0.5 },
            WeaponKind::Explosive => WeaponStats { speed: 210.0, ttl: 3.0, interval: 0.8, radius: 24.0, damage: 55.0, edge: 0.25 },
            WeaponKind::Nuclear => WeaponStats { speed: 95.0, ttl: 7.4, interval: 6.0, radius: 150.0, damage: 420.0, edge: 0.3 },
        }
    }
}

/// A standing vortex: pulls enemy bots toward its centre and damages the cube between them and it, a few times a second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Field {
    pub pos: [f32; 3],
    pub radius: f32,
    pub ttl: f32,
    pub life: f32,
    pub owner: u8,
    /// Damage per pulse (0 = the classic vortex's own number).
    pub dmg: f32,
}

/// How a mount throws its shot. A Mythic Weapon Mount can be set to any of these (G's `mythic_pattern`); every other mount fires Normal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FirePattern {
    #[default]
    Normal = 0,
    /// Five pellets across a narrow fan, 40 % of the damage each.
    Shotgun = 1,
    /// Eight shots all the way round the bot, 50 % each.
    Radial = 2,
    /// One fast shot that passes through (up to two bots), losing a little each time.
    Beam = 3,
    /// A lobbed shell: it lands on the ground at the aim point after a flight time, with a ring marking the spot, and goes off as an explosion.
    Mortar = 4,
}

pub const PATTERN_COUNT: usize = 5;

/// How many fire groups a bot has.
pub const GROUP_COUNT: usize = 6;
/// Seconds between one weapon and the next in chain fire.
pub const CHAIN_INTERVAL: f32 = 0.16;

/// How the trigger fires the active group (MechWarrior's three).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FireMode {
    /// Every weapon in the group that is ready fires together, as long as the trigger is held.
    #[default]
    All,
    /// While the trigger is held, one weapon after another fires, a moment apart, round and round the group.
    Chain,
    /// Each press of the trigger fires one weapon, the next in the group.
    Single,
}

impl FireMode {
    pub fn next(self) -> FireMode {
        match self {
            FireMode::All => FireMode::Chain,
            FireMode::Chain => FireMode::Single,
            FireMode::Single => FireMode::All,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            FireMode::All => "FIRE ALL",
            FireMode::Chain => "CHAIN FIRE",
            FireMode::Single => "SINGLE FIRE",
        }
    }
}

impl FirePattern {
    pub fn from_index(i: usize) -> FirePattern {
        match i {
            1 => FirePattern::Shotgun,
            2 => FirePattern::Radial,
            3 => FirePattern::Beam,
            4 => FirePattern::Mortar,
            _ => FirePattern::Normal,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            FirePattern::Normal => "NORMAL",
            FirePattern::Shotgun => "SHOTGUN",
            FirePattern::Radial => "RADIAL BURST",
            FirePattern::Beam => "BEAM",
            FirePattern::Mortar => "MORTAR",
        }
    }
    /// The yaw of shot `n` of a volley from the mount's own heading, in radians (the weapons screen's dial draws these too).
    pub fn offset(self, n: usize) -> f32 {
        match self {
            FirePattern::Shotgun => (n as f32 - 2.0) * 0.1,
            FirePattern::Radial => n as f32 * std::f32::consts::TAU / 8.0,
            _ => 0.0,
        }
    }
    /// How many shots one trigger pull makes, and the share of the mount's damage each carries.
    pub fn shots(self) -> (usize, f32) {
        match self {
            FirePattern::Shotgun => (5, 0.4),
            FirePattern::Radial => (8, 0.5),
            _ => (1, 1.0),
        }
    }
}

/// A mortar shell in the air: where it will land, how long is left, and what it carries.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mortar {
    pub target: [f32; 3],
    pub left: f32,
    pub total: f32,
    pub owner: u8,
    pub dmg: f32,
    pub elem: u8,
}

/// A battleship's shell in the air: from its turret to where it lands, the seconds still to go (more than `total` while its turret waits its turn
/// in the salvo) and the whole flight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NavalShell {
    pub from: [f32; 3],
    pub target: [f32; 3],
    pub left: f32,
    pub total: f32,
    /// The firing side's owner id (a vehicle's).
    pub owner: u8,
    pub dmg: f32,
}

/// One weapon mount of a packet-driven bot: where its barrel is, what its packet makes of a shot, and which way the packet's entry face turns it.
/// Built from the bot's energy flow (`pixbots_build::shots`); the sim only fires it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MountSpec {
    pub muzzle: crate::body::Muzzle,
    /// Damage of a full-strength shot (the packet's energy times the tile's power multiplier, scaled to this game).
    pub damage: f32,
    /// The projectile it throws: a kinetic bolt, an explosive shell, a vortex orb, or the nuclear warhead.
    pub kind: WeaponKind,
    /// The packet's dominant element (G's numbering, 0 raw to 9 vampiric): tints the shot and keys the telemetry.
    pub elem: u8,
    /// Yaw offset of the shot from the aim, radians (G turns a shot 15 or 35 degrees, or right round, by which face the packet entered).
    pub angle: f32,
    /// Seconds between this mount's shots: heavier mounts fire more slowly, so damage per second grows more slowly than damage per shot.
    pub interval: f32,
    /// The packet's composition (each synergy's share, 0..=255) so the shot can be drawn as what it is made of.
    pub mix: [u8; crate::projectile::SYNERGIES],
    /// How the mount throws its shot (Mythic mounts can change it).
    pub pattern: FirePattern,
    /// The fire groups it is in, a bit each (bit 0 is group 1, up to `GROUP_COUNT`): it fires when its group is the active one and the trigger is held. A mount may
    /// be in several groups. Every mount starts in group 1 alone, so one trigger fires them all.
    pub groups: u8,
    /// A seeking missile: the shot steers onto the nearest enemy within `tune().seek_range`.
    pub seek: bool,
    /// The share of its seeking missiles that go past the target, close by (`SEEK_MISS` by the rack's rarity); 0 for every other weapon.
    pub miss: f32,
    /// How much wider its shots go off (an AREA rack: `tune().area_bonus` by its rarity); 0 for every other weapon.
    pub area: f32,
    /// Its shots never steer, whatever they are made of (an AREA rack).
    pub straight: bool,
    /// A three-hex weapon (G's capital tiles): 0 an ordinary mount, `SPECIAL_LANCE` a Lance Mount's beam, `SPECIAL_ORBIT` an Orbiting Array's orbs.
    pub special: u8,
    /// One shot goes out as this many smaller ones, the same total (a Mythic Chopper beside the mount); 1 is off.
    pub split: u8,
    /// Elements whose status its shots also leave at half strength (a Mythic Resonator's Sync procs), a bit each.
    pub procs: u16,
    /// The damage share its build loses to an energy loop (0: no loop). Above 0 the bot backfires now and then as it fires.
    pub loop_loss: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DecoyGenSpec {
    pub interval: f32,
    pub duration: f32,
    pub phase: f32,
    pub group: u8,
}

/// The new tiles' effects for the player's bot (`pixbots_build::gadgets`): a Ram Plate's damage per full-speed ram, a Capacitor's first-volley
/// multiplier, a Decoy Projector's (seconds between decoys, seconds each lasts), a Point-Defence Turret's (reach in metres at full bot scale,
/// seconds between shots), a Mythic Tractor Beam's (reach, pull in metres a second), the Overclocks' heat multiplier and a Spotter Uplink.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gadgets {
    pub ram: Option<f32>,
    /// A Ram Plate under a bot that lands on an enemy: the share of the enemy's hit points a full-speed landing takes.
    pub stomp: Option<f32>,
    pub capacitor: Option<f32>,
    pub decoy: Option<(f32, f32)>,
    pub decoy_gens: [Option<DecoyGenSpec>; 8],
    pub point_defence: Option<(f32, f32)>,
    pub tractor: Option<(f32, f32)>,
    pub overclock_heat: f32,
    pub uplink: bool,
    /// A Mythic Actuator's ramming style (G's schools): 0 velocity (rams softer), 1 ember (harder, and they burn), 2 balanced (a big knock back).
    pub ram_school: Option<u8>,
}

impl Default for Gadgets {
    fn default() -> Self {
        Gadgets {
            ram: None,
            stomp: None,
            capacitor: None,
            decoy: None,
            decoy_gens: [None; 8],
            point_defence: None,
            tractor: None,
            overclock_heat: 1.0,
            uplink: false,
            ram_school: None,
        }
    }
}

/// An AREA rack's missiles do not seek; their blast (a shell's, a nuke's, a vortex's field and pull) reaches this much further (the owner,
/// 2026-12-31: "should receive a bonus to the aoe of whatever warhead/energy packets they are charged with").
/// By the rack's rarity ("there should be a bigger bonus for aoe size based on the rarity of the missile launcher").
pub const AREA_BONUS: [f32; 5] = [0.5, 0.7, 0.9, 1.2, 1.5];

/// The share of a SEEKING Missile Rack's missiles that are close misses, by the rack's rarity (the owner, 2026-12-31: "lower quality missiles have more
/// +/-, they should for the most part hit the enemy but some proportion should be close misses").
pub const SEEK_MISS: [f32; 5] = [0.25, 0.20, 0.15, 0.10, 0.05];
/// A missile that steers at least this many target radii beside the middle of its target is a miss; a hit stays within `STRAY_HIT` of it.
pub const STRAY_MISS: f32 = 2.4;
pub const STRAY_HIT: f32 = 0.5;

pub const SPECIAL_LANCE: u8 = 1;
pub const SPECIAL_ORBIT: u8 = 2;
/// The Lance's beam: how far it reaches (metres) and how long it is drawn (seconds).
pub const LANCE_RANGE: f32 = 520.0;
pub const LANCE_FX: f32 = 0.7;
/// The Lance's residue (G's): its line lingers `RESIDUE_SECONDS`, hurting enemies within `RESIDUE_REACH` metres (full bot scale) of it
/// every `RESIDUE_PULSE` seconds, `RESIDUE_SHARE` of the beam's damage in all.
pub const RESIDUE_SECONDS: f32 = 6.0;
pub const RESIDUE_PULSE: f32 = 0.5;
pub const RESIDUE_REACH: f32 = 3.0;
pub const RESIDUE_SHARE: f32 = 0.6;
/// The Orbiting Array's dome (2026-11-28, the user: "a dome of weaponsfire projectiles, slowly, around my bot"): while a fight is on it adds one
/// small orb at a time, faster than ordinary fire, up to `DOME_MAX`, each on its own spot of a slowly turning hemisphere `DOME_RADIUS` out
/// (metres at full bot scale). An orb stays until it is spent: on an enemy it touches (within `ORB_REACH`), on a structure it brushes, or on
/// an enemy projectile it meets (within `ORB_CATCH`), which it destroys; a shell bursts out there instead of on the bot.
pub const DOME_MAX: usize = 40;
pub const DOME_RADIUS: f32 = 26.0;
pub const DOME_TURN: f32 = 0.3;
pub const ORB_REACH: f32 = 5.0;
pub const ORB_CATCH: f32 = 5.5;

/// A Lance beam just fired (cosmetic): from, to and the seconds it has left on screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LanceFx {
    pub from: [f32; 3],
    pub to: [f32; 3],
    pub ttl: f32,
}

/// One orb of a bot's dome.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Orb {
    pub owner: u8,
    /// Its spot on the dome (0 is the top).
    pub slot: u16,
    pub age: f32,
    pub dmg: f32,
    pub elem: u8,
    /// Where it is now (set each tick).
    pub pos: [f32; 3],
}

/// Spot `slot` of a dome round a bot at `centre` (radius `r`): a golden-angle spiral down a hemisphere, turned `turn` radians.
pub fn dome_spot(centre: [f32; 3], r: f32, slot: u16, turn: f32) -> [f32; 3] {
    let n = DOME_MAX as f32;
    let h = 1.0 - (slot as f32 + 0.5) / n * 1.35; // from the top down past the equator to guard the legs
    let ring = (1.0 - h * h).max(0.0).sqrt();
    let a = slot as f32 * 2.399_963 + turn;
    [centre[0] + a.dcos() * ring * r, centre[1] + h * r * 0.85, centre[2] + a.dsin() * ring * r]
}

/// Lightning: it arcs on through a struck bot up to this many times, to a cube within this reach (bot-local units), each jump at this share of the last one's damage.
pub const ARC_JUMPS: usize = 4;
pub const ARC_RANGE: f32 = 9.0;
pub const ARC_FALLOFF: f32 = 0.7;
/// Lightning pulls toward a bot within this range (metres) and this angle of its aim (radians): a burst of this many bolts, each this share of the shot's damage.
pub const LIGHTNING_RANGE: f32 = 90.0;
pub const LIGHTNING_CONE: f32 = 0.6;
pub const LIGHTNING_BOLTS: usize = 4;
pub const LIGHTNING_SHARE: f32 = 0.35;

/// How far a seeking missile looks for a target (metres), and how hard it turns (a vampiric share, as far as the steering goes).
pub const SEEK_RANGE: f32 = 320.0;
pub const SEEK_TURN_SHARE: f32 = 1.0;
/// How high above its target (metres) a seeking missile aims while it is pointing straight away from it: it climbs over the bot that fired it when it has to turn round.
pub const SEEK_LOFT: f32 = 90.0;

/// The share of its packet's damage an AI bot's shot carries.
pub const WEAK_SHOT: f32 = 0.35;
/// The share of its packet's damage every shot from a person's gun carries (it replaced the charge meter, 2026-12-24).
pub const PLAYER_SHOT: f32 = 0.5;

pub const VORTEX_LIFE: f32 = 4.5;
/// Pull speed at the centre of a vortex (m/s), falling to zero at its edge.
pub const VORTEX_PULL: f32 = 34.0;
/// Seconds between a vortex's damage pulses.
pub const VORTEX_PULSE: f32 = 0.25;
/// A vortex shot in flight drags the other side's bots toward it at this many metres a second at its centre (scaled by its vortex share), when at least this much of it is vortex.
pub const VORTEX_FLIGHT_PULL: f32 = 70.0;
pub const VORTEX_FLIGHT_MIN: f32 = 0.2;

/// A blast for the client to draw (an expanding sphere); pure event, cleared every tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blast {
    pub pos: [f32; 3],
    pub radius: f32,
    pub kind: WeaponKind,
}

/// The weapon numbers as one table (P4.11, `config/tables/weapons.json`). The `pub const`s above are the defaults; `tune()` is what the sim reads, so a mod can change
/// them with `set_tuning` before the first shot (the first call wins). With no table the values are exactly the constants, so nothing moves.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Tuning {
    pub chain_interval: f32,
    pub arc_jumps: usize,
    pub arc_range: f32,
    pub arc_falloff: f32,
    pub lightning_range: f32,
    pub lightning_cone: f32,
    pub lightning_bolts: usize,
    pub lightning_share: f32,
    pub seek_range: f32,
    pub seek_turn_share: f32,
    pub seek_loft: f32,
    pub area_bonus: [f32; 5],
    pub weak_shot: f32,
    pub player_shot: f32,
    pub vortex_life: f32,
    pub vortex_pull: f32,
    pub vortex_pulse: f32,
    pub vortex_flight_pull: f32,
    pub vortex_flight_min: f32,
}

impl Default for Tuning {
    fn default() -> Self {
        Tuning {
            chain_interval: CHAIN_INTERVAL,
            arc_jumps: ARC_JUMPS,
            arc_range: ARC_RANGE,
            arc_falloff: ARC_FALLOFF,
            lightning_range: LIGHTNING_RANGE,
            lightning_cone: LIGHTNING_CONE,
            lightning_bolts: LIGHTNING_BOLTS,
            lightning_share: LIGHTNING_SHARE,
            seek_range: SEEK_RANGE,
            seek_turn_share: SEEK_TURN_SHARE,
            seek_loft: SEEK_LOFT,
            area_bonus: AREA_BONUS,
            weak_shot: WEAK_SHOT,
            player_shot: PLAYER_SHOT,
            vortex_life: VORTEX_LIFE,
            vortex_pull: VORTEX_PULL,
            vortex_pulse: VORTEX_PULSE,
            vortex_flight_pull: VORTEX_FLIGHT_PULL,
            vortex_flight_min: VORTEX_FLIGHT_MIN,
        }
    }
}

static TUNING: std::sync::OnceLock<Tuning> = std::sync::OnceLock::new();

/// Use this table instead of the built-in numbers (before the first shot; the first call wins). Returns whether it took.
pub fn set_tuning(t: Tuning) -> bool {
    TUNING.set(t).is_ok()
}

/// The weapon numbers in force.
pub fn tune() -> &'static Tuning {
    TUNING.get_or_init(Tuning::default)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_roster_is_ordered_and_escalating() {
        for i in 0..WEAPON_COUNT {
            assert_eq!(WeaponKind::from_index(i) as usize, i);
        }
        assert!(WeaponKind::Nuclear.stats().radius > 4.0 * WeaponKind::Explosive.stats().radius);
        assert!(WeaponKind::Nuclear.stats().interval > WeaponKind::Explosive.stats().interval);
        assert!(WeaponKind::Nuclear.stats().speed < WeaponKind::Explosive.stats().speed, "the warhead is slow");
        assert_eq!(WeaponKind::from_index(99), WeaponKind::Kinetic);
    }
}
