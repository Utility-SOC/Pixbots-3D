//! Power-ups (the user, 2026-11-26: "some of the powerups [should] grant nuclear damage on top of existing damage, 'powerups' like player
//! aligned fighter bomber runs... collect powerups, and then use them within a 5 wave block").
//!
//! Enemies sometimes drop a power-up (vehicles more often, a boss always); walk over it to pick it up. You hold up to `SLOTS` and fire the
//! selected one with a key, whenever you like, **until the end of the current five-wave block** (waves 1-5, 6-10...): what you have not used by
//! then is gone, so they are for spending, not hoarding. They come in from weakest to strongest as the waves go on (`unlock_wave`).
//!
//! The layer is off unless switched on (`World::set_powerups_enabled`): nothing drops, runs or is hashed without it.

/// Power-ups held at once.
pub const SLOTS: usize = 4;
/// Waves in a block: held power-ups last until the block ends.
pub const BLOCK: u32 = 5;
/// The share of each of the player's hits added on top as nuclear damage while Nuclear Rounds run.
pub const NUKE_SHARE: f32 = 0.6;
/// Seconds between the nuclear bursts (hits in between are banked into the next one, so a fast gun does not set off a burst per bullet).
pub const NUKE_EVERY: f32 = 0.3;
/// The damage multiplier of Overdrive.
pub const OVERDRIVE: f32 = 1.6;
/// Seconds a dropped power-up waits on the table (it flies to you at the end of the wave if there is room).
pub const DROP_LIFE: f32 = 40.0;
/// Kills without a drop before one is certain.
pub const PITY: u32 = 14;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[repr(u8)]
pub enum PowerKind {
    /// Mends half the bot at once.
    Repair = 0,
    /// Damage x1.6 for a while.
    Overdrive = 1,
    /// Takes no damage for a few seconds.
    Bubble = 2,
    /// Three friendly fighter-bombers carpet a line along your aim.
    AirStrike = 3,
    /// A friendly gunship fights beside you for a while.
    Gunship = 4,
    /// Every hit you land adds nuclear damage on top, for a while.
    NukeRounds = 5,
}

impl PowerKind {
    pub const ALL: [PowerKind; 6] =
        [PowerKind::Repair, PowerKind::Overdrive, PowerKind::Bubble, PowerKind::AirStrike, PowerKind::Gunship, PowerKind::NukeRounds];

    pub fn from_index(i: usize) -> PowerKind {
        Self::ALL[i % Self::ALL.len()]
    }

    pub fn id(self) -> &'static str {
        ["repair", "overdrive", "bubble", "airstrike", "gunship", "nuke"][self as usize]
    }

    pub fn name(self) -> &'static str {
        ["REPAIR KIT", "OVERDRIVE", "BUBBLE SHIELD", "AIR STRIKE", "GUNSHIP", "NUCLEAR ROUNDS"][self as usize]
    }

    /// What it does, in a line.
    pub fn blurb(self) -> &'static str {
        [
            "mends half your bot",
            "x1.6 damage for 10 s",
            "no damage for 6 s",
            "three bombers carpet your aim line",
            "a gunship fights beside you for 25 s",
            "nuclear damage on every hit for 12 s",
        ][self as usize]
    }

    pub fn parse(s: &str) -> Option<PowerKind> {
        let s = s.trim().to_ascii_lowercase();
        Self::ALL.iter().copied().find(|k| k.id() == s)
    }

    /// Seconds it runs once used (0: it acts at once).
    pub fn seconds(self) -> f32 {
        [0.0, 10.0, 6.0, 0.0, 25.0, 12.0][self as usize]
    }

    /// The first wave it can drop on: weakest first, the nuclear one last (nuclear is the capstone element, met at wave 50; its rounds come a
    /// little before as a taste).
    pub fn unlock_wave(self) -> u32 {
        [1, 1, 4, 8, 12, 30][self as usize]
    }

    /// How often it drops among those unlocked (weights).
    fn weight(self) -> u32 {
        [26, 20, 16, 14, 12, 12][self as usize]
    }

    /// Its colour on the table and in the slots.
    pub fn colour(self) -> [f32; 3] {
        [[0.35, 1.0, 0.45], [1.0, 0.55, 0.15], [0.45, 0.8, 1.0], [1.0, 0.85, 0.25], [0.75, 0.6, 1.0], [0.75, 1.0, 0.2]][self as usize]
    }
}

/// The block a wave is in (waves 1-5 are block 0).
pub fn block_of(wave: u32) -> u32 {
    wave.max(1).saturating_sub(1) / BLOCK
}

/// The last wave of `wave`'s block: what is held is gone after it.
pub fn block_end(wave: u32) -> u32 {
    (block_of(wave) + 1) * BLOCK
}

/// A pick among the kinds unlocked by `wave`, from a roll in 0..1.
pub fn pick(wave: u32, roll: f32) -> PowerKind {
    let open: Vec<PowerKind> = PowerKind::ALL.iter().copied().filter(|k| k.unlock_wave() <= wave.max(1)).collect();
    let total: u32 = open.iter().map(|k| k.weight()).sum();
    let mut at = (roll.clamp(0.0, 0.9999) * total as f32) as u32;
    for k in &open {
        if at < k.weight() {
            return *k;
        }
        at -= k.weight();
    }
    PowerKind::Repair
}

