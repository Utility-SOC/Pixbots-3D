//! Packet to shot: what each weapon mount fires, from the energy that reaches it. This replaces the four hand-made weapons for a bot whose mounts
//! are fed by the energy flow (`flow.rs`); the sim only fires the `MountSpec`s made here.
//!
//! Ported from G (`HexTile._fire_combined_projectile`, `Mech._shoot_impl`) and scaled to this game:
//! - **Damage** = the packet's energy x the tile's power multiplier (rarity and level; `flow::power_multiplier`) x `shot_tuning().damage_per_energy`, capped.
//! - **Projectile** by the packet's dominant element: fire and explosion throw an explosive shell (a nuclear warhead past `shot_tuning().nuke_damage`), vortex an
//!   orb that drags and chews, everything else a kinetic bolt carrying its element's colour. Elemental status effects (burn, chill, shock, poison,
//!   leech) are not ported: ice, lightning, poison, pierce and vampiric bolts deal their damage like kinetic ones.
//! - **Aim** is turned by the face the packet entered the mount by (G: 15 or 35 degrees to either side, or right round for a head-on entry).
//! - **Rate**: heavier mounts fire more slowly (`mount_interval`), so damage per second grows with the square root of damage per shot.
//!
//! Not ported yet: G's critical hits (random), the Mythic patterns (shotgun, radial burst, beam, mortar), chopper splits, saturation consolidation,
//! accumulator banking, the jamming and ambush multipliers.

use crate::flow::{self, BuildFlow, Output, OutputKind};
use crate::mesh::weapon_muzzles;
use crate::model::{BodySlot, Build};
use crate::Chassis;
use pixbots_dmath::Det as _;
use pixbots_sim::{MountSpec, WeaponKind, SYNERGIES};

/// Damage per unit of energy: a common 21-energy torso mount makes a 64-damage full shot, and a weak shot of 22, the old enemy shot.
pub const DAMAGE_PER_ENERGY: f64 = 3.0;
/// Raised from 1500: shields and powered armour will soak shots, so long amplifier routes must keep paying. Past `shot_tuning().max_interval` damage per second grows linearly.
pub const MAX_SHOT_DAMAGE: f64 = 50_000.0;

/// No shot is capped (the user, 2026-12-12: enemy armour and hit points are not, so weapons are not either). Up to `max_shot_damage` a shot
/// does its raw damage; past it, it keeps growing with the square root: `knee * sqrt(raw / knee)`, so a hundred times the energy hits ten
/// times as hard (a logarithm flattened a whole arm of reactors and amplifiers to 560,000; the user, the same day: that should be absurd).
pub fn past_knee(raw: f64) -> f64 {
    let knee = shot_tuning().max_shot_damage;
    if raw <= knee {
        raw
    } else {
        // (just past the knee the logarithm is the larger of the two: take it, so no build lost damage to the change)
        let over = raw / knee;
        knee * over.sqrt().max(1.0 + over.dln())
    }
}
/// Soft damage compression (P2.2 option B, decided 2026-11-25 with P2.3): `dmg' = s * k * ln(1 + dmg / k)`, where `s` makes a starter's 320-damage shot come out
/// unchanged. Off (0) unless the game is started with `--soft-damage` until the user has seen the KPI report; with `k` = 800 a Mythic loop's 50,000 becomes about
/// 3,900, twelve times the starter's, instead of 156 times.
pub static SOFT_DAMAGE_K: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// The shot the compression is anchored on: the starter's strong arm.
pub const SOFT_ANCHOR: f64 = 320.0;

/// Heat (P3.6, the proposal in `docs/HEAT.md`): the budget of a part in heat per second, `40 + 12 x active hexes x (1 + rarity / 2)`.
pub fn heat_budget(part: &crate::model::Part) -> f32 {
    40.0 + 12.0 * part.tiles.len() as f32 * (1.0 + part.rarity.min(4) as f32 / 2.0)
}

/// The heat constant: a starter's strong arm (about 1,000 damage per second against a budget of 88) runs at about 40% of it.
pub const HEAT_K: f32 = 26.0;

/// A raw damage through the compression (a no-op while `SOFT_DAMAGE_K` is 0).
pub fn soft(raw: f64) -> f64 {
    soft_with(SOFT_DAMAGE_K.load(std::sync::atomic::Ordering::Relaxed) as f64, raw)
}

/// The compression for a given `k` (pure: what the tests use).
pub fn soft_with(k: f64, raw: f64) -> f64 {
    if k <= 0.0 || raw <= 0.0 {
        return raw;
    }
    let s = shot_tuning().soft_anchor / (k * (1.0 + shot_tuning().soft_anchor / k).dln());
    s * k * (1.0 + raw / k).dln()
}

/// A fire or explosion shot at least this big goes out as the nuclear warhead.
pub const NUKE_DAMAGE: f64 = 900.0;
/// Seconds between shots of a mount whose full shot is `shot_tuning().reference_damage`, and how the interval grows with damage.
pub const BASE_INTERVAL: f64 = 0.14;
pub const REFERENCE_DAMAGE: f64 = 64.0;
pub const MAX_INTERVAL: f64 = 1.2;

/// The shot-making numbers as one table (P4.11, `config/tables/shots.json`). The `pub const`s are the defaults; `shot_tuning()` is what the code reads.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ShotTuning {
    pub damage_per_energy: f64,
    pub max_shot_damage: f64,
    pub nuke_damage: f64,
    pub base_interval: f64,
    pub reference_damage: f64,
    pub max_interval: f64,
    pub banked_bonus: f64,
    pub soft_anchor: f64,
    pub heat_k: f32,
}

impl Default for ShotTuning {
    fn default() -> Self {
        ShotTuning {
            damage_per_energy: DAMAGE_PER_ENERGY,
            max_shot_damage: MAX_SHOT_DAMAGE,
            nuke_damage: NUKE_DAMAGE,
            base_interval: BASE_INTERVAL,
            reference_damage: REFERENCE_DAMAGE,
            max_interval: MAX_INTERVAL,
            banked_bonus: BANKED_BONUS,
            soft_anchor: SOFT_ANCHOR,
            heat_k: HEAT_K,
        }
    }
}

static SHOT_TUNING: std::sync::OnceLock<ShotTuning> = std::sync::OnceLock::new();

/// Use this table instead of the built-in numbers (before the first shot is worked out; the first call wins).
pub fn set_shot_tuning(t: ShotTuning) -> bool {
    SHOT_TUNING.set(t).is_ok()
}

pub fn shot_tuning() -> &'static ShotTuning {
    SHOT_TUNING.get_or_init(ShotTuning::default)
}

