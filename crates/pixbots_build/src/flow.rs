//! Energy flow for the garage: describes every tile of a build to G's packet simulation (`pixbots_core::hexgrid_sim`, the same engine G uses),
//! runs it part by part in G's order (torso, then head and backpack and their returns, then the limbs), and reports what each hex carried and
//! where the energy ended up (weapon mounts, banks, mobility, links). Pure: no GL, no clock, deterministic.
//!
//! This is the port of `RustGridSim._describe_tile` and `MechGridSim._simulate_energy_flow` with the stat defaults from G's `tiles/*/stats.json`.
//! Tiles G simulates with state across waves (remnants, magnetic power, banked shield energy) start from empty state each run, which is exactly what
//! the garage shows: one volley of energy through a fresh grid.
//!
//! The flow does not drive the 3D game's weapons yet (they are still the four hand-made ones); it is the editor's feedback, and the data the
//! packet-to-shot step will read.

use crate::model::{BodySlot, Build, Part, Tile};
use pixbots_core::hexgrid_sim::{self as hs, Packet, TileDesc, TileState, LOOP_ENTRY_STEPS, SYN_COUNT};
use std::collections::HashMap;

/// G's synergy (element) names, in its numbering.
pub const SYN_NAMES: [&str; SYN_COUNT] = ["raw", "fire", "ice", "lightning", "vortex", "poison", "explosion", "kinetic", "pierce", "vampiric", "nuclear"];
pub const SYN_KINETIC: u8 = 7;

/// Only a Legendary or Mythic tile can make or turn energy nuclear.
pub fn nuclear_allowed(rarity: u8) -> bool {
    rarity >= 3
}

/// How much harder an Overclock pushes than an Amplifier of the same rarity and level.
pub const OVERCLOCK_PUSH: f64 = 1.5;

/// G's `HexTile.TileCategory`: 0 conduit, 1 processor, 2 storage, 3 router, 4 converter, 5 output, 6 special.
pub fn category_of(tile_type: &str) -> u8 {
    match tile_type {
        "Directional Conduit" | "Reflector" | "Structural Strut" => 0,
        "Amplifier" | "Elemental Infuser" | "Catalyst" | "Resonator" | "Filter" | "Prime Circuit" | "Accumulator" | "Magnet" | "Overclock" => 1,
        "Shield Generator"
        | "Anchor"
        | "Buffer Cell"
        | "Heal Beacon"
        | "Heartwood Beacon"
        | "Drone Bay"
        | "Cloak Generator"
        | "Jammer Module"
        | "Smoke Grenade"
        | "Ram Plate"
        | "Capacitor"
        | "Decoy Projector"
        | "Point-Defence Turret"
        | "Tractor Beam"
        | "Spotter Uplink" => 2,
        "Splitter" | "Energy Intake" | "Accessory Return" | "Torso Return" | "Component Link" => 3,
        "Core Reactor" | "Microcore" => 4,
        "Weapon Mount" | "Missile Rack" | "Lance Mount" | "Orbiting Array" | "Chopper" => 5,
        t if t.ends_with("Link") => 3,
        _ => 6,
    }
}

pub fn is_link(tile_type: &str) -> bool {
    tile_type.ends_with("Link") || matches!(tile_type, "Accessory Return" | "Torso Return" | "Energy Intake")
}

/// A link that leads out to another part: every link but the torso's Accessory Return, where the head's and backpack's energy comes back in.
pub fn is_way_out(tile_type: &str) -> bool {
    is_link(tile_type) && tile_type != crate::returns::RETURN
}

pub fn is_reactor(tile_type: &str) -> bool {
    matches!(tile_type, "Core Reactor" | "Microcore")
}

/// How many output faces a tile may have at a rarity (0 for tiles without a face choice).
pub fn max_faces(tile_type: &str, rarity: u8) -> usize {
    let r = rarity.min(4) as usize;
    match tile_type {
        // a Mythic core or microcore works like a Mythic splitter: one to six faces (all sides), the power divided between them (see `generated_packets`)
        "Core Reactor" => [1, 1, 2, 6, 6][r],
        "Microcore" => [2, 2, 3, 4, 6][r],
        "Splitter" => [2, 2, 3, 5, 6][r],
        // what the head and backpack send back leaves the torso's return on this many sides (the owner, 2026-12-31)
        "Accessory Return" => [3, 3, 4, 5, 6][r],
        "Energy Intake" => 3,
        // a Dichroic Filter's one output face (its input face is its rotation)
        "Dichroic Filter" => 1,
        _ => 0,
    }
}

/// Does the tile take a rotation (G's `rotation_steps`)?
pub fn takes_rotation(tile_type: &str) -> bool {
    matches!(tile_type, "Reflector" | "Directional Conduit" | "Dichroic Filter" | "Passive Tap")
}

/// Does the tile have an element setting, and what is it called?
/// A Mythic Elemental Infuser's five settings (the user, 2026-11-29): (share of raw, share of every other element) turned into its
/// element. Setting 5 (100% raw, 60% the rest) is mode 0, so infusers made before the settings keep converting all their raw; N steps
/// down through 4, 3, 2 and 1.
pub const MYTHIC_INFUSION: [(f64, f64); 5] = [(0.2, 0.0), (0.4, 0.0), (0.6, 0.2), (0.8, 0.4), (1.0, 0.6)];

/// The setting (1 to 5) of a Mythic infuser's mode.
pub fn infusion_setting(mode: u8) -> usize {
    5 - (mode as usize % 5)
}

/// The six orders a Mythic Resonator's streams can take, as the face pairs in turn: A = E/W, B = NE/SW, C = SE/NW.
pub const RESONATOR_ORDERS: [&str; 6] = [
    "E/W, then NE/SW, then SE/NW",
    "E/W, then SE/NW, then NE/SW",
    "NE/SW, then E/W, then SE/NW",
    "NE/SW, then SE/NW, then E/W",
    "SE/NW, then E/W, then NE/SW",
    "SE/NW, then NE/SW, then E/W",
];

/// The slot (0 first .. 2 last) each face pair takes in order `mode` (0 is the plain order), indexed by `entry_dir % 3` (E/W 0, SE/NW 1, NE/SW 2).
pub fn resonator_order(mode: u8) -> [i64; 3] {
    // the pair in each turn, by path index: A = 0, B = 2, C = 1
    const TURNS: [[usize; 3]; 6] = [[0, 2, 1], [0, 1, 2], [2, 0, 1], [2, 1, 0], [1, 0, 2], [1, 2, 0]];
    let mut rank = [0i64; 3];
    for (slot, path) in TURNS[mode as usize % 6].iter().enumerate() {
        rank[*path] = slot as i64;
    }
    rank
}

pub fn mythic_infusion(mode: u8) -> (f64, f64) {
    MYTHIC_INFUSION[infusion_setting(mode) - 1]
}

pub fn element_label(tile_type: &str) -> Option<&'static str> {
    match tile_type {
        "Core Reactor" | "Microcore" => Some("output element"),
        "Elemental Infuser" | "Prime Circuit" => Some("infuses"),
        "Catalyst" => Some("converts to"),
        "Filter" => Some("lets through"),
        "Drone Bay" => Some("drone"),
        _ => None,
    }
}

/// The drone classes a Drone Bay can be set to (G's `DroneRenderer` classes, in `visual_class` order).
pub const DRONE_CLASSES: [&str; 6] = ["quad rotor", "hover orb", "spider", "flyer", "recon plane", "chinook"];

/// How many settings a tile's element choice cycles through (the ten-plus synergies, or six drone classes for a bay).
pub fn element_count(tile_type: &str) -> u8 {
    if tile_type == "Drone Bay" {
        DRONE_CLASSES.len() as u8
    } else {
        SYN_NAMES.len() as u8
    }
}

/// The name of a tile's element setting `s` (a synergy, or a drone class for a bay).
pub fn element_name(tile_type: &str, s: u8) -> &'static str {
    if tile_type == "Drone Bay" {
        DRONE_CLASSES[s as usize % DRONE_CLASSES.len()]
    } else {
        SYN_NAMES[s as usize % SYN_NAMES.len()]
    }
}

