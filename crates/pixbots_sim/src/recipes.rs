//! Terrain recipes: a family (a biome group) and a seed make a deterministic set of pieces for a table layout. Layouts follow the
//! tabletop habit: one line-of-sight-blocking centrepiece per table, flanking blockers, a ring of cover, scattered area terrain, a few
//! destructibles, and now and then a nest; then the whole thing is checked for connectivity so no part of the table is cut off.
//!
//! The art ids below are the contract with the renderer's model table (`pixbots_app::scenery::terrain`).

use crate::map::MapLayout;
use crate::rng::Rng;
use crate::terrain::{Class, NavGrid, Piece, Terrain};
use pixbots_dmath::Det as _;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    /// The original pillar lattice (the default).
    Mat,
    Farmland,
    Industrial,
    Gothic,
    Desert,
    Wetland,
    Forest,
    Cavern,
    Hyper,
    City,
    Fort,
    Canyon,
    Wizard,
    Megacity,
    Crash,
    Aftermath,
    /// A beach and a sea along one long edge, rocky islands offshore (2026-11-27: the user's water maps, where ships will sail).
    Coast,
    /// The Mythic arena (the user, 2026-11-28 and 29): a closed maze, buildings you can climb or jet onto and fight from (the first
    /// multi-level terrain), and a few large pieces of cover rather than many small ones. Its own recipe (`arena`), not the palette's.
    Arena,
}

/// Which table is played at each wave: each act (from its first wave) has a list of families, and inside an act the table moves to the next
/// family every `change_every` waves, so a run sees the shop's tables early and the wider world later (`config/tables/stages.json`).
#[derive(Clone, Debug, PartialEq)]
pub struct TablePlan {
    pub change_every: u32,
    /// (first wave of the act, its families), in wave order.
    pub acts: Vec<(u32, Vec<Family>)>,
}

impl TablePlan {
    /// The built-in plan: the shop's own tables in act one, then a landscape per act, then everything.
    pub fn standard() -> TablePlan {
        use Family::*;
        TablePlan {
            change_every: 5,
            acts: vec![
                (1, vec![Mat, Industrial, Coast, Hyper]),
                (26, vec![Farmland, Forest, Wetland]),
                (51, vec![Desert, Canyon, Fort]),
                (76, vec![Gothic, Wizard, Cavern]),
                (101, vec![City, Megacity, Crash]),
                (126, vec![Aftermath, Crash, Megacity]),
                // everything but the Mythic arena, which is kept for the Mythic league's tournaments
                (151, Family::ALL.into_iter().filter(|f| *f != Arena).collect()),
            ],
        }
    }

    /// The family at `wave`: the last act that has started, stepping through its list every `change_every` waves (Mat if the plan is empty).
    pub fn family_at(&self, wave: u32) -> Family {
        let w = wave.max(1);
        let Some((first, fams)) = self.acts.iter().filter(|(f, l)| *f <= w && !l.is_empty()).last() else { return Family::Mat };
        fams[((w - first) / self.change_every.max(1)) as usize % fams.len()]
    }
}

impl Family {
    pub const ALL: [Family; 18] = [
        Family::Mat,
        Family::Farmland,
        Family::Industrial,
        Family::Gothic,
        Family::Desert,
        Family::Wetland,
        Family::Forest,
        Family::Cavern,
        Family::Hyper,
        Family::City,
        Family::Fort,
        Family::Canyon,
        Family::Wizard,
        Family::Megacity,
        Family::Crash,
        Family::Aftermath,
        Family::Coast,
        Family::Arena,
    ];

    pub fn parse(s: &str) -> Option<Family> {
        Family::ALL.into_iter().find(|f| f.id() == s.to_ascii_lowercase())
    }

    pub fn id(self) -> &'static str {
        match self {
            Family::Mat => "mat",
            Family::Farmland => "farmland",
            Family::Industrial => "industrial",
            Family::Gothic => "gothic",
            Family::Desert => "desert",
            Family::Wetland => "wetland",
            Family::Forest => "forest",
            Family::Cavern => "cavern",
            Family::Hyper => "hyper",
            Family::City => "city",
            Family::Fort => "fort",
            Family::Canyon => "canyon",
            Family::Wizard => "wizard",
            Family::Megacity => "megacity",
            Family::Crash => "crash",
            Family::Aftermath => "aftermath",
            Family::Coast => "coast",
            Family::Arena => "arena",
        }
    }

    /// Which of G's map types fall in this family (for docs and the future map picker).
    pub fn g_maps(self) -> &'static str {
        match self {
            Family::Mat => "the plain tabletop (pillar lattice)",
            Family::Farmland => "Poppy Fields, Hilly, Lakelands",
            Family::Industrial => "Urban, Military Base, Munitions Range",
            Family::Gothic => "Keep, Crypt, Colosseum, Sports Arena",
            Family::Desert => "Desert Arches, Beach",
            Family::Wetland => "Swamp, Islands",
            Family::Forest => "Dense Forest, Mountains, Hydrothermal Park",
            Family::Cavern => "Caves, Crypt",
            Family::Hyper => "Dreamscape and the Hyper twins of every map",
            Family::City => "Urban grown up: skyscrapers, bombed blocks",
            Family::Fort => "fortifications from mission walls and star forts to a modern base",
            Family::Canyon => "Zion-style mesas, hoodoos and arches",
            Family::Wizard => "fantasy: wizard towers and standing stones",
            Family::Megacity => "Blade Runner style: a giant lit pyramid and ad towers",
            Family::Crash => "crashed spaceships and naval hulls",
            Family::Aftermath => "a battlefield just after the fight: wrecks, craters, burning hulks",
            Family::Coast => "Beach, Islands: deep water along one edge, a lighthouse, palms and rocky islets",
            Family::Arena => "the Mythic arena: a closed maze, climbable buildings, large sparse cover",
        }
    }
}

/// Deep water along a table's far long edge (+z, away from the spawn): columns of water tiles, each column reaching a different way inland so
/// the shore is ragged, with inlets here and there and rocky islets left standing in the open sea. The tiles touch, so ships have one sea.
pub const SEA_TILE: [f32; 2] = [80.0, 60.0];
fn coast_sea(pieces: &mut Vec<Piece>, layout: &MapLayout, rect: &crate::map::TableRect, r: &mut Rng) {
    let (tw, td) = (SEA_TILE[0], SEA_TILE[1]);
    let cols = ((rect.half[0] * 2.0 - 24.0) / tw).floor().max(1.0) as i32;
    let x0 = -(cols as f32) * tw * 0.5 + tw * 0.5;
    let far = rect.half[1] - 12.0 - td * 0.5; // the outermost row's centre (local z), inside the table's inset
    for c in 0..cols {
        let lx = x0 + c as f32 * tw;
        // two rows of sea (120 m); an inlet now and then reaches a row further in, never in front of the spawn
        let rows = 2 + (r.next_f32() < 0.4 && lx.abs() > 140.0) as i32;
        for k in 0..rows {
            let lz = far - k as f32 * td;
            let w = rect.to_world(lx, lz);
            // an islet stands in the open sea (the outer row) now and then
            let id = if k == 0 && r.next_f32() < 0.12 { art::ISLAND } else { art::WATER };
            let mut p = piece(id, w[0], w[1]);
            if id == art::WATER {
                p.half = [tw * 0.5, p.half[1], td * 0.5];
            }
            if fits(pieces, layout, &p, 0.0) {
                pieces.push(p);
            } else if id == art::ISLAND {
                // no room for the islet: open sea there instead
                let mut wp = piece(art::WATER, w[0], w[1]);
                wp.half = [tw * 0.5, wp.half[1], td * 0.5];
                if fits(pieces, layout, &wp, 0.0) {
                    pieces.push(wp);
                }
            }
        }
    }
}

