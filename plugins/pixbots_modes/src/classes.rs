//! MOBA-style classes and their shop: pick a class at the start, buy three plain upgrades with gold (no hex slotting), and use the class's
//! ability on a cooldown. Everything is driven by the players' command bits, so it runs the same solo, hosted and joined.

use pixbots_sim::boost::{Ability, Boost};
use pixbots_sim::command::{BTN_POWER, BTN_SHOP_1, BTN_SHOP_2, BTN_SHOP_3, BTN_SHOP_4, BTN_SHOP_5, BTN_SHOP_6};
use pixbots_sim::TICK_HZ;

pub const MAX_LEVEL: u8 = 5;
/// Gold at the start, a second, and to each bot on the other side when a bot goes down.
pub const START_GOLD: u32 = 150;
pub const GOLD_A_SECOND: u32 = 4;
pub const BOUNTY: u32 = 50;
/// A player who has not picked by now is given a class.
pub const PICK_TICKS: u32 = 20 * TICK_HZ;

/// The three upgrades, in shop order.
pub const UPGRADES: [&str; 3] = ["DRIVE", "FIREPOWER", "GUARD"];

pub struct Class {
    pub name: &'static str,
    pub ability: Ability,
    pub ability_name: &'static str,
    pub cooldown: u32,
    /// A level of Drive: (speed, damage). A level of Firepower: damage.
    drive: (f32, f32),
    firepower: f32,
    /// A level of Guard: (shield as a share of the body, damage taken off, evasion).
    guard: (f32, f32, f32),
    /// The order a CPU bot buys in.
    taste: [usize; 3],
}

pub const CLASSES: [Class; 4] = [
    Class {
        name: "GUNNER",
        ability: Ability::AirStrike,
        ability_name: "AIR STRIKE",
        cooldown: 45 * TICK_HZ,
        drive: (0.05, 0.03),
        firepower: 0.14,
        guard: (0.07, 0.0, 0.0),
        taste: [1, 0, 2],
    },
    Class {
        name: "STRIKER",
        ability: Ability::Overdrive,
        ability_name: "OVERDRIVE",
        cooldown: 25 * TICK_HZ,
        drive: (0.09, 0.07),
        firepower: 0.08,
        guard: (0.0, 0.0, 0.05),
        taste: [0, 1, 2],
    },
    Class {
        name: "BULWARK",
        ability: Ability::Bubble,
        ability_name: "BUBBLE",
        cooldown: 30 * TICK_HZ,
        drive: (0.05, 0.03),
        firepower: 0.07,
        guard: (0.14, 0.05, 0.0),
        taste: [2, 1, 0],
    },
    Class {
        name: "MEDIC",
        ability: Ability::Repair,
        ability_name: "REPAIR",
        cooldown: 35 * TICK_HZ,
        drive: (0.07, 0.03),
        firepower: 0.08,
        guard: (0.10, 0.0, 0.02),
        taste: [2, 0, 1],
    },
];

pub fn price(level: u8) -> u32 {
    100 + 60 * level as u32
}

/// One seat's class, purse and cooldown.
#[derive(Clone, Debug)]
pub struct Hero {
    pub class: Option<usize>,
    pub gold: u32,
    pub levels: [u8; 3],
    /// Ticks until the ability is ready again.
    pub wait: u32,
    held: u32,
    /// The mode's rules: gold a second, upgrade prices and ability cooldown in percent.
    pub income: u32,
    pub price_percent: u32,
    pub cooldown_percent: u32,
}

impl Default for Hero {
    fn default() -> Self {
        Hero { class: None, gold: START_GOLD, levels: [0; 3], wait: 0, held: 0, income: GOLD_A_SECOND, price_percent: 100, cooldown_percent: 100 }
    }
}

/// What a tick's commands asked of a hero.
#[derive(Debug, Default, PartialEq)]
pub struct Asked {
    /// The hero's class or levels changed: apply them.
    pub changed: bool,
    pub ability: Option<Ability>,
    /// A mode's own purchase (0 or 1).
    pub spend: Option<u8>,
}

impl Hero {
    /// What the upgrades are worth on a body of `max_hp`: the boost, and the speed multiplier.
    pub fn boost(&self, max_hp: f32) -> (Boost, f32) {
        let Some(c) = self.class.map(|c| &CLASSES[c]) else { return (Boost::default(), 1.0) };
        let [d, f, g] = self.levels.map(|l| l as f32);
        let boost = Boost { damage: 1.0 + d * c.drive.1 + f * c.firepower, taken: 1.0 - g * c.guard.1, evasion: g * c.guard.2, shield: max_hp * g * c.guard.0 };
        (boost, 1.0 + d * c.drive.0)
    }

    fn cost(&self, level: u8) -> u32 {
        price(level) * self.price_percent / 100
    }

    pub fn buy(&mut self, upgrade: usize) -> bool {
        let level = self.levels[upgrade];
        if self.class.is_none() || level >= MAX_LEVEL || self.gold < self.cost(level) {
            return false;
        }
        self.gold -= self.cost(level);
        self.levels[upgrade] += 1;
        true
    }

