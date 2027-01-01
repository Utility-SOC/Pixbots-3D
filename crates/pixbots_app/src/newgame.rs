//! The new-game flow: a title screen, Frank's welcome at the counter, then you pick your first bot (a maker, then one of two starting builds) and land in the
//! garage. Keyboard driven like the pause menu (Up and Down choose, Enter picks, Esc goes back) and drawn with the same overlay, so it works whether or not the
//! mouse is captured. This file is the logic and the rows; `main.rs` feeds it keys, plays Frank's cutscene when it asks, and applies the pick.

use crate::menu::MenuView;
use pixbots_sim::Difficulty;

/// A line under each difficulty on the new-game screen, in `Difficulty::ALL` order.
const DIFFICULTY_NOTES: [&str; 6] = [
    "FEWER, GENTLER ENEMIES AND SPARE LIVES. FOR LEARNING THE GARAGE.",
    "THE TABLE AS IT IS MEANT TO BE PLAYED.",
    "MEDIUM WITH A KICK: ENEMIES GROW TOUGHER A LITTLE FASTER.",
    "BETTER-BUILT ENEMIES, MORE OF THEM, FEWER LIVES. YOUR BOT IS LOCKED THROUGH A TOURNAMENT.",
    "HARD, AND THEN SOME.",
    "THE WAR ROOM DOES NOT HOLD BACK. NEITHER DOES ANYONE ELSE.",
];
use pixbots_build::model::Build;
use winit::keyboard::KeyCode;

/// The eight makers in the shop's bay order (`pixbots_build::stock::NAMES`): the name on the sign, what they build, and the signature tile you start with.
pub struct Maker {
    pub id: &'static str,
    pub name: &'static str,
    pub line: &'static str,
    pub tile: &'static str,
}

pub const MAKERS: [Maker; 8] = [
    Maker { id: "farsight", name: "FARSIGHT OPTICS", line: "LONG BARRELS AND SHARP EYES. YOUR BOT WEARS CAMO AND BIG LENSES.", tile: "Weapon Mount" },
    Maker { id: "aegis", name: "AEGIS DYNAMICS", line: "PLATES, SHIELDS AND PAULDRONS: THE WALL YOU BUILD YOUR BOT BEHIND.", tile: "Shield Generator" },
    Maker { id: "shadow", name: "SHADOW SYSTEMS", line: "ART DECO AND ALWAYS A STEP OUT OF SIGHT. A CLOAK TO START WITH.", tile: "Cloak Generator" },
    Maker { id: "velocity", name: "VELOCITY WORKS", line: "SLEEK, FAST AND ALL WING PAULDRONS. BUILT TO NEVER STAND STILL.", tile: "Actuator" },
    Maker { id: "keeneye", name: "KEENEYE SENSING", line: "RADAR DOMES AND DRONES: A BOT THAT SEES FOR EVERYONE.", tile: "Drone Bay" },
    Maker { id: "prime", name: "PRIME CIRCUITS", line: "YELLOW, PRACTICAL AND EFFICIENT: BANK THE ENERGY, SPEND IT ALL AT ONCE.", tile: "Accumulator" },
    Maker { id: "gridwork", name: "GRIDWORK DISTRIBUTION", line: "GLOWING AMBER CONDUITS: A LOT OF POWER AND A LOT OF STYLE.", tile: "Microcore" },
    Maker { id: "heartwood", name: "HEARTWOOD BIOLOGICS", line: "BARK PLATE AND LEAF CREST. IT HEALS AS IT GOES.", tile: "Heartwood Beacon" },
];

/// The two starting builds. Both are the same chassis; they differ in the arms.
pub struct StartBuild {
    pub name: &'static str,
    pub line: &'static str,
    /// Does the bot get the Siege's arms (false = the starter's own arms, which are the Hunter's)?
    pub siege: bool,
}

pub const BUILDS: [StartBuild; 2] = [
    StartBuild {
        name: "THE HUNTER",
        line: "A SEEKING MISSILE ON THE LEFT THAT DRINKS WHAT IT HITS, A PIERCING MACHINE GUN ON THE RIGHT. IT FINDS THEM AND PUNCHES THROUGH.",
        siege: false,
    },
    StartBuild { name: "THE SIEGE", line: "TWO HEAVY ARMS LOBBING BURSTING SHELLS: SLOW, BIG, AND EVERYTHING NEARBY FEELS IT.", siege: true },
];

/// The starting build for a pick: the starter chassis, with the Siege's arms swapped in for choice 1.
pub fn starting_build(base: &Build, build: usize) -> Build {
    if !BUILDS.get(build).is_some_and(|b| b.siege) {
        // the Hunter: the starter, its left arm's gun a seeking Missile Rack (its amplifiers and vampiric infuser make it a draining homing shot)
        let mut b = base.clone();
        if let Some(arm) = b.parts.iter_mut().find(|p| p.slot == pixbots_build::BodySlot::LeftArm) {
            if let Some(t) = arm.tiles.iter_mut().find(|t| t.tile_type == "Weapon Mount") {
                let mut rack = pixbots_build::model::Tile::fresh("Missile Rack", t.rarity);
                rack.coord = t.coord;
                rack.mode = 0; // SEEKING
                rack.groups = t.groups;
                *t = rack;
            }
        }
        return b;
    }
    let mut b = base.clone();
    for p in pixbots_build::catalog::starter_siege() {
        b = pixbots_build::share::graft(&b, &p);
    }
    b
}

/// The tinkering kit every new run starts with (the user, 2026-12-04: outside playtesters could not improve their bot, so give them spare tiles
/// to experiment with, and let auto-fill, `J`, do the routing): (tile, rarity, count), all Common. Enough to see an amplifier or a reflector
/// change the DPS in the garage summary, small enough not to outpace the first waves.
pub const TINKER_KIT: [(&str, u8, u32); 4] = [("Amplifier", 0, 4), ("Reflector", 0, 4), ("Splitter", 0, 2), ("Weapon Mount", 0, 2)];

/// One tile of a starting torso's core loop.
#[derive(Clone, Copy)]
enum Core {
    Amp,
    Ref(u8),
    Spl(u8, u8),
    /// A Rare splitter with three outputs.
    Tri(u8, u8, u8),
    /// The maker's signature tile, where the loop has to carry it (Farsight, Aegis, Shadow).
    Sig,
    /// The way back for what the head and backpack send home, and its two faces (the same one twice: one face).
    Ret(u8, u8),
}