/// Model ids (see `ART`). Generic pieces work in any family.
pub mod art {
    pub const CRATES: u16 = 10;
    pub const BARRICADE: u16 = 11;
    pub const RUBBLE_FIELD: u16 = 12;
    pub const OIL_POOL: u16 = 13;
    pub const DICE_TOWER: u16 = 14;
    pub const SANDBAGS: u16 = 15;
    pub const HAYSTACK: u16 = 20;
    pub const BARN: u16 = 21;
    pub const HEDGE: u16 = 22;
    pub const WINDMILL: u16 = 23;
    pub const MUD: u16 = 24;
    pub const CONTAINERS: u16 = 30;
    pub const COOLING_TOWER: u16 = 31;
    pub const FUEL_TANK: u16 = 32;
    pub const JERSEY: u16 = 33;
    pub const COLUMN: u16 = 40;
    pub const RUIN_SHELL: u16 = 41;
    pub const SPIRE: u16 = 42;
    pub const GRAVES: u16 = 43;
    pub const THRONE_PLINTH: u16 = 44;
    pub const OBELISK: u16 = 50;
    pub const SANDSTONE: u16 = 51;
    pub const SAND_DRIFT: u16 = 52;
    pub const MANGROVE: u16 = 60;
    pub const SHALLOWS: u16 = 61;
    pub const REEDS: u16 = 62;
    pub const BIG_TREE: u16 = 70;
    pub const BOULDER: u16 = 71;
    pub const THORNS: u16 = 72;
    pub const GEYSER: u16 = 73;
    pub const STALAGMITE: u16 = 80;
    pub const CRYSTALS: u16 = 81;
    pub const SCARAB_PILLAR: u16 = 82;
    pub const LAVA: u16 = 83;
    pub const PYLON: u16 = 90;
    pub const MONOLITH: u16 = 91;
    pub const FLOATING_ARCH: u16 = 92;
    pub const SKYSCRAPER: u16 = 110;
    pub const TWIN_TOWER: u16 = 111;
    pub const BOMBED_BLOCK: u16 = 112;
    pub const BILLBOARD_TOWER: u16 = 113;
    pub const MISSION_WALL: u16 = 120;
    pub const STAR_BASTION: u16 = 121;
    pub const TRENCH: u16 = 122;
    pub const BUNKER: u16 = 123;
    pub const RADAR_DOME: u16 = 124;
    pub const HANGAR: u16 = 125;
    pub const EARTHWORK: u16 = 126;
    pub const MESA: u16 = 130;
    pub const HOODOO: u16 = 131;
    pub const ROCK_ARCH: u16 = 132;
    pub const WIZARD_TOWER: u16 = 140;
    pub const MAGIC_CIRCLE: u16 = 141;
    pub const STANDING_STONES: u16 = 142;
    pub const PYRAMID: u16 = 150;
    pub const AD_TOWER: u16 = 151;
    pub const CRASHED_SHIP: u16 = 160;
    pub const SHIP_SCAR: u16 = 161;
    pub const WRECKED_HULL: u16 = 162;
    pub const CRATER: u16 = 163;
    pub const BURNING_WRECK: u16 = 164;
    pub const WRECK: u16 = 165;
    pub const DRAGON_BODY: u16 = 100;
    pub const DRAGON_NECK: u16 = 101;
    pub const DRAGON_HEAD: u16 = 102;
    pub const DRAGON_TAIL: u16 = 103;
    pub const WATER: u16 = 170;
    pub const ISLAND: u16 = 171;
    pub const LIGHTHOUSE: u16 = 172;
    pub const PALM: u16 = 173;
    pub const BEACH_HUT: u16 = 174;
    // the Mythic arena (`arena`): the first pieces whose tops can be stood on (`walkable`)
    pub const ARENA_BLOCK: u16 = 180;
    pub const ARENA_TIER: u16 = 181;
    pub const ARENA_STEP: u16 = 182;
    pub const MAZE_WALL: u16 = 183;
    pub const ARENA_SHIELD: u16 = 184;
}

/// One model: its name, class and default half extents (x, y, z) in metres. The renderer builds the model to fit the piece's actual box.
pub struct Art {
    pub id: u16,
    pub name: &'static str,
    pub class: Class,
    pub half: [f32; 3],
    /// Rough: speed multiplier; Hazard: damage per second; Spawner and Destructible: hit points.
    pub param: f32,
}

macro_rules! a {
    ($id:expr, $name:expr, $class:expr, [$x:expr, $y:expr, $z:expr], $p:expr) => {
        Art { id: $id, name: $name, class: $class, half: [$x, $y, $z], param: $p }
    };
}

