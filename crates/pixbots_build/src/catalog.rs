//! The game shop's prebuilt components: backpacks, arm packs and single arms, each a finished part that does something the moment it is fitted.
//!
//! A component's **value** is how much it does and how good it is to have: a backpack carries whole systems (healing, jamming, drones, shields, a cloak), an
//! arm pack is two arms set up to work together, a single arm is one gun. The shop's price follows that value, so the backpacks are the accessory that goes
//! with the game, a pack of arms is a good deal, one arm is cheap, and a special pack (one that does something unusual) costs more than its kind's usual.
//! The numbers are only a sense of scale (cents; backpacks end in .99, arms in .95).
//!
//! Every item is built from a maker's generated part (`partgen`, so the hex field has that maker's shape), then fitted out. A backpack has its own Microcore
//! at the middle of its field, with each system on a straight line out from it (so the energy reaches every system the moment the pack is fitted).

use crate::model::{BodySlot, Part, Tile};
use crate::partgen::generate;
use pixbots_core::hex::HexCoord;
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Backpack,
    ArmPack,
    Arm,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: Kind,
    /// The maker whose field shape it has (an index into `stock::NAMES`).
    pub maker: usize,
    pub blurb: &'static str,
    /// The parts it fits: one for a backpack or an arm, two (left, right) for an arm pack.
    pub parts: Vec<Part>,
    /// How much it does, in points (see `par`).
    pub value: u32,
}

/// What a typical item of the kind does, in value points; an item's price is its kind's base plus the extra it does beyond that.
pub fn par(kind: Kind) -> u32 {
    match kind {
        Kind::Backpack => 20,
        Kind::ArmPack => 10,
        Kind::Arm => 4,
    }
}

impl Item {
    /// The shop price in cents: a backpack 29.99, an arm pack 8.95, an arm 5.95, each plus 50 cents (rounded to whole dollars) per value point beyond par.
    pub fn price_cents(&self) -> u32 {
        let (base, end) = match self.kind {
            Kind::Backpack => (3000, 1),
            Kind::ArmPack => (900, 5),
            Kind::Arm => (600, 5),
        };
        let extra = self.value.saturating_sub(par(self.kind)) * 50;
        (base + (extra + 50) / 100 * 100) - end
    }

    /// What it costs in prize money: 1 money for every 5 cents of shelf price (a backpack about 600, an arm pack about 180, an arm about 120; a wave earns
    /// 20 plus 2 a wave, 120 at most, so a backpack is some ten waves' wages at wave 20 and five from wave 50).
    pub fn cost(&self) -> u32 {
        self.price_cents().div_ceil(5)
    }

    pub fn price(&self) -> String {
        let c = self.price_cents();
        format!("${}.{:02}", c / 100, c % 100)
    }
}

fn first_on_ray(field: &HashSet<HexCoord>, taken: &HashSet<HexCoord>, from: HexCoord, dir: usize) -> Option<HexCoord> {
    let mut h = from.neighbor(dir);
    for _ in 0..12 {
        if field.contains(&h) && !taken.contains(&h) {
            return Some(h);
        }
        if !field.contains(&h) {
            return None; // off the field: the ray has ended
        }
        h = h.neighbor(dir);
    }
    None
}

/// A backpack of `maker`'s field, rarity `rarity`, with a Microcore in the middle and each of `systems` on a line out from it. `None` if the shape has no room.
fn pack(maker: usize, rarity: u8, systems: Vec<Tile>) -> Option<Part> {
    let mut part = generate(BodySlot::Backpack, rarity, maker, 1)?;
    let field: HashSet<HexCoord> = part.hexes.iter().copied().collect();
    let taken: HashSet<HexCoord> = part.fixed_sinks.iter().copied().collect();
    // the reactor sits on the hex with the most open lines to other hexes (ties: nearest the middle of the field)
    let (cx, cy) = {
        let n = part.hexes.len() as f32;
        (part.hexes.iter().map(|h| h.q as f32 + h.r as f32 * 0.5).sum::<f32>() / n, part.hexes.iter().map(|h| h.r as f32 * 0.866).sum::<f32>() / n)
    };
    let mut best: Option<(usize, f32, HexCoord)> = None;
    for h in &part.hexes {
        if taken.contains(h) {
            continue;
        }
        let lines = (0..6).filter(|d| first_on_ray(&field, &taken, *h, *d).is_some()).count();
        let off = ((h.q as f32 + h.r as f32 * 0.5) - cx).powi(2) + ((h.r as f32 * 0.866) - cy).powi(2);
        if best.is_none_or(|(l, o, b)| lines > l || (lines == l && (off < o || (off == o && (h.q, h.r) < (b.q, b.r))))) {
            best = Some((lines, off, *h));
        }
    }
    let (_, _, core_at) = best?;
    let mut used: HashSet<HexCoord> = taken.clone();
    used.insert(core_at);
    let mut faces: Vec<u8> = Vec::new();
    let mut placed: Vec<Tile> = Vec::new();
    for mut t in systems {
        let found = (0..6).filter(|d| !faces.contains(&(*d as u8))).find_map(|d| first_on_ray(&field, &used, core_at, d).map(|h| (d, h)));
        let (d, h) = found?;
        faces.push(d as u8);
        t.coord = h;
        used.insert(h);
        placed.push(t);
    }
    let mut core = Tile::fresh("Microcore", rarity);
    core.coord = core_at;
    core.syn = Some(0);
    if faces.len() > crate::flow::max_faces("Microcore", rarity) {
        return None;
    }
    core.faces = faces;
    part.tiles.push(core);
    part.tiles.extend(placed);
    Some(part)
}