/// One mount's shot as the garage shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct ShotPreview {
    pub slot: BodySlot,
    pub coord: (i32, i32),
    pub tile: String,
    /// Energy that reaches the mount in a volley.
    pub energy: f64,
    pub damage: f32,
    pub kind: WeaponKind,
    pub elem: u8,
    /// Shots per second at full strength.
    pub rate: f32,
    /// The packet's composition (each synergy's share of its energy, 0..=255), for drawing the shot.
    pub mix: [u8; SYNERGIES],
    /// The mount's firing pattern and aim offset (60 degree steps).
    pub pattern: u8,
    pub aim: u8,
    /// The barrel's total yaw from straight ahead in radians: the way the packet entered the mount plus the aim offset. This is what the sim turns the shot by.
    pub angle: f32,
    /// The charge multiplier in force (1 = fires every volley): damage and seconds between shots are already multiplied by it.
    pub charge: u16,
    /// Its fire groups, a bit each.
    pub groups: u8,
    /// A Missile Rack, its rarity (the better, the fewer close misses) and its warhead mode (0 seeking, 1 area: it flies straight
    /// and its blast is wider). `seek` is what the sim is told.
    pub rack: bool,
    pub rarity: u8,
    pub mode: u8,
    pub seek: bool,
    /// A three-hex weapon: `pixbots_sim::weapons::SPECIAL_LANCE` or `SPECIAL_ORBIT` (0 for a mount or rack).
    pub special: u8,
    /// Faces fed out of `ARM_FACES` (three-hex weapons only).
    pub fed: usize,
    /// How many smaller shots one shot is split into by a Mythic Chopper beside the mount (1: none).
    pub split: u8,
    /// Elements whose status the shot also leaves (a Mythic Resonator's Sync), a bit each.
    pub procs: u16,
}

/// A Mythic Chopper's split modes (G's quanta, trimmed: 2, 4, 8 or 16 shots, the same total damage).
pub const SPLITS: [u8; 4] = [2, 4, 8, 16];

/// The split a mount gets from the Mythic Choppers beside it (the biggest one counts).
pub fn chopper_split(part: &crate::model::Part, mount: &crate::model::Tile) -> u8 {
    (0..6)
        .map(|d| mount.coord.neighbor(d))
        .filter_map(|h| part.tiles.iter().find(|t| t.coord == h && t.tile_type == "Chopper" && t.rarity >= 4))
        .map(|t| SPLITS[t.mode as usize % 4])
        .max()
        .unwrap_or(1)
}

/// A Lance Mount or Orbiting Array arms once energy comes in on at least this many of its faces (2026-11-27, the user: "at least three
/// facets overall"; G asked for six). Its damage is the packet's shot times `LANCE_DAMAGE` or `ORB_DAMAGE` (per orb strike), on a cooldown.
pub const ARM_FACES: usize = 3;
pub const LANCE_DAMAGE: f64 = 6.0;
pub const LANCE_COOLDOWN: f64 = 10.0;
pub const ORB_DAMAGE: f64 = 0.8;
/// The dome grows faster than the same energy would fire as shots: an orb every this share of a mount's interval.
pub const ORB_PACE: f64 = 0.5;

/// How much faster a mount fires for the Choppers beside it (G's `get_charge_discount`: 0.15 each, times its power).
pub fn chopper_discount(part: &crate::model::Part, mount: &crate::model::Tile) -> f64 {
    (0..6)
        .map(|d| mount.coord.neighbor(d))
        .filter_map(|h| part.tiles.iter().find(|t| t.coord == h && t.tile_type == "Chopper"))
        .map(|t| 0.15 * flow::power_multiplier(t.rarity, t.level))
        .sum::<f64>()
        .min(0.6)
}

/// A three-hex weapon's state for the inspector: (faces fed, armed).
pub fn arming(build: &Build, flow: &BuildFlow, slot: BodySlot, coord: (i32, i32)) -> Option<(usize, bool)> {
    let tile = build.part(slot)?.tiles.iter().find(|t| (t.coord.q, t.coord.r) == coord)?;
    if !crate::model::is_multi_hex(&tile.tile_type) {
        return None;
    }
    let fed = flow.outputs.iter().find(|o| o.kind == OutputKind::Weapon && o.part == slot && o.coord == coord).map_or(0, |o| o.fed.len());
    Some((fed, fed >= ARM_FACES))
}

impl ShotPreview {
    /// The barrel's yaw from straight ahead in whole degrees, -180 to 180 (positive turns the way the sim's yaw turns).
    pub fn angle_degrees(&self) -> i32 {
        let d = self.angle.to_degrees().round() as i32;
        (d + 180).rem_euclid(360) - 180
    }
}

/// What a mount may be set to charge to: it banks that many volleys of energy and fires them as one blast.
pub const CHARGE_LADDER: [u16; 6] = [1, 2, 4, 8, 16, 64];
/// A banked blast hits a little harder than the same energy fired a volley at a time (G: x1.15).
pub const BANKED_BONUS: f64 = 1.15;

/// The most a Missile Rack can pack into one volley by itself.
pub const RACK_CHARGE_CAP: u16 = 16;

/// The highest charge an Accumulator of this rarity lets the mounts beside it reach: Common 2, Uncommon 4, Rare 8, Legendary 16, Mythic 64.
pub fn accumulator_cap(rarity: u8) -> u16 {
    [2, 4, 8, 16, 64][rarity.min(4) as usize]
}

/// The highest charge this mount can reach: its best neighbouring Accumulator decides (a Mythic mount keeps an accumulator of its own).
pub fn charge_cap(part: &crate::model::Part, mount: &crate::model::Tile) -> u16 {
    // a Missile Rack overcharges by itself, up to 16x, with no Accumulator (2026-11-25)
    let own = if mount.tile_type == "Missile Rack" {
        RACK_CHARGE_CAP
    } else if mount.rarity >= 4 {
        64
    } else {
        1
    };
    let beside = (0..6)
        .map(|d| mount.coord.neighbor(d))
        .filter_map(|c| part.tiles.iter().find(|t| t.coord == c && t.tile_type == "Accumulator"))
        .map(|t| accumulator_cap(t.rarity))
        .max()
        .unwrap_or(1);
    own.max(beside)
}

pub fn charge_options(part: &crate::model::Part, mount: &crate::model::Tile) -> Vec<u16> {
    let cap = charge_cap(part, mount);
    CHARGE_LADDER.iter().copied().filter(|c| *c <= cap).collect()
}

/// The charge a mount really fires with: what it is set to, held down to what its Accumulators allow now.
pub fn effective_charge(part: &crate::model::Part, mount: &crate::model::Tile) -> u16 {
    charge_options(part, mount).into_iter().filter(|c| *c <= mount.charge.max(1)).max().unwrap_or(1)
}

/// The nuclear synergy (element 10, added to G's core for this game): a packet at least this share nuclear throws the nuclear warhead whatever its damage.
/// Its blast is three shells (see `pixbots_sim::NUKE_INNER` and friends): a bit more splash than an explosion, half of the damage going twice as far,
/// through cover and through bots.
pub const NUCLEAR: usize = 10;
pub const NUCLEAR_SHARE: f64 = 0.3;

pub fn is_nuclear(syn: &[f64]) -> bool {
    let total: f64 = syn.iter().sum();
    total > 0.0 && syn.get(NUCLEAR).copied().unwrap_or(0.0) >= total * NUCLEAR_SHARE
}

