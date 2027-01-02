//! Bot builds for Pixbots-3D: the data model, a loader for Pixbots-G's JSON (saves and loadouts, format v6), the chassis
//! placement table, and the mesh builder that turns every hex tile into a visible 3D block (the "hex mirror").

pub mod autofill;
pub mod bay;
pub mod budget;
pub mod catalog;
pub mod character;
pub mod chassis;
pub mod cloak;
pub mod coach;
pub mod convert;
pub mod custommode;
pub mod cutscene;
pub mod displacement;
pub mod diy;
pub mod editor;
pub mod enemydesign;
pub mod enemygen;
pub mod figure;
pub mod flow;
pub mod form;
pub mod frank;
pub mod gadgets;
pub mod grow;
pub mod guards;
pub mod heal;
pub mod jammer;
pub mod jumpjet;
pub mod kit;
pub mod kit_back;
pub mod kit_cover;
pub mod kit_depth;
pub mod kit_pack;
pub mod kit_tier;
pub mod kitted;
pub mod lang;
pub mod library;
pub mod load;
pub mod magnet;
#[cfg(test)]
mod mangle;
pub mod mesh;
pub mod modcheck;
pub mod model;
pub mod moderules;
pub mod modfs;
pub mod motion;
pub mod paint;
pub mod partgen;
pub mod puzzle;
pub mod reshape;
pub mod returns;
pub mod roll;
pub mod save;
pub mod sculpt;
pub mod shapes;
pub mod share;
pub mod shield;
pub mod shots;
pub mod signature;
pub mod smoke;
pub mod solid;
pub mod stock;
pub mod story;
pub mod tables;
pub mod terrainfile;
pub mod testbed;
pub mod utility;
pub mod vehicle_bay;
pub mod vitals;

pub use chassis::{Chassis, HeadKind, Look, Palette, SlotPlacement, Style};
pub use convert::{armature_from_build, placements_from_build};
pub use editor::{EditError, Editor};
pub use flow::{simulate_build, BuildFlow};
pub use load::{load_build, parse_build};
pub use mesh::{
    body_spec, bot_eye, bot_mass, build_meshes, build_meshes_masked, fold_cell, muzzles, part_volumes, weapon_muzzles, LegJoints, MeshMode, MountMuzzle,
    PartMesh, Vertex,
};
pub use model::{BodySlot, Build, Part, Tile};
pub use pixbots_core::hex::HexCoord;

pub use roll::{build_roll, pick_plate, roll_vertices, roll_vertices_hl, roll_vertices_tint, PlateInfo, RollCell, RollMesh};
