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
    /// A generated enemy's core: every face puts out its full power instead of a share of it (enemy bots are balanced on this).
    pub full_faces: bool,
    /// The element a tile is set to: a Core's face output, an Infuser's or Prime Circuit's secondary, a Catalyst's target, a Filter's allowed one.
    /// G's synergy numbers: 0 raw, 1 fire, 2 ice, 3 lightning, 4 vortex, 5 poison, 6 explosion, 7 kinetic, 8 pierce, 9 vampiric.
    pub syn: Option<u8>,
    /// A Drone Bay's own hex field (G's `drone_loadout`): the grid its drone's core, weapons and jets are built on. `None` for every other tile.
    pub loadout: Option<Box<Part>>,
    /// A weapon mount's firing pattern (G's `mythic_pattern`: 0 normal, 1 shotgun, 2 radial burst, 3 beam, 4 mortar); any weapon mount may set it (it was Mythic-only until 2026-11-25).
    pub pattern: u8,
    /// A weapon mount's aim offset from the aim line in 60 degree steps (G's `mythic_aim_direction`; here every mount has it, not only Mythic ones).
    pub aim: u8,
    /// A weapon mount's absolute heading from straight ahead, clockwise, in 15 degree steps (0 to 23). `None` is the old behaviour: the way the energy enters the
    /// mount bends the barrel (G's entry skew) and `aim` adds 60 degree steps. `Some` ignores both, so 0 is exactly ahead. Set on the weapons screen's dial.
    pub heading: Option<u8>,
    /// A weapon mount's charge multiplier (G's `mythic_frame_multiplier`): it banks this many volleys of energy and fires them as one blast. 1 is off.
    /// What it may be set to depends on the Accumulators beside the mount (`shots::charge_options`).
    pub charge: u16,
    /// The fire groups a weapon mount is in, a bit each (bit 0 is group 1, up to 6): it fires when its group is the active one and the trigger is held. A mount can be in
    /// several groups. 1 (group 1 alone) until the player sets it.
    pub groups: u8,
    /// A Missile Rack's warhead mode: 0 SEEKING (steers onto the nearest enemy, direct damage), 1 AREA (flies straight and goes off in a blast). Unused by other tiles.
    pub mode: u8,
    /// Decoy Projector sync target: `None` = even spread across independent decoy events, `Some((slot, q, r))` = fire in sync with that generator.
    pub decoy_sync: Option<(BodySlot, i32, i32)>,
    /// A maker's own tile (`pixbots_sim::loot::MAKERS_OWN`).
    pub makers: bool,
}

impl Tile {
    /// A freshly placed tile of `tile_type` with G's defaults for that type.
    pub fn fresh(tile_type: &str, rarity: u8) -> Tile {
        let tile_type = pixbots_sim::loot::name_now(tile_type);
        let mut t = Tile {
            tile_type: tile_type.to_string(),
            category: crate::flow::category_of(tile_type),
            rarity: rarity.min(4),
            level: 1,
            coord: HexCoord::new(0, 0),
            is_fixed: false,
            target_slot: None,
            rotation: 1,
            faces: Vec::new(),
            full_faces: false,
            syn: None,
            loadout: None,
            pattern: 0,
            aim: 0,
            heading: None,
            charge: 1,
            groups: 1,
            mode: 0,
            decoy_sync: None,
            makers: false,
        };
        crate::flow::apply_defaults(&mut t);
        t
    }