pub const ART: &[Art] = &[
    a!(art::CRATES, "crate stack", Class::Blocker, [8.0, 7.0, 8.0], 0.0),
    a!(art::BARRICADE, "barricade", Class::Cover, [14.0, 3.0, 3.0], 0.0),
    a!(art::RUBBLE_FIELD, "rubble field", Class::Rough, [22.0, 1.0, 22.0], 0.7),
    a!(art::OIL_POOL, "oil pool", Class::Hazard, [18.0, 0.5, 18.0], 8.0),
    a!(art::DICE_TOWER, "dice tower", Class::Blocker, [6.0, 16.0, 6.0], 0.0),
    a!(art::SANDBAGS, "sandbag wall", Class::Cover, [16.0, 3.0, 3.5], 0.0),
    a!(art::HAYSTACK, "haystack", Class::Destructible, [9.0, 8.0, 9.0], 120.0),
    a!(art::BARN, "barn", Class::Blocker, [24.0, 14.0, 14.0], 0.0),
    a!(art::HEDGE, "thorn hedge", Class::Cover, [20.0, 3.0, 3.0], 0.0),
    a!(art::WINDMILL, "windmill", Class::Blocker, [10.0, 28.0, 10.0], 0.0),
    a!(art::MUD, "mud patch", Class::Rough, [24.0, 0.5, 24.0], 0.6),
    a!(art::CONTAINERS, "container stack", Class::Blocker, [14.0, 10.0, 6.0], 0.0),
    a!(art::COOLING_TOWER, "cooling tower", Class::Blocker, [14.0, 34.0, 14.0], 0.0),
    a!(art::FUEL_TANK, "fuel tank", Class::Destructible, [8.0, 10.0, 8.0], 80.0),
    a!(art::JERSEY, "jersey barrier", Class::Cover, [14.0, 3.0, 2.5], 0.0),
    a!(art::COLUMN, "broken column", Class::Destructible, [4.0, 20.0, 4.0], 150.0),
    a!(art::RUIN_SHELL, "ruined hall", Class::Blocker, [26.0, 22.0, 18.0], 0.0),
    a!(art::SPIRE, "cathedral spire", Class::Blocker, [8.0, 40.0, 8.0], 0.0),
    a!(art::GRAVES, "graveyard", Class::Rough, [22.0, 1.0, 18.0], 0.75),
    a!(art::THRONE_PLINTH, "throne on a great plinth", Class::Blocker, [28.0, 22.0, 22.0], 0.0),
    a!(art::OBELISK, "obelisk", Class::Blocker, [5.0, 30.0, 5.0], 0.0),
    a!(art::SANDSTONE, "sandstone block", Class::Blocker, [14.0, 12.0, 14.0], 0.0),
    a!(art::SAND_DRIFT, "sand drift", Class::Rough, [26.0, 1.0, 20.0], 0.65),
    a!(art::MANGROVE, "mangrove knot", Class::Blocker, [10.0, 18.0, 10.0], 0.0),
    a!(art::SHALLOWS, "shallow water", Class::Rough, [30.0, 0.5, 30.0], 0.5),
    a!(art::REEDS, "reed bed", Class::Cover, [18.0, 3.0, 4.0], 0.0),
    a!(art::BIG_TREE, "great tree", Class::Blocker, [8.0, 36.0, 8.0], 0.0),
    a!(art::BOULDER, "boulder", Class::Blocker, [14.0, 12.0, 12.0], 0.0),
    a!(art::THORNS, "thorn thicket", Class::Hazard, [14.0, 1.0, 14.0], 5.0),
    a!(art::GEYSER, "geyser vent", Class::Hazard, [9.0, 1.0, 9.0], 12.0),
    a!(art::STALAGMITE, "stalagmite", Class::Blocker, [6.0, 22.0, 6.0], 0.0),
    a!(art::CRYSTALS, "crystal cluster", Class::Destructible, [8.0, 12.0, 8.0], 100.0),
    a!(art::SCARAB_PILLAR, "scarab pillar", Class::Spawner, [5.0, 14.0, 5.0], 90.0),
    a!(art::LAVA, "lava pool", Class::Hazard, [16.0, 0.5, 16.0], 14.0),
    a!(art::PYLON, "energy pylon", Class::Blocker, [5.0, 30.0, 5.0], 0.0),
    a!(art::MONOLITH, "data monolith", Class::Blocker, [7.0, 26.0, 4.0], 0.0),
    a!(art::FLOATING_ARCH, "floating arch", Class::Blocker, [14.0, 24.0, 5.0], 0.0),
    a!(art::SKYSCRAPER, "skyscraper", Class::Blocker, [14.0, 70.0, 14.0], 0.0),
    a!(art::TWIN_TOWER, "twin tower", Class::Blocker, [22.0, 90.0, 12.0], 0.0),
    a!(art::BOMBED_BLOCK, "bombed-out block", Class::Destructible, [22.0, 26.0, 16.0], 200.0),
    a!(art::BILLBOARD_TOWER, "billboard tower", Class::Blocker, [10.0, 40.0, 4.0], 0.0),
    a!(art::MISSION_WALL, "mission wall", Class::Blocker, [34.0, 9.0, 4.0], 0.0),
    a!(art::STAR_BASTION, "star bastion", Class::Blocker, [22.0, 12.0, 22.0], 0.0),
    a!(art::TRENCH, "trench", Class::Cover, [30.0, 2.0, 5.0], 0.0),
    a!(art::BUNKER, "bunker", Class::Blocker, [16.0, 8.0, 12.0], 0.0),
    a!(art::RADAR_DOME, "radar dome", Class::Blocker, [10.0, 20.0, 10.0], 0.0),
    a!(art::HANGAR, "hangar", Class::Blocker, [32.0, 14.0, 22.0], 0.0),
    a!(art::EARTHWORK, "ringed earthwork", Class::Rough, [40.0, 3.0, 40.0], 0.8),
    a!(art::MESA, "mesa", Class::Blocker, [44.0, 42.0, 32.0], 0.0),
    a!(art::HOODOO, "hoodoo", Class::Blocker, [6.0, 32.0, 6.0], 0.0),
    a!(art::ROCK_ARCH, "rock arch", Class::Blocker, [22.0, 26.0, 6.0], 0.0),
    a!(art::WIZARD_TOWER, "wizard's tower", Class::Blocker, [10.0, 50.0, 10.0], 0.0),
    a!(art::MAGIC_CIRCLE, "magic circle", Class::Hazard, [16.0, 0.5, 16.0], 3.0),
    a!(art::STANDING_STONES, "standing stones", Class::Blocker, [10.0, 10.0, 10.0], 0.0),
    a!(art::PYRAMID, "cyberpunk pyramid", Class::Blocker, [80.0, 100.0, 80.0], 0.0),
    a!(art::AD_TOWER, "ad tower", Class::Blocker, [9.0, 48.0, 9.0], 0.0),
    a!(art::CRASHED_SHIP, "crashed spaceship", Class::Blocker, [52.0, 18.0, 20.0], 0.0),
    a!(art::SHIP_SCAR, "scorched scar", Class::Rough, [70.0, 0.5, 10.0], 0.75),
    a!(art::WRECKED_HULL, "wrecked naval hull", Class::Blocker, [60.0, 20.0, 14.0], 0.0),
    a!(art::CRATER, "crater", Class::Rough, [16.0, 0.5, 16.0], 0.7),
    a!(art::BURNING_WRECK, "burning wreck", Class::Hazard, [8.0, 4.0, 5.0], 6.0),
    a!(art::WRECK, "vehicle wreck", Class::Cover, [8.0, 4.0, 5.0], 0.0),
    a!(art::DRAGON_BODY, "dragon body", Class::Blocker, [30.0, 12.0, 10.0], 0.0),
    a!(art::DRAGON_NECK, "dragon neck", Class::Blocker, [7.0, 26.0, 7.0], 0.0),
    a!(art::DRAGON_HEAD, "dragon head", Class::Blocker, [10.0, 10.0, 12.0], 0.0),
    a!(art::DRAGON_TAIL, "dragon tail", Class::Cover, [20.0, 4.0, 5.0], 0.0),
    a!(art::WATER, "deep water", Class::Water, [40.0, 0.4, 30.0], 0.0),
    a!(art::ISLAND, "rocky islet", Class::Blocker, [26.0, 10.0, 20.0], 0.0),
    a!(art::LIGHTHOUSE, "lighthouse", Class::Blocker, [8.0, 46.0, 8.0], 0.0),
    a!(art::PALM, "palm tree", Class::Blocker, [4.0, 24.0, 4.0], 0.0),
    a!(art::BEACH_HUT, "beach hut", Class::Blocker, [12.0, 9.0, 9.0], 0.0),
    a!(art::ARENA_BLOCK, "arena building", Class::Blocker, [34.0, 7.0, 26.0], 0.0),
    a!(art::ARENA_TIER, "arena tier", Class::Blocker, [16.0, 6.0, 13.0], 0.0),
    a!(art::ARENA_STEP, "arena step", Class::Blocker, [10.0, 1.5, 7.0], 0.0),
    a!(art::MAZE_WALL, "maze wall", Class::Blocker, [28.0, 14.0, 2.0], 0.0),
    a!(art::ARENA_SHIELD, "arena shield wall", Class::Cover, [26.0, 8.0, 4.0], 0.0),
];

/// Whether a piece's top can be stood on (bots land on it with their jumpjets and fall off its edge; on the Mythic arena they also step up stairs).
/// Covers flat-topped buildings, bunkers, mesas, crates, containers, and arena blocks/tiers/steps across all maps.
pub fn walkable(art: u16) -> bool {
    matches!(
        art,
        art::ARENA_BLOCK
            | art::ARENA_TIER
            | art::ARENA_STEP
            | art::CRATES
            | art::BARN
            | art::CONTAINERS
            | art::COOLING_TOWER
            | art::RUIN_SHELL
            | art::THRONE_PLINTH
            | art::SANDSTONE
            | art::BOULDER
            | art::SKYSCRAPER
            | art::TWIN_TOWER
            | art::BOMBED_BLOCK
            | art::STAR_BASTION
            | art::BUNKER
            | art::RADAR_DOME
            | art::HANGAR
            | art::MESA
            | art::STANDING_STONES
            | art::CRASHED_SHIP
            | art::WRECKED_HULL
            | art::ISLAND
            | art::BEACH_HUT
    )
}