/// The amplifier loop each maker's first torso is wired with (the user, 2026-12-13: a bigger torso, a deliberate splitter/reflector/amplifier
/// loop before the arms, and a three-way splitter for everyone): Common tiles but for that one Rare splitter. Searched again
/// 2026-12-31 (the owner: the head and backpack should condition the energy by default): every loop feeds both, takes what they send home back in
/// at its `Ret`, feeds every gun (even with the head and backpack gone), and hits about as hard as before. A hex the torso lacks is added to it.
const CORE_LOOPS: [&[(i32, i32, Core)]; 8] = {
    use Core::{Amp, Ref, Ret, Sig, Spl, Tri};
    [
        &[
            (0, -1, Amp),
            (1, -1, Amp),
            (-2, 0, Tri(0, 3, 2)),
            (-1, 0, Ref(1)),
            (-3, 1, Sig),
            (-3, 2, Ret(2, 2)),
            (-1, -1, Ref(5)),
            (1, -2, Ref(5)),
            (1, 0, Amp),
            (-1, 2, Amp),
            (-2, 1, Amp),
            (2, 0, Spl(0, 4)),
        ],
        &[
            (0, -1, Amp),
            (1, -1, Ret(3, 2)),
            (-2, 1, Tri(5, 4, 0)),
            (1, 1, Ref(5)),
            (-1, 1, Amp),
            (1, -2, Spl(3, 0)),
            (-1, -1, Sig),
            (-1, 0, Ref(2)),
            (-1, 2, Amp),
            (0, 1, Amp),
            (1, 0, Ref(2)),
        ],
        &[
            (1, -1, Tri(5, 3, 0)),
            (-1, 0, Ref(4)),
            (1, 0, Spl(2, 4)),
            (-1, 1, Amp),
            (0, 1, Amp),
            (1, 1, Ret(5, 3)),
            (-1, 2, Amp),
            (-2, 1, Spl(4, 3)),
            (-1, -1, Sig),
            (0, -1, Spl(4, 3)),
            (2, -1, Ref(4)),
        ],
        &[
            (-2, 0, Spl(5, 3)),
            (2, 0, Tri(3, 0, 1)),
            (-1, 0, Ref(4)),
            (1, -2, Sig),
            (0, -1, Ret(1, 1)),
            (-1, 1, Amp),
            (0, 1, Amp),
            (-2, 1, Ref(1)),
            (1, 1, Amp),
            (1, 0, Ref(2)),
            (-1, 2, Amp),
            (-1, -1, Spl(3, 5)),
        ],
        &[
            (1, -1, Amp),
            (1, -2, Tri(3, 4, 0)),
            (1, 0, Ref(4)),
            (-1, 0, Spl(1, 5)),
            (1, 1, Ret(5, 3)),
            (2, -1, Amp),
            (0, -1, Spl(0, 3)),
            (-1, 1, Amp),
            (-1, -1, Ref(5)),
            (-1, 2, Amp),
        ],
        &[
            (-1, 0, Ret(2, 5)),
            (1, 0, Ref(4)),
            (-2, 1, Ref(1)),
            (0, 1, Amp),
            (2, -1, Ref(4)),
            (1, 1, Tri(5, 4, 3)),
            (-1, -1, Spl(5, 3)),
            (0, -1, Amp),
            (1, -2, Amp),
            (1, -1, Amp),
        ],
        &[(-1, 0, Amp), (-3, 1, Sig), (2, 1, Tri(2, 0, 4)), (1, 1, Spl(4, 5)), (0, -1, Ret(5, 1)), (1, -2, Spl(0, 3))],
        &[(2, -1, Ret(1, 3)), (1, 0, Tri(2, 4, 5)), (-1, 0, Ref(4)), (1, -2, Spl(0, 3)), (1, -1, Amp), (-1, 2, Amp), (-1, 1, Amp), (0, -1, Amp), (-2, 1, Amp)],
    ]
};

/// Where a hex of `core` lies under an arm link, both arm links move one hex further out along their row: the loop feeds them from there.
fn move_links_out(b: &mut Build, core: &[(i32, i32, Core)]) {
    let Some(torso) = b.parts.iter_mut().find(|p| p.slot == pixbots_build::BodySlot::Torso) else { return };
    let is_link = |t: &pixbots_build::model::Tile| t.tile_type.ends_with("Arm Link") && t.coord.r == 0;
    if !torso.tiles.iter().any(|t| is_link(t) && core.iter().any(|&(q, r, _)| (q, r) == (t.coord.q, t.coord.r))) {
        return;
    }
    for t in torso.tiles.iter_mut().filter(|t| is_link(t)) {
        let to = pixbots_build::HexCoord::new(t.coord.q + t.coord.q.signum(), 0);
        torso.fixed_sinks.iter_mut().filter(|s| **s == t.coord).for_each(|s| *s = to);
        t.coord = to;
        if !torso.hexes.contains(&to) {
            torso.hexes.push(to);
        }
    }
}

/// Swap the torso's amplifiers, reflectors and splitters for the maker's core loop.
fn wire_core(b: &mut Build, maker: usize, signature: Option<&str>) {
    if let Some(torso) = b.parts.iter_mut().find(|p| p.slot == pixbots_build::BodySlot::Torso) {
        // the torso is the full two rings (the user, 2026-12-13: a bigger torso): energy also crosses its empty hexes, and the loops count on it
        for q in -2i32..=2 {
            for r in -2i32..=2 {
                let h = pixbots_build::HexCoord::new(q, r);
                if (q + r).abs() <= 2 && !torso.hexes.contains(&h) {
                    torso.hexes.push(h);
                }
            }
        }
        lay_core(torso, CORE_LOOPS[maker % CORE_LOOPS.len()], signature);
    }
    condition_ends(b, Some(maker));
}

/// Lay `core` on a torso in place of its amplifiers, reflectors and splitters.
/// `signature` names the tile a `Sig` hex takes (none: the hex is left empty).
fn lay_core(torso: &mut pixbots_build::model::Part, core: &[(i32, i32, Core)], signature: Option<&str>) {
    use pixbots_build::model::Tile;
    use pixbots_build::returns::{self, RETURN};
    torso.tiles.retain(|t| !matches!(t.tile_type.as_str(), "Amplifier" | "Reflector" | "Splitter" | RETURN));
    for &(q, r, core) in core {
        let mut tile = match core {
            Core::Amp => Tile::fresh("Amplifier", 0),
            Core::Ref(rotation) => Tile { rotation, ..Tile::fresh("Reflector", 0) },
            Core::Spl(x, y) => Tile { faces: vec![x, y], ..Tile::fresh("Splitter", 0) },
            Core::Tri(x, y, z) => Tile { faces: vec![x, y, z], ..Tile::fresh("Splitter", 2) },
            Core::Sig => match signature {
                Some(name) => Tile::fresh(name, SIGNATURE_RARITY),
                None => continue,
            },
            Core::Ret(x, y) => {
                let faces = if x == y { vec![x] } else { vec![x, y] };
                Tile { faces, is_fixed: true, ..Tile::fresh(RETURN, torso.rarity) }
            }
        };
        tile.coord = pixbots_build::HexCoord::new(q, r);
        if !torso.hexes.contains(&tile.coord) {
            torso.hexes.push(tile.coord);
        }
        if !torso.tiles.iter().any(|t| t.coord == tile.coord) {
            torso.tiles.push(tile);
        }
    }
    // a loop that says nothing of the way back still gets one
    returns::fit(torso);
}

/// The way through each maker's first backpack, in from the torso and home again: the most any four tiles make of the energy (found by trying them
/// all). Farsight's and Prime's shapes have room to turn it round only.
const PACK_LOOPS: [&[(i32, i32, Core)]; 8] = {
    use Core::{Amp, Ref};
    const WIDE: &[(i32, i32, Core)] = &[(0, -1, Ref(3)), (0, 0, Amp), (1, 0, Ref(2)), (0, 1, Ref(2))];
    const TURN: &[(i32, i32, Core)] = &[(0, 0, Ref(2))];
    [TURN, &[(1, -1, Ref(4)), (0, 0, Amp), (1, 0, Ref(4))], WIDE, WIDE, WIDE, TURN, WIDE, &[(-1, -1, Ref(4)), (0, -1, Ref(5)), (-1, 0, Amp), (0, 0, Ref(4))]]
};

/// Route a bare head and backpack: in from the torso, past what amplifiers fit, and home again (`maker`: whose shapes they are).
fn condition_ends(b: &mut Build, maker: Option<usize>) {
    use pixbots_build::autofill::{autofill, Goal, Options, StockItem};
    use pixbots_build::BodySlot::{Backpack, Head};
    for part in b.parts.iter_mut().filter(|p| matches!(p.slot, Head | Backpack)) {
        let laid = |t: &pixbots_build::model::Tile| matches!(t.tile_type.as_str(), "Reflector" | "Amplifier" | "Splitter");
        if part.tiles.iter().any(laid) {
            continue;
        }
        if let (Backpack, Some(m)) = (part.slot, maker) {
            for &(q, r, core) in PACK_LOOPS[m % PACK_LOOPS.len()] {
                let mut t = match core {
                    Core::Ref(rotation) => pixbots_build::model::Tile { rotation, ..pixbots_build::model::Tile::fresh("Reflector", 0) },
                    _ => pixbots_build::model::Tile::fresh("Amplifier", 0),
                };
                t.coord = pixbots_build::HexCoord::new(q, r);
                if part.hexes.contains(&t.coord) && part.tile_index_at(t.coord).is_none() {
                    part.tiles.push(t);
                }
            }
            continue;
        }
        let mut best: Option<(f64, pixbots_build::model::Part)> = None;
        for face in 0..6u8 {
            let mut p = part.clone();
            p.tiles.iter_mut().filter(|t| t.tile_type == "Energy Intake").for_each(|t| t.faces = vec![face]);
            let mut o = Options::new(Goal::Returns);
            o.incoming = vec![pixbots_build::flow::probe_packet(1.0, 0)];
            let plan = autofill(&p, &[StockItem::new("Amplifier", 0, 2), StockItem::new("Reflector", 0, 3)], &o);
            if plan.after > best.as_ref().map_or(0.0, |x| x.0) {
                best = Some((plan.after, plan.part));
            }
        }
        if let Some((_, p)) = best {
            *part = p;
        }
    }
}

