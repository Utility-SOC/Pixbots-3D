//! Simple hex-grid loadouts for Carrier RTS vehicles (Tank, Gunship, Fighter-Bomber, and aquatic ships).
//!
//! Each vehicle type has a small dedicated hex grid with a Core Reactor at one end and a Weapon Mount at the other,
//! and none of them may use Nuclear (`10`) or Vortex (`4`) synergies.

use crate::model::{BodySlot, Build, Part, Tile};
use pixbots_core::hex::HexCoord;
use pixbots_sim::vehicle::VehicleKind;
use pixbots_sim::{DroneShot, WeaponKind, SYNERGIES};

/// Bot squad roles selectable in Carrier slot 1.
pub const SQUAD_ROLES: [&str; 10] = [
    "scout", "ranger", "pyro", "grunt", "knight", "warden", "assassin", "gunner", "support", "jammer",
];

/// Vehicle types selectable in the three land/air Carrier slots (slots 2-4).
pub const LAND_AIR_KINDS: [VehicleKind; 3] = [
    VehicleKind::Helicopter,
    VehicleKind::Bomber,
    VehicleKind::Tank,
];

/// Aquatic vehicle types selectable in Carrier slot 5.
pub const NAVAL_KINDS: [VehicleKind; 4] = [
    VehicleKind::Frigate,
    VehicleKind::Destroyer,
    VehicleKind::Cruiser,
    VehicleKind::Battleship,
];

/// Forbidden synergy indices on vehicle hex grids (4 = Vortex, 10 = Nuclear).
pub const FORBIDDEN_SYNERGIES: [u8; 2] = [4, 10];

/// Returns `true` if `syn` is allowed on a vehicle hex grid (Vortex and Nuclear are forbidden).
pub fn synergy_allowed(syn: Option<u8>) -> bool {
    !matches!(syn, Some(4) | Some(10))
}

/// Strip forbidden synergies (Vortex `4` and Nuclear `10`) from a vehicle loadout part.
pub fn sanitize_loadout(part: &mut Part) {
    for t in &mut part.tiles {
        if !synergy_allowed(t.syn) {
            t.syn = Some(6); // fall back to Explosive
        }
    }
}

/// Hex coordinates for a vehicle's simple config grid:
/// - **Tank**: 3x3 leg-style block (9 hexes)
/// - **Gunship (Helicopter)**: 7-hex cluster (center + 6 neighbors) + 2 in front + 1 behind (10 hexes)
/// - **Fighter-Bomber (Bomber)**: 5 hexes long
/// - **Aquatic ships**: 5 hexes (Frigate) or 7 hexes (Destroyer/Cruiser/Battleship) long
pub fn grid_hexes(kind: VehicleKind) -> Vec<HexCoord> {
    match kind {
        VehicleKind::Tank => (-1..=1)
            .flat_map(|r| (-1..=1).map(move |q| HexCoord::new(q, r)))
            .collect(),
        VehicleKind::Helicopter => {
            let mut hexes = vec![HexCoord::new(0, 0)];
            for d in 0..6 {
                hexes.push(HexCoord::new(0, 0).neighbor(d));
            }
            // Two in front (+q side) and one behind (-q side)
            hexes.push(HexCoord::new(2, 0));
            hexes.push(HexCoord::new(2, -1));
            hexes.push(HexCoord::new(-2, 0));
            hexes
        }
        VehicleKind::Bomber | VehicleKind::Frigate => {
            (-2..=2).map(|q| HexCoord::new(q, 0)).collect()
        }
        VehicleKind::Destroyer | VehicleKind::Cruiser | VehicleKind::Battleship => {
            (-3..=3).map(|q| HexCoord::new(q, 0)).collect()
        }
        VehicleKind::Carrier => (-2..=2).map(|q| HexCoord::new(q, 0)).collect(),
    }
}

/// Default working hex configuration for `kind`: Core Reactor at one end, Weapon Mount at the other,
/// with an Amplifier in between.
pub fn default_loadout(kind: VehicleKind) -> Part {
    let hexes = grid_hexes(kind);
    let (reactor_at, mount_at, amp_at, name) = match kind {
        VehicleKind::Tank => (HexCoord::new(-1, 0), HexCoord::new(1, 0), Some(HexCoord::new(0, 0)), "Tank"),
        VehicleKind::Helicopter => (HexCoord::new(-2, 0), HexCoord::new(2, 0), Some(HexCoord::new(0, 0)), "Gunship"),
        VehicleKind::Bomber => (HexCoord::new(-2, 0), HexCoord::new(2, 0), Some(HexCoord::new(0, 0)), "Fighter-Bomber"),
        VehicleKind::Frigate => (HexCoord::new(-2, 0), HexCoord::new(2, 0), Some(HexCoord::new(0, 0)), "Frigate"),
        VehicleKind::Destroyer => (HexCoord::new(-3, 0), HexCoord::new(3, 0), Some(HexCoord::new(0, 0)), "Destroyer"),
        VehicleKind::Cruiser => (HexCoord::new(-3, 0), HexCoord::new(3, 0), Some(HexCoord::new(0, 0)), "Cruiser"),
        VehicleKind::Battleship => (HexCoord::new(-3, 0), HexCoord::new(3, 0), Some(HexCoord::new(0, 0)), "Battleship"),
        VehicleKind::Carrier => (HexCoord::new(-2, 0), HexCoord::new(2, 0), Some(HexCoord::new(0, 0)), "Carrier"),
    };
    let mut core = Tile::fresh("Core Reactor", 1);
    core.coord = reactor_at;
    core.faces = vec![0];
    core.is_fixed = true;
    let mut mount = Tile::fresh("Weapon Mount", 1);
    mount.coord = mount_at;
    let mut tiles = vec![core, mount];
    if let Some(a) = amp_at {
        let mut amp = Tile::fresh("Amplifier", 1);
        amp.coord = a;
        tiles.push(amp);
    }
    Part {
        slot: BodySlot::Torso,
        rarity: 1,
        name: name.into(),
        hexes,
        fixed_sinks: vec![reactor_at],
        tiles,
        blocks: None,
    }
}

