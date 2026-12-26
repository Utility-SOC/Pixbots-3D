//! Chassis placement: where each part's hex plane sits on the bot. The garage grid of a part is drawn as a slab of hex
//! prisms in that plane, extruded along `normal`. Convention: world is +X right, +Y up, -Z forward; the default camera
//! looks at the bot from behind, so the torso/head/backpack planes face +Z and read exactly like the garage grid.
//! Role chassis (sniper, brawler, scout...) will be more entries in this table later; for now there is one standard frame.

use crate::model::BodySlot;

#[derive(Clone, Copy, Debug)]
pub struct SlotPlacement {
    pub origin: [f32; 3],
    /// Garage +x (axial u) maps to this world direction.
    pub right: [f32; 3],
    /// Garage "up on screen" maps to this world direction (garage +y is down, so tiles go along -up * y).
    pub up: [f32; 3],
    /// Direction blocks extrude toward (away from the body).
    pub normal: [f32; 3],
}

/// Proportion rules for the cube mesher (data, so a chassis or a set can override them). Units are cubes (2 m).
#[derive(Clone, Copy, Debug)]
pub struct Style {
    /// Empty cubes between the torso's underside and the tops of the legs (taller bot, arms clear the legs without sliding outward).
    pub hip_rise: i32,
    /// Fill the torso's centre (|x|,|y|,|z| <= this) with free armour so the body reads thick. 0 = off.
    pub torso_core: i32,
    /// Fill each limb's and the head's bounding box with free armour (chunky limbs instead of a thin lattice).
    pub fill_limbs: bool,
    /// Arms attach at the top row of the torso (shoulders high, like pauldrons) instead of at the Link tile's height.
    pub shoulder_top: bool,
    /// Broad chest: fill the torso's upper rows across its full width, leaving a narrower waist below.
    pub chest: bool,
    /// Pelvis block joining the legs to the torso so the hips are not thin columns.
    pub pelvis: bool,
    /// Legs read as legs: the shank is stretched by this many rows, the top row (thigh) and bottom row (foot, with a toe) are filled out,
    /// and the legs are not box-filled. 0 = off (legs are filled boxes as before).
    pub leg_stretch: i32,
    /// Extra cubes between the legs and the hips' centre line (a wider stance).
    pub stance: i32,
    /// Shoulder armour: 0 none, 1 a cap over each shoulder, 2 a cap plus a flange outward, 3 layered knightly pauldrons (a second tier and a rim).
    pub pauldron: i32,
    /// A heater shield on the left arm: a plate of armour outboard of the upper arm, rimmed and bossed in the accent colour.
    pub shield: bool,
    /// The decorative smooth body kit worn by each body slot (`kit::KitSet`: any piece of any maker's kit can be mixed with any other), drawn over the
    /// voxel bot. Bare slots stay as they are.
    pub kits: crate::kit::KitSet,
    pub head: HeadKind,
    pub palette: Palette,
    pub look: Look,
}

/// What sits on top of the head (all in the accent colour, all face-connected to the head).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeadKind {
    Plain,
    /// A V-fin: a base cube and two prongs.
    Crest,
    /// Two horns at the sides.
    Horns,
    /// A flat cap over the whole head.
    Dome,
    /// The head one cube wider each side (a blocky helm).
    Wide,
    /// A closed knight's helm: a cap over the whole head, a crest running brow to nape, and a plume curling up at the back.
    Helm,
}

/// How the cubes are dressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// Greebles on exposed faces (the original look).
    Plain,
    /// Smooth plates with pin holes on exposed sides.
    PinHoles,
    /// Chunky matte clay: wide seams, no detail.
    Clay,
}

/// Armour colours: `primary` for torso, arms and head, `secondary` for legs and backpack, `accent` for crests, shoulders and trim.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub primary: [f32; 3],
    pub secondary: [f32; 3],
    pub accent: [f32; 3],
}

impl Palette {
    /// The original steel grey.
    pub const STEEL: Palette = Palette { primary: [0.56, 0.60, 0.67], secondary: [0.56, 0.60, 0.67], accent: [0.56, 0.60, 0.67] };
}

impl Style {
    pub fn standard() -> Style {
        Style {
            hip_rise: 1,
            torso_core: 1,
            fill_limbs: true,
            shoulder_top: true,
            chest: true,
            pelvis: true,
            leg_stretch: 2,
            stance: 0,
            pauldron: 0,
            shield: false,
            kits: crate::kit::KitSet { slots: [None; 8], tier: 0 },
            head: HeadKind::Plain,
            palette: Palette::STEEL,
            look: Look::Plain,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Chassis {
    pub name: &'static str,
    pub style: Style,
}

impl Chassis {
    pub fn standard() -> Chassis {
        Chassis { name: "standard", style: Style::standard() }
    }

    pub fn placement(&self, slot: BodySlot) -> SlotPlacement {
        match slot {
            BodySlot::Torso => SlotPlacement { origin: [0.0, 9.5, 0.0], right: [1.0, 0.0, 0.0], up: [0.0, 1.0, 0.0], normal: [0.0, 0.0, 1.0] },
            BodySlot::Head => SlotPlacement { origin: [0.0, 15.5, -0.5], right: [1.0, 0.0, 0.0], up: [0.0, 1.0, 0.0], normal: [0.0, 0.0, 1.0] },
            BodySlot::Backpack => SlotPlacement { origin: [0.0, 13.0, 3.2], right: [1.0, 0.0, 0.0], up: [0.0, 1.0, 0.0], normal: [0.0, 0.0, 1.0] },
            // Arms and legs: planes on the sides, seen from outside; forward (-Z) is "right" on the right side.
            BodySlot::LeftArm => SlotPlacement { origin: [-8.0, 9.5, 0.0], right: [0.0, 0.0, 1.0], up: [0.0, 1.0, 0.0], normal: [-1.0, 0.0, 0.0] },
            BodySlot::RightArm => SlotPlacement { origin: [8.0, 9.5, 0.0], right: [0.0, 0.0, -1.0], up: [0.0, 1.0, 0.0], normal: [1.0, 0.0, 0.0] },
            BodySlot::LeftLeg => SlotPlacement { origin: [-3.5, 3.5, 0.0], right: [0.0, 0.0, 1.0], up: [0.0, 1.0, 0.0], normal: [-1.0, 0.0, 0.0] },
            BodySlot::RightLeg => SlotPlacement { origin: [3.5, 3.5, 0.0], right: [0.0, 0.0, -1.0], up: [0.0, 1.0, 0.0], normal: [1.0, 0.0, 0.0] },
            BodySlot::Drone => SlotPlacement { origin: [0.0, 22.0, 0.0], right: [1.0, 0.0, 0.0], up: [0.0, 1.0, 0.0], normal: [0.0, 0.0, 1.0] },
        }
    }
}
