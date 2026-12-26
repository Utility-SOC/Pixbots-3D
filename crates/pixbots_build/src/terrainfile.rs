//! Hand-made tables (P4.11, the terrain and table recipe editor): `config/terrain/<name>.json` lists pieces of terrain, each an art id from the game's table
//! (`pixbots_sim::recipes::ART`), a position on the table, and an optional quarter turn. `pixbots --terrain-file PATH` plays on it; the modtool's Terrain tab
//! lays one out on a map. The procedural families stay as they are; this is the way to make a table by hand.

use pixbots_sim::recipes::{art_info, piece};
use pixbots_sim::terrain::Piece;
use serde_json::{json, Value};

pub const MAX_PIECES: usize = 300;

/// One placed piece: the art id, the centre on the table (metres), and a quarter turn (swaps the footprint's width and depth).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub art: u16,
    pub x: f32,
    pub z: f32,
    pub turned: bool,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct TerrainFile {
    pub name: String,
    pub pieces: Vec<Placed>,
}

impl TerrainFile {
    pub fn to_json(&self) -> Value {
        json!({"name": self.name, "pieces": self.pieces.iter().map(|p| json!({"art": p.art, "x": p.x, "z": p.z, "turned": p.turned})).collect::<Vec<_>>()})
    }

    /// Parse and check against a table whose half extents are `extents` (x, z).
    pub fn parse(text: &str, extents: [f32; 2]) -> Result<TerrainFile, String> {
        let v: Value = serde_json::from_str(text).map_err(|e| format!("terrain json: {e}"))?;
        let list = v.get("pieces").and_then(|p| p.as_array()).ok_or("a terrain file needs a \"pieces\" list")?;
        if list.len() > MAX_PIECES {
            return Err(format!("at most {MAX_PIECES} pieces"));
        }
        let mut pieces = Vec::new();
        for (i, p) in list.iter().enumerate() {
            let at = |e: &str| format!("piece {}: {e}", i + 1);
            let art = p.get("art").and_then(|a| a.as_u64()).ok_or_else(|| at("no art id"))? as u16;
            if art_info(art).is_none() {
                return Err(at(&format!("there is no art with id {art}")));
            }
            let x = p.get("x").and_then(|a| a.as_f64()).ok_or_else(|| at("no x"))? as f32;
            let z = p.get("z").and_then(|a| a.as_f64()).ok_or_else(|| at("no z"))? as f32;
            if x.abs() > extents[0] || z.abs() > extents[1] {
                return Err(at(&format!("({x}, {z}) is off the table (it reaches {} by {})", extents[0], extents[1])));
            }
            pieces.push(Placed { art, x, z, turned: p.get("turned").and_then(|t| t.as_bool()).unwrap_or(false) });
        }
        Ok(TerrainFile { name: v.get("name").and_then(|n| n.as_str()).unwrap_or("table").to_string(), pieces })
    }

    /// The pieces the sim plays on.
    pub fn build(&self) -> Vec<Piece> {
        self.pieces
            .iter()
            .map(|p| {
                let mut pc = piece(p.art, p.x, p.z);
                if p.turned {
                    pc.half = [pc.half[2], pc.half[1], pc.half[0]];
                }
                pc
            })
            .collect()
    }
}

/// A table's half extents for the default single-table layout.
pub fn default_extents() -> [f32; 2] {
    pixbots_sim::MapLayout::grid(1, 1).half_extents()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_terrain_file_round_trips_builds_pieces_and_turns_footprints() {
        let ext = default_extents();
        let f = TerrainFile {
            name: "arena".into(),
            pieces: vec![
                Placed { art: pixbots_sim::recipes::art::CRATES, x: 10.0, z: -20.0, turned: false },
                Placed { art: pixbots_sim::recipes::art::BARRICADE, x: -30.0, z: 5.0, turned: true },
            ],
        };
        let back = TerrainFile::parse(&f.to_json().to_string(), ext).unwrap();
        assert_eq!(back, f);
        let pieces = f.build();
        assert_eq!(pieces.len(), 2);
        let barricade = art_info(pixbots_sim::recipes::art::BARRICADE).unwrap().half;
        assert_eq!((pieces[1].half[0], pieces[1].half[2]), (barricade[2], barricade[0]), "a quarter turn swaps width and depth");
        assert_eq!((pieces[0].centre[0], pieces[0].centre[2]), (10.0, -20.0));
    }

    #[test]
    fn bad_terrain_is_named() {
        let ext = default_extents();
        assert!(TerrainFile::parse("{}", ext).unwrap_err().contains("pieces"));
        assert!(TerrainFile::parse(r#"{"pieces":[{"art":9999,"x":0,"z":0}]}"#, ext).unwrap_err().contains("9999"));
        assert!(TerrainFile::parse(&format!(r#"{{"pieces":[{{"art":{},"x":99999,"z":0}}]}}"#, pixbots_sim::recipes::art::CRATES), ext)
            .unwrap_err()
            .contains("off the table"));
        assert!(TerrainFile::parse(&format!(r#"{{"pieces":[{{"art":{},"z":0}}]}}"#, pixbots_sim::recipes::art::CRATES), ext).unwrap_err().contains("piece 1"));
    }
}
