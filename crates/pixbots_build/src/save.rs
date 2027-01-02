//! Saving a build in Pixbots-G's loadout layout (the subset 3D knows), so the same file loads in either game's loader. 3D writes only to its
//! own folder (`~/.local/share/pixbots3d/loadouts/`), never into G's data.

use crate::flow::is_reactor;
use crate::model::{Build, Part};
use serde_json::{json, Value};

pub fn to_json(b: &Build) -> String {
    let mut comps = serde_json::Map::new();
    for p in &b.parts {
        comps.insert((p.slot as u8).to_string(), component(p));
    }
    serde_json::to_string_pretty(&json!({"display_name": b.name, "version": crate::load::LAYOUT, "components": comps})).unwrap_or_default()
}

/// One component in G's layout (a Drone Bay's tile carries its drone's component as `drone_loadout`).
fn component(p: &Part) -> Value {
    {
        let tiles: Vec<Value> = p
            .tiles
            .iter()
            .map(|t| {
                let mut o = serde_json::Map::new();
                o.insert("tile_type".into(), json!(t.tile_type));
                o.insert("category".into(), json!(t.category));
                o.insert("rarity".into(), json!(t.rarity));
                o.insert("level".into(), json!(t.level));
                o.insert("q".into(), json!(t.coord.q));
                o.insert("r".into(), json!(t.coord.r));
                o.insert("is_fixed".into(), json!(t.is_fixed));
                o.insert("body_slot".into(), json!(p.slot as u8));
                if t.makers {
                    o.insert("makers_own".into(), json!(true));
                }
                if let Some(s) = t.target_slot {
                    o.insert("target_slot".into(), json!(s));
                }
                if !t.faces.is_empty() {
                    o.insert("active_faces".into(), json!(t.faces));
                }
                if crate::flow::takes_rotation(&t.tile_type) {
                    o.insert("rotation_steps".into(), json!(t.rotation));
                }
                if let Some(s) = t.syn {
                    match t.tile_type.as_str() {
                        _ if is_reactor(&t.tile_type) => {
                            let m: serde_json::Map<String, Value> = (0..6).map(|i| (i.to_string(), json!(s))).collect();
                            o.insert("face_outputs".into(), Value::Object(m));
                        }
                        "Elemental Infuser" | "Prime Circuit" => {
                            o.insert("secondary_synergy".into(), json!(s));
                        }
                        "Catalyst" => {
                            o.insert("target_synergy".into(), json!(s));
                        }
                        "Filter" => {
                            o.insert("allowed_synergy".into(), json!(s));
                        }
                        "Drone Bay" => {
                            o.insert("visual_class".into(), json!(s));
                        }
                        _ => {}
                    }
                }
                // any tile's mode (a rack's warhead, a Mythic Chopper's split, an Actuator's ram style, a Mythic infuser's setting, a conduit's
                // pipe or gather): until 2026-11-29 only mounts and racks wrote it, so every other tile's mode was lost on a save
                if t.mode != 0 {
                    o.insert("rack_mode".into(), json!(t.mode));
                }
                if let Some((slot, q, r)) = t.decoy_sync {
                    o.insert("decoy_sync".into(), json!([slot as u8, q, r]));
                }
                if matches!(t.tile_type.as_str(), "Weapon Mount" | "Missile Rack") {
                    if t.pattern > 0 {
                        o.insert("mythic_pattern".into(), json!(t.pattern));
                    }
                    if t.aim > 0 {
                        o.insert("mythic_aim_direction".into(), json!(t.aim));
                    }
                    if let Some(h) = t.heading {
                        o.insert("mount_heading".into(), json!(h));
                    }
                    if t.charge > 1 {
                        o.insert("mythic_frame_multiplier".into(), json!(t.charge));
                    }
                    if t.groups != 1 {
                        o.insert("fire_groups".into(), json!(t.groups));
                    }
                }
                if let Some(l) = &t.loadout {
                    o.insert("drone_loadout".into(), component(l));
                }
                Value::Object(o)
            })
            .collect();
        let hexes: Vec<Value> = p.hexes.iter().map(|h| json!({"q": h.q, "r": h.r})).collect();
        let sinks: Vec<Value> = p.fixed_sinks.iter().map(|h| json!({"q": h.q, "r": h.r})).collect();
        let mut c =
            json!({"slot_type": p.slot as u8, "rarity": p.rarity, "component_name": p.name, "valid_hexes": hexes, "fixed_sinks": sinks, "tiles": tiles});
        if let Some(b) = &p.blocks {
            c["diy_blocks"] = json!(b);
        }
        if let Some(g) = &p.grown {
            c["grown"] = json!([g.rarity, g.hexes, g.left]);
        }
        c
    }
}

/// `~/.local/share/pixbots3d/loadouts` (created on demand by `save_build`), or `$PIXBOTS3D_DATA/loadouts` when that is set (validation and
/// tests use it so they never touch the player's real saves).
pub fn user_dir() -> Option<std::path::PathBuf> {
    Some(data_dir()?.join("loadouts"))
}