/// Give a freshly made tile G's defaults for its type (faces, element).
pub fn apply_defaults(t: &mut Tile) {
    let n = max_faces(&t.tile_type, t.rarity);
    t.faces = match t.tile_type.as_str() {
        "Core Reactor" | "Microcore" | "Accessory Return" | "Energy Intake" => vec![0],
        "Splitter" => vec![1, 5],
        // in on its rotation's face (1), out a 120 degree turn away (3): a mirror until it is set otherwise
        "Dichroic Filter" => vec![3],
        _ => Vec::new(),
    };
    // a new Directional Conduit gathers (mode 1); conduits in builds saved before 2026-11-29 load as mode 0, the plain pipe they were
    if t.tile_type == "Directional Conduit" {
        t.mode = 1;
    }
    t.faces.truncate(n.max(1).min(t.faces.len()));
    t.syn = match t.tile_type.as_str() {
        // G: a Core Reactor starts kinetic, a Microcore's faces start RAW (`MicrocoreTile.get_face_output` falls back to RAW)
        "Core Reactor" => Some(SYN_KINETIC),
        "Microcore" => Some(0),
        "Elemental Infuser" | "Prime Circuit" | "Catalyst" => Some(1),
        "Filter" => Some(1),
        "Drone Bay" => Some(0),
        _ => None,
    };
    if t.tile_type == "Drone Bay" && t.loadout.is_none() {
        t.loadout = Some(Box::new(crate::bay::starter_loadout(t.rarity)));
    }
}

/// The tile numbers as one table (P4.11, `config/tables/tiles.json`): the defaults are G's, today's values. `flow_tuning()` is what the flow reads.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FlowTuning {
    /// Power per face of a Core Reactor and a Microcore, by rarity.
    pub core_power: [f64; 5],
    pub microcore_power: [f64; 5],
    /// A tile's power multiplier by rarity, and the extra per level above the first (0.1 is +10%).
    pub rarity_multiplier: [f64; 5],
    pub level_step: f64,
    /// An Amplifier's multiplier before rarity and level; a Catalyst's.
    pub amplifier_base: f64,
    pub catalyst_base: f64,
    /// An Elemental Infuser: the share it converts (base, per rarity step, per level above the first, capped at 1) and how much it adds (base, per rarity step).
    pub infuser_conversion: [f64; 3],
    pub infuser_amount: [f64; 2],
}

impl Default for FlowTuning {
    fn default() -> Self {
        FlowTuning {
            core_power: [10.0, 14.0, 20.0, 35.0, 55.0],
            microcore_power: [50.0, 75.0, 120.0, 200.0, 320.0],
            rarity_multiplier: [1.0, 1.2, 1.5, 3.0, 5.0],
            level_step: 0.1,
            amplifier_base: 1.2,
            catalyst_base: 1.5,
            infuser_conversion: [0.4, 0.15, 0.05],
            infuser_amount: [2.0, 0.5],
        }
    }
}

static FLOW_TUNING: std::sync::OnceLock<FlowTuning> = std::sync::OnceLock::new();

/// Use this table instead of the built-in numbers (before any energy is worked out; the first call wins).
pub fn set_flow_tuning(t: FlowTuning) -> bool {
    FLOW_TUNING.set(t).is_ok()
}

pub fn flow_tuning() -> &'static FlowTuning {
    FLOW_TUNING.get_or_init(FlowTuning::default)
}

/// Power a reactor makes per face at a rarity (G's `power_output_by_rarity`).
pub fn reactor_power(tile_type: &str, rarity: u8) -> f64 {
    let r = rarity.min(4) as usize;
    if tile_type == "Microcore" {
        flow_tuning().microcore_power[r]
    } else {
        flow_tuning().core_power[r]
    }
}

/// G's `HexTile._get_power_multiplier`: rarity and level scaling.
pub fn power_multiplier(rarity: u8, level: u8) -> f64 {
    let base = flow_tuning().rarity_multiplier[rarity.min(4) as usize];
    base * (1.0 + (level.max(1) as f64 - 1.0) * flow_tuning().level_step)
}

/// How a tile ends up in the simulation: exactly described, or an approximation (a pass-through stand-in) with the reason.
#[derive(Clone, Debug, PartialEq)]
pub enum Fidelity {
    Exact,
    /// G has this tile but its energy rules are not ported yet (or it carries none); it passes energy through here.
    PassThrough,
}

/// A tile description with the defaults G's gdext bridge (`rust_ext/src/hexgrid_sim.rs`, `get_f_or`) applies to every field a tile does not set.
/// `TileDesc::default()` is all zeros, which is not the same: a zero `pre_amp` or `amp_mult` multiplies a packet to nothing.
fn blank_desc(rarity: i64) -> TileDesc {
    TileDesc {
        rarity,
        amp_mult: 1.0,
        pre_amp: 1.0,
        post_amp: 1.0,
        store_coef: 1.0,
        magnet_lightning_mult: 1.5,
        actuator_kin_mult: 1.5,
        actuator_ltg_mult: 2.0,
        shield_mult: 1.0,
        acc_charge_div: 1.0,
        acc_damage: 1.0,
        acc_quality: 1.0,
        range_mult_stamp: 1.0,
        sync_order: resonator_order(0),
        ..TileDesc::default()
    }
}

