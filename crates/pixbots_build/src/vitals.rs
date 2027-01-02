//! Everything a bot's build gives the fight besides its guns, worked out once: the fight is set up from this, and the garage's stat column reads the same
//! numbers (the owner, 2026-12-31: "add all the pixbot stats ... so it is clear what energy fiddling is doing").

use crate::cloak::Cloak;
use crate::flow::BuildFlow;
use crate::heal::Beacon;
use crate::jammer::Jammer;
use crate::model::{BodySlot, Build};
use crate::Chassis;
use pixbots_sim::smoke::SmokeSpec;
use pixbots_sim::status::Resists;
use pixbots_sim::{body::BodySpec, world::JumpjetSpec};
use pixbots_sim::{DroneKind, DroneShot, Gadgets, Mobility, World, MAX_SPEED};

#[derive(Clone, Debug)]
pub struct Vitals {
    pub mobility: Mobility,
    pub body: BodySpec,
    /// Pick-up, turning and top speed from the utility tiles.
    pub agility: (f32, f32, f32),
    pub anchor: f32,
    pub reactive: Option<f32>,
    pub phase: bool,
    pub resists: Resists,
    pub heal: Option<Beacon>,
    /// The shield's pool as a share of the body.
    pub shield: f32,
    pub magnet: f32,
    pub cloak: Option<Cloak>,
    pub smoke: Option<SmokeSpec>,
    pub gadgets: Gadgets,
    pub jets: JumpjetSpec,
    pub jammer: Option<Jammer>,
    pub drones: Vec<(DroneKind, f32, Option<DroneShot>)>,
}

impl Vitals {
    pub fn of(b: &Build, f: &BuildFlow, chassis: &Chassis) -> Vitals {
        let torso = b.part(BodySlot::Torso);
        let cap = pixbots3d_core::torso_capacity(torso.map_or(1, |t| t.hexes.len()), torso.map_or(0, |t| t.rarity));
        let m = pixbots3d_core::mobility(crate::bot_mass(b, chassis) as f32, cap);
        Vitals {
            mobility: Mobility { speed: m.speed, accel: m.accel, turn: m.turn },
            body: crate::body_spec(b, chassis),
            agility: crate::utility::agility(b, f),
            anchor: crate::utility::anchor(b, f),
            reactive: crate::utility::reactive(b),
            phase: crate::utility::phase(b, f),
            resists: crate::guards::resists(b, f),
            heal: crate::heal::beacon(b, f),
            shield: crate::shield::pool_share(b, f),
            magnet: crate::magnet::extra_reach(b, f),
            cloak: crate::cloak::cloak(b, f),
            smoke: crate::smoke::smoke(b, f),
            gadgets: crate::gadgets::gadgets(b, f),
            jets: crate::jumpjet::spec(b, f),
            jammer: crate::jammer::jammer(b, f),
            drones: crate::bay::drone_specs(b, f),
        }
    }

    /// Give the player's bot all of it. (The guns and the drones have switches of their own: the caller sets them.)
    pub fn fit(&self, w: &mut World) {
        w.set_mobility(0, self.mobility);
        w.set_body(0, &self.body);
        w.set_resists(0, self.resists);
        w.set_heal_beacon(self.heal.map(|p| (p.share, p.interval)));
        w.set_shield(self.shield);
        w.set_magnet(self.magnet);
        w.set_smoke(self.smoke);
        w.set_gadgets(self.gadgets);
        w.set_utility(self.agility, self.anchor, self.reactive, self.phase);
        w.set_cloak(self.cloak.map(|c| c.seconds));
        w.set_cloak_firing(self.cloak.and_then(|c| c.firing));
        if let Some(c) = self.cloak {
            w.set_cloak_power(c.recharge, c.detect);
        }
        w.set_jumpjets(0, Some(self.jets));
        w.set_jammer(self.jammer.map(|j| (j.radius, j.strength)));
    }

    /// The body's hit points.
    pub fn health(&self) -> f32 {
        self.body.cubes.iter().map(|c| c.hp).sum()
    }

    /// Top speed on open ground, metres a second.
    pub fn speed(&self) -> f32 {
        MAX_SPEED * self.mobility.speed * self.agility.2
    }

