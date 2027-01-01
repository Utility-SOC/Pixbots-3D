//! The garage editor's rules, with no GL and no UI: place a tile from the inventory onto a hex, take it back, move it, turn it, set its faces and
//! element, undo and redo, and ask what the energy does (`flow`). Every edit is a plain function over a `Build`, so the same rules can run in tests,
//! in the garage, and later in the enemy builder.
//!
//! Rules kept from G:
//! - a tile sits on a hex of the part (`Part::hexes`), one tile per hex; fixed tiles (the arm and leg links the chassis comes with) are not movable
//! - links and returns are plumbing: they only go on a fixed sink hex of the part
//! - a Core Reactor or Microcore has a face count by rarity (`flow::max_faces`); a Splitter too; setting one more face than allowed drops the oldest
//! - rotation applies to Reflectors and Directional Conduits (one step = 60 degrees), and turns the face set of cores, splitters and routers

use crate::flow::{self, BuildFlow};
use crate::model::{BodySlot, Build, Part, Tile};
use pixbots_core::hex::HexCoord;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditError {
    NoSuchPart,
    /// The hex is not part of this component's shape.
    OffPart,
    Occupied,
    Empty,
    /// The chassis' own plumbing cannot be lifted.
    Fixed,
    /// Links and returns go on a fixed sink hex.
    NeedsSink,
    NothingToTurn,
    NoElement,
    NoFaces,
    /// The tile is not a weapon mount.
    NoPattern,
    /// A mount needs an Accumulator beside it before it can charge.
    NoAccumulator,
    /// A weapon is always in at least one fire group.
    LastGroup,
    /// The tile is already at the top level.
    MaxLevel,
    /// A three-hex tile (Lance Mount, Orbiting Array) has no way round that fits there.
    NoRoom,
    /// The change would take the bot over its point budget (masochism's ON A BUDGET).
    OverBudget,
    /// A Mythic part cannot be raised.
    TopRarity,
    /// A new hex must touch the part, and there must be one left to lay.
    NotOnEdge,
}

impl EditError {
    /// A short sentence for the garage's message line.
    pub fn say(&self) -> &'static str {
        match self {
            EditError::NoSuchPart => "no such part",
            EditError::OffPart => "that hex is not part of this component",
            EditError::Occupied => "that hex already holds a tile",
            EditError::Empty => "nothing there",
            EditError::Fixed => "that tile is part of the chassis",
            EditError::NeedsSink => "links go on the chassis' link hexes",
            EditError::NothingToTurn => "this tile has nothing to turn",
            EditError::NoElement => "this tile has no element setting",
            EditError::NoFaces => "this tile has no faces to set",
            EditError::NoPattern => "this tile is not a weapon mount",
            EditError::NoAccumulator => "put an Accumulator beside the mount to let it charge",
            EditError::LastGroup => "a weapon stays in at least one fire group: add it to another first",
            EditError::MaxLevel => "that tile is at its top level",
            EditError::NoRoom => "it takes three hexes: there is no way round that fits there",
            EditError::OverBudget => "over the point budget (ON A BUDGET): the budget grows with the waves",
            EditError::TopRarity => "that part is already mythic",
            EditError::NotOnEdge => "a new hex goes on a free cell beside the part",
        }
    }
}

/// Where a link tile points, from its name (G's `ComponentLinkTile.target_slot`). `None` for plumbing that points nowhere (Energy Intake, Accessory Return).
pub fn link_target(tile_type: &str) -> Option<BodySlot> {
    Some(match tile_type {
        "Left Arm Link" => BodySlot::LeftArm,
        "Right Arm Link" => BodySlot::RightArm,
        "Left Leg Link" => BodySlot::LeftLeg,
        "Right Leg Link" => BodySlot::RightLeg,
        "Head Link" => BodySlot::Head,
        "Backpack Link" => BodySlot::Backpack,
        "Torso Return" => BodySlot::Torso,
        _ => return None,
    })
}

#[derive(Clone, Debug)]
pub struct Editor {
    pub build: Build,
    /// The point budget (masochism's ON A BUDGET, `budget.rs`): a change that raises the bot's points past it is refused. None: no limit.
    pub budget: Option<u32>,
    undo: Vec<Vec<(BodySlot, Part)>>,
    redo: Vec<Vec<(BodySlot, Part)>>,
}

impl Editor {
    pub fn new(build: Build) -> Self {
        Self { build, budget: None, undo: Vec::new(), redo: Vec::new() }
    }