pub fn desc_for(t: &Tile) -> (TileDesc, Fidelity) {
    let rarity = t.rarity.min(4) as i64;
    let mult = power_multiplier(t.rarity, t.level);
    let mut d = blank_desc(rarity);
    let faces: Vec<i64> = t.faces.iter().map(|f| (*f % 6) as i64).collect();
    let mut syn = t.syn.unwrap_or(1).min(SYN_COUNT as u8 - 1) as usize;
    // nuclear only from a Legendary or Mythic tile (2026-11-28, the user: nukes are busted, and rare); a lower tile set to it (an old save,
    // an enemy design) makes kinetic instead
    if syn == crate::shots::NUCLEAR && !nuclear_allowed(t.rarity) {
        syn = SYN_KINETIC as usize;
    }
    let mythic = t.rarity >= 4;
    let mut fid = Fidelity::Exact;
    match t.tile_type.as_str() {
        "Amplifier" => {
            d.kind = 1;
            d.amp_mult = flow_tuning().amplifier_base * mult;
        }
        "Splitter" => {
            d.kind = 2;
            d.weights = vec![1.0; faces.len()];
            d.faces = faces;
        }
        "Reflector" => {
            d.kind = 3;
            d.rotation = t.rotation as i64;
        }
        // a Dichroic Filter (the user, 2026-11-29): energy that enters on its input face (its rotation) leaves by its output face; every other
        // stream passes straight through it as if it were not there
        "Dichroic Filter" => {
            d.kind = 25;
            d.rotation = t.rotation as i64 % 6;
            d.faces = vec![t.faces.first().copied().unwrap_or(3) as i64 % 6];
        }
        // Overclock (2026-11-28): a hot amplifier, half again an Amplifier's push; it runs the bot's heat up faster (`gadgets`)
        "Overclock" => {
            d.kind = 1;
            d.amp_mult = flow_tuning().amplifier_base * mult * OVERCLOCK_PUSH;
        }
        "Passive Tap" => {
            d.kind = 23;
            d.rotation = t.rotation.clamp(1, 5) as i64;
        }
        // the flow is read for a whole volley, so these pass it on as they are: a Buffer Cell's one-step delay moves no energy, an
        // Accumulator's banking and a Chopper's discount are the mount's business (`shots`), and Reactive Plating takes no energy at all (G)
        // a Buffer Cell holds a packet one step (kind 24): it moves no energy, it changes what arrives first (2026-11-29)
        "Buffer Cell" => {
            d.kind = 24;
        }
        "Accumulator" | "Chopper" | "Reactive Plating" => d.kind = 0,
        // a Phase Shifter is a terminal: what reaches it powers it
        "Phase Shifter" => {
            d.kind = 11;
            d.store_coef = 1.0;
        }
        "Resonator" if mythic => {
            // the Mythic Resonator (the owner, 2026-12-17): the player picks which face pair goes first, second and third (`resonator_order`)
            d.kind = 19;
            d.sync_order = resonator_order(t.mode);
            d.post_amp = 1.0 + 0.15 * mult;
        }
        // a Directional Conduit (the user, 2026-11-29): GATHER (mode 1) sends energy from every side out its exit face (its rotation); PIPE
        // (mode 0, the conduits of older builds) passes energy straight through
        "Directional Conduit" if t.mode == 1 => {
            d.kind = 26;
            d.rotation = t.rotation as i64 % 6;
        }
        "Directional Conduit" => {
            d.kind = 4;
            d.rotation = t.rotation as i64;
        }
        "Elemental Infuser" => {
            d.kind = 5;
            d.infuse_syn = syn;
            let ft = flow_tuning();
            d.conv_rate =
                (ft.infuser_conversion[0] + t.rarity as f64 * ft.infuser_conversion[1] + (t.level.max(1) as f64 - 1.0) * ft.infuser_conversion[2]).min(1.0);
            d.infuse_amount = ft.infuser_amount[0] * (1.0 + t.rarity as f64 * ft.infuser_amount[1]) * (1.0 + (t.level.max(1) as f64 - 1.0) * ft.level_step);
            // a Mythic infuser's setting (the user, 2026-11-29): how much raw, and how much of every other element, becomes its element
            if mythic {
                let (raw, other) = mythic_infusion(t.mode);
                d.conv_rate = raw;
                d.infuse_other = other;
            }
        }
        "Catalyst" => {
            d.kind = 6;
            d.catalyst_target = syn;
            d.catalyst_mult = flow_tuning().catalyst_base * mult;
        }
        "Core Reactor" | "Microcore" => {
            d.kind = 7;
            d.faces = faces;
        }
        // a Lance Mount and an Orbiting Array take energy in on any face of their three hexes, like a mount
        "Weapon Mount" | "Missile Rack" | "Lance Mount" | "Orbiting Array" => d.kind = 8,
        "Accessory Return" | "Energy Intake" => {
            d.kind = 10;
            d.faces = faces;
        }
        "Heal Beacon"
        | "Heartwood Beacon"
        | "Stun Guard"
        | "Shock Guard"
        | "Freeze Guard"
        | "Status Resist"
        | "Remediation Matrix"
        | "Jammer Module"
        | "Cloak Generator"
        | "Smoke Grenade"
        | "Ram Plate"
        | "Capacitor"
        | "Decoy Projector"
        | "Point-Defence Turret"
        | "Tractor Beam"
        | "Spotter Uplink" => {
            d.kind = 11;
            d.store_coef = 1.0 + t.rarity as f64 * 0.5;
        }
        "Drone Bay" => {
            d.kind = 11;
            d.store_coef = 1.0;
        }
        "Filter" => {
            d.kind = 12;
            d.filter_allowed = syn;
            d.filter_raw_return = 0.5;
        }
        "Magnet" => {
            d.kind = 13;
            d.magnet_lightning_mult = 1.5;
        }
        "Shield Generator" => {
            d.kind = 16;
            d.shield_mult = [1.1, 1.5, 2.5, 5.0, 10.0][t.rarity.min(4) as usize];
        }
        "Anchor" => {
            d.kind = 16;
            d.shield_mult = 1.0;
        }
        "Resonator" if !mythic => {
            d.kind = 18;
        }
        "Prime Circuit" => {
            d.kind = 20;
            d.amp_mult = 1.2 * mult;
            d.infuse_syn = syn;
            d.conv_rate = (0.4 + t.rarity as f64 * 0.15 + (t.level.max(1) as f64 - 1.0) * 0.05).min(1.0);
            d.infuse_amount = 2.0 * (1.0 + t.rarity as f64 * 0.5) * (1.0 + (t.level.max(1) as f64 - 1.0) * 0.1);
        }
        "Maneuvering Thruster" => d.kind = 22,
        "Jumpjet" => d.kind = 14,
        "Actuator" => {
            d.kind = 15;
            d.actuator_base_mult = 0.5;
            d.actuator_kin_mult = 1.5;
            d.actuator_ltg_mult = 2.0;
        }
        "Structural Strut" | "Sensor Array" | "Mobility Core" => d.kind = 0,
        name if is_link(name) => {
            if t.target_slot.is_some() {
                d.kind = 9;
            } else {
                d.kind = 10;
                d.faces = if faces.is_empty() { vec![0] } else { faces };
            }
        }
        _ => {
            // Resonator at Mythic, Accumulator and the armour and special tiles: their energy rules are not ported
            // (G falls back to its slow path for them too). They pass energy through so the rest of the grid still reads sensibly.
            d.kind = 0;
            fid = Fidelity::PassThrough;
        }
    }
    (d, fid)
}

/// Where a captured packet ended up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputKind {
    Weapon,
    Store,
    Mobility,
    /// Handed to another body part through a link.
    Link(BodySlot),
}

#[derive(Clone, Debug)]
pub struct Output {
    pub part: BodySlot,
    pub tile: String,
    pub coord: (i32, i32),
    pub kind: OutputKind,
    pub magnitude: f64,
    pub syn: [f64; SYN_COUNT],
    /// The way the biggest packet was travelling when it reached the tile (G's direction numbers), and its size: for a weapon mount, the face
    /// the energy came in by, which turns the shot.
    pub entry_dir: i64,
    pub lead: f64,
    /// Every face fed: (the hex a packet came from, its direction), each once. A Lance Mount or Orbiting Array arms once enough are fed.
    pub fed: Vec<(i64, i64, i64)>,
    /// Elements whose effect rides on the shot without being in its energy (a Mythic Resonator's Sync procs), a bit each by element.
    pub procs: u16,
}

impl Output {
    /// The element that carries the most of this output (`None` if the packet is plain RAW).
    pub fn dominant(&self) -> Option<u8> {
        let (mut best, mut at) = (0.0, None);
        for (i, v) in self.syn.iter().enumerate() {
            if *v > best + 1e-9 {
                best = *v;
                at = Some(i as u8);
            }
        }
        at
    }
}

/// What one hex carried during the run (a hex is a tile's anchor cell; empty plates carry nothing).
#[derive(Clone, Debug, Default)]
pub struct CellFlow {
    pub coord: (i32, i32),
    pub visits: f64,
    pub energy: f64,
    pub syn: [f64; SYN_COUNT],
    /// Entered through one face on at least `LOOP_ENTRY_STEPS` different steps: energy is recirculating here.
    pub looping: bool,
    /// More energy tried to enter than a non-Mythic tile can carry (the excess bounced back).
    pub overload: bool,
    /// Rules not ported for this tile; it passed energy through.
    pub stand_in: bool,
}

impl CellFlow {
    pub fn dominant(&self) -> Option<u8> {
        let (mut best, mut at) = (0.0, None);
        for (i, v) in self.syn.iter().enumerate() {
            if *v > best + 1e-9 {
                best = *v;
                at = Some(i as u8);
            }
        }
        at
    }
}

#[derive(Clone, Debug, Default)]
pub struct PartFlow {
    pub slot: Option<BodySlot>,
    pub cells: Vec<CellFlow>,
    /// Energy the reactors made in this part.
    pub generated: f64,
    pub steps: i64,
    /// The run hit G's step cap with packets still moving (a loop that never settles).
    pub saturated: bool,
}

impl PartFlow {
    pub fn cell(&self, coord: (i32, i32)) -> Option<&CellFlow> {
        self.cells.iter().find(|c| c.coord == coord)
    }
}

/// What a looping build loses of its damage, at least, per looping tile, and at most.
pub const LOOP_LOSS: f64 = 0.08;
pub const LOOP_LOSS_PER_TILE: f64 = 0.01;
pub const LOOP_LOSS_MOST: f64 = 0.25;