/// A walkable box at (x, z): its footprint `half` in x and z, its top at `top` (it stands on whatever is below, from `base`).
fn slab(art: u16, x: f32, z: f32, hx: f32, hz: f32, base: f32, top: f32) -> Piece {
    let mut p = Piece::blocker(art, [x, z], [hx, (top - base) * 0.5, hz]);
    p.centre[1] = (base + top) * 0.5;
    p
}

/// The Mythic arena. On each table, from its left end: a closed maze (a perfect maze carved by a seeded depth-first walk, walled all
/// round, opening toward the middle in two places), then the open middle with a few large shield walls and one central building, then a
/// block of buildings: some with a second tier on the roof, each reached by a flight of steps (3 m each, walkable) or a jumpjet hop.
/// Mirrored left to right by the seed.
pub fn arena(layout: &MapLayout, seed: u64) -> Vec<Piece> {
    use art::*;
    let mut r = Rng::new(seed ^ 0xa7e4_a000_0000_0001);
    let mut pieces: Vec<Piece> = Vec::new();
    for rect in &layout.rects {
        // the maze goes at the table's outer end (away from the spawn in the middle of the layout); a lone table picks a side by the seed
        let coin = r.next_f32() < 0.5;
        let flip = if rect.centre[0] > 1.0 {
            -1.0
        } else if rect.centre[0] < -1.0 {
            1.0
        } else if coin {
            -1.0
        } else {
            1.0
        };
        let at = |lx: f32, lz: f32| rect.to_world(lx * flip, lz);
        let (hx, hz) = (rect.half[0], rect.half[1]);
        // 1. the maze: cells of 56 m from x = -hx + 30, 5 across and as many down as fit
        let cell = 56.0;
        let cols = 5usize;
        let rows = (((hz - 25.0) * 2.0) / cell).floor().max(3.0) as usize;
        let x0 = -hx + 30.0;
        let z0 = -(rows as f32) * cell * 0.5;
        // walls[k]: true while standing. Horizontal walls h[(row, col)] between row-1 and row (row 0..=rows); vertical v[(row, col)] between
        // col-1 and col (col 0..=cols)
        let mut hw = vec![vec![true; cols]; rows + 1];
        let mut vw = vec![vec![true; cols + 1]; rows];
        let mut seen = vec![vec![false; cols]; rows];
        let start = (r.next_f32() * rows as f32) as usize % rows;
        let mut st: Vec<(usize, usize)> = vec![(start, 0)];
        seen[start][0] = true;
        while let Some(&(cr, cc)) = st.last() {
            let mut next: Vec<(usize, usize, u8)> = Vec::new();
            if cr > 0 && !seen[cr - 1][cc] {
                next.push((cr - 1, cc, 0));
            }
            if cr + 1 < rows && !seen[cr + 1][cc] {
                next.push((cr + 1, cc, 1));
            }
            if cc > 0 && !seen[cr][cc - 1] {
                next.push((cr, cc - 1, 2));
            }
            if cc + 1 < cols && !seen[cr][cc + 1] {
                next.push((cr, cc + 1, 3));
            }
            if next.is_empty() {
                st.pop();
                continue;
            }
            let (nr, nc, d) = next[(r.next_f32() * next.len() as f32) as usize % next.len()];
            match d {
                0 => hw[cr][cc] = false,
                1 => hw[cr + 1][cc] = false,
                2 => vw[cr][cc] = false,
                _ => vw[cr][cc + 1] = false,
            }
            seen[nr][nc] = true;
            st.push((nr, nc));
        }
        // two ways in, on the side facing the middle (the maze is closed otherwise)
        let a = (r.next_f32() * rows as f32) as usize % rows;
        let b = (a + rows / 2) % rows;
        vw[a][cols] = false;
        vw[b][cols] = false;
        let (wh, th) = (14.0, 2.0);
        for (row, line) in hw.iter().enumerate() {
            for (col, up) in line.iter().enumerate() {
                if *up {
                    let c = at(x0 + (col as f32 + 0.5) * cell, z0 + row as f32 * cell);
                    pieces.push(Piece::blocker(MAZE_WALL, c, [cell * 0.5 + th, wh, th]));
                }
            }
        }
        for (row, line) in vw.iter().enumerate() {
            for (col, up) in line.iter().enumerate() {
                if *up {
                    let c = at(x0 + col as f32 * cell, z0 + (row as f32 + 0.5) * cell);
                    pieces.push(Piece::blocker(MAZE_WALL, c, [th, wh, cell * 0.5 + th]));
                }
            }
        }
        // 3. the buildings: the far end, two or three blocks (the first with a tier, others maybe), each with a flight of steps toward the
        // middle (3, 6, 9 and 12 m, then the roof at 14), placed whole by seeded tries where they fit
        let blocks = 2 + (r.next_f32() < 0.5) as usize;
        let span = 2.0 * hz - 80.0;
        for k in 0..blocks {
            let tier = k == 0 || r.next_f32() < 0.4;
            for _ in 0..30 {
                let lx = hx - 90.0 - r.next_f32() * 110.0;
                let lz = -span * 0.5 + (k as f32 + 0.2 + r.next_f32() * 0.6) * span / blocks as f32;
                let (bx, bz, top) = (34.0, 26.0, 14.0);
                let c = at(lx, lz);
                let mut group = vec![slab(ARENA_BLOCK, c[0], c[1], bx, bz, 0.0, top)];
                if tier {
                    group.push(slab(ARENA_TIER, c[0], c[1], 16.0, 13.0, top, top + 12.0));
                }
                for st in 0..4 {
                    let sc = at(lx - bx - 10.0 - st as f32 * 20.0, lz);
                    group.push(slab(ARENA_STEP, sc[0], sc[1], 10.0, 7.0, 0.0, 12.0 - st as f32 * 3.0));
                }
                if group.iter().all(|g| fits(&pieces, layout, g, 6.0)) {
                    pieces.extend(group);
                    break;
                }
            }
        }
        // 2. the open middle (from the maze's mouth to the buildings): one central building (a block, a tier and steps both ways) and
        // three or four large shield walls, each placed by seeded tries where it fits (clear of the spawn and of each other)
        let mid = x0 + cols as f32 * cell + 40.0;
        let far = hx - 230.0;
        let mut central: Vec<Piece> = Vec::new();
        for _ in 0..60 {
            let lx = mid + 40.0 + r.next_f32() * (far - mid - 80.0).max(1.0);
            let lz = (r.next_f32() - 0.5) * 2.0 * (hz - 110.0);
            let c = at(lx, lz);
            let mut group = vec![slab(ARENA_BLOCK, c[0], c[1], 30.0, 22.0, 0.0, 14.0), slab(ARENA_TIER, c[0], c[1], 14.0, 10.0, 14.0, 24.0)];
            for side in [-1.0f32, 1.0] {
                for k in 0..4 {
                    group.push(slab(ARENA_STEP, c[0], c[1] + side * (22.0 + 7.0 + k as f32 * 14.0), 10.0, 7.0, 0.0, 12.0 - k as f32 * 3.0));
                }
            }
            if group.iter().all(|g| fits(&pieces, layout, g, 6.0)) {
                central = group;
                break;
            }
        }
        pieces.extend(central);
        let shields = 3 + (r.next_f32() < 0.5) as usize;
        let mut placed = 0;
        for _ in 0..200 {
            if placed == shields {
                break;
            }
            let lx = mid + 20.0 + r.next_f32() * (far - mid);
            let lz = (r.next_f32() - 0.5) * 2.0 * (hz - 40.0);
            let c = at(lx, lz);
            let half = if r.next_f32() < 0.5 { [26.0, 8.0, 4.0] } else { [4.0, 8.0, 26.0] };
            let p = if placed % 2 == 0 { Piece::blocker(ARENA_SHIELD, c, half) } else { Piece::cover(ARENA_SHIELD, c, [half[0], 2.5, half[2]]) };
            if fits(&pieces, layout, &p, 40.0) {
                pieces.push(p);
                placed += 1;
            }
        }
    }
    // maze walls stay on the table and clear of the spawn (on an L of tables a maze can still reach the middle: those walls go, opening it there)
    pieces.retain(|p| {
        p.art != MAZE_WALL
            || (layout.contains(p.centre[0], p.centre[2])
                && (p.centre[0].abs() - p.half[0]).max(0.0).dhypot((p.centre[2].abs() - p.half[2]).max(0.0)) >= SPAWN_CLEAR)
    });
    pieces
}

