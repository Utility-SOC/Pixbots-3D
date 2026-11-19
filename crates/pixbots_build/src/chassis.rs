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

#[derive(Clone, Debug)]
pub struct Chassis {
    pub name: &'static str,
}

impl Chassis {
    pub fn standard() -> Chassis {
        Chassis { name: "standard" }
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