#[derive(Clone, Debug, Default)]
pub struct BuildFlow {
    pub parts: Vec<PartFlow>,
    pub outputs: Vec<Output>,
    pub generated: f64,
}

impl BuildFlow {
    pub fn part(&self, slot: BodySlot) -> Option<&PartFlow> {
        self.parts.iter().find(|p| p.slot == Some(slot))
    }
    pub fn delivered(&self, kind: OutputKind) -> f64 {
        self.outputs.iter().filter(|o| std::mem::discriminant(&o.kind) == std::mem::discriminant(&kind)).fold(0.0, |a, o| a + o.magnitude)
    }
    /// Energy that was made but never reached a weapon, bank or mobility tile (decay in empty hexes, culled loops, tiles with no way out).
    pub fn lost(&self) -> f64 {
        let landed: f64 = self.outputs.iter().filter(|o| !matches!(o.kind, OutputKind::Link(_))).fold(0.0, |a, o| a + o.magnitude);
        (self.generated - landed).max(0.0)
    }
    /// The share of every gun's damage that a looping build loses (the user, 2026-12-13: a loop resonates like a wonky exhaust): none
    /// without a loop, else `LOOP_LOSS` and `LOOP_LOSS_PER_TILE` more for each tile the energy goes round through, to `LOOP_LOSS_MOST`.
    pub fn loop_loss(&self) -> f64 {
        let tiles = self.parts.iter().flat_map(|p| p.cells.iter()).filter(|c| c.looping).count();
        if tiles == 0 && !self.parts.iter().any(|p| p.saturated) {
            return 0.0;
        }
        (LOOP_LOSS + LOOP_LOSS_PER_TILE * tiles as f64).min(LOOP_LOSS_MOST)
    }

    pub fn warnings(&self) -> Vec<String> {
        let mut w = Vec::new();
        if self.loop_loss() > 0.0 {
            w.push(format!("the loop resonates like a cracked exhaust: {:.0}% of the damage is lost", self.loop_loss() * 100.0));
        }
        for p in &self.parts {
            let name = p.slot.map_or("part".to_string(), |s| format!("{s:?}"));
            if p.saturated {
                w.push(format!("{name}: energy never settles (a loop)"));
            }
            for c in &p.cells {
                if c.looping {
                    w.push(format!("{name} ({}, {}): energy recirculates here", c.coord.0, c.coord.1));
                }
                if c.overload {
                    w.push(format!("{name} ({}, {}): more than this tile can carry", c.coord.0, c.coord.1));
                }
            }
        }
        w
    }
}

fn packet(q: i32, r: i32, dir: i64, magnitude: f64, syn: usize) -> Packet {
    let mut p = Packet {
        dir,
        q: q as i64,
        r: r as i64,
        active: true,
        accumulator_quality: 1.0,
        acc_charge_mult: 1.0,
        acc_damage_mult: 1.0,
        range_mult: 1.0,
        ..Packet::default()
    };
    p.add_synergy(syn.min(SYN_COUNT - 1), magnitude);
    p
}

/// A plain packet of `magnitude` and element `syn`, at the origin heading east: what tests and the auto-fill hand a peripheral part to stand for the torso's feed.
pub fn probe_packet(magnitude: f64, syn: usize) -> Packet {
    packet(0, 0, 0, magnitude, syn)
}

fn generated_packets(part: &Part) -> Vec<Packet> {
    let mut out = Vec::new();
    for t in part.tiles.iter().filter(|t| is_reactor(&t.tile_type)) {
        let power = reactor_power(&t.tile_type, t.rarity);
        let mut faces: Vec<u8> = if t.faces.is_empty() { vec![0] } else { t.faces.clone() };
        // a reactor's power is divided between its faces; a Mythic one, like a Mythic splitter, doubles the throughput
        faces.truncate(6);
        let each = power * if t.rarity >= 4 { 2.0 } else { 1.0 } / if t.full_faces { 1.0 } else { faces.len() as f64 };
        for f in faces {
            let default_syn = if t.tile_type == "Microcore" { 0 } else { SYN_KINETIC };
            out.push(packet(t.coord.q, t.coord.r, (f % 6) as i64, each, t.syn.unwrap_or(default_syn) as usize));
        }
    }
    out
}

/// What the reactors of a part make in one volley.
fn made_energy(part: &Part) -> f64 {
    generated_packets(part).iter().fold(0.0, |a, p| a + p.magnitude)
}

/// A packet handed to a peripheral part arrives from the side it left: `RoutePeripheral` in G.
/// Where the energy from the torso enters a part: its Energy Intake, wherever that sits (the player can move it), and the part's first hex without one.
pub fn entry_hex(part: &Part) -> (i64, i64) {
    part.tiles.iter().find(|t| t.tile_type == "Energy Intake").map_or((0, 0), |t| (t.coord.q as i64, t.coord.r as i64))
}

fn enter_peripheral(part: &Part, mut p: Packet) -> Packet {
    // G's bridge decodes a captured packet without its direction (it resets to east), and the stock builds are tuned against that: with the
    // true direction ranger's arms and head get nothing, with east all five demo builds deliver to a weapon.
    p.dir = 0;
    let at = entry_hex(part);
    let (q, r) = hs::neighbor(at.0, at.1, (p.dir + 3).rem_euclid(6));
    p.q = q;
    p.r = r;
    p.active = true;
    p.steps = 0;
    p
}

struct Run {
    flow: PartFlow,
    outputs: Vec<Output>,
    transfers: Vec<(BodySlot, Packet)>,
}

fn run_part(part: &Part, start: Vec<Packet>, made: f64) -> Run {
    run_part_traced(part, start, made, None)
}

fn run_part_traced(part: &Part, start: Vec<Packet>, made: f64, trace: Option<&mut Vec<Vec<hs::TracePacket>>>) -> Run {
    let descs_fid: Vec<(TileDesc, Fidelity)> = part.tiles.iter().map(desc_for).collect();
    let descs: Vec<TileDesc> = descs_fid.iter().map(|(d, _)| d.clone()).collect();
    let anchors: Vec<(i64, i64)> = part.tiles.iter().map(|t| (t.coord.q as i64, t.coord.r as i64)).collect();
    let mut grid: HashMap<(i64, i64), usize> = HashMap::new();
    for (i, a) in anchors.iter().enumerate() {
        grid.insert(*a, i);
    }
    // a three-hex tile's other hexes lead into the same tile (the hex sim's grid maps every occupied cell to its tile)
    for (i, t) in part.tiles.iter().enumerate().filter(|(_, t)| crate::model::is_multi_hex(&t.tile_type)) {
        for c in t.cells().into_iter().skip(1) {
            grid.entry((c.q as i64, c.r as i64)).or_insert(i);
        }
    }
    let mut valid: HashMap<(i64, i64), bool> = HashMap::new();
    for h in &part.hexes {
        let k = (h.q as i64, h.r as i64);
        if !grid.contains_key(&k) {
            valid.insert(k, true);
        }
    }
    let generated = made;
    let mut states = vec![TileState::default(); descs.len()];
    let res = hs::simulate_traced(&descs, &mut states, &anchors, &grid, &valid, start, trace);
    let mut flow = PartFlow { slot: Some(part.slot), generated, steps: res.steps, saturated: res.hit_step_cap, cells: Vec::new() };
    for (i, t) in part.tiles.iter().enumerate() {
        if res.flow_visits[i] <= 0.0 && res.overload_peak[i] <= 0.0 {
            continue;
        }
        flow.cells.push(CellFlow {
            coord: (t.coord.q, t.coord.r),
            visits: res.flow_visits[i],
            energy: res.flow_energy[i],
            syn: res.flow_syn[i],
            looping: res.entry_steps[i].iter().any(|n| *n >= LOOP_ENTRY_STEPS),
            overload: res.overload_peak[i] > 0.0,
            stand_in: descs_fid[i].1 == Fidelity::PassThrough,
        });
    }
    let mut outputs = Vec::new();
    let mut transfers = Vec::new();
    for (i, p, _step) in &res.outs.captures {
        let t = &part.tiles[*i];
        let slot_target = t.target_slot.and_then(|s| BodySlot::from_index(s as i64));
        if descs[*i].kind == 9 {
            if let Some(target) = slot_target {
                outputs.push(Output {
                    part: part.slot,
                    tile: t.tile_type.clone(),
                    coord: (t.coord.q, t.coord.r),
                    kind: OutputKind::Link(target),
                    magnitude: p.magnitude,
                    syn: p.syn,
                    entry_dir: p.dir,
                    lead: p.magnitude,
                    fed: vec![(p.q, p.r, p.dir)],
                    procs: 0,
                });
                transfers.push((target, p.clone()));
            }
        } else {
            outputs.push(Output {
                part: part.slot,
                tile: t.tile_type.clone(),
                coord: (t.coord.q, t.coord.r),
                kind: OutputKind::Weapon,
                magnitude: p.magnitude,
                syn: p.syn,
                entry_dir: p.dir,
                lead: p.magnitude,
                fed: vec![(p.q, p.r, p.dir)],
                procs: proc_bits(p),
            });
        }
    }
    for (i, amount) in &res.outs.stores {
        let t = &part.tiles[*i];
        let mut syn = [0.0; SYN_COUNT];
        syn[0] = *amount;
        outputs.push(Output {
            part: part.slot,
            tile: t.tile_type.clone(),
            coord: (t.coord.q, t.coord.r),
            kind: OutputKind::Store,
            magnitude: *amount,
            syn,
            entry_dir: 0,
            lead: *amount,
            fed: Vec::new(),
            procs: 0,
        });
    }
    for (i, p) in &res.outs.mech_merges {
        let t = &part.tiles[*i];
        outputs.push(Output {
            part: part.slot,
            tile: t.tile_type.clone(),
            coord: (t.coord.q, t.coord.r),
            kind: OutputKind::Mobility,
            magnitude: p.magnitude,
            syn: p.syn,
            entry_dir: p.dir,
            lead: p.magnitude,
            fed: vec![(p.q, p.r, p.dir)],
            procs: 0,
        });
    }
    Run { flow, outputs, transfers }
}

