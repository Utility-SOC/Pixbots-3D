//! Loader for Pixbots-G JSON. Works on loadout files (`{"components": {...}}`) and full saves (which carry the same
//! `components` object next to a huge inventory that we skip). Tolerant on purpose: unknown fields are ignored and
//! missing ones default, the same "tolerate anything" convention as G's SaveManager.

use crate::model::{BodySlot, Build, Part, Tile};
use pixbots_core::hex::HexCoord;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize, Default)]
struct RawHex {
    #[serde(default)]
    q: i32,
    #[serde(default)]
    r: i32,
}

#[derive(Deserialize, Default)]
struct RawTile {
    /// A maker's own tile; only this game writes it.
    #[serde(default)]
    makers_own: bool,
    #[serde(default)]
    tile_type: String,
    #[serde(default)]
    category: u8,
    #[serde(default)]
    rarity: u8,
    #[serde(default)]
    level: u8,
    #[serde(default)]
    q: i32,
    #[serde(default)]
    r: i32,
    #[serde(default)]
    is_fixed: bool,
    #[serde(default)]
    target_slot: Option<u8>,
    #[serde(default)]
    rotation_steps: Option<u8>,
    #[serde(default)]
    active_faces: Vec<u8>,
    #[serde(default)]
    face_outputs: BTreeMap<String, u8>,
    #[serde(default)]
    secondary_synergy: Option<u8>,
    #[serde(default)]
    target_synergy: Option<u8>,
    #[serde(default)]
    allowed_synergy: Option<u8>,
    /// A Drone Bay's chosen class (G stores -1 until one is assigned).
    #[serde(default)]
    visual_class: Option<i64>,
    /// A Drone Bay's own hex field (a full component; one level deep only).
    #[serde(default)]
    drone_loadout: Option<Box<RawComp>>,
    #[serde(default)]
    mythic_pattern: Option<i64>,
    #[serde(default)]
    mythic_aim_direction: Option<i64>,
    #[serde(default)]
    mythic_frame_multiplier: Option<i64>,
    /// A weapon's absolute heading in 15 degree steps; only this game writes it.
    #[serde(default)]
    mount_heading: Option<i64>,
    /// A tile's mode (a Missile Rack's warhead, a Mythic Chopper's split, an Actuator's ram style, a Mythic infuser's setting, a Directional
    /// Conduit's pipe or gather); only this game writes it.
    #[serde(default)]
    rack_mode: Option<i64>,
    /// A weapon mount's fire groups as a bit mask (bit 0 is group 1); only this game writes it. `fire_group` (a single group 0 to 3) is the first version's.
    #[serde(default)]
    fire_groups: Option<i64>,
    #[serde(default)]
    decoy_sync: Option<(u8, i32, i32)>,
    #[serde(default)]
    fire_group: Option<i64>,
}

#[derive(Deserialize, Default)]
struct RawComp {
    #[serde(default)]
    slot_type: i64,
    #[serde(default)]
    rarity: u8,
    #[serde(default)]
    component_name: String,
    #[serde(default)]
    valid_hexes: Vec<RawHex>,
    #[serde(default)]
    fixed_sinks: Vec<RawHex>,
    #[serde(default)]
    tiles: Vec<RawTile>,
    /// A part built block by block: one [x, y, z] per hex, in `valid_hexes` order; only this game writes it.
    #[serde(default)]
    diy_blocks: Option<Vec<[i32; 3]>>,
    /// A part raised in rarity: the rarity and number of hexes it was made with, and the hexes not laid yet; only this game writes it.
    #[serde(default)]
    grown: Option<(u8, usize, u8)>,
}

#[derive(Deserialize, Default)]
struct RawFile {
    #[serde(default)]
    version: serde_json::Value,
    #[serde(default)]
    display_name: String,
    #[serde(default)]
    components: BTreeMap<String, RawComp>,
}

/// How far from its middle a part may reach, in hexes. The largest part the game or Pixbots-G makes reaches 23.
const REACH: u32 = 40;
/// The same for a part built block by block, in blocks and in hexes: 250 blocks (the largest kit) laid in one line still fit.
const BUILT_REACH: u32 = 512;
/// The most hexes, tiles or blocks in one part, and the most parts in one bot (honest ones: about 250, and 7).
const MOST_HEXES: usize = 1024;
const MOST_PARTS: usize = 16;