    /// How many changes are on the undo list (a lesson counts the garage's edits by it).
    pub fn edits(&self) -> usize {
        self.undo.len()
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// The whole part (its shape too, so swapping a part can be undone), not just its tiles.
    fn snapshot(&self, slots: &[BodySlot]) -> Vec<(BodySlot, Part)> {
        slots.iter().filter_map(|s| self.build.part(*s).map(|p| (*s, p.clone()))).collect()
    }

    fn restore(&mut self, snap: Vec<(BodySlot, Part)>) -> Vec<(BodySlot, Part)> {
        let before = self.snapshot(&snap.iter().map(|(s, _)| *s).collect::<Vec<_>>());
        for (slot, part) in snap {
            if let Some(p) = self.build.parts.iter_mut().find(|p| p.slot == slot) {
                *p = part;
            }
        }
        before
    }

    /// Run an edit that touches `slots`; on success it becomes one undo step, on failure nothing changes.
    fn edit<T>(&mut self, slots: &[BodySlot], f: impl FnOnce(&mut Build) -> Result<T, EditError>) -> Result<T, EditError> {
        let before = self.snapshot(slots);
        let was = self.budget.map(|_| crate::budget::points(&self.build));
        let mut r = f(&mut self.build);
        // over budget: refused, unless it does not add points (lifting or rearranging a bot that is already over stays possible)
        if let (Some(cap), Some(was), true) = (self.budget, was, r.is_ok()) {
            let now = crate::budget::points(&self.build);
            if now > cap && now > was {
                r = Err(EditError::OverBudget);
            }
        }
        if r.is_ok() {
            self.undo.push(before);
            self.redo.clear();
            if self.undo.len() > 200 {
                self.undo.remove(0);
            }
        } else {
            self.restore(before);
        }
        r
    }

    pub fn undo(&mut self) -> bool {
        let Some(s) = self.undo.pop() else { return false };
        let redo = self.restore(s);
        self.redo.push(redo);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(s) = self.redo.pop() else { return false };
        let undo = self.restore(s);
        self.undo.push(undo);
        true
    }

    /// Do `f` to the part in `slot` for good: in every undo and redo step that holds the same part too, so none of them takes it back.
    fn for_good<T>(&mut self, slot: BodySlot, f: impl Fn(&mut Part) -> Option<T>) -> Option<T> {
        let p = self.build.parts.iter_mut().find(|p| p.slot == slot)?;
        let was = p.clone();
        let r = f(p)?;
        for (_, old) in self.undo.iter_mut().chain(self.redo.iter_mut()).flatten().filter(|(_, o)| o.same_as(&was)) {
            let _ = f(old);
        }
        Some(r)
    }

    /// Raise the part in `slot` one rarity, for good (`grow.rs`). Returns how many hexes there are to lay for it.
    pub fn raise_part(&mut self, slot: BodySlot) -> Result<u8, EditError> {
        self.build.part(slot).ok_or(EditError::NoSuchPart)?;
        self.for_good(slot, Part::raise).ok_or(EditError::TopRarity)
    }

    /// Lay one of those hexes, for good.
    pub fn lay_hex(&mut self, slot: BodySlot, hex: HexCoord) -> Result<(), EditError> {
        self.for_good(slot, |p| p.lay_hex(hex).then_some(())).ok_or(EditError::NotOnEdge)
    }

    /// Put `tile` on `hex` of `slot`. The tile keeps the faces, rotation and element it was made with.
    pub fn place(&mut self, slot: BodySlot, hex: HexCoord, mut tile: Tile) -> Result<(), EditError> {
        self.edit(&[slot], |b| {
            let part = b.parts.iter_mut().find(|p| p.slot == slot).ok_or(EditError::NoSuchPart)?;
            if !part.hexes.contains(&hex) {
                return Err(EditError::OffPart);
            }
            if part.tile_index_at(hex).is_some() {
                return Err(EditError::Occupied);
            }
            if flow::is_link(&tile.tile_type) && !part.fixed_sinks.contains(&hex) {
                return Err(EditError::NeedsSink);
            }
            if crate::model::is_multi_hex(&tile.tile_type) {
                // a three-hex tile takes the first turn from its own that fits
                let r = (0..6).map(|k| (tile.rotation + k) % 6).find(|r| part.fits(&tile.tile_type, *r, hex, None)).ok_or(EditError::NoRoom)?;
                tile.rotation = r;
            }
            tile.coord = hex;
            tile.target_slot = link_target(&tile.tile_type).map(|s| s as u8);
            tile.is_fixed = false;
            part.tiles.push(tile);
            Ok(())
        })
    }

    /// Lift the tile on `hex` and hand it back (for the inventory).
    pub fn remove(&mut self, slot: BodySlot, hex: HexCoord) -> Result<Tile, EditError> {
        self.edit(&[slot], |b| {
            let part = b.parts.iter_mut().find(|p| p.slot == slot).ok_or(EditError::NoSuchPart)?;
            let i = part.tile_index_at(hex).ok_or(EditError::Empty)?;
            if part.tiles[i].is_fixed {
                return Err(EditError::Fixed);
            }
            Ok(part.tiles.remove(i))
        })
    }

    /// Move a tile to an empty hex of the same part.
    pub fn move_tile(&mut self, slot: BodySlot, from: HexCoord, to: HexCoord) -> Result<(), EditError> {
        self.edit(&[slot], |b| {
            let part = b.parts.iter_mut().find(|p| p.slot == slot).ok_or(EditError::NoSuchPart)?;
            if !part.hexes.contains(&to) {
                return Err(EditError::OffPart);
            }
            let i = part.tile_index_at(from).ok_or(EditError::Empty)?;
            if part.tile_index_at(to).is_some_and(|j| j != i) {
                return Err(EditError::Occupied);
            }
            if part.tiles[i].is_fixed {
                return Err(EditError::Fixed);
            }
            if crate::model::is_multi_hex(&part.tiles[i].tile_type) {
                let t = &part.tiles[i];
                let r = (0..6).map(|k| (t.rotation + k) % 6).find(|r| part.fits(&t.tile_type, *r, to, Some(i))).ok_or(EditError::NoRoom)?;
                part.tiles[i].rotation = r;
            }
            if flow::is_link(&part.tiles[i].tile_type) && !part.fixed_sinks.contains(&to) {
                return Err(EditError::NeedsSink);
            }
            part.tiles[i].coord = to;
            Ok(())
        })
    }

    /// Temporarily lift a link tile from `slot` (without recording an undo step) so the garage can hold it in hand until placed or returned.
    pub fn lift_link(&mut self, slot: BodySlot, hex: HexCoord) -> Result<Tile, EditError> {
        let part = self.build.parts.iter_mut().find(|p| p.slot == slot).ok_or(EditError::NoSuchPart)?;
        let i = part.tile_index_at(hex).ok_or(EditError::Empty)?;
        if !flow::is_link(&part.tiles[i].tile_type) {
            return Err(EditError::Fixed);
        }
        Ok(part.tiles.remove(i))
    }

    /// Put a previously lifted link tile back at its `tile.coord` (no undo step).
    pub fn restore_link(&mut self, slot: BodySlot, tile: Tile) {
        if let Some(part) = self.build.parts.iter_mut().find(|p| p.slot == slot) {
            if part.tile_index_at(tile.coord).is_none() {
                part.tiles.push(tile);
            }
        }
    }

    /// Move a link tile from `from` to an empty hex `to` on `slot` as a single undoable step, updating `fixed_sinks` if present.
    pub fn move_link(&mut self, slot: BodySlot, from: HexCoord, to: HexCoord) -> Result<(), EditError> {
        self.edit(&[slot], |b| {
            let part = b.parts.iter_mut().find(|p| p.slot == slot).ok_or(EditError::NoSuchPart)?;
            if !part.hexes.contains(&to) {
                return Err(EditError::OffPart);
            }
            let i = part.tile_index_at(from).ok_or(EditError::Empty)?;
            if !flow::is_link(&part.tiles[i].tile_type) {
                return Err(EditError::Fixed);
            }
            if part.tile_index_at(to).is_some_and(|j| j != i) {
                return Err(EditError::Occupied);
            }
            part.tiles[i].coord = to;
            if let Some(s) = part.fixed_sinks.iter_mut().find(|s| **s == from) {
                *s = to;
            }
            Ok(())
        })
    }

    /// Turn the tile one step (60 degrees clockwise): the rotation of a reflector or conduit, or every face of a core, splitter or router.
    pub fn rotate(&mut self, slot: BodySlot, hex: HexCoord) -> Result<(), EditError> {
        self.edit(&[slot], |b| {
            let part = b.parts.iter().find(|p| p.slot == slot).ok_or(EditError::NoSuchPart)?;
            if let Some(i) = part.tile_index_at(hex).filter(|i| crate::model::is_multi_hex(&part.tiles[*i].tile_type)) {
                // a three-hex tile turns about its anchor to the next way round that fits
                let t = &part.tiles[i];
                let r = (1..6).map(|k| (t.rotation + k) % 6).find(|r| part.fits(&t.tile_type, *r, t.coord, Some(i))).ok_or(EditError::NoRoom)?;
                let part = b.parts.iter_mut().find(|p| p.slot == slot).ok_or(EditError::NoSuchPart)?;
                part.tiles[i].rotation = r;
                return Ok(());
            }
            let t = tile_mut(b, slot, hex)?;
            if flow::takes_rotation(&t.tile_type) {
                t.rotation = (t.rotation + 1) % 6;
                Ok(())
            } else if !t.faces.is_empty() {
                for f in t.faces.iter_mut() {
                    *f = (*f + 1) % 6;
                }
                Ok(())
            } else {
                Err(EditError::NothingToTurn)
            }
        })
    }

    /// Raise a tile one level (its power grows 10% of base per level; the caller charges the scrap). Returns the new level.
    pub fn upgrade(&mut self, slot: BodySlot, hex: HexCoord, max_level: u8) -> Result<u8, EditError> {
        let mut now = 0;
        self.edit(&[slot], |b| {
            let t = tile_mut(b, slot, hex)?;
            if t.level.max(1) >= max_level {
                return Err(EditError::MaxLevel);
            }
            t.level = t.level.max(1) + 1;
            now = t.level;
            Ok(())
        })?;
        self.forget_history();
        Ok(now)
    }

    /// Raise a tile one rarity, keeping its level (the caller charges the scrap). Returns the new rarity.
    pub fn promote(&mut self, slot: BodySlot, hex: HexCoord) -> Result<u8, EditError> {
        let mut now = 0;
        self.edit(&[slot], |b| {
            let t = tile_mut(b, slot, hex)?;
            if t.rarity >= 4 {
                return Err(EditError::MaxLevel);
            }
            t.rarity += 1;
            now = t.rarity;
            Ok(())
        })?;
        self.forget_history();
        Ok(now)
    }

    /// Something was paid for: undo must not take it back (the scrap would not come with it).
    fn forget_history(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }

    /// Raise several tiles of one part a level each, as one undo step. Tiles already at `max_level` are skipped; returns how many were raised.
    pub fn upgrade_batch(&mut self, slot: BodySlot, hexes: &[HexCoord], max_level: u8) -> Result<usize, EditError> {
        let mut n = 0;
        self.edit(&[slot], |b| {
            for h in hexes {
                let t = tile_mut(b, slot, *h)?;
                if t.level.max(1) < max_level {
                    t.level = t.level.max(1) + 1;
                    n += 1;
                }
            }
            if n == 0 {
                return Err(EditError::MaxLevel);
            }
            Ok(())
        })?;
        self.forget_history();
        Ok(n)
    }

    /// Switch an output face on or off. Past the tile's face limit the oldest face drops (G's rule); the last face cannot be switched off.
    pub fn toggle_face(&mut self, slot: BodySlot, hex: HexCoord, dir: u8) -> Result<(), EditError> {
        self.edit(&[slot], |b| {
            let t = tile_mut(b, slot, hex)?;
            let limit = flow::max_faces(&t.tile_type, t.rarity);
            if limit == 0 && !flow::is_link(&t.tile_type) {
                return Err(EditError::NoFaces);
            }
            let limit = if limit == 0 { 3 } else { limit };
            let dir = dir % 6;
            if t.faces.contains(&dir) {
                if t.faces.len() > 1 {
                    t.faces.retain(|f| *f != dir);
                }
            } else {
                if t.faces.len() >= limit {
                    t.faces.remove(0);
                }
                t.faces.push(dir);
            }
            Ok(())
        })
    }

    /// Step the tile's element to the next of G's ten.
    pub fn cycle_element(&mut self, slot: BodySlot, hex: HexCoord) -> Result<u8, EditError> {
        self.edit(&[slot], |b| {
            let t = tile_mut(b, slot, hex)?;
            if flow::element_label(&t.tile_type).is_none() {
                return Err(EditError::NoElement);
            }
            let next = (t.syn.unwrap_or(0) + 1) % flow::element_count(&t.tile_type);
            t.syn = Some(next);
            Ok(next)
        })
    }

    /// Set the tile's element (or a Drone Bay's class) outright: any of `flow::element_count`.
    pub fn set_element(&mut self, slot: BodySlot, hex: HexCoord, syn: u8) -> Result<u8, EditError> {
        self.edit(&[slot], |b| {
            let t = tile_mut(b, slot, hex)?;
            if flow::element_label(&t.tile_type).is_none() {
                return Err(EditError::NoElement);
            }
            let n = flow::element_count(&t.tile_type);
            let mut to = syn % n;
            // below Legendary, nuclear is skipped (on to the next element)
            if to as usize == crate::shots::NUCLEAR && !flow::nuclear_allowed(t.rarity) {
                to = (to + 1) % n;
            }
            t.syn = Some(to);
            Ok(to)
        })
    }

    /// Step a weapon mount's firing pattern (normal, shotgun, radial burst, beam, mortar). Only a Mythic mount may leave normal.
    pub fn cycle_pattern(&mut self, slot: BodySlot, hex: HexCoord) -> Result<u8, EditError> {
        self.edit(&[slot], |b| {
            let t = tile_mut(b, slot, hex)?;
            if t.tile_type != "Weapon Mount" {
                return Err(EditError::NoPattern);
            }
            t.pattern = (t.pattern + 1) % pixbots_sim::PATTERN_COUNT as u8;
            Ok(t.pattern)
        })
    }

    /// Set a weapon mount's firing pattern outright (any rarity: 2026-11-25, your request). 0 to 4, see `FirePattern`.
    pub fn set_pattern(&mut self, slot: BodySlot, hex: HexCoord, pattern: u8) -> Result<u8, EditError> {
        self.edit(&[slot], |b| {
            let t = tile_mut(b, slot, hex)?;
            if t.tile_type != "Weapon Mount" {
                return Err(EditError::NoPattern);
            }
            t.pattern = pattern % pixbots_sim::PATTERN_COUNT as u8;
            Ok(t.pattern)
        })
    }

    /// Set a tile's mode: a Missile Rack's warhead (0 seeking, 1 area); a Mythic Chopper's split (0..3: 2, 4, 8 or 16 shots, G's quanta); a
    /// Mythic Actuator's ramming style (0 velocity, 1 ember, 2 balanced, G's schools). Wraps round.
    pub fn set_mode(&mut self, slot: BodySlot, hex: HexCoord, mode: u8) -> Result<u8, EditError> {
        self.edit(&[slot], |b| {
            let t = tile_mut(b, slot, hex)?;
            let n = mode_count(t);
            if n == 0 {
                return Err(EditError::NoPattern);
            }
            t.mode = mode % n;
            Ok(t.mode)
        })
    }

    /// Set a weapon's charge to one of the values it may take now (`shots::charge_options`).
    pub fn set_charge(&mut self, slot: BodySlot, hex: HexCoord, charge: u16) -> Result<u16, EditError> {
        self.edit(&[slot], |b| {
            let part = b.parts.iter().find(|p| p.slot == slot).ok_or(EditError::NoSuchPart)?;
            let t = part.tiles.iter().find(|t| t.coord == hex).ok_or(EditError::Empty)?;
            if !matches!(t.tile_type.as_str(), "Weapon Mount" | "Missile Rack") {
                return Err(EditError::NoPattern);
            }
            let options = crate::shots::charge_options(part, t);
            if options.len() < 2 {
                return Err(EditError::NoAccumulator);
            }
            let to = options.iter().copied().filter(|c| *c <= charge).max().unwrap_or(1);
            tile_mut(b, slot, hex)?.charge = to;
            Ok(to)
        })
    }

    /// Set a weapon's absolute heading in 15 degree steps (any number is taken modulo 24), or `None` to go back to the entry face's own aim.
    pub fn set_heading(&mut self, slot: BodySlot, hex: HexCoord, heading: Option<u8>) -> Result<Option<u8>, EditError> {
        self.edit(&[slot], |b| {
            let t = tile_mut(b, slot, hex)?;
            if !matches!(t.tile_type.as_str(), "Weapon Mount" | "Missile Rack") {
                return Err(EditError::NoPattern);
            }
            t.heading = heading.map(|h| h % 24);
            Ok(t.heading)
        })
    }

    /// Set a weapon mount's aim offset outright, in 60 degree steps (0 to 5; any number is taken modulo 6).
    pub fn set_aim(&mut self, slot: BodySlot, hex: HexCoord, aim: u8) -> Result<u8, EditError> {
        self.edit(&[slot], |b| {
            let t = tile_mut(b, slot, hex)?;
            if !matches!(t.tile_type.as_str(), "Weapon Mount" | "Missile Rack") {
                return Err(EditError::NoPattern);
            }
            t.aim = aim % 6;
            Ok(t.aim)
        })
    }

    /// Step a weapon mount's aim offset round the six 60 degree steps (every mount has it).
    pub fn cycle_aim(&mut self, slot: BodySlot, hex: HexCoord) -> Result<u8, EditError> {
        self.edit(&[slot], |b| {
            let t = tile_mut(b, slot, hex)?;
            if !matches!(t.tile_type.as_str(), "Weapon Mount" | "Missile Rack") {
                return Err(EditError::NoPattern);
            }
            t.aim = (t.aim + 1) % 6;
            Ok(t.aim)
        })
    }

    /// Put `part` in the place of the part in its own slot (one undo step). Returns the tiles that were on the old part, except the chassis' own plumbing,
    /// so the caller can give them back to the haul and nothing is lost.
    pub fn replace_part(&mut self, part: Part) -> Result<Vec<Tile>, EditError> {
        let slot = part.slot;
        self.edit(&[slot], |b| {
            let i = b.parts.iter().position(|p| p.slot == slot).ok_or(EditError::NoSuchPart)?;
            let old = std::mem::replace(&mut b.parts[i], part);
            Ok(old.tiles.into_iter().filter(|t| !t.is_fixed && !flow::is_link(&t.tile_type) && t.tile_type != "Energy Intake").collect())
        })
    }

    /// Step a weapon mount's charge through what its Accumulators allow (1, 2, 4, 8, 16, 64), and round to 1 again.
    pub fn cycle_charge(&mut self, slot: BodySlot, hex: HexCoord) -> Result<u16, EditError> {
        self.edit(&[slot], |b| {
            let part = b.parts.iter().find(|p| p.slot == slot).ok_or(EditError::NoSuchPart)?;
            let t = part.tiles.iter().find(|t| t.coord == hex).ok_or(EditError::Empty)?;
            if !matches!(t.tile_type.as_str(), "Weapon Mount" | "Missile Rack") {
                return Err(EditError::NoPattern);
            }
            let options = crate::shots::charge_options(part, t);
            if options.len() < 2 {
                return Err(EditError::NoAccumulator);
            }
            let now = crate::shots::effective_charge(part, t);
            let next = options[(options.iter().position(|o| *o == now).unwrap_or(0) + 1) % options.len()];
            tile_mut(b, slot, hex)?.charge = next;
            Ok(next)
        })
    }

    /// Add a weapon mount to fire group `group` (0 to 5), or take it out if it is already there. A mount is always in at least one group: the last one cannot be
    /// taken away. Returns whether it is now in the group.
    pub fn toggle_group(&mut self, slot: BodySlot, hex: HexCoord, group: u8) -> Result<bool, EditError> {
        self.edit(&[slot], |b| {
            let t = tile_mut(b, slot, hex)?;
            if !matches!(t.tile_type.as_str(), "Weapon Mount" | "Missile Rack") || group >= 6 {
                return Err(EditError::NoPattern);
            }
            let bit = 1u8 << group;
            if t.groups & bit != 0 && t.groups.count_ones() == 1 {
                return Err(EditError::LastGroup);
            }
            t.groups ^= bit;
            Ok(t.groups & bit != 0)
        })
    }

    /// Move a weapon mount to the next fire group on its own (group 1 to 6, then round): it leaves the groups it was in. Returns the group index.
    pub fn cycle_group(&mut self, slot: BodySlot, hex: HexCoord) -> Result<u8, EditError> {
        self.edit(&[slot], |b| {
            let t = tile_mut(b, slot, hex)?;
            if !matches!(t.tile_type.as_str(), "Weapon Mount" | "Missile Rack") {
                return Err(EditError::NoPattern);
            }
            let now = (t.groups.max(1).trailing_zeros() as u8 + 1) % 6;
            t.groups = 1 << now;
            Ok(now)
        })
    }

    /// Put every other weapon mount of this mount's part in the same fire groups as it. Returns how many moved.
    pub fn group_part_like(&mut self, slot: BodySlot, hex: HexCoord) -> Result<usize, EditError> {
        self.edit(&[slot], |b| {
            let mask = {
                let t = tile_mut(b, slot, hex)?;
                if !matches!(t.tile_type.as_str(), "Weapon Mount" | "Missile Rack") {
                    return Err(EditError::NoPattern);
                }
                t.groups
            };
            let part = b.parts.iter_mut().find(|p| p.slot == slot).ok_or(EditError::NoSuchPart)?;
            let mut n = 0;
            for t in part.tiles.iter_mut().filter(|t| matches!(t.tile_type.as_str(), "Weapon Mount" | "Missile Rack") && t.coord != hex) {
                if t.groups != mask {
                    t.groups = mask;
                    n += 1;
                }
            }
            Ok(n)
        })
    }

    /// Put a weapon mount in exactly the groups of `mask`.
    pub fn set_groups(&mut self, slot: BodySlot, hex: HexCoord, mask: u8) -> Result<(), EditError> {
        self.edit(&[slot], |b| {
            let t = tile_mut(b, slot, hex)?;
            if !matches!(t.tile_type.as_str(), "Weapon Mount" | "Missile Rack") {
                return Err(EditError::NoPattern);
            }
            t.groups = (mask & 0b11_1111).max(1);
            Ok(())
        })
    }

    /// Replace a part's tiles wholesale (the auto-fill's result) as one undo step. Fixed tiles must all still be there.
    pub fn set_tiles(&mut self, slot: BodySlot, tiles: Vec<Tile>) -> Result<(), EditError> {
        self.edit(&[slot], |b| {
            let part = b.parts.iter_mut().find(|p| p.slot == slot).ok_or(EditError::NoSuchPart)?;
            if part.tiles.iter().filter(|t| t.is_fixed).any(|f| !tiles.iter().any(|t| t.coord == f.coord && t.tile_type == f.tile_type)) {
                return Err(EditError::Fixed);
            }
            if tiles.iter().any(|t| !part.hexes.contains(&t.coord)) {
                return Err(EditError::OffPart);
            }
            part.tiles = tiles;
            Ok(())
        })
    }

    /// Write an edited drone field back into the Drone Bay on `hex` (one undo step: undoing it brings the old field back).
    pub fn set_loadout(&mut self, slot: BodySlot, hex: HexCoord, field: crate::model::Part) -> Result<(), EditError> {
        self.edit(&[slot], |b| {
            let t = tile_mut(b, slot, hex)?;
            if t.tile_type != "Drone Bay" {
                return Err(EditError::NoSuchPart);
            }
            t.loadout = Some(Box::new(field));
            Ok(())
        })
    }

    /// The energy flow of the build as it stands.
    pub fn flow(&self) -> BuildFlow {
        flow::simulate_build(&self.build)
    }
}

/// How many modes a tile has (0: none).
pub fn mode_count(t: &Tile) -> u8 {
    match t.tile_type.as_str() {
        "Missile Rack" => 2,
        "Chopper" if t.rarity >= 4 => 4,
        "Actuator" if t.rarity >= 4 => 3,
        "Elemental Infuser" if t.rarity >= 4 => 5,
        "Resonator" if t.rarity >= 4 => 6,
        "Directional Conduit" => 2,
        _ => 0,
    }
}

fn tile_mut(b: &mut Build, slot: BodySlot, hex: HexCoord) -> Result<&mut Tile, EditError> {
    let part = b.parts.iter_mut().find(|p| p.slot == slot).ok_or(EditError::NoSuchPart)?;
    let i = part.tile_index_at(hex).ok_or(EditError::Empty)?;
    Ok(&mut part.tiles[i])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nuclear_comes_only_from_a_legendary_or_mythic_tile() {
        use crate::model::Part;
        for (rarity, nuclear) in [(2u8, false), (3, true), (4, true)] {
            let mut core = Tile::fresh("Core Reactor", rarity);
            core.coord = HexCoord::new(0, 0);
            let part = Part {
                slot: BodySlot::Torso,
                rarity: 3,
                name: "t".into(),
                hexes: vec![HexCoord::new(0, 0)],
                fixed_sinks: vec![],
                tiles: vec![core],
                blocks: None,
                grown: None,
            };
            let mut ed = Editor::new(Build { name: "b".into(), parts: vec![part] });
            let got = ed.set_element(BodySlot::Torso, HexCoord::new(0, 0), crate::shots::NUCLEAR as u8).unwrap();
            assert_eq!(got as usize == crate::shots::NUCLEAR, nuclear, "rarity {rarity}");
        }
    }

    #[test]
    fn three_hex_tiles_take_three_hexes_turn_to_fit_and_lift_from_any_of_them() {
        use crate::model::Part;
        // a strip two rows deep, five long
        let hexes: Vec<HexCoord> = (0..5).flat_map(|q| [HexCoord::new(q, 0), HexCoord::new(q, 1)]).collect();
        let part = Part { slot: BodySlot::Torso, rarity: 3, name: "t".into(), hexes, fixed_sinks: vec![], tiles: vec![], blocks: None, grown: None };
        let mut ed = Editor::new(Build { name: "b".into(), parts: vec![part] });
        let mut lance = Tile::fresh("Lance Mount", 2);
        lance.rotation = 0;
        ed.place(BodySlot::Torso, HexCoord::new(0, 0), lance).unwrap();
        let p = ed.build.part(BodySlot::Torso).unwrap();
        assert_eq!(p.tiles[0].cells(), vec![HexCoord::new(0, 0), HexCoord::new(1, 0), HexCoord::new(2, 0)], "a line of three");
        assert_eq!(ed.place(BodySlot::Torso, HexCoord::new(2, 0), Tile::fresh("Amplifier", 0)), Err(EditError::Occupied), "its far hex is taken");
        // an Orbiting Array is a cluster: at the end of the strip only a turn that stays on it fits
        ed.place(BodySlot::Torso, HexCoord::new(4, 0), Tile::fresh("Orbiting Array", 2)).unwrap();
        let p = ed.build.part(BodySlot::Torso).unwrap();
        let orb = p.tiles.iter().find(|t| t.tile_type == "Orbiting Array").unwrap();
        assert_eq!(orb.cells().len(), 3);
        assert!(orb.cells().iter().all(|c| p.hexes.contains(c)), "it turned to fit: {:?}", orb.cells());
        assert!(orb.cells().iter().all(|c| c.distance(&orb.coord) <= 1), "a cluster round its anchor");
        // lifting from the middle hex takes the whole lance off
        let lifted = ed.remove(BodySlot::Torso, HexCoord::new(1, 0)).unwrap();
        assert_eq!(lifted.tile_type, "Lance Mount");
        assert!(ed.build.part(BodySlot::Torso).unwrap().tile_index_at(HexCoord::new(2, 0)).is_none(), "all three hexes are free again");
        // no room at all: a lone hex
        let tiny = Part {
            slot: BodySlot::Head,
            rarity: 0,
            name: "h".into(),
            hexes: vec![HexCoord::new(0, 0)],
            fixed_sinks: vec![],
            tiles: vec![],
            blocks: None,
            grown: None,
        };
        let mut ed = Editor::new(Build { name: "b".into(), parts: vec![tiny] });
        assert_eq!(ed.place(BodySlot::Head, HexCoord::new(0, 0), Tile::fresh("Lance Mount", 0)), Err(EditError::NoRoom));
    }

    #[test]
    fn a_lance_arms_once_energy_comes_in_on_three_faces() {
        use crate::model::Part;
        // reactors under each hex of a lance, each firing up into it: three faces fed. One reactor: one face, not armed.
        let rig = |reactors: i32| {
            let mut tiles = Vec::new();
            let mut lance = Tile::fresh("Lance Mount", 2);
            lance.coord = HexCoord::new(0, 0);
            lance.rotation = 0;
            tiles.push(lance);
            for q in 0..reactors {
                let mut core = Tile::fresh("Core Reactor", 3);
                core.coord = HexCoord::new(q, 1);
                core.faces = vec![4]; // toward (q, 0)
                tiles.push(core);
            }
            let hexes: Vec<HexCoord> = (0..3).flat_map(|q| [HexCoord::new(q, 0), HexCoord::new(q, 1)]).collect();
            Build {
                name: "b".into(),
                parts: vec![Part { slot: BodySlot::Torso, rarity: 3, name: "t".into(), hexes, fixed_sinks: vec![], tiles, blocks: None, grown: None }],
            }
        };
        for (n, armed) in [(1, false), (3, true)] {
            let b = rig(n);
            let f = crate::flow::simulate_build(&b);
            let (fed, is) = crate::shots::arming(&b, &f, BodySlot::Torso, (0, 0)).unwrap();
            assert_eq!(is, armed, "{n} reactors: {fed} faces fed");
            let fires = crate::shots::previews(&b, &f).iter().any(|p| p.special == pixbots_sim::weapons::SPECIAL_LANCE);
            assert_eq!(fires, armed, "it fires only when armed");
        }
    }
    use crate::flow::OutputKind;
    use crate::model::Part;

    #[test]
    fn modes_above_one_survive_a_save_and_a_reload_and_old_conduits_stay_pipes() {
        let mut e = base();
        let mut chop = Tile::fresh("Chopper", 4);
        chop.mode = 3;
        e.place(BodySlot::Torso, HexCoord::new(1, 0), chop).unwrap();
        let mut conduit = Tile::fresh("Directional Conduit", 0);
        assert_eq!(conduit.mode, 1, "a new conduit gathers");
        conduit.coord = HexCoord::new(2, 0);
        e.place(BodySlot::Torso, HexCoord::new(2, 0), conduit).unwrap();
        let back = crate::load::parse_build(&crate::save::to_json(&e.build)).unwrap();
        let mode_at = |q: i32| back.part(BodySlot::Torso).unwrap().tiles.iter().find(|t| t.coord == HexCoord::new(q, 0)).unwrap().mode;
        assert_eq!(mode_at(1), 3, "the Chopper's 8-way split kept (it used to come back as 1)");
        assert_eq!(mode_at(2), 1, "the conduit still gathers");
        // a conduit saved before modes (no mode in the file) loads as the plain pipe it was
        let old = crate::save::to_json(&e.build).replace("\"rack_mode\": 1", "\"rack_mode\": 0");
        let back = crate::load::parse_build(&old).unwrap();
        assert_eq!(back.part(BodySlot::Torso).unwrap().tiles.iter().find(|t| t.tile_type == "Directional Conduit").unwrap().mode, 0);
    }

    #[test]
    fn on_a_budget_a_change_past_the_points_is_refused_and_lifting_still_works() {
        let mut e = base();
        let start = crate::budget::points(&e.build);
        e.budget = Some(start + 6);
        assert!(e.place(BodySlot::Torso, HexCoord::new(1, 0), Tile::fresh("Amplifier", 2)).is_ok(), "a Rare costs 4: fits");
        assert_eq!(e.place(BodySlot::Torso, HexCoord::new(2, 0), Tile::fresh("Amplifier", 2)), Err(EditError::OverBudget), "another 4 does not");
        assert!(e.build.part(BodySlot::Torso).unwrap().tiles.iter().all(|t| t.coord != HexCoord::new(2, 0)), "and nothing was placed");
        assert!(e.place(BodySlot::Torso, HexCoord::new(2, 0), Tile::fresh("Amplifier", 0)).is_ok(), "a Common (1) still fits");
        // the budget drops below the bot: it can still be lifted, but nothing added
        e.budget = Some(start);
        assert_eq!(e.place(BodySlot::Torso, HexCoord::new(3, 0), Tile::fresh("Amplifier", 0)), Err(EditError::OverBudget));
        assert!(e.remove(BodySlot::Torso, HexCoord::new(1, 0)).is_ok());
    }

    fn hexes(n: i32) -> Vec<HexCoord> {
        (0..=n).map(|q| HexCoord::new(q, 0)).collect()
    }

    fn base() -> Editor {
        let mut core = Tile::fresh("Core Reactor", 0);
        core.coord = HexCoord::new(0, 0);
        let mut link = Tile::fresh("Left Arm Link", 0);
        link.coord = HexCoord::new(6, 0);
        link.is_fixed = true;
        link.target_slot = Some(BodySlot::LeftArm as u8);
        let torso = Part {
            slot: BodySlot::Torso,
            rarity: 0,
            name: "torso".into(),
            hexes: hexes(6),
            fixed_sinks: vec![HexCoord::new(6, 0)],
            tiles: vec![core, link],
            blocks: None,
            grown: None,
        };
        Editor::new(Build { name: "t".into(), parts: vec![torso] })
    }

    fn h(q: i32) -> HexCoord {
        HexCoord::new(q, 0)
    }

    fn weapons(e: &Editor) -> f64 {
        e.flow().delivered(OutputKind::Weapon)
    }

    #[test]
    fn placing_a_mount_in_the_path_makes_the_flow_deliver_and_undo_takes_it_back() {
        let mut e = base();
        assert_eq!(weapons(&e), 0.0);
        e.place(BodySlot::Torso, h(3), Tile::fresh("Weapon Mount", 0)).unwrap();
        assert!(weapons(&e) > 8.0, "{}", weapons(&e));
        assert!(e.undo());
        assert_eq!(weapons(&e), 0.0);
        assert!(e.redo());
        assert!(weapons(&e) > 8.0);
    }

    #[test]
    fn rules_refuse_bad_edits_and_leave_the_build_untouched() {
        let mut e = base();
        let before = e.build.part(BodySlot::Torso).unwrap().tiles.len();
        assert_eq!(e.place(BodySlot::Torso, h(0), Tile::fresh("Amplifier", 0)), Err(EditError::Occupied));
        assert_eq!(e.place(BodySlot::Torso, HexCoord::new(9, 9), Tile::fresh("Amplifier", 0)), Err(EditError::OffPart));
        assert_eq!(e.place(BodySlot::Head, h(1), Tile::fresh("Amplifier", 0)), Err(EditError::NoSuchPart));
        assert_eq!(e.place(BodySlot::Torso, h(2), Tile::fresh("Right Arm Link", 0)), Err(EditError::NeedsSink));
        assert_eq!(e.remove(BodySlot::Torso, h(6)).unwrap_err(), EditError::Fixed);
        assert_eq!(e.remove(BodySlot::Torso, h(2)).unwrap_err(), EditError::Empty);
        assert_eq!(e.build.part(BodySlot::Torso).unwrap().tiles.len(), before);
        assert!(!e.can_undo(), "failed edits are not undo steps");
    }

    #[test]
    fn removing_returns_the_tile_and_moving_keeps_it() {
        let mut e = base();
        e.place(BodySlot::Torso, h(2), Tile::fresh("Amplifier", 2)).unwrap();
        e.move_tile(BodySlot::Torso, h(2), h(4)).unwrap();
        let t = e.remove(BodySlot::Torso, h(4)).unwrap();
        assert_eq!((t.tile_type.as_str(), t.rarity), ("Amplifier", 2));
        assert_eq!(e.move_tile(BodySlot::Torso, h(4), h(5)), Err(EditError::Empty));
    }

    #[test]
    fn rotating_turns_a_reflector_and_the_faces_of_a_core() {
        let mut e = base();
        e.place(BodySlot::Torso, h(2), Tile::fresh("Reflector", 0)).unwrap();
        let r0 = e.build.part(BodySlot::Torso).unwrap().tiles.iter().find(|t| t.coord == h(2)).unwrap().rotation;
        e.rotate(BodySlot::Torso, h(2)).unwrap();
        let r1 = e.build.part(BodySlot::Torso).unwrap().tiles.iter().find(|t| t.coord == h(2)).unwrap().rotation;
        assert_eq!(r1, (r0 + 1) % 6);
        e.rotate(BodySlot::Torso, h(0)).unwrap();
        let core = e.build.part(BodySlot::Torso).unwrap().tiles.iter().find(|t| t.coord == h(0)).unwrap();
        assert_eq!(core.faces, vec![1]);
        e.place(BodySlot::Torso, h(3), Tile::fresh("Weapon Mount", 0)).unwrap();
        assert_eq!(e.rotate(BodySlot::Torso, h(3)), Err(EditError::NothingToTurn));
    }

    #[test]
    fn faces_follow_the_rarity_limit_and_never_go_empty() {
        let mut e = base();
        // a common core has one face: switching on another drops the oldest
        e.toggle_face(BodySlot::Torso, h(0), 2).unwrap();
        let faces = |e: &Editor| e.build.part(BodySlot::Torso).unwrap().tiles.iter().find(|t| t.coord == h(0)).unwrap().faces.clone();
        assert_eq!(faces(&e), vec![2]);
        // the last face cannot be switched off
        e.toggle_face(BodySlot::Torso, h(0), 2).unwrap();
        assert_eq!(faces(&e), vec![2]);
        // a splitter allows two at common
        e.place(BodySlot::Torso, h(2), Tile::fresh("Splitter", 0)).unwrap();
        e.toggle_face(BodySlot::Torso, h(2), 3).unwrap();
        e.toggle_face(BodySlot::Torso, h(2), 4).unwrap();
        let sp = e.build.part(BodySlot::Torso).unwrap().tiles.iter().find(|t| t.coord == h(2)).unwrap();
        assert_eq!(sp.faces.len(), 2, "common splitter keeps two faces: {:?}", sp.faces);
    }

    #[test]
    fn the_element_cycles_through_eleven_and_only_where_it_means_something() {
        let mut e = base();
        e.place(BodySlot::Torso, h(2), Tile::fresh("Elemental Infuser", 0)).unwrap();
        let start = e.cycle_element(BodySlot::Torso, h(2)).unwrap();
        assert_eq!(start, 2, "fresh infusers start on fire (1), one step is ice");
        for _ in 0..10 {
            e.cycle_element(BodySlot::Torso, h(2)).unwrap();
        }
        let t = e.build.part(BodySlot::Torso).unwrap().tiles.iter().find(|t| t.coord == h(2)).unwrap();
        assert_eq!(t.syn, Some(1), "eleven steps in all (G's ten and nuclear) is a full turn back to fire");
        e.place(BodySlot::Torso, h(3), Tile::fresh("Weapon Mount", 0)).unwrap();
        assert_eq!(e.cycle_element(BodySlot::Torso, h(3)), Err(EditError::NoElement));
    }

    #[test]
    fn a_new_edit_clears_redo_and_history_is_bounded() {
        let mut e = base();
        e.place(BodySlot::Torso, h(2), Tile::fresh("Amplifier", 0)).unwrap();
        e.undo();
        assert!(e.can_redo());
        e.place(BodySlot::Torso, h(3), Tile::fresh("Amplifier", 0)).unwrap();
        assert!(!e.can_redo());
        for _ in 0..300 {
            e.rotate(BodySlot::Torso, h(0)).unwrap();
        }
        assert!(e.undo.len() <= 200);
    }
}