pub fn art_info(id: u16) -> Option<&'static Art> {
    ART.iter().find(|a| a.id == id)
}

/// Build the piece for an art id at (x, z).
pub fn piece(id: u16, x: f32, z: f32) -> Piece {
    let a = art_info(id).expect("known art id");
    let c = [x, z];
    match a.class {
        Class::Blocker => Piece::blocker(id, c, a.half),
        Class::Cover => Piece::cover(id, c, a.half),
        Class::Rough => Piece::rough(id, c, a.half, a.param),
        Class::Hazard => Piece::hazard(id, c, a.half, a.param),
        Class::Spawner => Piece::spawner(id, c, a.half, a.param),
        Class::Destructible => Piece::destructible(id, c, a.half, a.param),
        Class::Water => Piece::water(id, c, a.half),
    }
}

/// What a family is made of: a centrepiece, flank blockers, cover, area terrain, destructibles, and optional nests.
struct Palette {
    centre: &'static [u16],
    blockers: &'static [u16],
    cover: &'static [u16],
    area: &'static [u16],
    destructibles: &'static [u16],
    nests: &'static [u16],
}

const GENERIC_COVER: &[u16] = &[art::BARRICADE, art::SANDBAGS, art::CRATES];

fn palette(f: Family) -> Palette {
    use art::*;
    match f {
        Family::Mat | Family::Arena => Palette { centre: &[], blockers: &[], cover: &[], area: &[], destructibles: &[], nests: &[] },
        Family::Farmland => Palette {
            centre: &[BARN, WINDMILL],
            blockers: &[BARN, WINDMILL, CRATES],
            cover: &[HEDGE, HEDGE, BARRICADE],
            area: &[MUD, RUBBLE_FIELD],
            destructibles: &[HAYSTACK, HAYSTACK, FUEL_TANK],
            nests: &[SCARAB_PILLAR],
        },
        Family::Industrial => Palette {
            centre: &[COOLING_TOWER, CONTAINERS],
            blockers: &[CONTAINERS, COOLING_TOWER, CRATES],
            cover: &[JERSEY, SANDBAGS, BARRICADE],
            area: &[OIL_POOL, RUBBLE_FIELD],
            destructibles: &[FUEL_TANK, FUEL_TANK, CRATES],
            nests: &[SCARAB_PILLAR],
        },
        Family::Gothic => Palette {
            centre: &[THRONE_PLINTH, RUIN_SHELL, SPIRE],
            blockers: &[RUIN_SHELL, SPIRE, COLUMN],
            cover: &[BARRICADE, SANDBAGS],
            area: &[GRAVES, RUBBLE_FIELD],
            destructibles: &[COLUMN, COLUMN],
            nests: &[SCARAB_PILLAR],
        },
        Family::Desert => Palette {
            centre: &[SANDSTONE, OBELISK],
            blockers: &[OBELISK, SANDSTONE, BOULDER],
            cover: &[SANDBAGS, BARRICADE],
            area: &[SAND_DRIFT, RUBBLE_FIELD],
            destructibles: &[COLUMN, CRATES],
            nests: &[SCARAB_PILLAR, SCARAB_PILLAR],
        },
        Family::Wetland => Palette {
            centre: &[MANGROVE],
            blockers: &[MANGROVE, BOULDER],
            cover: &[REEDS, REEDS, BARRICADE],
            area: &[SHALLOWS, MUD],
            destructibles: &[CRATES, FUEL_TANK],
            nests: &[SCARAB_PILLAR],
        },
        Family::Forest => Palette {
            centre: &[BIG_TREE, BOULDER],
            blockers: &[BIG_TREE, BOULDER, BIG_TREE],
            cover: &[HEDGE, REEDS, BARRICADE],
            area: &[THORNS, GEYSER, MUD],
            destructibles: &[CRATES, HAYSTACK],
            nests: &[SCARAB_PILLAR],
        },
        Family::Cavern => Palette {
            centre: &[STALAGMITE, BOULDER],
            blockers: &[STALAGMITE, BOULDER, STALAGMITE],
            cover: &[BARRICADE, SANDBAGS],
            area: &[LAVA, RUBBLE_FIELD],
            destructibles: &[CRYSTALS, CRYSTALS],
            nests: &[SCARAB_PILLAR, SCARAB_PILLAR],
        },
        Family::City => Palette {
            centre: &[SKYSCRAPER, TWIN_TOWER],
            blockers: &[SKYSCRAPER, TWIN_TOWER, BILLBOARD_TOWER, CONTAINERS],
            cover: &[JERSEY, BARRICADE, SANDBAGS],
            area: &[RUBBLE_FIELD, OIL_POOL],
            destructibles: &[BOMBED_BLOCK, FUEL_TANK],
            nests: &[SCARAB_PILLAR],
        },
        Family::Fort => Palette {
            centre: &[STAR_BASTION, HANGAR, RADAR_DOME],
            blockers: &[MISSION_WALL, BUNKER, STAR_BASTION, HANGAR],
            cover: &[TRENCH, SANDBAGS, JERSEY],
            area: &[EARTHWORK, RUBBLE_FIELD],
            destructibles: &[FUEL_TANK, CRATES],
            nests: &[SCARAB_PILLAR],
        },
        Family::Canyon => Palette {
            centre: &[MESA],
            blockers: &[MESA, HOODOO, ROCK_ARCH, BOULDER],
            cover: &[SANDBAGS, BARRICADE],
            area: &[SAND_DRIFT, RUBBLE_FIELD],
            destructibles: &[COLUMN, CRATES],
            nests: &[SCARAB_PILLAR],
        },
        Family::Wizard => Palette {
            centre: &[WIZARD_TOWER],
            blockers: &[WIZARD_TOWER, STANDING_STONES, SPIRE],
            cover: &[HEDGE, BARRICADE],
            area: &[MAGIC_CIRCLE, GRAVES],
            destructibles: &[CRYSTALS],
            nests: &[SCARAB_PILLAR],
        },
        Family::Megacity => Palette {
            centre: &[PYRAMID, SKYSCRAPER, AD_TOWER],
            blockers: &[AD_TOWER, SKYSCRAPER, PYLON, MONOLITH],
            cover: &[JERSEY, BARRICADE],
            area: &[OIL_POOL, RUBBLE_FIELD],
            destructibles: &[CRYSTALS, FUEL_TANK],
            nests: &[SCARAB_PILLAR],
        },
        Family::Crash => Palette {
            centre: &[CRASHED_SHIP, WRECKED_HULL],
            blockers: &[CRASHED_SHIP, WRECKED_HULL, BOULDER],
            cover: &[WRECK, BARRICADE],
            area: &[SHIP_SCAR, CRATER, RUBBLE_FIELD],
            destructibles: &[FUEL_TANK, CRATES],
            nests: &[],
        },
        Family::Aftermath => Palette {
            centre: &[WRECKED_HULL, CRASHED_SHIP],
            blockers: &[CONTAINERS, WRECKED_HULL, BOULDER],
            cover: &[WRECK, WRECK, SANDBAGS],
            area: &[CRATER, CRATER, BURNING_WRECK, RUBBLE_FIELD],
            destructibles: &[FUEL_TANK, CRATES],
            nests: &[],
        },
        Family::Coast => Palette {
            centre: &[LIGHTHOUSE, WRECKED_HULL],
            blockers: &[PALM, BEACH_HUT, PALM, BOULDER],
            cover: &[SANDBAGS, BARRICADE, SANDBAGS],
            area: &[SAND_DRIFT, SHALLOWS],
            destructibles: &[CRATES, FUEL_TANK],
            nests: &[SCARAB_PILLAR],
        },
        Family::Hyper => Palette {
            centre: &[FLOATING_ARCH, PYLON],
            blockers: &[PYLON, MONOLITH, FLOATING_ARCH],
            cover: &[JERSEY, BARRICADE],
            area: &[OIL_POOL, RUBBLE_FIELD],
            destructibles: &[CRYSTALS, FUEL_TANK],
            nests: &[SCARAB_PILLAR],
        },
    }
}