/// Is this a part the game can put together? A build may come from a stranger (a share code, a LAN game), and the armour is filled in between
/// a part's furthest hexes: one hex two billion steps away would ask for more memory than any computer has.
fn sane(c: &RawComp) -> bool {
    // blocks that do not match the hexes are dropped, and the part is then an ordinary one
    let blocks = c.diy_blocks.as_deref().filter(|b| b.len() == c.valid_hexes.len());
    let reach = if blocks.is_some() { BUILT_REACH } else { REACH };
    let near = |v: i32| v.unsigned_abs() <= reach;
    c.valid_hexes.len().max(c.fixed_sinks.len()).max(c.tiles.len()) <= MOST_HEXES
        && c.valid_hexes.iter().chain(&c.fixed_sinks).all(|h| near(h.q) && near(h.r))
        && c.tiles.iter().all(|t| near(t.q) && near(t.r) && t.drone_loadout.as_deref().is_none_or(sane))
        && blocks.is_none_or(|b| b.iter().flatten().all(|v| near(*v)))
}

/// The version a build is saved with. From 7 on a maker's parts are laid out to fold into bodies; older ones are refitted as they are read
/// (`partgen::refit_build`). Pixbots-G's own files are 6 and hold no maker's parts.
pub const LAYOUT: i64 = 7;

pub fn parse_build(json: &str) -> Result<Build, String> {
    let raw: RawFile = serde_json::from_str(json).map_err(|e| format!("bad build json: {e}"))?;
    if raw.components.len() > MOST_PARTS || !raw.components.values().all(sane) {
        return Err("the bot is larger than any bot can be".into());
    }
    let mut parts = Vec::new();
    for (_, c) in raw.components {
        if let Some(p) = part_of(c, 0) {
            parts.push(p);
        }
    }
    parts.sort_by_key(|p| p.slot);
    if parts.is_empty() {
        return Err("build has no components".into());
    }
    let build = Build { name: raw.display_name, parts };
    let old = raw.version.as_i64().unwrap_or(0) < LAYOUT;
    let mut build = if old { crate::partgen::refit_build(&build) } else { build };
    // every torso has its way back for the head's and backpack's energy, whenever the bot was saved
    build.parts.iter_mut().for_each(crate::returns::fit);
    Ok(build)
}

/// One component into a part. A Drone Bay's `drone_loadout` is read one level deep (a bay inside a drone is plain), and a bay without one gets the starter.
fn part_of(c: RawComp, depth: u8) -> Option<Part> {
    let slot = BodySlot::from_index(c.slot_type)?;
    let (diy, n_hexes) = (c.diy_blocks.clone(), c.valid_hexes.len());
    Some(Part {
        slot,
        rarity: c.rarity.min(4),
        name: c.component_name,
        hexes: c.valid_hexes.iter().map(|h| HexCoord::new(h.q, h.r)).collect(),
        fixed_sinks: c.fixed_sinks.iter().map(|h| HexCoord::new(h.q, h.r)).collect(),
        tiles: c
            .tiles
            .into_iter()
            .map(|t| {
                let first_face = t.active_faces.first().copied().unwrap_or(0);
                let syn = t.secondary_synergy.or(t.target_synergy).or(t.allowed_synergy).or_else(|| t.face_outputs.get(&first_face.to_string()).copied());
                let is_bay = t.tile_type == "Drone Bay";
                let syn = if is_bay { Some(t.visual_class.filter(|c| (0..6).contains(c)).unwrap_or(0) as u8) } else { syn };
                let rarity = t.rarity.min(4);
                let loadout = if is_bay && depth == 0 {
                    Some(Box::new(t.drone_loadout.and_then(|l| part_of(*l, 1)).unwrap_or_else(|| crate::bay::starter_loadout(rarity))))
                } else {
                    None
                };
                Tile {
                    full_faces: false,
                    makers: t.makers_own && pixbots_sim::loot::makers_name(&t.tile_type).is_some(),
                    tile_type: pixbots_sim::loot::name_now(&t.tile_type).to_string(),
                    category: t.category,
                    rarity,
                    level: t.level,
                    coord: HexCoord::new(t.q, t.r),
                    is_fixed: t.is_fixed,
                    target_slot: t.target_slot,
                    rotation: t.rotation_steps.unwrap_or(1),
                    faces: t.active_faces,
                    syn,
                    loadout,
                    pattern: t.mythic_pattern.unwrap_or(0).clamp(0, 4) as u8,
                    aim: t.mythic_aim_direction.unwrap_or(0).rem_euclid(6) as u8,
                    charge: t.mythic_frame_multiplier.unwrap_or(1).clamp(1, 256) as u16,
                    heading: t.mount_heading.map(|h| h.rem_euclid(24) as u8),
                    // (clamped to 0 or 1 until 2026-11-29, which lost every mode above 1 on a reload: the editor's `mode_count` keeps it valid)
                    mode: t.rack_mode.unwrap_or(0).clamp(0, 15) as u8,
                    groups: match (t.fire_groups, t.fire_group) {
                        (Some(m), _) => (m & 0b11_1111) as u8,
                        (None, Some(g)) => 1u8 << g.clamp(0, 5),
                        _ => 1,
                    }
                    .max(1),
                    decoy_sync: t.decoy_sync.and_then(|(s, q, r)| BodySlot::from_index(s as i64).map(|sl| (sl, q, r))),
                }
            })
            .collect(),
        blocks: diy.filter(|b| b.len() == n_hexes),
        // (four steps give 22 hexes at most)
        grown: c.grown.filter(|g| g.1 <= n_hexes && g.0 <= 4 && g.2 <= 22).map(|(rarity, hexes, left)| crate::grow::Grown { rarity, hexes, left }),
    })
}