/// A power-up lying on the table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PowerDrop {
    pub kind: PowerKind,
    pub pos: [f32; 3],
    pub age: f32,
    /// The player has been told the slots are full while standing on it.
    pub told: bool,
}

/// What happened this tick (for toasts and sounds; never hashed).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerEvent {
    Picked(PowerKind),
    Used(PowerKind),
    /// Slots full: it stays on the table.
    Full(PowerKind),
    /// The block ended: this many were never used.
    Expired(u8),
}

/// The player's power-ups.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Powers {
    pub on: bool,
    pub held: Vec<PowerKind>,
    /// Which held one the key fires.
    pub sel: usize,
    /// The block the held ones belong to.
    pub block: u32,
    /// Running ones and seconds left.
    pub active: Vec<(PowerKind, f32)>,
    pub drops: Vec<PowerDrop>,
    /// Nuclear damage banked from hits since the last burst, where the last hit landed, and seconds to the next burst.
    pub nuke_bank: f32,
    pub nuke_at: [f32; 3],
    pub nuke_cd: f32,
    /// Kills since the last drop.
    pub dry: u32,
    pub events: Vec<PowerEvent>,
}

impl Powers {
    pub fn running(&self, k: PowerKind) -> bool {
        self.active.iter().any(|(a, _)| *a == k)
    }

    /// Pick one up: true if there was room.
    pub fn take(&mut self, k: PowerKind) -> bool {
        if self.held.len() >= SLOTS {
            self.events.push(PowerEvent::Full(k));
            return false;
        }
        self.held.push(k);
        self.events.push(PowerEvent::Picked(k));
        true
    }

    /// The selected one, taken out to be used.
    pub fn use_selected(&mut self) -> Option<PowerKind> {
        if self.held.is_empty() {
            return None;
        }
        let i = self.sel.min(self.held.len() - 1);
        let k = self.held.remove(i);
        self.sel = if self.held.is_empty() { 0 } else { i.min(self.held.len() - 1) };
        if k.seconds() > 0.0 {
            // using one already running tops it up instead of stacking
            match self.active.iter_mut().find(|(a, _)| *a == k) {
                Some(a) => a.1 = k.seconds(),
                None => self.active.push((k, k.seconds())),
            }
        }
        self.events.push(PowerEvent::Used(k));
        Some(k)
    }

    pub fn select_next(&mut self) {
        if !self.held.is_empty() {
            self.sel = (self.sel + 1) % self.held.len();
        }
    }

    /// A new wave: a new block clears what was held.
    pub fn new_wave(&mut self, wave: u32) {
        let b = block_of(wave);
        if b != self.block {
            if !self.held.is_empty() {
                self.events.push(PowerEvent::Expired(self.held.len() as u8));
            }
            self.held.clear();
            self.sel = 0;
            self.block = b;
        }
    }

    /// Run the timers down; returns the kinds that ran out.
    pub fn tick(&mut self, dt: f32) {
        for a in self.active.iter_mut() {
            a.1 -= dt;
        }
        self.active.retain(|a| a.1 > 0.0);
        self.nuke_cd = (self.nuke_cd - dt).max(0.0);
        for d in self.drops.iter_mut() {
            d.age += dt;
        }
        self.drops.retain(|d| d.age < DROP_LIFE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_come_in_weakest_first_and_the_nuclear_rounds_last() {
        let order: Vec<u32> = PowerKind::ALL.iter().map(|k| k.unlock_wave()).collect();
        assert!(order.windows(2).all(|w| w[0] <= w[1]), "{order:?}");
        for r in 0..100 {
            let k = pick(1, r as f32 / 100.0);
            assert!(matches!(k, PowerKind::Repair | PowerKind::Overdrive), "wave 1 drops only the simple ones: {k:?}");
        }
        let late: std::collections::BTreeSet<u8> = (0..1000).map(|r| pick(60, r as f32 / 1000.0) as u8).collect();
        assert_eq!(late.len(), PowerKind::ALL.len(), "by wave 60 any can drop");
    }

    #[test]
    fn held_ones_last_to_the_end_of_their_five_wave_block() {
        assert_eq!((block_of(1), block_of(5), block_of(6), block_end(7)), (0, 0, 1, 10));
        let mut p = Powers { on: true, ..Default::default() };
        p.new_wave(2);
        assert!(p.take(PowerKind::Repair) && p.take(PowerKind::Overdrive));
        p.new_wave(5);
        assert_eq!(p.held.len(), 2, "still the same block");
        p.events.clear();
        p.new_wave(6);
        assert!(p.held.is_empty());
        assert_eq!(p.events, vec![PowerEvent::Expired(2)]);
    }

    #[test]
    fn slots_fill_and_using_one_runs_it_once_and_tops_up_a_repeat() {
        let mut p = Powers { on: true, ..Default::default() };
        for _ in 0..SLOTS {
            assert!(p.take(PowerKind::Overdrive));
        }
        assert!(!p.take(PowerKind::Repair), "full");
        assert_eq!(p.use_selected(), Some(PowerKind::Overdrive));
        p.tick(4.0);
        p.use_selected();
        assert_eq!(p.active.len(), 1, "a repeat tops up the one running");
        assert!((p.active[0].1 - PowerKind::Overdrive.seconds()).abs() < 1e-4);
        p.tick(PowerKind::Overdrive.seconds() + 0.1);
        assert!(!p.running(PowerKind::Overdrive));
    }
}