/// The starting build shaped by the chosen manufacturer's 2D geometry (`partgen::generate`).
pub fn starting_build_for_maker(base: &Build, build: usize, maker: usize) -> Build {
    let mut b = shaped_for_maker(base, build, maker);
    wire_core(&mut b, maker, None);
    b
}

/// The maker's shapes with the starter's pieces routed on them, before the core loop goes in.
fn shaped_for_maker(base: &Build, build: usize, maker: usize) -> Build {
    let mut b = starting_build(base, build);
    // the head and backpack are routed for the maker's own shapes (`condition_ends`)
    for p in b.parts.iter_mut().filter(|p| matches!(p.slot, pixbots_build::BodySlot::Head | pixbots_build::BodySlot::Backpack)) {
        p.tiles.retain(|t| t.is_fixed || pixbots_build::flow::is_link(&t.tile_type));
    }
    // the torso pieces the core loops were searched with, whatever the plain starter's torso holds
    if let Some(torso) = b.parts.iter_mut().find(|p| p.slot == pixbots_build::BodySlot::Torso) {
        lay_core(
            torso,
            &[(-1, 0, Core::Spl(1, 3)), (1, 0, Core::Ref(2)), (-1, 1, Core::Amp), (0, 1, Core::Amp), (1, 1, Core::Spl(1, 3)), (-1, 2, Core::Amp)],
            None,
        );
    }
    for part in &mut b.parts {
        let Some(gen) = pixbots_build::partgen::generate(part.slot, part.rarity, maker, 1) else { continue };
        let is_plumbing = |t: &pixbots_build::model::Tile| {
            t.is_fixed || pixbots_build::flow::is_link(&t.tile_type) || t.tile_type == "Core Reactor" || t.tile_type == "Energy Intake"
        };
        let mut tiles = gen.tiles.clone();
        // the starter's reactor feeds both arms (east and west faces); the generated one feeds only east, which left the other arm dark
        // and at the starter's rarity (the generated one took the part's own, a rarity lower, and made half the energy)
        if let Some((old_faces, old_rarity)) = part.tiles.iter().find(|t| t.tile_type == "Core Reactor").map(|t| (t.faces.clone(), t.rarity)) {
            for t in tiles.iter_mut().filter(|t| t.tile_type == "Core Reactor") {
                t.faces = old_faces.clone();
                t.rarity = old_rarity;
            }
        }
        // a generated arm comes with a mount of its own, on a hex the plumbing reaches: the starter's weapon takes that hex (and the generated mount
        // goes), so the part keeps the starter's number of guns and the gun sits where the energy gets in
        let is_gun = |t: &pixbots_build::model::Tile| matches!(t.tile_type.as_str(), "Weapon Mount" | "Missile Rack");
        let mut guns: Vec<pixbots_build::model::Tile> = part.tiles.iter().filter(|t| is_gun(t)).cloned().collect();
        let mut seated: Vec<pixbots_build::model::Tile> = Vec::new();
        if !guns.is_empty() {
            let free_mounts: Vec<pixbots_build::model::Tile> = tiles.iter().filter(|t| is_gun(t)).cloned().collect();
            tiles.retain(|t| !is_gun(t));
            for slot_tile in free_mounts {
                if guns.is_empty() {
                    break;
                }
                let mut g = guns.remove(0);
                g.coord = slot_tile.coord;
                seated.push(g);
            }
            tiles.extend(seated);
        }
        for t in part.tiles.iter().filter(|t| !is_plumbing(t) && !is_gun(t)).chain(guns.iter()) {
            if gen.hexes.contains(&t.coord) && !tiles.iter().any(|u| u.coord == t.coord) {
                tiles.push(t.clone());
            } else if let Some(free) = gen.hexes.iter().copied().find(|h| !tiles.iter().any(|u| u.coord == *h)) {
                let mut moved = t.clone();
                moved.coord = free;
                tiles.push(moved);
            }
        }
        part.name = gen.name;
        part.hexes = gen.hexes;
        part.fixed_sinks = gen.fixed_sinks;
        part.tiles = tiles;
    }
    move_links_out(&mut b, CORE_LOOPS[maker % CORE_LOOPS.len()]);
    // the hand-routed starter's amplifiers and reflectors no longer line up with the new shapes (tiles that did not fit were moved to the first free
    // hex), so lay the routes again on the maker's own grids with the same pieces; never worse than leaving it (2026-12-04: the reshaped starters
    // fed one of their two mounts)
    pixbots_build::autofill::rebuild(&b, None, &[], None).build
}

/// Which maker's shapes the bot wears: the one whose generated parts match the most of its parts (several makers share a torso); none if no part matches.
pub fn maker_of(build: &Build) -> Option<usize> {
    let score = |m: usize| build.parts.iter().filter(|p| pixbots_build::partgen::generate(p.slot, p.rarity, m, 1).is_some_and(|g| g.hexes == p.hexes)).count();
    (0..MAKERS.len()).map(|m| (score(m), m)).filter(|(n, _)| *n > 0).max_by_key(|(n, m)| (*n, std::cmp::Reverse(*m))).map(|(_, m)| m)
}

/// The bot a Field Manual recipe describes (0 the Hunter, 1 the Siege, 2 Frost and Flame), in the shapes of `maker` (none: the plain starter's).
pub fn recipe_bot(base: &Build, recipe: usize, maker: Option<usize>) -> Build {
    let which = usize::from(recipe == 1);
    let mut b = match maker {
        Some(m) => first_bot(base, which, m).0,
        None => starting_build(base, which),
    };
    if recipe == 2 {
        // the left arm burns, the right arm chills: its gun a plain mount, every infuser on an arm set to that arm's element
        for part in &mut b.parts {
            let syn = match part.slot {
                pixbots_build::BodySlot::LeftArm => 1,
                pixbots_build::BodySlot::RightArm => 2,
                _ => continue,
            };
            for t in &mut part.tiles {
                if t.tile_type == "Missile Rack" {
                    let mut m = pixbots_build::model::Tile::fresh("Weapon Mount", t.rarity);
                    (m.coord, m.groups) = (t.coord, t.groups);
                    *t = m;
                }
                if t.tile_type == "Elemental Infuser" {
                    t.syn = Some(syn);
                }
            }
        }
        // the arms are routed again for their elements; the torso keeps its core loop
        let torso = b.part(pixbots_build::BodySlot::Torso).cloned();
        b = pixbots_build::autofill::rebuild(&b, None, &[], None).build;
        if let (Some(torso), Some(p)) = (torso, b.parts.iter_mut().find(|p| p.slot == pixbots_build::BodySlot::Torso)) {
            *p = torso;
        }
    }
    b
}