pub fn load_build(path: &str) -> Result<Build, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
    parse_build(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TINY: &str = r#"{"display_name":"tiny","version":6,"inventory":[1,2,3],
        "components":{"1":{"slot_type":1,"rarity":2,"component_name":"Torso",
          "valid_hexes":[{"q":0,"r":0},{"q":1,"r":0}],"fixed_sinks":[{"q":1,"r":0}],
          "tiles":[{"tile_type":"Core Reactor","category":4,"rarity":1,"level":1,"q":0,"r":0,"unknown_field":9}]},
          "9":{"slot_type":99}}}"#;

    #[test]
    fn a_bot_that_reaches_too_far_is_refused_and_the_longest_built_part_is_not() {
        for far in [41, -41, 2_000_000_000, i32::MIN] {
            assert!(parse_build(&TINY.replacen("\"q\":1", &format!("\"q\":{far}"), 1)).unwrap_err().contains("larger"), "a hex at {far}");
        }
        // every kit's block count in one straight line, saved and read back
        for slot in [BodySlot::Torso, BodySlot::LeftArm, BodySlot::LeftLeg] {
            let mut blocks = crate::diy::seed(slot).unwrap().blocks.unwrap();
            let top = blocks.iter().map(|b| b[1]).max().unwrap();
            let [x, _, z] = *blocks.iter().find(|b| b[1] == top).unwrap();
            blocks.extend((1..=(crate::diy::max_blocks(slot, 4) - blocks.len()) as i32).map(|k| [x, top + k, z]));
            let part = crate::diy::make(slot, &blocks, 4).unwrap();
            let back = parse_build(&crate::save::to_json(&Build { name: "Tall".into(), parts: vec![part.clone()] })).unwrap();
            assert_eq!(back.parts[0].blocks, part.blocks, "{slot:?}");
        }
    }

    #[test]
    fn parses_tiny_build_and_ignores_unknowns() {
        let b = parse_build(TINY).unwrap();
        assert_eq!(b.name, "tiny");
        assert_eq!(b.parts.len(), 1); // slot 99 skipped
        assert_eq!(b.parts[0].slot, BodySlot::Torso);
        assert_eq!(b.parts[0].hexes.len(), 2);
        assert_eq!(b.parts[0].tiles[0].tile_type, "Core Reactor");
        assert_eq!(b.tile_count(), 1);
    }

    #[test]
    fn rejects_garbage_and_empty() {
        assert!(parse_build("not json").is_err());
        assert!(parse_build("{}").is_err());
    }

    /// If the user's real G loadout exists on this machine, it must load with all seven parts.
    #[test]
    fn loads_real_g_loadout_when_present() {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config/g/loadouts/full_auto.json");
        if !p.exists() {
            return;
        }
        let b = load_build(p.to_str().unwrap()).unwrap();
        assert_eq!(b.parts.len(), 7);
        assert!(b.tile_count() > 30);
        assert!(b.part(BodySlot::Torso).unwrap().hexes.len() >= 10);
    }

    #[test]
    fn a_weak_mirror_from_an_older_build_is_a_dichroic_filter_now() {
        let b = parse_build(
            r#"{"components":{"1":{"slot_type":1,"valid_hexes":[{"q":0,"r":0},{"q":1,"r":0}],
            "tiles":[{"tile_type":"Weak Mirror","rarity":1,"level":3,"q":1,"r":0}]}}}"#,
        )
        .unwrap();
        let t = b.parts.iter().flat_map(|p| &p.tiles).find(|t| t.tile_type == "Dichroic Filter").expect("renamed");
        assert_eq!((t.rarity, t.level), (1, 3));
        let (old, new) = (pixbots_sim::LootTile::new("Weak Mirror", 2), pixbots_sim::LootTile::new("Dichroic Filter", 2));
        assert_eq!(old, new, "in the haul as well");
    }
}
