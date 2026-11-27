//! Bot builds for Pixbots-3D: the data model, a loader for Pixbots-G's JSON (saves and loadouts, format v6), the chassis
//! placement table, and the mesh builder that turns every hex tile into a visible 3D block (the "hex mirror").

pub mod autofill;
pub mod bay;
pub mod catalog;
pub mod character;
pub mod chassis;
pub mod cloak;
pub mod convert;
pub mod cutscene;
pub mod editor;
pub mod enemydesign;
pub mod enemygen;
pub mod flow;
pub mod form;
pub mod kit;
pub mod kitted;
pub mod kit_tier;
pub mod library;
pub mod paint;
pub mod partgen;
pub mod puzzle;
pub mod figure;
pub mod frank;
pub mod guards;
pub mod heal;
pub mod jammer;
pub mod jumpjet;
pub mod load;
pub mod magnet;
pub mod mesh;
pub mod modcheck;
pub mod modfs;
pub mod motion;
pub mod roll;
pub mod shots;
pub mod stock;
pub mod tables;
pub mod save;
pub mod share;
pub mod shield;
pub mod smoke;
pub mod shapes;
pub mod story;
pub mod terrainfile;
pub mod testbed;
pub mod model;

pub use chassis::{Chassis, HeadKind, Look, Palette, SlotPlacement, Style};
pub use convert::{armature_from_build, placements_from_build};
pub use load::{load_build, parse_build};
pub use mesh::{body_spec, bot_eye, bot_mass, weapon_muzzles, MountMuzzle, build_meshes_masked, muzzles, build_meshes, fold_cell, LegJoints, MeshMode, PartMesh, Vertex};
pub use model::{BodySlot, Build, Part, Tile};
pub use pixbots_core::hex::HexCoord;
pub use editor::{EditError, Editor};
pub use flow::{simulate_build, BuildFlow};

pub use roll::{build_roll, pick_plate, roll_vertices, roll_vertices_hl, roll_vertices_tint, PlateInfo, RollCell, RollMesh};
