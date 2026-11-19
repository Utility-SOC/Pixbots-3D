use pixbots_core::hex::HexCoord;

/// Body slots, numbered exactly as in Pixbots-G (`BodySlot` enum / save keys).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum BodySlot {
    Torso = 1,
    LeftArm = 2,
    RightArm = 3,
    LeftLeg = 4,
    RightLeg = 5,
    Head = 6,
    Backpack = 7,
    Drone = 8,
}

impl BodySlot {
    pub fn from_index(i: i64) -> Option<BodySlot> {
        Some(match i {
            1 => BodySlot::Torso,
            2 => BodySlot::LeftArm,
            3 => BodySlot::RightArm,
            4 => BodySlot::LeftLeg,
            5 => BodySlot::RightLeg,
            6 => BodySlot::Head,
            7 => BodySlot::Backpack,
            8 => BodySlot::Drone,
            _ => return None,
        })
    }
    pub fn is_leg(self) -> bool {
        matches!(self, BodySlot::LeftLeg | BodySlot::RightLeg)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    pub tile_type: String,
    /// G's HexTile.category: 0 conduit, 1 processor, 2 storage, 3 router, 4 converter, 5 output, 6 special.
    pub category: u8,
    pub rarity: u8,
    pub level: u8,
    pub coord: HexCoord,
    pub is_fixed: bool,
    pub target_slot: Option<u8>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub slot: BodySlot,
    pub rarity: u8,
    pub name: String,
    /// The part's shape: every hex the player may build on.
    pub hexes: Vec<HexCoord>,
    pub fixed_sinks: Vec<HexCoord>,
    pub tiles: Vec<Tile>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Build {
    pub name: String,
    pub parts: Vec<Part>,
}

impl Build {
    pub fn part(&self, slot: BodySlot) -> Option<&Part> {
        self.parts.iter().find(|p| p.slot == slot)
    }
    pub fn tile_count(&self) -> usize {
        self.parts.iter().map(|p| p.tiles.len()).sum()
    }
}