/// The player's own folder: `$PIXBOTS3D_DATA`, else `%APPDATA%\Pixbots` on Windows (which has no HOME) and `~/.local/share/pixbots3d` elsewhere.
pub fn data_dir() -> Option<std::path::PathBuf> {
    data_dir_from(cfg!(windows), |k| std::env::var_os(k))
}

fn data_dir_from(windows: bool, var: impl Fn(&str) -> Option<std::ffi::OsString>) -> Option<std::path::PathBuf> {
    if let Some(d) = var("PIXBOTS3D_DATA") {
        return Some(d.into());
    }
    let (key, under) = if windows { ("APPDATA", "Pixbots") } else { ("HOME", ".local/share/pixbots3d") };
    var(key).map(|h| std::path::Path::new(&h).join(under))
}

pub fn save_build(b: &Build, path: &std::path::Path) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    // write beside, then rename, so a crash never leaves half a loadout
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, to_json(b)).map_err(|e| format!("cannot write {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("cannot finish {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::Editor;
    use crate::load::parse_build;
    use crate::model::{BodySlot, Part, Tile};
    use pixbots_core::hex::HexCoord;

    fn sample() -> Build {
        let mut core = Tile::fresh("Core Reactor", 2);
        core.coord = HexCoord::new(0, 0);
        core.faces = vec![0, 3];
        core.syn = Some(3);
        let mut inf = Tile::fresh("Elemental Infuser", 1);
        inf.coord = HexCoord::new(1, 0);
        inf.syn = Some(6);
        let mut rf = Tile::fresh("Reflector", 0);
        rf.coord = HexCoord::new(2, 0);
        rf.rotation = 4;
        let mut link = Tile::fresh("Left Arm Link", 0);
        link.coord = HexCoord::new(3, 0);
        link.is_fixed = true;
        link.target_slot = Some(BodySlot::LeftArm as u8);
        let torso = Part {
            slot: BodySlot::Torso,
            rarity: 1,
            name: "Torso".into(),
            hexes: (0..=3).map(|q| HexCoord::new(q, 0)).collect(),
            fixed_sinks: vec![HexCoord::new(3, 0)],
            tiles: vec![core, inf, rf, link],
            blocks: None,
            grown: None,
        };
        Build { name: "round trip".into(), parts: vec![torso] }
    }

    #[test]
    fn a_saved_build_loads_back_identically() {
        let b = sample();
        let back = parse_build(&to_json(&b)).unwrap();
        assert_eq!(back.name, b.name);
        let (a, c) = (&b.parts[0], &back.parts[0]);
        assert_eq!(a.hexes, c.hexes);
        assert_eq!(a.fixed_sinks, c.fixed_sinks);
        for (x, y) in a.tiles.iter().zip(&c.tiles) {
            assert_eq!(x.tile_type, y.tile_type);
            assert_eq!((x.coord, x.rarity, x.level, x.is_fixed, x.target_slot), (y.coord, y.rarity, y.level, y.is_fixed, y.target_slot));
            assert_eq!(x.faces, y.faces, "{}", x.tile_type);
            if x.tile_type == "Reflector" {
                assert_eq!(x.rotation, y.rotation);
            }
            assert_eq!(x.syn, y.syn, "{}", x.tile_type);
        }
    }

    #[test]
    fn an_edited_build_gives_the_same_energy_after_save_and_load() {
        let mut e = Editor::new(sample());
        e.place(BodySlot::Torso, HexCoord::new(1, 0), Tile::fresh("Amplifier", 0)).unwrap_err(); // occupied: refused
        let back = parse_build(&to_json(&e.build)).unwrap();
        let (a, b) = (crate::flow::simulate_build(&e.build), crate::flow::simulate_build(&back));
        assert_eq!(a.generated, b.generated);
        assert_eq!(a.outputs.len(), b.outputs.len());
    }

    #[test]
    fn saving_writes_a_file_atomically_into_a_folder_that_did_not_exist() {
        let dir = std::env::temp_dir().join(format!("pixbots3d_save_test_{}", std::process::id()));
        let path = dir.join("nested/x.json");
        save_build(&sample(), &path).unwrap();
        assert!(path.exists() && !path.with_extension("json.tmp").exists());
        assert!(crate::load::load_build(path.to_str().unwrap()).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_players_folder_is_found_on_windows_too() {
        let var = |k: &str| match k {
            "APPDATA" => Some("C:/Users/p/AppData/Roaming".into()),
            "HOME" => Some("/home/p".into()),
            _ => None,
        };
        assert_eq!(data_dir_from(true, var).unwrap(), std::path::Path::new("C:/Users/p/AppData/Roaming/Pixbots"));
        assert_eq!(data_dir_from(false, var).unwrap(), std::path::Path::new("/home/p/.local/share/pixbots3d"));
        assert_eq!(data_dir_from(true, |_| None), None);
        assert_eq!(data_dir_from(true, |_| Some("/x".into())).unwrap(), std::path::Path::new("/x"), "a folder that was chosen wins");
    }
}