/// The first bot of a pick: the maker's shape and routing (`starting_build_for_maker`), its signature tile seated and fed (`pixbots_build::signature`),
/// and extra amplifiers if the tile took so much energy that the bot would hit well below the plain starter (the user, 2026-12-04: every maker's first
/// bot hits about as hard, within 15%). Returns the bot and whether the signature tile is on it (if not, it goes in the haul).
pub fn first_bot(base: &Build, build: usize, maker: usize) -> (Build, bool) {
    let tile = MAKERS[maker.min(MAKERS.len() - 1)].tile;
    let shaped = shaped_for_maker(base, build, maker);
    // the order the core loops were found in: the signature tile takes its place, then the loop is wired around it
    let in_loop = CORE_LOOPS[maker % CORE_LOOPS.len()].iter().any(|(_, _, c)| matches!(c, Core::Sig));
    let mut b = if in_loop { shaped } else { pixbots_build::signature::place(&shaped, tile, SIGNATURE_RARITY).unwrap_or(shaped) };
    wire_core(&mut b, maker, Some(tile));
    let seated = b.parts.iter().any(|p| p.tiles.iter().any(|t| t.tile_type == tile));
    if seated && signature_fed(&b, tile) {
        return (b, true);
    }
    // the loop does not pass that hex: move the tile to the free hex that is fed and changes the damage least
    for part in &mut b.parts {
        part.tiles.retain(|t| t.tile_type != tile);
    }
    let goal = pixbots_build::autofill::weapon_dps(&b);
    let mut best: Option<(f64, Build)> = None;
    for (i, part) in b.parts.iter().enumerate() {
        use pixbots_build::BodySlot::{Backpack, Head, Torso};
        if !matches!(part.slot, Torso | Head | Backpack) {
            continue;
        }
        for &h in part.hexes.iter().filter(|h| !part.tiles.iter().any(|t| t.cells().contains(h))) {
            let mut cand = b.clone();
            let mut t = pixbots_build::model::Tile::fresh(tile, SIGNATURE_RARITY);
            t.coord = h;
            cand.parts[i].tiles.push(t);
            let off = (pixbots_build::autofill::weapon_dps(&cand) - goal).abs();
            if signature_fed(&cand, tile) && best.as_ref().is_none_or(|(o, _)| off < *o) {
                best = Some((off, cand));
            }
        }
    }
    match best {
        Some((_, b)) => (b, true),
        None => (starting_build_for_maker(base, build, maker), false),
    }
}

#[cfg(test)]
/// The plain starter's damage per second for a build choice (what the makers' bots are measured against).
#[allow(dead_code)]
fn base_damage(base: &Build, build: usize) -> f64 {
    pixbots_build::autofill::weapon_dps(&starting_build(base, build)).rem_euclid(1.0e9)
}

#[cfg(test)]
/// The band the makers' first bots hit within, either way, of the plain starter's damage.
#[allow(dead_code)]
pub const PARITY_BAND: f64 = 0.15;

/// The rarity the signature tile is seated at, at most: the one the haul gives it.
pub const SIGNATURE_RARITY: u8 = 3;
#[cfg(test)]
/// The damage the first bot aims for as a share of the plain starter's (the band is 15% either way), and the most extra amplifiers it may be given.
#[allow(dead_code)]
pub const PARITY_AIM: f64 = 0.97;
#[allow(dead_code)]
pub const PARITY_MAX_EXTRA_AMPS: u32 = 10;