    fn pick(&mut self, class: usize) {
        self.class = Some(class % CLASSES.len());
    }

    /// A tick: the cooldown runs, the purse fills, and the keys newly pressed act. `mode_buys`: the mode sells things of its own.
    pub fn tick(&mut self, tick: u32, seat: usize, buttons: u32) -> Asked {
        let pressed = buttons & !self.held;
        self.held = buttons;
        self.wait = self.wait.saturating_sub(1);
        if tick.is_multiple_of(TICK_HZ) {
            self.gold += self.income;
        }
        let mut asked = Asked::default();
        let keys = [BTN_SHOP_1, BTN_SHOP_2, BTN_SHOP_3, BTN_SHOP_4];
        match self.class {
            None => {
                if let Some(k) = keys.iter().position(|b| pressed & b != 0) {
                    self.pick(k);
                    asked.changed = true;
                } else if tick >= PICK_TICKS {
                    self.pick(seat);
                    asked.changed = true;
                }
            }
            Some(c) => {
                for (k, b) in keys.iter().take(3).enumerate() {
                    if pressed & b != 0 {
                        asked.changed |= self.buy(k);
                    }
                }
                if pressed & BTN_POWER != 0 && self.wait == 0 {
                    asked.ability = Some(CLASSES[c].ability);
                }
            }
        }
        asked.spend = if pressed & BTN_SHOP_5 != 0 {
            Some(0)
        } else if pressed & BTN_SHOP_6 != 0 {
            Some(1)
        } else {
            None
        };
        asked
    }

    /// The ability went off: start its cooldown.
    pub fn used(&mut self) {
        if let Some(c) = self.class {
            self.wait = CLASSES[c].cooldown * self.cooldown_percent / 100;
        }
    }

    /// A CPU bot's choices, made the same way on every machine: a class by its seat, then upgrades in the class's order as it can pay.
    pub fn cpu(&mut self, seat: usize, enemy_close: bool) -> Asked {
        let mut asked = Asked::default();
        let Some(c) = self.class else {
            self.pick(seat);
            asked.changed = true;
            return asked;
        };
        // the cheapest of its wants: the first in taste order at the lowest level
        if let Some(&u) = CLASSES[c].taste.iter().filter(|&&u| self.levels[u] < MAX_LEVEL).min_by_key(|&&u| self.levels[u]) {
            asked.changed = self.buy(u);
        }
        if enemy_close && self.wait == 0 {
            asked.ability = Some(CLASSES[c].ability);
        }
        asked
    }

    /// The shop, as the player reads it.
    pub fn lines(&self) -> String {
        match self.class {
            None => format!(
                "PICK A CLASS:  {}",
                CLASSES.iter().enumerate().map(|(i, c)| format!("F{} {} ({})", i + 5, c.name, c.ability_name)).collect::<Vec<_>>().join("   ")
            ),
            Some(c) => {
                let shop = UPGRADES
                    .iter()
                    .enumerate()
                    .map(|(i, n)| {
                        let l = self.levels[i];
                        if l >= MAX_LEVEL {
                            format!("{n} MAX")
                        } else {
                            format!("F{} {n} {l} ({})", i + 5, self.cost(l))
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("   ");
                let ability = if self.wait == 0 { "READY".to_string() } else { format!("{}S", self.wait / TICK_HZ + 1) };
                format!("{}  GOLD {}   {shop}   G {} {ability}", CLASSES[c].name, self.gold, CLASSES[c].ability_name)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hero_picks_buys_what_it_can_pay_for_and_waits_out_its_ability() {
        let mut h = Hero::default();
        assert!(h.tick(1, 0, BTN_SHOP_2).changed);
        assert_eq!(h.class, Some(1));
        h.tick(2, 0, 0);
        assert!(h.tick(3, 0, BTN_SHOP_1).changed, "150 gold buys a first level");
        assert_eq!((h.levels, h.gold), ([1, 0, 0], 50));
        assert!(!h.tick(4, 0, BTN_SHOP_1).changed, "holding the key buys once");
        h.tick(5, 0, 0);
        assert!(!h.tick(6, 0, BTN_SHOP_1).changed, "and 50 gold buys no second");
        let (b, speed) = h.boost(1000.0);
        assert!(b.damage > 1.06 && speed > 1.08);
        assert_eq!(h.tick(7, 0, BTN_POWER).ability, Some(Ability::Overdrive));
        h.used();
        h.tick(8, 0, 0);
        assert_eq!(h.tick(9, 0, BTN_POWER).ability, None, "cooling down");
    }

    #[test]
    fn a_player_who_never_picks_is_given_a_class_and_the_mode_s_own_buys_pass_through() {
        let mut h = Hero::default();
        assert_eq!(h.tick(1, 0, BTN_SHOP_6).spend, Some(1));
        assert!(h.tick(PICK_TICKS, 6, 0).changed);
        assert_eq!(h.class, Some(2));
    }
}