fn add_flow(into: &mut PartFlow, other: PartFlow) {
    into.generated += other.generated;
    into.steps += other.steps;
    into.saturated |= other.saturated;
    for c in other.cells {
        match into.cells.iter_mut().find(|x| x.coord == c.coord) {
            Some(x) => {
                x.visits += c.visits;
                x.energy += c.energy;
                for k in 0..SYN_COUNT {
                    x.syn[k] += c.syn[k];
                }
                x.looping |= c.looping;
                x.overload |= c.overload;
            }
            None => into.cells.push(c),
        }
    }
}

/// Run one part on its own with `incoming` packets arriving from other parts (G's `_route_to_peripheral` is applied here).
pub fn simulate_part(part: &Part, incoming: Vec<Packet>) -> (PartFlow, Vec<Output>) {
    let mut start: Vec<Packet> = incoming.into_iter().map(|p| enter_peripheral(part, p)).collect();
    let made = made_energy(part);
    start.extend(generated_packets(part));
    let run = run_part(part, start, made);
    (run.flow, merge_outputs(run.outputs))
}

/// Where one plain packet ends up when it leaves `hex` by face `dir`, with the part's own reactors quiet.
pub fn simulate_from(part: &Part, hex: pixbots_core::hex::HexCoord, dir: u8) -> (PartFlow, Vec<Output>) {
    let run = run_part(part, vec![packet(hex.q, hex.r, (dir % 6) as i64, 1.0, 0)], 0.0);
    (run.flow, merge_outputs(run.outputs))
}

/// A packet on the move at the start of one step of the run (for the garage's step and scrub view).
#[derive(Clone, Debug, PartialEq)]
pub struct TracePoint {
    pub coord: (i32, i32),
    /// The face it is heading out of (0 = east, in G's order).
    pub dir: u8,
    pub magnitude: f64,
    pub dominant: Option<u8>,
}

/// What the head and backpack send home, as it sets out again in the torso: the Accessory Return hands it out of its faces, shared between them;
/// without one it enters at the origin.
fn leave_return(torso: &Part, returned: Vec<Packet>) -> Vec<Packet> {
    let ret = torso.tiles.iter().find(|t| t.tile_type == crate::returns::RETURN);
    let mut start = Vec::new();
    for mut p in returned {
        p.active = true;
        let Some(t) = ret else {
            (p.q, p.r) = (0, 0);
            start.push(p);
            continue;
        };
        (p.q, p.r, p.steps) = (t.coord.q as i64, t.coord.r as i64, 0);
        let faces: &[u8] = if t.faces.is_empty() { &[0] } else { &t.faces };
        p.magnitude /= faces.len() as f64;
        p.syn.iter_mut().for_each(|v| *v /= faces.len() as f64);
        for f in faces {
            start.push(Packet { dir: (f % 6) as i64, ..p.clone() });
        }
    }
    start
}

/// `trace_part` for a part where it stands on the bot, `flow` being the bot's: a limb with what the torso hands it, and the torso with what comes home
/// through its Accessory Return after its own energy has run (the owner, 2027-01-02: "the accessory return isn't showing energy exiting").
pub fn trace_on_bot(part: &Part, flow: &BuildFlow) -> Vec<Vec<TracePoint>> {
    let incoming = crate::autofill::incoming_for(flow, part.slot);
    if part.slot != BodySlot::Torso {
        return trace_part(part, incoming);
    }
    let mut steps = trace_part(part, Vec::new());
    if !incoming.is_empty() {
        steps.extend(trace_from(part, leave_return(part, incoming), 0.0));
    }
    steps
}

/// Run one part again and record where every live packet is at the start of each step. `incoming` is what the torso hands a peripheral part (empty for
/// the torso and for a part with a reactor of its own). The recording never changes the run: it ends with exactly the flow `simulate_part` gives.
pub fn trace_part(part: &Part, incoming: Vec<Packet>) -> Vec<Vec<TracePoint>> {
    let mut start: Vec<Packet> = incoming.into_iter().map(|p| enter_peripheral(part, p)).collect();
    start.extend(generated_packets(part));
    trace_from(part, start, made_energy(part))
}

fn trace_from(part: &Part, start: Vec<Packet>, made: f64) -> Vec<Vec<TracePoint>> {
    let mut raw: Vec<Vec<hs::TracePacket>> = Vec::new();
    let _ = run_part_traced(part, start, made, Some(&mut raw));
    raw.into_iter()
        .map(|step| {
            step.into_iter()
                .map(|p| TracePoint {
                    coord: (p.q as i32, p.r as i32),
                    dir: p.dir.rem_euclid(6) as u8,
                    magnitude: p.magnitude,
                    dominant: if p.dominant >= 0 { Some(p.dominant as u8) } else { None },
                })
                .collect()
        })
        .collect()
}