/// Keep clear around the player's spawn point at the origin (metres).
pub const SPAWN_CLEAR: f32 = 90.0;
/// Pieces per table (excluding colossus parts).
pub const PIECES_PER_TABLE: usize = 56;

/// Landmarks that appear at most once per map: the throne, the dragon and the giant pyramid.
pub const UNIQUE: &[u16] = &[art::THRONE_PLINTH, art::DRAGON_BODY, art::PYRAMID];

fn pick(r: &mut Rng, list: &[u16]) -> u16 {
    list[r.below(list.len() as u32) as usize]
}

/// Like `pick`, but never a unique landmark that is already on the map (falls back to the first non-unique entry).
fn pick_for(r: &mut Rng, list: &[u16], placed: &[Piece]) -> u16 {
    for _ in 0..8 {
        let id = pick(r, list);
        if !UNIQUE.contains(&id) || !placed.iter().any(|p| p.art == id) {
            return id;
        }
    }
    list.iter().copied().find(|id| !UNIQUE.contains(id)).unwrap_or(art::CRATES)
}

fn fits(pieces: &[Piece], layout: &MapLayout, p: &Piece, gap: f32) -> bool {
    let (x, z) = (p.centre[0], p.centre[2]);
    // all four corners on the table, inset
    let corners = [(p.half[0], p.half[2]), (-p.half[0], p.half[2]), (p.half[0], -p.half[2]), (-p.half[0], -p.half[2])];
    if !corners.iter().all(|(dx, dz)| layout.rects.iter().any(|r| r.contains(x + dx, z + dz, 12.0))) {
        return false;
    }
    if (x.abs() - p.half[0]).max(0.0).dhypot((z.abs() - p.half[2]).max(0.0)) < SPAWN_CLEAR && p.class != Class::Rough && p.class != Class::Hazard {
        return false;
    }
    !pieces.iter().any(|o| {
        let both_flat = matches!(o.class, Class::Rough | Class::Hazard) && matches!(p.class, Class::Rough | Class::Hazard);
        // the sea is laid in tiles that touch; the shore keeps a small strip of beach between the water and anything else
        let g = if o.class == Class::Water && p.class == Class::Water {
            -0.01
        } else if o.class == Class::Water || p.class == Class::Water {
            2.0
        } else if both_flat {
            4.0
        } else {
            gap
        };
        (x - o.centre[0]).abs() < p.half[0] + o.half[0] + g && (z - o.centre[2]).abs() < p.half[2] + o.half[2] + g
    })
}

/// How much bigger than the catalogue size the coiled dragon is: about 20 bots tall at the head (a bot is 11 m).
pub const DRAGON_SCALE: f32 = 3.5;

/// A piece enlarged about its base by `k` (footprint and height).
fn scaled(id: u16, x: f32, z: f32, k: f32) -> Piece {
    let mut p = piece(id, x, z);
    p.half = [p.half[0] * k, p.half[1] * k, p.half[2] * k];
    p.centre[1] = p.half[1];
    p
}

/// The coiled dragon (the one colossus): body, neck, head and a cover-height tail curl, scaled up. Returns the pieces, or none if it does not fit.
fn dragon(pieces: &[Piece], layout: &MapLayout, x: f32, z: f32) -> Vec<Piece> {
    let k = DRAGON_SCALE;
    let set = vec![
        scaled(art::DRAGON_BODY, x, z, k),
        scaled(art::DRAGON_NECK, x + 20.0 * k, z - 20.0 * k, k),
        scaled(art::DRAGON_HEAD, x + 26.0 * k, z - 42.0 * k, k),
        scaled(art::DRAGON_TAIL, x - 30.0 * k, z + 18.0 * k, k),
    ];
    let mut so_far: Vec<Piece> = pieces.to_vec();
    for p in &set {
        if !fits(&so_far, layout, p, 2.0) {
            return vec![];
        }
        so_far.push(*p);
    }
    set
}

/// Build the pieces for a family. `Mat` returns the original pillar lattice. `nests` adds up to that many nest pieces per table
/// (the app passes 0 for a calm table and more as the story advances).
pub fn build(family: Family, layout: &MapLayout, seed: u64, nests: usize) -> Vec<Piece> {
    build_with(family, layout, seed, nests, &crate::terrain::Budget::default())
}

