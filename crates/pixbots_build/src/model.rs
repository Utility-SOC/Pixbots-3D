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
    /// Reflector and Directional Conduit orientation, in 60 degree steps (G's `rotation_steps`).
    pub rotation: u8,
    /// Active output faces (G's `active_faces`, directions 0..5 in `DIRECTIONS` order): cores, splitters, routers.
    pub faces: Vec<u8>,
    /// The element a tile is set to: a Core's face output, an Infuser's or Prime Circuit's secondary, a Catalyst's target, a Filter's allowed one.
    /// G's synergy numbers: 0 raw, 1 fire, 2 ice, 3 lightning, 4 vortex, 5 poison, 6 explosion, 7 kinetic, 8 pierce, 9 vampiric.
    pub syn: Option<u8>,
}

impl Tile {
    /// A freshly placed tile of `tile_type` with G's defaults for that type.
    pub fn fresh(tile_type: &str, rarity: u8) -> Tile {
        let mut t = Tile { tile_type: tile_type.to_string(), category: crate::flow::category_of(tile_type), rarity: rarity.min(4), level: 1, coord: HexCoord::new(0, 0), is_fixed: false, target_slot: None, rotation: 1, faces: Vec::new(), syn: None };
        crate::flow::apply_defaults(&mut t);
        t
    }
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