fn tile(kind: &str, rarity: u8) -> Tile {
    Tile::fresh(kind, rarity)
}

/// An arm fitted out with `route` placed in order along its ray from the intake (amplifiers, infusers) before the mount, and optionally an Accumulator beside
/// the mount set to `charge`.
fn arm(slot: BodySlot, maker: usize, rarity: u8, route: &[Tile], accumulator: Option<(u8, u16)>) -> Option<Part> {
    let mut part = generate(slot, rarity, maker, 1)?;
    let sign = if slot == BodySlot::RightArm { 1 } else { -1 };
    for (i, t) in route.iter().enumerate() {
        let mut t = t.clone();
        t.coord = HexCoord::new(sign * (i as i32 + 1), 0);
        if part.tiles.iter().any(|x| x.coord == t.coord) {
            return None;
        }
        part.tiles.push(t);
    }
    if let Some((acc_rarity, charge)) = accumulator {
        let mi = part.tiles.iter().position(|t| t.tile_type == "Weapon Mount")?;
        let at = part.tiles[mi].coord;
        let field: HashSet<HexCoord> = part.hexes.iter().copied().collect();
        let spot = (0..6).map(|d| at.neighbor(d)).find(|h| field.contains(h) && !part.fixed_sinks.contains(h) && !part.tiles.iter().any(|t| t.coord == *h))?;
        let mut a = tile("Accumulator", acc_rarity);
        a.coord = spot;
        part.tiles.push(a);
        let cap = crate::shots::accumulator_cap(acc_rarity);
        part.tiles[mi].charge = charge.min(cap);
    }
    Some(part)
}

fn infuser(element: u8, rarity: u8) -> Tile {
    let mut t = tile("Elemental Infuser", rarity);
    t.syn = Some(element);
    t
}

/// A few words on what it does, for a shop row.
pub fn tagline(id: &str) -> &'static str {
    match id {
        "medic_pack" => "HEALS YOU AND JAMS THE ENEMY",
        "hangar_pack" => "TWO DRONES IN THE BOX",
        "bulwark_pack" => "MASSIVE SHIELDS",
        "ghost_pack" => "A CLOAK",
        "twin_cannons" => "A MATCHED PAIR",
        "hunter_arms" => "SEEKING GIANT AND PIERCING GUN",
        "siege_arms" => "CHARGED 4X BLASTS",
        "rapid_arm" => "FAST AND LIGHT",
        "heavy_arm" => "SLOW AND HEAVY",
        "charged_arm" => "A 2X CHARGED BLAST",
        _ => "",
    }
}

/// The Siege as a first bot's arms (the shop's Siege Arms, built for a Legendary bot, would start a new game at the shot cap): two amplifiers and a mount of
/// the lowest rarities, each with an Uncommon Accumulator beside it charged to bank four volleys. Left arm, then right.
pub fn starter_siege() -> Vec<Part> {
    // two amplifiers and an infuser set to explosion feed each arm's gun: heavy, slow, bursting shells. No Accumulator and no banked volleys:
    // banking energy is Prime Circuits' own (the user, 2026-11-27: free accumulators undermine the maker who does accumulators)
    let amp = || tile("Amplifier", 0);
    let boom = || {
        let mut t = tile("Elemental Infuser", 0);
        t.syn = Some(6);
        t
    };
    [BodySlot::LeftArm, BodySlot::RightArm]
        .into_iter()
        .filter_map(|slot| arm(slot, 6, 0, &[amp(), amp(), boom()], None))
        .map(|mut part| {
            // the gun is a Missile Rack set to AREA: its shell flies straight and goes off in a wide blast
            if let Some(t) = part.tiles.iter_mut().find(|t| t.tile_type == "Weapon Mount") {
                let mut rack = tile("Missile Rack", t.rarity);
                rack.coord = t.coord;
                rack.mode = 1;
                *t = rack;
            }
            part
        })
        .collect()
}