/// Evaluate a vehicle's hex-grid loadout into a `DroneShot` (without Nuclear or Vortex).
pub fn vehicle_shot(loadout: &Part) -> Option<DroneShot> {
    let mut field = loadout.clone();
    field.slot = BodySlot::Torso;
    sanitize_loadout(&mut field);
    let b = Build { name: "vehicle".into(), parts: vec![field] };
    let flow = crate::flow::simulate_build(&b);
    let shots = crate::shots::previews(&b, &flow);
    let best = shots.iter().max_by(|a, c| a.damage.partial_cmp(&c.damage).unwrap_or(std::cmp::Ordering::Equal))?;
    let rate = shots.iter().map(|p| p.rate).fold(0.0f32, f32::max).max(0.1);
    let kind = match best.kind {
        WeaponKind::Nuclear => WeaponKind::Explosive,
        WeaponKind::Vortex => WeaponKind::Kinetic,
        other => other,
    };
    let elem = if best.elem == 4 || best.elem == 10 { 6 } else { best.elem };
    let mut mix: [u8; SYNERGIES] = best.mix;
    mix[4] = 0;
    if SYNERGIES > 10 {
        mix[10] = 0;
    }
    Some(DroneShot {
        damage: shots.iter().map(|p| p.damage).sum::<f32>(),
        interval: 1.0 / rate,
        kind,
        elem,
        mix,
    })
}

/// One configurable Carrier vehicle slot.
#[derive(Clone, Debug, PartialEq)]
pub struct VehicleSlot {
    pub kind: VehicleKind,
    pub loadout: Part,
}

impl VehicleSlot {
    pub fn new(kind: VehicleKind) -> Self {
        Self { kind, loadout: default_loadout(kind) }
    }

    pub fn set_kind(&mut self, kind: VehicleKind) {
        if self.kind != kind {
            self.kind = kind;
            self.loadout = default_loadout(kind);
        }
    }
}

/// Full 5-slot Carrier RTS setup:
/// - Slot 0: Bot Squad role index into `SQUAD_ROLES`
/// - Slots 1..=3: Three configurable land/air vehicle slots (`Helicopter`, `Bomber`, `Tank`)
/// - Slot 4: One configurable aquatic unit slot (`Frigate`, `Destroyer`, `Cruiser`, `Battleship`)
#[derive(Clone, Debug, PartialEq)]
pub struct CarrierConfig {
    pub squad_role: usize,
    pub land_air: [VehicleSlot; 3],
    pub naval: VehicleSlot,
}

impl Default for CarrierConfig {
    fn default() -> Self {
        Self {
            squad_role: 0,
            land_air: [
                VehicleSlot::new(VehicleKind::Helicopter),
                VehicleSlot::new(VehicleKind::Bomber),
                VehicleSlot::new(VehicleKind::Tank),
            ],
            naval: VehicleSlot::new(VehicleKind::Frigate),
        }
    }
}

impl CarrierConfig {
    pub fn squad_role_name(&self) -> &'static str {
        SQUAD_ROLES[self.squad_role % SQUAD_ROLES.len()]
    }

    pub fn vehicle_slot(&self, slot: usize) -> Option<&VehicleSlot> {
        match slot {
            1..=3 => Some(&self.land_air[slot - 1]),
            4 => Some(&self.naval),
            _ => None,
        }
    }

    pub fn vehicle_slot_mut(&mut self, slot: usize) -> Option<&mut VehicleSlot> {
        match slot {
            1..=3 => Some(&mut self.land_air[slot - 1]),
            4 => Some(&mut self.naval),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vehicle_grids_match_requested_shapes_and_defaults_fire() {
        assert_eq!(grid_hexes(VehicleKind::Tank).len(), 9, "tank gets a 3x3 block like a leg");
        assert_eq!(grid_hexes(VehicleKind::Helicopter).len(), 10, "gunship gets 7-cluster + 2 front + 1 behind");
        assert_eq!(grid_hexes(VehicleKind::Bomber).len(), 5, "fighter-bomber is 5 hexes long");
        for kind in [VehicleKind::Tank, VehicleKind::Helicopter, VehicleKind::Bomber, VehicleKind::Frigate, VehicleKind::Battleship] {
            let p = default_loadout(kind);
            let s = vehicle_shot(&p).expect("default loadout produces a valid shot");
            assert!(s.damage > 0.0);
            assert!(!matches!(s.kind, WeaponKind::Nuclear | WeaponKind::Vortex));
        }
    }

    #[test]
    fn vehicle_loadout_forbids_nuclear_and_vortex() {
        let mut p = default_loadout(VehicleKind::Helicopter);
        let mut inf = Tile::fresh("Elemental Infuser", 4);
        inf.coord = HexCoord::new(1, 0);
        inf.syn = Some(4); // Vortex
        p.tiles.push(inf);
        let s = vehicle_shot(&p).unwrap();
        assert_ne!(s.kind, WeaponKind::Vortex, "vortex is forbidden on vehicles");
        assert_ne!(s.kind, WeaponKind::Nuclear, "nuclear is forbidden on vehicles");
        assert_eq!(s.mix[4], 0);
    }
}