/// `build` with a terrain budget: the number of pieces a table gets (and a ceiling for the whole map) scales with it. At the default budget the
/// result is exactly what `build` always made.
pub fn build_with(family: Family, layout: &MapLayout, seed: u64, nests: usize, budget: &crate::terrain::Budget) -> Vec<Piece> {
    if family == Family::Mat {
        return Terrain::from_pillars(&layout.pillars()).pieces;
    }
    if family == Family::Arena {
        return arena(layout, seed);
    }
    let pal = palette(family);
    let mut r = Rng::new(seed ^ 0x7e44_a11e_0000_0000 ^ (family as u64) << 32);
    let mut pieces: Vec<Piece> = Vec::new();
    for (ti, rect) in layout.rects.iter().enumerate() {
        let target = (pieces.len() + budget.pieces_per_table()).min(budget.max_pieces());
        let try_place = |pieces: &mut Vec<Piece>, r: &mut Rng, id: u16, near: Option<[f32; 2]>, spread: f32| -> bool {
            for _ in 0..40 {
                let (lx, lz) = match near {
                    Some(c) => (c[0] + (r.next_f32() - 0.5) * spread, c[1] + (r.next_f32() - 0.5) * spread),
                    None => ((r.next_f32() - 0.5) * 2.0 * (rect.half[0] - 30.0), (r.next_f32() - 0.5) * 2.0 * (rect.half[1] - 30.0)),
                };
                let w = if near.is_some() { [lx, lz] } else { rect.to_world(lx, lz) };
                let p = piece(id, w[0], w[1]);
                if fits(pieces, layout, &p, 6.0) {
                    pieces.push(p);
                    return true;
                }
            }
            false
        };
        // 0. a coast: the sea first, along the table's far long edge, then the land is built around it
        if family == Family::Coast {
            coast_sea(&mut pieces, layout, rect, &mut r);
        }
        // 1. the centrepiece: the one colossus (a dragon, on some gothic, forest and desert maps) or a big line-of-sight blocker
        let mut centre_pos = rect.to_world(0.0, 100.0);
        let mut placed_centre = false;
        if ti == 0
            && matches!(family, Family::Gothic | Family::Forest | Family::Desert)
            && r.next_f32() < 0.6
            && !pieces.iter().any(|p| p.art == art::DRAGON_BODY)
        {
            for _ in 0..12 {
                let sx = if r.next_f32() < 0.5 { -1.0 } else { 1.0 };
                let c = rect.to_world(sx * (170.0 + r.next_f32() * 130.0), (r.next_f32() - 0.5) * 120.0);
                let d = dragon(&pieces, layout, c[0], c[1]);
                if !d.is_empty() {
                    centre_pos = c;
                    pieces.extend(d);
                    placed_centre = true;
                    break;
                }
            }
        }
        if !placed_centre {
            let id = pick_for(&mut r, pal.centre, &pieces);
            for _ in 0..60 {
                let c = rect.to_world((r.next_f32() - 0.5) * (rect.half[0] - 60.0), (r.next_f32() - 0.5) * (rect.half[1] - 60.0));
                let p = piece(id, c[0], c[1]);
                if fits(&pieces, layout, &p, 6.0) {
                    centre_pos = c;
                    pieces.push(p);
                    break;
                }
            }
        }
        // 2. two flanking blockers
        for _ in 0..2 {
            let id = pick_for(&mut r, pal.blockers, &pieces);
            try_place(&mut pieces, &mut r, id, None, 0.0);
        }
        // 3. a ring of cover near the centrepiece
        for _ in 0..5 {
            let id = pick_for(&mut r, pal.cover, &pieces);
            try_place(&mut pieces, &mut r, id, Some(centre_pos), 160.0);
        }
        // 4. scattered area terrain, destructibles, generic cover, until the target
        let mut guard = 0;
        while pieces.len() < target && guard < 200 {
            guard += 1;
            let roll = r.next_f32();
            let id = if roll < 0.35 {
                pick_for(&mut r, pal.area, &pieces)
            } else if roll < 0.55 {
                pick_for(&mut r, pal.destructibles, &pieces)
            } else if roll < 0.75 {
                pick_for(&mut r, GENERIC_COVER, &pieces)
            } else {
                pick_for(&mut r, pal.blockers, &pieces)
            };
            try_place(&mut pieces, &mut r, id, None, 0.0);
        }
        // 5. nests
        for _ in 0..nests {
            if pal.nests.is_empty() {
                break;
            }
            let id = pick_for(&mut r, pal.nests, &pieces);
            try_place(&mut pieces, &mut r, id, None, 0.0);
        }
    }
    // keep the table connected: drop the last solid pieces until at least 95 percent of open ground is reachable from the spawn
    loop {
        let t = Terrain { pieces: pieces.clone(), generation: 0 };
        let nav = NavGrid::build(layout, &t);
        let spawn = nav.cell_of(0.0, 40.0);
        if nav.reachable_from(spawn) as f32 >= nav.open_cells() as f32 * 0.95 {
            break;
        }
        match pieces.iter().rposition(|p| p.class.solid()) {
            Some(i) => {
                pieces.remove(i);
            }
            None => break,
        }
    }
    // and no pockets walled off by low cover: a bot can get squeezed or blown into one and has no route out, so the wall goes
    loop {
        let t = Terrain { pieces: pieces.clone(), generation: 0 };
        let nav = NavGrid::build(layout, &t);
        let field = nav.field_to(0.0, 40.0);
        let spawn = nav.cell_of(0.0, 40.0);
        let mut shut: Vec<[f32; 2]> = Vec::new();
        for gz in 0..nav.h {
            for gx in 0..nav.w {
                let (x, z) = (nav.x0 + (gx as f32 + 0.5) * nav.cell, nav.z0 + (gz as f32 + 0.5) * nav.cell);
                if (gx, gz) != spawn && !nav.is_solid(gx, gz) && field.dir_at(x, z).is_none() {
                    shut.push([x, z]);
                }
            }
        }
        let wall = pieces.iter().rposition(|p| p.class == Class::Cover && shut.iter().any(|c| p.distance_xz(c[0], c[1]) <= NavGrid::CLEARANCE + NavGrid::CELL));
        match wall {
            Some(i) => {
                pieces.remove(i);
            }
            None => break,
        }
    }
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_coast_has_one_sea_along_its_far_edge_and_open_land_around_the_spawn() {
        let layout = MapLayout::single();
        for seed in 1..6u64 {
            let ps = build(Family::Coast, &layout, seed, 1);
            let water: Vec<&Piece> = ps.iter().filter(|p| p.class == Class::Water).collect();
            assert!(water.len() >= 20, "seed {seed}: a real sea, {} tiles", water.len());
            assert!(water.iter().all(|p| p.centre[2] > 60.0), "seed {seed}: the sea stays away from the spawn");
            assert!(ps.iter().any(|p| p.art == art::LIGHTHOUSE || p.art == art::WRECKED_HULL), "seed {seed}: a coast centrepiece");
            // the tiles touch: from any tile, the others are reachable tile to tile (one sea, for ships)
            let mut seen = vec![false; water.len()];
            let mut stack = vec![0usize];
            seen[0] = true;
            while let Some(i) = stack.pop() {
                for j in 0..water.len() {
                    let (a, b) = (water[i], water[j]);
                    let touch =
                        (a.centre[0] - b.centre[0]).abs() <= a.half[0] + b.half[0] + 0.5 && (a.centre[2] - b.centre[2]).abs() <= a.half[2] + b.half[2] + 0.5;
                    if !seen[j] && touch {
                        seen[j] = true;
                        stack.push(j);
                    }
                }
            }
            assert!(seen.iter().all(|s| *s), "seed {seed}: one connected sea");
            let t = Terrain { pieces: ps.clone(), generation: 0 };
            assert!(t.water_at(water[0].centre[0], water[0].centre[2]) && !t.water_at(0.0, 0.0));
        }
    }

    #[test]
    fn the_table_plan_steps_through_each_act() {
        let p = TablePlan::standard();
        assert_eq!(p.family_at(1), Family::Mat);
        assert_eq!(p.family_at(5), Family::Mat);
        assert_eq!(p.family_at(6), Family::Industrial);
        assert_eq!(p.family_at(11), Family::Coast, "the water table comes in act one (the user, 2026-11-27)");
        assert_eq!(p.family_at(16), Family::Hyper);
        assert_eq!(p.family_at(21), Family::Mat, "the list repeats inside the act");
        assert_eq!(p.family_at(26), Family::Farmland, "a new act starts its own list");
        assert_eq!(p.family_at(0), Family::Mat);
        assert_eq!(TablePlan { change_every: 5, acts: vec![] }.family_at(40), Family::Mat);
        let late: std::collections::BTreeSet<_> = (151..151 + 17 * 5).map(|w| p.family_at(w).id()).collect();
        assert_eq!(late.len(), 17, "after the story every table comes round");
    }

    #[test]
    fn every_art_id_is_unique_and_the_palettes_only_use_known_ids() {
        let mut ids: Vec<u16> = ART.iter().map(|a| a.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), ART.len());
        for f in Family::ALL {
            let p = palette(f);
            for list in [p.centre, p.blockers, p.cover, p.area, p.destructibles, p.nests] {
                for id in list {
                    assert!(art_info(*id).is_some(), "{f:?} uses unknown art {id}");
                }
            }
            for id in p.nests {
                assert_eq!(art_info(*id).unwrap().class, Class::Spawner);
            }
            for id in p.area {
                assert!(matches!(art_info(*id).unwrap().class, Class::Rough | Class::Hazard));
            }
        }
        for id in GENERIC_COVER {
            assert!(art_info(*id).is_some());
        }
    }

    #[test]
    fn mat_is_the_original_lattice_and_every_family_is_deterministic_per_seed() {
        let l = MapLayout::single();
        assert_eq!(build(Family::Mat, &l, 1, 0), Terrain::from_pillars(&l.pillars()).pieces);
        for f in Family::ALL {
            assert_eq!(build(f, &l, 5, 1), build(f, &l, 5, 1), "{f:?}");
        }
        assert_ne!(build(Family::Gothic, &l, 5, 0), build(Family::Gothic, &l, 6, 0));
    }

    #[test]
    fn every_family_keeps_the_spawn_clear_stays_on_the_table_and_stays_connected() {
        for layout in [MapLayout::single(), MapLayout::l_shape()] {
            for f in Family::ALL.into_iter().filter(|f| *f != Family::Mat) {
                for seed in 0..4u64 {
                    let pieces = build(f, &layout, seed, 1);
                    assert!(pieces.len() >= 10, "{f:?} seed {seed}: only {} pieces", pieces.len());
                    // (the arena's maze is many wall segments: it is a built map, not a scatter, and has no piece budget)
                    assert!(f == Family::Arena || pieces.len() <= (PIECES_PER_TABLE + 8) * layout.rects.len(), "{f:?}: {} pieces", pieces.len());
                    for p in &pieces {
                        if p.class.solid() {
                            let d = (p.centre[0].abs() - p.half[0]).max(0.0).dhypot((p.centre[2].abs() - p.half[2]).max(0.0));
                            assert!(d >= SPAWN_CLEAR - 0.01, "{f:?} seed {seed}: a solid {} sits {d:.0} m from the spawn", art_info(p.art).unwrap().name);
                        }
                        assert!(layout.contains(p.centre[0], p.centre[2]), "{f:?}: piece off the table");
                    }
                    let t = Terrain { pieces, generation: 0 };
                    let nav = NavGrid::build(&layout, &t);
                    let reach = nav.reachable_from(nav.cell_of(0.0, 40.0)) as f32 / nav.open_cells() as f32;
                    assert!(reach >= 0.95, "{f:?} seed {seed}: only {reach:.2} reachable");
                }
            }
        }
    }

    #[test]
    fn every_family_offers_each_mechanical_class_somewhere_in_a_few_seeds() {
        // the catalogue as a whole covers all six classes; area and cover are in every playable family
        let l = MapLayout::single();
        for f in Family::ALL.into_iter().filter(|f| *f != Family::Mat) {
            let mut seen = std::collections::HashSet::new();
            for seed in 0..6u64 {
                for p in build(f, &l, seed, 2) {
                    seen.insert(p.class as u32);
                }
            }
            for c in [Class::Blocker, Class::Cover, Class::Rough, Class::Destructible] {
                // (the arena is walls, buildings and a few large covers, by design: no rough ground or destructibles)
                assert!(
                    seen.contains(&(c as u32)) || matches!(f, Family::Hyper) || (f == Family::Arena && matches!(c, Class::Rough | Class::Destructible)),
                    "{f:?} never produced {:?}",
                    c
                );
            }
        }
    }

    #[test]
    fn nests_appear_only_when_asked_for() {
        let l = MapLayout::single();
        let none = build(Family::Cavern, &l, 3, 0);
        let some = build(Family::Cavern, &l, 3, 2);
        assert!(!none.iter().any(|p| p.class == Class::Spawner));
        assert!(some.iter().any(|p| p.class == Class::Spawner));
    }

    #[test]
    fn a_dragon_is_four_pieces_and_leaves_a_blocker_footprint_not_an_arena() {
        let l = MapLayout::single();
        let d = dragon(&[], &l, 330.0, 60.0);
        assert_eq!(d.len(), 4);
        let top = d.iter().map(|p| p.centre[1] + p.half[1]).fold(0.0f32, f32::max);
        assert!(top >= 150.0, "the dragon towers over the field: {top} m (a bot is 11 m)");
        assert_eq!(d.iter().filter(|p| p.class == Class::Cover).count(), 1);
    }

    #[test]
    fn the_throne_the_dragon_and_the_pyramid_appear_at_most_once_per_map() {
        for layout in [MapLayout::single(), MapLayout::l_shape(), MapLayout::grid(2, 2)] {
            for f in Family::ALL {
                for seed in 0..10u64 {
                    let pieces = build(f, &layout, seed, 1);
                    for id in UNIQUE {
                        let n = pieces.iter().filter(|p| p.art == *id).count();
                        assert!(n <= 1, "{f:?} seed {seed} on {} tables: {n} copies of unique art {id}", layout.rects.len());
                    }
                }
            }
        }
    }

    #[test]
    fn the_catalogue_covers_the_requested_themes() {
        let have: Vec<&str> = Family::ALL.iter().map(|f| f.id()).collect();
        for want in ["city", "fort", "canyon", "wizard", "megacity", "crash", "aftermath", "gothic", "forest"] {
            assert!(have.contains(&want), "{want}");
        }
        // aftermath fields hold wrecks, craters and burning hulks, never people: every piece is a vehicle wreck, a crater, scenery or rubble
        let l = MapLayout::single();
        let p = build(Family::Aftermath, &l, 3, 0);
        assert!(p.iter().any(|x| x.art == art::WRECK) && p.iter().any(|x| x.art == art::CRATER));
    }

    #[test]
    fn the_terrain_budget_scales_the_map_and_every_budget_is_playable() {
        use crate::terrain::Budget;
        let l = MapLayout::l_shape();
        let default = Budget::default();
        for f in Family::ALL.into_iter().filter(|f| *f != Family::Mat) {
            assert_eq!(build(f, &l, 3, 1), build_with(f, &l, 3, 1, &default), "{f:?}: the default budget changes nothing");
            let mut last = 0usize;
            for (name, b) in [("low", "low"), ("medium", "medium"), ("high", "high"), ("ultra", "ultra")].map(|(n, s)| (n, Budget::parse(s).unwrap())) {
                let pieces = build_with(f, &l, 3, 1, &b);
                assert!(pieces.len() <= b.max_pieces(), "{f:?} {name}: {} pieces over the ceiling {}", pieces.len(), b.max_pieces());
                assert!(pieces.len() + 8 >= last, "{f:?} {name}: a bigger budget gave fewer pieces ({} after {last})", pieces.len());
                last = pieces.len();
                assert_eq!(pieces, build_with(f, &l, 3, 1, &b), "{f:?} {name}: deterministic");
                let t = Terrain { pieces, generation: 0 };
                let nav = NavGrid::build(&l, &t);
                assert!(nav.reachable_from(nav.cell_of(0.0, 40.0)) as f32 / nav.open_cells() as f32 >= 0.95, "{f:?} {name}: the table must stay connected");
            }
        }
    }
}
