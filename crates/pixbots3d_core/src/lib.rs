//! Pixbots3D addon core. G's `pixbots_core` stays untouched; everything new for the sequel (armatures, multi-hex module
//! footprints, placement validity, cost curves) lives here. See docs/DESIGN_ARMATURES_MODULES.md.

pub mod armature;
pub mod footprint;
pub mod hexmath;
pub mod mobility;
pub mod optics;
pub mod placement;

pub use armature::{Armature, AttachPoint, Locomotion, PartSpec, Symmetry};
pub use footprint::{Footprint, FootprintKind};
pub use optics::{OpticsTier, ALL_TIERS};
pub use mobility::{mobility, torso_capacity, MobilityScale};
pub use placement::{module_cost, validate_placement, PlaceError, Placement};