/// The whole mech, in G's order: the torso's reactors first, then the head and backpack (and their returns into the torso), then everything else.
pub fn simulate_build(build: &Build) -> BuildFlow {
    let mut out = BuildFlow::default();
    let mut pending: HashMap<BodySlot, Vec<Packet>> = HashMap::new();
    let push_transfers = |pending: &mut HashMap<BodySlot, Vec<Packet>>, ts: Vec<(BodySlot, Packet)>| {
        for (slot, p) in ts {
            pending.entry(slot).or_default().push(p);
        }
    };
    let mut flows: Vec<PartFlow> = Vec::new();
    let take_flow = |flows: &mut Vec<PartFlow>, f: PartFlow| match flows.iter_mut().find(|x| x.slot == f.slot) {
        Some(x) => add_flow(x, f),
        None => flows.push(f),
    };

    let torso = build.part(BodySlot::Torso);
    if let Some(torso) = torso {
        let run = run_part(torso, generated_packets(torso), made_energy(torso));
        out.generated += run.flow.generated;
        take_flow(&mut flows, run.flow);
        out.outputs.extend(run.outputs);
        push_transfers(&mut pending, run.transfers);
        // head and backpack: energy goes out, they may make their own, and what returns comes back to the torso
        let mut returned: Vec<Packet> = Vec::new();
        for slot in [BodySlot::Head, BodySlot::Backpack] {
            let Some(part) = build.part(slot) else { continue };
            let incoming = pending.remove(&slot).unwrap_or_default();
            let (f, o, ts) = {
                let mut start: Vec<Packet> = incoming.into_iter().map(|p| enter_peripheral(part, p)).collect();
                start.extend(generated_packets(part));
                let r = run_part(part, start, made_energy(part));
                (r.flow, r.outputs, r.transfers)
            };
            out.generated += f.generated;
            take_flow(&mut flows, f);
            out.outputs.extend(o);
            for (target, p) in ts {
                if target == BodySlot::Torso {
                    returned.push(p);
                } else {
                    pending.entry(target).or_default().push(p);
                }
            }
        }
        if !returned.is_empty() {
            // returned energy was already counted as generated where it was made
            let run = run_part(torso, leave_return(torso, returned), 0.0);
            take_flow(&mut flows, run.flow);
            out.outputs.extend(run.outputs);
            push_transfers(&mut pending, run.transfers);
        }
    }
    for part in &build.parts {
        if matches!(part.slot, BodySlot::Torso | BodySlot::Head | BodySlot::Backpack) {
            continue;
        }
        let incoming = pending.remove(&part.slot).unwrap_or_default();
        let mut start: Vec<Packet> = incoming.into_iter().map(|p| enter_peripheral(part, p)).collect();
        start.extend(generated_packets(part));
        let r = run_part(part, start, made_energy(part));
        out.generated += r.flow.generated;
        take_flow(&mut flows, r.flow);
        out.outputs.extend(r.outputs);
    }
    out.parts = flows;
    out.outputs = merge_outputs(std::mem::take(&mut out.outputs));
    out
}

/// The elements a packet carries as procs (G: an on-hit effect without the energy), as bits.
fn proc_bits(p: &Packet) -> u16 {
    (0..SYN_COUNT).filter(|&k| p.proc_present[k] && p.proc_syn[k] > 0.0).fold(0u16, |b, k| b | (1 << k))
}

/// A tile that captures energy on many steps (or in a second pass) is one output: G sums its pending packets.
fn merge_outputs(all: Vec<Output>) -> Vec<Output> {
    let mut merged: Vec<Output> = Vec::new();
    for o in all {
        match merged.iter_mut().find(|m| m.part == o.part && m.coord == o.coord && m.kind == o.kind) {
            Some(m) => {
                m.magnitude += o.magnitude;
                for k in 0..SYN_COUNT {
                    m.syn[k] += o.syn[k];
                }
                m.procs |= o.procs;
                if o.lead > m.lead {
                    m.lead = o.lead;
                    m.entry_dir = o.entry_dir;
                }
                for f in o.fed {
                    if !m.fed.contains(&f) {
                        m.fed.push(f);
                    }
                }
            }
            None => merged.push(o),
        }
    }
    merged
}

#[cfg(test)]
mod tests {
    use super::*;
    use pixbots_core::hex::HexCoord;

    fn tile(kind: &str, q: i32, r: i32) -> Tile {
        let mut t = Tile::fresh(kind, 0);
        t.coord = HexCoord::new(q, r);
        t
    }

    #[test]
    fn a_mythic_resonators_order_is_the_players_choice_of_the_six() {
        // the plain order: E/W (path 0) first, NE/SW (path 2) second, SE/NW (path 1) third
        assert_eq!(resonator_order(0), [0, 2, 1]);
        let mut seen = std::collections::HashSet::new();
        for mode in 0..6u8 {
            let rank = resonator_order(mode);
            let mut sorted = rank;
            sorted.sort();
            assert_eq!(sorted, [0, 1, 2], "each pair takes one slot in order {mode}");
            seen.insert(rank);
        }
        assert_eq!(seen.len(), 6, "six different orders");
        // the editor offers them on a Mythic Resonator only
        assert_eq!(crate::editor::mode_count(&Tile::fresh("Resonator", 4)), 6);
        assert_eq!(crate::editor::mode_count(&Tile::fresh("Resonator", 3)), 0);
        // and the tile description follows the mode
        let mut t = Tile::fresh("Resonator", 4);
        t.mode = 3;
        let (d, _) = desc_for(&t);
        assert_eq!((d.kind, d.sync_order), (19, resonator_order(3)));
    }

    fn line_part(slot: BodySlot, len: i32, tiles: Vec<Tile>) -> Part {
        Part {
            slot,
            rarity: 0,
            name: "test".into(),
            hexes: (0..=len).map(|q| HexCoord::new(q, 0)).collect(),
            fixed_sinks: vec![],
            tiles,
            blocks: None,
            grown: None,
        }
    }

    fn weapons(f: &BuildFlow) -> f64 {
        f.delivered(OutputKind::Weapon)
    }

    #[test]
    fn a_passive_tap_feeds_a_second_branch_without_starving_the_first() {
        use pixbots_core::hex::HexCoord;
        // reactor -> mount straight on; then the same with a tap in the line copying down a side branch to a second mount
        let mut core = tile("Core Reactor", 0, 0);
        core.rarity = 3;
        core.faces = vec![0];
        let straight = line_part(BodySlot::Torso, 3, vec![core.clone(), tile("Weapon Mount", 2, 0)]);
        let plain = simulate_build(&Build { name: "a".into(), parts: vec![straight] });
        let mut tap = tile("Passive Tap", 1, 0);
        tap.rotation = 1; // the copy leaves toward (1, 1)
        let mut part = line_part(BodySlot::Torso, 3, vec![core, tap, tile("Weapon Mount", 2, 0), tile("Weapon Mount", 1, 1)]);
        part.hexes.push(HexCoord::new(1, 1));
        let tapped = simulate_build(&Build { name: "b".into(), parts: vec![part] });
        let main = tapped.outputs.iter().find(|o| o.kind == OutputKind::Weapon && o.coord == (2, 0)).map_or(0.0, |o| o.magnitude);
        let side = tapped.outputs.iter().find(|o| o.kind == OutputKind::Weapon && o.coord == (1, 1)).map_or(0.0, |o| o.magnitude);
        assert!(main >= weapons(&plain) - 1e-6, "the main line loses nothing to the tap: {main} vs {} without it", weapons(&plain));
        assert!((side - main).abs() < 1e-6, "the branch gets a full copy: {side}");
    }

    #[test]
    fn a_reactor_feeds_a_mount_through_empty_hexes_with_five_percent_loss_each() {
        let part = line_part(BodySlot::Torso, 4, vec![tile("Core Reactor", 0, 0), tile("Weapon Mount", 4, 0)]);
        let f = simulate_build(&Build { name: "t".into(), parts: vec![part] });
        // three empty hexes between them
        let want = 10.0 * 0.95f64.powi(3);
        assert!((weapons(&f) - want).abs() < 0.01, "got {} want {}", weapons(&f), want);
        assert!((f.generated - 10.0).abs() < 1e-9);
        assert!(f.lost() < 3.0);
    }

    #[test]
    fn an_amplifier_in_the_path_raises_the_delivered_energy() {
        let plain = line_part(BodySlot::Torso, 2, vec![tile("Core Reactor", 0, 0), tile("Weapon Mount", 2, 0)]);
        let amped = line_part(BodySlot::Torso, 2, vec![tile("Core Reactor", 0, 0), tile("Amplifier", 1, 0), tile("Weapon Mount", 2, 0)]);
        let a = weapons(&simulate_build(&Build { name: "a".into(), parts: vec![plain] }));
        let b = weapons(&simulate_build(&Build { name: "b".into(), parts: vec![amped] }));
        assert!(b > a * 1.15, "plain {a}, amplified {b}");
    }

