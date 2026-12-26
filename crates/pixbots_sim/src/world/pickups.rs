//! Loot on the table: what a wreck sheds, picking it up, and the haul.

use super::*;

/// Loot on the table and in the haul.
pub(super) struct LootOnTable {
    pub(super) state: LootState,
    pub(super) pickups: Vec<Pickup>,
    pub(super) picked: Vec<LootDrop>,
    pub(super) haul: Haul,
}

impl Default for LootOnTable {
    fn default() -> Self {
        Self { state: LootState { garage_wave: 1, ..Default::default() }, pickups: Vec::new(), picked: Vec::new(), haul: Haul::default() }
    }
}

impl World {
    /// Roll and drop the loot for destroyed enemy `j`, scattered around where it fell.
    pub(super) fn shed_loot(&mut self, j: usize) {
        let kit = self.director.templates.get((self.mechs[j].kind as usize).wrapping_sub(1)).map(|t| t.kit.clone()).unwrap_or_default();
        let boss = self.director.templates.get((self.mechs[j].kind as usize).wrapping_sub(1)).is_some_and(|t| t.boss);
        let wave = self.director.wave;
        let drops = self.loot.state.roll_kill(self.rng.stream("loot"), &kit, boss, wave);
        let at = self.mechs[j].pos;
        for d in drops {
            let r = self.rng.stream("loot");
            let (dx, dz) = (r.next_f32() * 2.0 - 1.0, r.next_f32() * 2.0 - 1.0);
            self.loot.pickups.push(Pickup { pos: [at[0] + dx * 8.0, 0.0, at[2] + dz * 8.0], drop: d, age: 0.0 });
        }
    }

    pub(super) fn collect(&mut self, d: LootDrop) {
        if let LootDrop::Tile(t) = &d {
            self.loot.state.note_discovered(&t.tile_type);
        }
        self.loot.picked.push(d.clone());
        self.loot.haul.add(d);
    }

    /// Walk over loot to take it (the magnet pulls it in the last few metres).
    pub(super) fn step_pickups(&mut self) {
        let p = self.mechs[0].pos;
        let (mut i, alive) = (0, !self.mechs[0].dead);
        while i < self.loot.pickups.len() {
            self.loot.pickups[i].age += 1.0 / TICK_HZ as f32;
            if alive && self.tiles.magnet > 0.0 {
                let pk = &mut self.loot.pickups[i];
                let (dx, dz) = (p[0] - pk.pos[0], p[2] - pk.pos[2]);
                let d = dx.dhypot(dz);
                if d > PICKUP_RADIUS * 0.5 && d <= PICKUP_RADIUS + self.tiles.magnet {
                    let step = (MAGNET_SPEED * DT).min(d);
                    pk.pos[0] += dx / d * step;
                    pk.pos[2] += dz / d * step;
                }
            }
            let pk = &self.loot.pickups[i];
            if alive && (pk.pos[0] - p[0]).dhypot(pk.pos[2] - p[2]) <= PICKUP_RADIUS {
                let pk = self.loot.pickups.remove(i);
                self.collect(pk.drop);
            } else {
                i += 1;
            }
        }
    }

    /// A pickup lying on the table at `at` (a Training lesson's tiles to walk over).
    pub fn place_pickup(&mut self, at: [f32; 3], drop: LootDrop) {
        self.loot.pickups.push(Pickup { pos: at, drop, age: 0.0 });
    }

    /// Loot within the PICKUP_RADIUS plus this many metres drifts toward the player (the Magnet tile).
    pub fn set_magnet(&mut self, extra_reach: f32) {
        self.tiles.magnet = extra_reach.max(0.0);
    }

    /// The haul, for the garage to take tiles out of (placing them on the bot) and put them back. Like `debug_grant` these edits are not in the
    /// replayable command stream (the garage is between waves), so a replay of a session with garage edits is not expected to match.
    pub fn haul_mut(&mut self) -> &mut Haul {
        &mut self.loot.haul
    }

    /// Debug aid: put a drop straight into the haul (not part of the replayable command stream).
    pub fn debug_grant(&mut self, d: LootDrop) {
        self.collect(d);
    }

    pub fn haul(&self) -> &Haul {
        &self.loot.haul
    }

    pub fn loot_state(&self) -> &LootState {
        &self.loot.state
    }

    /// The player has been through the garage: the streak bonus counts waves from now.
    pub fn note_garage_visit(&mut self) {
        self.loot.state.garage_wave = self.director.wave;
    }
}