/// Every item the shop sells.
pub fn all() -> Vec<Item> {
    let amp = |r: u8| tile("Amplifier", r);
    let mut out: Vec<Item> = Vec::new();
    let mut add = |id: &'static str, name: &'static str, kind: Kind, maker: usize, blurb: &'static str, parts: Option<Vec<Part>>, value: u32| {
        if let Some(parts) = parts {
            out.push(Item { id, name, kind, maker, blurb, parts, value });
        }
    };
    // --- backpacks: whole systems, the accessory that goes with the game ---
    let bay = |r: u8| {
        let mut t = tile("Drone Bay", r);
        t.loadout = Some(Box::new(crate::bay::starter_loadout(r)));
        t
    };
    add(
        "medic_pack",
        "Field Medic Pack",
        Kind::Backpack,
        7,
        "A heal beacon and two jammers on their own reactor: mends you as you fight and fouls the enemy's aim.",
        pack(7, 3, vec![tile("Heal Beacon", 3), tile("Jammer Module", 3), tile("Jammer Module", 3)]).map(|p| vec![p]),
        20,
    );
    add(
        "hangar_pack",
        "Hangar Pack",
        Kind::Backpack,
        4,
        "Two drone bays with their drones in the box: two companions on the field from the first wave.",
        pack(4, 3, vec![bay(3), bay(3)]).map(|p| vec![p]),
        22,
    );
    add(
        "bulwark_pack",
        "Bulwark Pack",
        Kind::Backpack,
        1,
        "Six Mythic shield generators on a Mythic reactor: a massive shield that soaks whatever the table throws at you.",
        pack(1, 4, (0..6).map(|_| tile("Shield Generator", 4)).collect()).map(|p| vec![p]),
        30,
    );
    add(
        "ghost_pack",
        "Ghost Pack",
        Kind::Backpack,
        2,
        "A cloak generator: enemies lose you unless they are almost on top of you.",
        pack(2, 3, vec![tile("Cloak Generator", 4)]).map(|p| vec![p]),
        20,
    );
    // --- arm packs: two arms that work together ---
    let twin = |slot, r| arm(slot, 3, r, &[amp(r), amp(r)], None);
    let pair = |l: Option<Part>, r: Option<Part>| l.zip(r).map(|(l, r)| vec![l, r]);
    add(
        "twin_cannons",
        "Twin Cannon Arms",
        Kind::ArmPack,
        3,
        "A matched pair: two amplifiers and a mount each.",
        pair(twin(BodySlot::LeftArm, 2), twin(BodySlot::RightArm, 2)),
        10,
    );
    add(
        "hunter_arms",
        "Hunter Arms",
        Kind::ArmPack,
        5,
        "A seeking giant on the left, a piercing machine gun on the right (set the reactor to raw): the first bot the shop ever sold.",
        pair(arm(BodySlot::LeftArm, 5, 2, &[infuser(9, 2), amp(2), amp(2)], None), arm(BodySlot::RightArm, 5, 2, &[infuser(8, 1), infuser(8, 1)], None)),
        16,
    );
    add(
        "siege_arms",
        "Siege Arms",
        Kind::ArmPack,
        6,
        "Two heavy mounts each beside an Accumulator, charged to bank four volleys into one blast.",
        pair(arm(BodySlot::LeftArm, 6, 3, &[amp(3), amp(3), amp(3)], Some((3, 4))), arm(BodySlot::RightArm, 6, 3, &[amp(3), amp(3), amp(3)], Some((3, 4)))),
        18,
    );
    // --- single arms ---
    add("rapid_arm", "Rapid Arm", Kind::Arm, 3, "No amplifiers: a light mount that fires fast.", arm(BodySlot::RightArm, 3, 1, &[], None).map(|p| vec![p]), 4);
    add(
        "heavy_arm",
        "Heavy Arm",
        Kind::Arm,
        1,
        "Three amplifiers into a mount: slow, heavy shots.",
        arm(BodySlot::LeftArm, 1, 2, &[amp(2), amp(2), amp(2)], None).map(|p| vec![p]),
        4,
    );
    add(
        "charged_arm",
        "Charged Arm",
        Kind::Arm,
        6,
        "A mount with an Accumulator beside it, charged to bank two volleys into one blast.",
        arm(BodySlot::LeftArm, 6, 2, &[amp(2), amp(2)], Some((1, 2))).map(|p| vec![p]),
        6,
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flow::simulate_build;

    fn starter() -> crate::model::Build {
        crate::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap()
    }

    fn fitted(item: &Item) -> crate::model::Build {
        let mut b = starter();
        for p in &item.parts {
            b = crate::share::graft(&b, p);
        }
        b
    }

    fn item(id: &str) -> Item {
        all().into_iter().find(|i| i.id == id).unwrap_or_else(|| panic!("{id} is in the catalog"))
    }

    #[test]
    fn the_whole_catalog_builds_and_every_item_is_what_its_kind_says() {
        let all = all();
        assert_eq!(all.len(), 10, "four backpacks, three arm packs, three arms");
        for i in &all {
            let want = match i.kind {
                Kind::Backpack => vec![BodySlot::Backpack],
                Kind::ArmPack => vec![BodySlot::LeftArm, BodySlot::RightArm],
                Kind::Arm => vec![],
            };
            if i.kind == Kind::Arm {
                assert!(matches!(i.parts[0].slot, BodySlot::LeftArm | BodySlot::RightArm), "{}", i.id);
                assert_eq!(i.parts.len(), 1);
            } else {
                assert_eq!(i.parts.iter().map(|p| p.slot).collect::<Vec<_>>(), want, "{}", i.id);
            }
        }
        let mut ids: Vec<&str> = all.iter().map(|i| i.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 10);
    }

    #[test]
    fn prices_follow_what_a_component_does() {
        let p = |id: &str| item(id).price_cents();
        assert_eq!(p("medic_pack"), 2999, "the backpack is the 29.99 accessory");
        assert_eq!(p("twin_cannons"), 895, "an arm pack is 8.95");
        assert_eq!(p("rapid_arm"), 595, "an arm is 5.95");
        assert!(p("bulwark_pack") > p("medic_pack"), "massive shields do more");
        assert!(p("hunter_arms") > p("twin_cannons") && p("siege_arms") > p("hunter_arms"), "the special packs cost more");
        assert!(p("charged_arm") > p("rapid_arm"));
        assert_eq!(item("medic_pack").price(), "$29.99");
        assert_eq!(item("rapid_arm").price(), "$5.95");
        assert!(item("medic_pack").cost() > 4 * item("rapid_arm").cost(), "a backpack is several arms' worth");
    }

    #[test]
    fn the_support_pack_heals_and_jams_the_hangar_pack_brings_two_drones_the_bulwark_a_massive_shield_and_the_ghost_a_cloak() {
        let medic = fitted(&item("medic_pack"));
        let f = simulate_build(&medic);
        assert!(crate::heal::beacon(&medic, &f).is_some(), "a heal beacon that gets energy");
        assert!(crate::jammer::jammer(&medic, &f).is_some(), "and a jammer");
        let hangar = fitted(&item("hangar_pack"));
        let f = simulate_build(&hangar);
        let drones = crate::bay::drone_specs(&hangar, &f);
        assert_eq!(drones.len(), 2, "two drones in the box");
        assert!(drones.iter().all(|d| d.2.is_some()), "both armed");
        let bulwark = fitted(&item("bulwark_pack"));
        let f = simulate_build(&bulwark);
        let share = crate::shield::pool_share(&bulwark, &f);
        assert!(share > 0.8, "a massive shield: {share}");
        let plain = crate::shield::pool_share(&starter(), &simulate_build(&starter()));
        assert!(share > plain + 0.7, "{share} vs {plain}");
        let ghost = fitted(&item("ghost_pack"));
        assert!(crate::cloak::cloak(&ghost, &simulate_build(&ghost)).is_some(), "a cloak");
    }

    #[test]
    fn every_arm_in_the_shop_fires_when_fitted_and_the_special_packs_do_their_trick() {
        for i in all().iter().filter(|i| matches!(i.kind, Kind::ArmPack | Kind::Arm)) {
            let b = fitted(i);
            let f = simulate_build(&b);
            for p in &i.parts {
                let got: f64 = f.outputs.iter().filter(|o| o.part == p.slot && o.kind == crate::flow::OutputKind::Weapon).map(|o| o.magnitude).sum();
                assert!(got > 0.0, "{}: the {:?} mount gets energy", i.id, p.slot);
            }
        }
        let siege = item("siege_arms");
        assert!(siege.parts.iter().all(|p| p.tiles.iter().any(|t| t.tile_type == "Weapon Mount" && t.charge == 4)), "charged to 4x");
        assert!(siege.parts.iter().all(|p| p.tiles.iter().any(|t| t.tile_type == "Accumulator")));
        // an arm's mount is its own rarity
        let heavy = item("heavy_arm");
        assert_eq!(heavy.parts[0].tiles.iter().find(|t| t.tile_type == "Weapon Mount").unwrap().rarity, heavy.parts[0].rarity);
    }
}