/// Does energy still reach a `tile` somewhere on the bot?
fn signature_fed(b: &Build, tile: &str) -> bool {
    // a Microcore makes energy rather than taking it: it is there to be judged by the damage it adds
    if tile == "Microcore" {
        return b.parts.iter().any(|p| p.tiles.iter().any(|t| t.tile_type == tile));
    }
    let f = pixbots_build::flow::simulate_build(b);
    b.parts.iter().any(|p| {
        p.tiles.iter().filter(|t| t.tile_type == tile).any(|t| f.part(p.slot).and_then(|pf| pf.cell((t.coord.q, t.coord.r))).is_some_and(|c| c.energy > 1e-9))
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Title,
    /// Frank is talking (a cutscene runs; the flow waits for it).
    Intro,
    Maker,
    /// After the maker: how hard (`pixbots_sim::Difficulty::ALL`).
    Difficulty,
    Build,
    /// The Training list (training.rs): one row a lesson.
    Training,
    /// LAN games (lan.rs): the servers found, then host one here, then look again.
    Lan,
    /// The game modes against CPU bots (modes.rs): one row a mode.
    Modes,
}

/// How many rows of a long list are shown at once.
const WINDOW: usize = 13;
/// Servers shown at once on the multiplayer screen (six more rows follow them).
const SERVERS_SHOWN: usize = 7;
/// The matches that can be hosted besides the game modes: (game type, name, one line).
const PLAIN: [(&str, &str, &str); 4] = [
    ("ffa", "Free for all", "Last bot standing. Any bot, any rarity"),
    ("teams", "Team battle", "Two sides, last team standing"),
    ("coop", "Co-op waves", "Everyone together against the waves"),
    ("carrier", "Carrier battle", "Each player commands a carrier and its air wing"),
];

/// What a key press did that the game has to act on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Nothing,
    /// The last pick again, no intro: (maker, build).
    QuickStart,
    /// A pick was made: (maker, build, difficulty index into `Difficulty::ALL`).
    Start(usize, usize, usize),
    /// Today's seeded run: start the game again with `--daily`.
    Daily,
    /// Carrier strategic RTS mode (`--carrier-mode`).
    CarrierMode,
    /// Carrier vs Carrier RTS duel (`--carrier-duel`).
    CarrierDuel,
    /// Open the list of saved runs.
    Load,
    /// The settings page (the pause menu's, opened from the title).
    Settings,
    /// Play game mode n (an index into `modes::list`); true: host it on the network for friends.
    Mode(usize, bool),
    /// Play Training lesson n (an index into the course's lessons).
    Lesson(usize),
    /// Look for LAN games (fill `servers`).
    LanLook,
    /// Join the LAN game `servers[n]`.
    LanJoin(usize),
    /// Host a plain match of this game type here and join it.
    LanHost(&'static str),
    /// The address typed in `typed`: join it (or, on the lobby's port, list the lobby's games).
    LanTyped,
    Quit,
}

#[derive(Clone, Debug)]
pub struct NewGame {
    /// On the game modes list: host the pick on the network rather than play it against bots.
    host_mode: bool,
    pub stage: Stage,
    pub sel: usize,
    maker: usize,
    /// The last pick, if there was one (it makes QUICK START appear).
    pub last: Option<(usize, usize)>,
    /// The first bot, chosen on the maker screen with Tab (P1.5): index into `BUILDS`.
    pub build: usize,
    /// Today's best daily result (wave, score), shown on the title.
    pub daily_best: Option<(u32, u32)>,
    /// The newest saved run's next wave, if there is one (it makes LOAD the first row), and how many there are.
    pub saved: Option<u32>,
    pub save_count: usize,
    /// The difficulty picked (or last picked): an index into `Difficulty::ALL`.
    pub difficulty: usize,
    /// The Training list: (row text, its right-hand note, the teacher's line for the note below).
    pub lessons: Vec<(String, String, String)>,
    /// The LAN games found: (address, row text, its right-hand note).
    pub servers: Vec<(String, String, String)>,
    /// An address being typed on the LAN list (Some while typing), and the last one typed.
    pub typing: bool,
    pub typed: String,
}

impl NewGame {
    pub fn new(last: Option<(usize, usize)>) -> NewGame {
        NewGame {
            stage: Stage::Title,
            sel: 0,
            maker: 0,
            last,
            build: last.map_or(0, |l| l.1.min(BUILDS.len() - 1)),
            daily_best: None,
            saved: None,
            save_count: 0,
            difficulty: 1,
            lessons: Vec::new(),
            servers: Vec::new(),
            typing: false,
            typed: String::new(),
            host_mode: false,
        }
    }

    /// Start at a later screen (screenshots: `--new-game-at maker` or `build`).
    pub fn at(last: Option<(usize, usize)>, stage: &str) -> NewGame {
        let mut g = NewGame::new(last);
        match stage {
            "maker" => {
                g.stage = Stage::Maker;
                g.sel = 1;
            }
            "build" => {
                g.stage = Stage::Build;
                g.maker = 1;
            }
            "training" => g.stage = Stage::Training,
            _ => {}
        }
        g
    }

    fn title_rows(&self) -> Vec<&'static str> {
        // the main menu (the user, 2026-11-26): load, quick start, new game, settings
        let mut r = Vec::new();
        if self.saved.is_some() {
            r.push("LOAD");
        }
        if self.last.is_some() {
            r.push("QUICK START");
        }
        r.push("NEW GAME");
        r.push("DAILY RUN");
        r.push("TRAINING");
        r.push("MULTIPLAYER");
        r.push("SETTINGS");
        r.push("QUIT GAME");
        r
    }

    fn rows(&self) -> usize {
        match self.stage {
            Stage::Title => self.title_rows().len(),
            Stage::Intro => 0,
            Stage::Maker => MAKERS.len(),
            Stage::Difficulty => Difficulty::ALL.len(),
            Stage::Build => BUILDS.len(),
            Stage::Training => self.lessons.len(),
            Stage::Lan => self.servers.len() + 6,
            Stage::Modes => self.mode_rows().len(),
        }
    }

    /// The rows of the mode screen: (name, one line). Hosting offers the plain matches first.
    fn mode_rows(&self) -> Vec<(String, String)> {
        let plain = PLAIN.iter().filter(|_| self.host_mode).map(|p| (p.1.to_string(), p.2.to_string()));
        plain.chain(crate::modes::list().into_iter().map(|m| (m.1, m.2))).collect()
    }

    /// The first row on screen of a list longer than the screen (0 elsewhere).
    fn first_row(&self) -> usize {
        match self.stage {
            Stage::Training | Stage::Modes => self.sel.saturating_sub(6).min(self.rows().saturating_sub(WINDOW)),
            // only the found servers scroll; the rows under them stay
            Stage::Lan => self.sel.min(self.servers.len()).saturating_sub(SERVERS_SHOWN - 1).min(self.servers.len().saturating_sub(SERVERS_SHOWN)),
            _ => 0,
        }
    }

    /// Frank has finished: on to the pick.
    pub fn intro_done(&mut self) {
        if self.stage == Stage::Intro {
            self.stage = Stage::Maker;
            self.sel = self.last.map_or(1, |l| l.0);
        }
    }

    /// What to draw now.
    pub fn view(&self) -> Option<MenuView> {
        let mut v = MenuView::default();
        match self.stage {
            Stage::Title => {
                v.title = "PIXBOTS".into();
                for (i, l) in self.title_rows().iter().enumerate() {
                    v.rows.push((l.to_string(), String::new(), i == self.sel));
                }
                v.note = match (self.daily_best, self.title_rows().get(self.sel).copied()) {
                    (Some((w, sc)), Some("DAILY RUN")) => format!("TODAY'S TABLE FOR EVERYONE. YOUR BEST TODAY: WAVE {w}, {sc} POINTS"),
                    (None, Some("DAILY RUN")) => "TODAY'S TABLE FOR EVERYONE: THE DATE PICKS THE SEED. NO RUN YET TODAY".to_string(),
                    (_, Some("MULTIPLAYER")) => "JOIN OR HOST ON YOUR NETWORK, PLAY THE GAME MODES AGAINST CPU BOTS, OR COMMAND A CARRIER".to_string(),
                    (_, Some("TRAINING")) => "SHORT LESSONS ON EVERYTHING: FRANK FIRST, THEN THE REGULARS. A FINISHED CHAPTER PAYS PAINT MONEY".to_string(),
                    (_, Some("LOAD")) => format!(
                        "{} SAVED RUN{}: THE NEWEST PICKS UP AT WAVE {}",
                        self.save_count.max(1),
                        if self.save_count == 1 { "" } else { "S" },
                        self.saved.unwrap_or(1)
                    ),
                    _ => "A TOY-TABLE WAR IN THE BACK OF A GAME SHOP".to_string(),
                };
                v.hint = "UP DOWN CHOOSE   ENTER PICK".into();
                v.splash = true;
            }
            Stage::Intro => return None,
            Stage::Maker => {
                v.title = "PICK YOUR MAKER".into();
                for (i, m) in MAKERS.iter().enumerate() {
                    v.rows.push((m.name.into(), m.tile.to_uppercase(), i == self.sel));
                }
                let b = &BUILDS[self.build.min(BUILDS.len() - 1)];
                v.rows.push((format!("FIRST BOT (TAB):  {}", b.name), String::new(), false));
                v.note = MAKERS[self.sel.min(MAKERS.len() - 1)].line.into();
                v.hint = "UP DOWN MAKER   TAB OTHER BOT   ENTER START   ESC BACK".into();
            }
            Stage::Difficulty => {
                v.title = format!("{}: HOW HARD?", MAKERS[self.maker.min(MAKERS.len() - 1)].name);
                for (i, d) in Difficulty::ALL.iter().enumerate() {
                    v.rows.push((
                        d.name().to_uppercase(),
                        if d.lives() == 0 { "1 LIFE".to_string() } else { format!("{} LIVES", d.lives() + 1) },
                        i == self.sel,
                    ));
                }
                v.note = DIFFICULTY_NOTES[self.sel.min(DIFFICULTY_NOTES.len() - 1)].into();
                v.hint = "UP DOWN CHOOSE   ENTER START   ESC BACK".into();
            }
            Stage::Training => {
                v.title = "TRAINING".into();
                // a window of rows round the selection (the list is longer than the overlay)
                for (i, (row, right, _)) in self.lessons.iter().enumerate().skip(self.first_row()).take(WINDOW) {
                    v.rows.push((row.clone(), right.clone(), i == self.sel));
                }
                v.note = self.lessons.get(self.sel).map_or(String::new(), |l| l.2.clone());
                v.hint = "UP DOWN CHOOSE   ENTER PLAY   ESC BACK".into();
            }
            Stage::Modes => {
                v.title = if self.host_mode { "HOST A GAME".into() } else { "GAME MODES".into() };
                let modes = self.mode_rows();
                for (i, (name, _)) in modes.iter().enumerate().skip(self.first_row()).take(WINDOW) {
                    let how = if i != self.sel {
                        ""
                    } else if self.host_mode {
                        "HOST FOR FRIENDS"
                    } else {
                        "VS CPU BOTS"
                    };
                    v.rows.push((name.to_uppercase(), how.into(), i == self.sel));
                }
                v.note = modes.get(self.sel).map_or(String::new(), |m| m.1.to_uppercase());
                v.hint = "UP DOWN CHOOSE   LEFT RIGHT CPU BOTS OR HOST   ENTER PLAY   ESC BACK".into();
            }
            Stage::Lan => {
                v.title = "MULTIPLAYER".into();
                for (i, (_, row, right)) in self.servers.iter().enumerate().skip(self.first_row()).take(SERVERS_SHOWN) {
                    v.rows.push((row.clone(), right.clone(), i == self.sel));
                }
                let n = self.servers.len();
                v.rows.push(("HOST A GAME HERE".into(), "PICK THE GAME".into(), self.sel == n));
                let typed = if self.typing { format!("{}_", self.typed) } else { self.typed.clone() };
                v.rows.push(("TYPE AN ADDRESS".into(), typed, self.sel == n + 1));
                v.rows.push(("LOOK AGAIN".into(), String::new(), self.sel == n + 2));
                v.rows.push(("GAME MODES".into(), "VS CPU BOTS".into(), self.sel == n + 3));
                v.rows.push(("CARRIER RTS".into(), "UNFINISHED".into(), self.sel == n + 4));
                v.rows.push(("CARRIER DUEL".into(), "UNFINISHED".into(), self.sel == n + 5));
                v.note = if self.typing {
                    "LETTERS, DIGITS, DOT AND DASH; SEMICOLON FOR A COLON (HOST:PORT). ENTER GO, ESC STOP. ON THE LOBBY'S PORT (47800) IT LISTS THAT LOBBY'S GAMES".into()
                } else if self.sel == n + 1 {
                    "A GAME THE NETWORK SEARCH DOES NOT FIND (ANOTHER SUBNET, A VPN), OR A LOBBY SERVER (HOST:47800)".into()
                } else if self.sel < n {
                    format!("JOIN WITH YOUR NEWEST SAVED BOT ({})", self.servers[self.sel].0)
                } else if self.sel == n {
                    "CHOOSE WHAT TO PLAY, AND FRIENDS ON YOUR NETWORK JOIN YOU".into()
                } else if self.sel == n + 4 || self.sel == n + 5 {
                    "AN EARLY VERSION WITH KNOWN FAULTS. IT IS NOT PART OF THE CAMPAIGN".into()
                } else if n == 0 {
                    "NO GAMES FOUND ON THIS NETWORK".into()
                } else {
                    String::new()
                };
                v.hint = "UP DOWN CHOOSE   ENTER PICK   ESC BACK".into();
            }
            Stage::Build => {
                v.title = format!("{}: PICK YOUR FIRST BOT", MAKERS[self.maker].name);
                for (i, b) in BUILDS.iter().enumerate() {
                    v.rows.push((b.name.into(), String::new(), i == self.sel));
                }
                v.note = BUILDS[self.sel.min(BUILDS.len() - 1)].line.into();
                v.hint = "UP DOWN CHOOSE   ENTER PICK   ESC BACK".into();
            }
        }
        Some(v)
    }

    pub fn key(&mut self, code: KeyCode) -> Outcome {
        use KeyCode::*;
        if self.stage == Stage::Lan && self.typing {
            // typing an address: the keys are its characters
            let ch = match code {
                Enter | NumpadEnter => {
                    self.typing = false;
                    return if self.typed.is_empty() { Outcome::Nothing } else { Outcome::LanTyped };
                }
                Escape => {
                    self.typing = false;
                    return Outcome::Nothing;
                }
                Backspace => {
                    self.typed.pop();
                    return Outcome::Nothing;
                }
                Period | NumpadDecimal => '.',
                Minus | NumpadSubtract => '-',
                Semicolon => ':',
                c => {
                    let name = format!("{c:?}");
                    match (name.strip_prefix("Digit").or(name.strip_prefix("Numpad")), name.strip_prefix("Key")) {
                        (Some(d), _) if d.len() == 1 => d.chars().next().unwrap_or(' '),
                        (_, Some(k)) if k.len() == 1 => k.to_ascii_lowercase().chars().next().unwrap_or(' '),
                        _ => return Outcome::Nothing,
                    }
                }
            };
            if self.typed.len() < 64 {
                self.typed.push(ch);
            }
            return Outcome::Nothing;
        }
        let n = self.rows();
        if n == 0 {
            return Outcome::Nothing;
        }
        match code {
            ArrowUp => self.sel = (self.sel + n - 1) % n,
            ArrowDown => self.sel = (self.sel + 1) % n,
            Tab | ArrowLeft | ArrowRight if self.stage == Stage::Modes => {
                // the same mode stays chosen (hosting lists the plain matches ahead of them)
                self.sel = if self.host_mode { self.sel.saturating_sub(PLAIN.len()) } else { self.sel + PLAIN.len() };
                self.host_mode = !self.host_mode;
            }
            Tab | ArrowLeft | ArrowRight if self.stage == Stage::Maker => self.build = (self.build + 1) % BUILDS.len(),
            Escape => match self.stage {
                Stage::Build => {
                    self.stage = Stage::Maker;
                    self.sel = self.maker;
                }
                Stage::Maker => {
                    self.stage = Stage::Title;
                    self.sel = 0;
                }
                Stage::Difficulty => {
                    self.stage = Stage::Maker;
                    self.sel = self.maker;
                }
                Stage::Training => {
                    self.stage = Stage::Title;
                    self.sel = self.title_rows().iter().position(|r| *r == "TRAINING").unwrap_or(0);
                }
                Stage::Modes => {
                    // back to the multiplayer screen, on the row that led here
                    self.stage = Stage::Lan;
                    self.sel = self.servers.len() + if self.host_mode { 0 } else { 3 };
                }
                Stage::Lan => {
                    self.stage = Stage::Title;
                    self.sel = self.title_rows().iter().position(|r| *r == "MULTIPLAYER").unwrap_or(0);
                }
                _ => {}
            },
            Enter | Space => match self.stage {
                Stage::Title => match self.title_rows()[self.sel] {
                    "NEW GAME" => {
                        // one maker screen with the build as a toggle (P1.5): no intro scene in the way; Frank's welcome is the garage's message
                        self.stage = Stage::Maker;
                        self.sel = self.last.map_or(1, |l| l.0);
                    }
                    "QUICK START" => return Outcome::QuickStart,
                    "LOAD" => return Outcome::Load,
                    "DAILY RUN" => return Outcome::Daily,
                    "SETTINGS" => return Outcome::Settings,
                    "TRAINING" => {
                        self.stage = Stage::Training;
                        self.sel = 0;
                    }
                    "MULTIPLAYER" => {
                        self.stage = Stage::Lan;
                        self.sel = 0;
                        return Outcome::LanLook;
                    }
                    _ => return Outcome::Quit,
                },
                Stage::Lan if self.sel == self.servers.len() || self.sel == self.servers.len() + 3 => {
                    self.host_mode = self.sel == self.servers.len();
                    self.stage = Stage::Modes;
                    self.sel = 0;
                }
                Stage::Lan => {
                    let n = self.servers.len();
                    return if self.sel < n {
                        Outcome::LanJoin(self.sel)
                    } else if self.sel == n + 4 {
                        Outcome::CarrierMode
                    } else if self.sel == n + 5 {
                        Outcome::CarrierDuel
                    } else if self.sel == n + 1 {
                        self.typing = true;
                        Outcome::Nothing
                    } else {
                        Outcome::LanLook
                    };
                }
                Stage::Maker => {
                    self.maker = self.sel;
                    self.stage = Stage::Difficulty;
                    self.sel = self.difficulty.min(Difficulty::ALL.len() - 1);
                }
                Stage::Difficulty => {
                    self.difficulty = self.sel;
                    return Outcome::Start(self.maker, self.build, self.difficulty);
                }
                Stage::Build => return Outcome::Start(self.maker, self.sel, self.difficulty),
                Stage::Training => return Outcome::Lesson(self.sel),
                Stage::Modes => {
                    return match (self.host_mode, PLAIN.get(self.sel)) {
                        (true, Some(p)) => Outcome::LanHost(p.0),
                        (true, None) => Outcome::Mode(self.sel - PLAIN.len(), true),
                        (false, _) => Outcome::Mode(self.sel, false),
                    }
                }
                Stage::Intro => {}
            },
            _ => {}
        }
        Outcome::Nothing
    }

    /// Activate a row clicked by the mouse.
    pub fn click(&mut self, row: usize) -> Outcome {
        let n = self.rows();
        let shown = self.servers.len().min(SERVERS_SHOWN);
        let row = match self.stage {
            Stage::Lan if row >= shown => row - shown + self.servers.len(),
            _ => row + self.first_row(),
        };
        if row >= n {
            return Outcome::Nothing;
        }
        if self.typing && !(self.stage == Stage::Lan && row == self.servers.len() + 1) {
            self.typing = false;
        }
        self.sel = row;
        self.key(KeyCode::Enter)
    }

    /// Go back one screen (right-click in a sub-menu).
    pub fn back(&mut self) -> Outcome {
        self.key(KeyCode::Escape)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use KeyCode::*;

    fn press(g: &mut NewGame, keys: &[KeyCode]) -> Outcome {
        let mut last = Outcome::Nothing;
        for k in keys {
            last = g.key(*k);
        }
        last
    }

    #[test]
    fn the_flow_runs_title_intro_maker_build_and_esc_steps_back() {
        let mut g = NewGame::new(None);
        assert_eq!(g.title_rows(), vec!["NEW GAME", "DAILY RUN", "TRAINING", "MULTIPLAYER", "SETTINGS", "QUIT GAME"]);
        assert_eq!(press(&mut g, &[Enter]), Outcome::Nothing, "NEW GAME goes straight to the one maker screen");
        assert_eq!(g.stage, Stage::Maker);
        assert_eq!(press(&mut g, &[Escape]), Outcome::Nothing);
        assert_eq!(g.stage, Stage::Title, "Esc steps back");
        press(&mut g, &[Enter]);
        // two presses to a maker, Tab to the other bot, Enter, then the difficulty (Medium is first highlighted) and Enter
        assert_eq!(press(&mut g, &[ArrowDown, ArrowDown, Tab, Enter]), Outcome::Nothing, "the maker leads to the difficulty");
        assert_eq!(g.stage, Stage::Difficulty);
        assert_eq!(press(&mut g, &[Escape]), Outcome::Nothing);
        assert_eq!(g.stage, Stage::Maker, "Esc steps back to the maker");
        assert_eq!(press(&mut g, &[Enter, ArrowDown, ArrowDown, Enter]), Outcome::Start(3, 1, 3), "Hard");
    }

    #[test]
    fn training_lists_the_lessons_and_esc_comes_back() {
        let mut g = NewGame::new(None);
        g.lessons = vec![("1  WALKING".into(), String::new(), "x".into()), ("1  JETS".into(), "DONE".into(), "y".into())];
        assert_eq!(press(&mut g, &[ArrowDown, ArrowDown, Enter]), Outcome::Nothing);
        assert_eq!(g.stage, Stage::Training);
        assert_eq!(g.view().unwrap().rows.len(), 2);
        assert_eq!(press(&mut g, &[ArrowDown, Enter]), Outcome::Lesson(1));
        press(&mut g, &[Escape]);
        assert_eq!((g.stage, g.title_rows()[g.sel]), (Stage::Title, "TRAINING"));
    }

    #[test]
    fn a_long_server_list_scrolls_and_the_rows_under_it_stay() {
        let mut g = NewGame::new(None);
        g.stage = Stage::Lan;
        g.servers = (0..16).map(|i| (format!("10.0.0.{i}:47810"), format!("SERVER {i}"), String::new())).collect();
        g.sel = 15;
        assert_eq!(g.first_row(), 9);
        assert_eq!(g.click(0), Outcome::LanJoin(9), "the top row shown");
        g.sel = 0;
        assert_eq!(g.click(SERVERS_SHOWN + 2), Outcome::LanLook, "LOOK AGAIN is under the servers however many there are");
    }

    #[test]
    fn multiplayer_looks_joins_hosts_any_game_and_holds_the_carrier_modes() {
        let mut g = NewGame::new(None);
        assert_eq!(press(&mut g, &[ArrowDown, ArrowDown, ArrowDown, Enter]), Outcome::LanLook);
        assert_eq!(g.stage, Stage::Lan);
        g.servers = vec![("10.0.0.2:47810".into(), "BACK ROOM".into(), String::new())];
        assert_eq!(g.view().unwrap().rows.len(), 7);
        assert_eq!(press(&mut g, &[Enter]), Outcome::LanJoin(0));
        // hosting asks what to play: the plain matches, then every game mode
        assert_eq!(press(&mut g, &[ArrowDown, Enter]), Outcome::Nothing);
        assert_eq!(g.stage, Stage::Modes);
        assert!(g.rows() >= 15, "4 plain matches, 11 built-in modes, then any the player made");
        assert_eq!(press(&mut g, &[ArrowDown, Enter]), Outcome::LanHost("teams"));
        assert_eq!(press(&mut g, &[ArrowDown, ArrowDown, ArrowDown, Enter]), Outcome::Mode(0, true));
        assert_eq!(g.click(12), Outcome::Mode(8, true), "a click picks the row on screen");
        press(&mut g, &[ArrowUp, ArrowUp, ArrowUp, ArrowUp, ArrowUp, ArrowUp]);
        assert_eq!(g.click(12), Outcome::Mode(8, true), "and on a scrolled list, that row and not the thirteenth");
        press(&mut g, &[Escape]);
        assert_eq!((g.stage, g.sel), (Stage::Lan, 1));
        // typing an address: letters, digits, dots, a colon from the semicolon; backspace mends, enter goes
        assert_eq!(
            press(
                &mut g,
                &[
                    ArrowDown, Enter, Digit1, Digit0, Period, Digit0, Period, Digit0, Period, Digit9, Semicolon, Digit4, Digit7, Digit8, Digit0, Digit1,
                    Backspace, Digit0
                ]
            ),
            Outcome::Nothing
        );
        assert_eq!(g.typed, "10.0.0.9:47800");
        assert_eq!(press(&mut g, &[Enter]), Outcome::LanTyped);
        assert!(!g.typing);
        assert_eq!(press(&mut g, &[ArrowDown, Enter]), Outcome::LanLook);
        // the game modes against CPU bots, then the two carrier modes
        assert_eq!(press(&mut g, &[ArrowDown, Enter]), Outcome::Nothing);
        assert_eq!((g.stage, g.rows()), (Stage::Modes, crate::modes::list().len()));
        assert_eq!(press(&mut g, &[ArrowDown, Enter]), Outcome::Mode(1, false));
        assert_eq!(press(&mut g, &[ArrowRight, Enter]), Outcome::Mode(1, true), "left and right switch to hosting the same mode");
        press(&mut g, &[ArrowLeft, Escape]);
        assert_eq!((g.stage, g.sel), (Stage::Lan, 4));
        assert_eq!(press(&mut g, &[ArrowDown, Enter]), Outcome::CarrierMode);
        let v = g.view().unwrap();
        assert_eq!((v.rows[5].0.as_str(), v.rows[5].1.as_str()), ("CARRIER RTS", "UNFINISHED"), "said before anyone picks it");
        assert!(v.note.contains("NOT PART OF THE CAMPAIGN"));
        assert_eq!(press(&mut g, &[ArrowDown, Enter]), Outcome::CarrierDuel);
        press(&mut g, &[Escape]);
        assert_eq!((g.stage, g.title_rows()[g.sel]), (Stage::Title, "MULTIPLAYER"));
    }

    #[test]
    fn the_tinkering_kit_is_common_small_and_auto_fill_never_makes_the_starter_worse() {
        use pixbots_build::autofill::{fill_build, StockItem};
        assert!(TINKER_KIT.iter().all(|(_, r, n)| *r == 0 && *n > 0 && *n <= 4), "Common tiles, a few of each");
        let build = pixbots_net::setup::starter();
        let stock: Vec<StockItem> = TINKER_KIT.iter().map(|(t, r, n)| StockItem::new(t, *r, *n)).collect();
        let plan = fill_build(&build, &stock, None);
        println!("starter with the kit: {:.0} -> {:.0}", plan.before, plan.after);
        assert!(plan.after >= plan.before, "auto-fill from the tinkering kit never scores below the starter");
    }

    /// Mounts that are fed, and mounts there are, in the whole bot.
    fn fed_and_total(b: &Build) -> (usize, usize) {
        let f = pixbots_build::flow::simulate_build(b);
        let mounts = b.parts.iter().flat_map(|p| p.tiles.iter()).filter(|t| matches!(t.tile_type.as_str(), "Weapon Mount" | "Missile Rack")).count();
        let fed = f.outputs.iter().filter(|o| o.kind == pixbots_build::flow::OutputKind::Weapon && o.magnitude > 0.0).count();
        (fed.min(mounts), mounts)
    }

    #[test]
    fn every_manual_recipe_fires_in_every_makers_shapes_and_the_maker_is_recognised() {
        let base = pixbots_net::setup::starter();
        for m in 0..MAKERS.len() {
            for recipe in 0..3 {
                let b = recipe_bot(&base, recipe, Some(m));
                let found = maker_of(&b).unwrap_or(usize::MAX);
                let hexes = |b: &Build| b.parts.iter().map(|p| p.hexes.clone()).collect::<Vec<_>>();
                assert_eq!(
                    hexes(&recipe_bot(&base, recipe, Some(found))),
                    hexes(&b),
                    "{} / recipe {recipe}: same shapes as the maker found ({found})",
                    MAKERS[m].id
                );
                let (fed, mounts) = fed_and_total(&b);
                assert!(mounts >= 2 && fed == mounts, "{} / recipe {recipe}: {fed} of {mounts} mounts fed", MAKERS[m].id);
            }
            let f = recipe_bot(&base, 2, Some(m));
            let syns: Vec<u8> = f.parts.iter().flat_map(|p| p.tiles.iter()).filter(|t| t.tile_type == "Elemental Infuser").filter_map(|t| t.syn).collect();
            assert!(syns.contains(&1) && syns.contains(&2), "{}: frost and flame needs a fire and an ice infuser, has {syns:?}", MAKERS[m].id);
        }
        assert_eq!(maker_of(&starting_build(&base, 0)), None, "the plain starter is no maker's");
    }

    /// Real damage per second of the fed guns.
    fn gun_dps(b: &Build) -> f32 {
        let f = pixbots_build::flow::simulate_build(b);
        pixbots_build::shots::mount_specs(b, &pixbots_build::Chassis::standard(), &f).iter().map(|m| m.damage / m.interval.max(0.01)).sum()
    }

    /// Every first bot: no gun lost or dark, the signature tile aboard and powered, a three-way splitter in the loop, and about as hard
    /// a hitter as any other (the user, 2026-12-04; the loops are the user's, 2026-12-13, and roughly double what they hit for).
    #[test]
    fn every_makers_first_bot_is_fed_uses_its_signature_tile_and_hits_about_as_hard_as_the_others() {
        let base = pixbots_net::setup::starter();
        for build in 0..BUILDS.len() {
            let (_, plain_mounts) = fed_and_total(&starting_build(&base, build));
            for m in 0..MAKERS.len() {
                let (b, seated) = first_bot(&base, build, m);
                let (name, d) = (format!("{} / {}", MAKERS[m].id, BUILDS[build].name), gun_dps(&b));
                let (fed, mounts) = fed_and_total(&b);
                println!("{name}: {d:.0} damage a second, {fed} of {mounts} guns");
                assert!(mounts >= plain_mounts && fed == mounts, "{name}: {fed} of {mounts} guns fed");
                assert!(
                    seated && b.parts.iter().any(|p| p.tiles.iter().any(|t| t.tile_type == MAKERS[m].tile)) && signature_fed(&b, MAKERS[m].tile),
                    "{name}: {} missing or dark",
                    MAKERS[m].tile
                );
                assert!(b.parts.iter().any(|p| p.tiles.iter().any(|t| t.tile_type == "Splitter" && t.faces.len() == 3)), "{name}: no three-way splitter");
                assert!((1100.0..2600.0).contains(&d), "{name}: {d:.0} damage a second");
                // the head and the backpack both take energy in and send it home
                let flow = pixbots_build::simulate_build(&b);
                let home = |slot| {
                    let to_torso = pixbots_build::flow::OutputKind::Link(pixbots_build::BodySlot::Torso);
                    flow.outputs.iter().filter(|o| o.part == slot && o.kind == to_torso).map(|o| o.magnitude).sum::<f64>()
                };
                let (head, pack) = (home(pixbots_build::BodySlot::Head), home(pixbots_build::BodySlot::Backpack));
                assert!(head > 0.5 && pack > 0.5, "{name}: the head sends home {head:.1}, the backpack {pack:.1}");
            }
        }
    }

    #[test]
    fn quit_wraps_and_quick_start_only_appears_after_a_first_pick() {
        let mut g = NewGame::new(None);
        assert_eq!(press(&mut g, &[ArrowUp, Enter]), Outcome::Quit, "up from the top wraps to quit");
        let mut g = NewGame::new(Some((4, 1)));
        assert_eq!(g.title_rows(), vec!["QUICK START", "NEW GAME", "DAILY RUN", "TRAINING", "MULTIPLAYER", "SETTINGS", "QUIT GAME"]);
        assert_eq!(press(&mut g, &[Enter]), Outcome::QuickStart);
        let mut g = NewGame::new(Some((4, 1)));
        g.saved = Some(12);
        assert_eq!(
            g.title_rows(),
            vec!["LOAD", "QUICK START", "NEW GAME", "DAILY RUN", "TRAINING", "MULTIPLAYER", "SETTINGS", "QUIT GAME"],
            "a saved run puts LOAD first"
        );
        assert_eq!(press(&mut g, &[Enter]), Outcome::Load);
        assert_eq!(press(&mut g, &[ArrowUp, ArrowUp, Enter]), Outcome::Settings);
        // a new game remembers the last pick and starts the cursor there
        let mut g = NewGame::new(Some((4, 1)));
        press(&mut g, &[ArrowDown, Enter]);
        assert_eq!((g.sel, g.build), (4, 1), "the cursor starts on the last maker and the toggle on the last build");
        assert_eq!(press(&mut g, &[Enter, Enter]), Outcome::Start(4, 1, 1), "Enter twice is the same start at Medium");
    }

    #[test]
    fn every_maker_has_a_signature_tile_the_game_knows_and_the_builds_are_real() {
        for m in &MAKERS {
            // a tile the game has: one that drops, or one of the function tiles the garage builds that loot does not drop
            let known =
                pixbots_sim::loot::TILE_TYPES.contains(&m.tile) || ["Cloak Generator", "Heal Beacon", "Heartwood Beacon", "Jammer Module"].contains(&m.tile);
            assert!(known, "{} starts with {}, which is not a tile", m.name, m.tile);
            assert!(pixbots_build::kit::by_id(m.id).is_some(), "{} has a body kit", m.id);
        }
        let ids: Vec<&str> = MAKERS.iter().map(|m| m.id).collect();
        assert_eq!(ids, pixbots_build::stock::NAMES.to_vec(), "same order as the shop's bays");
        let base = pixbots_build::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap();
        let hunter = starting_build(&base, 0);
        let siege = starting_build(&base, 1);
        assert_ne!(hunter, base);
        assert_ne!(siege, base);
        let left = hunter.part(pixbots_build::BodySlot::LeftArm).unwrap();
        assert!(left.tiles.iter().any(|t| t.tile_type == "Missile Rack" && t.mode == 0), "the Hunter's left gun is a seeking missile, as its card says");
        for b in [&hunter, &siege] {
            let f = pixbots_build::simulate_build(b);
            for slot in [pixbots_build::BodySlot::LeftArm, pixbots_build::BodySlot::RightArm] {
                let got: f64 = f.outputs.iter().filter(|o| o.part == slot && o.kind == pixbots_build::flow::OutputKind::Weapon).map(|o| o.magnitude).sum();
                assert!(got > 0.0, "{slot:?} is fed");
            }
        }
        // banking energy is Prime Circuits' own: neither first bot comes with an Accumulator or a banked charge (the user, 2026-11-27)
        for b in [&hunter, &siege] {
            assert!(!b.parts.iter().any(|p| p.tiles.iter().any(|t| t.tile_type == "Accumulator" || t.charge > 1)), "{}: no free Accumulators", b.name);
        }
        let sf = pixbots_build::simulate_build(&siege);
        let sp = pixbots_build::shots::previews(&siege, &sf);
        assert!(
            !sp.is_empty() && sp.iter().all(|p| p.kind == pixbots_sim::WeaponKind::Explosive),
            "the Siege's shells burst: {:?}",
            sp.iter().map(|p| (p.elem, p.kind)).collect::<Vec<_>>()
        );
        let specs = pixbots_build::shots::mount_specs(&siege, &pixbots_build::Chassis::standard(), &sf);
        assert!(specs.iter().all(|m| m.kind == pixbots_sim::WeaponKind::Explosive && !m.seek && m.area > 0.0), "and the sim is told so, with the wide blast");
        // neither first bot starts at the shot cap: a new game is wave 1
        for b in [&hunter, &siege] {
            let f = pixbots_build::simulate_build(b);
            for s in pixbots_build::shots::previews(b, &f) {
                assert!(s.damage < 3000.0, "a first bot's shot is {} damage", s.damage);
            }
        }
    }

    /// P1.3: every weapon the player starts with fires. Every Weapon Mount and Missile Rack of the starter and the Siege has a shot (the energy reaches it).
    #[test]
    fn every_starting_build_powers_every_mount() {
        let base = pixbots_build::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap();
        for pick in 0..BUILDS.len() {
            let b = starting_build(&base, pick);
            let flow = pixbots_build::simulate_build(&b);
            let mounts = b.parts.iter().flat_map(|p| p.tiles.iter()).filter(|t| matches!(t.tile_type.as_str(), "Weapon Mount" | "Missile Rack")).count();
            let specs = pixbots_build::shots::mount_specs(&b, &pixbots_build::Chassis::standard(), &flow);
            assert!(mounts >= 2, "{}: {mounts} mounts", BUILDS[pick].name);
            assert_eq!(specs.len(), mounts, "{}: every mount fires ({} of {mounts})", BUILDS[pick].name, specs.len());
            assert!(specs.iter().all(|m| m.damage > 0.0));
        }
    }
}