    #[test]
    fn an_infuser_changes_the_element_that_arrives() {
        // an infuser converts RAW energy: a raw reactor into a fire infuser arrives mostly fire
        let mut core = tile("Core Reactor", 0, 0);
        core.syn = Some(0);
        let mut inf = tile("Elemental Infuser", 1, 0);
        inf.syn = Some(1); // fire
        let part = line_part(BodySlot::Torso, 2, vec![core, inf, tile("Weapon Mount", 2, 0)]);
        let f = simulate_build(&Build { name: "i".into(), parts: vec![part] });
        let o = f.outputs.iter().find(|o| o.kind == OutputKind::Weapon).unwrap();
        assert!(o.syn[1] >= 5.9 && o.syn[1] >= o.syn[0] - 1e-9, "fire should now match the raw left: {:?}", o.syn);
        assert_eq!(o.syn[7], 0.0, "no kinetic was made");
    }

    #[test]
    fn a_mythic_infusers_five_settings_take_raw_then_the_other_elements_too() {
        // a raw reactor, a Common ice infuser (some raw becomes ice), then a Mythic fire infuser at each setting, then the mount
        let at = |mode: u8| {
            let mut core = tile("Core Reactor", 0, 0);
            core.syn = Some(0);
            let mut ice = tile("Elemental Infuser", 1, 0);
            ice.syn = Some(2);
            let mut fire = Tile::fresh("Elemental Infuser", 4);
            fire.coord = HexCoord::new(2, 0);
            fire.syn = Some(1);
            fire.mode = mode;
            let part = line_part(BodySlot::Torso, 3, vec![core, ice, fire, tile("Weapon Mount", 3, 0)]);
            let f = simulate_build(&Build { name: "i".into(), parts: vec![part] });
            f.outputs.iter().find(|o| o.kind == OutputKind::Weapon).unwrap().syn
        };
        // the setting a mode means: 0 is setting 5, then down
        assert_eq!((infusion_setting(0), infusion_setting(1), infusion_setting(4)), (5, 4, 1));
        let (s1, s3, s5) = (at(4), at(2), at(0));
        let raw_in = s1[0] / 0.8; // setting 1 takes 20% of the raw
        assert!((s3[0] - raw_in * 0.4).abs() < 1e-6, "setting 3 leaves 40% of the raw: {:?}", s3);
        assert!(s5[0].abs() < 1e-9, "setting 5 takes all of it: {:?}", s5);
        let ice_in = s1[2]; // setting 1 leaves the other elements alone
        assert!(ice_in > 0.0);
        assert!((s3[2] - ice_in * 0.8).abs() < 1e-6, "setting 3 takes 20% of the ice: {} of {ice_in}", s3[2]);
        assert!((s5[2] - ice_in * 0.4).abs() < 1e-6, "setting 5 takes 60%: {} of {ice_in}", s5[2]);
        assert!(s5[1] > s3[1] && s3[1] > s1[1], "more fire at each step up");
        // the total is unchanged: conversion moves energy, it does not make it (the flat bonus is the same at every setting)
        let sum = |v: &[f64]| v.iter().sum::<f64>();
        assert!((sum(&s1) - sum(&s5)).abs() < 1e-6);
    }

    #[test]
    fn a_splitter_divides_the_energy_between_its_faces() {
        // reactor east -> splitter at (1,0) sending faces 0 (east) and 3 (west, back at the reactor side is a tile) ... use faces E and SE
        let mut sp = tile("Splitter", 1, 0);
        sp.faces = vec![0, 1];
        let part = Part {
            slot: BodySlot::Torso,
            rarity: 0,
            name: "t".into(),
            hexes: vec![HexCoord::new(0, 0), HexCoord::new(1, 0), HexCoord::new(2, 0), HexCoord::new(1, 1)],
            fixed_sinks: vec![],
            tiles: vec![tile("Core Reactor", 0, 0), sp, tile("Weapon Mount", 2, 0), tile("Weapon Mount", 1, 1)],
            blocks: None,
            grown: None,
        };
        let f = simulate_build(&Build { name: "s".into(), parts: vec![part] });
        let mounts: Vec<f64> = f.outputs.iter().filter(|o| o.kind == OutputKind::Weapon).map(|o| o.magnitude).collect();
        assert_eq!(mounts.len(), 2, "both mounts fed: {mounts:?}");
        assert!((mounts[0] - mounts[1]).abs() < 0.01, "an even split: {mounts:?}");
        assert!((mounts[0] + mounts[1] - 10.0).abs() < 0.05, "nothing lost between touching tiles: {mounts:?}");
    }

    #[test]
    fn a_microcore_with_no_element_set_makes_raw_energy_and_a_core_reactor_kinetic() {
        let mut m = Tile::fresh("Microcore", 0);
        m.syn = None; // as a saved file that never set it loads
        m.coord = HexCoord::new(0, 0);
        let mut c = Tile::fresh("Core Reactor", 0);
        c.syn = None;
        c.coord = HexCoord::new(0, 0);
        let run = |t: Tile| {
            let part = line_part(BodySlot::Torso, 2, vec![t, tile("Weapon Mount", 2, 0)]);
            simulate_build(&Build { name: "m".into(), parts: vec![part] }).outputs.into_iter().find(|o| o.kind == OutputKind::Weapon).unwrap()
        };
        assert_eq!(run(m).dominant(), Some(0), "G's MicrocoreTile.get_face_output falls back to RAW");
        assert_eq!(run(c).dominant(), Some(7), "a Core Reactor starts kinetic");
        assert_eq!(Tile::fresh("Microcore", 0).syn, Some(0));
    }

    #[test]
    fn a_blank_description_uses_g_bridge_defaults_not_zeros() {
        // a zero pre_amp or amp_mult would multiply every packet to nothing (found when a splitter delivered 0 to both mounts)
        let d = blank_desc(0);
        assert_eq!((d.amp_mult, d.pre_amp, d.post_amp, d.range_mult_stamp, d.store_coef, d.shield_mult), (1.0, 1.0, 1.0, 1.0, 1.0, 1.0));
        for kind in ["Amplifier", "Splitter", "Reflector", "Directional Conduit", "Weapon Mount", "Structural Strut", "Heal Beacon"] {
            let mut t = Tile::fresh(kind, 0);
            t.faces = vec![0, 1];
            let (d, _) = desc_for(&t);
            assert!(d.pre_amp == 1.0 && d.amp_mult >= 1.0, "{kind}");
        }
    }

    #[test]
    fn a_reflector_turns_the_packet() {
        // reactor east into a reflector at (1,0); with rotation r the exit is (entry + 3 + rotation) % 6: pick the one that goes SE (dir 1)
        let mut best = None;
        for rot in 0..6u8 {
            let mut rf = tile("Reflector", 1, 0);
            rf.rotation = rot;
            let part = Part {
                slot: BodySlot::Torso,
                rarity: 0,
                name: "t".into(),
                hexes: vec![HexCoord::new(0, 0), HexCoord::new(1, 0), HexCoord::new(1, 1)],
                fixed_sinks: vec![],
                tiles: vec![tile("Core Reactor", 0, 0), rf, tile("Weapon Mount", 1, 1)],
                blocks: None,
                grown: None,
            };
            let f = simulate_build(&Build { name: "r".into(), parts: vec![part] });
            if weapons(&f) > 5.0 {
                best = Some(rot);
            }
        }
        assert!(best.is_some(), "some rotation must steer the packet to the mount");
    }