    /// Each stat in a player's words, in the order of the column: what the build has nothing for is left out.
    pub fn stats(&self) -> Vec<Stat> {
        let mut out = Vec::new();
        let mut add = |name: &'static str, value: f32, unit: &'static str| out.push(Stat { name, value, unit, less_is_better: false });
        add("HEALTH", self.health(), "");
        if self.shield > 0.0 {
            add("SHIELD", self.health() * self.shield, "");
        }
        add("WALK SPEED", self.speed(), " M/S");
        add("PICK-UP", self.mobility.accel * self.agility.0 * 100.0, "%");
        add("TURNING", self.mobility.turn * self.agility.1 * 100.0, "%");
        add("JETS LAST", 1.0 / self.jets.burn, " S");
        add("JETS CLIMB", self.jets.max_rise, " M/S");
        if let Some(h) = self.heal {
            add("HEAL", h.share * 100.0, "% A PULSE");
            add("HEAL EVERY", h.interval, " S");
        }
        if let Some(c) = self.cloak {
            add("CLOAK LASTS", c.seconds, " S");
            if let Some(d) = c.firing {
                add("CLOAK, FIRING", c.seconds / d, " S");
            }
            add("CLOAK FILLS IN", 10.0 / c.recharge, " S");
            add("CLOAK SEEN FROM", c.detect, " M");
        }
        if !self.drones.is_empty() {
            add("DRONES", self.drones.len() as f32, "");
            add("DRONE STRENGTH", self.drones.iter().map(|d| d.1).sum::<f32>() * 100.0, "%");
        }
        if self.anchor > 0.0 {
            add("VORTEX HOLD", self.anchor * 100.0, "%");
        }
        if let Some(r) = self.reactive {
            add("HITS BACK", r * 100.0, "%");
        }
        let r = self.resists;
        for (name, v) in [("BURN CUT", r.burn), ("POISON CUT", r.poison), ("FREEZE CUT", r.freeze), ("SHOCK CUT", r.paralyse)] {
            if v > 0.0 {
                add(name, v * 100.0, "%");
            }
        }
        let g = &self.gadgets;
        if let Some(d) = g.ram {
            add("RAM", d, "");
        }
        if let Some(s) = g.stomp {
            add("LANDING ON ONE", s * 100.0, "% OF IT");
        }
        if let Some(c) = g.capacitor {
            add("FIRST VOLLEY", c, "X");
        }
        if let Some((every, lasts)) = g.decoy {
            add("DECOY EVERY", every, " S");
            add("DECOY LASTS", lasts, " S");
        }
        if let Some((reach, every)) = g.point_defence {
            add("SHOTS DOWNED IN", reach, " M");
            add("ONE EVERY", every, " S");
        }
        if let Some((reach, _)) = g.tractor {
            add("TRACTOR REACH", reach, " M");
        }
        if g.overclock_heat > 1.0 {
            add("HEAT", g.overclock_heat * 100.0, "%");
        }
        if let Some(s) = self.smoke {
            add("SMOKE WIDTH", s.radius * 2.0, " M");
            add("SMOKE EVERY", s.recharge, " S");
        }
        if let Some(j) = self.jammer {
            add("JAMMER REACH", j.radius, " M");
            add("JAMMER", j.strength * 100.0, "%");
        }
        if self.magnet > 0.0 {
            add("LOOT REACH", self.magnet, " M MORE");
        }
        if self.phase {
            add("WALKS THROUGH WALLS", 1.0, "");
        }
        const LESS: [&str; 7] = ["HEAL EVERY", "CLOAK FILLS IN", "CLOAK SEEN FROM", "DECOY EVERY", "ONE EVERY", "HEAT", "SMOKE EVERY"];
        out.iter_mut().for_each(|s| s.less_is_better = LESS.contains(&s.name));
        out
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stat {
    pub name: &'static str,
    pub value: f32,
    pub unit: &'static str,
    pub less_is_better: bool,
}

impl Stat {
    /// "28.4 M/S".
    pub fn text(&self) -> String {
        if self.name == "WALKS THROUGH WALLS" {
            return if self.value > 0.0 { "YES" } else { "NO" }.into();
        }
        if self.value <= 0.0 {
            return "NONE".into();
        }
        format!("{}{}", number(self.value), self.unit)
    }
}

/// Whole from a hundred up, one decimal below, and none that is zero.
fn number(v: f32) -> String {
    if v >= 99.95 || (v - v.round()).abs() < 0.05 {
        format!("{v:.0}")
    } else {
        format!("{v:.1}")
    }
}

/// What an edit did: each stat now, what it was where that reads differently (None: no change), and whether it got better.
pub fn changes(was: &[Stat], now: &[Stat]) -> Vec<(Stat, Option<(String, bool)>)> {
    let gone = was.iter().filter(|w| !now.iter().any(|n| n.name == w.name)).map(|w| (Stat { value: 0.0, ..w.clone() }, Some((w.text(), false))));
    let kept = now.iter().map(|n| {
        let old = was.iter().find(|w| w.name == n.name);
        let change = match old {
            Some(o) if o.text() != n.text() => Some((o.text(), (n.value > o.value) != n.less_is_better)),
            Some(_) => None,
            None if was.is_empty() => None,
            None => Some(("NONE".into(), n.name != "HEAT")),
        };
        (n.clone(), change)
    });
    kept.chain(gone).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Tile;
    use pixbots_sim::command::BTN_JUMPJET;
    use pixbots_sim::{PlayerCommand, TICK_HZ};

    fn starter() -> Build {
        crate::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap()
    }

    fn vitals(b: &Build) -> Vitals {
        Vitals::of(b, &crate::simulate_build(b), &Chassis::standard())
    }

    /// The starter with `kind` in the torso in place of each of its loose tiles in turn: the first place where energy reaches it.
    fn with(kind: &str, rarity: u8) -> Build {
        let b = starter();
        let torso = b.parts.iter().position(|p| p.slot == BodySlot::Torso).unwrap();
        let fed = |b: &Build, at: (i32, i32)| crate::simulate_build(b).part(BodySlot::Torso).and_then(|f| f.cell(at)).is_some_and(|c| c.energy > 0.0);
        (0..b.parts[torso].tiles.len())
            .filter(|i| !b.parts[torso].tiles[*i].is_fixed && !crate::flow::is_link(&b.parts[torso].tiles[*i].tile_type))
            .map(|i| {
                let mut b = b.clone();
                let coord = b.parts[torso].tiles[i].coord;
                b.parts[torso].tiles[i] = Tile { coord, ..Tile::fresh(kind, rarity) };
                (b, (coord.q, coord.r))
            })
            .find(|(b, at)| fed(b, *at))
            .expect("energy reaches one of them")
            .0
    }

    fn stat(v: &Vitals, name: &str) -> Option<f32> {
        v.stats().into_iter().find(|s| s.name == name).map(|s| s.value)
    }

    fn on_the_table(v: &Vitals) -> World {
        let mut w = World::new(3, 1);
        w.set_bot_scale(pixbots_sim::STANDARD_BOT_SCALE);
        v.fit(&mut w);
        w
    }

    #[test]
    fn the_column_says_what_the_bot_then_does_in_a_fight() {
        for b in [starter(), with("Actuator", 2), with("Shield Generator", 3)] {
            let v = vitals(&b);
            let mut w = on_the_table(&v);
            assert!((w.body_max_hp(0) - stat(&v, "HEALTH").unwrap()).abs() < 1.0);
            let mut best = 0.0f32;
            for seq in 0..4 * TICK_HZ {
                w.tick(&[PlayerCommand { player: 0, seq, throttle: 127, ..Default::default() }]);
                let m = w.mechs()[0];
                best = best.max((m.vel[0].powi(2) + m.vel[1].powi(2)).sqrt());
            }
            let said = stat(&v, "WALK SPEED").unwrap();
            assert!((best - said).abs() < said * 0.02, "walks {best}, the column says {said}");
            // the jets: held down from full until the fuel is out
            let mut w = on_the_table(&v);
            let burn = (0..20 * TICK_HZ).take_while(|seq| {
                w.tick(&[PlayerCommand { player: 0, seq: *seq, buttons: BTN_JUMPJET, ..Default::default() }]);
                w.mechs()[0].fuel > 0.0
            });
            let (secs, said) = (burn.count() as f32 / TICK_HZ as f32, stat(&v, "JETS LAST").unwrap());
            assert!((secs - said).abs() < 0.1, "burns {secs} s, the column says {said}");
        }
    }

    #[test]
    fn a_stat_shows_only_with_a_tile_for_it_and_an_edit_says_what_it_changed() {
        let plain = vitals(&starter());
        for (kind, rarity, name) in [
            ("Shield Generator", 2, "SHIELD"),
            ("Heal Beacon", 2, "HEAL"),
            ("Cloak Generator", 2, "CLOAK LASTS"),
            ("Anchor", 2, "VORTEX HOLD"),
            ("Reactive Plating", 2, "HITS BACK"),
            ("Ram Plate", 2, "RAM"),
            ("Drone Bay", 2, "DRONES"),
            ("Freeze Guard", 2, "FREEZE CUT"),
        ] {
            let v = vitals(&with(kind, rarity));
            assert!(stat(&plain, name).is_none() && stat(&v, name).is_some_and(|x| x > 0.0), "{kind}: {name}");
            let c = changes(&plain.stats(), &v.stats());
            assert_eq!(c.iter().find(|c| c.0.name == name).unwrap().1, Some(("NONE".into(), true)), "{kind}");
            let back = changes(&v.stats(), &plain.stats());
            assert!(matches!(&back.iter().find(|c| c.0.name == name).unwrap().1, Some((_, false))), "{kind} taken off");
            assert_eq!(back.iter().find(|c| c.0.name == name).unwrap().0.text(), "NONE", "{kind} taken off");
        }
        let faster = changes(&plain.stats(), &vitals(&with("Actuator", 3)).stats());
        let walk = faster.iter().find(|c| c.0.name == "WALK SPEED").unwrap();
        assert!(walk.1.as_ref().is_some_and(|c| c.1 && c.0.ends_with(" M/S")), "{walk:?}");
        assert!(changes(&plain.stats(), &plain.stats()).iter().all(|c| c.1.is_none()));
        assert!(changes(&[], &plain.stats()).iter().all(|c| c.1.is_none()), "the first look is not a change");
        let less = Stat { name: "HEAL EVERY", value: 3.0, unit: " S", less_is_better: true };
        assert_eq!(changes(&[Stat { value: 5.0, ..less.clone() }], &[less])[0].1, Some(("5 S".into(), true)), "sooner is better");
    }
}