/// Each synergy's share of a packet's energy as 0..=255 (all zero for an empty packet).
pub fn mix_of(syn: &[f64]) -> [u8; SYNERGIES] {
    let total: f64 = syn.iter().take(SYNERGIES).sum();
    let mut out = [0u8; SYNERGIES];
    if total > 0.0 {
        for (k, v) in syn.iter().take(SYNERGIES).enumerate() {
            out[k] = ((v / total) * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
    out
}

/// Which projectile an element throws at this damage.
pub fn kind_for(elem: u8, damage: f64) -> WeaponKind {
    match elem {
        1 | 6 => {
            if damage >= shot_tuning().nuke_damage {
                WeaponKind::Nuclear
            } else {
                WeaponKind::Explosive
            }
        }
        4 => WeaponKind::Vortex,
        10 => WeaponKind::Nuclear,
        _ => WeaponKind::Kinetic,
    }
}

pub fn mount_interval(damage: f64) -> f64 {
    (shot_tuning().base_interval * (damage / shot_tuning().reference_damage).sqrt().max(1.0)).min(shot_tuning().max_interval)
}

/// G's yaw offset for the face a packet entered a mount by, in radians. `forward` is the mount's own forward face (arms point east or west,
/// the head north-east, everything else south-west in G's hex numbering).
pub fn entry_angle(slot: BodySlot, entry_dir: i64) -> f32 {
    let forward = match slot {
        BodySlot::LeftArm => 3,
        BodySlot::RightArm => 0,
        BodySlot::Head => 1,
        _ => 4,
    };
    let diff = (entry_dir - forward).rem_euclid(6);
    let deg: f32 = match diff {
        1 => 15.0,
        5 => -15.0,
        2 => 35.0,
        4 => -35.0,
        3 => 180.0,
        _ => 0.0,
    };
    deg.to_radians()
}

/// Degrees per step of a mount's heading.
pub const HEADING_STEP: f32 = 15.0;

/// The barrel's yaw in radians (clockwise positive): an absolute heading if the mount has one, else the entry face's skew plus 60 degree aim steps.
pub fn tile_angle(tile: &crate::model::Tile, entry: f32) -> f32 {
    match tile.heading {
        Some(h) => (h as f32 * HEADING_STEP).to_radians(),
        None => entry + tile.aim as f32 * std::f32::consts::FRAC_PI_3,
    }
}

/// Farsight's own Weapon Mount hits this many times as hard as an ordinary one, at the same rate and with the same projectile (the owner, 2026-12-31:
/// "Farsight's weapon mount should do 2.5x damage").
pub const FARSIGHT_OWN: f64 = 2.5;

fn preview_for(build: &Build, o: &Output) -> Option<(ShotPreview, f32)> {
    if o.kind != OutputKind::Weapon || o.magnitude <= 0.0 {
        return None;
    }
    let part = build.part(o.part)?;
    let tile = part.tiles.iter().find(|t| (t.coord.q, t.coord.r) == o.coord)?;
    let special = match tile.tile_type.as_str() {
        "Weapon Mount" | "Missile Rack" => 0,
        "Lance Mount" => pixbots_sim::weapons::SPECIAL_LANCE,
        "Orbiting Array" => pixbots_sim::weapons::SPECIAL_ORBIT,
        _ => return None,
    };
    if special != 0 && o.fed.len() < ARM_FACES {
        return None; // not armed: too few faces fed
    }
    let elem = o.dominant().unwrap_or(flow::SYN_KINETIC);
    let unbent = o.magnitude * flow::power_multiplier(tile.rarity, tile.level) * shot_tuning().damage_per_energy;
    let raw_single = past_knee(unbent);
    let single = soft(raw_single);
    // a charged mount banks `charge` volleys and fires them as one bigger blast, that much less often
    let charge = effective_charge(part, tile);
    let rack = tile.tile_type == "Missile Rack";
    // a rack packs exactly N times the damage into a volley N times as slow; a mount's banked blast gets a little extra
    let bonus = if rack { 1.0 } else { shot_tuning().banked_bonus };
    let (damage, interval) = match special {
        pixbots_sim::weapons::SPECIAL_LANCE => (soft(past_knee(unbent * LANCE_DAMAGE)), LANCE_COOLDOWN),
        pixbots_sim::weapons::SPECIAL_ORBIT => (soft(past_knee(unbent * ORB_DAMAGE)), mount_interval(single) * ORB_PACE),
        _ if charge > 1 => (soft(past_knee(unbent * charge as f64 * bonus)), mount_interval(single) * charge as f64),
        _ => (single, mount_interval(single)),
    };
    // a Chopper beside a mount (G's Reverse Accumulator) shaves its charge time: 15% a Chopper, by its power, never past 60%
    let interval = if special == 0 { interval * (1.0 - chopper_discount(part, tile)).max(0.4) } else { interval };
    let mut kind = if is_nuclear(&o.syn) { WeaponKind::Nuclear } else { kind_for(elem, damage) };
    // an AREA rack throws a shell that goes off in a blast whatever it is made of; a SEEKING one keeps its own kind. It steers; an AREA one flies straight and goes off wider (the owner, 2026-12-31)
    if rack && tile.mode == 1 && kind == WeaponKind::Kinetic {
        kind = WeaponKind::Explosive;
    }
    let angle = tile_angle(tile, entry_angle(o.part, o.entry_dir));
    let damage = if tile.makers { damage * FARSIGHT_OWN } else { damage }; // (last, so that it counts once and changes nothing else)
    Some((
        ShotPreview {
            slot: o.part,
            coord: o.coord,
            tile: tile.tile_type.clone(),
            energy: o.magnitude,
            damage: damage as f32,
            kind,
            elem,
            rate: (1.0 / interval) as f32,
            mix: mix_of(&o.syn),
            pattern: tile.pattern,
            aim: tile.aim,
            angle,
            charge,
            groups: tile.groups.max(1),
            rack,
            rarity: tile.rarity,
            mode: tile.mode,
            seek: rack && tile.mode == 0,
            special,
            fed: o.fed.len(),
            split: if special == 0 { chopper_split(part, tile) } else { 1 },
            procs: o.procs,
        },
        angle,
    ))
}

impl ShotPreview {
    /// What one shot really hits for in a player's hands: `tune().player_shot` of its packet (`damage` is the whole packet).
    pub fn hits_for(&self) -> f32 {
        self.damage * pixbots_sim::tune().player_shot
    }
}

/// What every mount that gets energy would fire, for the garage panel and the inspector.
pub fn previews(build: &Build, flow: &BuildFlow) -> Vec<ShotPreview> {
    let kept = 1.0 - flow.loop_loss() as f32;
    flow.outputs.iter().filter_map(|o| preview_for(build, o).map(|p| ShotPreview { damage: p.0.damage * kept, ..p.0 })).collect()
}

/// The packet-driven weapons of a bot: one `MountSpec` per weapon mount that receives energy, with its barrel tip. A mount with no energy, and a
/// Lance Mount (whose rules are not ported), does not fire.
pub fn mount_specs(build: &Build, chassis: &Chassis, flow: &BuildFlow) -> Vec<MountSpec> {
    mount_specs_at(build, chassis, flow).into_iter().map(|(m, _, _)| m).collect()
}

/// `mount_specs`, each with the body part its mount sits on (so heat can be kept per part).
pub fn mount_specs_with_slots(build: &Build, chassis: &Chassis, flow: &BuildFlow) -> Vec<(MountSpec, BodySlot)> {
    mount_specs_at(build, chassis, flow).into_iter().map(|(m, s, _)| (m, s)).collect()
}

/// `mount_specs`, each with the body part and the hex its mount sits on.
pub fn mount_specs_at(build: &Build, chassis: &Chassis, flow: &BuildFlow) -> Vec<(MountSpec, BodySlot, (i32, i32))> {
    let mut out = Vec::new();
    let kept = 1.0 - flow.loop_loss() as f32;
    for mm in weapon_muzzles(build, chassis) {
        let Some(o) = flow.outputs.iter().find(|o| o.kind == OutputKind::Weapon && o.part == mm.slot && o.coord == mm.coord) else { continue };
        let Some((p, angle)) = preview_for(build, o) else { continue };
        out.push((
            MountSpec {
                muzzle: mm.muzzle,
                damage: p.damage * kept,
                kind: p.kind,
                elem: p.elem,
                angle,
                interval: (1.0 / p.rate as f64) as f32,
                mix: p.mix,
                pattern: pixbots_sim::FirePattern::from_index(p.pattern as usize),
                groups: p.groups,
                seek: p.seek,
                straight: p.rack && !p.seek,
                area: if p.rack && !p.seek { pixbots_sim::tune().area_bonus[p.rarity.min(4) as usize] } else { 0.0 },
                miss: if p.seek { pixbots_sim::weapons::SEEK_MISS[p.rarity.min(4) as usize] } else { 0.0 },
                special: p.special,
                split: p.split,
                procs: p.procs,
                loop_loss: 1.0 - kept,
            },
            mm.slot,
            mm.coord,
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::Editor;
    use crate::model::{Part, Tile};
    use crate::HexCoord;

    fn torso(tiles: Vec<Tile>, n: i32) -> Build {
        Build {
            name: "t".into(),
            parts: vec![Part {
                slot: BodySlot::Torso,
                rarity: 0,
                name: "torso".into(),
                hexes: (0..=n).map(|q| HexCoord::new(q, 0)).collect(),
                fixed_sinks: vec![],
                tiles,
                blocks: None,
                grown: None,
            }],
        }
    }

    fn at(kind: &str, rarity: u8, q: i32) -> Tile {
        let mut t = Tile::fresh(kind, rarity);
        t.coord = HexCoord::new(q, 0);
        t
    }

    /// The game's own starting build (config/builds/starter.json): a Rare reactor feeds both arms through one amplifier in the torso and three in each arm,
    /// ending straight in a weapon mount (no reflector: a packet that enters a mount head-on fires straight at the reticle, a side entry veers 15 or 35
    /// degrees). Two matched mounts, nothing recirculating, nothing lost.
    #[test]
    fn nuclear_is_its_own_synergy_and_a_packet_with_enough_of_it_throws_the_warhead() {
        let mut syn = [0.0f64; SYNERGIES];
        assert!(!is_nuclear(&syn));
        syn[1] = 50.0;
        syn[6] = 50.0;
        assert!(!is_nuclear(&syn), "fire plus explosion is just both of them");
        syn[NUCLEAR] = 100.0;
        assert!(is_nuclear(&syn), "half the packet is nuclear");
        let mix = mix_of(&syn);
        assert_eq!(mix[NUCLEAR], 128);
        syn[NUCLEAR] = 5.0;
        syn[7] = 90.0;
        assert!(!is_nuclear(&syn), "a trace of nuclear in a kinetic packet is not a warhead");
        assert_eq!(kind_for(10, 1.0), WeaponKind::Nuclear);
    }

    #[test]
    fn farsights_own_mount_hits_two_and_a_half_times_as_hard_and_is_otherwise_the_same() {
        for (reactor, amp, mount, charge) in [(0, 0, 0, 1), (1, 2, 3, 1), (4, 4, 4, 1), (2, 1, 3, 2)] {
            let mut b = torso(vec![at("Core Reactor", reactor, 0), at("Amplifier", amp, 1), at("Weapon Mount", mount, 2), at("Accumulator", 3, 3)], 4);
            b.parts[0].tiles[2].charge = charge;
            let mut own = b.clone();
            own.parts[0].tiles[2].makers = true;
            let (p, o) = (specs(&b)[0], specs(&own)[0]);
            assert!((o.damage / p.damage - 2.5).abs() < 1e-4, "{} against {}", o.damage, p.damage);
            assert_eq!(pixbots_sim::MountSpec { damage: p.damage, ..o }, p, "the rate, the projectile and all the rest");
        }
    }

    #[test]
    fn a_chopper_beside_a_mount_makes_it_fire_faster() {
        let mut core = at("Core Reactor", 3, 0);
        core.faces = vec![0];
        let plain = torso(vec![core.clone(), at("Weapon Mount", 1, 1)], 3);
        let chopped = torso(vec![core, at("Weapon Mount", 1, 1), at("Chopper", 2, 2)], 3);
        let rate = |b: &Build| previews(b, &flow::simulate_build(b)).first().map_or(0.0, |p| p.rate);
        assert!(rate(&chopped) > rate(&plain) * 1.1, "{} vs {}", rate(&chopped), rate(&plain));
    }

    #[test]
    fn the_starter_build_has_two_straight_mounts_and_a_tame_loop() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json");
        let b = crate::load_build(path).expect("the starter build loads");
        let f = flow::simulate_build(&b);
        // the torso loop is deliberate (the user, 2026-12-13); it must not run away or overload
        assert!(f.warnings().is_empty(), "no overloads: {:?}", f.warnings());
        let m = mount_specs(&b, &Chassis::standard(), &f);
        assert_eq!(m.len(), 2, "both arms fire");
        assert!(m.iter().all(|s| s.angle == 0.0), "straight shots: {:?}", m.iter().map(|s| s.angle).collect::<Vec<_>>());
        assert!(m.iter().all(|s| s.damage > 50.0 && s.damage < 900.0), "a sane damage per shot: {:?}", m.iter().map(|s| s.damage).collect::<Vec<_>>());
        let dps: f32 = m.iter().map(|s| pixbots_sim::tune().weak_shot * s.damage / s.interval).sum();
        assert!(dps > 600.0 && dps < 2400.0, "held-fire damage per second is in range: {dps}");
    }

    /// `--build mythic`: every tile Mythic (rarity 4), a mythic weapon mount in the left arm, a missile rack in the right, a backpack Microcore feeding three more
    /// missile racks. Every shot is at the damage cap, nothing loops, and the backpack racks throw the nuclear warhead (fire above the nuke threshold).
    #[test]
    fn the_mythic_test_build_fires_five_huge_shots_and_three_nuclear_missiles() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/mythic.json");
        let b = crate::load_build(path).expect("the mythic build loads");
        let f = flow::simulate_build(&b);
        assert!(f.warnings().is_empty(), "{:?}", f.warnings());
        let m = mount_specs(&b, &Chassis::standard(), &f);
        assert_eq!(m.len(), 5, "a mount, a rack in the arm, three racks on the back");
        assert!(m.iter().all(|s| s.damage > 1500.0), "all well past the old 1500 cap: {:?}", m.iter().map(|s| s.damage).collect::<Vec<_>>());
        // three backpack racks went nuclear; since the Mythic infuser's settings (2026-11-29) its default, setting 5, also turns 60% of
        // the other elements into its own, which carries the arm's rack over the threshold too
        assert_eq!(m.iter().filter(|s| s.kind == WeaponKind::Nuclear).count(), 4);
        assert!(b.parts.iter().flat_map(|p| p.tiles.iter()).filter(|t| !is_link_tile(t)).all(|t| t.rarity == 4), "every tile is Mythic");
        let pack = b.part(BodySlot::Backpack).unwrap();
        assert!(pack.hexes.len() >= 25, "the Mythic build's backpack is as big as a generated Mythic one: {}", pack.hexes.len());
        assert!(pack.tiles.iter().all(|t| pack.hexes.contains(&t.coord)), "its tiles are all still on its field");
    }

    fn is_link_tile(t: &crate::model::Tile) -> bool {
        flow::is_link(&t.tile_type)
    }

    fn specs(b: &Build) -> Vec<MountSpec> {
        mount_specs(b, &Chassis::standard(), &flow::simulate_build(b))
    }

    #[test]
    fn a_fed_mount_fires_its_energy_times_power_and_an_unfed_one_does_not() {
        let b = torso(vec![at("Core Reactor", 0, 0), at("Weapon Mount", 0, 1)], 3);
        let s = specs(&b);
        assert_eq!(s.len(), 1);
        assert!((s[0].damage - 10.0 * 3.0).abs() < 0.01, "10 energy x 3: {}", s[0].damage);
        assert_eq!((s[0].kind, s[0].elem), (WeaponKind::Kinetic, 7));
        let unfed = torso(vec![at("Weapon Mount", 0, 3)], 5);
        assert!(specs(&unfed).is_empty(), "no reactor, no energy, no shot");
    }

    #[test]
    fn rarity_and_amplifiers_make_the_shot_bigger_and_the_mount_slower() {
        let plain = specs(&torso(vec![at("Core Reactor", 0, 0), at("Weapon Mount", 0, 1)], 3))[0];
        let amped = specs(&torso(vec![at("Core Reactor", 0, 0), at("Amplifier", 2, 1), at("Weapon Mount", 0, 2)], 3))[0];
        let rare_mount = specs(&torso(vec![at("Core Reactor", 0, 0), at("Weapon Mount", 2, 1)], 3))[0];
        assert!(amped.damage > plain.damage * 1.3, "{} vs {}", amped.damage, plain.damage);
        assert!((rare_mount.damage / plain.damage - 1.5).abs() < 0.01, "a rare mount carries G's x1.5 power multiplier");
        let huge = specs(&torso(vec![at("Core Reactor", 4, 0), at("Weapon Mount", 4, 1)], 3))[0];
        assert!(huge.damage > 20.0 * plain.damage, "a Mythic reactor and mount: {}", huge.damage);
        assert!(
            plain.interval <= amped.interval && amped.interval < huge.interval,
            "heavier mounts fire more slowly (light ones share the floor): {} {} {}",
            plain.interval,
            amped.interval,
            huge.interval
        );
        // damage per second still rises, but more slowly than damage per shot
        let (dps_plain, dps_huge) = (plain.damage / plain.interval, huge.damage / huge.interval);
        assert!(dps_huge > dps_plain && dps_huge / dps_plain < huge.damage / plain.damage);
        assert!(huge.damage <= shot_tuning().max_shot_damage as f32 && huge.interval <= shot_tuning().max_interval as f32);
    }

    #[test]
    fn the_dominant_element_picks_the_projectile() {
        let with = |syn: u8| {
            let mut c = at("Core Reactor", 0, 0);
            c.syn = Some(syn);
            specs(&torso(vec![c, at("Weapon Mount", 0, 1)], 3))[0]
        };
        assert_eq!(with(1).kind, WeaponKind::Explosive, "fire throws a shell");
        assert_eq!(with(6).kind, WeaponKind::Explosive);
        assert_eq!(with(4).kind, WeaponKind::Vortex);
        for e in [0u8, 2, 3, 5, 7, 8, 9] {
            assert_eq!(with(e).kind, WeaponKind::Kinetic, "element {e}");
            assert_eq!(with(e).elem, e, "and keeps its colour");
        }
        assert_eq!(kind_for(1, shot_tuning().nuke_damage), WeaponKind::Nuclear);
        assert_eq!(kind_for(6, shot_tuning().nuke_damage - 1.0), WeaponKind::Explosive);
        assert_eq!(kind_for(4, 5000.0), WeaponKind::Vortex, "a vortex stays a vortex however big");
    }

    #[test]
    fn every_mount_has_an_aim_offset_and_any_mount_can_change_its_pattern() {
        use crate::editor::{EditError, Editor};
        let mut e = Editor::new(torso(vec![at("Core Reactor", 0, 0), at("Weapon Mount", 0, 1)], 3));
        let h1 = HexCoord::new(1, 0);
        let straight = specs(&e.build)[0].angle;
        assert_eq!(e.cycle_aim(BodySlot::Torso, h1), Ok(1));
        let turned = specs(&e.build)[0].angle;
        assert!((turned - straight - std::f32::consts::FRAC_PI_3).abs() < 1e-5, "one step is 60 degrees: {straight} -> {turned}");
        for _ in 0..5 {
            e.cycle_aim(BodySlot::Torso, h1).unwrap();
        }
        assert_eq!(e.build.parts[0].tiles.iter().find(|t| t.coord == h1).unwrap().aim, 0, "six steps come round");
        assert_eq!(e.cycle_pattern(BodySlot::Torso, h1), Ok(1), "any mount may change its pattern now");
        assert_eq!(e.set_pattern(BodySlot::Torso, h1, 0), Ok(0));
        assert_eq!(e.cycle_aim(BodySlot::Torso, HexCoord::new(0, 0)), Err(EditError::NoPattern), "a reactor has no aim");
        // a Mythic mount steps through the five patterns, and the spec carries it
        let mut m = Editor::new(torso(vec![at("Core Reactor", 0, 0), at("Weapon Mount", 4, 1)], 3));
        let mut seen = Vec::new();
        for _ in 0..5 {
            seen.push(m.cycle_pattern(BodySlot::Torso, h1).unwrap());
        }
        assert_eq!(seen, vec![1, 2, 3, 4, 0]);
        m.cycle_pattern(BodySlot::Torso, h1).unwrap();
        m.cycle_pattern(BodySlot::Torso, h1).unwrap();
        m.cycle_aim(BodySlot::Torso, h1).unwrap();
        assert_eq!(specs(&m.build)[0].pattern, pixbots_sim::FirePattern::Radial);
        // both settings survive a save and load, on any rarity
        let back = crate::load::parse_build(&crate::save::to_json(&m.build)).unwrap();
        let t = back.parts[0].tiles.iter().find(|t| t.tile_type == "Weapon Mount").unwrap();
        assert_eq!((t.pattern, t.aim), (2, 1));
        let mut weak = m.build.clone();
        weak.parts[0].tiles.iter_mut().find(|t| t.tile_type == "Weapon Mount").unwrap().rarity = 3;
        let back = crate::load::parse_build(&crate::save::to_json(&weak)).unwrap();
        assert_eq!(back.parts[0].tiles.iter().find(|t| t.tile_type == "Weapon Mount").unwrap().pattern, 2, "a rarity 3 mount keeps its pattern too");
    }

    #[test]
    fn the_entry_face_bends_the_aim_like_g() {
        assert_eq!(entry_angle(BodySlot::Torso, 4), 0.0, "in line with the forward face");
        assert!((entry_angle(BodySlot::Torso, 5) - 15f32.to_radians()).abs() < 1e-6);
        assert!((entry_angle(BodySlot::Torso, 3) + 15f32.to_radians()).abs() < 1e-6);
        assert!((entry_angle(BodySlot::Torso, 0) - 35f32.to_radians()).abs() < 1e-6 || (entry_angle(BodySlot::Torso, 0) + 35f32.to_radians()).abs() < 1e-6);
        assert!((entry_angle(BodySlot::Torso, 1).abs() - std::f32::consts::PI).abs() < 1e-6, "head-on fires backwards");
        assert_eq!(entry_angle(BodySlot::RightArm, 0), 0.0, "an arm's forward face is east");
        assert_eq!(entry_angle(BodySlot::LeftArm, 3), 0.0, "or west");
    }

    #[test]
    fn editing_the_build_changes_the_shot_end_to_end() {
        let mut e = Editor::new(torso(vec![at("Core Reactor", 0, 0)], 5));
        let ch = Chassis::standard();
        assert!(mount_specs(&e.build, &ch, &e.flow()).is_empty(), "no mount, no weapon");
        e.place(BodySlot::Torso, HexCoord::new(2, 0), Tile::fresh("Weapon Mount", 0)).unwrap();
        let before = mount_specs(&e.build, &ch, &e.flow())[0].damage;
        e.place(BodySlot::Torso, HexCoord::new(1, 0), Tile::fresh("Amplifier", 1)).unwrap();
        let after = mount_specs(&e.build, &ch, &e.flow())[0].damage;
        assert!(after > before * 1.2, "an amplifier in the path raises the shot: {before} -> {after}");
        let mut inf = Tile::fresh("Elemental Infuser", 1);
        inf.syn = Some(1);
        e.remove(BodySlot::Torso, HexCoord::new(1, 0)).unwrap();
        e.place(BodySlot::Torso, HexCoord::new(1, 0), inf).unwrap();
        let mut core = e.build.part(BodySlot::Torso).unwrap().tiles[0].clone();
        assert_eq!(core.tile_type, "Core Reactor");
        core.syn = Some(0); // a raw reactor so the infuser has something to convert
        e.build.parts[0].tiles[0] = core;
        let fire = mount_specs(&e.build, &ch, &e.flow())[0];
        assert_eq!(fire.elem, 1, "raw energy through a fire infuser arrives as fire");
        assert_eq!(fire.kind, WeaponKind::Explosive, "and fire throws a shell");
        e.undo();
        assert_ne!(mount_specs(&e.build, &ch, &e.flow())[0].kind, WeaponKind::Vortex);
    }

    #[test]
    fn every_g_demo_build_makes_a_working_loadout_when_present() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config/enemies");
        let Ok(rd) = std::fs::read_dir(&dir) else { return };
        let mut n = 0;
        for e in rd.flatten() {
            if e.path().extension().and_then(|x| x.to_str()) != Some("json") {
                continue;
            }
            let b = crate::load::load_build(e.path().to_str().unwrap()).unwrap();
            let ch = Chassis::standard();
            let s = mount_specs(&b, &ch, &flow::simulate_build(&b));
            assert!(!s.is_empty(), "{:?} has no firing mount", e.path());
            let dps: f32 = s.iter().map(|m| weak_dps() * m.damage / m.interval).sum();
            // an enemy's weak-shot damage per second must stay in the neighbourhood of the classic enemy (three muzzles of 22 per 0.16 s is about 410)
            assert!(dps > 20.0 && dps < 4000.0, "{:?}: {dps} damage per second", e.path());
            // spicy: every tile one rarity higher gives at least as much
            let spicy = mount_specs(&b.with_rarity_bonus(1), &ch, &flow::simulate_build(&b.with_rarity_bonus(1)));
            let (a, c): (f32, f32) = (s.iter().map(|m| m.damage).sum(), spicy.iter().map(|m| m.damage).sum());
            assert!(c >= a, "{:?}: spicy {c} < plain {a}", e.path());
            println!("{:?}: {} mounts, weak dps {dps:.0}, spicy x{:.2}", e.path().file_stem().unwrap(), s.len(), c / a.max(1.0));
            n += 1;
        }
        assert!(n >= 1);
    }

    fn weak_dps() -> f32 {
        pixbots_sim::tune().weak_shot
    }
}

#[cfg(test)]
mod starter_tests {
    use super::*;

    #[test]
    fn the_default_build_has_a_giant_vampiric_left_arm_and_a_piercing_machine_gun_on_the_right() {
        let b = crate::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap();
        let p = previews(&b, &flow::simulate_build(&b));
        let get = |s: BodySlot| p.iter().find(|x| x.slot == s).unwrap().clone();
        let (l, r) = (get(BodySlot::LeftArm), get(BodySlot::RightArm));
        assert_eq!(l.elem, 9, "left arm is vampiric (it seeks)");
        assert_eq!(r.elem, 8, "right arm is pierce");
        assert!(l.damage > 150.0 && l.damage > 2.5 * r.damage, "left hits much harder: {} vs {}", l.damage, r.damage);
        assert!(r.rate > 5.0 && r.rate > 1.5 * l.rate, "right is the machine gun: {} vs {} per second", r.rate, l.rate);
        let share = |x: &ShotPreview, k: usize| x.mix[k] as f32 / 255.0;
        assert!(share(&l, 9) > 0.6 && share(&r, 8) > 0.6, "mostly their element");
    }
}

#[cfg(test)]
mod charge_tests {
    use super::*;
    use crate::editor::{EditError, Editor};
    use crate::model::{Part, Tile};
    use crate::HexCoord;

    fn at(kind: &str, rarity: u8, q: i32) -> Tile {
        let mut t = Tile::fresh(kind, rarity);
        t.coord = HexCoord::new(q, 0);
        t
    }

    /// reactor, an Accumulator of `acc` rarity, then a mount of `mount` rarity: in a line.
    fn rig(acc: Option<u8>, mount: u8) -> Build {
        let mut tiles = vec![at("Core Reactor", 0, 0)];
        if let Some(r) = acc {
            tiles.push(at("Accumulator", r, 1));
        }
        tiles.push(at("Weapon Mount", mount, 2));
        Build {
            name: "c".into(),
            parts: vec![Part {
                slot: BodySlot::Torso,
                rarity: 0,
                name: "torso".into(),
                hexes: (0..=3).map(|q| HexCoord::new(q, 0)).collect(),
                fixed_sinks: vec![],
                tiles,
                blocks: None,
                grown: None,
            }],
        }
    }

    fn the_mount(b: &Build) -> ShotPreview {
        previews(b, &flow::simulate_build(b)).into_iter().find(|p| p.tile == "Weapon Mount").unwrap()
    }

    fn rack_rig(mode: u8, charge: u16) -> Build {
        let mut rack = at("Missile Rack", 1, 2);
        rack.mode = mode;
        rack.charge = charge;
        Build {
            name: "r".into(),
            parts: vec![Part {
                slot: BodySlot::Torso,
                rarity: 0,
                name: "torso".into(),
                hexes: (0..=3).map(|q| HexCoord::new(q, 0)).collect(),
                fixed_sinks: vec![],
                tiles: vec![at("Core Reactor", 0, 0), rack],
                blocks: None,
                grown: None,
            }],
        }
    }

    fn the_rack(b: &Build) -> ShotPreview {
        previews(b, &flow::simulate_build(b)).into_iter().find(|p| p.tile == "Missile Rack").unwrap()
    }

    #[test]
    fn a_missile_rack_overcharges_by_itself_up_to_16x_and_a_plain_mount_still_needs_an_accumulator() {
        let b = rack_rig(0, 1);
        let p = &b.parts[0];
        let rack = p.tiles.iter().find(|t| t.tile_type == "Missile Rack").unwrap();
        assert_eq!(charge_options(p, rack), vec![1, 2, 4, 8, 16], "no Accumulator beside it, and no 64 either");
        let m = rig(None, 0);
        let pm = &m.parts[0];
        assert_eq!(charge_options(pm, pm.tiles.iter().find(|t| t.tile_type == "Weapon Mount").unwrap()), vec![1]);
        // asking for more than 16 holds at 16
        let wild = rack_rig(0, 64);
        assert_eq!(the_rack(&wild).charge, 16);
    }

    #[test]
    fn an_overcharged_rack_packs_exactly_n_times_the_damage_into_a_volley_n_times_as_slow() {
        let one = the_rack(&rack_rig(0, 1));
        for n in [2u16, 4, 8, 16] {
            let p = the_rack(&rack_rig(0, n));
            assert_eq!(p.charge, n);
            assert!((p.damage / one.damage - n as f32).abs() < 0.01, "x{n}: {} vs {}", p.damage, one.damage);
            assert!((one.rate / p.rate - n as f32).abs() < 0.01, "x{n} fires {n} times less often");
        }
    }

    #[test]
    fn a_rack_is_seeking_or_area_and_the_choice_reaches_the_sim_and_the_save() {
        use crate::editor::Editor;
        let chassis = Chassis::standard();
        let seeking = rack_rig(0, 1);
        let area = rack_rig(1, 1);
        let spec = |b: &Build| mount_specs(b, &chassis, &flow::simulate_build(b));
        let (s, a) = (spec(&seeking), spec(&area));
        assert_eq!((s.len(), a.len()), (1, 1), "the rack fires");
        assert!(s[0].seek && !s[0].straight && !a[0].seek && a[0].straight, "only a SEEKING rack steers");
        assert_eq!((s[0].area, a[0].area), (0.0, pixbots_sim::tune().area_bonus[1]), "an AREA rack goes off wider instead (the owner, 2026-12-31)");
        assert_eq!(s[0].miss, pixbots_sim::weapons::SEEK_MISS[1], "and its rarity says how many are close misses");
        assert_eq!(s[0].kind, WeaponKind::Kinetic, "seeking keeps the shot's own kind");
        assert_eq!(a[0].kind, WeaponKind::Explosive, "an area rack throws a shell that goes off in a blast");
        assert!((s[0].damage - a[0].damage).abs() < 1e-3, "the same damage budget either way");
        assert!(pixbots_sim::tune().area_bonus.windows(2).all(|w| w[1] > w[0]), "and wider the rarer it is");
        // a plain mount is never seeking
        let m = rig(None, 0);
        assert!(!mount_specs(&m, &chassis, &flow::simulate_build(&m))[0].seek);
        // set_mode and set_charge, and both survive a save
        let mut e = Editor::new(seeking);
        let h = HexCoord::new(2, 0);
        assert_eq!(e.set_mode(BodySlot::Torso, h, 1), Ok(1));
        assert_eq!(e.set_charge(BodySlot::Torso, h, 8), Ok(8));
        assert_eq!(e.set_charge(BodySlot::Torso, h, 5), Ok(4), "an unlisted value rounds down to a step it may take");
        e.set_charge(BodySlot::Torso, h, 8).unwrap();
        let back = crate::load::parse_build(&crate::save::to_json(&e.build)).unwrap();
        let t = back.parts[0].tiles.iter().find(|t| t.tile_type == "Missile Rack").unwrap();
        assert_eq!((t.mode, t.charge), (1, 8));
        assert!(e.set_mode(BodySlot::Torso, HexCoord::new(0, 0), 1).is_err(), "a reactor has no mode");
    }

    #[test]
    fn an_accumulators_rarity_sets_how_far_the_mount_beside_it_can_charge() {
        let cap = |acc: Option<u8>, mount: u8| {
            let b = rig(acc, mount);
            let p = &b.parts[0];
            charge_cap(p, p.tiles.iter().find(|t| t.tile_type == "Weapon Mount").unwrap())
        };
        assert_eq!([0, 1, 2, 3, 4].map(|r| cap(Some(r), 0)), [2, 4, 8, 16, 64]);
        assert_eq!(cap(None, 0), 1, "no accumulator, no charge");
        assert_eq!(cap(None, 4), 64, "a Mythic mount keeps an accumulator of its own");
        let b = rig(Some(4), 0);
        let p = &b.parts[0];
        assert_eq!(charge_options(p, p.tiles.last().unwrap()), vec![1, 2, 4, 8, 16, 64]);
    }

    #[test]
    fn a_charged_mount_fires_one_bigger_blast_less_often_for_a_little_more_in_all() {
        let mut e = Editor::new(rig(Some(4), 0));
        let h = HexCoord::new(2, 0);
        let plain = the_mount(&e.build);
        assert_eq!(plain.charge, 1);
        let mut seen = Vec::new();
        for _ in 0..6 {
            seen.push(e.cycle_charge(BodySlot::Torso, h).unwrap());
        }
        assert_eq!(seen, vec![2, 4, 8, 16, 64, 1], "the ladder, then round to off");
        for _ in 0..5 {
            e.cycle_charge(BodySlot::Torso, h).unwrap();
        }
        let big = the_mount(&e.build);
        assert_eq!(big.charge, 64);
        assert!(
            (big.damage as f64 - (plain.damage as f64 * 64.0 * shot_tuning().banked_bonus).min(shot_tuning().max_shot_damage)).abs() < 1.0,
            "{} vs {}",
            big.damage,
            plain.damage
        );
        assert!((big.rate * 64.0 - plain.rate).abs() < plain.rate * 0.01, "64 times as long between shots: {} vs {}", big.rate, plain.rate);
        // the same energy, 15% more of it landing
        assert!(big.damage * big.rate > plain.damage * plain.rate * 1.1 || big.damage as f64 >= shot_tuning().max_shot_damage - 1.0);
    }

    #[test]
    fn charge_needs_an_accumulator_and_falls_back_when_it_is_taken_away() {
        let mut e = Editor::new(rig(None, 0));
        assert_eq!(e.cycle_charge(BodySlot::Torso, HexCoord::new(2, 0)), Err(EditError::NoAccumulator));
        let mut e = Editor::new(rig(Some(2), 0));
        let h = HexCoord::new(2, 0);
        assert_eq!(e.cycle_charge(BodySlot::Torso, h), Ok(2));
        assert_eq!(e.cycle_charge(BodySlot::Torso, h), Ok(4));
        assert_eq!(e.cycle_charge(BodySlot::Torso, h), Ok(8), "Rare tops out at 8");
        assert_eq!(e.cycle_charge(BodySlot::Torso, h), Ok(1));
        e.cycle_charge(BodySlot::Torso, h).unwrap();
        e.cycle_charge(BodySlot::Torso, h).unwrap();
        e.remove(BodySlot::Torso, HexCoord::new(1, 0)).unwrap();
        assert_eq!(the_mount(&e.build).charge, 1, "without its accumulator the stored 4x does nothing");
        assert_eq!(e.cycle_charge(BodySlot::Torso, HexCoord::new(0, 0)), Err(EditError::NoPattern), "a reactor does not charge");
    }

    #[test]
    fn a_charge_setting_saves_and_loads() {
        let mut b = rig(Some(4), 0);
        b.parts[0].tiles.last_mut().unwrap().charge = 16;
        let path = std::env::temp_dir().join("pixbots_charge_roundtrip.json");
        crate::save::save_build(&b, &path).unwrap();
        let back = crate::load_build(path.to_str().unwrap()).unwrap();
        assert_eq!(back.parts[0].tiles.iter().find(|t| t.tile_type == "Weapon Mount").unwrap().charge, 16);
        assert_eq!(the_mount(&back).charge, 16);
    }

    #[test]
    fn a_mounts_fire_groups_can_be_several_save_load_and_reach_the_sim() {
        use crate::editor::Editor;
        let mut tiles = vec![at("Core Reactor", 0, 0)];
        let mut m1 = at("Weapon Mount", 2, 1);
        m1.coord = HexCoord::new(1, 0);
        let mut m2 = at("Weapon Mount", 2, 2);
        m2.coord = HexCoord::new(2, 0);
        tiles.push(m1);
        tiles.push(m2);
        let mut e = Editor::new(Build {
            name: "g".into(),
            parts: vec![Part {
                slot: BodySlot::Torso,
                rarity: 0,
                name: "torso".into(),
                hexes: (0..=3).map(|q| HexCoord::new(q, 0)).collect(),
                fixed_sinks: vec![],
                tiles,
                blocks: None,
                grown: None,
            }],
        });
        let (a, b) = (HexCoord::new(1, 0), HexCoord::new(2, 0));
        assert_eq!(e.build.parts[0].tiles[1].groups, 1, "group 1 alone to start");
        assert_eq!(e.cycle_group(BodySlot::Torso, a), Ok(1));
        assert_eq!(e.cycle_group(BodySlot::Torso, a), Ok(2));
        for _ in 0..4 {
            e.cycle_group(BodySlot::Torso, a).unwrap();
        }
        assert_eq!(e.build.parts[0].tiles[1].groups, 1 << 0, "six groups, then round");
        assert_eq!(e.cycle_group(BodySlot::Torso, HexCoord::new(0, 0)), Err(crate::editor::EditError::NoPattern), "a reactor has no fire group");
        // a mount can be in several groups, but never none
        assert_eq!(e.toggle_group(BodySlot::Torso, a, 2), Ok(true));
        assert_eq!(e.toggle_group(BodySlot::Torso, a, 0), Ok(false));
        assert_eq!(e.toggle_group(BodySlot::Torso, a, 2), Err(crate::editor::EditError::LastGroup));
        assert_eq!(e.toggle_group(BodySlot::Torso, a, 4), Ok(true));
        assert_eq!(e.build.parts[0].tiles[1].groups, 0b10100);
        assert_eq!(e.group_part_like(BodySlot::Torso, a), Ok(1), "the other mount joins the same groups");
        assert!(e.build.parts[0].tiles.iter().filter(|t| t.tile_type == "Weapon Mount").all(|t| t.groups == 0b10100));
        e.set_groups(BodySlot::Torso, b, 0b10).unwrap();
        let f = flow::simulate_build(&e.build);
        // (the first mount takes the whole packet, so only it has a shot)
        let groups: Vec<u8> = previews(&e.build, &f).iter().map(|p| p.groups).collect();
        assert_eq!(groups, vec![0b10100], "the preview carries the groups");
        let specs = mount_specs(&e.build, &Chassis::standard(), &f);
        assert_eq!(specs.iter().map(|m| m.groups).collect::<Vec<_>>(), vec![0b10100], "and so does the sim's mount");
        let path = std::env::temp_dir().join("pixbots_fire_group_roundtrip.json");
        crate::save::save_build(&e.build, &path).unwrap();
        let back = crate::load_build(path.to_str().unwrap()).unwrap();
        let mut got: Vec<u8> = back.parts[0].tiles.iter().filter(|t| t.tile_type == "Weapon Mount").map(|t| t.groups).collect();
        got.sort();
        assert_eq!(got, vec![0b10, 0b10100], "saved and loaded");
        assert!(e.undo(), "and it undoes");
    }

    #[test]
    fn soft_compression_keeps_the_starter_and_tames_the_top() {
        assert_eq!(soft_with(0.0, 1234.0), 1234.0, "off is a no-op");
        let (starter, weak, mythic) = (soft_with(800.0, shot_tuning().soft_anchor), soft_with(800.0, 99.0), soft_with(800.0, 50_000.0));
        assert!((starter - shot_tuning().soft_anchor).abs() < 1e-6, "the anchor stays put: {starter}");
        assert!(weak > 99.0 && weak < 130.0, "a weak shot barely moves: {weak}");
        assert!(mythic / starter > 9.0 && mythic / starter < 16.0, "a Mythic loop is about 12x the starter, not 156x: {}", mythic / starter);
        let mut last = 0.0;
        for d in [1.0, 10.0, 100.0, 1000.0, 10_000.0, 50_000.0] {
            assert!(soft_with(800.0, d) > last, "monotonic: a better route is always a better shot");
            last = soft_with(800.0, d);
        }
    }
}