    /// The name on the screens.
    pub fn name(&self) -> &str {
        pixbots_sim::loot::makers_name(&self.tile_type).filter(|_| self.makers).unwrap_or(&self.tile_type)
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
    /// A part built block by block (the DIY builder, from wave 100): one block per hex, `blocks[i]` the 3D cell of `hexes[i]`, in the
    /// part's own frame (y up). None: an ordinary part, its cubes folded from its hexes.
    pub blocks: Option<Vec<[i32; 3]>>,
    /// Raised in rarity by the player, hex by hex (`grow.rs`). None: as it was made.
    pub grown: Option<crate::grow::Grown>,
}

/// The hexes a tile of `tile_type` covers when anchored at `at` and turned `rotation` steps (2026-11-27, the user, from G's footprints):
/// a **Lance Mount** is a line of three running from its anchor, an **Orbiting Array** a cluster of three (its anchor and the two neighbours
/// at `rotation` and the step after, which touch each other). Every other tile covers its anchor alone.
pub fn footprint_cells(tile_type: &str, rotation: u8, at: HexCoord) -> Vec<HexCoord> {
    let d = (rotation % 6) as usize;
    match tile_type {
        "Lance Mount" => vec![at, at.neighbor(d), at.neighbor(d).neighbor(d)],
        "Orbiting Array" => vec![at, at.neighbor(d), at.neighbor((d + 1) % 6)],
        _ => vec![at],
    }
}

/// Does a tile of this type cover more than one hex?
pub fn is_multi_hex(tile_type: &str) -> bool {
    matches!(tile_type, "Lance Mount" | "Orbiting Array")
}

impl Tile {
    /// The hexes this tile covers (its anchor first).
    pub fn cells(&self) -> Vec<HexCoord> {
        footprint_cells(&self.tile_type, self.rotation, self.coord)
    }
}

impl Part {
    /// Makers' own tiles in a part that came from outside the run (a code, a saved bot) are ordinary ones: they are not handed out that way.
    pub fn without_makers_own(mut self) -> Part {
        self.tiles.iter_mut().for_each(|t| t.makers = false);
        self
    }

    /// The tile covering `hex`: the one anchored there, or a multi-hex tile reaching over it.
    pub fn tile_index_at(&self, hex: HexCoord) -> Option<usize> {
        self.tiles.iter().position(|t| t.coord == hex).or_else(|| self.tiles.iter().position(|t| is_multi_hex(&t.tile_type) && t.cells().contains(&hex)))
    }

    /// Would a tile of `tile_type` turned `rotation` fit at `at`: every hex on the part and free (`ignore`: a tile index that may be in the way,
    /// the one being moved or turned)?
    pub fn fits(&self, tile_type: &str, rotation: u8, at: HexCoord, ignore: Option<usize>) -> bool {
        footprint_cells(tile_type, rotation, at).iter().all(|h| self.hexes.contains(h) && self.tile_index_at(*h).is_none_or(|i| Some(i) == ignore))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Build {
    pub name: String,
    pub parts: Vec<Part>,
}

impl Build {
    /// Every tile and part one rarity (or `bonus` rarities) higher, capped at Mythic: what the spicy difficulty tiers give enemies.
    pub fn with_rarity_bonus(&self, bonus: u8) -> Build {
        let mut b = self.clone();
        if bonus == 0 {
            return b;
        }
        for p in b.parts.iter_mut() {
            p.rarity = (p.rarity + bonus).min(4);
            for t in p.tiles.iter_mut() {
                t.rarity = (t.rarity + bonus).min(4);
            }
        }
        b
    }

    pub fn part(&self, slot: BodySlot) -> Option<&Part> {
        self.parts.iter().find(|p| p.slot == slot)
    }
    pub fn tile_count(&self) -> usize {
        self.parts.iter().map(|p| p.tiles.len()).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rarity_bonus_raises_every_tile_and_part_and_stops_at_mythic() {
        let mut t = Tile::fresh("Amplifier", 3);
        t.coord = HexCoord::new(0, 0);
        let mut m = Tile::fresh("Weapon Mount", 4);
        m.coord = HexCoord::new(1, 0);
        let b = Build {
            name: "x".into(),
            parts: vec![Part {
                slot: BodySlot::Torso,
                rarity: 1,
                name: "t".into(),
                hexes: vec![],
                fixed_sinks: vec![],
                tiles: vec![t, m],
                blocks: None,
                grown: None,
            }],
        };
        let s = b.with_rarity_bonus(1);
        assert_eq!((s.parts[0].rarity, s.parts[0].tiles[0].rarity, s.parts[0].tiles[1].rarity), (2, 4, 4), "capped at Mythic");
        assert_eq!(b.with_rarity_bonus(0), b, "no bonus, no change");
        assert_eq!(b.parts[0].tiles[0].rarity, 3, "the original is untouched");
    }
}