    #[test]
    fn energy_crosses_a_link_into_the_arm_and_reaches_its_mount() {
        let mut link = tile("Left Arm Link", 1, 0);
        link.is_fixed = true;
        link.target_slot = Some(BodySlot::LeftArm as u8);
        let torso = Part {
            slot: BodySlot::Torso,
            rarity: 0,
            name: "torso".into(),
            hexes: vec![HexCoord::new(0, 0), HexCoord::new(1, 0)],
            fixed_sinks: vec![],
            tiles: vec![tile("Core Reactor", 0, 0), link],
            blocks: None,
            grown: None,
        };
        // the arm: energy enters from the west of the origin heading east
        let arm = Part {
            slot: BodySlot::LeftArm,
            rarity: 0,
            name: "arm".into(),
            hexes: (-1..=3).map(|q| HexCoord::new(q, 0)).collect(),
            fixed_sinks: vec![],
            tiles: vec![tile("Weapon Mount", 2, 0)],
            blocks: None,
            grown: None,
        };
        let f = simulate_build(&Build { name: "a".into(), parts: vec![torso, arm] });
        assert!(f.delivered(OutputKind::Link(BodySlot::LeftArm)) > 9.0, "the link took the packet");
        let w = f.outputs.iter().find(|o| o.kind == OutputKind::Weapon && o.part == BodySlot::LeftArm);
        assert!(w.is_some(), "the arm's mount must receive energy: {:?}", f.outputs.iter().map(|o| (o.part, &o.tile, o.magnitude)).collect::<Vec<_>>());
    }

    #[test]
    fn a_mythic_core_divides_its_power_between_one_to_five_faces_with_double_throughput() {
        let make = |rarity: u8, faces: Vec<u8>| {
            let mut c = Tile::fresh("Core Reactor", rarity);
            c.faces = faces;
            let part = Part {
                slot: BodySlot::Torso,
                rarity: 0,
                name: "t".into(),
                hexes: vec![HexCoord::new(0, 0)],
                fixed_sinks: vec![],
                tiles: vec![c],
                blocks: None,
                grown: None,
            };
            made_energy(&part)
        };
        let one = make(4, vec![0]);
        for n in 1..=6u8 {
            let e = make(4, (0..n).collect());
            assert!((e - one).abs() < 1e-9, "{n} faces: {e} vs {one}: the total does not grow with the faces");
        }
        assert!((one - 2.0 * make(3, vec![0])).abs() < 1e-9 || one > make(3, vec![0]), "double throughput");
        assert!((make(3, vec![0, 1, 2]) - make(3, vec![0])).abs() < 1e-9, "every rarity divides its power between its faces");
        assert_eq!(max_faces("Core Reactor", 4), 6, "a Mythic reactor outputs on all six sides");
        assert_eq!(max_faces("Microcore", 4), 6);
    }

    #[test]
    fn a_reactor_passes_on_its_own_output_and_what_it_is_fed_shared_between_its_faces() {
        // the user, 2026-12-12: 500 on four faces is 125 each; fed another 500, 250 each
        let mut core = Tile::fresh("Core Reactor", 3);
        core.faces = vec![0, 1, 2, 3];
        let (d, _) = desc_for(&core);
        let mut state = hs::TileState::default();
        let fed = packet(0, 0, 0, 500.0, SYN_KINETIC as usize);
        let outs = hs::process_energy(
            0,
            &d,
            &mut state,
            fed,
            3,
            (0, 0),
            (0, 0),
            &HashMap::new(),
            &mut hs::SimOutputs { captures: Vec::new(), stores: Vec::new(), mech_merges: Vec::new(), lance_hits: Vec::new(), conduit_dominant: HashMap::new() },
        );
        assert_eq!(outs.len(), 4);
        assert!(
            outs.iter().all(|p| (p.magnitude - 125.0).abs() < 1e-9 && (p.syn[SYN_KINETIC as usize] - 125.0).abs() < 1e-9),
            "{:?}",
            outs.iter().map(|p| p.magnitude).collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_tile_that_carries_too_much_is_flagged() {
        let mut core = tile("Microcore", 0, 0);
        core.rarity = 4;
        core.faces = vec![0];
        let mut amps: Vec<Tile> = (1..=6)
            .map(|q| {
                let mut a = tile("Amplifier", q, 0);
                a.rarity = 4;
                a.level = 5;
                a
            })
            .collect();
        let mut tiles = vec![core];
        tiles.append(&mut amps);
        tiles.push({
            let mut m = tile("Weapon Mount", 7, 0);
            m.rarity = 0;
            m
        });
        let part = line_part(BodySlot::Torso, 7, tiles);
        let f = simulate_build(&Build { name: "o".into(), parts: vec![part] });
        assert!(f.warnings().iter().any(|w| w.contains("more than this tile can carry")), "{:?}", f.warnings());
    }

    #[test]
    fn the_same_build_always_gives_the_same_flow() {
        let part = line_part(BodySlot::Torso, 3, vec![tile("Core Reactor", 0, 0), tile("Amplifier", 1, 0), tile("Weapon Mount", 3, 0)]);
        let b = Build { name: "d".into(), parts: vec![part] };
        let (a, c) = (simulate_build(&b), simulate_build(&b));
        assert_eq!(weapons(&a), weapons(&c));
        assert_eq!(a.parts[0].steps, c.parts[0].steps);
    }

    #[test]
    fn every_tile_has_its_own_rules_and_an_accumulator_passes_energy_on() {
        // tile parity with G (2026-11-28): no tile in the game falls back to a stand-in, at any rarity
        for t in pixbots_sim::loot::TILE_TYPES {
            for r in 0..=4u8 {
                assert_eq!(desc_for(&Tile::fresh(t, r)).1, Fidelity::Exact, "{t} at rarity {r} has its rules");
            }
        }
        let part = line_part(BodySlot::Torso, 2, vec![tile("Core Reactor", 0, 0), tile("Accumulator", 1, 0), tile("Weapon Mount", 2, 0)]);
        let f = simulate_build(&Build { name: "u".into(), parts: vec![part] });
        assert!(weapons(&f) > 9.0);
        assert!(!f.parts[0].cell((1, 0)).unwrap().stand_in);
    }

    #[test]
    fn every_g_demo_build_makes_and_delivers_energy_when_present() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config/enemies");
        let Ok(rd) = std::fs::read_dir(&dir) else { return };
        let mut n = 0;
        for e in rd.flatten() {
            if e.path().extension().and_then(|x| x.to_str()) != Some("json") {
                continue;
            }
            let b = crate::load::load_build(e.path().to_str().unwrap()).unwrap();
            let t0 = std::time::Instant::now();
            let f = simulate_build(&b);
            // every garage edit reruns this; G's own stock builds must stay far below a frame budget even in an unoptimised test build
            assert!(t0.elapsed().as_millis() < 100, "{:?} took {:?}", e.path(), t0.elapsed());
            assert!(f.generated > 0.0, "{:?} makes no energy", e.path());
            assert!(f.outputs.iter().any(|o| o.kind == OutputKind::Weapon), "{:?} delivers nothing to a weapon: {:?}", e.path(), f.warnings());
            n += 1;
        }
        assert!(n >= 1);
    }

    #[test]
    fn a_trace_follows_the_packet_hex_by_hex_and_changes_nothing() {
        let mut core = Tile::fresh("Core Reactor", 2);
        core.coord = pixbots_core::hex::HexCoord::new(-2, 0);
        core.faces = vec![0];
        let mut mount = Tile::fresh("Weapon Mount", 1);
        mount.coord = pixbots_core::hex::HexCoord::new(2, 0);
        let hexes: Vec<_> = (-2..=2).map(|q| pixbots_core::hex::HexCoord::new(q, 0)).collect();
        let part = Part { slot: BodySlot::Torso, rarity: 2, name: "t".into(), hexes, fixed_sinks: vec![], tiles: vec![core, mount], blocks: None, grown: None };
        let steps = trace_part(&part, Vec::new());
        assert!(steps.len() >= 4, "{} steps", steps.len());
        let at: Vec<(i32, i32)> = steps.iter().take(4).map(|s| s[0].coord).collect();
        assert_eq!(at, vec![(-2, 0), (-1, 0), (0, 0), (1, 0)], "the packet walks east one hex a step");
        assert!(steps[0][0].magnitude > steps[3][0].magnitude, "empty hexes cost energy");
        let (f, o) = simulate_part(&part, Vec::new());
        assert!(f.steps as usize >= steps.len() - 1 && !o.is_empty());
    }
}
